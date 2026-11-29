//! LadybugDB: In-memory ontological causal graph (`petgraph`) synchronized
//! with SQLite STRICT WAL (`ladybug_nodes`, `ladybug_edges`) and ON DELETE CASCADE.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use dashmap::DashMap;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;
use petgraph::Direction;
use serde::{Deserialize, Serialize};
use sqlx::{Pool, Row, Sqlite};
use tokio::sync::RwLock;
use tracing::info;

use crate::error::MemoryError;

/// Ontological node representation stored in RAM and mirrored to `ladybug_nodes`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OntologicalNode {
    pub id: String,
    pub node_type: String,
    pub canonical_name: String,
    pub metadata_json: String,
    pub banned_patterns: Vec<String>,
}

/// Directed edge representing dependency or constraint relationship.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OntologicalEdge {
    pub source_id: String,
    pub target_id: String,
    pub relationship: String,
    pub weight: f32,
}

#[derive(Debug, Default)]
struct GraphState {
    graph: DiGraph<OntologicalNode, OntologicalEdge>,
    index_map: std::collections::HashMap<String, NodeIndex>,
}

/// In-memory ontological graph engine with transactional SQLite synchronization.
#[derive(Debug, Clone)]
pub struct LadybugOntologyGraph {
    state: Arc<RwLock<GraphState>>,
    node_ids: Arc<DashMap<String, ()>>,
}

