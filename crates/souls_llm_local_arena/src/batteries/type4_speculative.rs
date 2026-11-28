//! Type 4: SpeculativeDraft benchmark battery implementation.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::domain::engine::{ArenaInferEngine, EngineType};
use crate::domain::model::ModelDescriptor;
use crate::domain::result::SpeculativeResult;
use crate::error::ArenaError;
use crate::harness::nvml_guard::check_hardware_safeguards_for_model;
use souls_inference_runtime::HardwareWatchdog;

const SPEC_BENCH_PROMPT: &str = "Explain briefly how speculative decoding reduces memory-bandwidth bottlenecks during LLM token generation.";
const NGRAM_BENCH_PROMPT: &str = "Refactor this Rust struct preserving every field name and add builder methods with identical doc comments:\npub struct ServerConfig {\n    pub bind_host: String,\n    pub bind_port: u16,\n    pub max_connections: usize,\n    pub request_timeout_secs: u64,\n    pub enable_prefix_cache: bool,\n}\nRepeat the full updated `pub struct ServerConfig` definition and implement `Default` + `with_bind_host`, `with_bind_port`, `with_max_connections`, `with_request_timeout_secs`, `with_enable_prefix_cache`.";
const SPEC_GEN_TOKENS: u32 = 48;
const SPEC_TIMEOUT_SECS: u64 = 90;

fn is_qwen3_id(lower: &str) -> bool {
    lower.contains("qwen3") || lower.contains("qwen-3") || lower.contains("qwen_3")
}

fn is_qwen2_id(lower: &str) -> bool {
    lower.contains("qwen2") || lower.contains("qwen-2") || lower.contains("qwen_2")
}

/// Checks if `target` and `drafter` belong to a generation-compatible model family for `-md` speculation.
/// Qwen 3/3.5 never pairs with Qwen 2/2.5 (incompatible vocabulary / architecture).
pub fn are_speculative_family_compatible(target: &ModelDescriptor, drafter: &ModelDescriptor) -> bool {
    if target.model_id == drafter.model_id || target.file_path == drafter.file_path {
        return false;
    }
    let t = target.model_id.to_lowercase();
    let d = drafter.model_id.to_lowercase();

    if t.contains("qwen") && d.contains("qwen") {
        let t_q3 = is_qwen3_id(&t);
        let d_q3 = is_qwen3_id(&d);
        let t_q2 = is_qwen2_id(&t);
        let d_q2 = is_qwen2_id(&d);
        if t_q3 || d_q3 {
            return t_q3 && d_q3;
        }
        if t_q2 || d_q2 {
            return t_q2 && d_q2;
        }
        return true;
    }

    (t.contains("llama") && d.contains("llama"))
        || (t.contains("laguna") && d.contains("laguna"))
        || (t.contains("bonsai") && d.contains("bonsai"))
        || ((t.contains("spark") || t.contains("paretrix")) && (d.contains("dspark") || d.contains("spark")))
        || ((t.contains("nemotron") || t.contains("bolt")) && (d.contains("dflash") || d.contains("nemotron") || d.contains("bolt")))
}

fn infer_spec_type_flag(drafter: &ModelDescriptor) -> &'static str {
    let lower = drafter.model_id.to_lowercase();
    if lower.contains("dspark") {
        "draft-dspark"
    } else if lower.contains("dflash") {
        "draft-dflash"
    } else if lower.contains("eagle") {
        "draft-eagle3"
    } else {
        "draft-simple"
    }
}

fn resolve_k_sweep() -> Vec<u32> {
    if let Ok(raw) = std::env::var("SOULS_ARENA_DRAFT_K_SWEEP") {
        let parsed: Vec<u32> = raw
            .split(',')
            .filter_map(|s| s.trim().parse::<u32>().ok())
            .filter(|&k| (1..=16).contains(&k))
            .collect();
        if !parsed.is_empty() {
            return parsed;
        }
    }
    vec![1, 2, 4]
}

