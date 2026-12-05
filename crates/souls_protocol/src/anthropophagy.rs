//! Canonical data contracts, state machine, scoring formulas, and DTOs
//! for **Souls Anthropophagy (`v0.9.5`)**.
//!
//! Pure types with zero I/O side effects and `#![forbid(unsafe_code)]`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

// =============================================================================
// 1. PIPELINE STAGES, STATE MACHINE & HITL DECISIONS
// =============================================================================

/// Operational stages of the Souls Anthropophagy pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnthropophagyStage {
    IntakeRadar,
    ScoutTriage,
    HarvesterStatic,
    Distillation,
    SwarmDebate,
    Synthesis,
    DeepAnalysis,
}

impl AnthropophagyStage {
    /// Returns the canonical snake_case identifier for persistence and SSE payloads.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IntakeRadar => "intake_radar",
            Self::ScoutTriage => "scout_triage",
            Self::HarvesterStatic => "harvester_static",
            Self::Distillation => "distillation",
            Self::SwarmDebate => "swarm_debate",
            Self::Synthesis => "synthesis",
            Self::DeepAnalysis => "deep_analysis",
        }
    }
}

/// Unified state machine status for a repository in `souls_anthropophagy.db`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PipelineStatus {
    #[default]
    IntakePending,
    QueuedForTriage,
    TriagedAwaitingHitl,
    ApprovedForHarvest,
    Harvesting,
    Harvested,
    Distilling,
    SwarmDebating,
    Synthesizing,
    ReadyForHitlDecision,
    ApprovedForDeepAnalysis,
    InspirationReference,
    Watchlist,
    Rejected,
    ShortCircuited,
    StageError,
}

impl PipelineStatus {
    /// Returns the canonical snake_case string representation.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::IntakePending => "intake_pending",
            Self::QueuedForTriage => "queued_for_triage",
            Self::TriagedAwaitingHitl => "triaged_awaiting_hitl",
            Self::ApprovedForHarvest => "approved_for_harvest",
            Self::Harvesting => "harvesting",
            Self::Harvested => "harvested",
            Self::Distilling => "distilling",
            Self::SwarmDebating => "swarm_debating",
            Self::Synthesizing => "synthesizing",
            Self::ReadyForHitlDecision => "ready_for_hitl_decision",
            Self::ApprovedForDeepAnalysis => "approved_for_deep_analysis",
            Self::InspirationReference => "inspiration_reference",
            Self::Watchlist => "watchlist",
            Self::Rejected => "rejected",
            Self::ShortCircuited => "short_circuited",
            Self::StageError => "stage_error",
        }
    }

    /// Parses a persisted status string, falling back to `IntakePending` on unknown input.
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "intake_pending" => Self::IntakePending,
            "queued_for_triage" => Self::QueuedForTriage,
            "triaged_awaiting_hitl" => Self::TriagedAwaitingHitl,
            "approved_for_harvest" => Self::ApprovedForHarvest,
            "harvesting" => Self::Harvesting,
            "harvested" => Self::Harvested,
            "distilling" => Self::Distilling,
            "swarm_debating" => Self::SwarmDebating,
            "synthesizing" => Self::Synthesizing,
            "ready_for_hitl_decision" => Self::ReadyForHitlDecision,
            "approved_for_deep_analysis" => Self::ApprovedForDeepAnalysis,
            "inspiration_reference" => Self::InspirationReference,
            "watchlist" => Self::Watchlist,
            "rejected" => Self::Rejected,
            "short_circuited" => Self::ShortCircuited,
            "stage_error" => Self::StageError,
            _ => Self::IntakePending,
        }
    }

    /// Returns `true` when the status represents an active in-flight execution state.
    /// Used on cold boot to roll interrupted runs back to their `last_completed_stage`.
    pub const fn is_transient(&self) -> bool {
        matches!(
            self,
            Self::Harvesting | Self::Distilling | Self::SwarmDebating | Self::Synthesizing
        )
    }

    /// Returns `true` when the item is awaiting a human HITL decision (Gate 1 or Gate 2).
    pub const fn is_hitl_pending(&self) -> bool {
        matches!(
            self,
            Self::TriagedAwaitingHitl | Self::ReadyForHitlDecision
        )
    }

    /// Validates whether transitioning from `self` to `next` is permitted.
    ///
    /// Supports linear progression across the 5 stages, HITL Gate 1/2 decisions,
    /// fault/short-circuit exits, recovery from `StageError` or transient crash states,
    /// and explicit human re-runs targeting an earlier stage.
    pub const fn can_transition_to(&self, next: Self) -> bool {
        if (*self as u8) == (next as u8) {
            return true;
        }
        if matches!(next, Self::StageError | Self::ShortCircuited) {
            return true;
        }
        // Allow rolling back transient states (e.g., cold-boot recovery) or recovering from errors.
        if self.is_transient() || matches!(self, Self::StageError) {
            return matches!(
                next,
                Self::IntakePending
                    | Self::QueuedForTriage
                    | Self::TriagedAwaitingHitl
                    | Self::ApprovedForHarvest
                    | Self::Harvesting
                    | Self::Harvested
                    | Self::Distilling
                    | Self::SwarmDebating
                    | Self::Synthesizing
                    | Self::ReadyForHitlDecision
            );
        }
        // Explicit re-run from terminal/HITL states back into an earlier execution stage.
        if matches!(
            next,
            Self::QueuedForTriage
                | Self::ApprovedForHarvest
                | Self::Harvesting
                | Self::Distilling
                | Self::SwarmDebating
                | Self::Synthesizing
        ) {
            return true;
        }

        matches!(
            (self, next),
            (Self::IntakePending, Self::QueuedForTriage)
                | (Self::QueuedForTriage, Self::TriagedAwaitingHitl)
                | (
                    Self::TriagedAwaitingHitl,
                    Self::ApprovedForHarvest
                        | Self::InspirationReference
                        | Self::Watchlist
                        | Self::Rejected
                )
                | (
                    Self::ApprovedForHarvest,
                    Self::Harvesting | Self::Harvested | Self::TriagedAwaitingHitl
                )
                | (Self::Harvested, Self::Distilling | Self::SwarmDebating)
                | (
                    Self::ReadyForHitlDecision,
                    Self::ApprovedForDeepAnalysis
                        | Self::InspirationReference
                        | Self::Watchlist
                        | Self::Rejected
                )
                | (
                    Self::ApprovedForDeepAnalysis,
                    Self::ApprovedForDeepAnalysis
                        | Self::InspirationReference
                        | Self::Watchlist
                        | Self::Rejected
                        | Self::ReadyForHitlDecision
                )
                | (
                    Self::InspirationReference | Self::Watchlist | Self::Rejected,
                    Self::ApprovedForDeepAnalysis
                        | Self::InspirationReference
                        | Self::Watchlist
                        | Self::Rejected
                        | Self::ReadyForHitlDecision
                        | Self::TriagedAwaitingHitl
                )
        )
    }
}

/// Target stopping point when triggering a single or batch execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RunTargetStage {
    RadarOnly,
    UpToTriage,
    UpToHarvest,
    UpToSwarm,
    #[default]
    FullToVerdict,
    ReRunStageOnly,
}

/// Explicit human HITL decision separated from AI-generated verdicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HumanDecision {
    #[default]
    Undecided,
    ApprovedForHarvest,
    ApprovedForDeepAnalysis,
    InspirationReference,
    Watchlist,
    Rejected,
}

/// Human-assigned priority tier for approved or queued solutions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HumanPriority {
    #[default]
    None,
    P0Critical,
    P1High,
    P2Medium,
    P3Low,
}

// =============================================================================
// 2. TAXONOMY, LICENSES & V0.9.5 LANDING VECTORS
// =============================================================================

/// SPDX license compliance classification for static cannibalization firewall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LicensePolicyStatus {
    Permissive,
    CopyleftViral,
    Restrictive,
    #[default]
    Unknown,
}

impl LicensePolicyStatus {
    /// Fail-closed SPDX policy gate: only explicitly `Permissive` repositories
    /// are allowed to undergo direct code/organ absorption.
    #[must_use]
    pub const fn blocks_code_absorption(self) -> bool {
        matches!(self, Self::CopyleftViral | Self::Restrictive | Self::Unknown)
    }

