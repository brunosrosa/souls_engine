//! V7 Prompts anchored in Souls Engine v0.9.5 (Double Helix, 11 Crates, Prefix-Cache-Safe).
//!
//! Keeps editable analytical criteria (`PromptOverridesDto`) strictly separated from locked JSON
//! contracts, and places variable repository inputs strictly in the prompt suffix.

use souls_protocol::{PromptOverridesDto, RepoKind};

fn with_override(default_criteria: &str, custom: Option<&str>) -> String {
    match custom.map(str::trim).filter(|s| !s.is_empty()) {
        Some(ov) => format!("{default_criteria}\n\n## Operator Custom Criteria Override\n{ov}"),
        None => default_criteria.to_string(),
    }
}

/// Builds `(system_prompt, user_prompt)` for Stage 2 (Scout Triage).
pub fn scout_prompts(
    overrides: &PromptOverridesDto,
    project_name: &str,
    intake_note: Option<&str>,
    readme_snippet: &str,
) -> (String, String) {
    let criteria = with_override(
        "Evaluate whether this open-source repository delivers genuine value for the Souls Engine (Double Helix: tangible daily life / anti-Flow-Debt value OR clean bare-metal Rust/AST/Memory/FinOps algorithms). Classify its macro category accurately.",
        overrides.scout_criteria.as_deref(),
    );

    let system = format!(
        "You are Stage 2 Scout Triage for Souls Anthropophagy (Souls Engine v0.9.5).\n\
         {criteria}\n\n\
         Return STRICTLY a valid JSON object (no markdown fences) with these exact keys:\n\
         - \"original_proposal_summary\": concise neutral technical summary in PT-BR (max 400 chars)\n\
         - \"category_macro\": one of [\"memory_knowledge\", \"ast_code_intelligence\", \"inference_silicon\", \"routing_finops\", \"agent_orchestration\", \"multimodal_perception\", \"security_sandbox\", \"personal_life_hub\", \"ui_observability\", \"core_infrastructure\", \"unknown\"]\n\
         - \"category_sub\": short specific subcategory string (e.g. \"CSR Graph Index\", \"Audio VAD\")\n\
         - \"relevance_signal\": one of [\"high_value\", \"moderate\", \"low_noise\", \"toxic_monolith\"]"
    );

    let note_block = intake_note
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|n| format!("Operator Intake Note (\"Why I saved this\"): {n}\n"))
        .unwrap_or_default();

    let user = format!(
        "Repository: {project_name}\n{note_block}\nREADME Excerpt:\n{readme_snippet}"
    );

    (system, user)
}

/// Builds specialized distillation system prompts for all 10 non-canon blobs (fixing legacy name mismatch).
pub fn distiller_system_prompt(artifact_type: &str, overrides: &PromptOverridesDto) -> String {
    let specialized = match artifact_type {
        "blob_01_promessa_readme" => {
            "Distill the repository promise, concrete user workflows, problem solved, and value proposition."
        }
        "blob_02_dependency_manifest" => {
            "Distill runtime dependencies, toxic bloat (Electron/Node/JVM/Docker), native crates, and license constraints."
        }
        "blob_03_test_intent" => {
            "Distill behavioral invariants, edge cases, and verification strategies expressed in the test suite."
        }
        "blob_04_repo_outline" => {
            "Distill key public types, traits, state machines, and pure algorithmic entrypoints from the AST outline."
        }
        "blob_05_architecture_map" => {
            "Distill module boundaries, data flow, coupling points, and how cleanly core logic separates from UI/glue."
        }
        "blob_06_unsafe_hotspots" => {
            "Distill security hotspots, unsafe boundaries, injection surfaces, and command execution risks."
        }
        "blob_07_ops_blueprint" => {
            "Distill operational complexity, required external daemons, CI/container footprint, and local-first viability."
        }
        "blob_08_health_report" => {
            "Distill technical debt, panic/unwrap density, lint health, and long-term maintenance signals."
        }
        "blob_09_community_meta" => {
            "Distill adoption maturity, maintenance cadence, licensing posture, and abandonment signals."
        }
        "blob_11_ux_contracts" => {
            "Distill interaction patterns, component contracts, keyboard/ergonomic affordances, and anti-Flow-Debt UX ideas."
        }
        _ => "Distill the core technical essence concisely, stripping boilerplate and preserving exact symbols.",
    };

    let criteria = with_override(specialized, overrides.distiller_criteria.as_deref());
    format!(
        "You are Stage 4a Essence Distiller for Souls Anthropophagy (Souls Engine v0.9.5).\n\
         Artifact: {artifact_type}\n\
         {criteria}\n\
         Output dense, factual technical bullet points in plain text (max 1,200 words). No fluff."
    )
}

