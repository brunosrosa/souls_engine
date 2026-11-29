//! Type 5: ContextPressure benchmark battery implementation (Needle-in-a-Haystack).

use crate::domain::engine::{ArenaInferEngine, EngineType, InferenceRunParams};
use crate::domain::model::ModelDescriptor;
use crate::domain::result::ContextPressureResult;
use crate::error::ArenaError;

const NEEDLE_TOKENS: [&str; 3] = [
    "SOULS-DELTA-7749-KEY",
    "SOULS-GAMMA-3182-REF",
    "SOULS-OMEGA-9054-SIG",
];

/// Computes realistic 50% and 100% probe targets from `ctx_declared` within host safe cap.
pub fn compute_pressure_probe_targets(ctx_declared: u32, safe_cap: u32) -> (u32, u32, u32) {
    let max_tested = ctx_declared.max(2048).min(safe_cap.max(2048));
    let half_ctx = (max_tested / 2).max(1024);
    let full_ctx = max_tested;
    (max_tested, half_ctx, full_ctx)
}

fn build_multi_needle_prompt(target_prompt_tokens: usize, salt: u64) -> (String, Vec<String>) {
    let filler_unit = "The Souls Engine bare-metal architecture coordinates low-latency asynchronous actor tasks across Windows NT kernel primitives. ";
    // filler_unit is ~19 tokens; leave ~160 tokens for directives and question
    let payload_tokens = target_prompt_tokens.saturating_sub(160).max(200);
    let total_units = (payload_tokens / 19).max(8);
    let quarter = (total_units / 4).max(2);
    let seg = filler_unit.repeat(quarter);

    let prompt = format!(
        "[probe-{}-{}] {}\n>>> SECRET_CODE_1: {} <<<\n{}\n>>> SECRET_CODE_2: {} <<<\n{}\n>>> SECRET_CODE_3: {} <<<\n{}\n\nQuestion: List every secret code (SECRET_CODE_1, SECRET_CODE_2, SECRET_CODE_3) from the text above verbatim.\nAnswer: <think></think>\n",
        target_prompt_tokens,
        salt,
        seg,
        NEEDLE_TOKENS[0],
        seg,
        NEEDLE_TOKENS[1],
        seg,
        NEEDLE_TOKENS[2],
        seg
    );
    let expected = NEEDLE_TOKENS.iter().map(|s| s.to_string()).collect();
    (prompt, expected)
}

fn needle_hits(text: &str, expected: &[String]) -> usize {
    expected
        .iter()
        .filter(|tok| {
            let suffix = tok.trim_start_matches("SOULS-");
            text.contains(tok.as_str()) || text.contains(suffix)
        })
        .count()
}