    /// Returns the clean-room firewall banner prepended when code absorption is blocked.
    #[must_use]
    pub const fn firewall_banner(self) -> &'static str {
        match self {
            Self::CopyleftViral => "[CLEAN-ROOM CONCEPT ONLY — COPYLEFT FIREWALL]\n\n",
            Self::Restrictive => "[CLEAN-ROOM CONCEPT ONLY — RESTRICTIVE LICENSE FIREWALL]\n\n",
            Self::Unknown => "[CLEAN-ROOM CONCEPT ONLY — UNKNOWN LICENSE FIREWALL]\n\n",
            Self::Permissive => "",
        }
    }
}

/// High-level nature of the analyzed repository detected by Harvester.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RepoKind {
    CodeRepo,
    SkillLibrary,
    ContentRepo,
    #[default]
    Unknown,
}

/// Terminal AI recommendation for adoption tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TerminalClassification {
    StackCorePlanA1,
    StackCorePlanA2,
    StackCorePlanB,
    IntegrateAsComponent,
    AbsorbPartially,
    AbsorbConcept,
    UseAsInspirationOnly,
    Reject,
    ShortCircuit,
    #[default]
    Unknown,
}

impl TerminalClassification {
    /// Returns `true` when this terminal classification implies absorbing source/implementation artifacts.
    #[must_use]
    pub const fn is_code_absorption(self) -> bool {
        matches!(
            self,
            Self::StackCorePlanA1
                | Self::StackCorePlanA2
                | Self::StackCorePlanB
                | Self::IntegrateAsComponent
                | Self::AbsorbPartially
        )
    }
}

/// Primary cannibalization mechanism prescribed for the target repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CannibalizationAction {
    RustCrateModule,
    McpTool,
    ProceduralSkill,
    DashboardSpaSurface,
    MemoryDdlGraphSchema,
    EvolutiveHarnessFiber,
    LifeAutomationWorkflow,
    DataModelSchema,
    PromptHeuristicSeed,
    ProtocolStandard,
    Concept,
    UxPattern,
    SandboxMechanism,
    NoAbsorption,
    #[default]
    Unknown,
}

impl CannibalizationAction {
    /// Returns `true` when this action prescribes concrete code/schema/mechanism absorption.
    #[must_use]
    pub const fn is_code_absorption(self) -> bool {
        matches!(
            self,
            Self::RustCrateModule
                | Self::McpTool
                | Self::ProceduralSkill
                | Self::DashboardSpaSurface
                | Self::MemoryDdlGraphSchema
                | Self::EvolutiveHarnessFiber
                | Self::LifeAutomationWorkflow
                | Self::DataModelSchema
                | Self::SandboxMechanism
        )
    }
}

/// Unified macro-category resolving legacy Scout (47) vs Synthesizer (8) divergence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CategoryMacro {
    MemoryKnowledge,
    AstCodeIntelligence,
    InferenceSilicon,
    RoutingFinops,
    AgentOrchestration,
    MultimodalPerception,
    SecuritySandbox,
    PersonalLifeHub,
    UiObservability,
    CoreInfrastructure,
    #[default]
    Unknown,
}

/// Recommended extraction horizon relative to the roadmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionHorizon {
    Immediate,
    ShortTerm,
    ShortMediumTerm,
    MediumTerm,
    LongTerm,
    TheoreticalReference,
    Never,
    #[default]
    Unknown,
}

/// Physical integration topology inside the Souls Engine ecosystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationType {
    NativeRustCrate,
    EphemeralSidecar,
    McpToolOrSkill,
    DashboardExtension,
    BackgroundService,
    CleanRoomConcept,
    #[default]
    Unknown,
}

/// Primary functional capability domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityNaturePrimary {
    Context,
    Memory,
    Perception,
    Expression,
    Execution,
    Observation,
    Documentation,
    Planning,
    Curation,
    Identity,
    Infrastructure,
    MultimodalIo,
    Sandbox,
    Serving,
    Retrieval,
    Synchronization,
    #[default]
    Unknown,
}

/// Dominant software architecture style of the analyzed repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ArchitecturalTopology {
    Monolith,
    Modular,
    Layered,
    ContractDriven,
    RuntimeCentric,
    EventDriven,
    GraphCentric,
    PipelineCentric,
    Hybrid,
    #[default]
    Unknown,
}

/// Concrete landing vectors aligned with Souls Engine v0.9.5 (replacing legacy "Canvas").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LandingVector {
    RustCrate,
    McpTool,
    ProceduralSkill,
    DashboardSpa,
    MemoryDdlGraph,
    EvolutiveHarness,
    LifeAutomation,
    ReferenceOnly,
}

/// Canonical 11 crates of the Souls Engine workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetCrate {
    SoulsProtocol,
    SoulsCore,
    SoulsAst,
    SoulsMemory,
    SoulsInferenceRuntime,
    SoulsModelRouter,
    SoulsLlmLocalArena,
    SoulsLlmCloudArena,
    SoulsLlmInventory,
    SoulsAnthropophagy,
    SoulsServer,
}

// =============================================================================
// 3. 16 ORTHOGONAL QUALITATIVE AXES (BLOCK 3) & EMBARGO
// =============================================================================

/// Epistemic temporal stability for RAG TTL governance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TemporalStability {
    Stable,
    Evolving,
    #[default]
    Unknown,
}

/// 4-level fit scale used across physical/architectural suitability axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FitLevel4 {
    Low,
    Medium,
    High,
    Excellent,
    #[default]
    Unknown,
}

/// 4-level risk scale used across entropy, misuse, and regulatory/ethics axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel4 {
    Low,
    Medium,
    High,
    Critical,
    #[default]
    Unknown,
}

/// 5-level quality/tolerance scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Scale5 {
    VeryLow,
    Low,
    Medium,
    High,
    Excellent,
    #[default]
    Unknown,
}

/// 4-level operational/cognitive burden or friction scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BurdenLevel {
    Low,
    Medium,
    High,
    VeryHigh,
    #[default]
    Unknown,
}

/// Behavior under resource starvation or external outage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DegradationBehavior {
    Graceful,
    Acceptable,
    Fragile,
    Catastrophic,
    #[default]
    Unknown,
}

/// Neuro-inclusive measure of how much rigid human discipline the solution demands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DisciplineDependency {
    None,
    Low,
    Medium,
    High,
    Critical,
    #[default]
    Unknown,
}

/// Anti-score-inflation quarantine status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EmbargoStatus {
    #[default]
    Free,
    Embargoed,
}

// =============================================================================
// 4. STAGE MODEL MATRIX (7 SLOTS) & PRESETS
// =============================================================================

/// Configurable inference slots across the Anthropophagy pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageModelSlot {
    Scout,
    Distiller,
    LensProductUx,
    LensArchitecture,
    LensOperations,
    SynthesizerNarrative,
    SynthesizerEnumsBlock3,
}

/// All 7 model slots in deterministic canonical order.
pub const ALL_STAGE_MODEL_SLOTS: [StageModelSlot; 7] = [
    StageModelSlot::Scout,
    StageModelSlot::Distiller,
    StageModelSlot::LensProductUx,
    StageModelSlot::LensArchitecture,
    StageModelSlot::LensOperations,
    StageModelSlot::SynthesizerNarrative,
    StageModelSlot::SynthesizerEnumsBlock3,
];

/// Execution backend selected for a given stage slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageExecutionMode {
    #[default]
    AutoPareto,
    ExplicitCloud,
    ExplicitLocal,
    AgenticCli,
}

/// One-click operational presets for the model matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StagePreset {
    Economic,
    #[default]
    Balanced,
    MaxPrecision,
}

/// Model & FinOps binding for a single pipeline slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageModelBindingDto {
    pub slot: StageModelSlot,
    pub mode: StageExecutionMode,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub fallback_models: Vec<String>,
    pub temperature: f32,
    pub max_tokens: u32,
    pub timeout_secs: u64,
}

/// Complete per-stage model routing configuration with budget guardrails.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageModelMatrixDto {
    #[serde(default)]
    pub active_preset: Option<StagePreset>,
    pub default_max_batch_cost_usd: f64,
    pub default_concurrency: usize,
    pub bindings: Vec<StageModelBindingDto>,
}

impl Default for StageModelMatrixDto {
    fn default() -> Self {
        Self::for_preset(StagePreset::Balanced)
    }
}

