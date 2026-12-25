//! The clients that shell a plane's CLI (TokenFuse, Qryx, idryx), driven
//! against stand-in scripts that print a fixed answer and exit as told: the
//! arguments and environment each client hands the tool, what it makes of a
//! well-formed answer, and that every failure the tool can produce (a nonzero
//! exit, an exit 0 that still reports an error, output it cannot read) comes
//! back as that failure and never as an empty success. idryx's HTTP reads are
//! held here too, against the loopback stub.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use genaryx_connectors::{
    CostBreakdownRow, IdryxAlert, IdryxClient, IdryxError, MockryxClient, QryxClient, QryxError,
    TokenfuseClient, TokenfuseError, TokenfuseSavings,
};

use crate::loopback::{closed_base, serve};
use genaryx_connectors::bounded::Stopped;
use genaryx_connectors::slots::Slots;

use crate::stand_in::{recorded_args, retry_busy, scratch_dir, script};

/// What a stand-in wrote beside itself (`"$0.<ext>"`).
fn sidecar(bin: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}.{ext}", bin.display()))
}

// ---- TokenFuse --------------------------------------------------------------

const FOCUS_EXPORT: &str = r##"printf '%s\n' "$@" > "$0.args"
out=""
prev=""
for a in "$@"; do
  if [ "$prev" = "--out" ]; then out="$a"; fi
  prev="$a"
done
printf 'BilledCost,ChargePeriodStart\n0.5,2026-11-01\n' > "$out"
"##;

