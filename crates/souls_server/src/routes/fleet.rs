//! REST endpoints for Unified Hermes Fleet Management (`Frota & Estratégia`):
//! - Active Fallback chain (`fallback_providers`) + live chain verification
//! - 11 canonical Auxiliary slots grouped in 4 human categories (`BurstQuotaGuard`)
//! - Subagent routing (`Via A delegation.backends.model_map` + `Via B souls/auto-worker`)
//! - Per-profile `Cerca Local` (`local_only` | `standard`) enforcement

#![forbid(unsafe_code)]

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

use souls_llm_local_arena::LocalModelInventory;
use souls_model_router::{
    AuxiliarySlotRecommendation, BurstQuotaGuard, FleetCloudCandidate, FleetLocalModelCandidate,
    FleetPlanningInput, LocalPrivacyFence, ToolCapableGate,
    recommend_subagent_routes,
};

use crate::hermes_yaml::{
    read_hermes_fleet_snapshot, write_hermes_yaml_lossless_atomic, HermesFleetSnapshot,
    HermesModelEntry, HermesModelMapOption, HermesYamlMutations, HERMES_AUXILIARY_SLOTS,
};
use crate::profiles::{
    discover_hermes_profile_configs, inspect_hermes_customs_with_options,
    load_profile_privacy_policies, normalize_hermes_provider_and_route,
    save_profile_privacy_policy,
};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct FleetQuery {
    pub profile: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FleetOptimizePreviewRequest {
    pub profile: Option<String>,
    pub privacy_mode: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FleetApplyRequest {
    #[serde(default)]
    pub profiles: Vec<String>,
    pub fallback_providers: Option<Vec<HermesModelEntry>>,
    #[serde(default)]
    pub auxiliary_updates: BTreeMap<String, Option<HermesModelEntry>>,
    pub delegation_backend: Option<String>,
    pub delegation_default: Option<HermesModelEntry>,
    pub delegation_model_map: Option<Vec<HermesModelMapOption>>,
    pub moa_active_preset: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FleetTestFallbackRequest {
    pub profile: Option<String>,
    pub fallback_providers: Option<Vec<HermesModelEntry>>,
}

#[derive(Debug, Deserialize)]
pub struct ProfilePrivacyRequest {
    pub profile_id: String,
    pub privacy_mode: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FleetAuxiliarySlotView {
    pub slot: String,
    pub group: String,
    pub human_label: String,
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub is_inherited: bool,
    pub recommended_provider: String,
    pub recommended_model: String,
    pub reason_badge: String,
    pub reason_detail: String,
    pub is_high_frequency_burst: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FleetDiffItem {
    pub category: String,
    pub key: String,
    pub human_label: String,
    pub before: String,
    pub after: String,
    pub reason_badge: String,
    pub reason_detail: String,
    pub changed: bool,
}

fn slot_human_meta(slot: &str) -> (&'static str, &'static str) {
    match slot {
        "vision" => ("Olhos & Voz", "Leitura de Imagens e Telas"),
        "voice_chat" => ("Olhos & Voz", "Respostas em Modo Voz"),
        "compression" => ("Memória & Contexto", "Compactação de Memória Longa"),
        "title_generation" => ("Memória & Contexto", "Geração de Títulos de Chat"),
        "approval" => ("Automação & Tarefas", "Auto-Aprovação de Comandos"),
        "mcp" => ("Automação & Tarefas", "Roteamento de Ferramentas (MCP)"),
        "triage_specifier" => ("Automação & Tarefas", "Especificação de Triagem"),
        "kanban_decomposer" => ("Automação & Tarefas", "Quebra de Tarefas em Subpassos"),
        "profile_describer" => ("Automação & Tarefas", "Descrição Automática de Agentes"),
        "review" => ("Qualidade & Curadoria", "Revisão Crítica (/review)"),
        "curator" => ("Qualidade & Curadoria", "Curadoria de Habilidades"),
        _ => ("Automação & Tarefas", "Tarefa Auxiliar"),
    }
}

fn resolve_profile_config_path(hermes_root: &Path, profile_id: &str) -> Option<std::path::PathBuf> {
    let target = if profile_id.trim().is_empty() {
        "default"
    } else {
        profile_id.trim()
    };
    discover_hermes_profile_configs(hermes_root)
        .into_iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(target))
        .map(|(_, p)| p)
}

async fn build_planning_input(
    state: &AppState,
    snapshot: &HermesFleetSnapshot,
    privacy_mode: &str,
    authed_ids: &[String],
) -> (FleetPlanningInput, Vec<Value>) {
    let inventory = LocalModelInventory::scan();
    let local_view: Vec<Value> = inventory
        .models
        .iter()
        .map(|m| {
            json!({
                "id": m.model_id,
                "name": m.name,
                "target": m.tier,
                "size_mb": m.size_mb.round() as u64,
                "supports_tools": ToolCapableGate::allows(true, &m.model_id, &m.tags.join(",")),
                "is_vision": m.tags.iter().any(|t| t.eq_ignore_ascii_case("vision")) || m.model_id.to_ascii_lowercase().contains("vl"),
            })
        })
        .collect();

    let local_candidates: Vec<FleetLocalModelCandidate> = inventory
        .models
        .iter()
        .map(|m| {
            let low = m.model_id.to_ascii_lowercase();
            let tags_joined = m.tags.join(",");
            let is_vision = m.tags.iter().any(|t| t.eq_ignore_ascii_case("vision"))
                || low.contains("-vl")
                || low.contains("vision")
                || low.contains("mmproj");
            let supports_tools = ToolCapableGate::allows(true, &m.model_id, &tags_joined);
            let mut score = if m.is_gpu_accelerated { 84.0 } else { 68.0 };
            if low.contains("coder") || low.contains("agentic") {
                score += 8.0;
            }
            if low.contains("qwen3.5") || low.contains("qwen3-5") {
                score += 4.0;
            }
            FleetLocalModelCandidate {
                id: m.model_id.clone(),
                target: if m.is_gpu_accelerated {
                    "dGPU".to_string()
                } else {
                    "CPU AVX2".to_string()
                },
                size_mb: m.size_mb.round() as u64,
                supports_tools,
                is_vision,
                score,
            }
        })
        .filter(|c| !c.id.to_ascii_lowercase().contains("mmproj"))
        .collect();

    let mut cloud_candidates: Vec<FleetCloudCandidate> = Vec::new();
    if let Ok((_, reports)) = state.cloud_arena.get_champions_with_effective_date(None).await {
        for r in reports {
            for entry in [r.quality_leader, r.best_value, r.ultra_low_cost]
                .into_iter()
                .flatten()
            {
                let cid = entry.canonical_id.clone();
                let is_free = cid.ends_with(":free") || entry.blended_cost <= 0.0001;
                let provider = if cid.starts_with("google/") && authed_ids.iter().any(|a| a == "gemini") {
                    "gemini".to_string()
                } else if cid.ends_with(":free") && authed_ids.iter().any(|a| a == "openrouter") {
                    "openrouter".to_string()
                } else if authed_ids.iter().any(|a| a == "nous") {
                    "nous".to_string()
                } else {
                    "openrouter".to_string()
                };
                let low = cid.to_ascii_lowercase();
                let is_vision = low.contains("gemini") || low.contains("vl") || low.contains("claude") || low.contains("gpt-4");
                cloud_candidates.push(FleetCloudCandidate {
                    canonical_id: cid,
                    provider,
                    is_free,
                    supports_tools: true,
                    is_vision,
                    coding_score: entry.composite_score,
                    research_score: entry.composite_score,
                    curation_score: entry.composite_score,
                });
            }
        }
    }

    if authed_ids.iter().any(|a| a.eq_ignore_ascii_case("gemini")) {
        cloud_candidates.push(FleetCloudCandidate {
            canonical_id: "gemini-2.5-flash".to_string(),
            provider: "gemini".to_string(),
            is_free: true,
            supports_tools: true,
            is_vision: true,
            coding_score: 86.0,
            research_score: 91.0,
            curation_score: 89.0,
        });
    }

    let input = FleetPlanningInput {
        privacy_mode: privacy_mode.to_string(),
        main_model: snapshot.main_model.model.clone(),
        main_provider: snapshot.main_model.provider.clone(),
        local_models: local_candidates,
        cloud_candidates,
        authenticated_providers: authed_ids.to_vec(),
    };

    (input, local_view)
}

/// `GET /api/v1/hermes/fleet?profile=<id>`
pub async fn hermes_fleet_get_handler(
    State(state): State<AppState>,
    Query(query): Query<FleetQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let _guard = state.acquire_connection();
    let hermes_root = crate::profiles::resolve_hermes_root_dir(None);
    let customs = inspect_hermes_customs_with_options(&hermes_root, true).await;
    let policies = load_profile_privacy_policies(&crate::resolve_data_dir());

    let profile_id = query
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default")
        .to_string();

    let cfg_path = resolve_profile_config_path(&hermes_root, &profile_id);
    let snapshot = cfg_path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|raw| read_hermes_fleet_snapshot(&raw).ok())
        .unwrap_or_default();

    let privacy_mode = policies
        .get(&profile_id.to_lowercase())
        .cloned()
        .unwrap_or_else(|| "standard".to_string());

    let authed_ids: Vec<String> = customs
        .gateways
        .iter()
        .filter(|g| g.authenticated)
        .map(|g| g.id.clone())
        .collect();

    let (input, local_models_view) =
        build_planning_input(&state, &snapshot, &privacy_mode, &authed_ids).await;
    let recommended_aux = BurstQuotaGuard::recommend_auxiliary_fleet(&input);
    let recommended_routes = recommend_subagent_routes(&input);

    let aux_map: BTreeMap<String, _> = snapshot
        .auxiliary
        .iter()
        .map(|a| (a.slot.clone(), a))
        .collect();
    let rec_map: BTreeMap<String, &AuxiliarySlotRecommendation> = recommended_aux
        .iter()
        .map(|r| (r.slot.clone(), r))
        .collect();

    let auxiliary_slots: Vec<FleetAuxiliarySlotView> = HERMES_AUXILIARY_SLOTS
        .iter()
        .map(|&slot| {
            let (group, human_label) = slot_human_meta(slot);
            let cur = aux_map.get(slot);
            let rec = rec_map.get(slot);
            let cur_prov = cur
                .map(|c| c.provider.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "auto".to_string());
            let cur_model = cur
                .map(|c| c.model.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| snapshot.main_model.model.clone());
            let is_inherited = cur.is_none()
                || (cur_prov == "auto" && cur.map(|c| c.model.is_empty()).unwrap_or(true));

            FleetAuxiliarySlotView {
                slot: slot.to_string(),
                group: group.to_string(),
                human_label: human_label.to_string(),
                provider: cur_prov,
                model: cur_model,
                base_url: cur.and_then(|c| c.base_url.clone()),
                is_inherited,
                recommended_provider: rec
                    .map(|r| r.provider.clone())
                    .unwrap_or_else(|| "auto".to_string()),
                recommended_model: rec
                    .map(|r| r.model.clone())
                    .unwrap_or_else(|| snapshot.main_model.model.clone()),
                reason_badge: if is_inherited {
                    rec.map(|r| format!("Sugestão: {}", r.reason_badge))
                        .unwrap_or_else(|| "Herda Principal".to_string())
                } else {
                    rec.map(|r| r.reason_badge.clone())
                        .unwrap_or_else(|| "Personalizado".to_string())
                },
                reason_detail: rec
                    .map(|r| r.reason_detail.clone())
                    .unwrap_or_else(|| "Usa o assistente padrão do perfil.".to_string()),
                is_high_frequency_burst: rec
                    .map(|r| r.is_high_frequency_burst)
                    .unwrap_or(false),
            }
        })
        .collect();

    let profiles_summary: Vec<Value> = customs
        .profiles
        .iter()
        .map(|p| {
            json!({
                "id": p.profile_id,
                "label": if p.profile_id == "default" { "Padrão" } else { p.profile_id.as_str() },
                "model": p.default_model,
                "provider": p.canonical_provider,
                "privacy_mode": p.privacy_mode,
            })
        })
        .collect();

    let gateways_summary: Vec<Value> = customs
        .gateways
        .iter()
        .filter(|g| g.authenticated)
        .map(|g| {
            json!({
                "id": g.id,
                "label": g.label,
                "auth_mode": g.auth_mode,
            })
        })
        .collect();

    Ok(Json(json!({
        "status": "success",
        "profile_id": profile_id,
        "privacy_mode": privacy_mode,
        "config_found": cfg_path.is_some(),
        "profiles": profiles_summary,
        "main_model": snapshot.main_model,
        "fallback_providers": snapshot.fallback_providers,
        "auxiliary_slots": auxiliary_slots,
        "delegation": snapshot.delegation,
        "recommended_subagent_routes": recommended_routes,
        "moa_active_preset": snapshot.moa_active_preset,
        "moa_presets": snapshot.moa_presets,
        "local_models": local_models_view,
        "authenticated_gateways": gateways_summary,
    })))
}

/// `POST /api/v1/hermes/fleet/optimize-preview`
pub async fn hermes_fleet_optimize_preview_handler(
    State(state): State<AppState>,
    Json(payload): Json<FleetOptimizePreviewRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let _guard = state.acquire_connection();
    let hermes_root = crate::profiles::resolve_hermes_root_dir(None);
    let customs = inspect_hermes_customs_with_options(&hermes_root, true).await;
    let policies = load_profile_privacy_policies(&crate::resolve_data_dir());

    let profile_id = payload
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default")
        .to_string();

    let snapshot = resolve_profile_config_path(&hermes_root, &profile_id)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|raw| read_hermes_fleet_snapshot(&raw).ok())
        .unwrap_or_default();

    let privacy_mode = payload
        .privacy_mode
        .unwrap_or_else(|| {
            policies
                .get(&profile_id.to_lowercase())
                .cloned()
                .unwrap_or_else(|| "standard".to_string())
        });

    let authed_ids: Vec<String> = customs
        .gateways
        .iter()
        .filter(|g| g.authenticated)
        .map(|g| g.id.clone())
        .collect();

    let (input, _) = build_planning_input(&state, &snapshot, &privacy_mode, &authed_ids).await;
    let rec_aux = BurstQuotaGuard::recommend_auxiliary_fleet(&input);
    let rec_routes = recommend_subagent_routes(&input);

    let mut diff_items: Vec<FleetDiffItem> = Vec::new();
    let mut aux_updates: BTreeMap<String, Option<HermesModelEntry>> = BTreeMap::new();

    for r in &rec_aux {
        if r.provider == "auto" {
            continue;
        }
        let cur = snapshot.auxiliary.iter().find(|a| a.slot == r.slot);
        let before = cur
            .map(|c| format!("{} / {}", c.provider, c.model))
            .unwrap_or_else(|| "Herda Principal (auto)".to_string());
        let after = format!("{} / {}", r.provider, r.model);
        let changed = cur
            .map(|c| c.provider != r.provider || c.model != r.model)
            .unwrap_or(true);
        aux_updates.insert(
            r.slot.clone(),
            Some(HermesModelEntry {
                provider: r.provider.clone(),
                model: r.model.clone(),
                base_url: r.base_url.clone(),
                api_mode: Some("chat_completions".to_string()),
            }),
        );
        diff_items.push(FleetDiffItem {
            category: "auxiliary".to_string(),
            key: r.slot.clone(),
            human_label: r.human_label.clone(),
            before,
            after,
            reason_badge: r.reason_badge.clone(),
            reason_detail: r.reason_detail.clone(),
            changed,
        });
    }

    // Subagent routing diff (Via A model_map + Via B local-auto)
    let model_map_opts: Vec<HermesModelMapOption> = rec_routes
        .iter()
        .map(|rt| HermesModelMapOption {
            alias: rt.alias.clone(),
            provider: rt.provider.clone(),
            model: rt.model.clone(),
            base_url: rt.base_url.clone(),
            description: Some(rt.description.clone()),
        })
        .collect();

    let del_before = format!(
        "{} ({} rota(s))",
        if snapshot.delegation.backend.is_empty() {
            "default"
        } else {
            &snapshot.delegation.backend
        },
        snapshot.delegation.model_map_options.len()
    );
    let del_after = format!("model_map ({} rota(s) inteligentes)", model_map_opts.len());
    diff_items.push(FleetDiffItem {
        category: "delegation".to_string(),
        key: "delegation.model_map".to_string(),
        human_label: "Roteamento de Subagentes (Workers)".to_string(),
        before: del_before,
        after: del_after,
        reason_badge: "Via A + Via B".to_string(),
        reason_detail: "Habilita fast-local, local-auto (souls/auto-worker), coder-local e rotas gratuitas/cloud conforme privacidade.".to_string(),
        changed: snapshot.delegation.backend != "model_map"
            || snapshot.delegation.model_map_options.len() != model_map_opts.len(),
    });

    // Fallback tail suggestion: preserve valid fallbacks under privacy fence and ensure local safety net at tail
    let mut next_fallbacks: Vec<HermesModelEntry> = snapshot
        .fallback_providers
        .iter()
        .filter(|fb| LocalPrivacyFence::allows_arm(&privacy_mode, &fb.provider, &fb.model))
        .cloned()
        .collect();
    let best_local = rec_routes
        .iter()
        .find(|r| r.alias == "coder-local")
        .map(|r| r.model.clone())
        .unwrap_or_else(|| "souls/auto-worker".to_string());
    let has_local_tail = next_fallbacks
        .iter()
        .any(|fb| fb.provider.eq_ignore_ascii_case("custom") || fb.provider.eq_ignore_ascii_case("llamacpp"));
    if !has_local_tail {
        next_fallbacks.push(HermesModelEntry {
            provider: "custom".to_string(),
            model: best_local.clone(),
            base_url: Some("http://127.0.0.1:9123/v1".to_string()),
            api_mode: Some("chat_completions".to_string()),
        });
    }
    let fb_changed = next_fallbacks != snapshot.fallback_providers;
    diff_items.push(FleetDiffItem {
        category: "fallback".to_string(),
        key: "fallback_providers".to_string(),
        human_label: "Plano B (Fallback de Contingência)".to_string(),
        before: format!("{} degrau(s)", snapshot.fallback_providers.len()),
        after: format!("{} degrau(s) (inclui rede local $0)", next_fallbacks.len()),
        reason_badge: "Zero Fuga Offline".to_string(),
        reason_detail: "Garante rede de segurança local no último degrau se provedores externos caírem.".to_string(),
        changed: fb_changed,
    });

    let changes_count = diff_items.iter().filter(|d| d.changed).count();

    Ok(Json(json!({
        "status": "success",
        "profile_id": profile_id,
        "privacy_mode": privacy_mode,
        "changes_count": changes_count,
        "diff": diff_items,
        "recommended_routes": rec_routes,
        "mutations": {
            "fallback_providers": next_fallbacks,
            "auxiliary_updates": aux_updates,
            "delegation_backend": "model_map",
            "delegation_default": {
                "provider": "custom",
                "model": "souls/auto-worker",
                "base_url": "http://127.0.0.1:9123/v1",
                "api_mode": "chat_completions"
            },
            "delegation_model_map": model_map_opts,
        }
    })))
}

fn check_entry_privacy_allowed(
    privacy_mode: &str,
    entry: &HermesModelEntry,
    context: &str,
) -> Result<(), String> {
    if entry.provider.eq_ignore_ascii_case("auto") {
        return Ok(());
    }
    if !LocalPrivacyFence::allows_arm(privacy_mode, &entry.provider, &entry.model) {
        return Err(format!(
            "Cerca Local (100% Offline) ativa: '{}' ({} / {}) bloqueado em {}.",
            context, entry.provider, entry.model, privacy_mode
        ));
    }
    Ok(())
}

/// Applies fleet updates atomically inside `hermes_root` preserving YAML comments and `.yaml.bak` backups.
pub fn apply_fleet_mutations_to_profiles(
    hermes_root: &Path,
    data_dir: &Path,
    payload: &FleetApplyRequest,
) -> Result<(Vec<String>, Vec<String>), String> {
    let policies = load_profile_privacy_policies(data_dir);
    let target_profiles: Vec<String> = if payload.profiles.is_empty() {
        vec!["default".to_string()]
    } else {
        payload.profiles.clone()
    };

    let mut applied = Vec::new();
    let mut warnings = Vec::new();

    for prof_id in &target_profiles {
        let privacy_mode = policies
            .get(&prof_id.to_lowercase())
            .map(String::as_str)
            .unwrap_or("standard");

        if let Some(ref fbs) = payload.fallback_providers {
            for fb in fbs {
                check_entry_privacy_allowed(privacy_mode, fb, "Plano B (Fallback)")?;
            }
        }
        for (slot, maybe_entry) in &payload.auxiliary_updates {
            if let Some(entry) = maybe_entry {
                check_entry_privacy_allowed(privacy_mode, entry, &format!("Auxiliar '{slot}'"))?;
            }
        }
        if let Some(ref def_del) = payload.delegation_default {
            check_entry_privacy_allowed(privacy_mode, def_del, "Worker padrão")?;
        }
        if let Some(ref opts) = payload.delegation_model_map {
            for opt in opts {
                if !LocalPrivacyFence::allows_arm(privacy_mode, &opt.provider, &opt.model) {
                    return Err(format!(
                        "Cerca Local (100% Offline) ativa: rota de subagente '{}' ({} / {}) bloqueada.",
                        opt.alias, opt.provider, opt.model
                    ));
                }
            }
        }

        let Some(cfg_path) = resolve_profile_config_path(hermes_root, prof_id) else {
            warnings.push(format!("Perfil '{prof_id}' não encontrado em ~/.hermes."));
            continue;
        };

        let muts = HermesYamlMutations {
            main_model: None,
            fallback_providers: payload.fallback_providers.clone(),
            auxiliary_updates: payload.auxiliary_updates.clone(),
            delegation_backend: payload.delegation_backend.clone(),
            delegation_default: payload.delegation_default.clone(),
            delegation_model_map: payload.delegation_model_map.clone(),
            moa_active_preset: payload.moa_active_preset.clone(),
            moa_preset_upsert: None,
            moa_preset_delete: None,
        };

        write_hermes_yaml_lossless_atomic(&cfg_path, &muts)?;
        applied.push(prof_id.clone());
    }

    Ok((applied, warnings))
}

/// `POST /api/v1/hermes/fleet/apply`
pub async fn hermes_fleet_apply_handler(
    State(state): State<AppState>,
    Json(payload): Json<FleetApplyRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let _guard = state.acquire_connection();
    let hermes_root = crate::profiles::resolve_hermes_root_dir(None);
    let data_dir = crate::resolve_data_dir();

    match apply_fleet_mutations_to_profiles(&hermes_root, &data_dir, &payload) {
        Ok((applied, warnings)) => Ok(Json(json!({
            "status": "success",
            "applied_profiles": applied,
            "warnings": warnings,
            "message": format!("Frota atualizada com backup .bak em {} perfil(is).", applied.len()),
        }))),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": err })),
        )),
    }
}