impl StageModelMatrixDto {
    /// Builds a validated 7-slot routing matrix for the requested one-click preset.
    pub fn for_preset(preset: StagePreset) -> Self {
        let make_binding = |slot: StageModelSlot,
                            mode: StageExecutionMode,
                            model_id: Option<&str>,
                            fallbacks: &[&str],
                            max_tokens: u32,
                            timeout_secs: u64| StageModelBindingDto {
            slot,
            mode,
            provider_id: None,
            model_id: model_id.map(str::to_string),
            fallback_models: fallbacks.iter().map(|s| (*s).to_string()).collect(),
            temperature: 0.0,
            max_tokens,
            timeout_secs,
        };

        match preset {
            StagePreset::Economic => Self {
                active_preset: Some(StagePreset::Economic),
                default_max_batch_cost_usd: 0.25,
                default_concurrency: 2,
                bindings: vec![
                    make_binding(
                        StageModelSlot::Scout,
                        StageExecutionMode::ExplicitLocal,
                        Some("auto"),
                        &["openrouter/free"],
                        1_500,
                        45,
                    ),
                    make_binding(
                        StageModelSlot::Distiller,
                        StageExecutionMode::ExplicitLocal,
                        Some("auto"),
                        &["openrouter/free", "deepseek/deepseek-chat"],
                        3_000,
                        120,
                    ),
                    make_binding(
                        StageModelSlot::LensProductUx,
                        StageExecutionMode::AutoPareto,
                        Some("fast"),
                        &["openrouter/free", "deepseek/deepseek-chat"],
                        4_096,
                        180,
                    ),
                    make_binding(
                        StageModelSlot::LensArchitecture,
                        StageExecutionMode::AutoPareto,
                        Some("coding"),
                        &["deepseek/deepseek-chat", "openrouter/free"],
                        4_096,
                        180,
                    ),
                    make_binding(
                        StageModelSlot::LensOperations,
                        StageExecutionMode::AutoPareto,
                        Some("security"),
                        &["google/gemini-2.5-flash", "openrouter/free"],
                        4_096,
                        180,
                    ),
                    make_binding(
                        StageModelSlot::SynthesizerNarrative,
                        StageExecutionMode::AutoPareto,
                        Some("curation"),
                        &["deepseek/deepseek-chat", "openrouter/free"],
                        4_096,
                        240,
                    ),
                    make_binding(
                        StageModelSlot::SynthesizerEnumsBlock3,
                        StageExecutionMode::AutoPareto,
                        Some("reasoning"),
                        &["deepseek/deepseek-chat", "openai/gpt-4o-mini"],
                        4_096,
                        240,
                    ),
                ],
            },
            StagePreset::Balanced => Self {
                active_preset: Some(StagePreset::Balanced),
                default_max_batch_cost_usd: 2.00,
                default_concurrency: 2,
                bindings: vec![
                    make_binding(
                        StageModelSlot::Scout,
                        StageExecutionMode::AutoPareto,
                        Some("fast"),
                        &["openrouter/free", "deepseek/deepseek-chat"],
                        1_500,
                        45,
                    ),
                    make_binding(
                        StageModelSlot::Distiller,
                        StageExecutionMode::AutoPareto,
                        Some("curation"),
                        &["deepseek/deepseek-chat", "openrouter/free"],
                        3_000,
                        120,
                    ),
                    make_binding(
                        StageModelSlot::LensProductUx,
                        StageExecutionMode::AutoPareto,
                        Some("research"),
                        &["deepseek/deepseek-chat", "google/gemini-2.5-flash"],
                        4_096,
                        180,
                    ),
                    make_binding(
                        StageModelSlot::LensArchitecture,
                        StageExecutionMode::AutoPareto,
                        Some("coding"),
                        &["deepseek/deepseek-chat", "qwen/qwen-2.5-coder-32b-instruct"],
                        4_096,
                        180,
                    ),
                    make_binding(
                        StageModelSlot::LensOperations,
                        StageExecutionMode::AutoPareto,
                        Some("security"),
                        &["google/gemini-2.5-flash", "deepseek/deepseek-chat"],
                        4_096,
                        180,
                    ),
                    make_binding(
                        StageModelSlot::SynthesizerNarrative,
                        StageExecutionMode::AutoPareto,
                        Some("curation"),
                        &["deepseek/deepseek-chat", "google/gemini-2.5-flash"],
                        4_096,
                        240,
                    ),
                    make_binding(
                        StageModelSlot::SynthesizerEnumsBlock3,
                        StageExecutionMode::AutoPareto,
                        Some("reasoning"),
                        &[
                            "qwen/qwen3-32b",
                            "deepseek/deepseek-chat",
                            "openai/gpt-4o-mini",
                        ],
                        4_096,
                        240,
                    ),
                ],
            },
            StagePreset::MaxPrecision => Self {
                active_preset: Some(StagePreset::MaxPrecision),
                default_max_batch_cost_usd: 10.00,
                default_concurrency: 2,
                bindings: vec![
                    make_binding(
                        StageModelSlot::Scout,
                        StageExecutionMode::AutoPareto,
                        Some("fast"),
                        &["google/gemini-2.5-flash", "deepseek/deepseek-chat"],
                        1_500,
                        45,
                    ),
                    make_binding(
                        StageModelSlot::Distiller,
                        StageExecutionMode::AutoPareto,
                        Some("curation"),
                        &["google/gemini-2.5-flash", "deepseek/deepseek-chat"],
                        3_000,
                        120,
                    ),
                    make_binding(
                        StageModelSlot::LensProductUx,
                        StageExecutionMode::AutoPareto,
                        Some("executive"),
                        &["anthropic/claude-sonnet-4", "deepseek/deepseek-chat"],
                        4_096,
                        240,
                    ),
                    make_binding(
                        StageModelSlot::LensArchitecture,
                        StageExecutionMode::AutoPareto,
                        Some("coding"),
                        &["deepseek/deepseek-reasoner", "anthropic/claude-sonnet-4"],
                        4_096,
                        240,
                    ),
                    make_binding(
                        StageModelSlot::LensOperations,
                        StageExecutionMode::AutoPareto,
                        Some("security"),
                        &["google/gemini-2.5-pro", "deepseek/deepseek-chat"],
                        4_096,
                        240,
                    ),
                    make_binding(
                        StageModelSlot::SynthesizerNarrative,
                        StageExecutionMode::AutoPareto,
                        Some("executive"),
                        &["deepseek/deepseek-chat", "anthropic/claude-sonnet-4"],
                        4_096,
                        300,
                    ),
                    make_binding(
                        StageModelSlot::SynthesizerEnumsBlock3,
                        StageExecutionMode::AutoPareto,
                        Some("reasoning"),
                        &[
                            "anthropic/claude-sonnet-4",
                            "deepseek/deepseek-reasoner",
                            "openai/gpt-4o",
                        ],
                        4_096,
                        300,
                    ),
                ],
            },
        }
    }

    /// Looks up the binding configured for a specific pipeline slot.
    pub fn binding_for(&self, slot: StageModelSlot) -> Option<&StageModelBindingDto> {
        self.bindings.iter().find(|b| b.slot == slot)
    }
}

// =============================================================================
// 5. LIVING CONSTITUTION, SCORING WEIGHTS & PROMPT OVERRIDES
// =============================================================================

/// Editable formula weights for `score_overall_fit` and derived prioritization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoringWeightsDto {
    pub human_flow_value: f64,
    pub model_logic_value: f64,
    pub novelty_delta: f64,
    pub architectural_extractability: f64,
    pub bare_metal_fit: f64,
    pub runtime_sovereignty: f64,
    pub operability: f64,
    pub philosophical_fit: f64,
    pub creep_risk_penalty: f64,
    pub intrinsic_risk_penalty: f64,
}

impl Default for ScoringWeightsDto {
    fn default() -> Self {
        Self {
            human_flow_value: 0.22,
            model_logic_value: 0.20,
            novelty_delta: 0.15,
            architectural_extractability: 0.13,
            bare_metal_fit: 0.10,
            runtime_sovereignty: 0.08,
            operability: 0.06,
            philosophical_fit: 0.06,
            creep_risk_penalty: 0.10,
            intrinsic_risk_penalty: 0.10,
        }
    }
}

