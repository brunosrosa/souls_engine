//! **Souls Anthropophagy (`v0.9.5`)** — Sovereign Open-Source Repository Dissection,
//! Static SAST Harvesting, Multi-Lens Dialectical Analysis, and Prioritization Engine.
//!
//! Strictly `#![forbid(unsafe_code)]` with dedicated FrankenSQLite STRICT WAL + FTS5 storage.

#![forbid(unsafe_code)]

pub mod blob_quality;
pub mod config;
pub mod distiller;
pub mod error;
pub mod harvester;
pub mod ports;
pub mod prompts;
pub mod radar;
pub mod runner;
pub mod scout;
pub mod store;
pub mod swarm;
pub mod synthesizer;

pub use blob_quality::{evaluate_blob_quality, sha256_hex, CANONICAL_BLOB_TYPES};
pub use config::AnthropophagyConfigStore;
pub use distiller::{
    run_distillation_for_repo, run_distillation_for_repo_with_options, DistillationOutcome,
};
pub use error::AnthropophagyError;
pub use harvester::canon::compile_living_canon;
pub use harvester::sast::check_sidecars_health;
pub use harvester::workspace::cleanup_orphaned_workspaces;
pub use harvester::{HarvestSummary, HarvesterConfig, HarvesterEngine};
pub use ports::{
    extract_json_object, AnthropophagyEventSink, AnthropophagyLlmPort, NoopEventSink,
    StageUsageTotals,
};
pub use radar::{
    classify_spdx_license, normalize_repo_url, parse_legacy_csv, parse_legacy_json,
    parse_raw_urls_text, CanonicalRepoRef, GitHubRadarClient, GitHubRadarSnapshot,
};
pub use runner::AnthropophagyOrchestrator;
pub use scout::{run_scout_for_repo, ScoutOutcome};
pub use store::AnthropophagyStore;
pub use swarm::run_swarm_for_repo;
pub use synthesizer::{is_block3_homogenized, run_synthesizer_for_repo};
