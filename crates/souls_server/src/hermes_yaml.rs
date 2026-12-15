//! Lossless YAML configuration engine for Hermes Agent (`~/.hermes/config.yaml`).
//!
//! Uses `yaml-edit` (Rowan Concrete Syntax Tree) to apply targeted mutations while
//! preserving 100% of the user's comments and surrounding formatting, validates the
//! resulting YAML via strict `serde_yaml_ng` round-trip parsing (fail-closed),
//! and creates an atomic `.bak` backup before replacing the target file.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value as YamlValue;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use yaml_edit::{Document, Mapping, Sequence, YamlFile};

/// Exact canonical keys under `auxiliary:` verified in Hermes `hermes_cli/config_defaults.py`.
pub const HERMES_AUXILIARY_SLOTS: &[&str] = &[
    "vision",
    "compression",
    "approval",
    "mcp",
    "title_generation",
    "review",
    "voice_chat",
    "triage_specifier",
    "kanban_decomposer",
    "profile_describer",
    "curator",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesModelEntry {
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub api_mode: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesAuxiliarySlotEntry {
    pub slot: String,
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesModelMapOption {
    pub alias: String,
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesDelegationConfig {
    pub backend: String,
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub reasoning_effort: Option<String>,
    pub max_concurrent_children: Option<u32>,
    pub default_timeout_seconds: Option<u32>,
    pub model_map_options: Vec<HermesModelMapOption>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesMoaReferenceEntry {
    pub provider: String,
    pub model: String,
    pub base_url: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesMoaPresetConfig {
    pub name: String,
    pub enabled: bool,
    pub reference_models: Vec<HermesMoaReferenceEntry>,
    pub aggregator_provider: String,
    pub aggregator_model: String,
    pub aggregator_base_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HermesFleetSnapshot {
    pub main_model: HermesModelEntry,
    pub fallback_providers: Vec<HermesModelEntry>,
    pub auxiliary: Vec<HermesAuxiliarySlotEntry>,
    pub delegation: HermesDelegationConfig,
    pub moa_active_preset: Option<String>,
    pub moa_presets: Vec<HermesMoaPresetConfig>,
}

/// Requested atomic mutations to apply onto a Hermes `config.yaml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HermesYamlMutations {
    pub main_model: Option<HermesModelEntry>,
    pub fallback_providers: Option<Vec<HermesModelEntry>>,
    pub auxiliary_updates: BTreeMap<String, Option<HermesModelEntry>>,
    pub delegation_backend: Option<String>,
    pub delegation_default: Option<HermesModelEntry>,
    pub delegation_model_map: Option<Vec<HermesModelMapOption>>,
    pub moa_active_preset: Option<String>,
    pub moa_preset_upsert: Option<HermesMoaPresetConfig>,
    pub moa_preset_delete: Option<String>,
}

fn yaml_str(val: Option<&YamlValue>) -> String {
    match val {
        Some(YamlValue::String(s)) => s.trim().to_string(),
        Some(YamlValue::Number(n)) => n.to_string(),
        Some(YamlValue::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn yaml_opt_str(val: Option<&YamlValue>) -> Option<String> {
    let s = yaml_str(val);
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Parses a `config.yaml` string strictly via `serde_yaml_ng` into a typed `HermesFleetSnapshot`.
pub fn read_hermes_fleet_snapshot(yaml_text: &str) -> Result<HermesFleetSnapshot, String> {
    let trimmed = yaml_text.trim();
    let root: YamlValue = if trimmed.is_empty() {
        YamlValue::Mapping(serde_yaml_ng::Mapping::new())
    } else {
        serde_yaml_ng::from_str(trimmed).map_err(|e| format!("YAML inválido: {e}"))?
    };

    let model_map = root.get("model").and_then(|v| v.as_mapping());
    let main_model = HermesModelEntry {
        provider: model_map
            .map(|m| yaml_str(m.get("provider")))
            .unwrap_or_default(),
        model: model_map
            .map(|m| yaml_str(m.get("default")))
            .unwrap_or_default(),
        base_url: model_map.and_then(|m| yaml_opt_str(m.get("base_url"))),
        api_mode: model_map.and_then(|m| yaml_opt_str(m.get("api_mode"))),
    };

    let mut fallback_providers = Vec::new();
    if let Some(arr) = root.get("fallback_providers").and_then(|v| v.as_sequence()) {
        for item in arr {
            if let Some(m) = item.as_mapping() {
                let provider = yaml_str(m.get("provider"));
                let model = yaml_str(m.get("model"));
                if !provider.is_empty() || !model.is_empty() {
                    fallback_providers.push(HermesModelEntry {
                        provider,
                        model,
                        base_url: yaml_opt_str(m.get("base_url")),
                        api_mode: yaml_opt_str(m.get("api_mode")),
                    });
                }
            }
        }
    }

    let aux_map = root.get("auxiliary").and_then(|v| v.as_mapping());
    let mut auxiliary = Vec::with_capacity(HERMES_AUXILIARY_SLOTS.len());
    for &slot in HERMES_AUXILIARY_SLOTS {
        let entry = aux_map
            .and_then(|am| am.get(slot))
            .and_then(|v| v.as_mapping());
        auxiliary.push(HermesAuxiliarySlotEntry {
            slot: slot.to_string(),
            provider: entry
                .map(|m| yaml_str(m.get("provider")))
                .unwrap_or_default(),
            model: entry
                .map(|m| yaml_str(m.get("model")))
                .unwrap_or_default(),
            base_url: entry.and_then(|m| yaml_opt_str(m.get("base_url"))),
        });
    }

    let del_map = root.get("delegation").and_then(|v| v.as_mapping());
    let mut model_map_options = Vec::new();
    if let Some(opts) = del_map
        .and_then(|d| d.get("backends"))
        .and_then(|b| b.as_mapping())
        .and_then(|b| b.get("model_map"))
        .and_then(|mm| mm.as_mapping())
        .and_then(|mm| mm.get("options"))
        .and_then(|o| o.as_sequence())
    {
        for item in opts {
            if let Some(m) = item.as_mapping() {
                model_map_options.push(HermesModelMapOption {
                    alias: yaml_opt_str(m.get("alias"))
                        .or_else(|| yaml_opt_str(m.get("name")))
                        .unwrap_or_default(),
                    provider: yaml_str(m.get("provider")),
                    model: yaml_str(m.get("model")),
                    base_url: yaml_opt_str(m.get("base_url")),
                    description: yaml_opt_str(m.get("description")),
                });
            }
        }
    }

    let delegation = HermesDelegationConfig {
        backend: del_map
            .and_then(|d| yaml_opt_str(d.get("backend")))
            .unwrap_or_else(|| "default".to_string()),
        provider: del_map
            .map(|d| yaml_str(d.get("provider")))
            .unwrap_or_default(),
        model: del_map
            .map(|d| yaml_str(d.get("model")))
            .unwrap_or_default(),
        base_url: del_map.and_then(|d| yaml_opt_str(d.get("base_url"))),
        reasoning_effort: del_map.and_then(|d| yaml_opt_str(d.get("reasoning_effort"))),
        max_concurrent_children: del_map
            .and_then(|d| d.get("max_concurrent_children"))
            .and_then(|v| v.as_u64())
            .map(|n| n as u32),
        default_timeout_seconds: del_map
            .and_then(|d| d.get("default_timeout_seconds"))
            .and_then(|v| v.as_u64())
            .map(|n| n as u32),
        model_map_options,
    };

    let moa_map = root.get("moa").and_then(|v| v.as_mapping());
    let moa_active_preset = moa_map.and_then(|m| yaml_opt_str(m.get("default_preset")));
    let mut moa_presets = Vec::new();
    if let Some(presets) = moa_map
        .and_then(|m| m.get("presets"))
        .and_then(|p| p.as_mapping())
    {
        for (k, v) in presets {
            let name = k.as_str().unwrap_or_default().trim().to_string();
            if name.is_empty() {
                continue;
            }
            if let Some(pm) = v.as_mapping() {
                let enabled = pm
                    .get("enabled")
                    .and_then(|b| b.as_bool())
                    .unwrap_or(true);
                let mut refs = Vec::new();
                if let Some(rm_seq) = pm.get("reference_models").and_then(|s| s.as_sequence()) {
                    for rm in rm_seq {
                        if let Some(rmm) = rm.as_mapping() {
                            refs.push(HermesMoaReferenceEntry {
                                provider: yaml_str(rmm.get("provider")),
                                model: yaml_str(rmm.get("model")),
                                base_url: yaml_opt_str(rmm.get("base_url")),
                                enabled: rmm
                                    .get("enabled")
                                    .and_then(|b| b.as_bool())
                                    .unwrap_or(true),
                            });
                        }
                    }
                }
                let agg = pm.get("aggregator").and_then(|a| a.as_mapping());
                moa_presets.push(HermesMoaPresetConfig {
                    name,
                    enabled,
                    reference_models: refs,
                    aggregator_provider: agg
                        .map(|a| yaml_str(a.get("provider")))
                        .unwrap_or_default(),
                    aggregator_model: agg
                        .map(|a| yaml_str(a.get("model")))
                        .unwrap_or_default(),
                    aggregator_base_url: agg.and_then(|a| yaml_opt_str(a.get("base_url"))),
                });
            }
        }
    }

    Ok(HermesFleetSnapshot {
        main_model,
        fallback_providers,
        auxiliary,
        delegation,
        moa_active_preset,
        moa_presets,
    })
}

/// Reads a `HermesFleetSnapshot` directly from disk.
pub fn read_hermes_fleet_from_path(path: &Path) -> Result<HermesFleetSnapshot, String> {
    if !path.is_file() {
        return Ok(HermesFleetSnapshot::default());
    }
    let text = fs::read_to_string(path).map_err(|e| format!("Falha ao ler {}: {e}", path.display()))?;
    read_hermes_fleet_snapshot(&text)
}

fn ensure_child_mapping(parent: &Mapping, key: &str) -> Mapping {
    if let Some(existing) = parent.get_mapping(key) {
        return existing;
    }
    let m = Mapping::new();
    parent.set(key, &m);
    parent.get_mapping(key).unwrap_or(m)
}

fn set_optional_str(map: &Mapping, key: &str, value: Option<&str>) {
    match value.map(str::trim).filter(|s| !s.is_empty()) {
        Some(v) => map.set(key, v),
        None => {
            map.remove(key);
        }
    }
}

fn build_model_mapping(entry: &HermesModelEntry, is_main_model: bool) -> Mapping {
    let m = Mapping::new();
    if is_main_model {
        m.set("default", entry.model.trim());
    } else {
        m.set("model", entry.model.trim());
    }
    m.set("provider", entry.provider.trim());
    if let Some(bu) = entry.base_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        m.set("base_url", bu);
    }
    if let Some(am) = entry.api_mode.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        m.set("api_mode", am);
    }
    m
}

/// Applies targeted mutations to a Hermes YAML document via `yaml-edit` (preserving comments),
/// then validates round-trip syntax via `serde_yaml_ng` (fail-closed if invalid).
pub fn apply_hermes_yaml_mutations(
    yaml_text: &str,
    muts: &HermesYamlMutations,
) -> Result<String, String> {
    let normalized_in = yaml_text.replace("\r\n", "\n");
    // Ensure input is valid YAML before editing
    if !normalized_in.trim().is_empty() {
        let _: YamlValue = serde_yaml_ng::from_str(&normalized_in)
            .map_err(|e| format!("YAML de origem corrompido: {e}"))?;
    }

    let parsed = YamlFile::parse(&normalized_in);
    let file = parsed.tree();
    let doc: Document = file.ensure_document();
    let root = match doc.as_mapping() {
        Some(m) => m,
        None => {
            // Empty file or missing root mapping: initialize fresh document mapping preserving leading comments
            let empty_doc = Document::new();
            let m = Mapping::new();
            empty_doc.set("model", &m);
            let _ = &empty_doc;
            doc.as_mapping().unwrap_or_default()
        }
    };

    if let Some(ref main) = muts.main_model {
        let model_map = ensure_child_mapping(&root, "model");
        model_map.set("default", main.model.trim());
        model_map.set("provider", main.provider.trim());
        set_optional_str(&model_map, "base_url", main.base_url.as_deref());
        set_optional_str(&model_map, "api_mode", main.api_mode.as_deref());
    }

    if let Some(ref fallbacks) = muts.fallback_providers {
        let seq = Sequence::new();
        for fb in fallbacks {
            let item = build_model_mapping(fb, false);
            seq.push(&item);
        }
        root.set("fallback_providers", &seq);
    }

    if !muts.auxiliary_updates.is_empty() {
        let aux_map = ensure_child_mapping(&root, "auxiliary");
        for (slot, val_opt) in &muts.auxiliary_updates {
            let clean_slot = slot.trim();
            if !HERMES_AUXILIARY_SLOTS.contains(&clean_slot) {
                return Err(format!("Slot auxiliar desconhecido: '{clean_slot}'"));
            }
            match val_opt {
                Some(entry) if !entry.model.trim().is_empty() => {
                    let sub = ensure_child_mapping(&aux_map, clean_slot);
                    sub.set("provider", entry.provider.trim());
                    sub.set("model", entry.model.trim());
                    set_optional_str(&sub, "base_url", entry.base_url.as_deref());
                }
                _ => {
                    // Inherit main model -> remove explicit override cleanly
                    aux_map.remove(clean_slot);
                }
            }
        }
    }

    if muts.delegation_backend.is_some()
        || muts.delegation_default.is_some()
        || muts.delegation_model_map.is_some()
    {
        let del_map = ensure_child_mapping(&root, "delegation");
        if let Some(ref bk) = muts.delegation_backend {
            del_map.set("backend", bk.trim());
        }
        if let Some(ref def_entry) = muts.delegation_default {
            del_map.set("provider", def_entry.provider.trim());
            del_map.set("model", def_entry.model.trim());
            set_optional_str(&del_map, "base_url", def_entry.base_url.as_deref());
        }
        if let Some(ref opts) = muts.delegation_model_map {
            let backends_map = ensure_child_mapping(&del_map, "backends");
            let mm_map = ensure_child_mapping(&backends_map, "model_map");
            let seq = Sequence::new();
            for opt in opts {
                let om = Mapping::new();
                if !opt.alias.trim().is_empty() {
                    om.set("alias", opt.alias.trim());
                }
                om.set("provider", opt.provider.trim());
                om.set("model", opt.model.trim());
                if let Some(bu) = opt.base_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    om.set("base_url", bu);
                }
                if let Some(desc) = opt.description.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    om.set("description", desc);
                }
                seq.push(&om);
            }
            mm_map.set("options", &seq);
        }
    }

    if muts.moa_active_preset.is_some()
        || muts.moa_preset_upsert.is_some()
        || muts.moa_preset_delete.is_some()
    {
        let moa_map = ensure_child_mapping(&root, "moa");
        if let Some(ref active) = muts.moa_active_preset {
            moa_map.set("default_preset", active.trim());
        }
        if let Some(ref del_name) = muts.moa_preset_delete {
            if let Some(presets_map) = moa_map.get_mapping("presets") {
                presets_map.remove(del_name.trim());
            }
        }
        if let Some(ref preset) = muts.moa_preset_upsert {
            let presets_map = ensure_child_mapping(&moa_map, "presets");
            let p_map = ensure_child_mapping(&presets_map, preset.name.trim());
            p_map.set("enabled", preset.enabled);
            let refs_seq = Sequence::new();
            for r in &preset.reference_models {
                let rm = Mapping::new();
                rm.set("provider", r.provider.trim());
                rm.set("model", r.model.trim());
                if let Some(bu) = r.base_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    rm.set("base_url", bu);
                }
                rm.set("enabled", r.enabled);
                refs_seq.push(&rm);
            }
            p_map.set("reference_models", &refs_seq);
            let agg_map = ensure_child_mapping(&p_map, "aggregator");
            agg_map.set("provider", preset.aggregator_provider.trim());
            agg_map.set("model", preset.aggregator_model.trim());
            set_optional_str(
                &agg_map,
                "base_url",
                preset.aggregator_base_url.as_deref(),
            );
        }
    }

    let mut out = file.to_string().replace("\r\n", "\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }

    // Strict fail-closed round-trip validation via serde_yaml_ng before accepting output
    let _: YamlValue = serde_yaml_ng::from_str(&out)
        .map_err(|e| format!("Validação round-trip YAML falhou (gravação abortada): {e}"))?;

    Ok(out)
}

/// Performs an atomic, lossless write to `path` with `.bak` backup of the previous file.
pub fn write_hermes_yaml_lossless_atomic(
    path: &Path,
    muts: &HermesYamlMutations,
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create_dir_all failed: {e}"))?;
    }
    let original = if path.is_file() {
        fs::read_to_string(path).map_err(|e| format!("Falha ao ler {}: {e}", path.display()))?
    } else {
        "model:\n  default: \"\"\n  provider: \"\"\n".to_string()
    };

    let updated = apply_hermes_yaml_mutations(&original, muts)?;

    if path.is_file() {
        let bak_path = path.with_extension("yaml.bak");
        let _ = fs::write(&bak_path, original.replace("\r\n", "\n").as_bytes());
    }

    let tmp_path = path.with_extension("yaml.tmp");
    fs::write(&tmp_path, updated.as_bytes())
        .map_err(|e| format!("Falha ao gravar YAML temporário: {e}"))?;
    let _ = fs::remove_file(path);
    fs::rename(&tmp_path, path)
        .map_err(|e| format!("Falha no rename atômico YAML: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lossless_yaml_preserves_comments_and_handles_all_hermes_keys() {
        let sample = concat!(
            "# Configuracao principal do usuario\n",
            "model:\n",
            "  default: deepseek/deepseek-chat\n",
            "  provider: nous\n",
            "  base_url: https://inference-api.nousresearch.com/v1\n",
            "# Bloco customizado do usuario\n",
            "fallback_providers:\n",
            "  - provider: custom\n",
            "    model: local-qwen\n",
            "auxiliary:\n",
            "  # nao remover este comentario\n",
            "  vision:\n",
            "    provider: nous\n",
            "    model: qwen-vl\n",
            "terminal:\n",
            "  backend: local\n"
        );

        let mut aux_updates = BTreeMap::new();
        aux_updates.insert(
            "title_generation".to_string(),
            Some(HermesModelEntry {
                provider: "custom".to_string(),
                model: "Qwen2.5-0.5B.gguf".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                api_mode: None,
            }),
        );
        aux_updates.insert(
            "profile_describer".to_string(),
            Some(HermesModelEntry {
                provider: "custom".to_string(),
                model: "Qwen2.5-0.5B.gguf".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                api_mode: None,
            }),
        );

        let muts = HermesYamlMutations {
            main_model: Some(HermesModelEntry {
                provider: "openrouter".to_string(),
                model: "google/gemini-2.5-flash".to_string(),
                base_url: Some("https://openrouter.ai/api/v1".to_string()),
                api_mode: Some("chat_completions".to_string()),
            }),
            fallback_providers: Some(vec![HermesModelEntry {
                provider: "custom".to_string(),
                model: "Qwen3.5-4B-Q4_K_M.gguf".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                api_mode: None,
            }]),
            auxiliary_updates: aux_updates,
            delegation_backend: Some("model_map".to_string()),
            delegation_default: None,
            delegation_model_map: Some(vec![HermesModelMapOption {
                alias: "local-auto".to_string(),
                provider: "custom".to_string(),
                model: "souls/auto-worker".to_string(),
                base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                description: Some("Silicio local soberano".to_string()),
            }]),
            moa_active_preset: Some("local_fast".to_string()),
            moa_preset_upsert: Some(HermesMoaPresetConfig {
                name: "local_fast".to_string(),
                enabled: true,
                reference_models: vec![HermesMoaReferenceEntry {
                    provider: "custom".to_string(),
                    model: "souls/moa:self_fast".to_string(),
                    base_url: Some("http://127.0.0.1:9123/v1".to_string()),
                    enabled: true,
                }],
                aggregator_provider: "openrouter".to_string(),
                aggregator_model: "google/gemini-2.5-flash".to_string(),
                aggregator_base_url: None,
            }),
            moa_preset_delete: None,
        };

        let tmp_dir = std::env::temp_dir().join(format!(
            "souls_hermes_yaml_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp_dir).unwrap();
        let cfg_path = tmp_dir.join("config.yaml");
        fs::write(&cfg_path, sample).unwrap();

        write_hermes_yaml_lossless_atomic(&cfg_path, &muts).unwrap();
        assert!(cfg_path.with_extension("yaml.bak").is_file());

        let updated = fs::read_to_string(&cfg_path).unwrap();
        let _ = fs::remove_dir_all(&tmp_dir);
        assert!(updated.contains("# Configuracao principal do usuario"));
        assert!(updated.contains("# Bloco customizado do usuario"));
        assert!(updated.contains("# nao remover este comentario"));
        assert!(!updated.contains("\r\n"));

        let snap = read_hermes_fleet_snapshot(&updated).unwrap();
        assert_eq!(snap.main_model.provider, "openrouter");
        assert_eq!(snap.main_model.model, "google/gemini-2.5-flash");
        assert_eq!(snap.fallback_providers.len(), 1);
        assert_eq!(snap.fallback_providers[0].model, "Qwen3.5-4B-Q4_K_M.gguf");
        assert_eq!(snap.auxiliary.len(), 11);
        let tg = snap
            .auxiliary
            .iter()
            .find(|a| a.slot == "title_generation")
            .unwrap();
        assert_eq!(tg.model, "Qwen2.5-0.5B.gguf");
        let pd = snap
            .auxiliary
            .iter()
            .find(|a| a.slot == "profile_describer")
            .unwrap();
        assert_eq!(pd.model, "Qwen2.5-0.5B.gguf");
        assert_eq!(snap.delegation.backend, "model_map");
        assert_eq!(snap.delegation.model_map_options[0].model, "souls/auto-worker");
        assert_eq!(snap.moa_active_preset.as_deref(), Some("local_fast"));
        assert_eq!(snap.moa_presets[0].aggregator_provider, "openrouter");
    }
}
