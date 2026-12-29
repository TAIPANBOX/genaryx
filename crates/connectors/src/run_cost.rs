//! What one run cost, as `tokenfuse run-cost --json` answers it (invariant 59).
//!
//! The schema is `taipanbox.dev/tokenfuse-run-cost/v1` (tokenfuse
//! `docs/run-cost.md`; a copy of its published fixtures is in
//! `tests/fixtures/run-cost/`). Three rules are held here rather than on screen:
//!
//! - money is integer microdollars, turned into decimal text by this module, so
//!   no float ever holds an amount;
//! - an answer whose components do not add up to its cost, on the run or on a
//!   step, or whose steps do not add up to the run, is refused whole: a split
//!   that disagrees with its total is not shown;
//! - nothing is filled in. A component, a count or an estimate the gateway did
//!   not give is absent, and `null` (unknown) stays `null`, never `0`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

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

/// The oldest gateway that has `run-cost`.
pub(crate) const RUN_COST_SINCE: (u64, u64, u64) = (1, 38, 0);

/// The components tokenfuse names, in the order it lists them. A component it
/// adds later is kept and drawn after these, under its own name.
const ORDER: [&str; 8] = [
    "input",
    "cache_read",
    "cache_write_5m",
    "cache_write_1h",
    "input_cache_unknown",
    "output",
    "unmetered",
    "guardrail",
];

const SCHEMA: &str = "taipanbox.dev/tokenfuse-run-cost/v1";

/// The longest text of the gateway's kept for a person.
const SHOWN: usize = 400;

#[derive(Deserialize)]
struct RawComponent {
    cost_microusd: u64,
    tokens: Option<u64>,
}

#[derive(Deserialize)]
struct RawEstimate {
    cost_microusd_est: Option<u64>,
    tokens_est: Option<u64>,
    new_tokens_est: Option<u64>,
    resent_tokens_est: Option<u64>,
    results: Option<u64>,
    sent_calls: u64,
    measured_calls: u64,
    priced_calls: u64,
}

#[derive(Deserialize)]
struct RawFigures {
    cost_microusd: u64,
    calls: u64,
    sent_calls: u64,
    cache_hits: u64,
    blocked_calls: u64,
    other_calls: u64,
    guardrail_charges: u64,
    fallback_priced_calls: u64,
    price_row_missing_calls: u64,
    models: Vec<String>,
    components: BTreeMap<String, RawComponent>,
    tool_results_estimate: Option<RawEstimate>,
}

#[derive(Deserialize)]
struct RawStep {
    step: u64,
    #[serde(flatten)]
    figures: RawFigures,
}

#[derive(Deserialize)]
struct RawRunCost {
    schema: String,
    schema_version: u64,
    run_id: String,
    #[serde(flatten)]
    figures: RawFigures,
    steps: Vec<RawStep>,
}

/// Microdollars as decimal dollars with six places, from integers alone.
fn usd(micro: u64) -> String {
    format!("{}.{:06}", micro / 1_000_000, micro % 1_000_000)
}

fn components_add_up(f: &RawFigures) -> bool {
    let sum: u128 = f
        .components
        .values()
        .map(|c| u128::from(c.cost_microusd))
        .sum();
    sum == u128::from(f.cost_microusd)
}

fn ordered(mut given: BTreeMap<String, RawComponent>) -> Vec<CostComponent> {
    let component = |key: String, c: RawComponent| CostComponent {
        key,
        cost_usd: usd(c.cost_microusd),
        tokens: c.tokens,
    };
    let mut out: Vec<CostComponent> = ORDER
        .iter()
        .filter_map(|k| given.remove_entry(*k))
        .map(|(k, c)| component(k, c))
        .collect();
    out.extend(given.into_iter().map(|(k, c)| component(k, c)));
    out
}

