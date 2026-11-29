//! Batch & Single-Repo Orchestrator with pre-flight FinOps estimation,
//! concurrency semaphores, budget caps, cooperative cancellation, and live SSE emission.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use chrono::Utc;
use souls_protocol::{
    AnthropophagyRepoSummaryDto, AnthropophagyRunRecordDto, AnthropophagySseEvent,
    AnthropophagyStage, BatchCostEstimateDto, BatchRunRequestDto, PipelineStatus,
    PromptOverridesDto, RunTargetStage, ScoringWeightsDto, StageModelBindingDto,
    StageModelMatrixDto, StageModelSlot, StagePreset, StrategicFocusConfigDto,
};
use tokio::sync::Semaphore;

use crate::config::AnthropophagyConfigStore;
use crate::distiller::run_distillation_for_repo;
use crate::error::AnthropophagyError;
use crate::harvester::HarvesterEngine;
use crate::ports::{AnthropophagyEventSink, AnthropophagyLlmPort, StageUsageTotals};
use crate::radar::GitHubRadarClient;
use crate::scout::run_scout_for_repo;
use crate::store::AnthropophagyStore;
use crate::swarm::run_swarm_for_repo;
use crate::synthesizer::run_synthesizer_for_repo;

/// Coordinates execution across all 5 Anthropophagy stages respecting HITL gates and FinOps caps.
#[derive(Clone)]
pub struct AnthropophagyOrchestrator {
    pub store: AnthropophagyStore,
    pub config: AnthropophagyConfigStore,
    pub harvester: HarvesterEngine,
    pub radar: GitHubRadarClient,
    pub llm: Arc<dyn AnthropophagyLlmPort>,
    pub events: Arc<dyn AnthropophagyEventSink>,
}

impl AnthropophagyOrchestrator {
    /// Creates a new orchestrator wired with store, configs, static harvester, radar, LLM port, and event sink.
    pub fn new(
        store: AnthropophagyStore,
        config: AnthropophagyConfigStore,
        harvester: HarvesterEngine,
        radar: GitHubRadarClient,
        llm: Arc<dyn AnthropophagyLlmPort>,
        events: Arc<dyn AnthropophagyEventSink>,
    ) -> Self {
        Self {
            store,
            config,
            harvester,
            radar,
            llm,
            events,
        }
    }

    async fn resolve_target_repos(
        &self,
        req: &BatchRunRequestDto,
    ) -> Result<Vec<AnthropophagyRepoSummaryDto>, AnthropophagyError> {
        let all = self
            .store
            .list_repo_summaries(req.batch_id.as_deref(), req.status_filter)
            .await?;

        if !req.project_names.is_empty() {
            let wanted: std::collections::HashSet<&str> =
                req.project_names.iter().map(String::as_str).collect();
            return Ok(all
                .into_iter()
                .filter(|r| wanted.contains(r.project_name.as_str()))
                .collect());
        }

        // Filter to actionable repositories for the requested target_stage
        Ok(all
            .into_iter()
            .filter(|r| is_eligible_for_target(r.pipeline_status, req.target_stage))
            .collect())
    }

    /// Computes a pre-flight token & FinOps USD cost estimate before launching a run.
    pub async fn estimate_batch_cost(
        &self,
        req: &BatchRunRequestDto,
    ) -> Result<BatchCostEstimateDto, AnthropophagyError> {
        let repos = self.resolve_target_repos(req).await?;
        let matrix = self.config.load_stage_models()?;

        let mut estimated_input_tokens = 0u64;
        let mut estimated_output_tokens = 0u64;
        let mut min_total = 0.0f64;
        let mut max_total = 0.0f64;

        for repo in &repos {
            let (in_tok, out_tok, min_cost, max_cost) =
                estimate_repo_cost_for_target(repo.pipeline_status, req.target_stage, matrix.active_preset);
            estimated_input_tokens = estimated_input_tokens.saturating_add(in_tok);
            estimated_output_tokens = estimated_output_tokens.saturating_add(out_tok);
            min_total += min_cost;
            max_total += max_cost;
        }

        let expected_cache_hit_ratio = if estimated_input_tokens > 10_000 {
            0.70
        } else {
            0.0
        };

        Ok(BatchCostEstimateDto {
            repos_matched: repos.len(),
            estimated_input_tokens,
            estimated_output_tokens,
            expected_cache_hit_ratio,
            estimated_min_cost_usd: round_4(min_total),
            estimated_max_cost_usd: round_4(max_total),
            active_preset: matrix.active_preset,
        })
    }

