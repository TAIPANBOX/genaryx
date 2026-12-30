//! `IdryxClient::risk` over documents the real `idryx serve` gave
//! (`fixtures/risk`, see its SOURCE), and over the ones it must refuse.

use crate::loopback::{closed_base, serve};
use genaryx_connectors::{IdryxClient, IdryxError, IdryxRiskReport};
use serde_json::{Value, json};

const FULL: &str = include_str!("../fixtures/risk/risk.json");
const PARTIAL: &str = include_str!("../fixtures/risk/risk-partial.json");

async fn read(status: &str, body: String) -> Result<IdryxRiskReport, IdryxError> {
    let stub = serve(vec![("GET /api/risk", status, body)]);
    IdryxClient::new(stub.base.clone())
        .expect("client")
        .risk()
        .await
}

/// The full document with one change made to it.
async fn read_changed(change: impl FnOnce(&mut Value)) -> Result<IdryxRiskReport, IdryxError> {
    let mut doc: Value = serde_json::from_str(FULL).expect("fixture");
    change(&mut doc);
    read("200 OK", doc.to_string()).await
}

fn row_of<'a>(doc: &'a mut Value, level: &str) -> &'a mut Value {
    doc["agents"]
        .as_array_mut()
        .expect("agents")
        .iter_mut()
        .find(|r| r["level"] == level)
        .expect("a row of this level")
}

fn refused(got: Result<IdryxRiskReport, IdryxError>, why: &str) {
    match got {
        Err(IdryxError::Risk(said)) => assert!(said.contains(why), "{said:?} names not {why:?}"),
        other => panic!("expected a refusal naming {why:?}, got {other:?}"),
    }
}

#[tokio::test]
async fn risk_is_carried_as_idryx_gave_it() {
    let report = read("200 OK", FULL.to_string()).await.expect("risk");
    let levels: Vec<(&str, bool)> = report
        .agents
        .iter()
        .map(|r| (r.level.as_str(), r.at_least))
        .collect();
    assert_eq!(
        levels,
        [
            ("critical", false),
            ("high", true),
            ("elevated", true),
            ("elevated", false),
            ("unknown", false),
            ("unknown", false),
            ("baseline", false),
        ]
    );
    assert_eq!(
        report.agents[0].compound,
        ["tainted_agent", "agent_shadow_tool"]
    );
    assert_eq!(report.agents[1].not_observed, ["egress"]);

    let partial = read("200 OK", PARTIAL.to_string()).await.expect("risk");
    assert_eq!(partial.agents[0].not_read, ["egress"]);
    assert_eq!(partial.agents[0].declared_out, ["mcp"]);
    let egress = partial
        .planes
        .iter()
        .find(|p| p.plane == "egress")
        .expect("egress");
    assert_eq!(egress.state, "not_read");
    assert_eq!(egress.why, ["no source of it was loaded"]);
}

#[tokio::test]
async fn a_person_among_the_subjects_with_no_level_goes_no_further() {
    assert!(FULL.contains("ann@acme.example"), "the fixture names one");
    let report = read("200 OK", FULL.to_string()).await.expect("risk");
    let carried = serde_json::to_string(&report).expect("json");
    assert!(!carried.contains("ann@acme.example"));
    assert!(!carried.contains("no_level"));
}

#[tokio::test]
async fn an_idryx_older_than_the_level_is_told_from_a_failure() {
    let stub = serve(vec![]);
    let c = IdryxClient::new(stub.base.clone()).expect("client");
    match c.risk().await {
        Err(e @ IdryxError::NoRiskRoute) => assert!(e.to_string().contains("1.6.0"), "{e}"),
        other => panic!("expected NoRiskRoute, got {other:?}"),
    }
    match read("500 Internal Server Error", "x".repeat(100_000)).await {
        Err(IdryxError::Api { status, body }) => {
            assert_eq!(status, 500);
            assert!(body.len() < 1_000, "{} bytes of an error page", body.len());
        }
        other => panic!("expected Api 500, got {other:?}"),
    }
    assert!(matches!(
        IdryxClient::new(closed_base())
            .expect("client")
            .risk()
            .await,
        Err(IdryxError::Transport(_))
    ));
}

#[tokio::test]
async fn a_document_of_another_schema_is_refused_by_its_name() {
    refused(
        read_changed(|d| d["schema"] = json!("idryx.risk/v2")).await,
        "idryx.risk/v2",
    );
    // The name is a producer's text: written out and cut.
    let long = format!("\u{202e}{}", "v".repeat(5_000));
    match read_changed(|d| d["schema"] = json!(long)).await {
        Err(IdryxError::Risk(said)) => {
            assert!(!said.contains('\u{202e}') && said.len() < 400, "{said}");
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    // A schema of another shape is named as such, not as a missing field.
    refused(
        read(
            "200 OK",
            json!({"schema": "idryx.risk/v9", "rows": []}).to_string(),
        )
        .await,
        "idryx.risk/v9",
    );
}

#[tokio::test]
async fn a_row_with_a_field_missing_is_refused_and_not_read_as_empty() {
    for field in [
        "level",
        "reasons",
        "at_least",
        "not_read",
        "not_observed",
        "declared_out",
        "claimed",
        "compound",
    ] {
        let got = read_changed(|d| {
            row_of(d, "high")
                .as_object_mut()
                .expect("row")
                .remove(field);
        })
        .await;
        assert!(
            matches!(got, Err(IdryxError::Json(_))),
            "{field}: {:?}",
            got.map(|_| "a report")
        );
    }
}

#[tokio::test]
async fn a_baseline_with_something_against_it_is_refused() {
    let gaps: [(&str, Value); 4] = [
        ("not_read", json!(["egress"])),
        ("not_observed", json!(["egress"])),
        ("at_least", json!(true)),
        (
            "reasons",
            json!([{"detector": "d", "severity": "high", "class": "reach",
                    "until": "record", "findings": 1}]),
        ),
    ];
    for (field, value) in gaps {
        refused(
            read_changed(|d| row_of(d, "baseline")[field] = value).await,
            "baseline",
        );
    }
}

#[tokio::test]
async fn two_rows_for_one_agent_are_refused() {
    refused(
        read_changed(|d| {
            let agent = row_of(d, "critical")["agent"].clone();
            row_of(d, "baseline")["agent"] = agent;
        })
        .await,
        "two rows",
    );
}

#[tokio::test]
async fn a_level_this_console_does_not_know_reaches_the_page_as_itself() {
    let report = read_changed(|d| row_of(d, "critical")["level"] = json!("catastrophic"))
        .await
        .expect("risk");
    assert_eq!(report.agents[0].level, "catastrophic");
}

#[tokio::test]
async fn a_document_past_the_limit_is_refused() {
    refused(read("200 OK", " ".repeat((32 << 20) + 1)).await, "MiB");
}
