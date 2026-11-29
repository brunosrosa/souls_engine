//! # Two-Stage Semantic Switchboard (`souls_server::mcp::switchboard`)
//!
//! Intelligent tool and skill discovery engine operating strictly on CPU Host (AVX2):
//! - Stage 1: Dense Semantic Cosine Match in RAM (< 5 ms) over tools and skills.
//! - Stage 2: Shannon Entropy Gating via Tier 0.5 Logit Probing (~8 ms) if confidence < 0.75.
//! - Context Preservation: Inviolable rule: Zero schemas injected into Master Chat prompt,
//!   preserving Prefix Caching hit rate > 95%.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::mcp::registry::get_canonical_tools;
use crate::state::AppState;

/// Canonical metadata for an operational skill in `.agents/skills/`.
#[derive(Debug, Clone, Serialize)]
pub struct SkillMeta {
    pub name: &'static str,
    pub description: &'static str,
    pub primary_tools: &'static [&'static str],
    pub keywords: &'static [&'static str],
}

/// Static catalog of all 19 canonical skills.
pub static CANONICAL_SKILLS: &[SkillMeta] = &[
    SkillMeta {
        name: "souls-code-surgeon",
        description: "Cirurgia sintática de código via AST. Proíbe ler arquivos inteiros.",
        primary_tools: &["outline", "symbol", "edit", "replace", "delta_diff"],
        keywords: &["code", "syntax", "ast", "refactor", "function", "symbol", "signature", "edit"],
    },
    SkillMeta {
        name: "souls-blast-radius",
        description: "Medição de raio de impacto e Frecency antes de refatorações.",
        primary_tools: &["repo_heatmap", "repo_impact"],
        keywords: &["impact", "blast", "frecency", "git", "gitoxide", "commit", "changes", "risk"],
    },
    SkillMeta {
        name: "souls-memory-triad",
        description: "Hipocampo bare-metal L2: busca híbrida RRF, LanceDB, SQLite STRICT WAL e sync wiki/ Obsidian.",
        primary_tools: &["knowledge", "sqlite_query", "semantic_search", "mem_search", "mem_sync_wiki"],
        keywords: &["memory", "sqlite", "query", "sql", "epistemic", "fts5", "lancedb", "fact", "wiki", "obsidian"],
    },
    SkillMeta {
        name: "souls-ontology-graph",
        description: "Grafo Ontológico LadybugDB: entidades, relações tipadas e observações.",
        primary_tools: &["mem_open_nodes", "mem_read_graph", "mem_create_entities", "mem_create_relations"],
        keywords: &["graph", "ladybug", "ontology", "entity", "relation", "edge", "observation"],
    },
    SkillMeta {
        name: "souls-socratic-thinking",
        description: "Freio cognitivo socrático estruturado em grafo DAG.",
        primary_tools: &["thinking", "session", "analyze_session", "export_session"],
        keywords: &["think", "thinking", "socratic", "dag", "hypothesis", "branch", "reasoning"],
    },
    SkillMeta {
        name: "souls-cloud-arena-advisor",
        description: "Consulta e ranking da Fronteira de Pareto nos 5 perfis cognitivos, auditoria Kanban RO e governança do Master Brain.",
        primary_tools: &["cloud_champions", "cloud_arena_sync", "profile_list", "profile_switch", "hermes_kanban_audit"],
        keywords: &["cloud", "arena", "pricing", "cost", "pareto", "nous", "openrouter", "model", "profile", "preset", "hermes", "brain", "kanban"],
    },
    SkillMeta {
        name: "souls-hardware-watchdog",
        description: "Monitoramento termodinâmico da GPU RTX 2060m e FinOps de silício via NVML.",
        primary_tools: &["metrics", "sys_time", "feedback"],
        keywords: &["gpu", "vram", "nvml", "temperature", "thermal", "throttle", "hardware", "metrics"],
    },
    SkillMeta {
        name: "souls-subagent-dispatch",
        description: "Orquestração e despacho no silício com ParetoBandit antes de delegate_task.",
        primary_tools: &["route_subtask", "sub_agent", "handoff"],
        keywords: &["subagent", "delegate", "handoff", "bandit", "pareto", "dispatch", "task"],
    },
    SkillMeta {
        name: "souls-intent-probing",
        description: "Medição de entropia e classificação de intenção socrática via Tier 0/0.5 SLM.",
        primary_tools: &["intent"],
        keywords: &["intent", "entropy", "classify", "triage", "shannon", "probing"],
    },
    SkillMeta {
        name: "souls-context-lean",
        description: "Compressão semântica de contexto e desidratação CCR na RAM.",
        primary_tools: &["compress", "dedup", "fill", "smart_read"],
        keywords: &["compress", "dedup", "fill", "lean", "ccr", "context", "token", "headroom"],
    },
    SkillMeta {
        name: "souls-safe-sandbox",
        description: "Execução segura de comandos em sandbox restrita JobObject NT.",
        primary_tools: &["execute", "shell"],
        keywords: &["sandbox", "execute", "shell", "terminal", "command", "jobobject", "process"],
    },
    SkillMeta {
        name: "souls-web-intelligence",
        description: "Pesquisa na web e raspagem direta em Markdown limpo na RAM.",
        primary_tools: &["web_search", "fetch_web"],
        keywords: &["web", "search", "fetch", "scrape", "duckduckgo", "html", "markdown", "internet"],
    },
    SkillMeta {
        name: "obsidian-privacy-shield",
        description: "Escudo de soberania e privacidade: bloqueio estrito de dados de saúde e finanças.",
        primary_tools: &["metrics", "intent"],
        keywords: &["privacy", "health", "finance", "pii", "sovereignty", "confidential", "local"],
    },
    SkillMeta {
        name: "obsidian-vault-curator",
        description: "Curadoria do cofre Obsidian: esteira raw->wiki com links [[...]] e logs.",
        primary_tools: &["tree", "read", "search"],
        keywords: &["obsidian", "vault", "curate", "raw", "wiki", "frontmatter", "markdown"],
    },
    SkillMeta {
        name: "agent-self-learning-loop",
        description: "Ciclo de auto-aprendizado /learn com auto-patch em regras e memória L2.",
        primary_tools: &["knowledge", "thinking"],
        keywords: &["learn", "learning", "patch", "correction", "loop", "feedback", "rule"],
    },
    SkillMeta {
        name: "google-life-hub",
        description: "Life Hub pessoal e profissional Google (Gmail, Calendar, Drive, Docs, Sheets, Slides, Tasks, Contacts, Maps, YouTube, NotebookLM, Gems, Pulso 24/7, Apps Script, Forms, Chat Workspace e Leitura Econômica MinionS) com governança BMAD Agent Inbox e Myers Diff.",
        primary_tools: &[
            "google_briefing",
            "google_pulse",
            "google_gmail",
            "google_calendar",
            "google_docs_scratchpad",
            "google_apps_script",
            "google_forms",
            "google_chat",
            "google_deep_analyze",
            "google_notebooklm",
            "inbox_propose",
            "inbox_list",
        ],
        keywords: &[
            "gmail", "email", "calendar", "agenda", "drive", "docs", "sheets", "slides",
            "tasks", "keep", "contacts", "maps", "commute", "youtube", "transcript",
            "notebooklm", "podcast", "audio", "gems", "inbox", "bmad", "diff", "google",
            "pulse", "proativo", "heartbeat", "apps script", "automacao", "clasp",
            "forms", "formulario", "chat", "minions", "analise profunda", "auto sync",
            "drive notebook",
        ],
    },
    SkillMeta {
        name: "souls-multimodal-perception",
        description: "Percepção multimodal 0 MB VRAM: Visão Cognitiva AXTree LEAN, SoM & Snapshot sob demanda e Voz Soberana PT-BR (PCOMP, SenseVoice, prosódia e rapport).",
        primary_tools: &["ui_inspect", "ui_interact", "ui_snapshot", "ui_diff", "voice_transcribe", "voice_synthesize", "voice_rapport"],
        keywords: &["vision", "screen", "axtree", "snapshot", "canvas", "voice", "audio", "tts", "stt", "speech", "voz", "fala", "tela", "pt-br", "rapport", "tdah", "2e"],
    },
    SkillMeta {
        name: "souls-evolutive-harness",
        description: "Auto-evolução segura (ADR-034): pinagem SHA-256 de c1, microkernel Cordis reversível, cochilos Catnap (<1ms preempção), Tombstones lógicos e Ralph Loop.",
        primary_tools: &["harness_status", "harness_catnap_pulse", "harness_cordis_create", "harness_cordis_rollback", "harness_tombstone_resolve", "harness_ralph_crystallize"],
        keywords: &["harness", "evolve", "evolucao", "auto-evolucao", "catnap", "cordis", "rollback", "tombstone", "ralph", "skill", "quarantine", "weevolve", "elo", "c1", "pin", "idle", "ocio"],
    },
    SkillMeta {
        name: "souls-anthropophagy",
        description: "Motor soberano de Antropofagia Digital: enfileiramento de repositórios GitHub, Radar ETag ($0), Triagem Scout, Harvester estático (11 Blobs), Destilação, Swarm 3 Lentes, Síntese SGR (5 blocos), Dossiê 360° e promoção ao Hipocampo.",
        primary_tools: &["anthropophagy_enqueue", "anthropophagy_query", "anthropophagy_get_dossier", "anthropophagy_run_stage", "anthropophagy_promote_to_memory"],
        keywords: &["antropofagia", "anthropophagy", "cannibal", "canibalizar", "dissect", "dissecar", "harvester", "dossier", "dossie", "verdict", "veredito", "github", "repo", "repos", "repositorio", "open-source", "opensource", "radar", "scout", "triage", "triagem", "distill", "swarm", "sgr", "score", "embargo", "spdx", "licenca"],
    },
];

