//! Batch & Single-Repo Orchestrator with pre-flight FinOps estimation,
//! concurrency semaphores, budget caps, cooperative cancellation, and live SSE emission.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use chrono::Utc;
use souls_protocol::{
    AnthropophagyRepoSummaryDto, AnthropophagyRunRecordDto, AnthropophagySseEvent,
    AnthropophagyStage, BatchCostEstimateDto, BatchRunRequestDto, HumanDecision, PipelineStatus,
    PromptOverridesDto, RunTargetStage, ScoringWeightsDto, StageExecutionMode,
    StageModelBindingDto, StageModelMatrixDto, StageModelSlot, StagePreset,
    StrategicFocusConfigDto,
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
        let strict_zero_budget = match req.max_batch_cost_usd {
            Some(v) => v <= 0.0,
            None => matrix.default_max_batch_cost_usd <= 0.0,
        };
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

        let accounting = RunAccounting {
            run_id: run_id.clone(),
            max_budget_usd,
            strict_zero_budget,
            in_tokens: Arc::clone(&in_tokens),
            cached_tokens: Arc::clone(&cached_tokens),
            out_tokens: Arc::clone(&out_tokens),
            spent_micro_usd: Arc::clone(&spent_micro_usd),
            budget_exceeded: Arc::clone(&budget_exceeded),
            events: Arc::clone(&self.events),
        };

        let mut handles: Vec<(String, tokio::task::JoinHandle<()>)> =
            Vec::with_capacity(repos.len());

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
            if accounting.check_repo_budget_exceeded() {
                drop(permit);
                break;
            }

            let orch = self.clone();
            let run_id_cloned = run_id.clone();
            let project_name_cloned = repo.project_name.clone();
            let matrix_c = matrix.clone();
            let weights_c = weights.clone();
            let focus_c = focus.clone();
            let overrides_c = overrides.clone();
            let cancel_c = Arc::clone(&cancel_flag);
            let completed_c = Arc::clone(&completed_count);
            let failed_c = Arc::clone(&failed_count);
            let acc_c = accounting.clone();
            let target_stage = req.target_stage;

            let handle = tokio::spawn(async move {
                let _permit = permit;
                if cancel_c.load(Ordering::SeqCst) || acc_c.check_repo_budget_exceeded() {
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
                        &acc_c,
                    )
                    .await;

                match res {
                    Ok(_) => {
                        completed_c.fetch_add(1, Ordering::SeqCst);
                    }
                    Err((_, AnthropophagyError::Cancelled))
                    | Err((_, AnthropophagyError::BudgetExceeded { .. })) => {
                        // Cooperative cancellation or strict budget cap preserves status without failing.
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
                        acc_c.in_tokens.load(Ordering::SeqCst),
                        acc_c.cached_tokens.load(Ordering::SeqCst),
                        acc_c.out_tokens.load(Ordering::SeqCst),
                        round_4(acc_c.spent_micro_usd.load(Ordering::SeqCst) as f64 / 1_000_000.0),
                    )
                    .await;
            });
            handles.push((project_name_cloned, handle));
        }

        for (project_name, h) in handles {
            if let Err(join_err) = h.await {
                failed_count.fetch_add(1, Ordering::SeqCst);
                let msg = format!("Worker task panicked for '{project_name}': {join_err}");
                let _ = self
                    .store
                    .update_repo_status(
                        &project_name,
                        PipelineStatus::StageError,
                        None,
                        Some(&msg),
                        true,
                    )
                    .await;
                self.events.emit(AnthropophagySseEvent::RepoFailed {
                    run_id: run_id.clone(),
                    project_name,
                    stage: AnthropophagyStage::IntakeRadar,
                    error: msg,
                });
            }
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
            self.events.emit(AnthropophagySseEvent::RunCompleted {
                run_id: run_id.clone(),
                repos_completed: final_completed,
                repos_failed: final_failed,
                total_cost_usd: final_cost,
            });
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
        accounting: &RunAccounting,
    ) -> Result<StageUsageTotals, (AnthropophagyStage, AnthropophagyError)> {
        let mut status = initial_status;
        if status == PipelineStatus::StageError {
            let err_dossier = self
                .store
                .get_dossier(project_name, weights)
                .await
                .map_err(|e| (AnthropophagyStage::IntakeRadar, e))?;
            status = resumable_status_for_stage(
                err_dossier.solution.last_completed_stage,
                err_dossier.solution.human_decision,
            );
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
                    cancel_flag,
                    accounting,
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

        // 2. Stage 2: Scout Triage -> MUST pause at HITL Gate 1 (`TriagedAwaitingHitl`)
        if status == PipelineStatus::QueuedForTriage {
            accounting
                .ensure_paid_allowed()
                .map_err(|e| (AnthropophagyStage::ScoutTriage, e))?;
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
            accounting.record_stage(outcome.usage);
            status = PipelineStatus::TriagedAwaitingHitl;
            self.emit_stage_done(
                run_id,
                project_name,
                AnthropophagyStage::ScoutTriage,
                status,
                outcome.usage,
            );
            // Enforce HITL Gate 1: wait for human approval before Stage 3 Harvester
            return Ok(total_usage);
        } else if target_stage == RunTargetStage::UpToTriage {
            return Ok(total_usage);
        }

        if cancel_flag.load(Ordering::SeqCst) {
            return Err((AnthropophagyStage::HarvesterStatic, AnthropophagyError::Cancelled));
        }

        // 3. Stage 3: Static Harvester (strictly gated on HITL Gate 1 `ApprovedForHarvest`)
        if status == PipelineStatus::ApprovedForHarvest {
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
                accounting
                    .ensure_paid_allowed()
                    .map_err(|e| (AnthropophagyStage::Distillation, e))?;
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
                accounting.record_stage(dist_out.usage);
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

            accounting
                .ensure_paid_allowed()
                .map_err(|e| (AnthropophagyStage::SwarmDebate, e))?;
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
            accounting.record_stage(swarm_usage);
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
            accounting
                .ensure_paid_allowed()
                .map_err(|e| (AnthropophagyStage::Synthesis, e))?;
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
            accounting.record_stage(synth_usage);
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
        cancel_flag: &AtomicBool,
        accounting: &RunAccounting,
    ) -> Result<StageUsageTotals, (AnthropophagyStage, AnthropophagyError)> {
        if cancel_flag.load(Ordering::SeqCst) {
            return Err((AnthropophagyStage::IntakeRadar, AnthropophagyError::Cancelled));
        }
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
                accounting
                    .ensure_paid_allowed()
                    .map_err(|e| (AnthropophagyStage::ScoutTriage, e))?;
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
                accounting.record_stage(out.usage);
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
                accounting
                    .ensure_paid_allowed()
                    .map_err(|e| (AnthropophagyStage::Distillation, e))?;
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
                accounting.record_stage(d_out.usage);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::Distillation,
                    PipelineStatus::Harvested,
                    d_out.usage,
                );

                if cancel_flag.load(Ordering::SeqCst) {
                    return Err((AnthropophagyStage::SwarmDebate, AnthropophagyError::Cancelled));
                }

                accounting
                    .ensure_paid_allowed()
                    .map_err(|e| (AnthropophagyStage::SwarmDebate, e))?;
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
                accounting.record_stage(s_out);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::SwarmDebate,
                    PipelineStatus::Harvested,
                    s_out,
                );
            }
            PipelineStatus::ReadyForHitlDecision
            | PipelineStatus::ApprovedForDeepAnalysis
            | PipelineStatus::InspirationReference
            | PipelineStatus::Watchlist => {
                accounting
                    .ensure_paid_allowed()
                    .map_err(|e| (AnthropophagyStage::Synthesis, e))?;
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
                accounting.record_stage(s_out);
                self.emit_stage_done(
                    run_id,
                    project_name,
                    AnthropophagyStage::Synthesis,
                    PipelineStatus::ReadyForHitlDecision,
                    s_out,
                );
            }
            other => {
                return Err((
                    AnthropophagyStage::Synthesis,
                    AnthropophagyError::Validation(format!(
                        "Repository '{project_name}' with status '{other:?}' is not eligible for single-stage re-run"
                    )),
                ));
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

#[derive(Clone)]
struct RunAccounting {
    run_id: String,
    max_budget_usd: f64,
    strict_zero_budget: bool,
    in_tokens: Arc<AtomicU64>,
    cached_tokens: Arc<AtomicU64>,
    out_tokens: Arc<AtomicU64>,
    spent_micro_usd: Arc<AtomicU64>,
    budget_exceeded: Arc<AtomicBool>,
    events: Arc<dyn AnthropophagyEventSink>,
}

impl RunAccounting {
    fn check_repo_budget_exceeded(&self) -> bool {
        if self.budget_exceeded.load(Ordering::SeqCst) {
            return true;
        }
        let spent_now = self.spent_micro_usd.load(Ordering::SeqCst) as f64 / 1_000_000.0;
        if self.max_budget_usd > 0.0 && spent_now >= self.max_budget_usd {
            if !self.budget_exceeded.swap(true, Ordering::SeqCst) {
                self.events.emit(AnthropophagySseEvent::BudgetCapReached {
                    run_id: self.run_id.clone(),
                    spent_usd: round_4(spent_now),
                    max_budget_usd: self.max_budget_usd,
                });
            }
            return true;
        }
        false
    }

    fn ensure_paid_allowed(&self) -> Result<(), AnthropophagyError> {
        let spent_now = self.spent_micro_usd.load(Ordering::SeqCst) as f64 / 1_000_000.0;
        if self.strict_zero_budget {
            if !self.budget_exceeded.swap(true, Ordering::SeqCst) {
                self.events.emit(AnthropophagySseEvent::BudgetCapReached {
                    run_id: self.run_id.clone(),
                    spent_usd: round_4(spent_now),
                    max_budget_usd: 0.0,
                });
            }
            return Err(AnthropophagyError::BudgetExceeded {
                spent_usd: round_4(spent_now),
                max_budget_usd: 0.0,
            });
        }
        Ok(())
    }

    fn record_stage(&self, usage: StageUsageTotals) {
        self.in_tokens.fetch_add(usage.input_tokens, Ordering::SeqCst);
        self.cached_tokens
            .fetch_add(usage.cached_input_tokens, Ordering::SeqCst);
        self.out_tokens.fetch_add(usage.output_tokens, Ordering::SeqCst);
        let add_micro = (usage.cost_usd.max(0.0) * 1_000_000.0).round() as u64;
        let new_micro = self.spent_micro_usd.fetch_add(add_micro, Ordering::SeqCst) + add_micro;
        let total_spent = new_micro as f64 / 1_000_000.0;
        if ((self.strict_zero_budget && total_spent > 0.0)
            || (self.max_budget_usd > 0.0 && total_spent >= self.max_budget_usd))
            && !self.budget_exceeded.swap(true, Ordering::SeqCst)
        {
            self.events.emit(AnthropophagySseEvent::BudgetCapReached {
                run_id: self.run_id.clone(),
                spent_usd: round_4(total_spent),
                max_budget_usd: self.max_budget_usd,
            });
        }
    }
}

fn binding_or_default(matrix: &StageModelMatrixDto, slot: StageModelSlot) -> StageModelBindingDto {
    matrix.binding_for(slot).cloned().unwrap_or_else(|| {
        StageModelMatrixDto::default()
            .binding_for(slot)
            .cloned()
            .unwrap_or(StageModelBindingDto {
                slot,
                mode: StageExecutionMode::AutoPareto,
                provider_id: None,
                model_id: None,
                fallback_models: Vec::new(),
                temperature: 0.2,
                max_tokens: 4_096,
                timeout_secs: 180,
            })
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

fn resumable_status_for_stage(
    last_completed: Option<AnthropophagyStage>,
    human_decision: HumanDecision,
) -> PipelineStatus {
    match last_completed {
        None => PipelineStatus::IntakePending,
        Some(AnthropophagyStage::IntakeRadar) => PipelineStatus::QueuedForTriage,
        Some(AnthropophagyStage::ScoutTriage) => {
            if human_decision == HumanDecision::ApprovedForHarvest {
                PipelineStatus::ApprovedForHarvest
            } else {
                PipelineStatus::TriagedAwaitingHitl
            }
        }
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
    if matches!(
        status,
        PipelineStatus::Rejected | PipelineStatus::ShortCircuited
    ) {
        return (0, 0, 0.0, 0.0);
    }

    let needs_scout = matches!(
        status,
        PipelineStatus::IntakePending | PipelineStatus::QueuedForTriage
    ) && !matches!(target, RunTargetStage::RadarOnly | RunTargetStage::ReRunStageOnly);

    let (deep_in, deep_out, needs_deep_cognitive) = match target {
        RunTargetStage::RadarOnly | RunTargetStage::UpToTriage | RunTargetStage::UpToHarvest => {
            (0u64, 0u64, false)
        }
        RunTargetStage::UpToSwarm => {
            if matches!(
                status,
                PipelineStatus::IntakePending
                    | PipelineStatus::QueuedForTriage
                    | PipelineStatus::ApprovedForHarvest
                    | PipelineStatus::Harvested
                    | PipelineStatus::StageError
            ) {
                (40_000, 7_500, true)
            } else {
                (0, 0, false)
            }
        }
        RunTargetStage::FullToVerdict => {
            if matches!(
                status,
                PipelineStatus::IntakePending
                    | PipelineStatus::QueuedForTriage
                    | PipelineStatus::ApprovedForHarvest
                    | PipelineStatus::Harvested
                    | PipelineStatus::StageError
            ) {
                (65_500, 13_500, true)
            } else {
                (0, 0, false)
            }
        }
        RunTargetStage::ReRunStageOnly => match status {
            PipelineStatus::IntakePending | PipelineStatus::ApprovedForHarvest => (0, 0, false),
            PipelineStatus::QueuedForTriage | PipelineStatus::TriagedAwaitingHitl => {
                (2_500, 500, false)
            }
            PipelineStatus::Harvested => (40_000, 7_500, true),
            PipelineStatus::ReadyForHitlDecision
            | PipelineStatus::ApprovedForDeepAnalysis
            | PipelineStatus::InspirationReference
            | PipelineStatus::Watchlist => (25_500, 6_000, true),
            _ => (0, 0, false),
        },
    };

    let mut in_tok = 0u64;
    let mut out_tok = 0u64;
    let mut min_usd = 0.0f64;
    let mut max_usd = 0.0f64;

    let rerun_scout = target == RunTargetStage::ReRunStageOnly
        && matches!(
            status,
            PipelineStatus::QueuedForTriage | PipelineStatus::TriagedAwaitingHitl
        );
    if needs_scout || rerun_scout {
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
