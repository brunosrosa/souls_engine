//! Terminal ASCII table formatters for the Arena CLI on Windows.

use crate::domain::model::ModelDescriptor;
use crate::domain::result::{
    CognitiveEvalResult, ContextPressureResult, HardwareProfileResult, MultimodalVisionResult,
    SpeculativeResult,
};

pub fn print_model_list_table(models: &[ModelDescriptor]) {
    if models.is_empty() {
        println!("\n[!] Nenhum modelo local encontrado nos diretórios padrão.");
        return;
    }

    println!("\n==========================================================================================================================================");
    println!("  SOULS ARENA — MODELOS LOCAIS DESCOBERTOS (TOTAL: {})", models.len());
    println!("==========================================================================================================================================");
    println!("  {:<10} | {:<42} | {:<9} | {:<10} | {:>8} | {:>7} | {:<8} | Path",
        "Tier", "Model ID", "Params", "Quant", "Size(MB)", "Ctx(k)", "mmproj"
    );
    println!("  -----------+--------------------------------------------+-----------+------------+----------+---------+----------+-----------------------------");

    for m in models {
        let name = if m.model_id.len() > 42 {
            format!("{}...", &m.model_id[..39])
        } else {
            m.model_id.clone()
        };
        let mmproj_str = if m.has_mmproj { "  SIM   " } else { "   -    " };
        let path_str = if m.file_path.to_string_lossy().len() > 38 {
            format!("...{}", &m.file_path.to_string_lossy()[m.file_path.to_string_lossy().len() - 35..])
        } else {
            m.file_path.to_string_lossy().to_string()
        };

        println!(
            "  {:<10} | {:<42} | {:<9} | {:<10} | {:>8.1} | {:>7} | {:<8} | {}",
            m.tier.as_str(),
            name,
            m.parameters,
            m.quant,
            m.size_mb,
            m.ctx_max / 1024,
            mmproj_str,
            path_str
        );
    }
    println!("==========================================================================================================================================\n");
}

pub fn print_hardware_profile_table(results: &[HardwareProfileResult]) {
    if results.is_empty() {
        return;
    }

    println!("\n=========================================================================================================================================================================");
    println!("  SOULS ARENA — TYPE 1: HARDWARE PROFILE (MEDIAN PHYSICAL SPEEDS, VRAM & % DO TETO)");
    println!("=========================================================================================================================================================================");
    println!("  {:<10} | {:<36} | {:<11} | {:>8} | {:>8} | {:>8} | {:>9} | {:>9} | {:>6} | {:>7} | {:<10}",
        "Tier", "Model ID", "Engine", "TTFT(ms)", "TPOT(ms)", "TPS(med)", "VRAM(MB)", "CliRAM(MB)", "Reps", "Teto(%)", "Status"
    );
    println!("  -----------+--------------------------------------+-------------+----------+----------+----------+-----------+-----------+--------+---------+-----------");

    for r in results {
        let name = if r.model_id.len() > 36 {
            format!("{}...", &r.model_id[..33])
        } else {
            r.model_id.clone()
        };
        let ceil_str = r
            .ceiling_pct
            .map(|p| format!("{:.1}%", p))
            .unwrap_or_else(|| "-".to_string());

        println!(
            "  {:<10} | {:<36} | {:<11} | {:>8.1} | {:>8.1} | {:>8.1} | {:>9.1} | {:>9.1} | {:>6} | {:>7} | {:<10}",
            r.tier,
            name,
            r.engine,
            r.ttft_ms,
            r.tpot_ms,
            r.tps,
            r.peak_vram_mb,
            r.ram_mb,
            r.samples_count.max(1),
            ceil_str,
            r.status
        );
    }
    println!("=========================================================================================================================================================================\n");
}