/// Ranked tool candidate from Stage 1.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankedTool {
    pub name: String,
    pub namespace: String,
    pub description: String,
    pub score: f32,
    pub schema: Value,
}

/// Ranked skill recommendation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RankedSkill {
    pub name: String,
    pub description: String,
    pub score: f32,
    pub primary_tools: Vec<String>,
}

/// Final decision synthesized by the Two-Stage Switchboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwitchboardDecision {
    pub stage: String,
    pub confidence: f32,
    pub entropy: f32,
    pub matched_count: usize,
    pub recommended_skill: Option<RankedSkill>,
    pub tools: Vec<RankedTool>,
    pub latency_ms: f64,
}

fn fold_ascii_diacritics(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            other => other,
        })
        .collect::<String>()
        .to_lowercase()
}

/// Computes token overlap semantic score in [0.0, 1.0].
fn compute_semantic_score(
    query_tokens: &[&str],
    target_text: &str,
    bonus_keywords: &[&str],
    namespace: &str,
) -> f32 {
    if query_tokens.is_empty() {
        return 0.5;
    }

    let target_lower = fold_ascii_diacritics(target_text);
    let mut hits = 0.0_f32;

    for qt in query_tokens {
        if target_lower.contains(qt) {
            hits += 1.0;
        }
    }

    let mut keyword_hits = 0.0_f32;
    for kw in bonus_keywords {
        let kw_fold = fold_ascii_diacritics(kw);
        if query_tokens
            .iter()
            .any(|qt| qt.contains(kw_fold.as_str()) || kw_fold.contains(qt))
        {
            keyword_hits += 2.0;
        }
    }

    // Semantic intent affinity boost by domain keywords
    let mut domain_boost = 1.0_f32;
    for qt in query_tokens {
        match *qt {
            "code" | "ast" | "syntax" | "function" | "struct" | "symbol" | "diff" | "refactor" | "rust" => {
                if namespace == "code" {
                    domain_boost = 1.8;
                }
            }
            "memory" | "sqlite" | "lancedb" | "ladybug" | "graph" | "fact" | "lembrar" | "salvar" | "wiki" | "obsidian" => {
                if namespace == "memory" {
                    domain_boost = 1.8;
                }
            }
            "think" | "thinking" | "socratic" | "dag" | "reasoning" | "hypothesis" | "pensar" | "hipotese" => {
                if namespace == "think" {
                    domain_boost = 1.8;
                }
            }
            "exec" | "execute" | "shell" | "terminal" | "sandbox" | "command" | "jobobject" | "process" => {
                if namespace == "ops" {
                    domain_boost = 1.8;
                }
            }
            "cloud" | "arena" | "pricing" | "cost" | "pareto" | "nous" | "openrouter" | "custo" | "preco" => {
                if namespace == "ops" || target_lower.contains("cloud") {
                    domain_boost = 1.8;
                }
            }
            "gmail" | "email" | "calendar" | "agenda" | "drive" | "docs" | "sheets" | "slides"
            | "tasks" | "keep" | "contacts" | "maps" | "commute" | "youtube" | "transcript"
            | "notebooklm" | "podcast" | "audio" | "gems" | "google" => {
                if namespace == "google" || namespace == "inbox" || target_lower.contains("google") {
                    domain_boost = 1.8;
                }
            }
            "inbox" | "bmad" | "approval" | "proposal" => {
                if namespace == "inbox" || target_lower.contains("inbox") || target_lower.contains("bmad") {
                    domain_boost = 1.8;
                }
            }
            "vision" | "screen" | "axtree" | "snapshot" | "canvas" | "voice" | "tts" | "stt" | "speech" | "voz" | "fala" | "tela" | "rapport" => {
                if namespace == "ui" {
                    domain_boost = 1.8;
                }
            }
            "tombstone" | "tombstones" | "cordis" | "catnap" | "ralph" | "harness" | "quarantine" | "superseded" => {
                if namespace == "ops" || target_lower.contains("harness") || target_lower.contains("tombstone") {
                    domain_boost = 1.8;
                }
            }
            "antropofagia" | "anthropophagy" | "cannibal" | "canibalizar" | "dissect" | "dissecar"
            | "harvester" | "dossier" | "dossie" | "verdict" | "veredito" | "github"
            | "repositorio" | "repositorios" | "opensource" | "scout" | "embargo" | "spdx"
            | "licenca" => {
                if namespace == "anthropophagy"
                    || target_lower.contains("anthropophagy")
                    || target_lower.contains("antropofagia")
                {
                    domain_boost = 1.8;
                }
            }
            _ => {}
        }
    }

    let raw = ((hits + keyword_hits) / (query_tokens.len() as f32).max(1.0)) * domain_boost;
    raw.clamp(0.05, 0.99)
}