impl ScoringWeightsDto {
    /// Validates non-negativity, finiteness, positive weight sum (~1.0), and penalty bounds.
    pub fn validate(&self) -> Result<(), String> {
        let positives = [
            ("human_flow_value", self.human_flow_value),
            ("model_logic_value", self.model_logic_value),
            ("novelty_delta", self.novelty_delta),
            ("architectural_extractability", self.architectural_extractability),
            ("bare_metal_fit", self.bare_metal_fit),
            ("runtime_sovereignty", self.runtime_sovereignty),
            ("operability", self.operability),
            ("philosophical_fit", self.philosophical_fit),
        ];
        let penalties = [
            ("creep_risk_penalty", self.creep_risk_penalty),
            ("intrinsic_risk_penalty", self.intrinsic_risk_penalty),
        ];

        let mut pos_sum = 0.0;
        for (name, val) in positives {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("Weight `{name}` must be finite and >= 0.0"));
            }
            pos_sum += val;
        }
        if !(0.99..=1.01).contains(&pos_sum) {
            return Err(format!(
                "Positive weights sum ({pos_sum:.4}) must lie within [0.99, 1.01]"
            ));
        }

        for (name, val) in penalties {
            if !val.is_finite() || !(0.0..=0.50).contains(&val) {
                return Err(format!(
                    "Penalty `{name}` must be finite and within [0.0, 0.50]"
                ));
            }
        }

        Ok(())
    }
}

/// Editable strategic priorities injected into `blob_10_souls_canon_context`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct StrategicFocusConfigDto {
    #[serde(default)]
    pub priorities_markdown: String,
    #[serde(default)]
    pub deprioritize_markdown: String,
    #[serde(default)]
    pub updated_at: i64,
}

/// Editable analytical criteria overrides per stage (JSON schema envelopes remain locked in Rust).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PromptOverridesDto {
    #[serde(default)]
    pub scout_criteria: Option<String>,
    #[serde(default)]
    pub distiller_criteria: Option<String>,
    #[serde(default)]
    pub lens_a_criteria: Option<String>,
    #[serde(default)]
    pub lens_b_criteria: Option<String>,
    #[serde(default)]
    pub lens_c_criteria: Option<String>,
    #[serde(default)]
    pub synthesizer_criteria: Option<String>,
    #[serde(default)]
    pub updated_at: i64,
}

/// Compiled living constitution snapshot (`blob_10_souls_canon_context`) for inspection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CanonPreviewDto {
    pub sha256: String,
    pub estimated_tokens: usize,
    pub char_count: usize,
    pub compiled_markdown: String,
    pub sections_included: Vec<String>,
}

// =============================================================================
// 6. SCORES (11 BASE, 7 DERIVED) & EXPLAINABLE BREAKDOWN
// =============================================================================

/// 11 integer base scores (0..=10) produced in Block 4 of Synthesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BaseScoresDto {
    pub human_flow_value: u8,
    pub novelty_delta: u8,
    pub philosophical_fit: u8,
    pub bare_metal_fit: u8,
    pub architectural_extractability: u8,
    pub operability: u8,
    pub runtime_sovereignty: u8,
    pub model_logic_value: u8,
    pub ethics_safety: u8,
    pub creep_risk: u8,
    pub intrinsic_risk: u8,
}

/// Single axis contribution for explainability bars in the 360° dossier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoreBreakdownItemDto {
    pub axis_key: String,
    pub label_pt: String,
    pub raw_score: u8,
    pub weight: f64,
    pub contribution: f64,
    pub is_penalty: bool,
}

/// Deterministic derived floats, anti-inflation embargo verdict, and explainability breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DerivedScoresDto {
    pub score_final: f64,
    pub score_overall_fit: f64,
    pub score_architectural_priority: f64,
    pub score_human_product_priority: f64,
    pub score_absorption_readiness: f64,
    pub score_operational_priority: f64,
    pub score_sustainability_adjusted_fit: f64,
    pub embargo_status: EmbargoStatus,
    pub breakdown: Vec<ScoreBreakdownItemDto>,
}

#[inline]
fn round_1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

#[inline]
fn round_2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

/// Detects artificial score inflation across the 9 positive axes + 2 inverse risk axes.
pub fn evaluate_embargo(base: &BaseScoresDto) -> EmbargoStatus {
    let positives = [
        base.human_flow_value.min(10),
        base.novelty_delta.min(10),
        base.philosophical_fit.min(10),
        base.bare_metal_fit.min(10),
        base.architectural_extractability.min(10),
        base.operability.min(10),
        base.runtime_sovereignty.min(10),
        base.model_logic_value.min(10),
        base.ethics_safety.min(10),
    ];
    let high_count = positives.iter().filter(|&&v| v >= 9).count();
    if high_count >= 6 && base.creep_risk.min(10) <= 1 && base.intrinsic_risk.min(10) <= 1 {
        EmbargoStatus::Embargoed
    } else {
        EmbargoStatus::Free
    }
}

/// Computes all 7 deterministic derived scores, embargo status, and explainability breakdown.
pub fn compute_derived_scores(
    base: &BaseScoresDto,
    weights: &ScoringWeightsDto,
) -> DerivedScoresDto {
    let hf = base.human_flow_value.min(10);
    let nd = base.novelty_delta.min(10);
    let ph = base.philosophical_fit.min(10);
    let bm = base.bare_metal_fit.min(10);
    let ex = base.architectural_extractability.min(10);
    let op = base.operability.min(10);
    let rs = base.runtime_sovereignty.min(10);
    let ml = base.model_logic_value.min(10);
    let es = base.ethics_safety.min(10);
    let cr = base.creep_risk.min(10);
    let ir = base.intrinsic_risk.min(10);

    let creep_good = f64::from(10 - cr);
    let intrinsic_good = f64::from(10 - ir);

    let score_final = round_1(
        (f64::from(hf)
            + f64::from(nd)
            + f64::from(ph)
            + f64::from(bm)
            + f64::from(ex)
            + f64::from(op)
            + f64::from(rs)
            + f64::from(ml)
            + f64::from(es)
            + creep_good
            + intrinsic_good)
            / 11.0,
    );

    let c_hf = weights.human_flow_value * f64::from(hf);
    let c_ml = weights.model_logic_value * f64::from(ml);
    let c_nd = weights.novelty_delta * f64::from(nd);
    let c_ex = weights.architectural_extractability * f64::from(ex);
    let c_bm = weights.bare_metal_fit * f64::from(bm);
    let c_rs = weights.runtime_sovereignty * f64::from(rs);
    let c_op = weights.operability * f64::from(op);
    let c_ph = weights.philosophical_fit * f64::from(ph);
    let p_cr = weights.creep_risk_penalty * f64::from(cr);
    let p_ir = weights.intrinsic_risk_penalty * f64::from(ir);

    let fit_raw = c_hf + c_ml + c_nd + c_ex + c_bm + c_rs + c_op + c_ph - p_cr - p_ir;
    let score_overall_fit = round_1(fit_raw.clamp(0.0, 10.0));

    let score_architectural_priority =
        round_1((f64::from(ml) + f64::from(ex) + f64::from(bm) + f64::from(nd)) / 4.0);
    let score_human_product_priority =
        round_1(f64::from(hf) * 0.50 + f64::from(ph) * 0.25 + f64::from(es) * 0.25);
    let score_absorption_readiness =
        round_1((f64::from(ex) + f64::from(rs) + creep_good + intrinsic_good) / 4.0);
    let score_operational_priority =
        round_1((f64::from(op) + f64::from(es) + intrinsic_good) / 3.0);
    let score_sustainability_adjusted_fit =
        round_1((fit_raw - 0.20 * ((f64::from(cr) + f64::from(ir)) / 2.0)).clamp(0.0, 10.0));

    let breakdown = vec![
        ScoreBreakdownItemDto {
            axis_key: "human_flow_value".to_string(),
            label_pt: "Valor Humano & Fluxo Diário".to_string(),
            raw_score: hf,
            weight: weights.human_flow_value,
            contribution: round_2(c_hf),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "model_logic_value".to_string(),
            label_pt: "Pureza Algorítmica / Heurística".to_string(),
            raw_score: ml,
            weight: weights.model_logic_value,
            contribution: round_2(c_ml),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "novelty_delta".to_string(),
            label_pt: "Novidade vs Engine Atual".to_string(),
            raw_score: nd,
            weight: weights.novelty_delta,
            contribution: round_2(c_nd),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "architectural_extractability".to_string(),
            label_pt: "Extraibilidade Arquitetural".to_string(),
            raw_score: ex,
            weight: weights.architectural_extractability,
            contribution: round_2(c_ex),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "bare_metal_fit".to_string(),
            label_pt: "Eficiência Nativa & Zero VRAM".to_string(),
            raw_score: bm,
            weight: weights.bare_metal_fit,
            contribution: round_2(c_bm),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "runtime_sovereignty".to_string(),
            label_pt: "Soberania em Runtime".to_string(),
            raw_score: rs,
            weight: weights.runtime_sovereignty,
            contribution: round_2(c_rs),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "operability".to_string(),
            label_pt: "Operabilidade & Resiliência".to_string(),
            raw_score: op,
            weight: weights.operability,
            contribution: round_2(c_op),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "philosophical_fit".to_string(),
            label_pt: "Alinhamento Constitucional".to_string(),
            raw_score: ph,
            weight: weights.philosophical_fit,
            contribution: round_2(c_ph),
            is_penalty: false,
        },
        ScoreBreakdownItemDto {
            axis_key: "creep_risk".to_string(),
            label_pt: "Penalidade: Complexidade Excessiva".to_string(),
            raw_score: cr,
            weight: weights.creep_risk_penalty,
            contribution: -round_2(p_cr),
            is_penalty: true,
        },
        ScoreBreakdownItemDto {
            axis_key: "intrinsic_risk".to_string(),
            label_pt: "Penalidade: Risco Intrínseco".to_string(),
            raw_score: ir,
            weight: weights.intrinsic_risk_penalty,
            contribution: -round_2(p_ir),
            is_penalty: true,
        },
    ];

    DerivedScoresDto {
        score_final,
        score_overall_fit,
        score_architectural_priority,
        score_human_product_priority,
        score_absorption_readiness,
        score_operational_priority,
        score_sustainability_adjusted_fit,
        embargo_status: evaluate_embargo(base),
        breakdown,
    }
}

