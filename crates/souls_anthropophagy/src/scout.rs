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

use std::sync::OnceLock;

fn shared_scout_http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .unwrap_or_default()
    })
}

async fn fetch_raw_readme(owner: &str, repo: &str) -> Option<String> {
    let client = shared_scout_http();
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

    let mut usage = StageUsageTotals::default();
    let mut parsed_opt = None;
    let mut last_err = None;
    for attempt in 1..=2 {
        let prompt = if attempt == 1 {
            user_prompt.clone()
        } else {
            format!(
                "{user_prompt}\n\nIMPORTANT: Return ONLY a valid JSON object matching the schema."
            )
        };
        let req = AnthropophagyLlmRequest {
            slot: StageModelSlot::Scout,
            system_prompt: system_prompt.clone(),
            cached_context: None,
            user_prompt: prompt,
            json_schema: None,
            json_mode: true,
            binding: binding.clone(),
        };
        let resp = llm.complete(req).await?;
        usage.add_response(&resp);
        match extract_json_object(&resp.content) {
            Ok(val) => {
                parsed_opt = Some(val);
                break;
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    let parsed = match parsed_opt {
        Some(v) => v,
        None => {
            return Err(last_err.unwrap_or_else(|| {
                AnthropophagyError::Llm("Scout failed to produce valid JSON".to_string())
            }));
        }
    };

    let summary = parsed
        .get("original_proposal_summary")
        .and_then(|v| v.as_str())
        .unwrap_or("Resumo não fornecido pelo Scout.")
        .trim()
        .to_string();
    let category_macro: CategoryMacro = parse_category_macro_lossy(parsed.get("category_macro"));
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

fn parse_category_macro_lossy(val: Option<&Value>) -> CategoryMacro {
    let Some(v) = val else {
        return CategoryMacro::Unknown;
    };
    if let Ok(parsed) = serde_json::from_value::<CategoryMacro>(v.clone()) {
        return parsed;
    }
    if let Some(raw) = v.as_str() {
        let mut snake = String::with_capacity(raw.len() + 4);
        for (idx, ch) in raw.trim().chars().enumerate() {
            if ch.is_ascii_uppercase() {
                if idx > 0 && !snake.ends_with('_') {
                    snake.push('_');
                }
                snake.push(ch.to_ascii_lowercase());
            } else if matches!(ch, ' ' | '-' | '/' | '.') {
                if !snake.ends_with('_') {
                    snake.push('_');
                }
            } else {
                snake.push(ch.to_ascii_lowercase());
            }
        }
        if let Ok(parsed) = serde_json::from_value::<CategoryMacro>(Value::String(snake)) {
            return parsed;
        }
    }
    CategoryMacro::Unknown
}