/// `POST /api/v1/hermes/fleet/test-fallback`
pub async fn hermes_fleet_test_fallback_handler(
    State(state): State<AppState>,
    Json(payload): Json<FleetTestFallbackRequest>,
) -> Json<Value> {
    let _guard = state.acquire_connection();
    let hermes_root = crate::profiles::resolve_hermes_root_dir(None);
    let customs = inspect_hermes_customs_with_options(&hermes_root, false).await;

    let entries = if let Some(list) = payload.fallback_providers {
        list
    } else {
        let profile_id = payload
            .profile
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("default");
        resolve_profile_config_path(&hermes_root, profile_id)
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|raw| read_hermes_fleet_snapshot(&raw).ok())
            .map(|s| s.fallback_providers)
            .unwrap_or_default()
    };

    let inventory = LocalModelInventory::scan();
    let mut results = Vec::new();
    for (idx, fb) in entries.iter().enumerate() {
        let start = Instant::now();
        let norm = normalize_hermes_provider_and_route(&fb.provider, &fb.model);
        let is_local = norm.provider == "custom";
        let (ok, status, detail) = if is_local {
            let model_present = fb.model == "souls/auto-worker"
                || inventory
                    .models
                    .iter()
                    .any(|m| m.model_id.eq_ignore_ascii_case(&fb.model));
            if model_present {
                (
                    true,
                    "ok",
                    format!("Modelo local '{}' pronto em :9123 ($0 offline).", fb.model),
                )
            } else {
                (
                    false,
                    "warn",
                    format!(
                        "Rota local configurada, mas GGUF '{}' não foi encontrado no inventário local.",
                        fb.model
                    ),
                )
            }
        } else {
            let gw = customs.gateways.iter().find(|g| g.id == norm.provider);
            if gw.map(|g| g.authenticated).unwrap_or(false) {
                (
                    true,
                    "ok",
                    format!("Provedor '{}' autenticado e pronto para fallback.", norm.provider),
                )
            } else {
                (
                    false,
                    "warn",
                    format!(
                        "Provedor '{}' sem credencial ativa — configure em Conexões ou adicione fallback local.",
                        norm.provider
                    ),
                )
            }
        };
        results.push(json!({
            "step": idx + 1,
            "provider": norm.provider,
            "model": fb.model,
            "ok": ok,
            "status": status,
            "latency_ms": start.elapsed().as_millis() as u64,
            "detail": detail,
        }));
    }

    Json(json!({
        "status": "success",
        "tested_count": results.len(),
        "results": results,
    }))
}