// =============================================================================
// 7. MASTER TABLE (~80 COLUMNS), 360° DOSSIER, BLOBS, RUNS, SSE & LLM PORT
// =============================================================================

/// Complete V7 canonical row for `anthropophagy_solutions` (~80 columns across 9 groups).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AnthropophagySolutionDto {
    // --- Group 1: Identity & Version ---
    pub project_name: String,
    pub repo_url: String,
    pub batch_id: String,
    #[serde(default)]
    pub user_tags: Vec<String>,
    #[serde(default)]
    pub intake_context_note: Option<String>,
    pub analyzed_version: String,
    #[serde(default)]
    pub latest_online_version: Option<String>,
    pub version_drift_detected: bool,
    pub stars_count: u64,
    pub spdx_license: String,
    pub license_policy_status: LicensePolicyStatus,
    #[serde(default)]
    pub stack_base: Vec<String>,
    pub repo_kind: RepoKind,

    // --- Group 2: Pipeline Control & HITL ---
    pub pipeline_status: PipelineStatus,
    #[serde(default)]
    pub last_completed_stage: Option<AnthropophagyStage>,
    pub human_decision: HumanDecision,
    pub human_priority: HumanPriority,
    #[serde(default)]
    pub human_notes: Option<String>,
    #[serde(default)]
    pub human_decided_at: Option<i64>,
    #[serde(default)]
    pub analyzed_at: Option<i64>,
    pub engine_signature: String,
    pub sgr_checkpoint_block: u8,
    pub retry_count: u32,
    #[serde(default)]
    pub last_error: Option<String>,

    // --- Group 3: Context & 3 Lenses ---
    pub declared_description: String,
    pub original_proposal_summary: String,
    pub lens_a_product_ux: String,
    pub lens_b_architecture: String,
    pub lens_c_operations: String,
    pub swarm_synthesis: String,
    pub existing_engine_overlap: String,

    // --- Group 4: Executive Verdict & Narrative Risks ---
    pub decision_rationale: String,
    pub executive_verdict: String,
    #[serde(default)]
    pub optimistic_cannibalization_bullets: Vec<String>,
    pub primary_risk: String,
    pub red_line_constraint: String,
    pub observations: String,
    pub where_ai_should_not_enter: String,

    // --- Group 5: Gold & Extractable Anatomy ---
    pub gold_to_extract: String,
    pub deep_pattern: String,
    pub transplantable_core: String,
    pub logic_math_heuristic: String,
    pub real_structural_problem: String,
    pub technical_nuance: String,
    pub integration_exact_role: String,
    #[serde(default)]
    pub must_components_product_ux: Vec<String>,
    #[serde(default)]
    pub must_components_architecture: Vec<String>,
    #[serde(default)]
    pub must_components_operations: Vec<String>,
    #[serde(default)]
    pub detected_toxic_deps: Vec<String>,
    #[serde(default)]
    pub do_not_absorb: Vec<String>,

    // --- Group 6: Taxonomy & v0.9.5 Landing Vectors ---
    pub terminal_classification: TerminalClassification,
    pub cannibalization_action: CannibalizationAction,
    pub category_macro: CategoryMacro,
    pub category_sub: String,
    pub extraction_horizon: ExtractionHorizon,
    pub integration_type: IntegrationType,
    pub capability_nature_primary: CapabilityNaturePrimary,
    pub architectural_topology: ArchitecturalTopology,
    #[serde(default)]
    pub landing_vectors: Vec<LandingVector>,
    #[serde(default)]
    pub target_crates: Vec<TargetCrate>,

    // --- Group 7: 16 Orthogonal Qualitative Axes ---
    pub temporal_stability: TemporalStability,
    pub bare_metal_fit: FitLevel4,
    pub extractability_level: FitLevel4,
    pub runtime_sovereignty_fit: FitLevel4,
    pub local_first_fit: FitLevel4,
    pub operability_level: FitLevel4,
    pub adoptability_friction: BurdenLevel,
    pub sustainability_level: Scale5,
    pub maintenance_evolution_burden: BurdenLevel,
    pub observability_recoverability: Scale5,
    pub degradation_behavior: DegradationBehavior,
    pub imperfection_tolerance: Scale5,
    pub discipline_dependency: DisciplineDependency,
    pub entropy_lockin_risk: RiskLevel4,
    pub design_misuse_risk: RiskLevel4,
    pub ethics_regulatory_risk: RiskLevel4,

    // --- Group 8: 11 Base Scores (0..=10) ---
    pub score_human_flow_value: u8,
    pub score_novelty_delta: u8,
    pub score_philosophical_fit: u8,
    pub score_bare_metal_fit: u8,
    pub score_architectural_extractability: u8,
    pub score_operability: u8,
    pub score_runtime_sovereignty: u8,
    pub score_model_logic_value: u8,
    pub score_ethics_safety: u8,
    pub score_creep_risk: u8,
    pub score_intrinsic_risk: u8,

    // --- Group 9: 7 Derived Scores, Validity & Embargo ---
    pub score_final: f64,
    pub score_overall_fit: f64,
    pub score_architectural_priority: f64,
    pub score_human_product_priority: f64,
    pub score_absorption_readiness: f64,
    pub score_operational_priority: f64,
    pub score_sustainability_adjusted_fit: f64,
    pub valid_from: i64,
    #[serde(default)]
    pub valid_to: Option<i64>,
    pub embargo_status: EmbargoStatus,
}

impl AnthropophagySolutionDto {
    /// Extracts the 11 base integer scores as a `BaseScoresDto`.
    pub fn base_scores(&self) -> BaseScoresDto {
        BaseScoresDto {
            human_flow_value: self.score_human_flow_value,
            novelty_delta: self.score_novelty_delta,
            philosophical_fit: self.score_philosophical_fit,
            bare_metal_fit: self.score_bare_metal_fit,
            architectural_extractability: self.score_architectural_extractability,
            operability: self.score_operability,
            runtime_sovereignty: self.score_runtime_sovereignty,
            model_logic_value: self.score_model_logic_value,
            ethics_safety: self.score_ethics_safety,
            creep_risk: self.score_creep_risk,
            intrinsic_risk: self.score_intrinsic_risk,
        }
    }

    /// Applies deterministic derived scores and embargo status in-place.
    pub fn apply_derived_scores(&mut self, derived: &DerivedScoresDto) {
        self.score_final = derived.score_final;
        self.score_overall_fit = derived.score_overall_fit;
        self.score_architectural_priority = derived.score_architectural_priority;
        self.score_human_product_priority = derived.score_human_product_priority;
        self.score_absorption_readiness = derived.score_absorption_readiness;
        self.score_operational_priority = derived.score_operational_priority;
        self.score_sustainability_adjusted_fit = derived.score_sustainability_adjusted_fit;
        self.embargo_status = derived.embargo_status;
    }
}