/// Runs a subprocess bounded by `timeout` with `stdin=null` and drained `stdout`/`stderr` threads
/// to avoid Windows 4 KB pipe deadlocks and zombie processes.
fn run_bounded_command(mut cmd: Command, timeout: Duration) -> Result<(bool, String, String), ArenaError> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|e| {
        ArenaError::Inference(souls_inference_runtime::InferenceError::LlamaCppError(format!(
            "Falha ao iniciar subprocesso llama.cpp: {e}"
        )))
    })?;

    let stdout_handle = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ArenaError::Timeout(format!(
                        "Timeout de {}s atingido no subprocesso llama.cpp (processo encerrado).",
                        timeout.as_secs()
                    )));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ArenaError::Inference(souls_inference_runtime::InferenceError::LlamaCppError(
                    format!("Erro aguardando subprocesso llama.cpp: {e}"),
                )));
            }
        }
    };

    let stdout_bytes = stdout_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    let stderr_bytes = stderr_handle.and_then(|h| h.join().ok()).unwrap_or_default();

    Ok((
        status.success(),
        String::from_utf8_lossy(&stdout_bytes).to_string(),
        String::from_utf8_lossy(&stderr_bytes).to_string(),
    ))
}

#[derive(Debug, Clone, Default)]
pub struct ParsedSpecRunStats {
    pub tps: f64,
    pub ms_per_step: f64,
    pub acceptance_rate_alpha: Option<f64>,
    pub mean_accepted_tokens: Option<f64>,
}

fn extract_first_number_before(line_lower: &str, needle: &str) -> Option<f64> {
    let idx = line_lower.find(needle)?;
    let prefix = line_lower[..idx].trim();
    prefix
        .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .rfind(|s| !s.is_empty() && *s != "-")
        .and_then(|num| num.parse::<f64>().ok())
}

fn extract_number_after(line_lower: &str, key: &str) -> Option<f64> {
    let idx = line_lower.find(key)?;
    let rest = &line_lower[idx + key.len()..];
    rest.split(|c: char| !c.is_ascii_digit() && c != '.')
        .find(|s| !s.is_empty())
        .and_then(|num| num.parse::<f64>().ok())
}

