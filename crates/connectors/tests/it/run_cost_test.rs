//! What one run cost, read from `tokenfuse run-cost --json` (invariant 59): the
//! published fixture, the refusal of an answer whose figures disagree, and the
//! process around the command with a stand-in `tokenfuse`: the version is asked
//! for first, the run id is an argument of its own, and a child is bounded.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use genaryx_connectors::bounded::Stopped;
use genaryx_connectors::slots::Slots;
use genaryx_connectors::{RunCost, RunCostError, TokenfuseClient, TokenfuseError, parse_run_cost};

use crate::stand_in::{recorded_args, retry_busy, scratch_dir, script};

const EXPECTED: &str = include_str!("../fixtures/run-cost/expected.json");
const GAPS: &str = include_str!("../fixtures/run-cost/expected-gaps.json");
const NO_ESTIMATE: &str = include_str!("../fixtures/run-cost/expected-no-estimate.json");

fn parsed(text: &str, run: &str) -> RunCost {
    parse_run_cost(text.as_bytes(), run).expect("the published fixture parses")
}

fn component<'a>(cost: &'a RunCost, key: &str) -> (&'a str, Option<u64>) {
    let c = cost
        .components
        .iter()
        .find(|c| c.key == key)
        .unwrap_or_else(|| panic!("no component {key}: {:?}", cost.components));
    (c.cost_usd.as_str(), c.tokens)
}

#[test]
fn run_cost_parses_the_published_fixture() {
    let cost = parsed(EXPECTED, "run-components");
    assert_eq!(cost.cost_usd, "0.031539");
    assert_eq!((cost.calls, cost.sent_calls, cost.cache_hits), (6, 4, 1));
    assert_eq!((cost.blocked_calls, cost.guardrail_charges), (1, 1));
    assert_eq!(cost.price_row_missing_calls, 0);
    let keys: Vec<&str> = cost.components.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "input",
            "cache_read",
            "cache_write_5m",
            "cache_write_1h",
            "input_cache_unknown",
            "output",
            "unmetered",
            "guardrail"
        ]
    );
    assert_eq!(component(&cost, "input"), ("0.013637", Some(6731)));
    assert_eq!(component(&cost, "cache_write_5m"), ("0.003870", Some(3096)));
    assert_eq!(component(&cost, "unmetered"), ("0.000000", None));
    let est = cost.tool_results_estimate.as_ref().expect("an estimate");
    assert_eq!(est.cost_usd_est.as_deref(), Some("0.004881"));
    assert_eq!(
        (est.new_tokens_est, est.resent_tokens_est),
        (Some(3100), Some(1500))
    );
    assert_eq!(
        (est.measured_calls, est.sent_calls, est.priced_calls),
        (3, 4, 3)
    );
    let steps: Vec<(u64, &str, Option<u64>, Option<u64>)> = cost
        .steps
        .iter()
        .map(|s| {
            (
                s.step,
                s.cost_usd.as_str(),
                s.new_tokens_est,
                s.resent_tokens_est,
            )
        })
        .collect();
    assert_eq!(
        steps,
        [
            (1, "0.008658", Some(0), Some(0)),
            (2, "0.004056", Some(1500), Some(0)),
            (3, "0.000000", None, None),
            (4, "0.015575", Some(1600), Some(1500)),
            (5, "0.000000", None, None),
            (6, "0.003250", None, None),
        ]
    );
}

#[test]
fn an_unknown_estimate_stays_unknown_and_a_missing_price_row_is_counted() {
    let none = parsed(NO_ESTIMATE, "run-no-estimate");
    let est = none.tool_results_estimate.as_ref().expect("coverage");
    assert_eq!(
        (&est.cost_usd_est, est.tokens_est, est.new_tokens_est),
        (&None, None, None)
    );
    assert_eq!((est.measured_calls, est.sent_calls), (0, 3));

    let gaps = parsed(GAPS, "run-gaps");
    assert_eq!(gaps.price_row_missing_calls, 1);
    assert_eq!(gaps.fallback_priced_calls, 1);
    let est = gaps.tool_results_estimate.as_ref().expect("an estimate");
    assert_eq!((&est.cost_usd_est, est.tokens_est), (&None, Some(700)));
}

