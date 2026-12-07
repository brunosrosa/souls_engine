//! Type 3: MultimodalVision — pareamento do sidecar `mmproj` + VQA real.
//!
//! Sem sidecar: `SKIPPED_NO_SIDECAR_NO_INFERENCE` (nenhuma inferencia).
//! Com sidecar: executa `llama-mtmd-cli` sobre um fixture de cor solida e verifica o acerto.
//! `multimodal_ttft_ms` permanece 0.0 — nao e TTFT por token e nao deve ser fabricado.
//! A latencia real da inferencia vai em `vqa_latency_ms`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::domain::engine::ArenaInferEngine;
use crate::domain::model::ModelDescriptor;
use crate::domain::result::MultimodalVisionResult;
use crate::error::ArenaError;

const VQA_PROMPT: &str = "Qual e a cor predominante desta imagem? Responda com uma unica palavra: vermelho, verde ou azul.";
const VQA_EXPECTED: &str = "vermelho";
const VQA_TIMEOUT: Duration = Duration::from_secs(120);

fn resolve_mtmd_cli() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SOULS_MTMD_CLI") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    let mut roots = Vec::new();
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(l).join("hermes").join("tools"));
    }
    for root in roots {
        if let Ok(rd) = std::fs::read_dir(root) {
            let mut dirs: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().to_lowercase().starts_with("llamacpp"))
                        .unwrap_or(false)
                })
                .collect();
            dirs.sort();
            dirs.reverse();
            for d in dirs {
                let p = d.join("llama-mtmd-cli.exe");
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn vqa_fixture() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("SOULS_VQA_IMAGE") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    let p = souls_core::paths::data_dir()
        .join("fixtures")
        .join("vqa_red.png");
    if p.exists() {
        Some(p)
    } else {
        None
    }
}

/// Executa uma inferencia VQA real e devolve (latencia_total_ms, texto_da_resposta).
fn run_vqa(model: &Path, mmproj: &Path, image: &Path) -> Result<(f64, String), ArenaError> {
    let bin = resolve_mtmd_cli().ok_or_else(|| {
        ArenaError::UnsupportedEngine("llama-mtmd-cli.exe nao localizado".to_string())
    })?;
    let mut child = Command::new(bin)
        .arg("-m")
        .arg(model)
        .arg("--mmproj")
        .arg(mmproj)
        .arg("--image")
        .arg(image)
        .arg("-p")
        .arg(VQA_PROMPT)
        .arg("-n")
        .arg("24")
        .arg("-ngl")
        .arg("99")
        .arg("--temp")
        .arg("0")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| ArenaError::UnsupportedEngine(format!("falha ao iniciar mtmd-cli: {e}")))?;

    // Drain stdout concurrently on a dedicated thread to prevent Windows 4 KB pipe buffer deadlocks.
    let stdout_handle = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = out.read_to_string(&mut s);
            s
        })
    });

    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if t0.elapsed() > VQA_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(h) = stdout_handle {
                        let _ = h.join();
                    }
                    return Err(ArenaError::Timeout("VQA excedeu 120 s".to_string()));
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stdout_handle {
                    let _ = h.join();
                }
                return Err(ArenaError::UnsupportedEngine(format!("try_wait: {e}")));
            }
        }
    }
    let latency = t0.elapsed().as_secs_f64() * 1000.0;
    let buf = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    Ok((latency, buf))
}

pub async fn run_multimodal_vision(
    descriptor: &ModelDescriptor,
    _engine: &dyn ArenaInferEngine,
) -> Result<MultimodalVisionResult, ArenaError> {
    if !descriptor.has_mmproj || descriptor.mmproj_path.is_none() {
        return Ok(MultimodalVisionResult {
            model_id: descriptor.model_id.clone(),
            sidecar_path: "NONE (Not a Multimodal VLM)".to_string(),
            projection_latency_ms: 0.0,
            multimodal_ttft_ms: 0.0,
            status: "SKIPPED_NO_SIDECAR_NO_INFERENCE".to_string(),
            vqa_latency_ms: 0.0,
            vqa_response: String::new(),
        });
    }

    let mmproj = descriptor.mmproj_path.as_ref().unwrap();
    let sidecar_name = mmproj
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("mmproj");

    let proj_start = Instant::now();
    let _ = mmproj.metadata()?;
    let projection_latency_ms = proj_start.elapsed().as_secs_f64() * 1000.0;

    let Some(image) = vqa_fixture() else {
        return Ok(MultimodalVisionResult {
            model_id: descriptor.model_id.clone(),
            sidecar_path: sidecar_name.to_string(),
            projection_latency_ms,
            multimodal_ttft_ms: 0.0,
            status: "SIDECAR_PAIRED_NO_INFERENCE".to_string(),
            vqa_latency_ms: 0.0,
            vqa_response: String::new(),
        });
    };

    let (vqa_latency_ms, vqa_response) = match run_vqa(&descriptor.file_path, mmproj, &image) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("    [!] VQA probe falhou: {} | bin={:?}", e, resolve_mtmd_cli());
            return Ok(MultimodalVisionResult {
                model_id: descriptor.model_id.clone(),
                sidecar_path: sidecar_name.to_string(),
                projection_latency_ms,
                multimodal_ttft_ms: 0.0,
                status: "VQA_FAILED".to_string(),
                vqa_latency_ms: 0.0,
                vqa_response: format!("{e}"),
            });
        }
    };

    let acertou = vqa_response.to_lowercase().contains(VQA_EXPECTED);
    eprintln!(
        "    [i] VQA: {} | {:.0} ms | resp={:?}",
        if acertou { "QUALIFIED" } else { "FAILED" },
        vqa_latency_ms,
        vqa_response.chars().take(200).collect::<String>()
    );
    Ok(MultimodalVisionResult {
        model_id: descriptor.model_id.clone(),
        sidecar_path: sidecar_name.to_string(),
        projection_latency_ms,
        multimodal_ttft_ms: 0.0,
        status: if acertou { "VQA_QUALIFIED" } else { "VQA_FAILED" }.to_string(),
        vqa_latency_ms,
        vqa_response: vqa_response.chars().take(300).collect(),
    })
}
