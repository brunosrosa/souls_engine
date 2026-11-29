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

    let Some(start) = cleaned.find('{') else {
        return Err(AnthropophagyError::Llm(format!(
            "No JSON object start '{{' found in LLM output: {}",
            preview_err(&cleaned)
        )));
    };
    let slice = &cleaned[start..];

    if let Ok(val @ Value::Object(_)) = serde_json::from_str::<Value>(slice) {
        return Ok(val);
    }

    // Try trimming trailing prose after the last closing brace
    if let Some(end) = slice.rfind('}') {
        let candidate = &slice[..=end];
        if let Ok(val @ Value::Object(_)) = serde_json::from_str::<Value>(candidate) {
            return Ok(val);
        }
    }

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
        if let Some(idx) = body.rfind("```") {
            return body[..idx].trim().to_string();
        }
        return body.trim().to_string();
    }
    trimmed.to_string()
}

fn heal_truncated_json_object(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    let mut stack: Vec<char> = Vec::new();
    let mut in_string = false;
    let mut escaped = false;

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
            '{' => stack.push('}'),
            '[' => stack.push(']'),
            '}' | ']' if stack.last() == Some(&ch) => {
                stack.pop();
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

    // Remove dangling trailing comma before closing containers
    let trimmed_end = out.trim_end().trim_end_matches(',').trim_end().to_string();
    let mut final_buf = trimmed_end;
    while let Some(closer) = stack.pop() {
        final_buf.push(closer);
    }
    final_buf
}

fn preview_err(s: &str) -> String {
    let snippet: String = s.chars().take(180).collect();
    snippet.replace('\n', " ")
}