fn edited(f: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut v: serde_json::Value = serde_json::from_str(EXPECTED).expect("json");
    f(&mut v);
    v.to_string()
}

#[test]
fn an_answer_whose_figures_do_not_add_up_or_name_another_run_is_refused() {
    let cases = [
        edited(|v| v["components"]["input"]["cost_microusd"] = 13638.into()),
        edited(|v| v["cost_microusd"] = 31540.into()),
        edited(|v| v["steps"][0]["components"]["output"]["cost_microusd"] = 1.into()),
        edited(|v| {
            v["steps"].as_array_mut().expect("steps").pop();
        }),
        edited(|v| v["run_id"] = "run-other".into()),
        edited(|v| v["schema"] = "taipanbox.dev/tokenfuse-run-cost/v2".into()),
        edited(|v| v["schema_version"] = 2.into()),
        edited(|v| v["components"]["input"]["cost_microusd"] = 13637.5.into()),
        "tokenfuse gateway listening".to_string(),
    ];
    for (n, text) in cases.iter().enumerate() {
        match parse_run_cost(text.as_bytes(), "run-components") {
            Err(RunCostError::Unreadable(why)) => assert_ne!(why, "scaffold", "case {n}"),
            other => panic!("case {n} must be refused, got {other:?}"),
        }
    }
}

#[test]
fn a_component_the_gateway_did_not_give_is_not_in_the_answer() {
    let text = edited(|v| {
        // A component that is all zero, taken out: the sums still hold.
        v["components"]
            .as_object_mut()
            .expect("components")
            .remove("input_cache_unknown");
        v.as_object_mut()
            .expect("run")
            .remove("tool_results_estimate");
    });
    let cost = parsed(&text, "run-components");
    assert!(
        !cost
            .components
            .iter()
            .any(|c| c.key == "input_cache_unknown"),
        "{:?}",
        cost.components
    );
    assert_eq!(cost.components.len(), 7);
    assert_eq!(cost.tool_results_estimate, None);
}

// ---- the process ------------------------------------------------------------

/// A stand-in `tokenfuse` that says `version` and answers `run-cost` with
/// `$0.json`. Anything else is what an old gateway does: it starts serving, and
/// leaves `$0.served` to say so.
fn stand_in(dir: &Path, version: &str, run_cost: &str) -> PathBuf {
    script(
        dir,
        "tokenfuse",
        &format!(
            r#"case "$1" in
--version) echo "{version}" ;;
run-cost)
  printf '%s\n' "$@" > "$0.args"
  env > "$0.env"
  {run_cost}
  ;;
*) : > "$0.served"; sleep 30 ;;
esac
"#
        ),
    )
}

fn sidecar(bin: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}.{ext}", bin.display()))
}

fn ask(
    client: &TokenfuseClient,
    traces: &Path,
    run: &str,
    book: Option<&Path>,
) -> Result<RunCost, RunCostError> {
    retry_busy(|| client.run_cost(traces, run, book))
}