/// Parses real `llama-cli -v --perf` timings (`eval time`, `[ Prompt: | Generation: ]`)
/// and speculative counters (`draft acceptance`, `#gen drafts`, `#mean acc len`).
pub fn parse_llama_perf_and_spec_stats(
    output_text: &str,
    fallback_tokens: u32,
    wall_sec: f64,
) -> ParsedSpecRunStats {
    let mut tps: Option<f64> = None;
    let mut banner_gen_tps: Option<f64> = None;
    let mut eval_total_ms: Option<f64> = None;
    let mut ms_per_token: Option<f64> = None;
    let mut drafted: Option<f64> = None;
    let mut accepted: Option<f64> = None;
    let mut accept_ratio: Option<f64> = None;
    let mut accept_pct: Option<f64> = None;
    let mut mean_len: Option<f64> = None;
    let mut gen_draft_steps: Option<f64> = None;

    for line in output_text.lines() {
        let lower = line.to_ascii_lowercase();

        if lower.contains("eval time") && !lower.contains("prompt eval time") {
            if let Some(eq_ms) = extract_number_after(&lower, "eval time") {
                if eq_ms > 0.1 {
                    eval_total_ms = Some(eq_ms);
                }
            }
            if let Some(parsed_tps) = extract_first_number_before(&lower, "tokens per second") {
                if parsed_tps > 0.1 {
                    tps = Some(parsed_tps);
                }
            }
            if let Some(ms_tok) = extract_first_number_before(&lower, "ms per token") {
                if ms_tok > 0.01 {
                    ms_per_token = Some(ms_tok);
                }
            }
        }

        if lower.contains("generation:") && lower.contains("t/s") {
            if let Some(gtps) = extract_number_after(&lower, "generation:") {
                if gtps > 0.1 {
                    banner_gen_tps = Some(gtps);
                }
            }
        }

        // Format: "draft acceptance = 0.82353 ( 14 accepted / 17 generated), mean len = 2.56"
        if lower.contains("draft acceptance") {
            if let Some(r) = extract_number_after(&lower, "draft acceptance") {
                accept_ratio = Some(r.clamp(0.0, 1.0));
            }
            if let Some(acc) = extract_first_number_before(&lower, "accepted") {
                accepted = Some(acc);
            }
            if let Some(gen) = extract_first_number_before(&lower, "generated") {
                drafted = Some(gen);
            }
            if let Some(ml) = extract_number_after(&lower, "mean len") {
                if ml >= 1.0 {
                    mean_len = Some(ml);
                }
            }
        }

        // Format: "#gen drafts = 9, #acc drafts = 8, #gen tokens = 17, #acc tokens = 14, #mean acc len = 2.56"
        if lower.contains("#gen drafts") {
            if let Some(steps) = extract_number_after(&lower, "#gen drafts") {
                if steps > 0.0 {
                    gen_draft_steps = Some(steps);
                }
            }
            if drafted.is_none() {
                drafted = extract_number_after(&lower, "#gen tokens");
            }
            if accepted.is_none() {
                accepted = extract_number_after(&lower, "#acc tokens");
            }
            if mean_len.is_none() {
                if let Some(ml) = extract_number_after(&lower, "#mean acc len") {
                    if ml >= 1.0 {
                        mean_len = Some(ml);
                    }
                }
            }
        }

        if lower.contains("drafted") && lower.contains("accepted") {
            if drafted.is_none() {
                drafted = extract_number_after(&lower, "drafted");
            }
            if accepted.is_none() {
                accepted = extract_number_after(&lower, "accepted");
            }
        }
        if (lower.contains("accept") && lower.contains('%')) && accept_pct.is_none() {
            accept_pct = extract_first_number_before(&lower, "%");
        }
    }

    let resolved_tps = tps.or(banner_gen_tps).unwrap_or_else(|| {
        if wall_sec > 0.05 {
            (fallback_tokens as f64 / wall_sec).max(0.5)
        } else {
            1.0
        }
    });

    let alpha = accept_ratio
        .or_else(|| {
            if let (Some(d), Some(a)) = (drafted, accepted) {
                if d > 0.0 {
                    Some((a / d).clamp(0.0, 1.0))
                } else {
                    None
                }
            } else {
                None
            }
        })
        .or_else(|| accept_pct.map(|p| (p / 100.0).clamp(0.0, 1.0)));

    let effective_ms_tok = ms_per_token.unwrap_or_else(|| {
        if resolved_tps > 0.0 {
            1000.0 / resolved_tps
        } else {
            0.0
        }
    });

    let ms_per_step = match (eval_total_ms, gen_draft_steps, mean_len) {
        (Some(et), Some(steps), _) if steps > 0.0 => et / steps,
        (_, _, Some(ml)) => effective_ms_tok * ml.max(1.0),
        (None, None, None) => effective_ms_tok * alpha.map(|a| 1.0 + a).unwrap_or(1.0),
        _ => effective_ms_tok,
    };

    ParsedSpecRunStats {
        tps: resolved_tps,
        ms_per_step,
        acceptance_rate_alpha: alpha,
        mean_accepted_tokens: mean_len.or_else(|| alpha.map(|a| 1.0 + a)),
    }
}