pub fn print_cognitive_eval_table(results: &[CognitiveEvalResult]) {
    if results.is_empty() {
        return;
    }

    println!("\n==========================================================================================================================================");
    println!("  SOULS ARENA — TYPE 2: COGNITIVE EVALUATION (RUST AST, JSON SCHEMA & CoT EFFICIENCY)");
    println!("==========================================================================================================================================");
    println!("  {:<38} | {:<22} | {:>8} | {:^9} | {:>9} | {:>10} | {:>8} | {:<12}",
        "Model ID", "Track", "Acc(%)", "AST Valid", "ThinkTok", "CoT Ratio", "E³ Score", "Status"
    );
    println!("  ---------------------------------------+------------------------+----------+-----------+-----------+------------+----------+-------------");

    for r in results {
        let name = if r.model_id.len() > 38 {
            format!("{}...", &r.model_id[..35])
        } else {
            r.model_id.clone()
        };
        let ast_mark = if r.ast_valid { "   SIM   " } else { "   NÃO   " };

        println!(
            "  {:<38} | {:<22} | {:>7.1}% | {} | {:>9} | {:>10.3} | {:>8.2} | {:<12}",
            name,
            r.track,
            r.accuracy_pct,
            ast_mark,
            r.think_tokens_avg,
            r.cot_efficiency_ratio,
            r.e3_score,
            r.status
        );
    }
    println!("==========================================================================================================================================\n");
}

pub fn print_vision_table(results: &[MultimodalVisionResult]) {
    if results.is_empty() {
        return;
    }
    println!("\n=========================================================================================================");
    println!("  SOULS ARENA — TYPE 3: MULTIMODAL VISION (mmproj PAIRING + VQA REAL)");
    println!("=========================================================================================================");
    for r in results {
        // Exibe a latencia da INFERENCIA VQA, nao a inspecao de metadados do sidecar
        // (projection_latency_ms ~0.x ms nao representa custo de visao).
        println!("  Model: {:<35} | Sidecar: {:<25} | VQA: {:>8.0}ms | Status: {}",
            r.model_id, r.sidecar_path, r.vqa_latency_ms, r.status
        );
    }
    println!("=========================================================================================================\n");
}

pub fn print_speculative_table(results: &[SpeculativeResult]) {
    if results.is_empty() {
        return;
    }
    println!("\n=========================================================================================================================================");
    println!("  SOULS ARENA — TYPE 4: SPECULATIVE DRAFT (ALPHA, MS/STEP & K-SWEEP)");
    println!("=========================================================================================================================================");
    for r in results {
        let k_lbl = r.best_draft_k.map(|k| format!("k={k}")).unwrap_or_else(|| "k=-".to_string());
        println!(
            "  Target: {:<32} | Drafter: {:<24} | {} | Base: {:>5.1} | Spec: {:>5.1} | Step: {:>5.1}/{:>5.1}ms | Alpha: {:>5.1}% | Speedup: {:>4.2}x | {}",
            r.model_id,
            r.drafter_id,
            k_lbl,
            r.base_tps,
            r.speculative_tps,
            r.ms_per_step_base,
            r.ms_per_step_spec,
            r.acceptance_rate_alpha * 100.0,
            r.speedup_ratio,
            r.verdict
        );
        if !r.k_sweep_summary.is_empty() {
            println!("    Sweep: {}", r.k_sweep_summary);
        }
    }
    println!("=========================================================================================================================================\n");
}

pub fn print_pressure_table(results: &[ContextPressureResult]) {
    if results.is_empty() {
        return;
    }
    println!("\n=========================================================================================================================================");
    println!("  SOULS ARENA — TYPE 5: CONTEXT PRESSURE (NEEDLE-IN-A-HAYSTACK 50%/100%)");
    println!("=========================================================================================================================================");
    for r in results {
        println!(
            "  Model: {:<34} | Decl: {:>4}k | Tested: {:>4}k | 50%({}k): {} | 100%({}k): {} | Eff: {:>4}k | Status: {}",
            r.model_id,
            r.ctx_declared / 1024,
            r.max_tested_context / 1024,
            r.needle_50pct_ctx / 1024,
            if r.needle_50pct_passed { "PASS" } else { "FAIL" },
            r.needle_100pct_ctx / 1024,
            if r.needle_100pct_passed { "PASS" } else { "FAIL" },
            r.max_effective_context / 1024,
            r.status
        );
    }
    println!("=========================================================================================================================================\n");
}
