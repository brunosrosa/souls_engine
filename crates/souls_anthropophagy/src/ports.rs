//! Hexagonal ports for LLM inference and real-time SSE event emission,
//! plus resilient JSON extraction with deterministic stack healing.

use async_trait::async_trait;
use serde_json::Value;
use souls_protocol::{AnthropophagyLlmRequest, AnthropophagyLlmResponse, AnthropophagySseEvent};

use crate::error::AnthropophagyError;

/// Hexagonal port decoupling `souls_anthropophagy` from concrete Cloud/Local/CLI inference engines.
#[async_trait]
pub trait AnthropophagyLlmPort: Send + Sync {
    async fn complete(
        &self,
        req: AnthropophagyLlmRequest,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError>;
}

/// Real-time event sink bridged to Axum SSE in `souls_server`.
pub trait AnthropophagyEventSink: Send + Sync {
    fn emit(&self, event: AnthropophagySseEvent);
}

/// Default silent sink used in headless unit tests or background calls without listeners.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopEventSink;

impl AnthropophagyEventSink for NoopEventSink {
    fn emit(&self, _event: AnthropophagySseEvent) {}
}

/// Accumulated token and FinOps cost counters across one or more LLM calls.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StageUsageTotals {
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
}

impl StageUsageTotals {
    /// Accumulates telemetry from a single `AnthropophagyLlmResponse`.
    pub fn add_response(&mut self, resp: &AnthropophagyLlmResponse) {
        self.input_tokens = self.input_tokens.saturating_add(resp.input_tokens);
        self.cached_input_tokens = self
            .cached_input_tokens
            .saturating_add(resp.cached_input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(resp.output_tokens);
        self.cost_usd += resp.cost_usd.max(0.0);
    }

    /// Merges totals from another sub-stage.
    pub fn merge(&mut self, other: StageUsageTotals) {
        self.input_tokens = self.input_tokens.saturating_add(other.input_tokens);
        self.cached_input_tokens = self
            .cached_input_tokens
            .saturating_add(other.cached_input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(other.output_tokens);
        self.cost_usd += other.cost_usd.max(0.0);
    }
}

/// Extracts and parses a JSON object from raw LLM output, stripping markdown fences
/// and deterministically healing truncated braces/brackets/strings when possible.
pub fn extract_json_object(raw: &str) -> Result<Value, AnthropophagyError> {
    let cleaned = strip_markdown_fences(raw.trim());
    if cleaned.is_empty() {
        return Err(AnthropophagyError::Llm(
            "Empty LLM response where JSON object was expected".to_string(),
        ));
    }

    if let Ok(val @ Value::Object(_)) = serde_json::from_str::<Value>(&cleaned) {
        return Ok(val);
    }

    let mut search_from = 0usize;
    let mut first_slice: Option<&str> = None;
    while let Some(rel) = cleaned[search_from..].find('{') {
        let start = search_from + rel;
        let slice = &cleaned[start..];
        if first_slice.is_none() {
            first_slice = Some(slice);
        }

        if let Ok(val @ Value::Object(_)) = serde_json::from_str::<Value>(slice) {
            return Ok(val);
        }

        if let Some(end) = slice.rfind('}') {
            let candidate = &slice[..=end];
            if let Ok(val @ Value::Object(_)) = serde_json::from_str::<Value>(candidate) {
                return Ok(val);
            }
        }
        search_from = start + 1;
    }

    let Some(slice) = first_slice else {
        return Err(AnthropophagyError::Llm(format!(
            "No JSON object start '{{' found in LLM output: {}",
            preview_err(&cleaned)
        )));
    };

    // Deterministic stack healing for truncated JSON outputs
    let healed = heal_truncated_json_object(slice);
    match serde_json::from_str::<Value>(&healed) {
        Ok(val @ Value::Object(_)) => Ok(val),
        Ok(_) => Err(AnthropophagyError::Llm(
            "Parsed JSON value is not a JSON object".to_string(),
        )),
        Err(e) => Err(AnthropophagyError::Llm(format!(
            "Invalid JSON object after healing ({e}): {}",
            preview_err(slice)
        ))),
    }
}

fn strip_markdown_fences(input: &str) -> String {
    let trimmed = input.trim();
    if let Some(after_open) = trimmed.strip_prefix("```") {
        let body = if let Some((_, rest)) = after_open.split_once('\n') {
            rest
        } else {
            after_open
        };
        let body_trimmed = body.trim_end();
        if let Some(without_tail) = body_trimmed.strip_suffix("```") {
            return without_tail.trim().to_string();
        }
        if let Some(idx) = body_trimmed.rfind("\n```") {
            let after_fence = body_trimmed[idx + 4..].trim();
            if !after_fence.contains('{') && !after_fence.contains('}') {
                return body_trimmed[..idx].trim().to_string();
            }
        }
        return body_trimmed.trim().to_string();
    }
    trimmed.to_string()
}

fn heal_truncated_json_object(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    let mut stack: Vec<char> = Vec::new();
    let mut in_string = false;
    let mut escaped = false;
    let mut started = false;

    for ch in input.chars() {
        out.push(ch);
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => in_string = true,
            '{' => {
                started = true;
                stack.push('}');
            }
            '[' => {
                started = true;
                stack.push(']');
            }
            '}' | ']' if stack.last() == Some(&ch) => {
                stack.pop();
                if started && stack.is_empty() {
                    break;
                }
            }
            _ => {}
        }
    }

    if in_string {
        if escaped {
            out.push('\\');
        }
        out.push('"');
    }

    // Trim dangling colon/key fragments inside an open JSON object (e.g. `{"a":1,"b":` or `{"a":1,"b"`)
    let mut trimmed_end = out.trim_end().to_string();
    if stack.last() == Some(&'}') {
        if let Some(last_comma) = rfind_top_delimiter(&trimmed_end, ',') {
            let tail = trimmed_end[last_comma + 1..].trim();
            if tail.is_empty() || tail.ends_with(':') || !has_colon_outside_string(tail) {
                trimmed_end.truncate(last_comma);
                trimmed_end = trimmed_end.trim_end().to_string();
            }
        } else if let Some(last_brace) = rfind_top_delimiter(&trimmed_end, '{') {
            let tail = trimmed_end[last_brace + 1..].trim();
            if tail.ends_with(':') || (!tail.is_empty() && !has_colon_outside_string(tail)) {
                trimmed_end.truncate(last_brace + 1);
            }
        }
    }

    let mut final_buf = trimmed_end.trim_end().trim_end_matches(',').trim_end().to_string();
    while let Some(closer) = stack.pop() {
        final_buf.push(closer);
    }
    final_buf
}

fn rfind_top_delimiter(s: &str, target: char) -> Option<usize> {
    let mut in_str = false;
    let mut esc = false;
    let mut last = None;
    for (idx, ch) in s.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == target {
            last = Some(idx);
        }
    }
    last
}

fn has_colon_outside_string(s: &str) -> bool {
    let mut in_str = false;
    let mut esc = false;
    for ch in s.chars() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == ':' {
            return true;
        }
    }
    false
}

fn preview_err(s: &str) -> String {
    let snippet: String = s.chars().take(180).collect();
    snippet.replace('\n', " ")
}
