//! `GET /api/risk` of `idryx serve` (1.6.0): one level per agent, with the
//! findings behind it and what was not read. The document is `idryx.risk/v1`,
//! the same bytes as `idryx risk --format json`.
//!
//! The console computes no level (invariant 61). It carries what idryx said, or
//! an error: a document of another schema, one with a field missing and one that
//! disagrees with itself are refused whole, because a level read wrong can look
//! like an all-clear.
//!
//! `no_level` is not carried. It lists the subjects that have findings and no
//! level, it can name a person, and the console draws none of it.

use serde::{Deserialize, Serialize};

use crate::idryx::IdryxError;

/// The one document this console reads.
pub const RISK_SCHEMA: &str = "idryx.risk/v1";

/// The first idryx with the route.
pub const RISK_SINCE: &str = "1.6.0";

/// The largest document read. A row takes about a kilobyte.
pub(crate) const MAX_RISK_BYTES: usize = 32 << 20;

/// One detector at one severity, about one agent.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RiskReason {
    pub detector: String,
    pub severity: String,
    pub class: String,
    /// When the finding ends if nothing new is seen, or `record`.
    pub until: String,
    pub findings: u64,
}

/// Shown beside a level; it decides nothing.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RiskContext {
    pub blast_radius: u64,
    pub delegation_depth: u64,
    pub attestation: String,
    pub privileged: bool,
}

/// The level of one agent. No field has a default: one that is missing would
/// read as "nothing stands against it".
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RiskRow {
    pub agent: String,
    /// `critical | high | elevated | unknown | baseline`, and kept as text: a
    /// level this console does not know has to reach the page as itself.
    pub level: String,
    pub reasons: Vec<RiskReason>,
    pub compound: Vec<String>,
    /// The level is a lower bound: a plane was not read or did not see the agent.
    pub at_least: bool,
    pub not_read: Vec<String>,
    pub declared_out: Vec<String>,
    pub not_observed: Vec<String>,
    pub notes: Vec<RiskReason>,
    pub claimed: Vec<RiskReason>,
    pub context: RiskContext,
}

/// What one plane's sources gave.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RiskPlane {
    pub plane: String,
    pub state: String,
    pub why: Vec<String>,
    /// The detectors that could not answer in full.
    pub silent: Vec<String>,
}

/// The levels of one graph at one moment.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RiskReport {
    pub schema: String,
    pub computed_at: String,
    pub planes: Vec<RiskPlane>,
    pub agents: Vec<RiskRow>,
}

pub(crate) fn parse(body: &[u8]) -> Result<RiskReport, IdryxError> {
    Ok(serde_json::from_slice(body)?)
}
