//! The Money panel's cost of one run (invariant 59), with a stand-in
//! `tokenfuse`: every way it can have no answer is a state of its own, and the
//! published fixture is the copy its source says it is.

use genaryx_api::money::run_cost::{RunCostConfig, RunCostReply, money_run_cost};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn stand_in(tag: &str, body: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("gx-api-runcost-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let bin = dir.join("tokenfuse");
    crate::test_exec::write_executable(&bin, &format!("#!/bin/sh\n{body}"));
    (dir, bin)
}

fn config(bin: &Path, traces: Option<&Path>) -> RunCostConfig {
    RunCostConfig {
        tokenfuse_bin: bin.to_path_buf(),
        trace_dir: traces.map(Path::to_path_buf),
        price_book: None,
    }
}

/// Ask, again while the stand-in was still open for writing elsewhere.
async fn ask(config: RunCostConfig, run: &str) -> serde_json::Value {
    let mut answer = serde_json::Value::Null;
    for _ in 0..50 {
        let reply: RunCostReply = money_run_cost(config.clone(), run.to_string()).await;
        answer = serde_json::to_value(reply).expect("json");
        let detail = answer["detail"].as_str().unwrap_or("").to_lowercase();
        if answer["state"] != "busy" && !detail.contains("text file busy") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    answer
}

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../connectors/tests/fixtures/run-cost"
);

#[tokio::test]
async fn a_run_reads_as_its_components_in_decimal_text() {
    let (dir, bin) = stand_in(
        "ready",
        &format!(
            "case \"$1\" in\n--version) echo 'tokenfuse v1.38.0 (a)';;\n*) cat '{FIXTURE}/expected.json';;\nesac\n"
        ),
    );
    let a = ask(config(&bin, Some(&dir)), "run-components").await;
    assert_eq!(a["state"], "ready", "{a}");
    assert_eq!(a["cost"]["cost_usd"], "0.031539");
    assert_eq!(a["cost"]["components"][0]["key"], "input");
    assert_eq!(a["cost"]["components"][0]["cost_usd"], "0.013637");
    assert_eq!(
        a["cost"]["tool_results_estimate"]["cost_usd_est"],
        "0.004881"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn each_way_of_having_no_answer_is_a_state_of_its_own() {
    let (old_dir, old) = stand_in("old", "echo 'tokenfuse v1.37.0 (a)'\n");
    let a = ask(config(&old, Some(&old_dir)), "r").await;
    assert_eq!(a["state"], "unsupported", "{a}");
    assert_eq!(a["needs"], "1.38.0");
    assert!(a["found"].as_str().unwrap().contains("1.37.0"), "{a}");

    let a = ask(config(&old, None), "r").await;
    assert_eq!(a["state"], "not_configured", "{a}");
    assert!(
        a["missing"]
            .as_str()
            .unwrap()
            .contains("TOKENFUSE_DATA_DIR")
    );

    let a = ask(
        config(Path::new("/nonexistent/tokenfuse"), Some(&old_dir)),
        "r",
    )
    .await;
    assert_eq!(a["state"], "not_configured", "{a}");
    assert!(
        a["missing"].as_str().unwrap().contains("tokenfuse binary"),
        "{a}"
    );

    let (dir, bin) = stand_in(
        "none",
        "case \"$1\" in\n--version) echo 'tokenfuse v1.38.0 (a)';;\n*) echo \"run-cost error: no calls of run 'r' in the trace\" >&2; exit 1;;\nesac\n",
    );
    let a = ask(config(&bin, Some(&dir)), "r").await;
    assert_eq!(a["state"], "not_in_trace", "{a}");
    let a = ask(config(&bin, Some(&dir)), "").await;
    assert_eq!(a["state"], "unavailable", "{a}");
    assert!(a["detail"].as_str().unwrap().contains("run id"), "{a}");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&old_dir).ok();
}

#[test]
fn the_config_reads_the_gateways_own_names_and_blank_is_unset() {
    let set = RunCostConfig::from_vars(|n| match n {
        "TOKENFUSE_DATA_DIR" => Some(" /traces ".to_string()),
        "TOKENFUSE_PRICE_BOOK" => Some("/prices.json".to_string()),
        _ => None,
    });
    assert_eq!(set.trace_dir.as_deref(), Some(Path::new("/traces")));
    assert_eq!(set.price_book.as_deref(), Some(Path::new("/prices.json")));
    assert_eq!(set.tokenfuse_bin, Path::new("tokenfuse"));
    let blank = RunCostConfig::from_vars(|_| Some("  ".to_string()));
    assert_eq!((blank.trace_dir, blank.price_book), (None, None));
}

#[test]
fn the_fixture_copy_is_the_files_its_hashes_name() {
    let sums = std::fs::read_to_string(format!("{FIXTURE}/SHA256SUMS")).expect("sums");
    assert_eq!(sums.lines().count(), 5);
    for line in sums.lines() {
        let (want, name) = line.split_once("  ").expect("hash and name");
        let bytes = std::fs::read(format!("{FIXTURE}/{name}")).expect(name);
        let got: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(got, want, "{name}");
    }
}