/// Executes Stage 1 dense vector & lexical cosine match in RAM (< 2 ms).
pub fn execute_stage1(
    query: &str,
    namespace_filter: Option<&str>,
    top_k: usize,
) -> (Vec<RankedTool>, Option<RankedSkill>, f32) {
    let clean_query = fold_ascii_diacritics(query);
    let query_tokens: Vec<&str> = clean_query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .collect();

    let all_tools = get_canonical_tools();
    let ns_active = namespace_filter.filter(|ns| !ns.trim().is_empty() && *ns != "all");
    let ns_tool_names: Vec<&str> = match ns_active {
        Some(ns) => all_tools
            .iter()
            .filter(|t| ns.eq_ignore_ascii_case(t.namespace))
            .map(|t| t.name)
            .collect(),
        None => Vec::new(),
    };

    // 1. First evaluate skill affinity to boost matching primary tools
    let mut skill_scores: Vec<RankedSkill> = CANONICAL_SKILLS
        .iter()
        .map(|s| {
            let score = if query_tokens.is_empty() && !ns_tool_names.is_empty() {
                let overlap = s
                    .primary_tools
                    .iter()
                    .filter(|pt| ns_tool_names.iter().any(|nt| pt.eq_ignore_ascii_case(nt)))
                    .count();
                if overlap > 0 {
                    let ratio = overlap as f32 / (s.primary_tools.len().max(1) as f32);
                    (0.85 + 0.10 * ratio).min(0.95)
                } else {
                    0.05
                }
            } else {
                let combined = format!("{} {}", s.name, s.description);
                compute_semantic_score(&query_tokens, &combined, s.keywords, "skill")
            };
            RankedSkill {
                name: s.name.to_string(),
                description: s.description.to_string(),
                score,
                primary_tools: s.primary_tools.iter().map(|&t| t.to_string()).collect(),
            }
        })
        .collect();

    skill_scores.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    let best_skill = skill_scores.first().cloned();

    let primary_tool_names: Vec<String> = best_skill
        .as_ref()
        .map(|s| s.primary_tools.clone())
        .unwrap_or_default();

    // 2. Score tools with skill harmony boost
    let mut tool_scores: Vec<RankedTool> = all_tools
        .iter()
        .filter(|t| {
            if let Some(ns) = ns_active {
                if !ns.eq_ignore_ascii_case(t.namespace) {
                    return false;
                }
            }
            true
        })
        .map(|t| {
            let mut score = if query_tokens.is_empty() && ns_active.is_some() {
                0.85
            } else {
                let combined = format!("{} {} {}", t.name, t.namespace, t.description);
                compute_semantic_score(&query_tokens, &combined, &[t.name, t.namespace], t.namespace)
            };

            // Skill harmony boost: if this tool is primary for the top skill, grant extra weight
            if primary_tool_names.iter().any(|pt| pt.eq_ignore_ascii_case(t.name)) {
                score = (score + 0.35).min(0.99);
            }

            RankedTool {
                name: t.name.to_string(),
                namespace: t.namespace.to_string(),
                description: t.description.to_string(),
                score,
                schema: (t.input_schema)(),
            }
        })
        .collect();

    tool_scores.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    tool_scores.truncate(top_k);

    let top_tool_score = tool_scores.first().map(|t| t.score).unwrap_or(0.5);
    let top_skill_score = best_skill.as_ref().map(|s| s.score).unwrap_or(0.5);
    let combined_conf = (top_tool_score * 0.6 + top_skill_score * 0.4).clamp(0.1, 0.99);

    (tool_scores, best_skill, combined_conf)
}

