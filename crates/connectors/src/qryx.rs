//! `QryxClient`: a `ToolRunner` over the Qryx crypto-plane CLI (docs/PHASE4.md
//! W1) - the post-quantum/crypto-agility plane the console's Crypto panel
//! renders from and the Evidence Center (W3) builds signed bundles with.
//! Grounded in the qryx Go source (`~/Development/qryx`, read 2026-07-17).
//!
//! ## A CLI wrapper, because Qryx's machine surface IS `--format`
//!
//! Unlike [`crate::VerdryxClient`] (a SQLite reader, since verdryx has no JSON
//! output), qryx's structured output is its `--format` flag on the read
//! subcommands (`scan`/`tls`/`bin`/`image`/`aws`/`gcp`/`azure`/`agents`,
//! `cmd/qryx/main.go`). The machine-readable formats are `cbom` (CycloneDX
//! 1.6), `cnsa`, `evidence`, `ncsc`, and `migration` - all JSON. This client
//! shells the binary with an explicit `--format` and parses stdout. The panel's
//! headline is `--format ncsc` (the NCSC 2028/2031/2035 PQC migration timeline,
//! `internal/report/ncsc.go`); the inventory is `--format cbom`; the signed
//! attestation is `--format evidence` (`internal/report/evidence.go`).
//!
//! Flags precede the positional path (`qryx <cmd> [flags] <path>`; Go's `flag`
//! stops at the first positional, per qryx's own CLAUDE.md), so every arg list
//! here puts `--format …`/`--sign-key …` before the target. The target comes
//! after `--`: it is the operator's text and is never read as a flag.
//!
//! ## Exit codes are signal, not just success/failure
//!
//! qryx exits `0` ok, `1` on a real error, `2` when `--fail-on <sev>` trips, and
//! `3` on a `--policy` violation or a `trend --fail-on-regression`
//! (`cmd/qryx/main.go`; qryx CLAUDE.md). The panel's read methods here pass
//! NEITHER `--fail-on` nor `--policy`, so a successful scan is always `0` and any
//! nonzero is a genuine failure -> [`QryxError::Cli`] carrying qryx's stderr.
//! (A gate-flag-carrying call is a W3/CI concern; when we add it we will read
//! the code explicitly rather than treat 2/3 as errors.) [`QryxClient::verify_evidence`]
//! is the one method that reads the exit code itself: `verify-evidence` exits `0`
//! for a file signed by the key named with `--signer`, `4` (since qryx 1.3.0; `0`
//! before it) for a consistent file when no key was named, and `1` for a file it
//! refuses. All are legitimate answers, never a connector error - only a spawn
//! failure is.
//!
//! ## Fail-closed (06 §0.5)
//!
//! No panics, no `unwrap`/`expect`. A spawn failure becomes
//! [`QryxError::Spawn`]; a nonzero exit on a read method becomes
//! [`QryxError::Cli`]; unparseable stdout becomes [`QryxError::Json`]. The
//! caller supplies the resolved qryx binary path (descriptor/checkout discovery
//! is the env layer's job, exactly like [`crate::IdryxClient::rescan`]); a
//! missing binary therefore surfaces as [`QryxError::Spawn`], which the live
//! test treats as "skip."

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::bounded::{self, Ended};
use crate::slots::{Slot, Slots};

// ---- error -----------------------------------------------------------------

/// Every failure mode a [`QryxClient`] call can surface. Fail-closed: spawn,
/// nonzero-exit, and parse failures are distinct variants, never a panic.
#[derive(Debug, thiserror::Error)]
pub enum QryxError {
    /// The qryx binary could not be spawned (missing, not executable). The live
    /// test reads this as "qryx absent, skip."
    #[error("qryx spawn {bin}: {source}")]
    Spawn {
        bin: String,
        #[source]
        source: std::io::Error,
    },

    /// qryx had not finished within the client's limit and was stopped. Never a
    /// verdict and never an empty report.
    #[error("qryx did not finish in {limit:?} and was stopped")]
    Timeout { limit: Duration },

