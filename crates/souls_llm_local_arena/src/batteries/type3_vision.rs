//! Type 3: MultimodalVision benchmark battery implementation.

use crate::domain::engine::ArenaInferEngine;
use crate::domain::model::ModelDescriptor;
use crate::domain::result::MultimodalVisionResult;
use crate::error::ArenaError;

/// Type 3 verifica APENAS o pareamento do sidecar `mmproj` (metadados do arquivo).
/// NAO executa inferencia de visao: `multimodal_ttft_ms` permanece 0.0 (nao medido)
/// e `status` declara explicitamente a ausencia de inferencia. Nao fabricar TTFT.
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
        });
    }

    let mmproj = descriptor.mmproj_path.as_ref().unwrap();
    let sidecar_name = mmproj.file_name().and_then(|f| f.to_str()).unwrap_or("mmproj");

    // Inspecao de metadados do sidecar (sem carregar tensores, sem inferencia).
    let proj_start = std::time::Instant::now();
    let _ = mmproj.metadata()?;
    let projection_latency_ms = proj_start.elapsed().as_secs_f64() * 1000.0;

    Ok(MultimodalVisionResult {
        model_id: descriptor.model_id.clone(),
        sidecar_path: sidecar_name.to_string(),
        projection_latency_ms,
        // NAO fabricar TTFT: nenhuma inferencia de visao foi executada.
        multimodal_ttft_ms: 0.0,
        status: "SIDECAR_PAIRED_NO_INFERENCE".to_string(),
    })
}
