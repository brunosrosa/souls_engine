//! Canonical FrankenSQLite STRICT + FTS5 DDL manifest for `souls_anthropophagy.db`.

/// Idempotent schema initialization manifest (10 STRICT tables, FTS5 + triggers, indexes, 3 views).
pub const ANTHROPOPHAGY_DDL_MANIFEST: &str = r#"
CREATE TABLE IF NOT EXISTS anthropophagy_repos (
    project_name TEXT PRIMARY KEY NOT NULL,
    repo_url TEXT NOT NULL UNIQUE,
    batch_id TEXT NOT NULL,
    user_tags_json TEXT NOT NULL DEFAULT '[]',
    intake_context_note TEXT,
    pipeline_status TEXT NOT NULL DEFAULT 'intake_pending',
    last_completed_stage TEXT,
    etag TEXT,
    analyzed_version TEXT NOT NULL DEFAULT '',
    latest_online_version TEXT,
    version_drift_detected INTEGER NOT NULL DEFAULT 0 CHECK(version_drift_detected IN (0, 1)),
    stars_count INTEGER NOT NULL DEFAULT 0,
    spdx_license TEXT NOT NULL DEFAULT '',
    license_policy_status TEXT NOT NULL DEFAULT 'unknown',
    stack_base_json TEXT NOT NULL DEFAULT '[]',
    repo_kind TEXT NOT NULL DEFAULT 'unknown',
    human_decision TEXT NOT NULL DEFAULT 'undecided',
    human_priority TEXT NOT NULL DEFAULT 'none',
    human_notes TEXT,
    human_decided_at INTEGER,
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_anthro_repos_status
    ON anthropophagy_repos (pipeline_status, updated_at DESC);

CREATE INDEX IF NOT EXISTS idx_anthro_repos_batch
    ON anthropophagy_repos (batch_id, pipeline_status);

CREATE INDEX IF NOT EXISTS idx_anthro_repos_decision
    ON anthropophagy_repos (human_decision, human_priority);

CREATE TABLE IF NOT EXISTS anthropophagy_blobs (
    blob_id INTEGER PRIMARY KEY AUTOINCREMENT,
    repo_id TEXT NOT NULL,
    artifact_type TEXT NOT NULL,
    payload_text TEXT NOT NULL,
    byte_size INTEGER NOT NULL,
    quality_score REAL NOT NULL DEFAULT 0.0,
    quality_detail_json TEXT NOT NULL DEFAULT '{}',
    sha256 TEXT NOT NULL,
    extracted_at INTEGER NOT NULL,
    UNIQUE(repo_id, artifact_type),
    FOREIGN KEY(repo_id) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE INDEX IF NOT EXISTS idx_anthro_blobs_repo
    ON anthropophagy_blobs (repo_id, artifact_type);

CREATE TABLE IF NOT EXISTS anthropophagy_essences (
    essence_id INTEGER PRIMARY KEY AUTOINCREMENT,
    repo_id TEXT NOT NULL,
    essence_name TEXT NOT NULL,
    routing_zone TEXT NOT NULL,
    token_count INTEGER NOT NULL DEFAULT 0,
    model_used TEXT NOT NULL DEFAULT '',
    payload_essence TEXT NOT NULL,
    distilled_at INTEGER NOT NULL,
    UNIQUE(repo_id, essence_name),
    FOREIGN KEY(repo_id) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS anthropophagy_packages (
    package_id INTEGER PRIMARY KEY AUTOINCREMENT,
    repo_id TEXT NOT NULL,
    package_name TEXT NOT NULL CHECK(package_name IN ('A', 'B', 'C')),
    repo_kind TEXT NOT NULL DEFAULT 'unknown',
    token_estimate INTEGER NOT NULL DEFAULT 0,
    payload_package TEXT NOT NULL,
    assembled_at INTEGER NOT NULL,
    UNIQUE(repo_id, package_name),
    FOREIGN KEY(repo_id) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS anthropophagy_debates (
    repo_id TEXT PRIMARY KEY NOT NULL,
    lens_a_json TEXT NOT NULL DEFAULT '{}',
    lens_b_json TEXT NOT NULL DEFAULT '{}',
    lens_c_json TEXT NOT NULL DEFAULT '{}',
    models_used_json TEXT NOT NULL DEFAULT '{}',
    phase_status TEXT NOT NULL DEFAULT 'pending',
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(repo_id) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS anthropophagy_solutions (
    project_name TEXT PRIMARY KEY NOT NULL,
    declared_description TEXT NOT NULL DEFAULT '',
    original_proposal_summary TEXT NOT NULL DEFAULT '',
    lens_a_product_ux TEXT NOT NULL DEFAULT '',
    lens_b_architecture TEXT NOT NULL DEFAULT '',
    lens_c_operations TEXT NOT NULL DEFAULT '',
    swarm_synthesis TEXT NOT NULL DEFAULT '',
    existing_engine_overlap TEXT NOT NULL DEFAULT '',
    decision_rationale TEXT NOT NULL DEFAULT '',
    executive_verdict TEXT NOT NULL DEFAULT '',
    optimistic_cannibalization_bullets_json TEXT NOT NULL DEFAULT '[]',
    primary_risk TEXT NOT NULL DEFAULT '',
    red_line_constraint TEXT NOT NULL DEFAULT '',
    observations TEXT NOT NULL DEFAULT '',
    where_ai_should_not_enter TEXT NOT NULL DEFAULT '',
    gold_to_extract TEXT NOT NULL DEFAULT '',
    deep_pattern TEXT NOT NULL DEFAULT '',
    transplantable_core TEXT NOT NULL DEFAULT '',
    logic_math_heuristic TEXT NOT NULL DEFAULT '',
    real_structural_problem TEXT NOT NULL DEFAULT '',
    technical_nuance TEXT NOT NULL DEFAULT '',
    integration_exact_role TEXT NOT NULL DEFAULT '',
    must_components_product_ux_json TEXT NOT NULL DEFAULT '[]',
    must_components_architecture_json TEXT NOT NULL DEFAULT '[]',
    must_components_operations_json TEXT NOT NULL DEFAULT '[]',
    detected_toxic_deps_json TEXT NOT NULL DEFAULT '[]',
    do_not_absorb_json TEXT NOT NULL DEFAULT '[]',
    terminal_classification TEXT NOT NULL DEFAULT 'UNKNOWN',
    cannibalization_action TEXT NOT NULL DEFAULT 'unknown',
    category_macro TEXT NOT NULL DEFAULT 'unknown',
    category_sub TEXT NOT NULL DEFAULT '',
    extraction_horizon TEXT NOT NULL DEFAULT 'unknown',
    integration_type TEXT NOT NULL DEFAULT 'unknown',
    capability_nature_primary TEXT NOT NULL DEFAULT 'unknown',
    architectural_topology TEXT NOT NULL DEFAULT 'unknown',
    landing_vectors_json TEXT NOT NULL DEFAULT '[]',
    target_crates_json TEXT NOT NULL DEFAULT '[]',
    temporal_stability TEXT NOT NULL DEFAULT 'unknown',
    bare_metal_fit TEXT NOT NULL DEFAULT 'unknown',
    extractability_level TEXT NOT NULL DEFAULT 'unknown',
    runtime_sovereignty_fit TEXT NOT NULL DEFAULT 'unknown',
    local_first_fit TEXT NOT NULL DEFAULT 'unknown',
    operability_level TEXT NOT NULL DEFAULT 'unknown',
    adoptability_friction TEXT NOT NULL DEFAULT 'unknown',
    sustainability_level TEXT NOT NULL DEFAULT 'unknown',
    maintenance_evolution_burden TEXT NOT NULL DEFAULT 'unknown',
    observability_recoverability TEXT NOT NULL DEFAULT 'unknown',
    degradation_behavior TEXT NOT NULL DEFAULT 'unknown',
    imperfection_tolerance TEXT NOT NULL DEFAULT 'unknown',
    discipline_dependency TEXT NOT NULL DEFAULT 'unknown',
    entropy_lockin_risk TEXT NOT NULL DEFAULT 'unknown',
    design_misuse_risk TEXT NOT NULL DEFAULT 'unknown',
    ethics_regulatory_risk TEXT NOT NULL DEFAULT 'unknown',
    score_human_flow_value INTEGER NOT NULL DEFAULT 0,
    score_novelty_delta INTEGER NOT NULL DEFAULT 0,
    score_philosophical_fit INTEGER NOT NULL DEFAULT 0,
    score_bare_metal_fit INTEGER NOT NULL DEFAULT 0,
    score_architectural_extractability INTEGER NOT NULL DEFAULT 0,
    score_operability INTEGER NOT NULL DEFAULT 0,
    score_runtime_sovereignty INTEGER NOT NULL DEFAULT 0,
    score_model_logic_value INTEGER NOT NULL DEFAULT 0,
    score_ethics_safety INTEGER NOT NULL DEFAULT 0,
    score_creep_risk INTEGER NOT NULL DEFAULT 0,
    score_intrinsic_risk INTEGER NOT NULL DEFAULT 0,
    score_final REAL NOT NULL DEFAULT 0.0,
    score_overall_fit REAL NOT NULL DEFAULT 0.0,
    score_architectural_priority REAL NOT NULL DEFAULT 0.0,
    score_human_product_priority REAL NOT NULL DEFAULT 0.0,
    score_absorption_readiness REAL NOT NULL DEFAULT 0.0,
    score_operational_priority REAL NOT NULL DEFAULT 0.0,
    score_sustainability_adjusted_fit REAL NOT NULL DEFAULT 0.0,
    valid_from INTEGER NOT NULL DEFAULT 0,
    valid_to INTEGER,
    embargo_status TEXT NOT NULL DEFAULT 'free',
    engine_signature TEXT NOT NULL DEFAULT '',
    sgr_checkpoint_block INTEGER NOT NULL DEFAULT 0,
    analyzed_at INTEGER,
    FOREIGN KEY(project_name) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE INDEX IF NOT EXISTS idx_anthro_sol_fit
    ON anthropophagy_solutions (score_overall_fit DESC, score_human_flow_value DESC);

CREATE INDEX IF NOT EXISTS idx_anthro_sol_class
    ON anthropophagy_solutions (terminal_classification, category_macro, embargo_status);

CREATE VIRTUAL TABLE IF NOT EXISTS anthropophagy_solutions_fts USING fts5 (
    project_name UNINDEXED,
    declared_description,
    original_proposal_summary,
    gold_to_extract,
    deep_pattern,
    transplantable_core,
    logic_math_heuristic,
    executive_verdict,
    existing_engine_overlap,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER IF NOT EXISTS trg_anthro_sol_ai
AFTER INSERT ON anthropophagy_solutions BEGIN
    INSERT INTO anthropophagy_solutions_fts (
        rowid,
        project_name,
        declared_description,
        original_proposal_summary,
        gold_to_extract,
        deep_pattern,
        transplantable_core,
        logic_math_heuristic,
        executive_verdict,
        existing_engine_overlap
    ) VALUES (
        new.rowid,
        new.project_name,
        new.declared_description,
        new.original_proposal_summary,
        new.gold_to_extract,
        new.deep_pattern,
        new.transplantable_core,
        new.logic_math_heuristic,
        new.executive_verdict,
        new.existing_engine_overlap
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_anthro_sol_ad
AFTER DELETE ON anthropophagy_solutions BEGIN
    DELETE FROM anthropophagy_solutions_fts WHERE rowid = old.rowid;
END;

CREATE TRIGGER IF NOT EXISTS trg_anthro_sol_au
AFTER UPDATE OF
    declared_description,
    original_proposal_summary,
    gold_to_extract,
    deep_pattern,
    transplantable_core,
    logic_math_heuristic,
    executive_verdict,
    existing_engine_overlap
ON anthropophagy_solutions BEGIN
    DELETE FROM anthropophagy_solutions_fts WHERE rowid = old.rowid;
    INSERT INTO anthropophagy_solutions_fts (
        rowid,
        project_name,
        declared_description,
        original_proposal_summary,
        gold_to_extract,
        deep_pattern,
        transplantable_core,
        logic_math_heuristic,
        executive_verdict,
        existing_engine_overlap
    ) VALUES (
        new.rowid,
        new.project_name,
        new.declared_description,
        new.original_proposal_summary,
        new.gold_to_extract,
        new.deep_pattern,
        new.transplantable_core,
        new.logic_math_heuristic,
        new.executive_verdict,
        new.existing_engine_overlap
    );
END;

CREATE TABLE IF NOT EXISTS anthropophagy_justifications (
    project_name TEXT NOT NULL,
    block_name TEXT NOT NULL,
    justifications_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY(project_name, block_name),
    FOREIGN KEY(project_name) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS anthropophagy_solution_history (
    snapshot_id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_name TEXT NOT NULL,
    analyzed_version TEXT NOT NULL,
    score_overall_fit REAL NOT NULL,
    terminal_classification TEXT NOT NULL,
    spdx_license TEXT NOT NULL,
    snapshot_json TEXT NOT NULL,
    captured_at INTEGER NOT NULL,
    FOREIGN KEY(project_name) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE INDEX IF NOT EXISTS idx_anthro_hist_proj
    ON anthropophagy_solution_history (project_name, captured_at DESC);

CREATE TABLE IF NOT EXISTS anthropophagy_runs (
    run_id TEXT PRIMARY KEY NOT NULL,
    batch_id TEXT NOT NULL,
    target_stage TEXT NOT NULL,
    status TEXT NOT NULL,
    repos_total INTEGER NOT NULL,
    repos_completed INTEGER NOT NULL DEFAULT 0,
    repos_failed INTEGER NOT NULL DEFAULT 0,
    input_tokens INTEGER NOT NULL DEFAULT 0,
    cached_input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    total_cost_usd REAL NOT NULL DEFAULT 0.0,
    max_budget_usd REAL NOT NULL DEFAULT 0.0,
    started_at INTEGER NOT NULL,
    finished_at INTEGER
) STRICT;

CREATE INDEX IF NOT EXISTS idx_anthro_runs_started
    ON anthropophagy_runs (started_at DESC);

CREATE TABLE IF NOT EXISTS anthropophagy_deep_components (
    component_id TEXT NOT NULL,
    project_name TEXT NOT NULL,
    component_name TEXT NOT NULL,
    purpose TEXT NOT NULL,
    inputs_summary TEXT NOT NULL,
    outputs_summary TEXT NOT NULL,
    public_api_contract TEXT NOT NULL,
    internal_modules_json TEXT NOT NULL DEFAULT '[]',
    dependencies_json TEXT NOT NULL DEFAULT '[]',
    risks_json TEXT NOT NULL DEFAULT '[]',
    tests_hint TEXT NOT NULL DEFAULT '',
    integration_steps_json TEXT NOT NULL DEFAULT '[]',
    target_crate TEXT,
    model_used TEXT NOT NULL DEFAULT '',
    cost_usd REAL NOT NULL DEFAULT 0.0,
    created_at INTEGER NOT NULL,
    PRIMARY KEY(project_name, component_id),
    FOREIGN KEY(project_name) REFERENCES anthropophagy_repos(project_name) ON DELETE CASCADE
) STRICT;

CREATE VIEW IF NOT EXISTS vw_action_matrix AS
SELECT
    r.project_name,
    r.batch_id,
    r.pipeline_status,
    r.human_decision,
    s.terminal_classification,
    s.cannibalization_action,
    s.transplantable_core,
    s.score_overall_fit,
    s.score_architectural_priority,
    s.score_absorption_readiness
FROM anthropophagy_repos r
JOIN anthropophagy_solutions s ON s.project_name = r.project_name
WHERE s.terminal_classification IN (
    'STACK_CORE_PLAN_A1',
    'STACK_CORE_PLAN_A2',
    'STACK_CORE_PLAN_B',
    'INTEGRATE_AS_COMPONENT',
    'ABSORB_PARTIALLY'
)
AND s.embargo_status = 'free';

CREATE VIEW IF NOT EXISTS vw_quarantine_radar AS
SELECT
    r.project_name,
    r.batch_id,
    r.pipeline_status,
    r.license_policy_status,
    r.version_drift_detected,
    COALESCE(s.embargo_status, 'free') AS embargo_status,
    COALESCE(s.entropy_lockin_risk, 'low') AS entropy_lockin_risk,
    COALESCE(s.design_misuse_risk, 'low') AS design_misuse_risk,
    COALESCE(s.ethics_regulatory_risk, 'low') AS ethics_regulatory_risk,
    COALESCE(s.primary_risk, '') AS primary_risk,
    COALESCE(s.score_overall_fit, 0.0) AS score_overall_fit
FROM anthropophagy_repos r
LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name
WHERE COALESCE(s.embargo_status, 'free') = 'embargoed'
   OR COALESCE(s.entropy_lockin_risk, 'low') IN ('high', 'critical')
   OR COALESCE(s.design_misuse_risk, 'low') IN ('high', 'critical')
   OR COALESCE(s.ethics_regulatory_risk, 'low') IN ('high', 'critical')
   OR r.license_policy_status IN ('copyleft_viral', 'restrictive')
   OR r.version_drift_detected = 1;

CREATE VIEW IF NOT EXISTS vw_ecosystem_topology AS
SELECT
    s.category_macro,
    s.architectural_topology,
    s.capability_nature_primary,
    COUNT(*) AS solution_count,
    ROUND(AVG(s.score_overall_fit), 2) AS avg_overall_fit
FROM anthropophagy_solutions s
GROUP BY s.category_macro, s.architectural_topology, s.capability_nature_primary;
"#;