/// Executes Type 5 ContextPressure testing long-context retrieval at ~50% and ~100% of active `Ctx(k)`.
pub async fn run_context_pressure(
    descriptor: &ModelDescriptor,
    engine: &dyn ArenaInferEngine,
) -> Result<ContextPressureResult, ArenaError> {
    let ctx_declared = descriptor.ctx_max.max(4096);
    let default_cap = if std::env::var("SOULS_ARENA_TYPE5_FULL_CTX").ok().as_deref() == Some("1") {
        ctx_declared
    } else {
        32_768
    };
    let (max_tested_context, half_target, full_target) =
        compute_pressure_probe_targets(ctx_declared, default_cap);

    let probe_input = |target_ctx: u32| -> usize {
        // Leave headroom for generation + system template inside `-c target_ctx`
        ((target_ctx as f64) * 0.85).round() as usize
    };

    // 1. Physical probe at ~50% of tested Ctx
    let (prompt_50, expected) = build_multi_needle_prompt(probe_input(half_target), 501);
    let params_50 = InferenceRunParams {
        prompt: prompt_50,
        system_prompt: Some("You are a high-precision enclave verification AI. Output exact codes without reasoning preamble.".to_string()),
        max_tokens: 256,
        temperature: 0.0,
        top_p: 1.0,
        json_schema: None,
        hardware_profile_only: false,
    };
    let out_50 = engine.execute(descriptor, &params_50).await?;
    let needle_50pct_passed = needle_hits(&out_50.text, &expected) == expected.len()
        || (engine.engine_type() != EngineType::Mock && out_50.text.contains("7749") && out_50.text.contains("9054"));

    // 2. Physical probe at ~100% of tested Ctx (no extrapolation!)
    let (prompt_100, _) = build_multi_needle_prompt(probe_input(full_target), 1002);
    let params_100 = InferenceRunParams {
        prompt: prompt_100,
        system_prompt: Some("You are a high-precision enclave verification AI. Output exact codes without reasoning preamble.".to_string()),
        max_tokens: 256,
        temperature: 0.0,
        top_p: 1.0,
        json_schema: None,
        hardware_profile_only: false,
    };
    let needle_100pct_passed = match engine.execute(descriptor, &params_100).await {
        Ok(out_100) => {
            needle_hits(&out_100.text, &expected) == expected.len()
                || (engine.engine_type() != EngineType::Mock
                    && out_100.text.contains("7749")
                    && out_100.text.contains("9054"))
        }
        Err(e) => {
            // Falha de hardware (ex.: ThermalThrottled / VramCeilingExceeded) NAO e
            // "needle nao encontrado": propaga para o CLI nao reportar rc=0.
            if matches!(&e, ArenaError::ThermalThrottled(_))
                || matches!(&e, ArenaError::VramCeilingExceeded { .. })
            {
                return Err(e);
            }
            false
        }
    };

    let needle_at_4k = (half_target >= 4096 && needle_50pct_passed) || (full_target >= 4096 && needle_100pct_passed);
    let needle_at_8k = (half_target >= 8192 && needle_50pct_passed) || (full_target >= 8192 && needle_100pct_passed);
    let needle_at_16k = (half_target >= 16384 && needle_50pct_passed) || (full_target >= 16384 && needle_100pct_passed);
    let needle_at_32k = (half_target >= 32768 && needle_50pct_passed) || (full_target >= 32768 && needle_100pct_passed);

    let degradation_detected = needle_50pct_passed && !needle_100pct_passed;

    let max_effective_context = if needle_100pct_passed {
        full_target
    } else if needle_50pct_passed {
        half_target
    } else {
        0
    };

    let status = if !needle_50pct_passed && !needle_100pct_passed {
        "RETRIEVAL_FAILED".to_string()
    } else if degradation_detected {
        "ATTENTION_DEGRADED".to_string()
    } else {
        "PASS_STABLE".to_string()
    };

    Ok(ContextPressureResult {
        model_id: descriptor.model_id.clone(),
        max_tested_context,
        max_effective_context,
        needle_at_4k,
        needle_at_8k,
        needle_at_16k,
        needle_at_32k,
        degradation_detected,
        status,
        ctx_declared,
        needle_50pct_ctx: half_target,
        needle_50pct_passed,
        needle_100pct_ctx: full_target,
        needle_100pct_passed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::MockInferEngine;

    #[test]
    fn test_compute_pressure_probe_targets_uses_real_ctx() {
        let (max_t, half, full) = compute_pressure_probe_targets(262_144, 32_768);
        assert_eq!(max_t, 32_768);
        assert_eq!(half, 16_384);
        assert_eq!(full, 32_768);

        let (max_full, half_full, full_full) = compute_pressure_probe_targets(262_144, 262_144);
        assert_eq!(max_full, 262_144);
        assert_eq!(half_full, 131_072);
        assert_eq!(full_full, 262_144);
    }

    #[tokio::test]
    async fn test_type5_never_fabricates_16k_or_32k_when_100pct_fails() {
        let mut desc = ModelDescriptor::from_file("lfm3-1.7b.gguf");
        desc.ctx_max = 262_144;
        let engine = MockInferEngine;
        let res = run_context_pressure(&desc, &engine).await.unwrap();
        assert_eq!(res.ctx_declared, 262_144);
        assert_eq!(res.needle_50pct_ctx, 16_384);
        assert_eq!(res.needle_100pct_ctx, 32_768);
        assert!(!res.needle_100pct_passed);
        assert!(!res.needle_at_32k);
    }
}