/// Read the JSON `tokenfuse run-cost` printed for `asked`.
pub fn parse_run_cost(stdout: &[u8], asked: &str) -> Result<RunCost, RunCostError> {
    let raw: RawRunCost = serde_json::from_slice(stdout)
        .map_err(|_| RunCostError::Unreadable("it is not a run-cost answer"))?;
    if raw.schema != SCHEMA || raw.schema_version != 1 {
        return Err(RunCostError::Unreadable("its schema is not run-cost v1"));
    }
    if raw.run_id != asked {
        return Err(RunCostError::Unreadable("it is about another run"));
    }
    if !components_add_up(&raw.figures)
        || raw.steps.iter().any(|s| !components_add_up(&s.figures))
    {
        return Err(RunCostError::Unreadable(
            "its components do not add up to its cost",
        ));
    }
    let steps: u128 = raw
        .steps
        .iter()
        .map(|s| u128::from(s.figures.cost_microusd))
        .sum();
    if steps != u128::from(raw.figures.cost_microusd) {
        return Err(RunCostError::Unreadable(
            "its steps do not add up to the run",
        ));
    }
    let f = raw.figures;
    Ok(RunCost {
        run_id: raw.run_id,
        cost_usd: usd(f.cost_microusd),
        calls: f.calls,
        sent_calls: f.sent_calls,
        cache_hits: f.cache_hits,
        blocked_calls: f.blocked_calls,
        other_calls: f.other_calls,
        guardrail_charges: f.guardrail_charges,
        fallback_priced_calls: f.fallback_priced_calls,
        price_row_missing_calls: f.price_row_missing_calls,
        models: f.models,
        components: ordered(f.components),
        tool_results_estimate: f.tool_results_estimate.map(|e| ToolResultsEstimate {
            cost_usd_est: e.cost_microusd_est.map(usd),
            tokens_est: e.tokens_est,
            new_tokens_est: e.new_tokens_est,
            resent_tokens_est: e.resent_tokens_est,
            results: e.results,
            sent_calls: e.sent_calls,
            measured_calls: e.measured_calls,
            priced_calls: e.priced_calls,
        }),
        steps: raw
            .steps
            .into_iter()
            .map(|s| {
                let e = s.figures.tool_results_estimate;
                RunCostStep {
                    step: s.step,
                    cost_usd: usd(s.figures.cost_microusd),
                    sent_calls: s.figures.sent_calls,
                    new_tokens_est: e.as_ref().and_then(|e| e.new_tokens_est),
                    resent_tokens_est: e.and_then(|e| e.resent_tokens_est),
                }
            })
            .collect(),
    })
}

/// The version a `tokenfuse --version` line names, and whether it has a suffix
/// (`-rc1`, `-dev`). `None` when the line is not one.
fn version_of(line: &str) -> Option<((u64, u64, u64), bool)> {
    let word = line.strip_prefix("tokenfuse ")?.split_whitespace().next()?;
    let word = word.strip_prefix('v').unwrap_or(word);
    let (numbers, suffixed) = match word.split_once(['-', '+']) {
        Some((n, _)) => (n, true),
        None => (word, false),
    };
    let mut parts = numbers.split('.').map(|p| p.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some((version, suffixed))
}

/// Whether what `--version` printed is a gateway that has `run-cost`. A build
/// with a suffix on the first version that has it is taken as older.
pub(crate) fn has_run_cost(said: &str) -> Result<(), RunCostError> {
    let line = said.lines().next().unwrap_or("").trim();
    match version_of(line) {
        Some((v, suffixed)) if v > RUN_COST_SINCE || (v == RUN_COST_SINCE && !suffixed) => Ok(()),
        Some(_) => Err(RunCostError::Unsupported { found: shown(line) }),
        None => Err(RunCostError::Unsupported {
            found: "a program that names no tokenfuse version".to_string(),
        }),
    }
}

/// Text of the gateway's for a person: one line, no control characters, bounded.
pub(crate) fn shown(text: &str) -> String {
    text.trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(SHOWN)
        .collect()
}
