//! Domain errors for the `souls_anthropophagy` crate.

use thiserror::Error;

/// Unified error type for storage, configuration, harvesting, LLM dispatch, and FinOps guardrails.
#[derive(Debug, Error)]
pub enum AnthropophagyError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Resource not found: {0}")]
    NotFound(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Subprocess execution error: {0}")]
    Subprocess(String),

    #[error("HTTP transport error: {0}")]
    Http(String),

    #[error("LLM inference error: {0}")]
    Llm(String),

    #[error("FinOps budget cap reached (spent ${spent_usd:.4} / max ${max_budget_usd:.4})")]
    BudgetExceeded { spent_usd: f64, max_budget_usd: f64 },

    #[error("Run cancelled by operator")]
    Cancelled,
}
