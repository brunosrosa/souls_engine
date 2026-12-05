//! Phase 0 / Stage 3 Static Harvester orchestrating ephemeral cloning, AST outlines,
//! 11 canonical blobs, native 0–100 quality evaluation, and atomic SQLite persistence.

pub mod canon;
pub mod detect;
pub mod extractors;
pub mod process;
pub mod sast;
pub mod workspace;

pub use crate::harvester::process::strip_unc_prefix;

use std::path::{Path, PathBuf};
use std::time::Duration;

use souls_protocol::{
    AnthropophagyStage, BlobArtifactDto, PipelineStatus, RepoKind, StrategicFocusConfigDto,
};

use crate::error::AnthropophagyError;
use crate::harvester::canon::compile_living_canon;
use crate::harvester::detect::scan_repository;
use crate::harvester::extractors::{
    extract_blob_01_readme, extract_blob_02_manifests, extract_blob_03_test_intent,
    extract_blob_04_repo_outline, extract_blob_05_architecture_map,
    extract_blob_07_ops_blueprint, extract_blob_09_community_meta, extract_blob_11_ux_contracts,
};
use crate::harvester::sast::run_static_sast;
use crate::harvester::workspace::EphemeralWorkspace;
use crate::radar::{classify_spdx_license, GitHubRadarSnapshot};
use crate::store::AnthropophagyStore;

/// Configuration for the static Harvester engine.
#[derive(Debug, Clone)]
pub struct HarvesterConfig {
    pub workspaces_root: PathBuf,
    pub assets_root: Option<PathBuf>,
    pub workspace_root: Option<PathBuf>,
    pub clone_timeout_secs: u64,
    pub sast_timeout_secs: u64,
    pub strict_sast_fail_closed: bool,
}

impl HarvesterConfig {
    /// Builds a default configuration anchored under `workspaces_root`.
    pub fn new(workspaces_root: impl Into<PathBuf>) -> Self {
        Self {
            workspaces_root: workspaces_root.into(),
            assets_root: None,
            workspace_root: None,
            clone_timeout_secs: 90,
            sast_timeout_secs: 60,
            strict_sast_fail_closed: false,
        }
    }
}

/// Summary returned after harvesting all 11 blobs of a repository.
#[derive(Debug, Clone)]
pub struct HarvestSummary {
    pub project_name: String,
    pub analyzed_version: String,
    pub repo_kind: RepoKind,
    pub stack_base: Vec<String>,
    pub blobs: Vec<BlobArtifactDto>,
}

/// Pure static Harvester executing without LLM calls (`#![forbid(unsafe_code)]`).
#[derive(Debug, Clone)]
pub struct HarvesterEngine {
    config: HarvesterConfig,
}

impl HarvesterEngine {
    /// Creates a new `HarvesterEngine` with the supplied configuration.
    pub fn new(config: HarvesterConfig) -> Self {
        Self { config }
    }

    /// Returns a reference to the engine configuration.
    pub fn config(&self) -> &HarvesterConfig {
        &self.config
    }

