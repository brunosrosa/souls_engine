//! # repository.rs — Repositório de Persistência SQLite da Cloud Arena
//!
//! Operações atômicas de leitura e escrita para o FrankenSQLite STRICT WAL.

use crate::domain::{
    BenchmarkSnapshot, CanonicalModel, ChampionEntry, DailyEvaluation,
    PricingTelemetrySnapshot, ProfileChampionReport, TaskProfileKind,
};
use crate::error::CloudArenaError;
use sqlx::{Row, SqlitePool};

#[derive(Clone)]
pub struct CloudArenaRepository {
    pool: SqlitePool,
}

impl CloudArenaRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Insere ou atualiza um modelo canônico preservando flags descobertas por outras fontes (ZDR / open-weight).
    pub async fn upsert_canonical_model(&self, m: &CanonicalModel) -> Result<(), CloudArenaError> {
        sqlx::query(
            r#"
            INSERT INTO canonical_models (
                id, display_name, family, developer, context_window,
                supports_tools, supports_structured_outputs, supports_caching, is_multimodal,
                is_open_weight, is_moderated, zdr_available, released_at, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
                display_name = excluded.display_name,
                family = excluded.family,
                developer = excluded.developer,
                context_window = excluded.context_window,
                supports_tools = excluded.supports_tools,
                supports_structured_outputs = excluded.supports_structured_outputs,
                supports_caching = excluded.supports_caching,
                is_multimodal = excluded.is_multimodal,
                is_open_weight = MAX(canonical_models.is_open_weight, excluded.is_open_weight),
                is_moderated = excluded.is_moderated,
                zdr_available = MAX(canonical_models.zdr_available, excluded.zdr_available),
                released_at = COALESCE(excluded.released_at, canonical_models.released_at);
            "#,
        )
        .bind(&m.id)
        .bind(&m.display_name)
        .bind(&m.family)
        .bind(&m.developer)
        .bind(m.context_window)
        .bind(m.supports_tools as i32)
        .bind(m.supports_structured_outputs as i32)
        .bind(m.supports_caching as i32)
        .bind(m.is_multimodal as i32)
        .bind(m.is_open_weight as i32)
        .bind(m.is_moderated as i32)
        .bind(m.zdr_available as i32)
        .bind(m.released_at)
        .bind(&m.created_at)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Insere ou atualiza um alias de modelo.
    pub async fn upsert_model_alias(
        &self,
        alias: &str,
        canonical_id: &str,
        source: &str,
    ) -> Result<(), CloudArenaError> {
        sqlx::query(
            r#"
            INSERT INTO model_aliases (alias, canonical_id, source)
            VALUES (?, ?, ?)
            ON CONFLICT(alias) DO UPDATE SET
                canonical_id = excluded.canonical_id,
                source = excluded.source;
            "#,
        )
        .bind(alias)
        .bind(canonical_id)
        .bind(source)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Grava um snapshot de precificação e telemetria.
    pub async fn record_pricing_snapshot(
        &self,
        s: &PricingTelemetrySnapshot,
    ) -> Result<(), CloudArenaError> {
        sqlx::query(
            r#"
            INSERT INTO pricing_telemetry_snapshots (
                canonical_id, source, prompt_price_per_m, completion_price_per_m,
                cache_read_price_per_m, cache_write_price_per_m,
                original_prompt_price_per_m, original_completion_price_per_m, discount_pct,
                ttft_ms, throughput_tps, recorded_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?);
            "#,
        )
        .bind(&s.canonical_id)
        .bind(&s.source)
        .bind(s.prompt_price_per_m)
        .bind(s.completion_price_per_m)
        .bind(s.cache_read_price_per_m)
        .bind(s.cache_write_price_per_m)
        .bind(s.original_prompt_price_per_m)
        .bind(s.original_completion_price_per_m)
        .bind(s.discount_pct)
        .bind(s.ttft_ms)
        .bind(s.throughput_tps)
        .bind(&s.recorded_at)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Atualiza os sinalizadores de Zero Data Retention (ZDR) dos modelos no catálogo canônico.
    pub async fn mark_zdr_models(
        &self,
        zdr_ids: &std::collections::HashSet<String>,
    ) -> Result<usize, CloudArenaError> {
        sqlx::query("UPDATE canonical_models SET zdr_available = 0;")
            .execute(&self.pool)
            .await?;

        let mut updated = 0usize;
        for cid in zdr_ids {
            let res = sqlx::query("UPDATE canonical_models SET zdr_available = 1 WHERE id = ?;")
                .bind(cid)
                .execute(&self.pool)
                .await?;
            if res.rows_affected() > 0 {
                updated += 1;
            }
        }
        Ok(updated)
    }

    /// Grava um snapshot de benchmarks cognitivos.
    pub async fn record_benchmark_snapshot(
        &self,
        b: &BenchmarkSnapshot,
    ) -> Result<(), CloudArenaError> {
        sqlx::query(
            r#"
            INSERT INTO benchmark_snapshots (
                canonical_id, general_elo, coding_elo, hard_prompts_elo,
                bfcl_score, ifeval_score, gpqa_score, vqa_multimodal_score, recorded_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?);
            "#,
        )
        .bind(&b.canonical_id)
        .bind(b.general_elo)
        .bind(b.coding_elo)
        .bind(b.hard_prompts_elo)
        .bind(b.bfcl_score)
        .bind(b.ifeval_score)
        .bind(b.gpqa_score)
        .bind(b.vqa_multimodal_score)
        .bind(&b.recorded_at)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Grava uma avaliação diária de Pareto de forma idempotente por (modelo, data, perfil).
    pub async fn record_daily_evaluation(
        &self,
        e: &DailyEvaluation,
    ) -> Result<(), CloudArenaError> {
        sqlx::query(
            r#"
            INSERT INTO daily_evaluations (
                canonical_id, evaluation_date, profile_task, composite_score,
                task_blended_cost, roi_index, is_pareto_optimal, pareto_tag
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(canonical_id, evaluation_date, profile_task) DO UPDATE SET
                composite_score = excluded.composite_score,
                task_blended_cost = excluded.task_blended_cost,
                roi_index = excluded.roi_index,
                is_pareto_optimal = excluded.is_pareto_optimal,
                pareto_tag = excluded.pareto_tag;
            "#,
        )
        .bind(&e.canonical_id)
        .bind(&e.evaluation_date)
        .bind(e.profile_task.as_str())
        .bind(e.composite_score)
        .bind(e.task_blended_cost)
        .bind(e.roi_index)
        .bind(e.is_pareto_optimal as i32)
        .bind(e.pareto_tag.as_str())
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Remove snapshots e avaliações anteriores da mesma data para garantir idempotência diária.
    pub async fn clear_daily_snapshots(&self, date: &str) -> Result<(), CloudArenaError> {
        sqlx::query("DELETE FROM daily_evaluations WHERE evaluation_date = ?;")
            .bind(date)
            .execute(&self.pool)
            .await?;

        sqlx::query("DELETE FROM benchmark_snapshots WHERE recorded_at = ?;")
            .bind(date)
            .execute(&self.pool)
            .await?;

        sqlx::query("DELETE FROM pricing_telemetry_snapshots WHERE recorded_at = ?;")
            .bind(date)
            .execute(&self.pool)
            .await?;

        Ok(())
    }

    /// Obtém a data do último snapshot gravado.
    pub async fn get_last_sync_date(&self) -> Result<Option<String>, CloudArenaError> {
        let row = sqlx::query("SELECT MAX(evaluation_date) as last_date FROM daily_evaluations;")
            .fetch_optional(&self.pool)
            .await?;

        if let Some(r) = row {
            let last_date: Option<String> = r.try_get("last_date").ok().flatten();
            return Ok(last_date);
        }
        Ok(None)
    }

    /// Obtém todos os aliases cadastrados.
    pub async fn get_model_aliases(&self) -> Result<Vec<(String, String)>, CloudArenaError> {
        let rows = sqlx::query("SELECT alias, canonical_id FROM model_aliases;")
            .fetch_all(&self.pool)
            .await?;

        let mut list = Vec::new();
        for r in rows {
            let alias: String = r.get("alias");
            let canonical_id: String = r.get("canonical_id");
            list.push((alias, canonical_id));
        }
        Ok(list)
    }

    /// Obtém os campeões de um perfil para a data mais recente.
    pub async fn get_champions(
        &self,
        profile: TaskProfileKind,
        date: &str,
    ) -> Result<ProfileChampionReport, CloudArenaError> {
        let rows = sqlx::query(
            r#"
            SELECT 
                de.canonical_id,
                cm.display_name,
                de.composite_score,
                de.task_blended_cost,
                de.roi_index,
                de.pareto_tag,
                cm.context_window,
                (SELECT CASE
                    WHEN pts.source LIKE '%nous%' THEN 'nous'
                    WHEN pts.source LIKE '%openrouter%' THEN 'openrouter'
                    ELSE pts.source
                 END
                 FROM pricing_telemetry_snapshots pts
                 WHERE pts.canonical_id = de.canonical_id
                   AND pts.recorded_at = de.evaluation_date
                   AND pts.source != 'nous_portal_batch'
                 ORDER BY CASE WHEN pts.source = 'nous_portal' THEN 0 WHEN pts.source LIKE '%nous%' THEN 1 ELSE 2 END, pts.id DESC LIMIT 1) as best_provider,
                (SELECT throughput_tps FROM pricing_telemetry_snapshots pts 
                 WHERE pts.canonical_id = de.canonical_id
                   AND pts.recorded_at = de.evaluation_date
                   AND pts.source != 'nous_portal_batch'
                 ORDER BY CASE WHEN pts.source = 'nous_portal' THEN 0 WHEN pts.source LIKE '%nous%' THEN 1 ELSE 2 END, pts.id DESC LIMIT 1) as tps
            FROM daily_evaluations de
            JOIN canonical_models cm ON cm.id = de.canonical_id
            WHERE de.profile_task = ? AND de.evaluation_date = ?
            ORDER BY de.composite_score DESC;
            "#,
        )
        .bind(profile.as_str())
        .bind(date)
        .fetch_all(&self.pool)
        .await?;

        let mut leader = None;
        let mut best_val = None;
        let mut ultra_low = None;

        for r in rows {
            let canonical_id: String = r.get("canonical_id");
            let display_name: String = r.get("display_name");
            let composite_score: f64 = r.get("composite_score");
            let blended_cost: f64 = r.get("task_blended_cost");
            let roi_index: f64 = r.get("roi_index");
            let pareto_tag_str: String = r.get("pareto_tag");
            let context_window: i64 = r.get("context_window");
            let raw_provider: String = r.try_get("best_provider").unwrap_or_else(|_| "openrouter".to_string());
            let provider = normalize_hermes_provider_slug(&raw_provider);
            let throughput_tps: Option<f64> = r.try_get("tps").ok();

            let entry = ChampionEntry {
                canonical_id,
                display_name,
                provider,
                composite_score,
                blended_cost,
                roi_index,
                throughput_tps,
                context_window,
            };

            match pareto_tag_str.as_str() {
                "Leader" => {
                    if leader.is_none() {
                        leader = Some(entry);
                    }
                }
                "BestValue" => {
                    if best_val.is_none() {
                        best_val = Some(entry);
                    }
                }
                "UltraLowCost" if ultra_low.is_none() => {
                    ultra_low = Some(entry);
                }
                _ => {}
            }
        }

        Ok(ProfileChampionReport {
            profile,
            quality_leader: leader,
            best_value: best_val,
            ultra_low_cost: ultra_low,
        })
    }

    /// Obtém a data mais recente com avaliações gravadas no banco SQLite STRICT.
    pub async fn get_latest_evaluation_date(&self) -> Result<Option<String>, CloudArenaError> {
        let row = sqlx::query(
            "SELECT MAX(evaluation_date) as latest_date FROM daily_evaluations WHERE composite_score > 0.0;"
        )
        .fetch_optional(&self.pool)
        .await?;

        if let Some(r) = row {
            let latest: Option<String> = r.try_get("latest_date").ok().flatten();
            Ok(latest)
        } else {
            Ok(None)
        }
    }
}

/// Normaliza fontes internas de snapshot para slugs de gateway aceitos pelo Hermes Agent.
fn normalize_hermes_provider_slug(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    if lower.contains("nous") {
        "nous".to_string()
    } else if lower.is_empty() || lower.contains("openrouter") {
        "openrouter".to_string()
    } else {
        lower
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_hermes_provider_slug() {
        assert_eq!(normalize_hermes_provider_slug("Nous Portal"), "nous");
        assert_eq!(normalize_hermes_provider_slug("openrouter_api"), "openrouter");
        assert_eq!(normalize_hermes_provider_slug(""), "openrouter");
        assert_eq!(normalize_hermes_provider_slug("   "), "openrouter");
        assert_eq!(normalize_hermes_provider_slug("deepseek"), "deepseek");
    }

    #[tokio::test]
    async fn test_migrations_and_deals_zdr_persistence() {
        let pool = SqlitePool::connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite");
        crate::storage::migrations::run_migrations(&pool)
            .await
            .expect("run migrations");
        // Idempotent second call
        crate::storage::migrations::run_migrations(&pool)
            .await
            .expect("idempotent migrations");

        let repo = CloudArenaRepository::new(pool.clone());
        repo.upsert_canonical_model(&CanonicalModel {
            id: "tencent/hy4".to_string(),
            display_name: "Tencent: Hy4".to_string(),
            family: "hy".to_string(),
            developer: "tencent".to_string(),
            context_window: 1_048_576,
            supports_tools: true,
            supports_structured_outputs: true,
            supports_caching: true,
            is_multimodal: true,
            is_open_weight: true,
            is_moderated: false,
            zdr_available: false,
            released_at: Some(1793766031),
            created_at: "2026-12-14".to_string(),
        })
        .await
        .expect("upsert model");

        repo.record_pricing_snapshot(&PricingTelemetrySnapshot {
            canonical_id: "tencent/hy4".to_string(),
            source: "nous_portal".to_string(),
            prompt_price_per_m: 0.1668,
            completion_price_per_m: 0.5002,
            cache_read_price_per_m: 0.0084,
            cache_write_price_per_m: 0.2085,
            original_prompt_price_per_m: Some(0.8340),
            original_completion_price_per_m: Some(2.5010),
            discount_pct: Some(80.0),
            ttft_ms: Some(450.0),
            throughput_tps: Some(85.0),
            recorded_at: "2026-12-14".to_string(),
        })
        .await
        .expect("record pricing");

        let mut zdr_set = std::collections::HashSet::new();
        zdr_set.insert("tencent/hy4".to_string());
        let updated = repo.mark_zdr_models(&zdr_set).await.expect("mark zdr");
        assert_eq!(updated, 1);

        let row = sqlx::query(
            "SELECT cm.is_open_weight, cm.zdr_available, cm.released_at, pts.discount_pct
             FROM canonical_models cm
             JOIN pricing_telemetry_snapshots pts ON pts.canonical_id = cm.id
             WHERE cm.id = 'tencent/hy4';",
        )
        .fetch_one(&pool)
        .await
        .expect("fetch persisted");
        assert_eq!(row.get::<i64, _>("is_open_weight"), 1);
        assert_eq!(row.get::<i64, _>("zdr_available"), 1);
        assert_eq!(row.get::<Option<i64>, _>("released_at"), Some(1793766031));
        assert_eq!(row.get::<Option<f64>, _>("discount_pct"), Some(80.0));
    }
}