    /// qryx printed more than the console will hold, so nothing of it was read.
    #[error("qryx answered with more than {mib} MiB, which is more than the console reads")]
    TooLong { mib: u64 },

    /// Every qryx run the console allows at once is going. Nothing was started.
    #[error("all {limit} qryx runs the console allows are in use; try again when one has finished")]
    Busy { limit: usize },

    /// A read subcommand exited nonzero (no gate flags were passed, so this is a
    /// genuine error, not a `--fail-on`/`--policy` signal). Carries the exit
    /// code and qryx's stderr.
    #[error("qryx exited {code}: {stderr}")]
    Cli { code: i32, stderr: String },

    /// A `--format <json>` stdout that failed to deserialize into the expected
    /// shape - this client's DTOs have drifted from qryx's output.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

// ---- DTOs: --format ncsc (internal/report/ncsc.go) --------------------------

/// `--format ncsc`: the NCSC PQC migration-timeline report the Crypto panel's
/// headline renders (`ncscReport`, `internal/report/ncsc.go:222-229`). Three
/// milestones (2028 discovery / 2031 highest-priority / 2035 full) over qryx's
/// shared crypto-asset graph, each with a deterministic verdict.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct NcscReport {
    /// Fixed label, `"NCSC PQC migration timeline (2028/2031/2035)"`
    /// (`ncsc.go:36`).
    pub standard: String,
    #[serde(rename = "generatedAt")]
    pub generated_at: String,
    pub root: String,
    #[serde(rename = "discovery2028")]
    pub discovery_2028: NcscDiscovery,
    #[serde(rename = "highestPriority2031")]
    pub highest_priority_2031: NcscPriority,
    #[serde(rename = "fullMigration2035")]
    pub full_migration_2035: NcscFullMigration,
}

/// The 2028 "complete discovery" milestone (`ncscDiscovery`, `ncsc.go:193-201`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NcscDiscovery {
    /// One of `on-track` | `at-risk` | `not-started` (`ncscVerdict`,
    /// `ncsc.go:162-164`).
    pub verdict: String,
    /// Inventoried asset count per source bucket (e.g. `code`, `certs`, `tls`).
    #[serde(default, deserialize_with = "crate::null_default")]
    pub coverage_by_source: BTreeMap<String, i64>,
    pub total_inventoried: i64,
    pub quantum_vulnerable_count: i64,
    pub migration_plan_exists: bool,
    #[serde(default)]
    pub migration_plan_note: String,
    #[serde(default, deserialize_with = "crate::null_default")]
    pub quantum_vulnerable_findings: Vec<NcscFinding>,
}

/// The 2031 "highest-priority systems" milestone (`ncscHighestPriority`,
/// `ncsc.go:204-212`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NcscPriority {
    pub verdict: String,
    /// The human-readable subset criteria (quantum-vulnerable AND
    /// externally-facing-or-long-lived).
    #[serde(default)]
    pub criteria: String,
    pub count: i64,
    /// A figure only when [`Self::migrated_measured`]. qryx from 1.2.1 on writes
    /// `null` for "not measured" (this client gives it no `--baseline`); 1.2.0
    /// and older write a literal `0` that was never measured.
    #[serde(default)]
    pub migrated_count: Option<i64>,
    /// Absent before 1.2.1, which measured nothing.
    #[serde(default)]
    pub migrated_measured: bool,
    /// What the count was measured against, or why it was not, in qryx's words.
    #[serde(default)]
    pub migrated_basis: String,
    pub remaining_count: i64,
    #[serde(default)]
    pub note: String,
    #[serde(default, deserialize_with = "crate::null_default")]
    pub findings: Vec<NcscFinding>,
}

/// The 2035 "all systems" milestone (`ncscFullMigration`, `ncsc.go:215-219`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct NcscFullMigration {
    pub verdict: String,
    pub count: i64,
    #[serde(default, deserialize_with = "crate::null_default")]
    pub findings: Vec<NcscFinding>,
}

