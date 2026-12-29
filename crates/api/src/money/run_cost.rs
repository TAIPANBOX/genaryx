//! `money_run_cost`: one run's cost by component, from the gateway's call trace
//! (invariant 59).
//!
//! This reads `tokenfuse run-cost --json` over the trace on this box, not the
//! money plane: the Cloud holds a run's total and no split. So a run whose calls
//! another gateway made is "not in this trace", never zero.
//!
//! Configuration is tokenfuse's own names, as the budget proof reads them:
//! `tokenfuse` on `PATH`, `TOKENFUSE_DATA_DIR` for the trace, and
//! `TOKENFUSE_PRICE_BOOK` when the gateway runs with one (without it a call
//! priced from an operator's row is weighed at fallback rates, and counted).

use genaryx_connectors::{
    RunCost, RunCostError, TokenfuseClient, TokenfuseError, bounded::Stopped,
};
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

    /// [`RunCostConfig::from_env`] over any source of variables. A blank value
    /// is an unset one.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        let path = |name: &str| {
            var(name)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Self {
            tokenfuse_bin: PathBuf::from("tokenfuse"),
            trace_dir: path("TOKENFUSE_DATA_DIR"),
            price_book: path("TOKENFUSE_PRICE_BOOK"),
        }
    }
}

/// The answer: the figures, or why there are none. Never an empty set of them.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RunCostReply {
    Ready { cost: Box<RunCost> },
    Unsupported { found: String, needs: &'static str },
    NotConfigured { missing: &'static str },
    NotInTrace,
    Busy,
    Unavailable { detail: String },
}

fn reply_of(error: RunCostError) -> RunCostReply {
    match error {
        RunCostError::Unsupported { found } => RunCostReply::Unsupported {
            found,
            needs: RUN_COST_NEEDS,
        },
        RunCostError::NotInTrace => RunCostReply::NotInTrace,
        RunCostError::Tool(TokenfuseError::Stopped(Stopped::Busy { .. })) => RunCostReply::Busy,
        RunCostError::Tool(TokenfuseError::Spawn { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            RunCostReply::NotConfigured {
                missing: "the tokenfuse binary on PATH",
            }
        }
        other => RunCostReply::Unavailable {
            detail: other.to_string(),
        },
    }
}

/// The command: what `run_id` cost, on this box.
pub async fn money_run_cost(config: RunCostConfig, run_id: String) -> RunCostReply {
    let Some(traces) = config.trace_dir else {
        return RunCostReply::NotConfigured {
            missing: "the gateway's trace directory (TOKENFUSE_DATA_DIR)",
        };
    };
    let read = tokio::task::spawn_blocking(move || {
        TokenfuseClient::new(config.tokenfuse_bin).run_cost(
            &traces,
            &run_id,
            config.price_book.as_deref(),
        )
    });
    match read.await {
        Ok(Ok(cost)) => RunCostReply::Ready {
            cost: Box::new(cost),
        },
        Ok(Err(e)) => reply_of(e),
        Err(_) => RunCostReply::Unavailable {
            detail: "the read did not finish".to_string(),
        },
    }
}
