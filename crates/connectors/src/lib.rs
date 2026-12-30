//! genaryx-connectors: environment and service connectors.
//!
//! Phase-0 status (06 §7 spike #6): [`CloudSse`] is implemented and proven
//! against a local mock server plus direct decoder unit tests; see
//! `docs/PHASE0.md` spike row 6. Other planned impls (07 §6): Local FS (tail +
//! descriptor autodiscovery; `FileTail` itself already lives in
//! `genaryx_core::ingest`), SSH/VPS (tunnels + remote tail, host-key pinning),
//! Hetzner/AWS/GCP read-only inventory, MCP client/server. The `EventSource`
//! trait these implement lives in `genaryx_core::ingest`.
//!
//! Phase-1 wave 1 (docs/PHASE1.md): [`CloudClient`] is the Cloud REST
//! connector - typed reads plus ES256-signed mutations - the Money panel
//! renders from. It reuses [`CloudSse`] for the live ticker and
//! `genaryx-signing`'s `es256` module for signing; see
//! `crates/connectors/src/cloud_rest.rs`.
//!
//! Phase-2 wave 1 (07 §4.3): [`WardryxClient`] is the Wardryx policy-plane
//! REST connector - the PDP (`/v1/decide`), the approvals inbox
//! (`/v1/approvals[...]`), and the admin policy-as-code routes
//! (`/v1/policies[...]`) the console's policy panel renders from and acts
//! through. Bearer-only auth (no device/signing, unlike `CloudClient`); see
//! `crates/connectors/src/wardryx.rs`.
//!
//! Phase-3 wave 1 (07 §4.4): [`IdryxClient`] is the Idryx identity-plane
//! connector the Identity panel and Agent 360 render from - a REST snapshot
//! over `idryx serve` (`/api/identities`, `/api/alerts`, `/api/remediations`)
//! plus an `idryx detect --format json` Rescan. Unauthenticated by design, and
//! load-once, so the live delegation graph is genaryx-core's job (bus-fed), not
//! this snapshot; see `crates/connectors/src/idryx.rs`.
//!
//! Phase-4 wave 1 (docs/PHASE4.md): [`VerdryxClient`] and [`QryxClient`] are the
//! quality- and crypto-plane connectors the console's Quality and Crypto panels
//! render from. They diverge on transport because the services do: Verdryx is a
//! Python batch CLI with NO machine output, so [`VerdryxClient`] is a strictly
//! read-only SQLite reader over `verdryx.db`; Qryx is a Go CLI whose machine
//! surface IS `--format`, so [`QryxClient`] is a `ToolRunner` that shells it and
//! parses the JSON (`ncsc`/`cbom`/`evidence`), including the ML-DSA-signed
//! evidence bundles the Evidence Center reuses. See
//! `crates/connectors/src/{verdryx,qryx}.rs`.
//!
//! Phase-4 wave 2 (docs/PHASE4.md): the memory- and drills-plane connectors.
//! [`EngramClient`] is the console's FIRST MCP-client connector: it speaks the
//! Model Context Protocol over a stdio child (`engram-mcp`) via the generic,
//! reusable [`McpStdioClient`] transport (newline-delimited JSON-RPC 2.0, the
//! `initialize` handshake, fail-closed with a deadline), and types engram's
//! `stats`/`recall`/`why`/`forget` tools for the Memory panel.
//! [`MockryxClient`] is a `ToolRunner` over the mockryx fire-drill CLI
//! (`mockryx run --format json`, exit `0|1` both yield a report, `2` is a real
//! error) the Drills panel runs and renders. See
//! `crates/connectors/src/{mcp_stdio,engram,mockryx}.rs`.
//!
//! Genaryx multi-cloud inventory plan (decided 2026-07-21, D11's "Hetzner is
//! read-only, v1" extended to AWS/GCP/Azure): [`list_servers`] is a STRICTLY
//! READ-ONLY multi-cloud VM inventory - a `ToolRunner` over each provider's
//! OWN official CLI (`aws`/`gcloud`/`az`) with JSON output, exactly like
//! [`QryxClient`]/[`MockryxClient`] shell theirs. See
//! `crates/connectors/src/cloud_cli.rs`.
//!
//! Phase-4 wave 3 (docs/PHASE4.md W3): the Evidence Center. [`build_evidence_pack`]
//! is the ONE function both shells call to assemble a signed evidence zip - it
//! gathers Cloud compliance evidence + the audit verdict
//! ([`CloudClient::compliance_evidence`]/`audit_verify`), Qryx crypto evidence +
//! CBOM captured VERBATIM ([`QryxClient::scan_evidence_raw`]/`scan_cbom_raw`, so
//! their embedded self-verify survives), the idryx Agent-BOM
//! ([`IdryxClient::agent_bom`]), and the TokenFuse FOCUS cost CSV (the new
//! [`TokenfuseClient`]), then signs the manifest ES256
//! ([`CloudClient::sign_evidence_manifest`]) and hands the whole set to
//! `genaryx_core::evidence::assemble_zip`. Missing sources are recorded, not
//! dropped; signing is fail-closed. See `crates/connectors/src/evidence.rs`.
//!
//! I15 "key lifecycle health": [`GatewayClient`] is the FIRST direct gateway
//! REST connector - a typed, unauthenticated read of the gateway's
//! `GET /v1/keys` key-lifecycle report (docs/22-key-lifecycle.md in
//! tokenfuse), the Identity tab's new Credentials card renders from. See
//! `crates/connectors/src/gateway.rs`.
//!
//! I10 "Felyx optimization recommendations": [`TokenfuseClient`] gains
//! `savings` and `cost_per_action`, two more reads over the same gateway CLI
//! that [`build_evidence_pack`] already shells - a parsed `tokenfuse savings`
//! report ([`TokenfuseSavings`]) and a per-model/per-agent cost and
//! tool-call breakdown ([`CostPerActionReport`]/[`CostBreakdownRow`]) via two
//! FIXED `tokenfuse sql` aggregate queries. The Felyx copilot's new
//! `savings_breakdown`/`cost_per_action` tools read through these; see
//! `crates/copilot/src/tools/optimize.rs`.

