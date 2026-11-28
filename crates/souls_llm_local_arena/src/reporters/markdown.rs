//! Markdown dossier exporter for arena benchmark runs.

use std::path::Path;
use crate::domain::result::{CognitiveEvalResult, HardwareProfileResult};
use crate::error::ArenaError;

/// Generates a comprehensive markdown report dossier from benchmark results.
pub fn export_markdown_dossier<P: AsRef<Path>>(
    destination: P,
    hardware_results: &[HardwareProfileResult],
    cognitive_results: &[CognitiveEvalResult],
) -> Result<(), ArenaError> {
    let p = destination.as_ref();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut md = String::new();
    let now = chrono_free_now();

    let host_cpu = souls_inference_runtime::nvml::query_host_cpu_name();

    md.push_str("# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local\n\n");
    md.push_str(&format!("> **Data de Geração:** {}  \n", now));
    md.push_str(&format!("> **Hardware Host:** {} (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  \n", host_cpu));
    md.push_str("> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)\n\n");

    if !hardware_results.is_empty() {
        md.push_str("## ⚡ Type 1: Hardware Profile (Desempenho Físico e Latência)\n\n");
        md.push_str("| Model ID | Tier | Engine | TTFT (ms) | TPOT (ms) | TPS (Med) | Peak VRAM (MB) | CLI RAM (MB) | Reps | Teto (%) | Status |\n");
        md.push_str("|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|\n");
        for r in hardware_results {
            let ceil_pct = r
                .ceiling_pct
                .map(|p| format!("{:.1}%", p))
                .unwrap_or_else(|| "-".to_string());
            md.push_str(&format!(
                "| `{}` | {} | `{}` | {:.1} | {:.1} | **{:.1}** | {:.1} | {:.1} | {} | {} | `{}` |\n",
                r.model_id,
                r.tier,
                r.engine,
                r.ttft_ms,
                r.tpot_ms,
                r.tps,
                r.peak_vram_mb,
                r.ram_mb,
                r.samples_count.max(1),
                ceil_pct,
                r.status
            ));
        }
        md.push_str("\n");
    }

    if !cognitive_results.is_empty() {
        md.push_str("## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)\n\n");
        md.push_str("| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |\n");
        md.push_str("|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|\n");
        for r in cognitive_results {
            let ast_str = if r.ast_valid { "✅ Sim" } else { "❌ Não" };
            md.push_str(&format!(
                "| `{}` | {} | {:.1}% | {} | {} | {:.3} | {:.2} | `{}` |\n",
                r.model_id, r.track, r.accuracy_pct, ast_str, r.think_tokens_avg, r.cot_efficiency_ratio, r.e3_score, r.status
            ));
        }
        md.push_str("\n");
    }

    md.push_str("---\n*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*\n");

    std::fs::write(p, md)?;
    Ok(())
}

fn chrono_free_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("Unix Epoch {}", now)
}