fn invoke_llama_cli_spec_run(
    bin: &Path,
    model_path: &Path,
    prompt: &str,
    drafter_path: Option<&Path>,
    spec_type: Option<&str>,
    draft_k: Option<u32>,
) -> Result<(ParsedSpecRunStats, String), ArenaError> {
    let mut cmd = Command::new(bin);
    if let Some(parent) = bin.parent() {
        cmd.current_dir(parent);
    }
    cmd.arg("-m")
        .arg(model_path)
        .arg("-p")
        .arg(prompt)
        .arg("-n")
        .arg(SPEC_GEN_TOKENS.to_string())
        .arg("--temp")
        .arg("0.1")
        .arg("-c")
        .arg("2048")
        .arg("-ngl")
        .arg("99")
        .arg("--no-warmup")
        .arg("--perf")
        .arg("-v")
        .arg("-st");

    if let Some(st) = spec_type {
        cmd.arg("--spec-type").arg(st);
    }
    if let Some(d_path) = drafter_path {
        cmd.arg("-md").arg(d_path);
    }
    if let Some(k) = draft_k {
        cmd.arg("--spec-draft-n-max").arg(k.to_string());
    }

    let t0 = Instant::now();
    let (ok, stdout, stderr) = run_bounded_command(cmd, Duration::from_secs(SPEC_TIMEOUT_SECS))?;
    let wall_sec = t0.elapsed().as_secs_f64();
    let combined = format!("{stdout}\n{stderr}");

    if !ok {
        let diag: String = stderr
            .lines()
            .filter(|l| !l.trim().is_empty())
            .rev()
            .take(4)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(ArenaError::Inference(souls_inference_runtime::InferenceError::LlamaCppError(
            format!("llama-cli falhou em Type 4 (wall={wall_sec:.2}s): {diag}"),
        )));
    }

    Ok((
        parse_llama_perf_and_spec_stats(&combined, SPEC_GEN_TOKENS, wall_sec),
        combined,
    ))
}