    /// Executes a single or batch run up to `req.target_stage`, honoring concurrency,
    /// cooperative cancellation, and `max_batch_cost_usd`.
    pub async fn execute_run(
        &self,
        run_id: String,
        req: BatchRunRequestDto,
        cancel_flag: Arc<AtomicBool>,
    ) -> Result<AnthropophagyRunRecordDto, AnthropophagyError> {
        let matrix = self.config.load_stage_models()?;
        let weights = self.config.load_scoring_weights()?;
        let focus = self.config.load_strategic_focus()?;
        let overrides = self.config.load_prompt_overrides()?;

        let repos = self.resolve_target_repos(&req).await?;
        let batch_id = req.batch_id.clone().unwrap_or_else(|| {
            repos
                .first()
                .map(|r| r.batch_id.clone())
                .unwrap_or_else(|| "ad_hoc".to_string())
        });
        let max_budget_usd = req
            .max_batch_cost_usd
            .unwrap_or(matrix.default_max_batch_cost_usd)
            .max(0.0);
        let concurrency = req
            .max_concurrency
            .unwrap_or(matrix.default_concurrency)
            .clamp(1, 8);

        let started_at = Utc::now().timestamp();
        let initial_record = AnthropophagyRunRecordDto {
            run_id: run_id.clone(),
            batch_id: batch_id.clone(),
            target_stage: req.target_stage,
            status: "running".to_string(),
            repos_total: repos.len(),
            repos_completed: 0,
            repos_failed: 0,
            input_tokens: 0,
            cached_input_tokens: 0,
            output_tokens: 0,
            total_cost_usd: 0.0,
            max_budget_usd,
            started_at,
            finished_at: None,
        };
        self.store.record_run_start(&initial_record).await?;

        self.events.emit(AnthropophagySseEvent::RunStarted {
            run_id: run_id.clone(),
            batch_id: batch_id.clone(),
            repos_total: repos.len(),
            target_stage: req.target_stage,
            max_budget_usd,
        });

        let sem = Arc::new(Semaphore::new(concurrency));
        let budget_exceeded = Arc::new(AtomicBool::new(false));
        let completed_count = Arc::new(AtomicUsize::new(0));
        let failed_count = Arc::new(AtomicUsize::new(0));
        let in_tokens = Arc::new(AtomicU64::new(0));
        let cached_tokens = Arc::new(AtomicU64::new(0));
        let out_tokens = Arc::new(AtomicU64::new(0));
        // Store cost as micro-dollars (1e-6 USD) atomically
        let spent_micro_usd = Arc::new(AtomicU64::new(0));

        let mut handles = Vec::with_capacity(repos.len());

        for repo in repos {
            if cancel_flag.load(Ordering::SeqCst) || budget_exceeded.load(Ordering::SeqCst) {
                break;
            }

            let permit = sem
                .clone()
                .acquire_owned()
                .await
                .map_err(|e| AnthropophagyError::Subprocess(format!("Semaphore closed: {e}")))?;

            if cancel_flag.load(Ordering::SeqCst) {
                drop(permit);
                break;
            }
            let current_spent = spent_micro_usd.load(Ordering::SeqCst) as f64 / 1_000_000.0;
            if max_budget_usd > 0.0 && current_spent >= max_budget_usd {
                if !budget_exceeded.swap(true, Ordering::SeqCst) {
                    self.events.emit(AnthropophagySseEvent::BudgetCapReached {
                        run_id: run_id.clone(),
                        spent_usd: round_4(current_spent),
                        max_budget_usd,
                    });
                }
                drop(permit);
                break;
            }

            let orch = self.clone();
            let run_id_cloned = run_id.clone();
            let matrix_c = matrix.clone();
            let weights_c = weights.clone();
            let focus_c = focus.clone();
            let overrides_c = overrides.clone();
            let cancel_c = Arc::clone(&cancel_flag);
            let budget_c = Arc::clone(&budget_exceeded);
            let completed_c = Arc::clone(&completed_count);
            let failed_c = Arc::clone(&failed_count);
            let in_tok_c = Arc::clone(&in_tokens);
            let cached_tok_c = Arc::clone(&cached_tokens);
            let out_tok_c = Arc::clone(&out_tokens);
            let spent_c = Arc::clone(&spent_micro_usd);
            let target_stage = req.target_stage;

            let handle = tokio::spawn(async move {
                let _permit = permit;
                // Re-check inside task after acquiring semaphore permit
                if cancel_c.load(Ordering::SeqCst) || budget_c.load(Ordering::SeqCst) {
                    return;
                }
                let spent_now = spent_c.load(Ordering::SeqCst) as f64 / 1_000_000.0;
                if max_budget_usd > 0.0 && spent_now >= max_budget_usd {
                    if !budget_c.swap(true, Ordering::SeqCst) {
                        orch.events.emit(AnthropophagySseEvent::BudgetCapReached {
                            run_id: run_id_cloned.clone(),
                            spent_usd: round_4(spent_now),
                            max_budget_usd,
                        });
                    }
                    return;
                }

                let res = orch
                    .advance_repo_to_target(
                        &run_id_cloned,
                        &repo.project_name,
                        &repo.repo_url,
                        repo.pipeline_status,
                        target_stage,
                        &matrix_c,
                        &weights_c,
                        &focus_c,
                        &overrides_c,
                        &cancel_c,
                    )
                    .await;

                match res {
                    Ok(usage) => {
                        completed_c.fetch_add(1, Ordering::SeqCst);
                        in_tok_c.fetch_add(usage.input_tokens, Ordering::SeqCst);
                        cached_tok_c.fetch_add(usage.cached_input_tokens, Ordering::SeqCst);
                        out_tok_c.fetch_add(usage.output_tokens, Ordering::SeqCst);
                        let add_micro = (usage.cost_usd.max(0.0) * 1_000_000.0).round() as u64;
                        let new_micro = spent_c.fetch_add(add_micro, Ordering::SeqCst) + add_micro;
                        let total_spent = new_micro as f64 / 1_000_000.0;
                        if max_budget_usd > 0.0
                            && total_spent >= max_budget_usd
                            && !budget_c.swap(true, Ordering::SeqCst)
                        {
                            orch.events.emit(AnthropophagySseEvent::BudgetCapReached {
                                run_id: run_id_cloned.clone(),
                                spent_usd: round_4(total_spent),
                                max_budget_usd,
                            });
                        }
                    }
                    Err((_, AnthropophagyError::Cancelled)) => {
                        // Cooperative cancellation preserves repository status without failing or counting retries.
                    }
                    Err((stage, err)) => {
                        failed_c.fetch_add(1, Ordering::SeqCst);
                        let _ = orch
                            .store
                            .update_repo_status(
                                &repo.project_name,
                                PipelineStatus::StageError,
                                None,
                                Some(&err.to_string()),
                                true,
                            )
                            .await;
                        orch.events.emit(AnthropophagySseEvent::RepoFailed {
                            run_id: run_id_cloned.clone(),
                            project_name: repo.project_name.clone(),
                            stage,
                            error: err.to_string(),
                        });
                    }
                }

                let _ = orch
                    .store
                    .update_run_metrics(
                        &run_id_cloned,
                        completed_c.load(Ordering::SeqCst),
                        failed_c.load(Ordering::SeqCst),
                        in_tok_c.load(Ordering::SeqCst),
                        cached_tok_c.load(Ordering::SeqCst),
                        out_tok_c.load(Ordering::SeqCst),
                        round_4(spent_c.load(Ordering::SeqCst) as f64 / 1_000_000.0),
                    )
                    .await;
            });
            handles.push(handle);
        }

        for h in handles {
            let _ = h.await;
        }

        let final_completed = completed_count.load(Ordering::SeqCst);
        let final_failed = failed_count.load(Ordering::SeqCst);
        let final_in = in_tokens.load(Ordering::SeqCst);
        let final_cached = cached_tokens.load(Ordering::SeqCst);
        let final_out = out_tokens.load(Ordering::SeqCst);
        let final_cost = round_4(spent_micro_usd.load(Ordering::SeqCst) as f64 / 1_000_000.0);

        let final_status = if cancel_flag.load(Ordering::SeqCst) {
            self.events.emit(AnthropophagySseEvent::RunCancelled {
                run_id: run_id.clone(),
                repos_completed: final_completed,
                total_cost_usd: final_cost,
            });
            "cancelled".to_string()
        } else if budget_exceeded.load(Ordering::SeqCst) {
            "budget_capped".to_string()
        } else {
            self.events.emit(AnthropophagySseEvent::RunCompleted {
                run_id: run_id.clone(),
                repos_completed: final_completed,
                repos_failed: final_failed,
                total_cost_usd: final_cost,
            });
            "completed".to_string()
        };

        self.store
            .finish_run(
                &run_id,
                &final_status,
                final_completed,
                final_failed,
                final_in,
                final_cached,
                final_out,
                final_cost,
            )
            .await?;

        Ok(AnthropophagyRunRecordDto {
            run_id,
            batch_id,
            target_stage: req.target_stage,
            status: final_status,
            repos_total: initial_record.repos_total,
            repos_completed: final_completed,
            repos_failed: final_failed,
            input_tokens: final_in,
            cached_input_tokens: final_cached,
            output_tokens: final_out,
            total_cost_usd: final_cost,
            max_budget_usd,
            started_at,
            finished_at: Some(Utc::now().timestamp()),
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn advance_repo_to_target(
        &self,
        run_id: &str,
        project_name: &str,
        repo_url: &str,
        initial_status: PipelineStatus,
        target_stage: RunTargetStage,
        matrix: &StageModelMatrixDto,
        weights: &ScoringWeightsDto,
        focus: &StrategicFocusConfigDto,
        overrides: &PromptOverridesDto,
        cancel_flag: &AtomicBool,
    ) -> Result<StageUsageTotals, (AnthropophagyStage, AnthropophagyError)> {
        let mut status = initial_status;
        if status == PipelineStatus::StageError {
            let err_dossier = self
                .store
                .get_dossier(project_name, weights)
                .await
                .map_err(|e| (AnthropophagyStage::IntakeRadar, e))?;
            status = resumable_status_for_stage(err_dossier.solution.last_completed_stage);
        }
        let mut total_usage = StageUsageTotals::default();

        if cancel_flag.load(Ordering::SeqCst) {
            return Err((AnthropophagyStage::IntakeRadar, AnthropophagyError::Cancelled));
        }

        if target_stage == RunTargetStage::ReRunStageOnly {
            let stage = self
                .rerun_single_stage(
                    run_id,
                    project_name,
                    repo_url,
                    status,
                    matrix,
                    weights,
                    focus,
                    overrides,
                )
                .await?;
            total_usage.merge(stage);
            return Ok(total_usage);
        }

        // 1. Stage 1: Intake Radar
        if status == PipelineStatus::IntakePending {
            self.emit_stage_start(run_id, project_name, AnthropophagyStage::IntakeRadar);
            status = self
                .radar
                .run_intake_radar_for_repo(&self.store, project_name)
                .await
                .map_err(|e| (AnthropophagyStage::IntakeRadar, e))?;
            self.emit_stage_done(
                run_id,
                project_name,
                AnthropophagyStage::IntakeRadar,
                status,
                StageUsageTotals::default(),
            );
            if status == PipelineStatus::ShortCircuited || target_stage == RunTargetStage::RadarOnly {
                return Ok(total_usage);
            }
        } else if target_stage == RunTargetStage::RadarOnly {
            return Ok(total_usage);
        }

        if cancel_flag.load(Ordering::SeqCst) {
            return Err((AnthropophagyStage::ScoutTriage, AnthropophagyError::Cancelled));
        }

        // 2. Stage 2: Scout Triage
        if status == PipelineStatus::QueuedForTriage {
            self.emit_stage_start(run_id, project_name, AnthropophagyStage::ScoutTriage);
            let binding = binding_or_default(matrix, StageModelSlot::Scout);
            let outcome = run_scout_for_repo(
                &self.store,
                self.llm.as_ref(),
                &binding,
                overrides,
                project_name,
                None,
            )
            .await
            .map_err(|e| (AnthropophagyStage::ScoutTriage, e))?;
            total_usage.merge(outcome.usage);
            status = PipelineStatus::TriagedAwaitingHitl;
            self.emit_stage_done(
                run_id,
                project_name,
                AnthropophagyStage::ScoutTriage,
                status,
                outcome.usage,
            );
            if target_stage == RunTargetStage::UpToTriage {
                return Ok(total_usage);
            }
        } else if target_stage == RunTargetStage::UpToTriage {
            return Ok(total_usage);
        }

        if cancel_flag.load(Ordering::SeqCst) {
            return Err((AnthropophagyStage::HarvesterStatic, AnthropophagyError::Cancelled));
        }

        // 3. Stage 3: Static Harvester (if ApprovedForHarvest or FullToVerdict from TriagedAwaitingHitl)
        if matches!(
            status,
            PipelineStatus::ApprovedForHarvest | PipelineStatus::TriagedAwaitingHitl
        ) {
            self.emit_stage_start(run_id, project_name, AnthropophagyStage::HarvesterStatic);
            let summary = self
                .harvester
                .harvest_repo(&self.store, project_name, repo_url, focus, None)
                .await
                .map_err(|e| (AnthropophagyStage::HarvesterStatic, e))?;
            status = PipelineStatus::Harvested;
            for (idx, b) in summary.blobs.iter().enumerate() {
                self.events.emit(AnthropophagySseEvent::RepoBlobProgress {
                    run_id: run_id.to_string(),
                    project_name: project_name.to_string(),
                    blob_index: idx + 1,
                    blobs_total: summary.blobs.len(),
                    artifact_type: b.artifact_type.clone(),
                    quality_score: b.quality.total_score,
                });
            }
            self.emit_stage_done(
                run_id,
                project_name,
                AnthropophagyStage::HarvesterStatic,
                status,
                StageUsageTotals::default(),
            );
            if target_stage == RunTargetStage::UpToHarvest {
                return Ok(total_usage);
            }
        } else if target_stage == RunTargetStage::UpToHarvest {
            return Ok(total_usage);
        }

        if cancel_flag.load(Ordering::SeqCst) {
            return Err((AnthropophagyStage::Distillation, AnthropophagyError::Cancelled));
        }

        // 4. Stage 4a + 4b: Distillation + 3-Lens Swarm
        let dossier_now = self
            .store
            .get_dossier(project_name, weights)
            .await
            .map_err(|e| (AnthropophagyStage::Distillation, e))?;
        let last_stage = dossier_now.solution.last_completed_stage;

        if status == PipelineStatus::Harvested
            && !matches!(last_stage, Some(AnthropophagyStage::SwarmDebate))
        {
            let essences_exist = !dossier_now.essences.is_empty();
            if !essences_exist || matches!(last_stage, Some(AnthropophagyStage::HarvesterStatic)) {
                self.emit_stage_start(run_id, project_name, AnthropophagyStage::Distillation);
                let dist_binding = binding_or_default(matrix, StageModelSlot::Distiller);
                let dist_out = run_distillation_for_repo(
                    &self.store,
                    self.llm.as_ref(),
                    &dist_binding,
                    overrides,
                    project_name,
                )
                .await
                .map_err(|e| (AnthropophagyStage::Distillation, e))?;
                total_usage.merge(dist_out.usage);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::Distillation,
                    PipelineStatus::Harvested,
                    dist_out.usage,
                );
            }

            if cancel_flag.load(Ordering::SeqCst) {
                return Err((AnthropophagyStage::SwarmDebate, AnthropophagyError::Cancelled));
            }

            self.emit_stage_start(run_id, project_name, AnthropophagyStage::SwarmDebate);
            let (_debate, swarm_usage) = run_swarm_for_repo(
                &self.store,
                self.llm.as_ref(),
                matrix,
                overrides,
                project_name,
            )
            .await
            .map_err(|e| (AnthropophagyStage::SwarmDebate, e))?;
            total_usage.merge(swarm_usage);
            self.emit_stage_done(
                run_id,
                project_name,
                AnthropophagyStage::SwarmDebate,
                PipelineStatus::Harvested,
                swarm_usage,
            );

            if target_stage == RunTargetStage::UpToSwarm {
                return Ok(total_usage);
            }
        } else if target_stage == RunTargetStage::UpToSwarm {
            return Ok(total_usage);
        }

        if cancel_flag.load(Ordering::SeqCst) {
            return Err((AnthropophagyStage::Synthesis, AnthropophagyError::Cancelled));
        }

        // 5. Stage 5: Resumable SGR Synthesis
        let dossier_pre_sgr = self
            .store
            .get_dossier(project_name, weights)
            .await
            .map_err(|e| (AnthropophagyStage::Synthesis, e))?;
        let can_run_synth = dossier_pre_sgr.debate.is_some()
            && !matches!(
                dossier_pre_sgr.solution.pipeline_status,
                PipelineStatus::ReadyForHitlDecision
                    | PipelineStatus::ApprovedForDeepAnalysis
                    | PipelineStatus::InspirationReference
                    | PipelineStatus::Watchlist
                    | PipelineStatus::Rejected
                    | PipelineStatus::ShortCircuited
            );

        if can_run_synth {
            self.emit_stage_start(run_id, project_name, AnthropophagyStage::Synthesis);
            let (_sol, synth_usage) = run_synthesizer_for_repo(
                &self.store,
                self.llm.as_ref(),
                matrix,
                weights,
                overrides,
                project_name,
            )
            .await
            .map_err(|e| (AnthropophagyStage::Synthesis, e))?;
            total_usage.merge(synth_usage);
            self.emit_stage_done(
                run_id,
                project_name,
                AnthropophagyStage::Synthesis,
                PipelineStatus::ReadyForHitlDecision,
                synth_usage,
            );
        }

        Ok(total_usage)
    }

    #[allow(clippy::too_many_arguments)]
    async fn rerun_single_stage(
        &self,
        run_id: &str,
        project_name: &str,
        repo_url: &str,
        status: PipelineStatus,
        matrix: &StageModelMatrixDto,
        weights: &ScoringWeightsDto,
        focus: &StrategicFocusConfigDto,
        overrides: &PromptOverridesDto,
    ) -> Result<StageUsageTotals, (AnthropophagyStage, AnthropophagyError)> {
        let mut usage = StageUsageTotals::default();
        match status {
            PipelineStatus::IntakePending => {
                self.emit_stage_start(run_id, project_name, AnthropophagyStage::IntakeRadar);
                let next = self
                    .radar
                    .run_intake_radar_for_repo(&self.store, project_name)
                    .await
                    .map_err(|e| (AnthropophagyStage::IntakeRadar, e))?;
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::IntakeRadar,
                    next,
                    usage,
                );
            }
            PipelineStatus::QueuedForTriage | PipelineStatus::TriagedAwaitingHitl => {
                self.emit_stage_start(run_id, project_name, AnthropophagyStage::ScoutTriage);
                let binding = binding_or_default(matrix, StageModelSlot::Scout);
                let out = run_scout_for_repo(
                    &self.store,
                    self.llm.as_ref(),
                    &binding,
                    overrides,
                    project_name,
                    None,
                )
                .await
                .map_err(|e| (AnthropophagyStage::ScoutTriage, e))?;
                usage.merge(out.usage);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::ScoutTriage,
                    PipelineStatus::TriagedAwaitingHitl,
                    out.usage,
                );
            }
            PipelineStatus::ApprovedForHarvest => {
                self.emit_stage_start(run_id, project_name, AnthropophagyStage::HarvesterStatic);
                let summary = self
                    .harvester
                    .harvest_repo(&self.store, project_name, repo_url, focus, None)
                    .await
                    .map_err(|e| (AnthropophagyStage::HarvesterStatic, e))?;
                for (idx, b) in summary.blobs.iter().enumerate() {
                    self.events.emit(AnthropophagySseEvent::RepoBlobProgress {
                        run_id: run_id.to_string(),
                        project_name: project_name.to_string(),
                        blob_index: idx + 1,
                        blobs_total: summary.blobs.len(),
                        artifact_type: b.artifact_type.clone(),
                        quality_score: b.quality.total_score,
                    });
                }
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::HarvesterStatic,
                    PipelineStatus::Harvested,
                    usage,
                );
            }
            PipelineStatus::Harvested => {
                self.emit_stage_start(run_id, project_name, AnthropophagyStage::Distillation);
                let dist_binding = binding_or_default(matrix, StageModelSlot::Distiller);
                let d_out = run_distillation_for_repo(
                    &self.store,
                    self.llm.as_ref(),
                    &dist_binding,
                    overrides,
                    project_name,
                )
                .await
                .map_err(|e| (AnthropophagyStage::Distillation, e))?;
                usage.merge(d_out.usage);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::Distillation,
                    PipelineStatus::Harvested,
                    d_out.usage,
                );

                self.emit_stage_start(run_id, project_name, AnthropophagyStage::SwarmDebate);
                let (_deb, s_out) = run_swarm_for_repo(
                    &self.store,
                    self.llm.as_ref(),
                    matrix,
                    overrides,
                    project_name,
                )
                .await
                .map_err(|e| (AnthropophagyStage::SwarmDebate, e))?;
                usage.merge(s_out);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::SwarmDebate,
                    PipelineStatus::Harvested,
                    s_out,
                );
            }
            _ => {
                self.emit_stage_start(run_id, project_name, AnthropophagyStage::Synthesis);
                self.store
                    .reset_sgr_checkpoint(project_name)
                    .await
                    .map_err(|e| (AnthropophagyStage::Synthesis, e))?;
                let (_sol, s_out) = run_synthesizer_for_repo(
                    &self.store,
                    self.llm.as_ref(),
                    matrix,
                    weights,
                    overrides,
                    project_name,
                )
                .await
                .map_err(|e| (AnthropophagyStage::Synthesis, e))?;
                usage.merge(s_out);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::Synthesis,
                    PipelineStatus::ReadyForHitlDecision,
                    s_out,
                );
            }
        }
        Ok(usage)
    }

    fn emit_stage_start(&self, run_id: &str, project_name: &str, stage: AnthropophagyStage) {
        self.events.emit(AnthropophagySseEvent::RepoStageStarted {
            run_id: run_id.to_string(),
            project_name: project_name.to_string(),
            stage,
        });
    }

    fn emit_stage_done(
        &self,
        run_id: &str,
        project_name: &str,
        stage: AnthropophagyStage,
        new_status: PipelineStatus,
        usage: StageUsageTotals,
    ) {
        self.events.emit(AnthropophagySseEvent::RepoStageCompleted {
            run_id: run_id.to_string(),
            project_name: project_name.to_string(),
            stage,
            new_status,
            cost_usd: round_4(usage.cost_usd),
            cached_tokens: usage.cached_input_tokens,
        });
    }
}