    /// Clones a repository shallowly into `.souls_data/anthropophagy_workspaces/` and harvests all 11 blobs.
    pub async fn harvest_repo(
        &self,
        store: &AnthropophagyStore,
        project_name: &str,
        repo_url: &str,
        focus: &StrategicFocusConfigDto,
        radar: Option<&GitHubRadarSnapshot>,
    ) -> Result<HarvestSummary, AnthropophagyError> {
        store
            .update_repo_status(project_name, PipelineStatus::Harvesting, None, None, false)
            .await?;

        let ws = match EphemeralWorkspace::allocate(&self.config.workspaces_root, project_name) {
            Ok(ws) => ws,
            Err(err) => {
                let _ = store
                    .update_repo_status(
                        project_name,
                        PipelineStatus::StageError,
                        None,
                        Some(&err.to_string()),
                        false,
                    )
                    .await;
                return Err(err);
            }
        };

        let sha = match ws
            .clone_shallow(repo_url, Duration::from_secs(self.config.clone_timeout_secs))
            .await
        {
            Ok(sha) => sha,
            Err(err) => {
                ws.cleanup().await;
                let _ = store
                    .update_repo_status(
                        project_name,
                        PipelineStatus::StageError,
                        None,
                        Some(&err.to_string()),
                        false,
                    )
                    .await;
                return Err(err);
            }
        };

        let db_radar = if radar.is_none() {
            store.get_repo_radar_snapshot(project_name).await.ok().flatten()
        } else {
            None
        };
        let effective_radar = radar.cloned().or(db_radar);

        let version = effective_radar
            .as_ref()
            .and_then(|r| r.latest_online_version.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or(sha);

        let res = self
            .harvest_local_directory(
                store,
                project_name,
                repo_url,
                ws.path(),
                &version,
                focus,
                effective_radar.as_ref(),
            )
            .await;
        ws.cleanup().await;
        res
    }

    /// Harvests all 11 canonical blobs from an already checked-out local directory.
    #[allow(clippy::too_many_arguments)]
    pub async fn harvest_local_directory(
        &self,
        store: &AnthropophagyStore,
        project_name: &str,
        repo_url: &str,
        local_dir: &Path,
        analyzed_version: &str,
        focus: &StrategicFocusConfigDto,
        radar: Option<&GitHubRadarSnapshot>,
    ) -> Result<HarvestSummary, AnthropophagyError> {
        let db_radar = if radar.is_none() {
            store.get_repo_radar_snapshot(project_name).await.ok().flatten()
        } else {
            None
        };
        let effective_radar = radar.cloned().or(db_radar);

        let dir_buf = local_dir.to_path_buf();
        let proj_owned = project_name.to_string();
        let url_owned = repo_url.to_string();
        let radar_cloned = effective_radar.clone();
        let workspace_root = self.config.workspace_root.clone();
        let focus_cloned = focus.clone();

        let (
            scanned,
            blob_01,
            blob_02,
            inferred_spdx,
            blob_03,
            blob_04,
            blob_05,
            blob_07,
            blob_09,
            blob_10,
            blob_11,
        ) = match tokio::task::spawn_blocking(move || -> Result<_, AnthropophagyError> {
            let scanned = scan_repository(&dir_buf)?;
            let b01 = extract_blob_01_readme(&scanned);
            let (b02, spdx_hint) = extract_blob_02_manifests(&scanned);
            let b03 = extract_blob_03_test_intent(&scanned);
            let b04 = extract_blob_04_repo_outline(&scanned);
            let b05 = extract_blob_05_architecture_map(&scanned);
            let b07 = extract_blob_07_ops_blueprint(&scanned);
            let b09 = extract_blob_09_community_meta(&proj_owned, &url_owned, radar_cloned.as_ref());
            let b10 = compile_living_canon(workspace_root.as_deref(), &focus_cloned)
                .compiled_markdown;
            let b11 = extract_blob_11_ux_contracts(&scanned);
            Ok((
                scanned, b01, b02, spdx_hint, b03, b04, b05, b07, b09, b10, b11,
            ))
        })
        .await
        .map_err(|e| AnthropophagyError::Subprocess(format!("spawn_blocking failed: {e}")))
        {
            Ok(Ok(tuple)) => tuple,
            Ok(Err(err)) | Err(err) => {
                let _ = store
                    .update_repo_status(
                        project_name,
                        PipelineStatus::StageError,
                        None,
                        Some(&err.to_string()),
                        false,
                    )
                    .await;
                return Err(err);
            }
        };

        let (blob_06, blob_08) = match run_static_sast(
            &scanned,
            self.config.assets_root.as_deref(),
            Duration::from_secs(self.config.sast_timeout_secs),
            self.config.strict_sast_fail_closed,
        )
        .await
        {
            Ok(pair) => pair,
            Err(err) => {
                let _ = store
                    .update_repo_status(
                        project_name,
                        PipelineStatus::StageError,
                        None,
                        Some(&err.to_string()),
                        false,
                    )
                    .await;
                return Err(err);
            }
        };

        let ordered_blobs: [(&str, String); 11] = [
            ("blob_01_promessa_readme", blob_01),
            ("blob_02_dependency_manifest", blob_02),
            ("blob_03_test_intent", blob_03),
            ("blob_04_repo_outline", blob_04),
            ("blob_05_architecture_map", blob_05),
            ("blob_06_unsafe_hotspots", blob_06),
            ("blob_07_ops_blueprint", blob_07),
            ("blob_08_health_report", blob_08),
            ("blob_09_community_meta", blob_09),
            ("blob_10_souls_canon_context", blob_10),
            ("blob_11_ux_contracts", blob_11),
        ];

        let stack_json = serde_json::to_string(&scanned.stack_names)?;
        let repo_kind_str = serde_json::to_value(scanned.repo_kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "unknown".to_string());

        let effective_spdx = effective_radar
            .as_ref()
            .map(|r| r.spdx_license.trim().to_string())
            .filter(|s| {
                !s.is_empty()
                    && !s.eq_ignore_ascii_case("NOASSERTION")
                    && !s.eq_ignore_ascii_case("NONE")
                    && !s.eq_ignore_ascii_case("UNKNOWN")
            })
            .or(inferred_spdx)
            .unwrap_or_default();
        let license_policy_str = serde_json::to_value(classify_spdx_license(&effective_spdx))
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "unknown".to_string());

        let persisted = match store
            .persist_harvest_results(
                project_name,
                &ordered_blobs,
                analyzed_version,
                &stack_json,
                &repo_kind_str,
                &effective_spdx,
                &license_policy_str,
            )
            .await
        {
            Ok(p) => p,
            Err(err) => {
                let _ = store
                    .update_repo_status(
                        project_name,
                        PipelineStatus::StageError,
                        None,
                        Some(&err.to_string()),
                        false,
                    )
                    .await;
                return Err(err);
            }
        };

        let _ = AnthropophagyStage::HarvesterStatic;

        Ok(HarvestSummary {
            project_name: project_name.to_string(),
            analyzed_version: analyzed_version.to_string(),
            repo_kind: scanned.repo_kind,
            stack_base: scanned.stack_names,
            blobs: persisted,
        })
    }
}