// Tests may wait for a command of their own.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod bounded;
mod cloud_cli;
mod cloud_rest;
mod cloud_sse;
mod engram;
mod evidence;
mod gateway;
mod hetzner;
mod idryx;
mod idryx_risk;
mod mcp_stdio;
mod mockryx;
mod qryx;
pub mod run_cost;
pub mod slots;
mod sse_decoder;
mod ssh;
mod tokenfuse;
mod urlpath;
mod verdryx;
mod wardryx;
mod wg;
mod wg_uapi;

#[cfg(all(test, unix))]
mod test_exec;

pub use cloud_cli::{CloudCliError, CloudListOptions, CloudProvider, CloudServer, list_servers};
pub use cloud_rest::{
    AckResponse, AgentAgg, AgentWindowSpend, Alert, AuditVerifyResponse, BudgetResponse,
    CloudClient, ConnectorError, GatewayAgg, Incident, KillResponse, OwnerAgg, PairNewResponse,
    PairResponse, PiiKind, RunAgg, RunModel, SavingsSummary, Severity, Summary, UnitAgg,
    UnitBudgetResponse, WindowSpend,
};
pub use cloud_sse::{CloudSse, CloudSseConfig};
pub use engram::{
    EngramClient, EngramCounts, EngramMemory, EngramProvenance, EngramStats,
    ForgetResult as EngramForgetResult,
};
pub use evidence::{EvidenceBuildError, EvidenceInputs, EvidencePack, build_evidence_pack};
pub use gateway::{
    CLOSURE_TOKEN_HEADER, GatewayClient, GatewayCloseAnswer, GatewayError, GatewayKeyEntry,
    GatewayKeyStats, GatewayKeysReport, GatewayLongContextRow, GatewayPriceBook, GatewayRates,
    GatewayRetainedReservation, GatewayRunView, GatewayUnauthorized,
};
pub use hetzner::{HetznerClient, HetznerError, HetznerServer};
pub use idryx::{
    Alert as IdryxAlert, DelegationChain as IdryxDelegationChain,
    DelegationSource as IdryxDelegationSource, Identity as IdryxIdentity, IdryxClient, IdryxError,
    Permission as IdryxPermission, Recommendation as IdryxRecommendation,
    Remediation as IdryxRemediation,
};
pub use idryx_risk::{
    RISK_SCHEMA as IDRYX_RISK_SCHEMA, RISK_SINCE as IDRYX_RISK_SINCE,
    RiskContext as IdryxRiskContext, RiskPlane as IdryxRiskPlane, RiskReason as IdryxRiskReason,
    RiskReport as IdryxRiskReport, RiskRow as IdryxRiskRow,
};
pub use mcp_stdio::{McpError, McpStdioClient, ToolDef as McpToolDef};
pub use mockryx::{
    MockryxClient, MockryxError, MockryxFinding, MockryxMetrics, MockryxReport, MockryxResult,
};
pub use qryx::{
    EvidenceReport, EvidenceSummary, MAX_CONCURRENT_QRYX, NcscDiscovery, NcscFinding,
    NcscFullMigration, NcscPriority, NcscReport, QRYX_TIMEOUT, QryxClient, QryxError,
    Signature as QryxSignature, VerifyOutcome,
};
pub use run_cost::{
    CostComponent, RunCost, RunCostError, RunCostStep, ToolResultsEstimate, parse_run_cost,
};
pub use sse_decoder::{SseDecoder, SseEvent};
pub use ssh::{SshClient, SshError, SshTarget};
pub use tokenfuse::{
    CostBreakdownRow, CostPerActionReport, TokenfuseClient, TokenfuseError, TokenfuseSavings,
};
pub use urlpath::PathSegmentError;
pub use verdryx::{
    Baseline as VerdryxBaseline, BaselineSummary as VerdryxBaselineSummary,
    EvalRun as VerdryxEvalRun, RunSummary as VerdryxRunSummary, Score as VerdryxScore,
    UnansweredReasonCount as VerdryxUnansweredReasonCount, VerdryxClient, VerdryxError,
};
pub use wardryx::{
    Approval, ApprovalDecideResponse, ApprovalPreview, ApprovalTokenClaims, ApprovalVerdict,
    CancelGrantResponse, DecideRequest, DecideResponse, HeldPreview, HeldToolCall, KeptGrant,
    PREVIEW_SEALED, Policy, PolicyRecord, WardryxClient, WardryxError, WardryxStatus,
};
pub use wg::{WgConfig, WgError, WgInterfaceAddr, WgKeypair, WgPeer, WgTunnel};
pub use wg_uapi::{
    InterfaceState, PeerState, UapiSocket, WgUapiError, b64_to_hex, hex_to_b64,
    next_free_client_ip, taken_host_octets,
};

/// Marker for the connectors crate; real connectors land in F1+.
pub const CRATE: &str = "genaryx-connectors";

/// Deserialize a collection field a Go tool may emit as JSON `null` for an
/// empty value. Go's `encoding/json` marshals a nil slice/map as `null`, not
/// `[]`/`{}`, so a `--format`-emitting Go CLI (Qryx, Mockryx) sends `null` for
/// an empty `findings`/`coverageBySource`/`results` that lacks an `omitempty`
/// tag. A plain `Vec<T>`/`BTreeMap<K,V>` rejects that `null` even with
/// `#[serde(default)]` (which only covers an ABSENT key, not a present `null`).
/// Pair this with `#[serde(default)]` to map absent, `null`, and a real array
/// all to `T::default()`. This is exactly the "type written against an
/// assumption, not the real bytes" class the Engram live testing surfaced; the
/// qryx/mockryx live-shape tests (`tests/it/live_shapes_test.rs`) guard it.
pub(crate) fn null_default<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + serde::Deserialize<'de>,
{
    Ok(<Option<T> as serde::Deserialize>::deserialize(d)?.unwrap_or_default())
}