/// Lightweight summary projection for queues, HITL triage cards, and MCP query listings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AnthropophagyRepoSummaryDto {
    pub project_name: String,
    pub repo_url: String,
    pub batch_id: String,
    pub pipeline_status: PipelineStatus,
    pub human_decision: HumanDecision,
    pub human_priority: HumanPriority,
    pub terminal_classification: TerminalClassification,
    pub category_macro: CategoryMacro,
    pub spdx_license: String,
    pub license_policy_status: LicensePolicyStatus,
    pub stars_count: u64,
    pub analyzed_version: String,
    pub version_drift_detected: bool,
    pub score_overall_fit: f64,
    pub score_human_flow_value: u8,
    pub score_novelty_delta: u8,
    pub embargo_status: EmbargoStatus,
    pub original_proposal_summary: String,
    pub gold_to_extract: String,
}

/// Single dimension score from the native 0–100 blob quality auditor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlobQualityDimensionDto {
    pub dimension: String,
    pub score: f64,
    pub detail: String,
}

/// Aggregated 0–100 quality report for one harvested blob.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct BlobQualityScoreDto {
    pub total_score: f64,
    pub lei_iv_compliant: bool,
    pub dimensions: Vec<BlobQualityDimensionDto>,
}

/// Persisted Phase 0 static extraction artifact (`blob_01`..`blob_11`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlobArtifactDto {
    pub repo_id: String,
    pub artifact_type: String,
    pub payload_text: String,
    pub byte_size: usize,
    pub sha256: String,
    pub quality: BlobQualityScoreDto,
    pub extracted_at: i64,
}

/// Distilled essence produced from a raw blob (`blob_01`..`blob_09`, `blob_11`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EssenceArtifactDto {
    pub repo_id: String,
    pub essence_name: String,
    pub routing_zone: String,
    pub token_count: usize,
    pub model_used: String,
    pub payload_essence: String,
    pub distilled_at: i64,
}

/// Three-lens dialectical debate captured during Stage 4b.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SwarmDebateDto {
    pub repo_id: String,
    pub lens_a_json: String,
    pub lens_b_json: String,
    pub lens_c_json: String,
    pub models_used_json: String,
    pub phase_status: String,
    pub updated_at: i64,
}

/// Discriminating justification records validating Block 3 axes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block3JustificationDto {
    pub project_name: String,
    pub block_name: String,
    pub justifications_json: String,
    pub created_at: i64,
}

/// Point-in-time snapshot preserved before re-analyzing a repository version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolutionHistorySnapshotDto {
    pub snapshot_id: i64,
    pub project_name: String,
    pub analyzed_version: String,
    pub score_overall_fit: f64,
    pub terminal_classification: TerminalClassification,
    pub spdx_license: String,
    pub snapshot_json: String,
    pub captured_at: i64,
}

/// FinOps execution telemetry record for a single or batch run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnthropophagyRunRecordDto {
    pub run_id: String,
    pub batch_id: String,
    pub target_stage: RunTargetStage,
    pub status: String,
    pub repos_total: usize,
    pub repos_completed: usize,
    pub repos_failed: usize,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    pub total_cost_usd: f64,
    pub max_budget_usd: f64,
    pub started_at: i64,
    #[serde(default)]
    pub finished_at: Option<i64>,
}

/// Full 360° dossier returned for the Dashboard lateral drawer and `anthropophagy_get_dossier`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AnthropophagyDossierDto {
    pub solution: AnthropophagySolutionDto,
    #[serde(default)]
    pub score_breakdown: Vec<ScoreBreakdownItemDto>,
    #[serde(default)]
    pub blobs: Vec<BlobArtifactDto>,
    #[serde(default)]
    pub essences: Vec<EssenceArtifactDto>,
    #[serde(default)]
    pub debate: Option<SwarmDebateDto>,
    #[serde(default)]
    pub justifications: Vec<Block3JustificationDto>,
    #[serde(default)]
    pub history: Vec<SolutionHistorySnapshotDto>,
    #[serde(default)]
    pub runs: Vec<AnthropophagyRunRecordDto>,
}

/// Single item submitted in an enqueue request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnqueueRepoItemDto {
    pub repo_url: String,
    #[serde(default)]
    pub user_tags: Vec<String>,
    #[serde(default)]
    pub intake_context_note: Option<String>,
}

/// Request to enqueue 1..N repositories into the Anthropophagy queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EnqueueRequestDto {
    pub batch_id: String,
    #[serde(default)]
    pub items: Vec<EnqueueRepoItemDto>,
    #[serde(default)]
    pub raw_urls_text: Option<String>,
    #[serde(default)]
    pub auto_radar: bool,
    #[serde(default)]
    pub auto_triage: bool,
}

/// Outcome summary of an enqueue operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EnqueueResultDto {
    pub enqueued_count: usize,
    pub skipped_duplicates: usize,
    pub invalid_entries: Vec<String>,
    pub project_names: Vec<String>,
}

/// Request to import legacy rows from CSV, JSON, or an existing Google Sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportLegacyRequestDto {
    pub source_kind: String,
    #[serde(default)]
    pub batch_id: Option<String>,
    #[serde(default)]
    pub payload_text: Option<String>,
    #[serde(default)]
    pub spreadsheet_id: Option<String>,
    #[serde(default)]
    pub sheet_range: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
}

/// Outcome summary of a legacy import operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ImportResultDto {
    pub imported_count: usize,
    pub updated_count: usize,
    pub skipped_count: usize,
    pub errors: Vec<String>,
}

/// Request to execute a pipeline stage for a single repository or filtered batch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct BatchRunRequestDto {
    #[serde(default)]
    pub project_names: Vec<String>,
    #[serde(default)]
    pub batch_id: Option<String>,
    #[serde(default)]
    pub status_filter: Option<PipelineStatus>,
    #[serde(default)]
    pub target_stage: RunTargetStage,
    #[serde(default)]
    pub max_concurrency: Option<usize>,
    #[serde(default)]
    pub max_batch_cost_usd: Option<f64>,
}

/// Pre-flight FinOps estimate presented to the operator before launching a run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct BatchCostEstimateDto {
    pub repos_matched: usize,
    pub estimated_input_tokens: u64,
    pub estimated_output_tokens: u64,
    pub expected_cache_hit_ratio: f64,
    pub estimated_min_cost_usd: f64,
    pub estimated_max_cost_usd: f64,
    pub active_preset: Option<StagePreset>,
}

/// Single human HITL decision update payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanDecisionUpdateDto {
    pub project_name: String,
    pub decision: HumanDecision,
    #[serde(default)]
    pub priority: Option<HumanPriority>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub user_tags: Option<Vec<String>>,
}

/// Batch human HITL decision update payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchHumanDecisionDto {
    pub project_names: Vec<String>,
    pub decision: HumanDecision,
    #[serde(default)]
    pub priority: Option<HumanPriority>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Pre-configured UI view filters for the Master Table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AnthropophagyViewPreset {
    #[default]
    All,
    Hitl1Triage,
    Processing,
    Hitl2Decision,
    ActionMatrix,
    QuarantineRadar,
    ApprovedDeepAnalysis,
    Watchlist,
    Rejected,
}

/// Query parameters for searching, filtering, sorting, and paginating the Master Table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AnthropophagyQueryFilterDto {
    #[serde(default)]
    pub view: AnthropophagyViewPreset,
    #[serde(default)]
    pub search_query: Option<String>,
    #[serde(default)]
    pub batch_id: Option<String>,
    #[serde(default)]
    pub pipeline_status: Option<PipelineStatus>,
    #[serde(default)]
    pub category_macro: Option<CategoryMacro>,
    #[serde(default)]
    pub terminal_classification: Option<TerminalClassification>,
    #[serde(default)]
    pub license_policy: Option<LicensePolicyStatus>,
    #[serde(default)]
    pub sort_by: Option<String>,
    #[serde(default)]
    pub sort_desc: bool,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub offset: Option<usize>,
}

