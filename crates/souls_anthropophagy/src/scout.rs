//! Stage 2: Fast FinOps Scout Triage generating neutral summary, macro/sub-category, and HITL Gate 1.

use serde_json::Value;
use souls_protocol::{
    AnthropophagyLlmRequest, AnthropophagyStage, CategoryMacro, PipelineStatus, PromptOverridesDto,
    StageModelBindingDto, StageModelSlot,
};

use crate::error::AnthropophagyError;
use crate::ports::{extract_json_object, AnthropophagyLlmPort, StageUsageTotals};
use crate::prompts::scout_prompts;
use crate::radar::normalize_repo_url;
use crate::store::AnthropophagyStore;

const SCOUT_README_CAP_BYTES: usize = 4_000;

/// Output returned by Stage 2 Scout Triage.
#[derive(Debug, Clone, PartialEq)]
pub struct ScoutOutcome {
    pub original_proposal_summary: String,
    pub category_macro: CategoryMacro,
    pub category_sub: String,
    pub relevance_signal: String,
    pub usage: StageUsageTotals,
}

fn truncate_utf8_safe(input: &str, max_bytes: usize) -> &str {
    if input.len() <= max_bytes {
        return input;
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    &input[..end]
}

async fn fetch_raw_readme(owner: &str, repo: &str) -> Option<String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .ok()?;
    for candidate in ["HEAD/README.md", "main/README.md", "master/README.md", "HEAD/readme.md"] {
        let url = format!("https://raw.githubusercontent.com/{owner}/{repo}/{candidate}");
        if let Ok(resp) = client
            .get(&url)
            .header("User-Agent", "souls-engine-anthropophagy/0.9.5")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    if !body.trim().is_empty() {
                        return Some(body.replace("\r\n", "\n"));
                    }
                }
            }
        }
    }
    None
}

/// Runs Stage 2 Scout Triage for `project_name`, transitioning to `TriagedAwaitingHitl`.
pub async fn run_scout_for_repo(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    binding: &StageModelBindingDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
    readme_override: Option<&str>,
) -> Result<ScoutOutcome, AnthropophagyError> {
    let Some((repo_url, intake_note)) = store.get_repo_intake_context(project_name).await? else {
        return Err(AnthropophagyError::NotFound(format!(
            "Repository '{project_name}' not found"
        )));
    };

    let raw_readme = if let Some(ov) = readme_override {
        ov.replace("\r\n", "\n")
    } else {
        let blobs = store.list_blobs(project_name).await?;
        if let Some(b01) = blobs
            .into_iter()
            .find(|b| b.artifact_type == "blob_01_promessa_readme")
        {
            b01.payload_text
        } else {
            let canon = normalize_repo_url(&repo_url)?;
            fetch_raw_readme(&canon.owner, &canon.repo)
                .await
                .unwrap_or_else(|| format!("Repository {project_name} ({repo_url}). No README available."))
        }
    };

    let snippet = truncate_utf8_safe(&raw_readme, SCOUT_README_CAP_BYTES);
    let (system_prompt, user_prompt) =
        scout_prompts(overrides, project_name, intake_note.as_deref(), snippet);

    let req = AnthropophagyLlmRequest {
        slot: StageModelSlot::Scout,
        system_prompt,
        cached_context: None,
        user_prompt,
        json_schema: None,
        json_mode: true,
        binding: binding.clone(),
    };

    let resp = llm.complete(req).await?;
    let mut usage = StageUsageTotals::default();
    usage.add_response(&resp);

    let parsed = extract_json_object(&resp.content)?;
    let summary = parsed
        .get("original_proposal_summary")
        .and_then(|v| v.as_str())
        .unwrap_or("Resumo não fornecido pelo Scout.")
        .trim()
        .to_string();
    let category_macro: CategoryMacro = parsed
        .get("category_macro")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or(CategoryMacro::Unknown);
    let category_sub = parsed
        .get("category_sub")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let relevance_signal = parsed
        .get("relevance_signal")
        .and_then(Value::as_str)
        .unwrap_or("moderate")
        .trim()
        .to_string();

    store
        .upsert_triage_preview(project_name, &summary, category_macro, &category_sub)
        .await?;
    store
        .update_repo_status(
            project_name,
            PipelineStatus::TriagedAwaitingHitl,
            Some(AnthropophagyStage::ScoutTriage),
            None,
            false,
        )
        .await?;

    Ok(ScoutOutcome {
        original_proposal_summary: summary,
        category_macro,
        category_sub,
        relevance_signal,
        usage,
    })
}