impl Default for LadybugOntologyGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl LadybugOntologyGraph {
    /// Instantiates an empty in-memory ontology graph.
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(GraphState::default())),
            node_ids: Arc::new(DashMap::new()),
        }
    }

    /// Rehydrates the in-memory graph from FrankenSQLite in cold-boot (<20ms).
    /// Offloads JSON parsing and petgraph assembly to tokio::task::spawn_blocking to keep the reactor unblocked.
    pub async fn load_from_db(&self, pool: &Pool<Sqlite>) -> Result<usize, MemoryError> {
        // 1. Fetch raw node records asynchronously
        let node_rows = sqlx::query(
            "SELECT id, node_type, canonical_name, metadata_json FROM ladybug_nodes",
        )
        .fetch_all(pool)
        .await?;

        let raw_nodes: Vec<(String, String, String, String)> = node_rows
            .into_iter()
            .map(|row| (row.get(0), row.get(1), row.get(2), row.get(3)))
            .collect();

        // 2. Fetch raw edge records asynchronously
        let edge_rows = sqlx::query(
            "SELECT source_id, target_id, relationship, weight FROM ladybug_edges",
        )
        .fetch_all(pool)
        .await?;

        let raw_edges: Vec<(String, String, String, f64)> = edge_rows
            .into_iter()
            .map(|row| (row.get(0), row.get(1), row.get(2), row.get(3)))
            .collect();

        // 3. Offload compute-heavy deserialization and graph assembly to blocking threadpool
        let (new_graph, new_index_map, loaded_edges) = tokio::task::spawn_blocking(move || {
            let mut g: DiGraph<OntologicalNode, OntologicalEdge> = DiGraph::new();
            let mut index_map: std::collections::HashMap<String, NodeIndex> =
                std::collections::HashMap::new();

            for (id, node_type, canonical_name, metadata_json) in raw_nodes {
                let mut banned = serde_json::from_str::<serde_json::Value>(&metadata_json)
                    .ok()
                    .and_then(|v| v.get("banned_patterns").cloned())
                    .and_then(|v| serde_json::from_value::<Vec<String>>(v).ok())
                    .unwrap_or_default();
                banned.retain(|s| !s.trim().is_empty());

                let node = OntologicalNode {
                    id: id.clone(),
                    node_type,
                    canonical_name,
                    metadata_json,
                    banned_patterns: banned,
                };

                let idx = g.add_node(node);
                index_map.insert(id, idx);
            }

            let mut loaded_edges = 0;
            for (source_id, target_id, relationship, weight) in raw_edges {
                if let (Some(&src_idx), Some(&dst_idx)) = (
                    index_map.get(&source_id),
                    index_map.get(&target_id),
                ) {
                    let edge = OntologicalEdge {
                        source_id,
                        target_id,
                        relationship,
                        weight: weight as f32,
                    };
                    g.add_edge(src_idx, dst_idx, edge);
                    loaded_edges += 1;
                }
            }

            (g, index_map, loaded_edges)
        })
        .await
        .map_err(std::io::Error::other)?;

        // 4. Atomically swap graph and index_map under write lock
        let loaded_nodes = new_index_map.len();
        let mut st = self.state.write().await;
        st.graph = new_graph;
        st.index_map = new_index_map;
        self.node_ids.clear();
        for id in st.index_map.keys() {
            self.node_ids.insert(id.clone(), ());
        }

        info!(
            "LadybugDB rehydrated: {} nodes, {} edges loaded into RAM.",
            loaded_nodes,
            loaded_edges
        );

        Ok(loaded_nodes)
    }

    /// Inserts a node into both in-memory RAM and the SQLite STRICT table `ladybug_nodes`.
    pub async fn insert_node(
        &self,
        pool: &Pool<Sqlite>,
        mut node: OntologicalNode,
        now_epoch: i64,
    ) -> Result<(), MemoryError> {
        node.banned_patterns.retain(|s| !s.trim().is_empty());

        // Persist to SQLite STRICT
        sqlx::query(
            r#"
            INSERT INTO ladybug_nodes (id, node_type, canonical_name, metadata_json, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(id) DO UPDATE SET
                node_type = excluded.node_type,
                canonical_name = excluded.canonical_name,
                metadata_json = excluded.metadata_json
            "#,
        )
        .bind(&node.id)
        .bind(&node.node_type)
        .bind(&node.canonical_name)
        .bind(&node.metadata_json)
        .bind(now_epoch)
        .execute(pool)
        .await?;

        // Update in-memory graph and index_map atomically under the same write lock
        let mut st = self.state.write().await;
        if let Some(&existing_idx) = st.index_map.get(&node.id) {
            st.graph[existing_idx] = node;
        } else {
            let id = node.id.clone();
            let idx = st.graph.add_node(node);
            st.index_map.insert(id.clone(), idx);
            self.node_ids.insert(id, ());
        }

        Ok(())
    }

    /// Inserts or updates a directed edge in both in-memory RAM and SQLite `ladybug_edges`.
    pub async fn insert_edge(
        &self,
        pool: &Pool<Sqlite>,
        edge: OntologicalEdge,
        now_epoch: i64,
    ) -> Result<(), MemoryError> {
        if !self.node_ids.contains_key(&edge.source_id) {
            return Err(MemoryError::NodeNotFound(edge.source_id.clone()));
        }
        if !self.node_ids.contains_key(&edge.target_id) {
            return Err(MemoryError::NodeNotFound(edge.target_id.clone()));
        }

        // Persist to SQLite STRICT with foreign keys enabled
        sqlx::query(
            r#"
            INSERT INTO ladybug_edges (source_id, target_id, relationship, weight, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(source_id, target_id, relationship) DO UPDATE SET
                weight = excluded.weight
            "#,
        )
        .bind(&edge.source_id)
        .bind(&edge.target_id)
        .bind(&edge.relationship)
        .bind(edge.weight as f64)
        .bind(now_epoch)
        .execute(pool)
        .await?;

        // Resolve NodeIndex inside the write lock to avoid TOCTOU with concurrent delete_node
        let mut st = self.state.write().await;
        let src_idx = *st
            .index_map
            .get(&edge.source_id)
            .ok_or_else(|| MemoryError::NodeNotFound(edge.source_id.clone()))?;
        let dst_idx = *st
            .index_map
            .get(&edge.target_id)
            .ok_or_else(|| MemoryError::NodeNotFound(edge.target_id.clone()))?;

        let existing_eid = st
            .graph
            .edges_connecting(src_idx, dst_idx)
            .find(|e| e.weight().relationship == edge.relationship)
            .map(|e| e.id());
        if let Some(eid) = existing_eid {
            st.graph[eid] = edge;
        } else {
            st.graph.add_edge(src_idx, dst_idx, edge);
        }

        Ok(())
    }

    /// Removes directed edges matching `(source_id, target_id, relationship)` from both SQLite and RAM.
    pub async fn remove_edge_by_rel(
        &self,
        pool: &Pool<Sqlite>,
        source_id: &str,
        target_id: &str,
        relationship: &str,
    ) -> Result<(), MemoryError> {
        sqlx::query(
            "DELETE FROM ladybug_edges WHERE source_id = ?1 AND target_id = ?2 AND relationship = ?3",
        )
        .bind(source_id)
        .bind(target_id)
        .bind(relationship)
        .execute(pool)
        .await?;

        let mut st = self.state.write().await;
        if let (Some(&src_idx), Some(&dst_idx)) =
            (st.index_map.get(source_id), st.index_map.get(target_id))
        {
            let to_remove: Vec<_> = st
                .graph
                .edges_connecting(src_idx, dst_idx)
                .filter(|e| e.weight().relationship == relationship)
                .map(|e| e.id())
                .collect();
            for edge_id in to_remove {
                st.graph.remove_edge(edge_id);
            }
        }

        Ok(())
    }

    /// Deletes a node. Automatically triggers SQLite `ON DELETE CASCADE` for all orphan edges
    /// and synchronizes the in-memory RAM graph.
    pub async fn delete_node(&self, pool: &Pool<Sqlite>, id: &str) -> Result<(), MemoryError> {
        // 1. Delete from SQLite (Triggers ON DELETE CASCADE on ladybug_edges)
        sqlx::query("DELETE FROM ladybug_nodes WHERE id = ?1")
            .bind(id)
            .execute(pool)
            .await?;

        // 2. Remove from petgraph and rebuild index_map atomically under write lock
        let mut st = self.state.write().await;
        if let Some(node_idx) = st.index_map.remove(id) {
            st.graph.remove_node(node_idx);
            st.index_map.clear();
            let pairs: Vec<(String, NodeIndex)> = st
                .graph
                .node_indices()
                .map(|idx| (st.graph[idx].id.clone(), idx))
                .collect();
            for (nid, idx) in pairs {
                st.index_map.insert(nid, idx);
            }
            self.node_ids.remove(id);
        }

        Ok(())
    }

    /// Returns `true` when `node_id` is currently registered in the in-memory ontology graph.
    pub fn has_node(&self, node_id: &str) -> bool {
        self.node_ids.contains_key(node_id)
    }

    /// Returns all outgoing ontological edges originating from `node_id`.
    pub async fn get_neighbors(&self, node_id: &str) -> Vec<OntologicalEdge> {
        let st = self.state.read().await;
        let Some(&idx) = st.index_map.get(node_id) else {
            return Vec::new();
        };

        st.graph
            .edges_directed(idx, Direction::Outgoing)
            .map(|edge_ref| edge_ref.weight().clone())
            .collect()
    }

    /// Computes the Blast Radius (all downstream affected nodes) starting from `start_node_id` via BFS.
    pub async fn calculate_blast_radius(
        &self,
        start_node_id: &str,
        max_depth: usize,
    ) -> Result<Vec<String>, MemoryError> {
        let st = self.state.read().await;
        let start_idx = *st
            .index_map
            .get(start_node_id)
            .ok_or_else(|| MemoryError::NodeNotFound(start_node_id.to_string()))?;

        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut blast_radius = Vec::new();

        visited.insert(start_idx);
        queue.push_back((start_idx, 0));

        while let Some((curr_idx, depth)) = queue.pop_front() {
            if depth > 0 {
                blast_radius.push(st.graph[curr_idx].id.clone());
            }

            if depth >= max_depth {
                continue;
            }

            // Traverse outgoing edges (Direction::Outgoing)
            for neighbor in st.graph.neighbors_directed(curr_idx, Direction::Outgoing) {
                if visited.insert(neighbor) {
                    queue.push_back((neighbor, depth + 1));
                }
            }
        }

        Ok(blast_radius)
    }

    /// Ontological Firewall: BFS scan verifying whether candidate content violates
    /// banned patterns across reachable nodes.
    pub async fn check_ontology_compliance(
        &self,
        start_node_id: &str,
        candidate_content: &str,
        max_depth: usize,
    ) -> Result<(), MemoryError> {
        let st = self.state.read().await;
        let start_idx = *st
            .index_map
            .get(start_node_id)
            .ok_or_else(|| MemoryError::NodeNotFound(start_node_id.to_string()))?;

        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();

        visited.insert(start_idx);
        queue.push_back((start_idx, 0));

        while let Some((curr_idx, depth)) = queue.pop_front() {
            let node = &st.graph[curr_idx];
            for banned in &node.banned_patterns {
                let needle = banned.trim();
                if needle.is_empty() {
                    continue;
                }
                if candidate_content.contains(needle) {
                    return Err(MemoryError::OntologyViolation {
                        reason: format!(
                            "Candidate content contains forbidden pattern '{}' from node '{}'",
                            needle, node.id
                        ),
                        violated_node: node.id.clone(),
                    });
                }
            }

            if depth >= max_depth {
                continue;
            }

            for neighbor in st.graph.neighbors_directed(curr_idx, Direction::Outgoing) {
                if visited.insert(neighbor) {
                    queue.push_back((neighbor, depth + 1));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sqlite::create_in_memory_sqlite_pool;

    #[tokio::test]
    async fn test_ladybug_blast_radius_and_cascade_delete() {
        let pool = create_in_memory_sqlite_pool().await.unwrap();
        let graph = LadybugOntologyGraph::new();

        // 1. Populate dependency topology:
        // Root (A) -> Service (B) -> DB (C)
        // Root (A) -> Worker (D)
        let node_a = OntologicalNode {
            id: "node_a".to_string(),
            node_type: "Module".to_string(),
            canonical_name: "Root".to_string(),
            metadata_json: r#"{"banned_patterns": ["legacy_v1"]}"#.to_string(),
            banned_patterns: vec!["legacy_v1".to_string()],
        };
        let node_b = OntologicalNode {
            id: "node_b".to_string(),
            node_type: "Service".to_string(),
            canonical_name: "WorkerB".to_string(),
            metadata_json: "{}".to_string(),
            banned_patterns: vec![],
        };
        let node_c = OntologicalNode {
            id: "node_c".to_string(),
            node_type: "Storage".to_string(),
            canonical_name: "DatabaseC".to_string(),
            metadata_json: "{}".to_string(),
            banned_patterns: vec![],
        };
        let node_d = OntologicalNode {
            id: "node_d".to_string(),
            node_type: "Worker".to_string(),
            canonical_name: "AsyncWorkerD".to_string(),
            metadata_json: "{}".to_string(),
            banned_patterns: vec![],
        };

        graph.insert_node(&pool, node_a, 100).await.unwrap();
        graph.insert_node(&pool, node_b, 100).await.unwrap();
        graph.insert_node(&pool, node_c, 100).await.unwrap();
        graph.insert_node(&pool, node_d, 100).await.unwrap();

        // Edges
        graph
            .insert_edge(
                &pool,
                OntologicalEdge {
                    source_id: "node_a".to_string(),
                    target_id: "node_b".to_string(),
                    relationship: "depends_on".to_string(),
                    weight: 1.0,
                },
                100,
            )
            .await
            .unwrap();

        graph
            .insert_edge(
                &pool,
                OntologicalEdge {
                    source_id: "node_b".to_string(),
                    target_id: "node_c".to_string(),
                    relationship: "depends_on".to_string(),
                    weight: 1.0,
                },
                100,
            )
            .await
            .unwrap();

        graph
            .insert_edge(
                &pool,
                OntologicalEdge {
                    source_id: "node_a".to_string(),
                    target_id: "node_d".to_string(),
                    relationship: "depends_on".to_string(),
                    weight: 0.8,
                },
                100,
            )
            .await
            .unwrap();

        // 2. Blast Radius from Root (A) should include B, C, D
        let blast = graph.calculate_blast_radius("node_a", 3).await.unwrap();
        assert_eq!(blast.len(), 3);
        assert!(blast.contains(&"node_b".to_string()));
        assert!(blast.contains(&"node_c".to_string()));
        assert!(blast.contains(&"node_d".to_string()));

        // 3. Ontological Firewall check
        let compliant = graph
            .check_ontology_compliance("node_a", "valid modern code", 3)
            .await;
        assert!(compliant.is_ok());

        let poisoned = graph
            .check_ontology_compliance("node_a", "import legacy_v1", 3)
            .await;
        assert!(poisoned.is_err());

        // 4. Verify SQLite edge count before deletion (3 edges)
        let pre_edge_count: i64 = sqlx::query("SELECT COUNT(*) FROM ladybug_edges")
            .fetch_one(&pool)
            .await
            .unwrap()
            .get(0);
        assert_eq!(pre_edge_count, 3);

        // 5. Delete Root Node A -> ON DELETE CASCADE must purge edges (A->B) and (A->D)
        graph.delete_node(&pool, "node_a").await.unwrap();

        // Edge count should now be 1 (only B->C remains)
        let post_edge_count: i64 = sqlx::query("SELECT COUNT(*) FROM ladybug_edges")
            .fetch_one(&pool)
            .await
            .unwrap()
            .get(0);
        assert_eq!(
            post_edge_count, 1,
            "SQLite ON DELETE CASCADE must clean orphan edges automatically"
        );

        // Verify remaining edge is indeed B->C
        let remaining_edge_src: String =
            sqlx::query("SELECT source_id FROM ladybug_edges LIMIT 1")
                .fetch_one(&pool)
                .await
                .unwrap()
                .get(0);
        assert_eq!(remaining_edge_src, "node_b");
    }

    #[tokio::test]
    async fn test_ladybug_load_from_db_spawn_blocking() {
        let pool = create_in_memory_sqlite_pool().await.unwrap();
        let graph1 = LadybugOntologyGraph::new();

        let node1 = OntologicalNode {
            id: "node_x".to_string(),
            node_type: "Component".to_string(),
            canonical_name: "CompX".to_string(),
            metadata_json: r#"{"banned_patterns": ["bad_pattern_1", "bad_pattern_2"]}"#.to_string(),
            banned_patterns: vec!["bad_pattern_1".to_string(), "bad_pattern_2".to_string()],
        };
        let node2 = OntologicalNode {
            id: "node_y".to_string(),
            node_type: "Service".to_string(),
            canonical_name: "ServY".to_string(),
            metadata_json: "{}".to_string(),
            banned_patterns: vec![],
        };

        graph1.insert_node(&pool, node1, 100).await.unwrap();
        graph1.insert_node(&pool, node2, 100).await.unwrap();
        graph1
            .insert_edge(
                &pool,
                OntologicalEdge {
                    source_id: "node_x".to_string(),
                    target_id: "node_y".to_string(),
                    relationship: "depends_on".to_string(),
                    weight: 0.95,
                },
                100,
            )
            .await
            .unwrap();

        // Fresh graph instance rehydrating from SQLite
        let graph2 = LadybugOntologyGraph::new();
        let loaded_nodes = graph2.load_from_db(&pool).await.unwrap();
        assert_eq!(loaded_nodes, 2);

        // Verify loaded nodes and firewall banned patterns were restored
        let firewall_res = graph2
            .check_ontology_compliance("node_x", "testing bad_pattern_1 here", 2)
            .await;
        assert!(firewall_res.is_err());

        let blast = graph2.calculate_blast_radius("node_x", 1).await.unwrap();
        assert_eq!(blast, vec!["node_y".to_string()]);
    }

    #[tokio::test]
    async fn test_ladybug_insert_edge_updates_in_place_and_ignores_empty_banned_patterns() {
        let pool = create_in_memory_sqlite_pool().await.unwrap();
        let graph = LadybugOntologyGraph::new();

        graph
            .insert_node(
                &pool,
                OntologicalNode {
                    id: "n1".to_string(),
                    node_type: "anthropophagy_solution".to_string(),
                    canonical_name: "acme/one".to_string(),
                    metadata_json: "{}".to_string(),
                    banned_patterns: vec!["".to_string(), "   ".to_string(), "forbidden_tok".to_string()],
                },
                100,
            )
            .await
            .unwrap();
        graph
            .insert_node(
                &pool,
                OntologicalNode {
                    id: "n2".to_string(),
                    node_type: "souls_crate".to_string(),
                    canonical_name: "souls_core".to_string(),
                    metadata_json: "{}".to_string(),
                    banned_patterns: vec!["".to_string()],
                },
                100,
            )
            .await
            .unwrap();

        // Repeated insert_edge updates weight in-place without parallel RAM edge duplication
        graph
            .insert_edge(
                &pool,
                OntologicalEdge {
                    source_id: "n1".to_string(),
                    target_id: "n2".to_string(),
                    relationship: "relates_to".to_string(),
                    weight: 0.4,
                },
                100,
            )
            .await
            .unwrap();
        graph
            .insert_edge(
                &pool,
                OntologicalEdge {
                    source_id: "n1".to_string(),
                    target_id: "n2".to_string(),
                    relationship: "relates_to".to_string(),
                    weight: 0.9,
                },
                200,
            )
            .await
            .unwrap();

        let neighbors = graph.get_neighbors("n1").await;
        assert_eq!(neighbors.len(), 1);
        assert!((neighbors[0].weight - 0.9).abs() < 1e-6);

        // Clean candidate passes even when empty banned strings were initially submitted
        graph
            .check_ontology_compliance("n1", "completely clean snippet", 2)
            .await
            .unwrap();
        assert!(graph
            .check_ontology_compliance("n1", "uses forbidden_tok", 2)
            .await
            .is_err());
    }
}