#[test]
fn focus_export_hands_back_the_csv_the_tool_wrote_and_removes_its_file() {
    let dir = scratch_dir("focus");
    let bin = script(&dir, "tokenfuse", FOCUS_EXPORT);
    let traces = dir.join("traces");
    let client = TokenfuseClient::new(&bin);

    let csv = retry_busy(|| {
        client.focus_export(
            &traces,
            Some("2026-11-01T00:00:00Z"),
            Some("2026-11-02T00:00:00Z"),
        )
    })
    .expect("focus-export");
    assert_eq!(csv, b"BilledCost,ChargePeriodStart\n0.5,2026-11-01\n");
    let args = recorded_args(&sidecar(&bin, "args"));
    let traces_s = traces.display().to_string();
    assert_eq!(args.len(), 9, "{args:?}");
    assert_eq!(
        args[..4],
        ["focus-export", "--traces", traces_s.as_str(), "--out"]
    );
    assert_eq!(
        args[5..],
        [
            "--from",
            "2026-11-01T00:00:00Z",
            "--to",
            "2026-11-02T00:00:00Z"
        ]
    );
    assert!(
        !Path::new(&args[4]).exists(),
        "the private output file is removed once read"
    );

    // No window: neither flag is passed at all.
    retry_busy(|| client.focus_export(&traces, None, None)).expect("unwindowed");
    assert_eq!(recorded_args(&sidecar(&bin, "args")).len(), 5);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_focus_export_that_fails_or_writes_nothing_is_an_error() {
    let dir = scratch_dir("focus-fail");
    let failing = script(&dir, "fails", "echo 'unknown flag --frm' >&2\nexit 3\n");
    match retry_busy(|| TokenfuseClient::new(&failing).focus_export(&dir, None, None)) {
        Err(TokenfuseError::Cli {
            command,
            code,
            stderr,
        }) => {
            assert_eq!((command, code), ("focus-export", 3));
            assert_eq!(stderr, "unknown flag --frm");
        }
        other => panic!("expected a Cli error, got {other:?}"),
    }

    let silent = script(&dir, "silent", "exit 0\n");
    match retry_busy(|| TokenfuseClient::new(&silent).focus_export(&dir, None, None)) {
        Err(TokenfuseError::Read { path, .. }) => {
            assert!(path.contains("genaryx-focus-"), "{path}");
        }
        other => panic!("an export that wrote no file must not read as empty, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

const SAVINGS: &str = r##"printf '%s\n' "$@" > "$0.args"
printf '%s\n' "$TOKENFUSE_DATA_DIR" > "$0.env"
cat <<'EOF'
TokenFuse savings - from the trace
  runaway spend stopped:   $3.500000   (3 blocked call(s) across 2 budget break(s))
  cache saved:             $0.750000
  router saved:            $0.100000
    budget_exceeded  $1.500000
    loop_detected    $2.000000
EOF
"##;

#[test]
fn savings_reads_the_trace_named_in_the_environment_and_parses_every_line() {
    let dir = scratch_dir("savings");
    let bin = script(&dir, "tokenfuse", SAVINGS);
    let traces = dir.join("gateway-traces");
    let got = retry_busy(|| TokenfuseClient::new(&bin).savings(&traces)).expect("savings");
    let mut by_reason = std::collections::BTreeMap::new();
    by_reason.insert("budget_exceeded".to_string(), 1_500_000);
    by_reason.insert("loop_detected".to_string(), 2_000_000);
    assert_eq!(
        got,
        TokenfuseSavings {
            trace_data_found: true,
            blocked_spend_microusd: 3_500_000,
            blocked_calls: 3,
            budget_breaks_prevented: 2,
            cache_saved_microusd: 750_000,
            router_saved_microusd: 100_000,
            by_reason_microusd: by_reason,
        }
    );
    assert_eq!(recorded_args(&sidecar(&bin, "args")), ["savings"]);
    assert_eq!(
        recorded_args(&sidecar(&bin, "env")),
        [traces.display().to_string()],
        "the trace directory travels as TOKENFUSE_DATA_DIR, not a flag"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn savings_that_fail_or_print_something_else_are_errors() {
    let dir = scratch_dir("savings-fail");
    let failing = script(&dir, "fails", "echo 'no data dir' >&2\nexit 2\n");
    match retry_busy(|| TokenfuseClient::new(&failing).savings(&dir)) {
        Err(TokenfuseError::Cli {
            command,
            code,
            stderr,
        }) => assert_eq!(
            (command, code, stderr.as_str()),
            ("savings", 2, "no data dir")
        ),
        other => panic!("expected a Cli error, got {other:?}"),
    }
    let chatty = script(&dir, "chatty", "echo 'Welcome to TokenFuse!'\n");
    assert!(matches!(
        retry_busy(|| TokenfuseClient::new(&chatty).savings(&dir)),
        Err(TokenfuseError::Parse {
            command: "savings",
            ..
        })
    ));
    std::fs::remove_dir_all(&dir).ok();
}

const COST_TABLES: &str = r##"printf '%s\n' "$TOKENFUSE_DATA_DIR" > "$0.env"
case "$2" in
  *"group by model"*) cat <<'EOF'
+-------+-------+
| model | calls | total_cost_microusd | total_tool_calls | tool_calls_known_rows |
+-------+-------+
| m-a   | 4     | 100                 | 5                | 4                     |
+-------+-------+
EOF
  ;;
  *) cat <<'EOF'
| agent_id                 | calls | total_cost_microusd | total_tool_calls | tool_calls_known_rows |
| agent://acme.example/bot | 4     | 100                 | 0                | 0                     |
EOF
  ;;
esac
"##;

#[test]
fn cost_per_action_runs_both_fixed_queries_and_keys_each_table_by_its_label() {
    let dir = scratch_dir("cost");
    let bin = script(&dir, "tokenfuse", COST_TABLES);
    let report = retry_busy(|| TokenfuseClient::new(&bin).cost_per_action(&dir)).expect("cost");
    assert_eq!(
        report.by_model,
        [CostBreakdownRow {
            label: "m-a".into(),
            calls: 4,
            total_cost_microusd: 100,
            total_tool_calls: 5,
            tool_calls_known_rows: 4,
            cost_per_tool_call_microusd: Some(20),
        }]
    );
    assert_eq!(
        report.by_agent,
        [CostBreakdownRow {
            label: "agent://acme.example/bot".into(),
            calls: 4,
            total_cost_microusd: 100,
            total_tool_calls: 0,
            tool_calls_known_rows: 0,
            cost_per_tool_call_microusd: None,
        }],
        "no known tool calls is no rate, never a rate of zero"
    );
    assert_eq!(
        recorded_args(&sidecar(&bin, "env")),
        [dir.display().to_string()]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_sql_error_on_stderr_is_a_failure_even_when_the_tool_exits_zero() {
    let dir = scratch_dir("cost-fail");
    let quirk = script(
        &dir,
        "quirk",
        "echo 'sql error: no table calls' >&2\nexit 0\n",
    );
    match retry_busy(|| TokenfuseClient::new(&quirk).cost_per_action(&dir)) {
        Err(TokenfuseError::Cli {
            command,
            code,
            stderr,
        }) => assert_eq!(
            (command, code, stderr.as_str()),
            ("sql", 0, "sql error: no table calls")
        ),
        other => panic!("an exit-0 sql error must not read as zero rows, got {other:?}"),
    }
    let crashed = script(&dir, "crashed", "echo partial\necho crash >&2\nexit 101\n");
    match retry_busy(|| TokenfuseClient::new(&crashed).cost_per_action(&dir)) {
        Err(TokenfuseError::Cli {
            command,
            code,
            stderr,
        }) => assert_eq!((command, code, stderr.as_str()), ("sql", 101, "crash")),
        other => panic!("expected a Cli error, got {other:?}"),
    }
    // A readable but empty trace prints an empty table: zero rows, no error.
    let empty = script(&dir, "empty", "printf '++\\n++\\n'\n");
    let report = retry_busy(|| TokenfuseClient::new(&empty).cost_per_action(&dir)).expect("empty");
    assert!(report.by_model.is_empty() && report.by_agent.is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

// ---- Qryx -------------------------------------------------------------------

const QRYX: &str = r##"printf '%s\n' "$@" > "$0.args"
case "$3" in
  ncsc) cat <<'EOF'
{"standard":"NCSC PQC migration timeline (2028/2031/2035)","generatedAt":"2026-11-01T00:00:00Z","root":"/src","discovery2028":{"verdict":"at-risk","coverageBySource":{"code":3},"totalInventoried":3,"quantumVulnerableCount":2,"migrationPlanExists":false,"quantumVulnerableFindings":null},"highestPriority2031":{"verdict":"not-started","count":1,"migratedCount":0,"remainingCount":1,"findings":[{"algorithm":"RSA-2048","type":"public-key","severity":"high","occurrences":2,"locations":["a.go:1"],"externallyFacing":true,"longLivedData":false,"planned":false}]},"fullMigration2035":{"verdict":"not-started","count":2,"findings":null}}
EOF
  ;;
  cbom) cat <<'EOF'
{"bomFormat":"CycloneDX","specVersion":"1.6","components":[]}
EOF
  ;;
  evidence) cat <<'EOF'
{"tool":"qryx","version":"1.2.3","standard":"CNSA 2.0","generatedAt":"2026-11-01T00:00:00Z","root":"/src","summary":{"compliant":3,"nonCompliant":1,"issues":1,"total":4,"scorePct":75,"bySeverity":{"high":1}},"assets":[{"name":"a"}],"digest":"sha256:00ff","signature":{"alg":"ml-dsa-65","value":"c2ln","publicKey":"cGs="}}
EOF
  ;;
esac
"##;

#[test]
fn qryx_puts_its_flags_before_the_target_and_parses_every_format() {
    let dir = scratch_dir("qryx");
    let bin = script(&dir, "qryx", QRYX);
    let q = QryxClient::new(&bin);
    let target = Path::new("/src");
    let key = Path::new("/keys/mldsa.pem");
    let args = || recorded_args(&sidecar(&bin, "args"));

    let ncsc = retry_busy(|| q.scan_ncsc(target)).expect("ncsc");
    assert_eq!(args(), ["scan", "--format", "ncsc", "--", "/src"]);
    assert_eq!(ncsc.discovery_2028.verdict, "at-risk");
    assert!(
        ncsc.discovery_2028.quantum_vulnerable_findings.is_empty(),
        "a Go null list reads as empty"
    );
    assert_eq!(
        ncsc.highest_priority_2031.findings[0].asset_type,
        "public-key"
    );
    assert!(ncsc.full_migration_2035.findings.is_empty());

    let cbom = retry_busy(|| q.scan_cbom(target)).expect("cbom");
    assert_eq!(cbom["specVersion"], "1.6");
    let raw = retry_busy(|| q.scan_cbom_raw(target)).expect("cbom raw");
    assert_eq!(
        raw, b"{\"bomFormat\":\"CycloneDX\",\"specVersion\":\"1.6\",\"components\":[]}\n",
        "the raw form is the tool's bytes, unparsed"
    );

    let signed = retry_busy(|| q.scan_evidence(target, Some(key))).expect("evidence");
    assert_eq!(
        args(),
        [
            "scan",
            "--format",
            "evidence",
            "--sign-key",
            "/keys/mldsa.pem",
            "--",
            "/src"
        ]
    );
    assert_eq!(signed.summary.score_pct, 75);
    assert_eq!(
        signed.signature.as_ref().map(|s| s.alg.as_str()),
        Some("ml-dsa-65")
    );
    retry_busy(|| q.scan_evidence(target, None)).expect("unsigned evidence");
    assert_eq!(args(), ["scan", "--format", "evidence", "--", "/src"]);

    let raw = retry_busy(|| q.scan_evidence_raw(target, Some(key))).expect("raw evidence");
    assert!(raw.starts_with(b"{\"tool\":\"qryx\""));
    assert_eq!(args()[3], "--sign-key");
    retry_busy(|| q.scan_evidence_raw(target, None)).expect("raw unsigned");
    assert_eq!(args(), ["scan", "--format", "evidence", "--", "/src"]);

    let agents = retry_busy(|| q.agents_evidence(target)).expect("agents");
    assert_eq!(args(), ["agents", "--format", "evidence", "--", "/src"]);
    assert_eq!(agents.digest, "sha256:00ff");
    std::fs::remove_dir_all(&dir).ok();
}

/// `tests/fixtures/qryx-1.3.0-ncsc.json` is what qryx 1.3.0 printed for a
/// one-file target. Its migrated count is `null`, "not measured".
#[test]
fn the_ncsc_report_of_the_bundled_qryx_reads_and_keeps_an_unmeasured_count_null() {
    let dir = scratch_dir("qryx-130");
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/qryx-1.3.0-ncsc.json"
    );
    let bin = script(&dir, "qryx", &format!("cat '{fixture}'\n"));
    let read = retry_busy(|| QryxClient::new(&bin).scan_ncsc(Path::new("/src")));
    assert!(read.is_ok(), "the report must read: {read:?}");
    // What the web side receives.
    let sent = serde_json::to_value(read.expect("read")).expect("json");
    let p = &sent["highestPriority2031"];
    assert_eq!(p["migratedCount"], serde_json::Value::Null);
    assert_eq!(p["migratedMeasured"], false);
    assert!(
        p["migratedBasis"]
            .as_str()
            .is_some_and(|b| b.starts_with("not measured: no --baseline")),
        "qryx's reason travels with it: {p}"
    );
    assert_eq!(sent["fullMigration2035"]["count"], 1);
    std::fs::remove_dir_all(&dir).ok();
}

/// A target is the operator's text, so qryx can be sent into a tree that never
/// ends. The run is stopped, the process is gone, and nobody reads a verdict.
#[test]
fn a_qryx_that_does_not_finish_is_stopped_and_gives_no_verdict() {
    let dir = scratch_dir("qryx-hangs");
    let bin = script(&dir, "qryx", "echo $$ > \"$0.pid\"\nexec sleep 30\n");
    let q = QryxClient::new(&bin).with_timeout(Duration::from_secs(2));
    let gone = || {
        let pid = std::fs::read_to_string(sidecar(&bin, "pid")).expect("the stand-in ran");
        !std::process::Command::new("/bin/sh")
            .args(["-c", &format!("kill -0 {} 2>/dev/null", pid.trim())])
            .status()
            .expect("sh")
            .success()
    };

    let began = Instant::now();
    let scan = retry_busy(|| q.scan_ncsc(Path::new("/src")));
    assert!(
        began.elapsed() < Duration::from_secs(15),
        "the scan was not stopped"
    );
    assert!(
        matches!(scan, Err(QryxError::Stopped(Stopped::Late { .. }))),
        "{scan:?}"
    );
    assert!(gone(), "the process outlived the answer");

    let check = retry_busy(|| q.verify_evidence(Path::new("/e.json"), Some("sha256:00")));
    assert!(
        matches!(check, Err(QryxError::Stopped(Stopped::Late { .. }))),
        "{check:?}"
    );
    assert!(gone(), "the process outlived the answer");
    std::fs::remove_dir_all(&dir).ok();
}

/// A process the tool leaves behind can hold its output open for ever.
#[test]
fn a_qryx_that_leaves_its_output_open_is_not_waited_for() {
    let dir = scratch_dir("qryx-open");
    let bin = script(&dir, "qryx", "sleep 30 &\nprintf '{}'\n");
    let q = QryxClient::new(&bin).with_timeout(Duration::from_secs(2));
    let began = Instant::now();
    let scan = retry_busy(|| q.scan_cbom(Path::new("/src")));
    assert!(
        began.elapsed() < Duration::from_secs(15),
        "it was waited for"
    );
    assert!(
        matches!(scan, Err(QryxError::Stopped(Stopped::Late { .. }))),
        "{scan:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// The limit is on processes, so it counts a run for as long as it runs.
#[test]
fn a_qryx_run_past_the_number_allowed_is_refused_and_starts_nothing() {
    let dir = scratch_dir("qryx-busy");
    let slow = script(&dir, "slow", "exec sleep 30\n");
    let quick = script(&dir, "quick", ": > \"$0.ran\"\nprintf '{}'\n");
    let slots = Slots::new(1);
    let client = |bin: &Path| QryxClient::new(bin).with_slots(slots.clone());

    let first = client(&slow).with_timeout(Duration::from_secs(3));
    let running = std::thread::spawn(move || retry_busy(|| first.scan_cbom(Path::new("/src"))));
    let until = Instant::now() + Duration::from_secs(10);
    while slots.in_use() == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    let second = client(&quick).scan_cbom(Path::new("/src"));
    match &second {
        Err(e @ QryxError::Stopped(Stopped::Busy { limit: 1 })) => assert!(
            e.to_string().contains("try again when one has finished"),
            "{e}"
        ),
        other => panic!("a second run must be refused, got {other:?}"),
    }
    assert!(
        !sidecar(&quick, "ran").exists(),
        "a refused run started qryx"
    );

    let first = running.join().expect("the first run");
    assert!(
        matches!(first, Err(QryxError::Stopped(Stopped::Late { .. }))),
        "{first:?}"
    );
    assert_eq!(slots.in_use(), 0, "the place comes back when the run ends");
    retry_busy(|| client(&quick).scan_cbom(Path::new("/src"))).expect("a place is free");
    std::fs::remove_dir_all(&dir).ok();
}

/// Every client that runs a tool runs it under a limit of its own.
#[test]
fn a_tool_that_does_not_finish_is_stopped_whoever_runs_it() {
    let dir = scratch_dir("tools-late");
    let slow = script(&dir, "slow", "exec sleep 30\n");
    let limit = Duration::from_secs(1);
    let started = Instant::now();

    let tokenfuse = TokenfuseClient::new(&slow).with_timeout(limit);
    let mockryx = MockryxClient::new(&slow).with_timeout(limit);
    let drill = || mockryx.run(&dir, "http://127.0.0.1:9", None, false, None);
    let answers = [
        retry_busy(|| tokenfuse.savings(&dir).map(|_| ())).map_err(|e| e.to_string()),
        retry_busy(|| tokenfuse.cost_per_action(&dir).map(|_| ())).map_err(|e| e.to_string()),
        retry_busy(|| tokenfuse.focus_export(&dir, None, None).map(|_| ()))
            .map_err(|e| e.to_string()),
        retry_busy(|| drill().map(|_| ())).map_err(|e| e.to_string()),
    ];
    for (answer, tool) in answers
        .iter()
        .zip(["tokenfuse", "tokenfuse", "tokenfuse", "mockryx"])
    {
        let expected = format!("{tool} did not finish in 1s and was stopped");
        assert_eq!(answer.as_ref().unwrap_err(), &expected);
    }
    assert!(started.elapsed() < Duration::from_secs(20), "waited for");
    std::fs::remove_dir_all(&dir).ok();
}

/// A report the console will not hold is refused, not cut short and read.
#[test]
fn a_qryx_answer_with_no_measure_is_refused() {
    let dir = scratch_dir("qryx-huge");
    let bin = script(&dir, "qryx", "head -c 70000000 /dev/zero\n");
    let q = QryxClient::new(&bin).with_timeout(Duration::from_secs(60));
    let raw = retry_busy(|| q.scan_cbom_raw(Path::new("/src")));
    assert!(
        matches!(raw, Err(QryxError::Stopped(Stopped::TooLong { mib: 64 }))),
        "{:?}",
        raw.map(|b| b.len())
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// More than a pipe holds, on both streams, arrives whole.
#[test]
fn a_long_qryx_answer_arrives_whole() {
    let dir = scratch_dir("qryx-long");
    let bin = script(
        &dir,
        "qryx",
        "head -c 300000 /dev/zero | tr '\\0' e >&2\nhead -c 300000 /dev/zero | tr '\\0' o\n",
    );
    let q = QryxClient::new(&bin).with_timeout(Duration::from_secs(20));
    let raw = retry_busy(|| q.scan_cbom_raw(Path::new("/src"))).expect("the whole answer");
    assert_eq!(raw.len(), 300_000);
    assert!(raw.iter().all(|b| *b == b'o'), "stdout alone");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_qryx_failure_or_unreadable_output_is_an_error_never_an_empty_report() {
    let dir = scratch_dir("qryx-fail");
    let failing = script(&dir, "fails", "echo 'scan root missing' >&2\nexit 1\n");
    match retry_busy(|| QryxClient::new(&failing).scan_ncsc(Path::new("/nope"))) {
        Err(QryxError::Cli { code, stderr }) => {
            assert_eq!((code, stderr.as_str()), (1, "scan root missing"));
        }
        other => panic!("expected a Cli error, got {other:?}"),
    }
    assert!(matches!(
        retry_busy(|| QryxClient::new(&failing).scan_cbom_raw(Path::new("/nope"))),
        Err(QryxError::Cli { code: 1, .. })
    ));
    let garbage = script(&dir, "garbage", "echo 'not json'\n");
    assert!(matches!(
        retry_busy(|| QryxClient::new(&garbage).scan_evidence(Path::new("/src"), None)),
        Err(QryxError::Json(_))
    ));
    assert!(matches!(
        QryxClient::new(dir.join("absent")).scan_cbom(Path::new("/src")),
        Err(QryxError::Spawn { .. })
    ));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn verify_evidence_reads_the_exit_code_as_the_verdict() {
    let dir = scratch_dir("qryx-verify");
    let bin = script(
        &dir,
        "qryx",
        "printf '%s\\n' \"$@\" > \"$0.args\"\n\
         for f; do :; done\n\
         if [ \"$f\" = \"/good.json\" ]; then echo 'evidence: VERIFIED (ml-dsa-65, signed by the expected key sha256:0123456789abcdef)'; exit 0; fi\n\
         echo 'evidence: digest mismatch' >&2\nexit 1\n",
    );
    let q = QryxClient::new(&bin);
    let good = retry_busy(|| {
        q.verify_evidence(Path::new("/good.json"), Some(" sha256:0123456789abcdef "))
    })
    .expect("verdict");
    assert_eq!(
        std::fs::read_to_string(dir.join("qryx.args")).expect("args"),
        "verify-evidence\n--signer\nsha256:0123456789abcdef\n--\n/good.json\n",
        "qryx is given the key the operator named, before the file"
    );
    assert!(good.verified);
    assert!(!good.signer_unchecked);
    assert_eq!(
        good.message,
        "evidence: VERIFIED (ml-dsa-65, signed by the expected key sha256:0123456789abcdef)"
    );
    let bad =
        retry_busy(|| q.verify_evidence(Path::new("/bad.json"), Some("sha256:0123456789abcdef")))
            .expect("verdict");
    assert!(!bad.verified, "a nonzero exit is a 'not verified' answer");
    assert!(!bad.signer_unchecked, "a refused file is refused");
    assert_eq!(
        bad.message, "evidence: digest mismatch",
        "the reason comes from stderr when stdout is empty"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// With no key named, qryx answers only whether the file is consistent: exit 4
/// since 1.3.0, exit 0 before it. Neither is a verified file, and neither is a
/// refused one. A file qryx refuses stays refused.
#[test]
fn a_file_checked_against_no_key_is_never_verified() {
    let dir = scratch_dir("qryx-unpinned");
    for (name, exit) in [("qryx-1.2", 0), ("qryx-1.3", 4)] {
        let bin = script(
            &dir,
            name,
            &format!(
                "printf '%s\\n' \"$@\" > \"$0.args\"\n\
                 echo 'evidence: not verified: no signer pinned.'\nexit {exit}\n"
            ),
        );
        let q = QryxClient::new(&bin);
        for signer in [None, Some(""), Some("  ")] {
            let o =
                retry_busy(|| q.verify_evidence(Path::new("/e.json"), signer)).expect("verdict");
            assert!(
                !o.verified,
                "{name} {signer:?}: no key named, so not verified"
            );
            assert!(
                o.signer_unchecked,
                "{name} {signer:?}: consistent, signer not checked"
            );
            assert_eq!(o.message, "evidence: not verified: no signer pinned.");
            assert_eq!(
                std::fs::read_to_string(dir.join(format!("{name}.args"))).expect("args"),
                "verify-evidence\n--\n/e.json\n",
                "a blank key is not passed as a key"
            );
        }
    }
    let refuses = script(&dir, "refuses", "echo 'digest mismatch' >&2\nexit 1\n");
    let o = retry_busy(|| QryxClient::new(&refuses).verify_evidence(Path::new("/e.json"), None))
        .expect("verdict");
    assert!(!o.verified);
    assert!(
        !o.signer_unchecked,
        "a refused file is not a consistent one"
    );
    // Exit 4 with a key named is no answer about that key: refused, not unchecked.
    let four = script(&dir, "four", "echo 'odd'\nexit 4\n");
    let o = retry_busy(|| {
        QryxClient::new(&four).verify_evidence(Path::new("/e.json"), Some("sha256:00"))
    })
    .expect("verdict");
    assert!(!o.verified && !o.signer_unchecked);
    std::fs::remove_dir_all(&dir).ok();
}

/// VERIFIED needs qryx's own verdict line about the key that was named, not
/// only exit 0. A process that dies or answers another code is neither a pass
/// nor a consistent file.
#[test]
fn an_exit_without_the_verdict_on_the_named_key_is_no_pass() {
    let dir = scratch_dir("qryx-odd");
    let key = "sha256:0123456789abcdef";
    let cases = [
        ("silent", "exit 0\n".to_string()),
        ("wrapper", format!("echo 'ok {key}'\nexit 0\n")),
        (
            "another-line",
            format!("echo 'evidence: not verified (signed by the expected key {key})'\nexit 0\n"),
        ),
        (
            "other-key",
            "echo 'evidence: VERIFIED (ed25519, signed by the expected key sha256:ffff)'\n".into(),
        ),
        (
            "says-so-but-fails",
            format!(
                "echo 'evidence: VERIFIED (ed25519, signed by the expected key {key})'\nexit 1\n"
            ),
        ),
        ("killed", "kill -9 $$\n".to_string()),
        ("two", "exit 2\n".to_string()),
    ];
    for (name, body) in &cases {
        let q = QryxClient::new(script(&dir, name, body));
        let o = retry_busy(|| q.verify_evidence(Path::new("/e.json"), Some(key))).expect("verdict");
        assert!(
            !o.verified,
            "{name}: no verdict on the named key, so no pass"
        );
        assert!(!o.signer_unchecked, "{name}: a key was named");
    }
    for name in ["killed", "two"] {
        let q = QryxClient::new(dir.join(name));
        let o = retry_busy(|| q.verify_evidence(Path::new("/e.json"), None)).expect("verdict");
        assert!(
            !o.verified && !o.signer_unchecked,
            "{name}: qryx found nothing consistent"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

// ---- idryx --------------------------------------------------------------------

const IDRYX: &str = r##"printf '%s\n' "$@" > "$0.args"
if [ "$1" = "detect" ]; then cat <<'EOF'
[{"detector":"privileged_unused","identity":"agent://acme.example/bot","severity":"high","time":"2026-11-01T00:00:00Z","summary":"admin never used"}]
EOF
exit 0
fi
printf '{"bomFormat":"CycloneDX"}'
"##;

#[test]
fn idryx_detect_and_bom_pass_every_load_and_read_the_answer() {
    let dir = scratch_dir("idryx");
    let bin = script(&dir, "idryx", IDRYX);
    let loads = [
        ("tokenfuse", "/bus/tokenfuse.ndjson"),
        ("wardryx", "/bus/wardryx.ndjson"),
    ];
    let alerts = retry_busy(|| IdryxClient::rescan(&bin, &loads, "medium")).expect("detect");
    assert_eq!(
        alerts,
        [IdryxAlert {
            detector: "privileged_unused".into(),
            identity: "agent://acme.example/bot".into(),
            severity: "high".into(),
            time: "2026-11-01T00:00:00Z".into(),
            summary: "admin never used".into(),
        }]
    );
    assert_eq!(
        recorded_args(&sidecar(&bin, "args")),
        [
            "detect",
            "--format",
            "json",
            "--min-severity",
            "medium",
            "--load",
            "tokenfuse:/bus/tokenfuse.ndjson",
            "--load",
            "wardryx:/bus/wardryx.ndjson",
        ]
    );

    let bom = retry_busy(|| IdryxClient::agent_bom(&bin, &loads[..1])).expect("bom");
    assert_eq!(bom, b"{\"bomFormat\":\"CycloneDX\"}");
    assert_eq!(
        recorded_args(&sidecar(&bin, "args")),
        [
            "bom",
            "--format",
            "json",
            "--load",
            "tokenfuse:/bus/tokenfuse.ndjson"
        ]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_idryx_cli_failure_names_the_subcommand_and_its_stderr() {
    let dir = scratch_dir("idryx-fail");
    let failing = script(&dir, "fails", "echo 'no bus' >&2\nexit 4\n");
    for (r, sub) in [
        (
            retry_busy(|| IdryxClient::rescan(&failing, &[], "low").map(|_| ())),
            "`idryx detect` exited",
        ),
        (
            retry_busy(|| IdryxClient::agent_bom(&failing, &[]).map(|_| ())),
            "`idryx bom` exited",
        ),
    ] {
        match r {
            Err(IdryxError::Cli(m)) => {
                assert!(m.starts_with(sub), "{m}");
                assert!(m.ends_with("no bus"), "{m}");
            }
            other => panic!("expected a Cli error, got {other:?}"),
        }
    }
    let garbage = script(&dir, "garbage", "echo '{not json'\n");
    assert!(matches!(
        retry_busy(|| IdryxClient::rescan(&garbage, &[], "low")),
        Err(IdryxError::Json(_))
    ));
    match IdryxClient::agent_bom(&dir.join("absent"), &[]) {
        Err(IdryxError::Cli(m)) => assert!(m.starts_with("spawn "), "{m}"),
        other => panic!("expected a spawn failure, got {other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn idryx_http_reads_parse_the_server_shapes_and_refuse_everything_else() {
    let stub = serve(vec![
        (
            "GET /api/identities",
            "200 OK",
            r#"[{"id":"agent://acme.example/bot","type":"agent","privileged":true,"source":"tokenfuse","owner":"user://acme.example/pat","events":3,"alerts":1,"permissions":[{"name":"s3:*","admin":true,"used":false}],"remediation":{"kind":"scope_down","explanation":"unused admin","code":"deny s3:*"}}]"#
                .to_string(),
        ),
        (
            "GET /api/alerts",
            "200 OK",
            r#"[{"detector":"d","identity":"i","severity":"low","time":"t","summary":"s"}]"#
                .to_string(),
        ),
        (
            "GET /api/remediations",
            "200 OK",
            r#"[{"identity":"i","kind":"rotate","explanation":"old key","code":"rotate it"}]"#
                .to_string(),
        ),
        ("GET /healthz", "200 OK", "ok".to_string()),
    ]);
    let c = IdryxClient::new(format!("{}/", stub.base)).expect("client");
    let ids = c.list_identities().await.expect("identities");
    assert_eq!(ids[0].identity_type, "agent");
    assert!(ids[0].permissions[0].admin && !ids[0].permissions[0].used);
    assert_eq!(
        ids[0].remediation.as_ref().map(|r| r.kind.as_str()),
        Some("scope_down")
    );
    assert!(ids[0].rotation.is_none() && ids[0].on_behalf_of.is_empty());
    assert_eq!(c.list_alerts().await.expect("alerts")[0].severity, "low");
    assert_eq!(
        c.list_remediations().await.expect("remediations")[0].created_at,
        "",
        "an absent created_at defaults to empty"
    );
    assert!(c.healthz().await.expect("healthz"));
    let targets: Vec<String> = stub.requests().into_iter().map(|r| r.target).collect();
    assert_eq!(
        targets,
        [
            "/api/identities",
            "/api/alerts",
            "/api/remediations",
            "/healthz"
        ]
    );

    let sick = serve(vec![
        ("GET /healthz", "503 Service Unavailable", String::new()),
        (
            "GET /api/identities",
            "500 Internal Server Error",
            "db locked".to_string(),
        ),
        ("GET /api/alerts", "200 OK", "not json".to_string()),
    ]);
    let c = IdryxClient::new(sick.base.clone()).expect("client");
    assert!(!c.healthz().await.expect("a 503 is an answer: unhealthy"));
    match c.list_identities().await {
        Err(IdryxError::Api { status, body }) => {
            assert_eq!((status, body.as_str()), (500, "db locked"));
        }
        other => panic!("expected Api 500, got {other:?}"),
    }
    assert!(matches!(c.list_alerts().await, Err(IdryxError::Json(_))));
    assert!(matches!(
        IdryxClient::new(closed_base())
            .expect("client")
            .list_remediations()
            .await,
        Err(IdryxError::Transport(_))
    ));
}