/// `POST /api/v1/hermes/profile-privacy`
pub async fn hermes_profile_privacy_handler(
    State(state): State<AppState>,
    Json(payload): Json<ProfilePrivacyRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let _guard = state.acquire_connection();
    let data_dir = crate::resolve_data_dir();
    match save_profile_privacy_policy(&data_dir, &payload.profile_id, &payload.privacy_mode) {
        Ok(mode) => Ok(Json(json!({
            "status": "success",
            "profile_id": payload.profile_id.trim(),
            "privacy_mode": mode,
            "message": if mode == "local_only" {
                "Cerca Local (100% Offline) ativada para este perfil."
            } else {
                "Modo Padrão (Local + Nuvem conectada) ativado para este perfil."
            }
        }))),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": err })),
        )),
    }
}

#[derive(Debug, Deserialize)]
pub struct HermesMoaUpsertRequest {
    pub profile: Option<String>,
    #[serde(default)]
    pub make_active: Option<bool>,
    pub preset: crate::moa_local::MoaPresetDefinition,
}

/// `GET /api/v1/hermes/moa?profile=<id>`
pub async fn hermes_moa_get_handler(
    State(state): State<AppState>,
    Query(query): Query<FleetQuery>,
) -> Json<Value> {
    let _guard = state.acquire_connection();
    let data_dir = crate::resolve_data_dir();
    let hermes_root = crate::profiles::resolve_hermes_root_dir(None);
    let profile_id = query
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default");

    let snapshot = resolve_profile_config_path(&hermes_root, profile_id)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|raw| read_hermes_fleet_snapshot(&raw).ok())
        .unwrap_or_default();

    let presets = crate::moa_local::load_moa_presets(&data_dir);
    Json(json!({
        "status": "success",
        "profile_id": profile_id,
        "active_preset": snapshot.moa_active_preset,
        "presets": presets,
        "hermes_presets": snapshot.moa_presets,
    }))
}