/// Paginated response for the Master Table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AnthropophagySolutionsPageDto {
    pub total_count: usize,
    pub hitl_pending_count: usize,
    pub items: Vec<AnthropophagySolutionDto>,
}

/// Availability probe result for one of the 4 static SAST sidecars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidecarHealthDto {
    pub name: String,
    pub available: bool,
    #[serde(default)]
    pub resolved_path: Option<String>,
    #[serde(default)]
    pub version_banner: Option<String>,
}

/// GitHub API quota telemetry surfaced in the Ingestion & Audit panels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GitHubRateLimitDto {
    pub token_configured: bool,
    #[serde(default)]
    pub remaining: Option<u32>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub reset_epoch: Option<i64>,
}

/// Overview KPIs, queue counters, FinOps totals, and sidecar readiness.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AnthropophagyOverviewDto {
    pub total_repos: usize,
    pub hitl_1_pending_count: usize,
    pub hitl_2_pending_count: usize,
    pub hitl_total_pending: usize,
    pub approved_deep_analysis_count: usize,
    pub quarantine_count: usize,
    pub active_runs_count: usize,
    pub total_cost_usd: f64,
    pub avg_cost_per_repo_usd: f64,
    pub avg_cache_hit_ratio: f64,
    pub avg_blob_quality_score: f64,
    pub github_rate_limit: GitHubRateLimitDto,
    pub sidecars: Vec<SidecarHealthDto>,
}

/// Real-time Server-Sent Events emitted during batch runs, decisions, and drift scans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum AnthropophagySseEvent {
    RunStarted {
        run_id: String,
        batch_id: String,
        repos_total: usize,
        target_stage: RunTargetStage,
        max_budget_usd: f64,
    },
    RepoStageStarted {
        run_id: String,
        project_name: String,
        stage: AnthropophagyStage,
    },
    RepoBlobProgress {
        run_id: String,
        project_name: String,
        blob_index: usize,
        blobs_total: usize,
        artifact_type: String,
        quality_score: f64,
    },
    RepoStageCompleted {
        run_id: String,
        project_name: String,
        stage: AnthropophagyStage,
        new_status: PipelineStatus,
        cost_usd: f64,
        cached_tokens: u64,
    },
    RepoFailed {
        run_id: String,
        project_name: String,
        stage: AnthropophagyStage,
        error: String,
    },
    BudgetCapReached {
        run_id: String,
        spent_usd: f64,
        max_budget_usd: f64,
    },
    RunCompleted {
        run_id: String,
        repos_completed: usize,
        repos_failed: usize,
        total_cost_usd: f64,
    },
    RunCancelled {
        run_id: String,
        repos_completed: usize,
        total_cost_usd: f64,
    },
    DecisionUpdated {
        project_name: String,
        decision: HumanDecision,
        new_status: PipelineStatus,
    },
    DriftDetected {
        project_name: String,
        analyzed_version: String,
        latest_online_version: String,
    },
    StreamResyncRequired {
        skipped: u64,
    },
}

/// Request payload dispatched through `AnthropophagyLlmPort` by `souls_anthropophagy`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnthropophagyLlmRequest {
    pub slot: StageModelSlot,
    pub system_prompt: String,
    #[serde(default)]
    pub cached_context: Option<String>,
    pub user_prompt: String,
    #[serde(default)]
    pub json_schema: Option<Value>,
    pub json_mode: bool,
    pub binding: StageModelBindingDto,
}

/// Response payload returned by `AnthropophagyLlmPort` with real FinOps telemetry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AnthropophagyLlmResponse {
    pub content: String,
    pub model_used: String,
    pub provider_used: String,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
    pub latency_ms: u64,
    pub used_fallback: bool,
}

/// Reserved Stage F5 contract for future Deep Analysis decomposition into worker tasks/PRs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DeepComponentDraftDto {
    pub component_id: String,
    pub project_name: String,
    pub component_name: String,
    pub purpose: String,
    pub inputs_summary: String,
    pub outputs_summary: String,
    pub public_api_contract: String,
    pub internal_modules: Vec<String>,
    pub dependencies: Vec<String>,
    pub risks: Vec<String>,
    pub tests_hint: String,
    pub integration_steps: Vec<String>,
    pub target_crate: Option<TargetCrate>,
    pub model_used: String,
    pub cost_usd: f64,
    pub created_at: i64,
}