/// One quantum-vulnerable asset in a milestone finding list (`ncscFindingJSON`,
/// `ncsc.go:168-178`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NcscFinding {
    pub algorithm: String,
    /// Asset type (e.g. `public-key`, `certificate`); `type` on the wire.
    #[serde(rename = "type")]
    pub asset_type: String,
    pub severity: String,
    pub occurrences: i64,
    #[serde(default, deserialize_with = "crate::null_default")]
    pub locations: Vec<String>,
    pub externally_facing: bool,
    pub long_lived_data: bool,
    pub planned: bool,
}

// ---- DTOs: --format evidence (internal/report/evidence.go) ------------------

/// `--format evidence`: a CNSA 2.0 compliance attestation with a SHA-256 content
/// digest (computed with the `digest` field blanked, so it self-verifies without
/// keys) and an optional detached signature (`evidenceReport`,
/// `internal/report/evidence.go:20-29`). The Evidence Center (W3) emits and
/// re-verifies these.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct EvidenceReport {
    pub tool: String,
    pub version: String,
    pub standard: String,
    #[serde(rename = "generatedAt")]
    pub generated_at: String,
    pub root: String,
    pub summary: EvidenceSummary,
    /// Per-asset CNSA rows (`cnsaAssetJSON`). Kept as raw JSON: it is a large,
    /// display-only shape the panel renders as a table, not something this
    /// connector reasons over.
    #[serde(default, deserialize_with = "crate::null_default")]
    pub assets: Vec<serde_json::Value>,
    /// `"sha256:<hex>"` over the canonical report with `digest` blanked
    /// (`evidence.go:28`). The security-critical field, so it is typed, not
    /// left in the raw blob.
    pub digest: String,
    /// Present only when built with `--sign-key`; a detached signature over the
    /// digest embedding the signer's SPKI public key (`evidence.go:29`).
    #[serde(default)]
    pub signature: Option<Signature>,
}

/// The compliance rollup in an [`EvidenceReport`] (`evidenceSummary`,
/// `evidence.go:32-38`).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceSummary {
    pub compliant: i64,
    pub non_compliant: i64,
    pub issues: i64,
    pub total: i64,
    /// Compliance score as an integer percent (`scorePct`).
    pub score_pct: i64,
    #[serde(default, deserialize_with = "crate::null_default")]
    pub by_severity: BTreeMap<String, i64>,
}

/// A detached evidence signature (`attest.Signature`,
/// `internal/attest/attest.go:45-49`). `alg` is one of `ed25519`,
/// `ecdsa-p256`, or `ml-dsa-44|65|87` (FIPS 204); `public_key` is the base64
/// SPKI so the bundle self-verifies.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Signature {
    pub alg: String,
    pub value: String,
    #[serde(rename = "publicKey")]
    pub public_key: String,
}

/// The result of [`QryxClient::verify_evidence`]. `verified` means the file is
/// signed by the key the caller named: exit 0 and a verdict line naming that key.
/// `signer_unchecked` means no key was named and qryx found the file consistent
/// with the key inside it, which says nothing about who signed it. Both false:
/// qryx refused the file. `message` is qryx's own stdout/stderr line so the panel
/// can show the algorithm + key fingerprint it reported (or the failure reason).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct VerifyOutcome {
    pub verified: bool,
    pub signer_unchecked: bool,
    pub message: String,
}

// ---- client ----------------------------------------------------------------

/// A `ToolRunner` over the qryx CLI. Holds the resolved binary path; every
/// method is one synchronous `qryx <cmd> …` invocation (a batch job the caller
/// runs off the UI thread, mirroring [`crate::IdryxClient::rescan`]).
#[derive(Debug, Clone)]
pub struct QryxClient {
    bin: PathBuf,
    timeout: Duration,
    slots: Slots,
}

/// How long one qryx run may take. A scan of a large tree takes minutes; the
/// target is the operator's text, so it can also be a tree that never ends.
pub const QRYX_TIMEOUT: Duration = Duration::from_secs(300);