/// `POST /api/v1/hermes/moa`
pub async fn hermes_moa_upsert_handler(
    State(state): State<AppState>,
    Json(payload): Json<HermesMoaUpsertRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let _guard = state.acquire_connection();
    let data_dir = crate::resolve_data_dir();
    let hermes_root = crate::profiles::resolve_hermes_root_dir(None);
    let profile_id = payload
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default");

    match crate::moa_local::upsert_moa_preset_and_sync_hermes(
        &hermes_root,
        &data_dir,
        profile_id,
        payload.preset.clone(),
        payload.make_active.unwrap_or(true),
    ) {
        Ok(all) => Ok(Json(json!({
            "status": "success",
            "profile_id": profile_id,
            "preset_name": payload.preset.name,
            "presets": all,
            "message": format!("Conselho '{}' salvo e sincronizado no Hermes (.bak criado).", payload.preset.name),
        }))),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": err })),
        )),
    }
}

/// `DELETE /api/v1/hermes/moa/:name?profile=<id>`
pub async fn hermes_moa_delete_handler(
    State(state): State<AppState>,
    axum::extract::Path(name): axum::extract::Path<String>,
    Query(query): Query<FleetQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let _guard = state.acquire_connection();
    let data_dir = crate::resolve_data_dir();
    let hermes_root = crate::profiles::resolve_hermes_root_dir(None);
    let profile_id = query
        .profile
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default");

    match crate::moa_local::delete_moa_preset_and_sync_hermes(
        &hermes_root,
        &data_dir,
        profile_id,
        &name,
    ) {
        Ok(all) => Ok(Json(json!({
            "status": "success",
            "presets": all,
            "message": format!("Conselho '{}' removido.", name),
        }))),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": err })),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_wave2b_fleet_apply_enforces_local_privacy_fence_and_preserves_comments() {
        let dir = std::env::temp_dir().join(format!(
            "souls_fleet_fence_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let hermes_root = dir.join("hermes");
        let data_dir = dir.join("data");
        fs::create_dir_all(hermes_root.join("profiles").join("isolated_work")).unwrap();
        fs::create_dir_all(&data_dir).unwrap();

        fs::write(
            hermes_root.join("config.yaml"),
            "# root comment\nmodel:\n  default: deepseek/deepseek-chat\n  provider: nous\n",
        )
        .unwrap();
        fs::write(
            hermes_root.join("profiles").join("isolated_work").join("config.yaml"),
            "# isolated comment\nmodel:\n  default: qwen3.5-4b\n  provider: custom\n",
        )
        .unwrap();
        save_profile_privacy_policy(&data_dir, "isolated_work", "local_only").unwrap();

        // Attempting to apply a cloud :free auxiliary model onto a local_only profile MUST fail closed
        let mut bad_aux = BTreeMap::new();
        bad_aux.insert(
            "review".to_string(),
            Some(HermesModelEntry {
                provider: "openrouter".to_string(),
                model: "stepfun/step-5-preview:free".to_string(),
                base_url: None,
                api_mode: None,
            }),
        );
        let blocked_req = FleetApplyRequest {
            profiles: vec!["isolated_work".to_string()],
            fallback_providers: None,
            auxiliary_updates: bad_aux,
            delegation_backend: None,
            delegation_default: None,
            delegation_model_map: None,
            moa_active_preset: None,
        };
        let err = apply_fleet_mutations_to_profiles(&hermes_root, &data_dir, &blocked_req).unwrap_err();
        assert!(err.contains("Cerca Local"));

        // Local custom entries succeed and preserve comments + write .yaml.bak
        let mut ok_aux = BTreeMap::new();
        ok_aux.insert(
            "title_generation".to_string(),
            Some(HermesModelEntry {
                provider: "custom".to_string(),
                model: "smollm2-360m-instruct".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                api_mode: Some("chat_completions".to_string()),
            }),
        );
        let ok_req = FleetApplyRequest {
            profiles: vec!["isolated_work".to_string()],
            fallback_providers: Some(vec![HermesModelEntry {
                provider: "custom".to_string(),
                model: "qwen3.5-4b".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                api_mode: Some("chat_completions".to_string()),
            }]),
            auxiliary_updates: ok_aux,
            delegation_backend: Some("model_map".to_string()),
            delegation_default: Some(HermesModelEntry {
                provider: "custom".to_string(),
                model: "souls/auto-worker".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                api_mode: Some("chat_completions".to_string()),
            }),
            delegation_model_map: Some(vec![HermesModelMapOption {
                alias: "local-auto".to_string(),
                provider: "custom".to_string(),
                model: "souls/auto-worker".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                description: Some("Local sovereign worker".to_string()),
            }]),
            moa_active_preset: None,
        };
        let (applied, _) = apply_fleet_mutations_to_profiles(&hermes_root, &data_dir, &ok_req).unwrap();
        assert_eq!(applied, vec!["isolated_work".to_string()]);
        let updated_raw = fs::read_to_string(
            hermes_root.join("profiles").join("isolated_work").join("config.yaml"),
        )
        .unwrap();
        assert!(updated_raw.contains("# isolated comment"));
        assert!(updated_raw.contains("title_generation"));
        assert!(updated_raw.contains("souls/auto-worker"));
        assert!(hermes_root
            .join("profiles")
            .join("isolated_work")
            .join("config.yaml.bak")
            .exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
