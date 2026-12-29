//! `money_run_cost`: one run's cost by component, from the gateway's call trace
//! (invariant 59). Scaffold: the shapes, and none of the rules yet.

use genaryx_connectors::RunCost;
use serde::Serialize;
use std::path::PathBuf;

/// The oldest gateway that has `tokenfuse run-cost`.
pub const RUN_COST_NEEDS: &str = "1.38.0";

/// Where the read runs from.
#[derive(Debug, Clone)]
pub struct RunCostConfig {
    /// The `tokenfuse` binary.
    pub tokenfuse_bin: PathBuf,
    /// The gateway's trace directory. `None` is not configured.
    pub trace_dir: Option<PathBuf>,
    /// The gateway's own price book, when it has one.
    pub price_book: Option<PathBuf>,
}

impl RunCostConfig {
    /// `tokenfuse` on `PATH`, and the names tokenfuse itself uses.
    pub fn from_env() -> Self {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// [`RunCostConfig::from_env`] over any source of variables.
    pub fn from_vars(_var: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            tokenfuse_bin: PathBuf::from("tokenfuse"),
            trace_dir: None,
            price_book: None,
        }
    }
}

/// The answer: the figures, or why there are none. Never an empty set of them.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RunCostReply {
    Ready { cost: RunCost },
    Unsupported { found: String, needs: &'static str },
    NotConfigured { missing: &'static str },
    NotInTrace,
    Busy,
    Unavailable { detail: String },
}

/// The command.
pub async fn money_run_cost(_config: RunCostConfig, _run_id: String) -> RunCostReply {
    RunCostReply::Unavailable {
        detail: "scaffold".to_string(),
    }
}