fn binding_or_default(matrix: &StageModelMatrixDto, slot: StageModelSlot) -> StageModelBindingDto {
    matrix.binding_for(slot).cloned().unwrap_or_else(|| {
        StageModelMatrixDto::default()
            .binding_for(slot)
            .cloned()
            .expect("default matrix has all 7 slots")
    })
}

fn is_eligible_for_target(status: PipelineStatus, target: RunTargetStage) -> bool {
    match target {
        RunTargetStage::RadarOnly => status == PipelineStatus::IntakePending,
        RunTargetStage::UpToTriage => matches!(
            status,
            PipelineStatus::IntakePending | PipelineStatus::QueuedForTriage
        ),
        RunTargetStage::UpToHarvest => matches!(
            status,
            PipelineStatus::IntakePending
                | PipelineStatus::QueuedForTriage
                | PipelineStatus::ApprovedForHarvest
        ),
        RunTargetStage::UpToSwarm | RunTargetStage::FullToVerdict => matches!(
            status,
            PipelineStatus::IntakePending
                | PipelineStatus::QueuedForTriage
                | PipelineStatus::ApprovedForHarvest
                | PipelineStatus::Harvested
                | PipelineStatus::StageError
        ),
        RunTargetStage::ReRunStageOnly => !matches!(
            status,
            PipelineStatus::ShortCircuited | PipelineStatus::Rejected
        ),
    }
}