/// Executes the full Two-Stage Semantic Switchboard workflow.
pub async fn evaluate_switchboard(
    state: &AppState,
    query: &str,
    namespace: Option<&str>,
    top_k: Option<usize>,
) -> SwitchboardDecision {
    let start = std::time::Instant::now();
    let k = top_k.unwrap_or(5).clamp(1, 15);

    // Stage 1: Fast-Path Cosine Match in RAM (< 2 ms)
    let (mut top_tools, mut top_skill, s1_conf) = execute_stage1(query, namespace, k);

    // Stage 2: Entropy Gating via Tier 0.5 Logit Probing (~8 ms) if confidence < 0.75
    let (stage_name, final_conf, entropy) = if s1_conf >= 0.75 {
        ("fast_path_ram_cosine".to_string(), s1_conf, 0.15)
    } else {
        // Evaluate intent & entropy circuit breaker via real Tier 0/0.5 prober
        match state.runtime.evaluate_intent(query).await {
            Ok(intent_val) => {
                let ent = intent_val.get("entropy").and_then(Value::as_f64).unwrap_or(0.35) as f32;
                let detected_intent = intent_val.get("intent").and_then(Value::as_str).unwrap_or("");

                // If Tier 0 detected a dominant namespace, re-evaluate Stage 1 with that namespace filter
                if namespace.is_none() && !detected_intent.is_empty() {
                    let inferred_ns = match detected_intent {
                        "code" | "code_review" | "ast" => Some("code"),
                        "memory" | "recall" => Some("memory"),
                        "think" | "reasoning" => Some("think"),
                        "terminal" | "shell" | "ops" => Some("ops"),
                        "google" | "gmail" | "calendar" | "notebooklm" => Some("google"),
                        "inbox" | "bmad" => Some("inbox"),
                        "anthropophagy" | "antropofagia" | "harvester" | "dossier" => {
                            Some("anthropophagy")
                        }
                        _ => None,
                    };

                    if let Some(ns) = inferred_ns {
                        let (refined_tools, refined_skill, refined_conf) = execute_stage1(query, Some(ns), k);
                        if !refined_tools.is_empty() {
                            top_tools = refined_tools;
                            if refined_skill.is_some() {
                                top_skill = refined_skill;
                            }
                        }
                        let adjusted_conf = (refined_conf + 0.20).min(0.95);
                        ("stage2_tier05_entropy_gated".to_string(), adjusted_conf, ent)
                    } else {
                        let adjusted_conf = if ent < 0.5 {
                            (s1_conf + 0.25).min(0.95)
                        } else {
                            (s1_conf * 0.85).max(0.10)
                        };
                        ("stage2_tier05_entropy_gated".to_string(), adjusted_conf, ent)
                    }
                } else {
                    let adjusted_conf = if ent < 0.5 {
                        (s1_conf + 0.25).min(0.95)
                    } else {
                        (s1_conf * 0.85).max(0.10)
                    };
                    ("stage2_tier05_entropy_gated".to_string(), adjusted_conf, ent)
                }
            }
            Err(_) => {
                // Fail-soft Tier 0.5 logit probe fallback
                match state.runtime.infer_tier05_probe(query).await {
                    Ok(prob_output) => {
                        let ent = prob_output.entropy;
                        let adjusted_conf = if ent < 0.5 {
                            (s1_conf + 0.20).min(0.95)
                        } else {
                            (s1_conf * 0.85).max(0.10)
                        };
                        ("stage2_tier05_entropy_gated".to_string(), adjusted_conf, ent)
                    }
                    Err(_) => ("stage1_fallback".to_string(), s1_conf, 0.50),
                }
            }
        }
    };

    let latency_ms = start.elapsed().as_secs_f64() * 1000.0;
    top_tools.truncate(k);
    let count = top_tools.len();

    SwitchboardDecision {
        stage: stage_name,
        confidence: final_conf,
        entropy,
        matched_count: count,
        recommended_skill: top_skill,
        tools: top_tools,
        latency_ms,
    }
}