/// How many qryx processes the console runs at once for the Crypto panel and
/// the copilot together. One Scan starts two. The evidence pack counts apart.
pub const MAX_CONCURRENT_QRYX: usize = 6;

/// The set a client counts in unless it is given another.
static QRYX_SLOTS: LazyLock<Slots> = LazyLock::new(|| Slots::new(MAX_CONCURRENT_QRYX));

impl QryxClient {
    /// Construct a client for a resolved `qryx` binary path.
    pub fn new(bin: impl Into<PathBuf>) -> Self {
        Self {
            bin: bin.into(),
            timeout: QRYX_TIMEOUT,
            slots: QRYX_SLOTS.clone(),
        }
    }

    /// The set this client counts its runs in.
    pub fn slots(&self) -> &Slots {
        &self.slots
    }

    /// The same client counting its runs in a set of its own.
    pub fn with_slots(mut self, slots: Slots) -> Self {
        self.slots = slots;
        self
    }

    /// The same client with another limit on each run.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Spawn qryx with `args`, returning its raw [`std::process::Output`]. A
    /// run that did not start or did not end by itself is an error here; interpreting the exit code is each
    /// method's job (read methods treat nonzero as [`QryxError::Cli`];
    /// [`Self::verify_evidence`] reads it as a verdict).
    fn run_raw(&self, args: &[&str]) -> Result<(std::process::Output, Slot), QryxError> {
        let slot = self
            .slots
            .try_acquire()
            .map_err(|busy| QryxError::Busy { limit: busy.limit })?;
        let mut cmd = std::process::Command::new(&self.bin);
        match bounded::run(cmd.args(args), self.timeout, slot) {
            Ok(Ended::Finished(output, slot)) => Ok((output, slot)),
            Ok(Ended::Late) => Err(QryxError::Timeout {
                limit: self.timeout,
            }),
            Ok(Ended::TooLong) => Err(QryxError::TooLong {
                mib: bounded::MAX_STREAM_BYTES / (1024 * 1024),
            }),
            Err(source) => Err(QryxError::Spawn {
                bin: self.bin.display().to_string(),
                source,
            }),
        }
    }

