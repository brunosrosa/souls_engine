//! Persistent atomic configuration store for Souls Anthropophagy.
//!
//! Stores per-stage model routing (`stage_models.json`), scoring weights (`scoring_weights.json`),
//! strategic focus (`strategic_focus.json`), and editable criteria overrides (`prompts_override.json`)
//! strictly under `Z:\souls_engine\.souls_data\anthropophagy\` (or injected root in tests).

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::de::DeserializeOwned;
use serde::Serialize;
use souls_protocol::{
    PromptOverridesDto, ScoringWeightsDto, StageModelMatrixDto, StagePreset,
    StrategicFocusConfigDto,
};

use crate::error::AnthropophagyError;

const FILE_STAGE_MODELS: &str = "stage_models.json";
const FILE_SCORING_WEIGHTS: &str = "scoring_weights.json";
const FILE_STRATEGIC_FOCUS: &str = "strategic_focus.json";
const FILE_PROMPT_OVERRIDES: &str = "prompts_override.json";

/// File-backed atomic JSON configuration store for Anthropophagy governance.
#[derive(Debug, Clone)]
pub struct AnthropophagyConfigStore {
    root_dir: PathBuf,
}

impl AnthropophagyConfigStore {
    /// Creates a config store rooted at `root_dir` (e.g. `.souls_data/anthropophagy`).
    pub fn new(root_dir: impl Into<PathBuf>) -> Self {
        Self {
            root_dir: root_dir.into(),
        }
    }

    /// Returns the configuration directory root path.
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    /// Loads the 7-slot stage model routing matrix, defaulting to `StagePreset::Balanced`.
    pub fn load_stage_models(&self) -> Result<StageModelMatrixDto, AnthropophagyError> {
        self.load_or_default(FILE_STAGE_MODELS, StageModelMatrixDto::default)
    }

    /// Atomically persists the stage model matrix.
    pub fn save_stage_models(&self, cfg: &StageModelMatrixDto) -> Result<(), AnthropophagyError> {
        if !cfg.default_max_batch_cost_usd.is_finite() || cfg.default_max_batch_cost_usd < 0.0 {
            return Err(AnthropophagyError::Validation(
                "default_max_batch_cost_usd must be finite and >= 0.0".to_string(),
            ));
        }
        if cfg.default_concurrency == 0 || cfg.default_concurrency > 8 {
            return Err(AnthropophagyError::Validation(
                "default_concurrency must be between 1 and 8".to_string(),
            ));
        }
        for binding in &cfg.bindings {
            if !binding.temperature.is_finite() || !(0.0..=2.0).contains(&binding.temperature) {
                return Err(AnthropophagyError::Validation(format!(
                    "Slot {:?} temperature must be finite within [0.0, 2.0]",
                    binding.slot
                )));
            }
            if binding.max_tokens == 0 || binding.timeout_secs == 0 {
                return Err(AnthropophagyError::Validation(format!(
                    "Slot {:?} max_tokens and timeout_secs must be >= 1",
                    binding.slot
                )));
            }
        }
        self.write_json_atomic(FILE_STAGE_MODELS, cfg)
    }

    /// Applies a one-click preset (`Economic`, `Balanced`, `MaxPrecision`) and saves it.
    pub fn apply_stage_preset(
        &self,
        preset: StagePreset,
    ) -> Result<StageModelMatrixDto, AnthropophagyError> {
        let matrix = StageModelMatrixDto::for_preset(preset);
        self.save_stage_models(&matrix)?;
        Ok(matrix)
    }

    /// Loads scoring weights, defaulting to canonical V7 weights.
    pub fn load_scoring_weights(&self) -> Result<ScoringWeightsDto, AnthropophagyError> {
        self.load_or_default(FILE_SCORING_WEIGHTS, ScoringWeightsDto::default)
    }

    /// Validates and atomically persists scoring weights.
    pub fn save_scoring_weights(&self, weights: &ScoringWeightsDto) -> Result<(), AnthropophagyError> {
        weights
            .validate()
            .map_err(AnthropophagyError::Validation)?;
        self.write_json_atomic(FILE_SCORING_WEIGHTS, weights)
    }

