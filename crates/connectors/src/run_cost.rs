//! What one run cost, as `tokenfuse run-cost --json` answers it (invariant 59).
//! Scaffold: the shapes, and none of the rules yet.

use serde::Serialize;

use crate::tokenfuse::TokenfuseError;

/// One component of a cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CostComponent {
    pub key: String,
    pub cost_usd: String,
    pub tokens: Option<u64>,
}

/// The gateway's estimate of what tool results took. Never part of a cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolResultsEstimate {
    pub cost_usd_est: Option<String>,
    pub tokens_est: Option<u64>,
    pub new_tokens_est: Option<u64>,
    pub resent_tokens_est: Option<u64>,
    pub results: Option<u64>,
    pub sent_calls: u64,
    pub measured_calls: u64,
    pub priced_calls: u64,
}

/// One step of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunCostStep {
    pub step: u64,
    pub cost_usd: String,
    pub sent_calls: u64,
    pub measured_calls: u64,
    pub new_tokens_est: Option<u64>,
    pub resent_tokens_est: Option<u64>,
}

/// One run's cost. Money is decimal text made from integer microdollars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunCost {
    pub run_id: String,
    pub cost_usd: String,
    pub calls: u64,
    pub sent_calls: u64,
    pub cache_hits: u64,
    pub blocked_calls: u64,
    pub other_calls: u64,
    pub guardrail_charges: u64,
    pub fallback_priced_calls: u64,
    pub price_row_missing_calls: u64,
    pub models: Vec<String>,
    pub components: Vec<CostComponent>,
    pub tool_results_estimate: Option<ToolResultsEstimate>,
    pub steps: Vec<RunCostStep>,
}

/// Why a run has no answer.
#[derive(Debug, thiserror::Error)]
pub enum RunCostError {
    #[error("this gateway has no run-cost command: {found}")]
    Unsupported { found: String },
    #[error("the trace holds no calls of this run")]
    NotInTrace,
    #[error("a run id cannot be empty")]
    EmptyRun,
    #[error("tokenfuse run-cost exited {code}: {stderr}")]
    Failed { code: i32, stderr: String },
    #[error("tokenfuse run-cost answered something the console does not accept: {0}")]
    Unreadable(&'static str),
    #[error(transparent)]
    Tool(#[from] TokenfuseError),
}

/// Read the JSON `tokenfuse run-cost` printed for `asked`.
pub fn parse_run_cost(_stdout: &[u8], _asked: &str) -> Result<RunCost, RunCostError> {
    Err(RunCostError::Unreadable("scaffold"))
}