    /// Run a read subcommand and parse its `--format <json>` stdout as `T`. A
    /// nonzero exit (no gate flags are passed) is a genuine error.
    fn run_json<T: serde::de::DeserializeOwned>(&self, args: &[&str]) -> Result<T, QryxError> {
        // The slot is held while the answer is read, too.
        let (bytes, _slot) = self.run_bytes(args)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    /// Run a read subcommand and return its raw stdout bytes VERBATIM (a nonzero
    /// exit is a genuine error). The Evidence Center (docs/PHASE4.md W3) uses
    /// this rather than [`Self::run_json`] so a self-verifying artifact keeps
    /// the exact bytes its embedded digest/signature was computed over -
    /// re-serializing a parsed DTO would change the byte stream and break
    /// `qryx verify-evidence`.
    fn run_bytes(&self, args: &[&str]) -> Result<(Vec<u8>, Slot), QryxError> {
        let (out, slot) = self.run_raw(args)?;
        if !out.status.success() {
            return Err(QryxError::Cli {
                code: out.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_string(),
            });
        }
        Ok((out.stdout, slot))
    }

    /// `qryx scan --format ncsc <path>` -> the [`NcscReport`] PQC timeline.
    pub fn scan_ncsc(&self, path: &Path) -> Result<NcscReport, QryxError> {
        let p = path.to_string_lossy();
        self.run_json(&["scan", "--format", "ncsc", "--", &p])
    }

    /// `qryx scan --format cbom <path>` -> the CycloneDX 1.6 CBOM as raw JSON.
    /// Kept untyped: CycloneDX is a large, stable, external schema the panel
    /// renders as an inventory, not a shape this connector reasons over.
    pub fn scan_cbom(&self, path: &Path) -> Result<serde_json::Value, QryxError> {
        let p = path.to_string_lossy();
        self.run_json(&["scan", "--format", "cbom", "--", &p])
    }

    /// `qryx scan --format cbom <path>` -> the CBOM's raw JSON bytes, for the
    /// Evidence Center to capture verbatim.
    pub fn scan_cbom_raw(&self, path: &Path) -> Result<Vec<u8>, QryxError> {
        let p = path.to_string_lossy();
        Ok(self.run_bytes(&["scan", "--format", "cbom", "--", &p])?.0)
    }

    /// `qryx scan --format evidence [--sign-key <pem>] <path>` -> the CNSA
    /// attestation's raw JSON bytes VERBATIM, for the Evidence Center. Unlike
    /// [`Self::scan_evidence`] (typed), this preserves qryx's exact output so
    /// the bundle's embedded digest (and ML-DSA signature, if `--sign-key`)
    /// still self-verify when the pack is extracted and `qryx verify-evidence`
    /// is run on the file.
    pub fn scan_evidence_raw(
        &self,
        path: &Path,
        sign_key: Option<&Path>,
    ) -> Result<Vec<u8>, QryxError> {
        let p = path.to_string_lossy();
        let key;
        let args: Vec<&str> = match sign_key {
            Some(k) => {
                key = k.to_string_lossy();
                vec!["scan", "--format", "evidence", "--sign-key", &key, "--", &p]
            }
            None => vec!["scan", "--format", "evidence", "--", &p],
        };
        Ok(self.run_bytes(&args)?.0)
    }

    /// `qryx scan --format evidence [--sign-key <pem>] <path>` -> the
    /// [`EvidenceReport`] CNSA attestation. Pass `sign_key` to embed a detached
    /// signature (ed25519 / ecdsa-p256 / ml-dsa-*); omit it for an unsigned,
    /// bundle, whose digest shows an accidental change and nothing more.
    pub fn scan_evidence(
        &self,
        path: &Path,
        sign_key: Option<&Path>,
    ) -> Result<EvidenceReport, QryxError> {
        let p = path.to_string_lossy();
        let key;
        let args: Vec<&str> = match sign_key {
            Some(k) => {
                key = k.to_string_lossy();
                vec!["scan", "--format", "evidence", "--sign-key", &key, "--", &p]
            }
            None => vec!["scan", "--format", "evidence", "--", &p],
        };
        self.run_json(&args)
    }

    /// `qryx agents --format evidence <path>` -> a CNSA attestation scoped to the
    /// agent-governance stack's own trust surface (Agent Passport attestation
    /// crypto + agent-event hash-chain integrity, `internal/agentstack`).
    /// `agents` has no dedicated format; it reuses `--format`, so `evidence`
    /// gives the Crypto panel a structured per-asset view here.
    pub fn agents_evidence(&self, path: &Path) -> Result<EvidenceReport, QryxError> {
        let p = path.to_string_lossy();
        self.run_json(&["agents", "--format", "evidence", "--", &p])
    }

    /// `qryx verify-evidence [--signer <fingerprint>] <file>` -> recompute the
    /// digest AND check the signature. `signer` is the fingerprint of the key the
    /// file must be signed by; blank is the same as none. With none the key inside
    /// the file is all qryx has, a forger who signs again brings their own, so the
    /// outcome is never `verified`, whichever qryx answers. Every answer is a
    /// [`VerifyOutcome`]; only a run that did not start or did not end by itself is a [`QryxError`].
    pub fn verify_evidence(
        &self,
        file: &Path,
        signer: Option<&str>,
    ) -> Result<VerifyOutcome, QryxError> {
        let f = file.to_string_lossy();
        let signer = signer.map(str::trim).filter(|s| !s.is_empty());
        let mut args = vec!["verify-evidence"];
        if let Some(s) = signer {
            args.extend(["--signer", s]);
        }
        args.extend(["--", &f]);
        let (out, _slot) = self.run_raw(&args)?;
        let signer_unchecked = signer.is_none() && matches!(out.status.code(), Some(0 | 4));
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        // Exit 0 alone is not the verdict: the line must name the key asked about.
        let verified = signer.is_some_and(|s| {
            out.status.success()
                && stdout.trim().starts_with("evidence: VERIFIED (")
                && stdout
                    .trim()
                    .ends_with(&format!("signed by the expected key {s})"))
        });
        // qryx prints the verdict on stdout ("evidence: VERIFIED (…)"); on
        // failure the reason may be on stderr. Prefer whichever is non-empty.
        let message = {
            let s = stdout.trim();
            if s.is_empty() {
                stderr.trim().to_string()
            } else {
                s.to_string()
            }
        };
        Ok(VerifyOutcome {
            verified,
            signer_unchecked,
            message,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The exact shapes qryx's ncsc.go / evidence.go emit, parsed offline (no
    // live qryx). A live scan + verify against a real built qryx binary lives in
    // tests/qryx_test.rs, skip-gracefully when qryx is absent.

    #[test]
    fn every_qryx_client_has_the_limit_and_counts_in_one_set() {
        assert_eq!(QRYX_TIMEOUT, Duration::from_secs(300));
        assert_eq!(MAX_CONCURRENT_QRYX, 6);
        let (panel, copilot) = (QryxClient::new("/x/qryx"), QryxClient::new("/y/qryx"));
        assert_eq!(panel.timeout, QRYX_TIMEOUT);
        assert_eq!(panel.slots.limit(), MAX_CONCURRENT_QRYX);
        let _one = panel.slots.try_acquire().expect("a slot");
        assert!(copilot.slots.in_use() >= 1, "one set, not one a client");
    }

    #[test]
    fn ncsc_report_parses_all_three_milestones() {
        let json = br#"{
          "standard":"NCSC PQC migration timeline (2028/2031/2035)",
          "generatedAt":"2026-07-17T10:00:00Z",
          "root":"/repo",
          "discovery2028":{
            "verdict":"at-risk",
            "coverageBySource":{"code":3,"certs":1},
            "totalInventoried":4,
            "quantumVulnerableCount":2,
            "migrationPlanExists":false,
            "migrationPlanNote":"no plan artifact",
            "quantumVulnerableFindings":[
              {"algorithm":"RSA-2048","type":"public-key","severity":"high","occurrences":2,
               "locations":["a.go:10","b.go:20"],"externallyFacing":true,"longLivedData":false,"planned":false}
            ]
          },
          "highestPriority2031":{
            "verdict":"not-started","criteria":"quantum-vulnerable AND (externally-facing OR long-lived)",
            "count":1,"migratedCount":0,"remainingCount":1,"note":"...","findings":[]
          },
          "fullMigration2035":{"verdict":"not-started","count":2,"findings":[]}
        }"#;
        let rep: NcscReport = serde_json::from_slice(json).expect("parse ncsc");
        assert_eq!(rep.discovery_2028.verdict, "at-risk");
        assert_eq!(rep.discovery_2028.total_inventoried, 4);
        assert_eq!(rep.discovery_2028.quantum_vulnerable_count, 2);
        assert!(!rep.discovery_2028.migration_plan_exists);
        assert_eq!(rep.discovery_2028.coverage_by_source.get("code"), Some(&3));
        let f = &rep.discovery_2028.quantum_vulnerable_findings[0];
        assert_eq!(f.algorithm, "RSA-2048");
        assert_eq!(f.asset_type, "public-key");
        assert!(f.externally_facing && !f.long_lived_data);
        assert_eq!(f.locations.len(), 2);
        // A 1.2.0 report: the 0 is a literal, so it is not a measured count.
        assert_eq!(rep.highest_priority_2031.migrated_count, Some(0));
        assert!(!rep.highest_priority_2031.migrated_measured);
        assert_eq!(rep.highest_priority_2031.remaining_count, 1);
        assert_eq!(rep.full_migration_2035.count, 2);
    }

    #[test]
    fn evidence_report_typed_digest_and_optional_signature() {
        // Signed variant: digest + signature present, assets kept as raw JSON.
        let signed = br#"{
          "tool":"qryx","version":"0.4.0","standard":"CNSA 2.0",
          "generatedAt":"2026-07-17T10:00:00Z","root":"/repo",
          "summary":{"compliant":8,"nonCompliant":2,"issues":2,"total":10,"scorePct":80,
                     "bySeverity":{"high":1,"medium":1}},
          "assets":[{"algorithm":"RSA-2048","compliant":false}],
          "digest":"sha256:abcdef",
          "signature":{"alg":"ml-dsa-65","value":"BASE64SIG","publicKey":"BASE64SPKI"}
        }"#;
        let ev: EvidenceReport = serde_json::from_slice(signed).expect("parse evidence");
        assert_eq!(ev.summary.score_pct, 80);
        assert_eq!(ev.summary.non_compliant, 2);
        assert_eq!(ev.summary.by_severity.get("high"), Some(&1));
        assert_eq!(ev.digest, "sha256:abcdef");
        let sig = ev.signature.as_ref().expect("signed");
        assert_eq!(sig.alg, "ml-dsa-65");
        assert_eq!(sig.public_key, "BASE64SPKI");
        assert_eq!(ev.assets.len(), 1);

        // Unsigned variant: signature absent -> None, not an error.
        let unsigned = br#"{
          "tool":"qryx","version":"0.4.0","standard":"CNSA 2.0",
          "generatedAt":"2026-07-17T10:00:00Z","root":"/repo",
          "summary":{"compliant":10,"nonCompliant":0,"issues":0,"total":10,"scorePct":100,"bySeverity":{}},
          "assets":[],"digest":"sha256:beef"
        }"#;
        let ev2: EvidenceReport = serde_json::from_slice(unsigned).expect("parse unsigned");
        assert!(ev2.signature.is_none());
        assert_eq!(ev2.summary.score_pct, 100);
        assert!(ev2.assets.is_empty());
    }

    #[test]
    fn cli_error_is_fail_closed_when_binary_missing() {
        // A binary that cannot spawn -> Spawn error (this is exactly what the
        // live test reads as "qryx absent, skip").
        let c = QryxClient::new("/nonexistent/qryx-binary-xyz");
        match c.scan_ncsc(Path::new("/repo")) {
            Err(QryxError::Spawn { .. }) => {}
            other => panic!("expected Spawn error, got {other:?}"),
        }
    }

    #[test]
    fn ncsc_go_nil_slices_as_null_parse_as_empty() {
        // Go marshals an empty (nil) slice/map as JSON `null`, not `[]`/`{}`, so
        // real qryx emits `null` for an empty coverageBySource / findings that
        // lacks `omitempty`. The `null_default` deserializer must map that to an
        // empty collection, not fail. (Regression for the bug the qryx live
        // shape test caught: "invalid type: null, expected a sequence".)
        let json = br#"{
          "standard":"NCSC PQC migration timeline (2028/2031/2035)",
          "generatedAt":"2026-07-17T10:00:00Z","root":"/repo",
          "discovery2028":{"verdict":"on-track","coverageBySource":null,"totalInventoried":0,
            "quantumVulnerableCount":0,"migrationPlanExists":true,"quantumVulnerableFindings":null},
          "highestPriority2031":{"verdict":"on-track","criteria":"","count":0,"migratedCount":0,
            "remainingCount":0,"note":"","findings":null},
          "fullMigration2035":{"verdict":"on-track","count":0,"findings":null}
        }"#;
        let rep: NcscReport =
            serde_json::from_slice(json).expect("null collections parse as empty");
        assert!(rep.discovery_2028.coverage_by_source.is_empty());
        assert!(rep.discovery_2028.quantum_vulnerable_findings.is_empty());
        assert!(rep.highest_priority_2031.findings.is_empty());
        assert!(rep.full_migration_2035.findings.is_empty());
    }
}