fn resumable_status_for_stage(last_completed: Option<AnthropophagyStage>) -> PipelineStatus {
    match last_completed {
        None => PipelineStatus::IntakePending,
        Some(AnthropophagyStage::IntakeRadar) => PipelineStatus::QueuedForTriage,
        Some(AnthropophagyStage::ScoutTriage) => PipelineStatus::ApprovedForHarvest,
        Some(
            AnthropophagyStage::HarvesterStatic
            | AnthropophagyStage::Distillation
            | AnthropophagyStage::SwarmDebate,
        ) => PipelineStatus::Harvested,
        Some(AnthropophagyStage::Synthesis | AnthropophagyStage::DeepAnalysis) => {
            PipelineStatus::ReadyForHitlDecision
        }
    }
}

fn estimate_repo_cost_for_target(
    status: PipelineStatus,
    target: RunTargetStage,
    preset: Option<StagePreset>,
) -> (u64, u64, f64, f64) {
    let needs_scout = matches!(
        status,
        PipelineStatus::IntakePending | PipelineStatus::QueuedForTriage
    ) && !matches!(target, RunTargetStage::RadarOnly);
    let needs_deep_cognitive = matches!(
        target,
        RunTargetStage::UpToSwarm | RunTargetStage::FullToVerdict | RunTargetStage::ReRunStageOnly
    );

    let mut in_tok = 0u64;
    let mut out_tok = 0u64;
    let mut min_usd = 0.0f64;
    let mut max_usd = 0.0f64;

    if needs_scout {
        in_tok = in_tok.saturating_add(2_500);
        out_tok = out_tok.saturating_add(500);
        match preset {
            Some(StagePreset::Economic) => {
                max_usd += 0.002;
            }
            _ => {
                min_usd += 0.0005;
                max_usd += 0.005;
            }
        }
    }

    if needs_deep_cognitive {
        let (deep_in, deep_out) = match target {
            RunTargetStage::UpToSwarm => (40_000u64, 7_500u64),
            _ => (65_500u64, 13_500u64),
        };
        in_tok = in_tok.saturating_add(deep_in);
        out_tok = out_tok.saturating_add(deep_out);
        match preset {
            Some(StagePreset::Economic) => {
                max_usd += 0.025;
            }
            Some(StagePreset::MaxPrecision) => {
                min_usd += 0.06;
                max_usd += 0.25;
            }
            _ => {
                min_usd += 0.015;
                max_usd += 0.06;
            }
        }
    }

    (in_tok, out_tok, min_usd, max_usd)
}

#[inline]
fn round_4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}