// =============================================================================
// UNIT TESTS
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoring_weights_default_validates_and_rejects_invalid_configs() {
        let defaults = ScoringWeightsDto::default();
        assert!(defaults.validate().is_ok());

        let mut bad_sum = defaults.clone();
        bad_sum.human_flow_value = 0.50;
        assert!(bad_sum.validate().is_err());

        let mut negative = defaults.clone();
        negative.bare_metal_fit = -0.05;
        assert!(negative.validate().is_err());

        let mut bad_penalty = defaults;
        bad_penalty.creep_risk_penalty = 0.75;
        assert!(bad_penalty.validate().is_err());
    }

    #[test]
    fn compute_derived_scores_calculates_weighted_fit_clamp_and_breakdown() {
        let base = BaseScoresDto {
            human_flow_value: 9,
            novelty_delta: 8,
            philosophical_fit: 8,
            bare_metal_fit: 7,
            architectural_extractability: 8,
            operability: 7,
            runtime_sovereignty: 9,
            model_logic_value: 8,
            ethics_safety: 9,
            creep_risk: 2,
            intrinsic_risk: 1,
        };
        let weights = ScoringWeightsDto::default();
        let derived = compute_derived_scores(&base, &weights);

        assert_eq!(derived.breakdown.len(), 10);
        assert_eq!(derived.embargo_status, EmbargoStatus::Free);
        // 0.22*9 + 0.20*8 + 0.15*8 + 0.13*8 + 0.10*7 + 0.08*9 + 0.06*7 + 0.06*8 - 0.10*2 - 0.10*1
        // = 1.98 + 1.60 + 1.20 + 1.04 + 0.70 + 0.72 + 0.42 + 0.48 - 0.20 - 0.10 = 7.84 -> 7.8
        assert!((derived.score_overall_fit - 7.8).abs() < 1e-6);
        assert!((0.0..=10.0).contains(&derived.score_sustainability_adjusted_fit));

        // Clamp lower bound when risk penalties dominate zero positive scores
        let terrible = BaseScoresDto {
            creep_risk: 10,
            intrinsic_risk: 10,
            ..Default::default()
        };
        let clamped_low = compute_derived_scores(&terrible, &weights);
        assert_eq!(clamped_low.score_overall_fit, 0.0);
        assert_eq!(clamped_low.score_sustainability_adjusted_fit, 0.0);
    }

    #[test]
    fn evaluate_embargo_triggers_only_on_inflated_profiles() {
        let inflated = BaseScoresDto {
            human_flow_value: 10,
            novelty_delta: 9,
            philosophical_fit: 9,
            bare_metal_fit: 9,
            architectural_extractability: 9,
            operability: 9,
            runtime_sovereignty: 8,
            model_logic_value: 9,
            ethics_safety: 8,
            creep_risk: 1,
            intrinsic_risk: 0,
        };
        assert_eq!(evaluate_embargo(&inflated), EmbargoStatus::Embargoed);

        let realistic = BaseScoresDto {
            creep_risk: 3,
            ..inflated
        };
        assert_eq!(evaluate_embargo(&realistic), EmbargoStatus::Free);
    }

    #[test]
    fn pipeline_status_transitions_transient_and_hitl_flags() {
        assert!(PipelineStatus::Harvesting.is_transient());
        assert!(PipelineStatus::Distilling.is_transient());
        assert!(PipelineStatus::SwarmDebating.is_transient());
        assert!(PipelineStatus::Synthesizing.is_transient());
        assert!(!PipelineStatus::ReadyForHitlDecision.is_transient());

        assert!(PipelineStatus::TriagedAwaitingHitl.is_hitl_pending());
        assert!(PipelineStatus::ReadyForHitlDecision.is_hitl_pending());
        assert!(!PipelineStatus::ApprovedForDeepAnalysis.is_hitl_pending());

        assert!(PipelineStatus::IntakePending.can_transition_to(PipelineStatus::QueuedForTriage));
        assert!(!PipelineStatus::IntakePending.can_transition_to(PipelineStatus::ReadyForHitlDecision));
        assert!(PipelineStatus::TriagedAwaitingHitl.can_transition_to(PipelineStatus::ApprovedForHarvest));
        assert!(PipelineStatus::ReadyForHitlDecision.can_transition_to(PipelineStatus::ApprovedForDeepAnalysis));
        assert!(PipelineStatus::Synthesizing.can_transition_to(PipelineStatus::SwarmDebating));
        assert_eq!(
            PipelineStatus::from_str_lossy("approved_for_deep_analysis"),
            PipelineStatus::ApprovedForDeepAnalysis
        );
        assert_eq!(
            PipelineStatus::from_str_lossy("unknown_value"),
            PipelineStatus::IntakePending
        );
    }

    #[test]
    fn stage_model_matrix_presets_populate_all_seven_slots() {
        for preset in [
            StagePreset::Economic,
            StagePreset::Balanced,
            StagePreset::MaxPrecision,
        ] {
            let matrix = StageModelMatrixDto::for_preset(preset);
            assert_eq!(matrix.bindings.len(), ALL_STAGE_MODEL_SLOTS.len());
            for slot in ALL_STAGE_MODEL_SLOTS {
                assert!(
                    matrix.binding_for(slot).is_some(),
                    "Missing slot {slot:?} in preset {preset:?}"
                );
            }
        }
    }

    #[test]
    fn solution_dossier_and_sse_event_roundtrip_serde() {
        let mut solution = AnthropophagySolutionDto {
            project_name: "tokio-rs/tokio".to_string(),
            repo_url: "https://github.com/tokio-rs/tokio".to_string(),
            batch_id: "batch_async_01".to_string(),
            user_tags: vec!["#async".to_string(), "#runtime".to_string()],
            intake_context_note: Some("Compare cancellation patterns".to_string()),
            analyzed_version: "tokio-1.40.0".to_string(),
            pipeline_status: PipelineStatus::ReadyForHitlDecision,
            terminal_classification: TerminalClassification::AbsorbConcept,
            landing_vectors: vec![LandingVector::RustCrate],
            target_crates: vec![TargetCrate::SoulsCore],
            score_human_flow_value: 7,
            score_novelty_delta: 6,
            score_model_logic_value: 9,
            score_architectural_extractability: 8,
            ..Default::default()
        };
        let derived = compute_derived_scores(&solution.base_scores(), &ScoringWeightsDto::default());
        solution.apply_derived_scores(&derived);

        let dossier = AnthropophagyDossierDto {
            solution,
            score_breakdown: derived.breakdown,
            ..Default::default()
        };
        let json = serde_json::to_string(&dossier).expect("serialize dossier");
        let parsed: AnthropophagyDossierDto =
            serde_json::from_str(&json).expect("deserialize dossier");
        assert_eq!(parsed.solution.project_name, "tokio-rs/tokio");
        assert_eq!(parsed.score_breakdown.len(), 10);

        let event = AnthropophagySseEvent::RepoStageCompleted {
            run_id: "run_1".to_string(),
            project_name: "tokio-rs/tokio".to_string(),
            stage: AnthropophagyStage::Synthesis,
            new_status: PipelineStatus::ReadyForHitlDecision,
            cost_usd: 0.042,
            cached_tokens: 18_400,
        };
        let ev_json = serde_json::to_string(&event).expect("serialize sse event");
        assert!(ev_json.contains("\"event\":\"repo_stage_completed\""));
        let ev_parsed: AnthropophagySseEvent =
            serde_json::from_str(&ev_json).expect("deserialize sse event");
        assert_eq!(ev_parsed, event);

        let resync = AnthropophagySseEvent::StreamResyncRequired { skipped: 7 };
        let resync_json = serde_json::to_string(&resync).expect("serialize resync event");
        assert!(resync_json.contains("\"event\":\"stream_resync_required\""));
        let resync_parsed: AnthropophagySseEvent =
            serde_json::from_str(&resync_json).expect("deserialize resync event");
        assert_eq!(resync_parsed, resync);
    }

    #[test]
    fn pipeline_status_gate1_copyleft_watchlist_and_undo_transitions() {
        assert!(PipelineStatus::TriagedAwaitingHitl.can_transition_to(PipelineStatus::ApprovedForHarvest));
        assert!(PipelineStatus::TriagedAwaitingHitl.can_transition_to(PipelineStatus::InspirationReference));
        assert!(PipelineStatus::TriagedAwaitingHitl.can_transition_to(PipelineStatus::Watchlist));
        assert!(PipelineStatus::TriagedAwaitingHitl.can_transition_to(PipelineStatus::Rejected));

        assert!(PipelineStatus::ApprovedForHarvest.can_transition_to(PipelineStatus::TriagedAwaitingHitl));

        for reversible in [
            PipelineStatus::InspirationReference,
            PipelineStatus::Watchlist,
            PipelineStatus::Rejected,
        ] {
            assert!(reversible.can_transition_to(PipelineStatus::TriagedAwaitingHitl));
            assert!(reversible.can_transition_to(PipelineStatus::ReadyForHitlDecision));
        }

        assert!(!PipelineStatus::ApprovedForDeepAnalysis.can_transition_to(PipelineStatus::TriagedAwaitingHitl));
        assert!(PipelineStatus::ApprovedForDeepAnalysis.can_transition_to(PipelineStatus::ReadyForHitlDecision));
        assert!(!PipelineStatus::IntakePending.can_transition_to(PipelineStatus::ApprovedForDeepAnalysis));
    }

    #[test]
    fn config_dtos_deserialize_without_updated_at() {
        let prompts_empty: PromptOverridesDto =
            serde_json::from_str("{}").expect("empty prompt overrides");
        assert_eq!(prompts_empty.updated_at, 0);
        assert_eq!(prompts_empty.scout_criteria, None);

        let prompts_partial: PromptOverridesDto =
            serde_json::from_str(r#"{"scout_criteria":"Foco"}"#).expect("partial prompt overrides");
        assert_eq!(prompts_partial.scout_criteria.as_deref(), Some("Foco"));
        assert_eq!(prompts_partial.updated_at, 0);

        let canon_empty: StrategicFocusConfigDto =
            serde_json::from_str("{}").expect("empty strategic focus config");
        assert_eq!(canon_empty.updated_at, 0);
        assert!(canon_empty.priorities_markdown.is_empty());
        assert!(canon_empty.deprioritize_markdown.is_empty());
    }

    #[test]
    fn license_firewall_helpers_fail_closed_for_non_permissive_and_classify_actions() {
        assert!(!LicensePolicyStatus::Permissive.blocks_code_absorption());
        assert!(LicensePolicyStatus::Permissive.firewall_banner().is_empty());

        for blocked in [
            LicensePolicyStatus::CopyleftViral,
            LicensePolicyStatus::Restrictive,
            LicensePolicyStatus::Unknown,
        ] {
            assert!(blocked.blocks_code_absorption());
            assert!(!blocked.firewall_banner().is_empty());
        }

        for code_action in [
            CannibalizationAction::RustCrateModule,
            CannibalizationAction::McpTool,
            CannibalizationAction::ProceduralSkill,
            CannibalizationAction::DashboardSpaSurface,
            CannibalizationAction::MemoryDdlGraphSchema,
            CannibalizationAction::EvolutiveHarnessFiber,
            CannibalizationAction::LifeAutomationWorkflow,
            CannibalizationAction::DataModelSchema,
            CannibalizationAction::SandboxMechanism,
        ] {
            assert!(code_action.is_code_absorption());
        }

        for non_code_action in [
            CannibalizationAction::PromptHeuristicSeed,
            CannibalizationAction::ProtocolStandard,
            CannibalizationAction::Concept,
            CannibalizationAction::UxPattern,
            CannibalizationAction::NoAbsorption,
            CannibalizationAction::Unknown,
        ] {
            assert!(!non_code_action.is_code_absorption());
        }

        for code_term in [
            TerminalClassification::StackCorePlanA1,
            TerminalClassification::StackCorePlanA2,
            TerminalClassification::StackCorePlanB,
            TerminalClassification::IntegrateAsComponent,
            TerminalClassification::AbsorbPartially,
        ] {
            assert!(code_term.is_code_absorption());
        }

        for non_code_term in [
            TerminalClassification::AbsorbConcept,
            TerminalClassification::UseAsInspirationOnly,
            TerminalClassification::Reject,
            TerminalClassification::ShortCircuit,
            TerminalClassification::Unknown,
        ] {
            assert!(!non_code_term.is_code_absorption());
        }
    }
}