#[test]
fn run_cost_is_run_only_after_the_version_says_it_has_it() {
    let dir = scratch_dir("rc-old");
    for (n, version) in [
        "tokenfuse v1.37.0 (abc1234)",
        "tokenfuse 1.37.9 (abc1234)",
        "tokenfuse 0.0.1-dev (dev)",
        "tokenfuse v1.38.0-rc1 (abc1234)",
        "",
        "starting the gateway",
    ]
    .into_iter()
    .enumerate()
    {
        let sub = dir.join(n.to_string());
        std::fs::create_dir_all(&sub).expect("dir");
        let bin = stand_in(&sub, version, r#"cat "$0.json""#);
        let got = ask(&TokenfuseClient::new(&bin), &sub, "run-components", None);
        assert!(
            matches!(got, Err(RunCostError::Unsupported { .. })),
            "{version:?}: {got:?}"
        );
        assert!(
            !sidecar(&bin, "args").exists() && !sidecar(&bin, "served").exists(),
            "{version:?}: run-cost was run"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_newer_gateway_is_asked_with_the_run_id_as_an_argument_of_its_own() {
    let dir = scratch_dir("rc-args");
    let bin = stand_in(&dir, "tokenfuse v1.38.0 (abc1234)", r#"cat "$0.json""#);
    let book = dir.join("prices.json");
    let marker = dir.join("shell-ran");
    let traces = dir.join("traces");
    let client = TokenfuseClient::new(&bin);
    for run in [
        format!("--traces /etc; : > '{}'", marker.display()),
        "-rf".to_string(),
        format!("$(: > '{}') `id`", marker.display()),
    ] {
        let text = edited(|v| v["run_id"] = run.clone().into());
        std::fs::write(sidecar(&bin, "json"), text).expect("answer");
        let cost = ask(&client, &traces, &run, Some(&book)).expect("an answer");
        assert_eq!(cost.run_id, run);
        assert_eq!(
            recorded_args(&sidecar(&bin, "args")),
            [
                "run-cost",
                "--traces",
                &traces.display().to_string(),
                "--run",
                run.as_str(),
                "--json"
            ]
        );
        assert!(!marker.exists(), "a shell read the run id");
    }
    // The child sees the price book and nothing of the console's environment.
    let env = std::fs::read_to_string(sidecar(&bin, "env")).expect("env");
    assert!(
        env.contains(&format!("TOKENFUSE_PRICE_BOOK={}\n", book.display())),
        "{env}"
    );
    assert!(env.contains("TOKENFUSE_ADDR=127.0.0.1:0\n"), "{env}");
    assert!(!env.lines().any(|l| l.starts_with("HOME=")), "{env}");
    assert!(matches!(
        ask(&client, &traces, "", None),
        Err(RunCostError::EmptyRun)
    ));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_run_the_trace_does_not_hold_and_a_failed_read_are_not_an_empty_answer() {
    let dir = scratch_dir("rc-fail");
    let bin = stand_in(
        &dir,
        "tokenfuse v1.39.0 (abc1234)",
        r#"echo "run-cost error: $(cat "$0.err")" >&2; exit 1"#,
    );
    let client = TokenfuseClient::new(&bin);
    std::fs::write(
        sidecar(&bin, "err"),
        "no calls of run 'r' in the trace at '/t'",
    )
    .expect("err");
    assert!(matches!(
        ask(&client, &dir, "r", None),
        Err(RunCostError::NotInTrace)
    ));
    std::fs::write(sidecar(&bin, "err"), "could not read traces at '/t': nope").expect("err");
    match ask(&client, &dir, "r", None) {
        Err(RunCostError::Failed { code, stderr }) => {
            assert_eq!(code, 1);
            assert!(stderr.contains("could not read traces"), "{stderr}");
        }
        other => panic!("{other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_hung_child_is_killed_at_its_time_limit() {
    let dir = scratch_dir("rc-hang");
    let left = dir.join("outlived");
    // The version question hangs: an old gateway with no `--version` that starts.
    let hang = format!("(sleep 2; : > '{}') & wait", left.display());
    let silent = script(&dir, "tokenfuse-silent", &hang);
    // `run-cost` itself hangs.
    let sub = dir.join("late");
    std::fs::create_dir_all(&sub).expect("dir");
    let late = stand_in(&sub, "tokenfuse v1.38.0 (a)", &hang);
    for bin in [silent, late] {
        let client = TokenfuseClient::new(&bin).with_timeout(Duration::from_millis(300));
        let started = Instant::now();
        let got = ask(&client, &dir, "r", None);
        assert!(
            matches!(
                got,
                Err(RunCostError::Tool(TokenfuseError::Stopped(
                    Stopped::Late { .. }
                )))
            ),
            "{got:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "it was waited for"
        );
    }
    std::thread::sleep(Duration::from_secs(3));
    assert!(!left.exists(), "what the tool started was still running");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_full_set_of_places_starts_nothing() {
    let dir = scratch_dir("rc-busy");
    let bin = stand_in(&dir, "tokenfuse v1.38.0 (a)", "exit 0");
    let client = TokenfuseClient::new(&bin).with_run_cost_slots(Slots::new(0));
    let got = client.run_cost(&dir, "r", None);
    assert!(
        matches!(
            got,
            Err(RunCostError::Tool(TokenfuseError::Stopped(Stopped::Busy {
                limit: 0
            })))
        ),
        "{got:?}"
    );
    assert!(!sidecar(&bin, "args").exists());
    std::fs::remove_dir_all(&dir).ok();
}