/// Builds `(system_prompt, user_prompt)` for Stage 4b Swarm Lenses (`product_ux`, `architecture`, `operations`),
/// delegating with `RepoKind::CodeRepo` by default.
pub fn lens_prompts(
    lens_name: &str,
    overrides: &PromptOverridesDto,
    project_name: &str,
    intake_note: Option<&str>,
    package_text: &str,
) -> (String, String) {
    lens_prompts_for_repo_kind(
        lens_name,
        overrides,
        project_name,
        RepoKind::CodeRepo,
        intake_note,
        package_text,
    )
}

/// Builds `(system_prompt, user_prompt)` for Stage 4b Swarm Lenses tailored to the repository's `RepoKind`.
pub fn lens_prompts_for_repo_kind(
    lens_name: &str,
    overrides: &PromptOverridesDto,
    project_name: &str,
    repo_kind: RepoKind,
    intake_note: Option<&str>,
    package_text: &str,
) -> (String, String) {
    let (role, base_criteria, custom_ov, extra_keys) = match lens_name {
        "product_ux" => (
            "Lens A — Product, Human Flow & Anti-Flow-Debt",
            "Judge how this solution improves real daily life (routines, inbox, finances, cognition, neuro-inclusive ADHD/2e ergonomics) and eliminates Flow-Debt. Translate inspirations into concrete Souls Engine v0.9.5 vectors (MCP Tools, Procedural Skills, Dashboard SPA surfaces, Life Hub workflows).",
            overrides.lens_a_criteria.as_deref(),
            "\"human_flow_gains\": [\"...\"], \"recommended_ux_patterns\": [\"...\"]",
        ),
        "architecture" => (
            "Lens B — Bare-Metal Architect & Extractable Core",
            "Dissect the mathematical heuristic, data structures, and extractable core. Compare explicitly against the Living Engine Inventory in `blob_10` to report `existing_engine_overlap` and true `novelty_delta`. Target the 11 canonical Rust crates under `#![forbid(unsafe_code)]` and 0 MB VRAM.",
            overrides.lens_b_criteria.as_deref(),
            "\"existing_engine_overlap\": \"...\", \"transplantable_core\": \"...\", \"logic_math_heuristic\": \"...\", \"target_crates\": [\"souls_core\"]",
        ),
        _ => (
            "Lens C — Operations, Security, SPDX & FinOps Auditor",
            "Act as a strict pessimistic auditor. Inspect SPDX license toxicity, cloud lock-in, Node/Electron/JVM bloat, silent failure modes, maintenance/curation burden, and FinOps token/silicon efficiency.",
            overrides.lens_c_criteria.as_deref(),
            "\"toxic_dependencies\": [\"...\"], \"red_lines\": [\"...\"]",
        ),
    };

    let kind_guidance = match repo_kind {
        RepoKind::SkillLibrary | RepoKind::ContentRepo => match lens_name {
            "product_ux" => "\n\n## Content/Skill Repo Directive\nThis repository is a prompt/skill/content collection rather than compiled runtime code. Evaluate its prompt I/O contracts, trigger precision, workflow ergonomics, and direct reusability as a Souls Engine Procedural Skill (`.agents/skills/`).",
            "architecture" => "\n\n## Content/Skill Repo Directive\nThis repository is a SkillLibrary/ContentRepo without heavy native source code. Do NOT invent or force-fit a Rust crate extraction; instead inspect skill decomposition, progressive-disclosure structure, `target_crates` (prefer `none` or `souls_server` for Switchboard wiring), and conceptual novelty over existing Souls skills.",
            _ => "\n\n## Content/Skill Repo Directive\nThis repository is a SkillLibrary/ContentRepo. Explicitly audit prompt-injection / untrusted-instruction surface inside markdown/prompts, temporal drift / dead external links, and ongoing human curation burden.",
        },
        RepoKind::CodeRepo | RepoKind::Unknown => "",
    };

    let criteria = with_override(base_criteria, custom_ov);
    let system = format!(
        "You are {role} for Souls Anthropophagy (Souls Engine v0.9.5).\n\
         Use the Living Constitution (`blob_10`) provided in cached context.\n\
         {criteria}{kind_guidance}\n\n\
         Return STRICTLY a valid JSON object with:\n\
         - \"lens_summary\": sharp analytical synthesis in PT-BR (max 1200 chars)\n\
         - \"key_findings\": [\"3-6 concise bullets in PT-BR\"]\n\
         - \"risks_or_gaps\": [\"...\"]\n\
         - {extra_keys}"
    );

    let note_block = intake_note
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|n| format!("Operator Intake Context Note: {n}\n\n"))
        .unwrap_or_default();

    let user = format!("Repository: {project_name}\n{note_block}{package_text}");
    (system, user)
}

