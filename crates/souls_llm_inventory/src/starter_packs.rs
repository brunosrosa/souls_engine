//! Curated Hardware-Adaptive Starter Packs (`v0.9.7` / `ADR-038`).
//!
//! Recommends an all-permissive (Apache-2.0 / MIT) initial bundle tailored to the
//! host `HardwareTier`: Principal PT-BR LLM + CPU Mini-Worker + PT-BR Embedding
//! Encoder + Optional Voice STT, displaying exact size, license, and disk fit.

use souls_protocol::{
    HardwareTier, StarterPackComponentDto, StarterPackDto, StarterPackRole,
};

use crate::catalog::LocalModelMeta;
use crate::profiler::HardwareDiagnosticV2;

fn is_installed_match(installed_models: &[LocalModelMeta], file_name: &str, stem_hint: &str) -> bool {
    let target_lower = file_name.to_ascii_lowercase();
    let stem_lower = stem_hint.to_ascii_lowercase();
    installed_models.iter().any(|m| {
        let f = m.file_name.to_ascii_lowercase();
        let p = m.absolute_path.to_string_lossy().to_ascii_lowercase();
        f == target_lower || f.contains(&stem_lower) || p.contains(&stem_lower)
    })
}

/// Builds a curated Starter Pack for `tier` (or the host's detected `HardwareTier`).
#[must_use]
pub fn build_starter_pack(
    diag: &HardwareDiagnosticV2,
    installed_models: &[LocalModelMeta],
    tier_override: Option<HardwareTier>,
) -> StarterPackDto {
    let tier = tier_override.unwrap_or(diag.hardware_tier);
    let tier_label_ptbr = match tier {
        HardwareTier::CpuOnly => {
            if diag.tier_policy.meets_minimum_spec {
                "Modo Processador (CPU 16 GB+)".to_string()
            } else {
                "Modo Ultraleve (CPU < 16 GB)".to_string()
            }
        }
        HardwareTier::IntegratedGpu => "GPU Integrada / Memória Compartilhada (Vulkan)".to_string(),
        HardwareTier::DedicatedEntry => "GPU Dedicada de Entrada (4–6 GB)".to_string(),
        HardwareTier::DedicatedMid => "GPU Dedicada Intermediária (8–12 GB)".to_string(),
        HardwareTier::DedicatedHigh => "GPU Dedicada Topo de Linha (16 GB+)".to_string(),
    };

    let primary = match tier {
        HardwareTier::CpuOnly if !diag.tier_policy.meets_minimum_spec => StarterPackComponentDto {
            role: StarterPackRole::PrimaryLlm,
            title_ptbr: "Assistente PT-BR Ultraleve (Qwen 3 1.7B)".to_string(),
            description_ptbr: "Modelo compacto para rodar bem mesmo abaixo de 16 GB de RAM sem travar seu computador.".to_string(),
            repo_id: "Qwen/Qwen3-1.7B-GGUF".to_string(),
            file_name: "Qwen3-1.7B-Q4_K_M.gguf".to_string(),
            quant_tag: "Q4_K_M".to_string(),
            size_mb: 1_150,
            license_spdx: "Apache-2.0".to_string(),
            download_url: "https://huggingface.co/Qwen/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf".to_string(),
            expected_sha256: None,
            is_installed: is_installed_match(installed_models, "Qwen3-1.7B-Q4_K_M.gguf", "qwen3-1.7b"),
            optional: false,
        },
        HardwareTier::CpuOnly => StarterPackComponentDto {
            role: StarterPackRole::PrimaryLlm,
            title_ptbr: "Assistente PT-BR Equilibrado (Qwen 2.5 3B)".to_string(),
            description_ptbr: "Ótima fluência em português e respostas rápidas rodando 100% no processador.".to_string(),
            repo_id: "Qwen/Qwen2.5-3B-Instruct-GGUF".to_string(),
            file_name: "qwen2.5-3b-instruct-q4_k_m.gguf".to_string(),
            quant_tag: "Q4_K_M".to_string(),
            size_mb: 1_950,
            license_spdx: "Apache-2.0".to_string(),
            download_url: "https://huggingface.co/Qwen/Qwen2.5-3B-Instruct-GGUF/resolve/main/qwen2.5-3b-instruct-q4_k_m.gguf".to_string(),
            expected_sha256: None,
            is_installed: is_installed_match(installed_models, "qwen2.5-3b-instruct-q4_k_m.gguf", "qwen2.5-3b"),
            optional: false,
        },
        HardwareTier::IntegratedGpu | HardwareTier::DedicatedEntry => StarterPackComponentDto {
            role: StarterPackRole::PrimaryLlm,
            title_ptbr: "Assistente PT-BR Principal (Qwen 3 4B)".to_string(),
            description_ptbr: "Ponto doce de qualidade em português, raciocínio e uso de ferramentas para GPUs de 4–6 GB ou iGPU Vulkan.".to_string(),
            repo_id: "Qwen/Qwen3-4B-GGUF".to_string(),
            file_name: "Qwen3-4B-Q4_K_M.gguf".to_string(),
            quant_tag: "Q4_K_M".to_string(),
            size_mb: 2_500,
            license_spdx: "Apache-2.0".to_string(),
            download_url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf".to_string(),
            expected_sha256: None,
            is_installed: is_installed_match(installed_models, "Qwen3-4B-Q4_K_M.gguf", "qwen3-4b"),
            optional: false,
        },
        HardwareTier::DedicatedMid => StarterPackComponentDto {
            role: StarterPackRole::PrimaryLlm,
            title_ptbr: "Assistente PT-BR Avançado (Qwen 3 8B)".to_string(),
            description_ptbr: "Alta capacidade de síntese, código e análise para placas dedicadas de 8–12 GB.".to_string(),
            repo_id: "Qwen/Qwen3-8B-GGUF".to_string(),
            file_name: "Qwen3-8B-Q4_K_M.gguf".to_string(),
            quant_tag: "Q4_K_M".to_string(),
            size_mb: 4_920,
            license_spdx: "Apache-2.0".to_string(),
            download_url: "https://huggingface.co/Qwen/Qwen3-8B-GGUF/resolve/main/Qwen3-8B-Q4_K_M.gguf".to_string(),
            expected_sha256: None,
            is_installed: is_installed_match(installed_models, "Qwen3-8B-Q4_K_M.gguf", "qwen3-8b"),
            optional: false,
        },
        HardwareTier::DedicatedHigh => StarterPackComponentDto {
            role: StarterPackRole::PrimaryLlm,
            title_ptbr: "Assistente PT-BR Estúdio (Qwen 3 14B)".to_string(),
            description_ptbr: "Raciocínio profundo local em português aproveitando GPUs de 16 GB+ sem depender da nuvem.".to_string(),
            repo_id: "Qwen/Qwen3-14B-GGUF".to_string(),
            file_name: "Qwen3-14B-Q4_K_M.gguf".to_string(),
            quant_tag: "Q4_K_M".to_string(),
            size_mb: 9_000,
            license_spdx: "Apache-2.0".to_string(),
            download_url: "https://huggingface.co/Qwen/Qwen3-14B-GGUF/resolve/main/Qwen3-14B-Q4_K_M.gguf".to_string(),
            expected_sha256: None,
            is_installed: is_installed_match(installed_models, "Qwen3-14B-Q4_K_M.gguf", "qwen3-14b"),
            optional: false,
        },
    };

    let mini_worker = StarterPackComponentDto {
        role: StarterPackRole::MiniWorkerCpu,
        title_ptbr: "Mini-Ajudante Silencioso (CPU)".to_string(),
        description_ptbr: "Executa triagem rápida e resumos em segundo plano na CPU sem ocupar sua placa de vídeo.".to_string(),
        repo_id: "Qwen/Qwen2.5-0.5B-Instruct-GGUF".to_string(),
        file_name: "qwen2.5-0.5b-instruct-q4_k_m.gguf".to_string(),
        quant_tag: "Q4_K_M".to_string(),
        size_mb: 398,
        license_spdx: "Apache-2.0".to_string(),
        download_url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf".to_string(),
        expected_sha256: None,
        is_installed: is_installed_match(installed_models, "qwen2.5-0.5b-instruct-q4_k_m.gguf", "0.5b"),
        optional: false,
    };

    let embedding = StarterPackComponentDto {
        role: StarterPackRole::EmbeddingPtBr,
        title_ptbr: "Busca Semântica PT-BR (Qwen3-Embedding 0.6B)".to_string(),
        description_ptbr: "Permite pesquisar suas notas e memórias por significado em português com 0 MB de VRAM.".to_string(),
        repo_id: "Qwen/Qwen3-Embedding-0.6B-GGUF".to_string(),
        file_name: "Qwen3-Embedding-0.6B-Q8_0.gguf".to_string(),
        quant_tag: "Q8_0".to_string(),
        size_mb: 639,
        license_spdx: "Apache-2.0".to_string(),
        download_url: "https://huggingface.co/Qwen/Qwen3-Embedding-0.6B-GGUF/resolve/main/Qwen3-Embedding-0.6B-Q8_0.gguf".to_string(),
        expected_sha256: None,
        is_installed: is_installed_match(installed_models, "Qwen3-Embedding-0.6B-Q8_0.gguf", "qwen3-embedding"),
        optional: false,
    };

    let voice = StarterPackComponentDto {
        role: StarterPackRole::VoiceOptional,
        title_ptbr: "Transcrição de Voz Offline (Opcional)".to_string(),
        description_ptbr: "Permite ditar em português direto na CPU usando faster-whisper-base.".to_string(),
        repo_id: "Systran/faster-whisper-base".to_string(),
        file_name: "model.bin".to_string(),
        quant_tag: "INT8".to_string(),
        size_mb: 141,
        license_spdx: "MIT".to_string(),
        download_url: "https://huggingface.co/Systran/faster-whisper-base/resolve/main/model.bin".to_string(),
        expected_sha256: None,
        is_installed: false,
        optional: true,
    };

    let components = vec![primary, mini_worker, embedding, voice];
    let total_required_mb: u64 = components
        .iter()
        .filter(|c| !c.optional && !c.is_installed)
        .map(|c| c.size_mb)
        .sum();
    let total_with_optional_mb: u64 = components
        .iter()
        .filter(|c| !c.is_installed)
        .map(|c| c.size_mb)
        .sum();
    let disk_free_mb = diag.disk.free_bytes / (1024 * 1024);

    StarterPackDto {
        tier,
        tier_label_ptbr,
        meets_minimum_spec: diag.tier_policy.meets_minimum_spec,
        total_required_mb,
        total_with_optional_mb,
        disk_free_mb,
        fits_available_disk: disk_free_mb >= total_required_mb + 2_048,
        components,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiler::probe_hardware_v2;

    #[test]
    fn test_starter_packs_cover_all_five_tiers_with_spdx_licenses() {
        let diag = probe_hardware_v2();
        for tier in [
            HardwareTier::CpuOnly,
            HardwareTier::IntegratedGpu,
            HardwareTier::DedicatedEntry,
            HardwareTier::DedicatedMid,
            HardwareTier::DedicatedHigh,
        ] {
            let pack = build_starter_pack(&diag, &[], Some(tier));
            assert_eq!(pack.tier, tier);
            assert_eq!(pack.components.len(), 4);
            for comp in &pack.components {
                assert!(
                    comp.license_spdx == "Apache-2.0" || comp.license_spdx == "MIT",
                    "starter pack must stay permissive SPDX, got {}",
                    comp.license_spdx
                );
                assert!(!comp.download_url.is_empty());
            }
            let embed = pack
                .components
                .iter()
                .find(|c| c.role == StarterPackRole::EmbeddingPtBr)
                .unwrap();
            assert_eq!(embed.file_name, "Qwen3-Embedding-0.6B-Q8_0.gguf");
        }
    }
}