    /// Loads strategic focus priorities injected into `blob_10_souls_canon_context`.
    pub fn load_strategic_focus(&self) -> Result<StrategicFocusConfigDto, AnthropophagyError> {
        self.load_or_default(FILE_STRATEGIC_FOCUS, || StrategicFocusConfigDto {
            priorities_markdown: "- Zero-friction human routines & neuro-inclusive anti-Flow-Debt workflows\n- Pure Rust bare-metal algorithms (0 MB VRAM, AVX2/Tokio)\n- Sovereign local-first memory, AST, and FinOps optimizations".to_string(),
            deprioritize_markdown: "- Heavy Electron/Node/JVM UI monoliths\n- Cloud-locked SaaS wrappers without extractable core heuristics".to_string(),
            updated_at: Utc::now().timestamp(),
        })
    }

    /// Atomically persists strategic focus directives.
    pub fn save_strategic_focus(
        &self,
        cfg: &StrategicFocusConfigDto,
    ) -> Result<(), AnthropophagyError> {
        let mut normalized = cfg.clone();
        if normalized.updated_at == 0 {
            normalized.updated_at = Utc::now().timestamp();
        }
        self.write_json_atomic(FILE_STRATEGIC_FOCUS, &normalized)
    }

    /// Loads editable stage criteria overrides (empty = all built-in defaults).
    pub fn load_prompt_overrides(&self) -> Result<PromptOverridesDto, AnthropophagyError> {
        self.load_or_default(FILE_PROMPT_OVERRIDES, PromptOverridesDto::default)
    }

    /// Atomically persists editable prompt criteria overrides.
    pub fn save_prompt_overrides(
        &self,
        cfg: &PromptOverridesDto,
    ) -> Result<(), AnthropophagyError> {
        let mut normalized = cfg.clone();
        normalized.updated_at = Utc::now().timestamp();
        self.write_json_atomic(FILE_PROMPT_OVERRIDES, &normalized)
    }

    /// Resets all prompt overrides back to built-in V7 defaults.
    pub fn reset_prompt_overrides(&self) -> Result<PromptOverridesDto, AnthropophagyError> {
        let reset = PromptOverridesDto {
            updated_at: Utc::now().timestamp(),
            ..Default::default()
        };
        self.write_json_atomic(FILE_PROMPT_OVERRIDES, &reset)?;
        Ok(reset)
    }

    fn load_or_default<T, F>(&self, filename: &str, default_fn: F) -> Result<T, AnthropophagyError>
    where
        T: DeserializeOwned,
        F: FnOnce() -> T,
    {
        let path = self.root_dir.join(filename);
        if !path.exists() {
            return Ok(default_fn());
        }
        let raw = fs::read_to_string(&path)?;
        if raw.trim().is_empty() {
            return Ok(default_fn());
        }
        let parsed = serde_json::from_str::<T>(&raw)?;
        Ok(parsed)
    }

    fn write_json_atomic<T: Serialize>(&self, filename: &str, value: &T) -> Result<(), AnthropophagyError> {
        fs::create_dir_all(&self.root_dir)?;
        let target = self.root_dir.join(filename);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = self
            .root_dir
            .join(format!("{filename}.{}.{}.tmp", std::process::id(), nanos));
        let mut serialized = serde_json::to_string_pretty(value)?;
        if !serialized.ends_with('\n') {
            serialized.push('\n');
        }
        let normalized_lf = serialized.replace("\r\n", "\n");
        fs::write(&tmp, normalized_lf.as_bytes())?;

        let mut last_err = None;
        for _ in 0..3 {
            match fs::rename(&tmp, &target) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    last_err = Some(err);
                    std::thread::sleep(std::time::Duration::from_millis(25));
                }
            }
        }

        // Windows fallback preserving existing target in `.bak` until replacement succeeds
        let bak = self
            .root_dir
            .join(format!("{filename}.{}.{}.bak", std::process::id(), nanos));
        let had_backup = if target.exists() {
            fs::rename(&target, &bak).is_ok()
        } else {
            false
        };

        if let Err(err) = fs::rename(&tmp, &target) {
            if had_backup && bak.exists() {
                let _ = fs::rename(&bak, &target);
            }
            let _ = fs::remove_file(&tmp);
            return Err(last_err.unwrap_or(err).into());
        }
        if had_backup && bak.exists() {
            let _ = fs::remove_file(&bak);
        }
        Ok(())
    }
}