/// Builds `(system_prompt, user_prompt)` for Stage 5 SGR Synthesizer blocks (`1`, `2a`, `2b`, `3`, `4`).
pub fn synthesizer_block_prompts(
    block_key: &str,
    overrides: &PromptOverridesDto,
    context_json: &str,
    previous_error: Option<&str>,
) -> (String, String) {
    let custom_block = overrides
        .synthesizer_criteria
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("\n## Operator Custom Synthesis Guidance\n{s}\n"))
        .unwrap_or_default();

    let schema_contract = match block_key {
        "1" => {
            "Block 1 (Dialectical Synthesis & Executive Verdict). Return STRICT JSON object with string keys:\n\
             declared_description, original_proposal_summary, lens_a_product_ux, lens_b_architecture, \
             lens_c_operations, swarm_synthesis, existing_engine_overlap, decision_rationale, \
             executive_verdict, primary_risk, red_line_constraint (must start with 'NUNCA FAZER...'), \
             observations, where_ai_should_not_enter (must start with 'PROIBIDO...')."
        }
        "2a" => {
            "Block 2A (Extractable Gold & Structural Anatomy). Return STRICT JSON object with:\n\
             optimistic_cannibalization_bullets (array of 3-5 PT-BR bullets), gold_to_extract, deep_pattern, \
             transplantable_core, logic_math_heuristic, real_structural_problem, technical_nuance, integration_exact_role."
        }
        "2b" => {
            "Block 2B (Component Matrix & Quarantine Lists). Return STRICT JSON object with arrays of 1-8 concise strings:\n\
             must_components_product_ux, must_components_architecture, must_components_operations, \
             detected_toxic_deps, do_not_absorb."
        }
        "3" => {
            "Block 3 (Strict Taxonomy, v0.9.5 Landing Vectors & 16 Orthogonal Qualitative Axes + Justifications).\n\
             CRITICAL ANTI-HOMOGENIZATION RULE: Do NOT output lazy 'medium' across all axes. Differentiate decisively and explain every axis in \"justifications\".\n\
             Return STRICT JSON object with:\n\
             - terminal_classification: STACK_CORE_PLAN_A1|STACK_CORE_PLAN_A2|STACK_CORE_PLAN_B|INTEGRATE_AS_COMPONENT|ABSORB_PARTIALLY|ABSORB_CONCEPT|USE_AS_INSPIRATION_ONLY|REJECT|SHORT_CIRCUIT\n\
             - cannibalization_action: rust_crate_module|mcp_tool|procedural_skill|dashboard_spa_surface|memory_ddl_graph_schema|evolutive_harness_fiber|life_automation_workflow|data_model_schema|prompt_heuristic_seed|protocol_standard|concept|ux_pattern|sandbox_mechanism|no_absorption\n\
             - category_macro: memory_knowledge|ast_code_intelligence|inference_silicon|routing_finops|agent_orchestration|multimodal_perception|security_sandbox|personal_life_hub|ui_observability|core_infrastructure\n\
             - category_sub (short string)\n\
             - extraction_horizon: immediate|short_term|short_medium_term|medium_term|long_term|theoretical_reference|never\n\
             - integration_type: native_rust_crate|ephemeral_sidecar|mcp_tool_or_skill|dashboard_extension|background_service|clean_room_concept\n\
             - capability_nature_primary: context|memory|perception|expression|execution|observation|documentation|planning|curation|identity|infrastructure|multimodal_io|sandbox|serving|retrieval|synchronization\n\
             - architectural_topology: monolith|modular|layered|contract_driven|runtime_centric|event_driven|graph_centric|pipeline_centric|hybrid\n\
             - landing_vectors: array from [rust_crate, mcp_tool, procedural_skill, dashboard_spa, memory_ddl_graph, evolutive_harness, life_automation, reference_only]\n\
             - target_crates: array from [souls_protocol, souls_core, souls_ast, souls_memory, souls_inference_runtime, souls_model_router, souls_llm_local_arena, souls_llm_cloud_arena, souls_llm_inventory, souls_anthropophagy, souls_server]\n\
             - temporal_stability: stable|evolving\n\
             - bare_metal_fit, extractability_level, runtime_sovereignty_fit, local_first_fit, operability_level: low|medium|high|excellent\n\
             - adoptability_friction, maintenance_evolution_burden: low|medium|high|very_high\n\
             - sustainability_level, observability_recoverability, imperfection_tolerance: very_low|low|medium|high|excellent\n\
             - degradation_behavior: graceful|acceptable|fragile|catastrophic\n\
             - discipline_dependency: none|low|medium|high|critical\n\
             - entropy_lockin_risk, design_misuse_risk, ethics_regulatory_risk: low|medium|high|critical\n\
             - justifications: JSON object mapping >= 8 axis names to concise discriminating PT-BR explanations (>= 20 chars each)."
        }
        _ => {
            "Block 4 (11 Integer Base Scores 0..=10). Be rigorous and avoid inflating scores.\n\
             Return STRICT JSON object with integer values 0..=10:\n\
             score_human_flow_value, score_novelty_delta, score_philosophical_fit, score_bare_metal_fit, \
             score_architectural_extractability, score_operability, score_runtime_sovereignty, \
             score_model_logic_value, score_ethics_safety, score_creep_risk (10=worst bloat), score_intrinsic_risk (10=highest danger)."
        }
    };

    let system = format!(
        "You are Stage 5 SGR Synthesizer for Souls Anthropophagy (Souls Engine v0.9.5).{custom_block}\n\
         {schema_contract}\n\
         Write narrative fields in clear Brazilian Portuguese (PT-BR) and keep enum/JSON keys strictly in English."
    );

    let err_hint = previous_error
        .map(|e| format!("\n\nPREVIOUS_SCHEMA_ERROR (FIX THIS): {e}"))
        .unwrap_or_default();

    let user = format!("Synthesis Context:\n{context_json}{err_hint}");
    (system, user)
}