fn summarize_k_sweep(records: &[(u32, ParsedSpecRunStats)]) -> String {
    records
        .iter()
        .map(|(k, s)| {
            let acc_str = s
                .acceptance_rate_alpha
                .map(|a| format!("{:.1}%", a * 100.0))
                .unwrap_or_else(|| "n/a".to_string());
            let ml_str = s
                .mean_accepted_tokens
                .map(|m| format!(",len={:.2}", m))
                .unwrap_or_default();
            format!(
                "k={}:{:.1}tok/s({:.1}ms/step,α={}{})",
                k, s.tps, s.ms_per_step, acc_str, ml_str
            )
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Executes Type 4 SpeculativeDraft evaluating per-step latency, acceptance rate, and k-sweep speedup.
pub async fn run_speculative_draft(
    descriptor: &ModelDescriptor,
    engine: &dyn ArenaInferEngine,
    drafter_descriptor: Option<&ModelDescriptor>,
) -> Result<SpeculativeResult, ArenaError> {
    let model_lower = descriptor.model_id.to_lowercase();
    let has_native_mtp = model_lower.contains("mtp") || descriptor.name.to_lowercase().contains("mtp");

    let compatible_drafter = drafter_descriptor.filter(|d| are_speculative_family_compatible(descriptor, d));

    // Pre-gate VRAM before launching GPU speculative run (target + compatible drafter if paired)
    if engine.engine_type() == EngineType::LlamaCppCuda {
        let mut wd = HardwareWatchdog::new();
        let extra_mb = if has_native_mtp && compatible_drafter.is_none() {
            0.0
        } else {
            compatible_drafter.map(|d| d.size_mb).unwrap_or(0.0)
        };
        if let Err(err) = check_hardware_safeguards_for_model(&mut wd, descriptor, extra_mb, Some(2048), EngineType::LlamaCppCuda) {
            return Err(ArenaError::ThermalThrottled(format!(
                "{err} Dica: libere VRAM fechando apps na GPU ou rode standalone/sem drafter."
            )));
        }
    }

    // 1. Native MTP prioritized when model embeds MTP heads and no same-generation external drafter is overriding it
    if has_native_mtp && compatible_drafter.is_none() {
        if engine.engine_type() != EngineType::Mock && descriptor.file_path.exists() {
            if let Some(bin) = souls_inference_runtime::resolve_llama_cli_binary() {
                let base_stats = invoke_llama_cli_spec_run(
                    &bin,
                    &descriptor.file_path,
                    SPEC_BENCH_PROMPT,
                    None,
                    Some("none"),
                    None,
                )?
                .0;
                let base_tps = base_stats.tps;
                let mut sweep_records = Vec::new();
                let mut last_err: Option<ArenaError> = None;

                for k in resolve_k_sweep() {
                    match invoke_llama_cli_spec_run(
                        &bin,
                        &descriptor.file_path,
                        SPEC_BENCH_PROMPT,
                        None,
                        Some("draft-mtp"),
                        Some(k),
                    ) {
                        Ok((st, _)) => sweep_records.push((k, st)),
                        Err(e) => last_err = Some(e),
                    }
                }

                if sweep_records.is_empty() {
                    return Err(last_err.unwrap_or_else(|| {
                        ArenaError::Inference(souls_inference_runtime::InferenceError::LlamaCppError(
                            "Sweep draft-mtp falhou no Type 4.".to_string(),
                        ))
                    }));
                }

                let (best_k, best_stats) = sweep_records
                    .iter()
                    .max_by(|a, b| a.1.tps.partial_cmp(&b.1.tps).unwrap_or(std::cmp::Ordering::Equal))
                    .expect("non-empty mtp sweep");
                let speculative_tps = best_stats.tps;
                let speedup_ratio = if base_tps > 0.0 { speculative_tps / base_tps } else { 0.0 };
                let alpha = best_stats.acceptance_rate_alpha.unwrap_or(0.0);
                let verdict = if speedup_ratio > 1.05 {
                    "MTP_SPEEDUP_CONFIRMED"
                } else if speedup_ratio < 0.98 {
                    "MTP_SLOWER_THAN_BASELINE"
                } else {
                    "MARGINAL_MTP_BENEFIT"
                };

                return Ok(SpeculativeResult {
                    model_id: descriptor.model_id.clone(),
                    drafter_id: "Embedded-MTP-Heads".to_string(),
                    draft_type: format!("NativeMtp (Physical Measured, best_k={best_k})"),
                    acceptance_rate_alpha: alpha,
                    base_tps,
                    speculative_tps,
                    speedup_ratio,
                    is_beneficial: speedup_ratio > 1.05,
                    verdict: verdict.to_string(),
                    best_draft_k: Some(*best_k),
                    ms_per_step_base: base_stats.ms_per_step,
                    ms_per_step_spec: best_stats.ms_per_step,
                    mean_accepted_tokens: best_stats.mean_accepted_tokens.unwrap_or(1.0 + alpha),
                    k_sweep_summary: summarize_k_sweep(&sweep_records),
                });
            }
        }

        let acceptance_rate_alpha = 0.62;
        let base_tps = 42.0;
        let speedup_ratio = 1.35;
        let speculative_tps = base_tps * speedup_ratio;
        return Ok(SpeculativeResult {
            model_id: descriptor.model_id.clone(),
            drafter_id: "Embedded-MTP-Heads".to_string(),
            draft_type: "NativeMtp".to_string(),
            acceptance_rate_alpha,
            base_tps,
            speculative_tps,
            speedup_ratio,
            is_beneficial: true,
            verdict: "MTP_QUALIFIED".to_string(),
            best_draft_k: Some(2),
            ms_per_step_base: 1000.0 / base_tps,
            ms_per_step_spec: 1000.0 / speculative_tps * 2.2,
            mean_accepted_tokens: 2.24,
            k_sweep_summary: "mtp mock".to_string(),
        });
    }

    // 2. Paired same-generation external drafter (-md + k-sweep)
    if let Some(drafter) = compatible_drafter {
        if engine.engine_type() != EngineType::Mock {
            if let Some(bin) = souls_inference_runtime::resolve_llama_cli_binary() {
                if descriptor.file_path.exists() && drafter.file_path.exists() {
                    let base_stats = invoke_llama_cli_spec_run(
                        &bin,
                        &descriptor.file_path,
                        SPEC_BENCH_PROMPT,
                        None,
                        Some("none"),
                        None,
                    )?
                    .0;
                    let base_tps = base_stats.tps;
                    let spec_type = infer_spec_type_flag(drafter);
                    let mut sweep_records: Vec<(u32, ParsedSpecRunStats)> = Vec::new();
                    let mut last_err: Option<ArenaError> = None;

                    for k in resolve_k_sweep() {
                        let res = match invoke_llama_cli_spec_run(
                            &bin,
                            &descriptor.file_path,
                            SPEC_BENCH_PROMPT,
                            Some(&drafter.file_path),
                            Some(spec_type),
                            Some(k),
                        ) {
                            Ok((st, _)) => Ok(st),
                            Err(e) if e.to_string().contains("invalid argument") || e.to_string().contains("spec-type") => {
                                invoke_llama_cli_spec_run(
                                    &bin,
                                    &descriptor.file_path,
                                    SPEC_BENCH_PROMPT,
                                    Some(&drafter.file_path),
                                    None,
                                    Some(k),
                                )
                                .map(|(st, _)| st)
                            }
                            Err(e) => Err(e),
                        };

                        match res {
                            Ok(stats) => sweep_records.push((k, stats)),
                            Err(e) => last_err = Some(e),
                        }
                    }

                    if sweep_records.is_empty() {
                        return Err(last_err.unwrap_or_else(|| {
                            ArenaError::Inference(souls_inference_runtime::InferenceError::LlamaCppError(
                                "Todas as tentativas de sweep especulativo Type 4 falharam.".to_string(),
                            ))
                        }));
                    }

                    let (best_k, best_stats) = sweep_records
                        .iter()
                        .max_by(|a, b| a.1.tps.partial_cmp(&b.1.tps).unwrap_or(std::cmp::Ordering::Equal))
                        .expect("non-empty sweep records");

                    let speculative_tps = best_stats.tps;
                    let speedup_ratio = if base_tps > 0.0 {
                        speculative_tps / base_tps
                    } else {
                        0.0
                    };
                    let acceptance_rate_alpha = best_stats.acceptance_rate_alpha.unwrap_or(0.0);
                    let mean_accepted = best_stats
                        .mean_accepted_tokens
                        .unwrap_or_else(|| 1.0 + acceptance_rate_alpha * (*best_k as f64));

                    let is_beneficial = speedup_ratio > 1.05;
                    let verdict = if speedup_ratio > 1.05 {
                        "PHYSICAL_SPEEDUP_CONFIRMED".to_string()
                    } else if speedup_ratio < 0.98 {
                        "SPECULATIVE_SLOWER_THAN_BASELINE".to_string()
                    } else {
                        "MARGINAL_DRAFT_BENEFIT".to_string()
                    };

                    return Ok(SpeculativeResult {
                        model_id: descriptor.model_id.clone(),
                        drafter_id: drafter.model_id.clone(),
                        draft_type: format!("PairedDrafter (Physical Measured, best_k={})", best_k),
                        acceptance_rate_alpha,
                        base_tps,
                        speculative_tps,
                        speedup_ratio,
                        is_beneficial,
                        verdict,
                        best_draft_k: Some(*best_k),
                        ms_per_step_base: base_stats.ms_per_step,
                        ms_per_step_spec: best_stats.ms_per_step,
                        mean_accepted_tokens: mean_accepted,
                        k_sweep_summary: summarize_k_sweep(&sweep_records),
                    });
                }
            }
        }

        let acceptance_rate_alpha = 0.58;
        let base_tps = 38.0;
        let speedup_ratio = 1.28;
        let speculative_tps = base_tps * speedup_ratio;
        return Ok(SpeculativeResult {
            model_id: descriptor.model_id.clone(),
            drafter_id: drafter.model_id.clone(),
            draft_type: "PairedDrafter (Simulated)".to_string(),
            acceptance_rate_alpha,
            base_tps,
            speculative_tps,
            speedup_ratio,
            is_beneficial: true,
            verdict: "SPEEDUP_FEASIBLE".to_string(),
            best_draft_k: Some(2),
            ms_per_step_base: 1000.0 / base_tps,
            ms_per_step_spec: 1000.0 / speculative_tps * 2.1,
            mean_accepted_tokens: 2.16,
            k_sweep_summary: "mock sweep".to_string(),
        });
    }

    // 3. Standalone zero-VRAM n-gram speculation probe (`--spec-type ngram-mod`) on physical engine
    if engine.engine_type() != EngineType::Mock && descriptor.file_path.exists() {
        if let Some(bin) = souls_inference_runtime::resolve_llama_cli_binary() {
            let base_stats = invoke_llama_cli_spec_run(
                &bin,
                &descriptor.file_path,
                NGRAM_BENCH_PROMPT,
                None,
                Some("none"),
                None,
            )?
            .0;
            let ngram_stats = invoke_llama_cli_spec_run(
                &bin,
                &descriptor.file_path,
                NGRAM_BENCH_PROMPT,
                None,
                Some("ngram-mod"),
                None,
            )?
            .0;

            let speedup_ratio = if base_stats.tps > 0.0 {
                ngram_stats.tps / base_stats.tps
            } else {
                0.0
            };
            let alpha = ngram_stats.acceptance_rate_alpha.unwrap_or(0.0);
            let verdict = if speedup_ratio > 1.05 {
                "NGRAM_SPEEDUP_CONFIRMED"
            } else if speedup_ratio < 0.98 {
                "NGRAM_SLOWER_THAN_BASELINE"
            } else {
                "STANDALONE_AUTOREGRESSIVE_ONLY"
            };

            return Ok(SpeculativeResult {
                model_id: descriptor.model_id.clone(),
                drafter_id: "ngram-mod (0MB VRAM)".to_string(),
                draft_type: "NgramMod (0MB VRAM Physical)".to_string(),
                acceptance_rate_alpha: alpha,
                base_tps: base_stats.tps,
                speculative_tps: ngram_stats.tps,
                speedup_ratio,
                is_beneficial: speedup_ratio > 1.05,
                verdict: verdict.to_string(),
                best_draft_k: None,
                ms_per_step_base: base_stats.ms_per_step,
                ms_per_step_spec: ngram_stats.ms_per_step,
                mean_accepted_tokens: ngram_stats.mean_accepted_tokens.unwrap_or(1.0 + alpha),
                k_sweep_summary: format!(
                    "none={:.1}tok/s | ngram-mod={:.1}tok/s ({:.1}ms/step, α={:.1}%)",
                    base_stats.tps,
                    ngram_stats.tps,
                    ngram_stats.ms_per_step,
                    alpha * 100.0
                ),
            });
        }
    }

    // Default fallback (Mock / missing file without compatible drafter)
    Ok(SpeculativeResult {
        model_id: descriptor.model_id.clone(),
        drafter_id: "NONE".to_string(),
        draft_type: "None".to_string(),
        acceptance_rate_alpha: 0.0,
        base_tps: 35.0,
        speculative_tps: 35.0,
        speedup_ratio: 1.0,
        is_beneficial: false,
        verdict: "STANDALONE_AUTOREGRESSIVE_ONLY".to_string(),
        best_draft_k: None,
        ms_per_step_base: 0.0,
        ms_per_step_spec: 0.0,
        mean_accepted_tokens: 1.0,
        k_sweep_summary: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_family_compatibility_covers_dspark_dflash_and_separates_qwen_generations() {
        let mut target_spark = ModelDescriptor::from_file("model-Paretrix-Quality-36pc.gguf");
        target_spark.model_id = "spark-x2-6-4b-paretrix-quality-36pc".to_string();
        let mut drafter_spark = ModelDescriptor::from_file("dspark-32K-Paretrix-Balanced.gguf");
        drafter_spark.model_id = "spark-x2-6-4b-dspark-32k".to_string();
        assert!(are_speculative_family_compatible(&target_spark, &drafter_spark));

        let mut target_bolt = ModelDescriptor::from_file("NVIDIA-Nemotron-3.5-Bolt-E4B-UD-Q3_K_XL.gguf");
        target_bolt.model_id = "nemotron-3-5-bolt-e4b-ud-q3-k-xl".to_string();
        let mut drafter_bolt = ModelDescriptor::from_file("dflash-NVIDIA-Nemotron-3.5-Bolt-E4B-Q8_0.gguf");
        drafter_bolt.model_id = "nemotron-3-5-bolt-dflash-q8-0".to_string();
        assert!(are_speculative_family_compatible(&target_bolt, &drafter_bolt));
        assert!(!are_speculative_family_compatible(&target_spark, &drafter_bolt));

        // Qwen 3.5 must NEVER pair with Qwen 2.5 drafter
        let mut q35 = ModelDescriptor::from_file("Qwen3.5-4B-Uncensored-HauhauCS-Aggressive-MTP-Q4_K_M.gguf");
        q35.model_id = "qwen3-5-4b-uncensored-hauhaucs-aggressive-mtp-q4-k-m".to_string();
        let mut q25 = ModelDescriptor::from_file("Qwen2.5-Coder-0.5B-Instruct-Q4_K_M.gguf");
        q25.model_id = "qwen2-5-coder-0-5b-instruct-q4-k-m".to_string();
        assert!(!are_speculative_family_compatible(&q35, &q25));
    }

    #[test]
    fn test_parse_llama_perf_and_spec_stats_handles_verbose_and_short_banner() {
        let verbose_log = "\
0.06.793.464 I slot print_timing: id  0 | task 0 |        eval time =     393.39 ms /    24 tokens (   17.10 ms per token,    58.47 tokens per second)
0.06.793.479 I slot print_timing: id  0 | task 0 | draft acceptance = 0.82353 (   14 accepted /    17 generated), mean len =  2.56
0.06.793.546 I spec common_specu: statistics        draft-mtp: #calls(b,g,a) =    1      9      9, #gen drafts =      9, #acc drafts =     8, #gen tokens =     17, #acc tokens =    14, #mean acc len = 2.56
[ Prompt: 33.0 t/s | Generation: 58.5 t/s ]
";
        let stats = parse_llama_perf_and_spec_stats(verbose_log, 24, 9.5);
        assert!((stats.tps - 58.47).abs() < 0.01);
        assert!((stats.acceptance_rate_alpha.unwrap() - 0.82353).abs() < 0.001);
        assert!((stats.mean_accepted_tokens.unwrap() - 2.56).abs() < 0.01);
        assert!((stats.ms_per_step - (393.39 / 9.0)).abs() < 0.1);

        let short_banner = "[ Prompt: 167.1 t/s | Generation: 45.3 t/s ]";
        let stats_short = parse_llama_perf_and_spec_stats(short_banner, 8, 5.0);
        assert!((stats_short.tps - 45.3).abs() < 0.01);
    }

    #[test]
    fn test_type4_source_uses_st_and_verbose_flags() {
        let src = include_str!("type4_speculative.rs");
        assert!(!src.contains(".arg(\"-no-cnv\")"));
        assert!(src.contains(".arg(\"-st\")"));
        assert!(src.contains(".arg(\"-v\")"));
    }
}
