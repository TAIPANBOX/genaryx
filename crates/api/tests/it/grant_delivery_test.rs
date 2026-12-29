//! A grant wardryx keeps for the agent's repeat of the call (CLAUDE.md
//! invariant 46): what wardryx says of it reaches the browser and never a
//! token, and a waiting grant can be taken back.

use crate::cloud_stub::{spawn_cloud, spawn_recording_cloud};
use genaryx_api::console_actor::{ConsoleSignature, with_signature};
use genaryx_api::policy::PolicyState;
use genaryx_api::policy::approver::ApproverKey;
use genaryx_api::policy::commands::{
    DecisionDto, PolicyError, policy_cancel_grant, policy_decide_approval, policy_list_approvals,
};
use genaryx_api::policy::env::EnvSource;
use genaryx_api::policy::state::{BusHandle, PolicyClient, PolicyInner};
use genaryx_connectors::WardryxClient;
use genaryx_signing::SoftwareSigner;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const APPROVAL: &str = "ap_0123456789abcdef";
const DECIDE_ROUTE: &str = "/v1/approvals/ap_0123456789abcdef/decide";
const CANCEL_ROUTE: &str = "/v1/approvals/ap_0123456789abcdef/cancel-grant";
const RAW: &str = "invented-claims-segment.invented-signature-segment";

fn scratch() -> (PathBuf, BusHandle) {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "genaryx-grant-delivery-itest-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let bus = BusHandle::from_dirs(&dir, &dir);
    (dir, bus)
}

async fn policy_at(base: &str, bus: Option<BusHandle>) -> PolicyState {
    let state = PolicyState::pending();
    *state.inner.lock().await = PolicyInner::Ready(PolicyClient {
        client: Arc::new(WardryxClient::new(base, "test-token").expect("wardryx client")),
        source: EnvSource::EnvFallback,
        wardryx_url: base.to_string(),
        org_domain: "wardryx.local".to_string(),
        operator: "user://wardryx.local/test".to_string(),
        host: "test".to_string(),
        sig_alg: "none",
        sig_fpr: "bearer-admin",
        bus,
    });
    state
}

fn kept(state: &str) -> Value {
    json!({"delivery": "retry", "state": state, "expires_at": "2026-12-29T12:10:00Z"})
}

fn row(id: &str, grant: Option<Value>) -> Value {
    let mut row = json!({
        "approval_id": id,
        "agent_id": "agent://example.invalid/agents/held",
        "run_id": "run-held",
        "requested_at": "2026-12-29T12:00:00Z",
        "decided_at": "2026-12-29T12:00:30Z",
        "decided_by": "approver:ops",
        "decision": "grant",
        "pending": false,
        "context": {},
    });
    if let Some(grant) = grant {
        row["grant"] = grant;
    }
    row
}

#[tokio::test]
async fn a_grant_answers_with_what_wardryx_said_of_the_kept_grant() {
    let body = json!({
        "approval_id": APPROVAL, "decision": "grant", "approval_token": RAW, "grant": kept("waiting"),
    });
    let base = spawn_cloud(vec![(DECIDE_ROUTE, "200 OK", body.to_string())]);
    let state = policy_at(&base, None).await;
    let outcome = policy_decide_approval(
        APPROVAL.to_string(),
        DecisionDto::Grant,
        None,
        &state,
        &ApproverKey::NotConfigured,
        &genaryx_api::policy::preview::SeenPreviews::default(),
    )
    .await
    .expect("granted");
    let answer = serde_json::to_value(&outcome).expect("serialises");
    assert_eq!(
        answer["grant"],
        json!({
            "delivery": "retry", "state": "waiting", "expires_at": "2026-12-29T12:10:00Z",
            "settled_at": null, "settled_by": null,
        })
    );
}

#[tokio::test]
async fn the_queue_carries_every_grant_state_and_never_a_token() {
    let mut settled = kept("cancelled");
    settled["settled_at"] = json!("2026-12-29T12:01:00Z");
    settled["settled_by"] = json!("key:ab12");
    let mut extra = kept("waiting");
    extra["token"] = json!(RAW);
    let list = json!([
        row("ap_1", Some(extra)),
        row("ap_2", Some(kept("redeemed"))),
        row("ap_3", Some(settled)),
        row("ap_4", Some(kept("expired"))),
        row("ap_5", Some(kept("quarantined"))),
    ]);
    let base = spawn_cloud(vec![("/v1/approvals", "200 OK", list.to_string())]);
    let state = policy_at(&base, None).await;
    let rows = serde_json::to_value(policy_list_approvals(&state).await.expect("the list"))
        .expect("serialises");
    for (i, said) in ["waiting", "redeemed", "cancelled", "expired", "quarantined"]
        .iter()
        .enumerate()
    {
        assert_eq!(rows[i]["grant"]["state"], json!(said), "row {i}");
        assert_eq!(rows[i]["grant"]["delivery"], json!("retry"), "row {i}");
    }
    assert_eq!(rows[2]["grant"]["settled_by"], json!("key:ab12"));
    assert_eq!(
        rows[2]["grant"]["settled_at"],
        json!("2026-12-29T12:01:00Z")
    );
    assert!(!rows.to_string().contains(RAW), "{rows}");
}

#[tokio::test]
async fn an_older_wardryx_or_a_grant_that_cannot_be_read_says_nothing_and_costs_no_row() {
    let list = json!([
        row("ap_1", None),
        row("ap_2", Some(Value::Null)),
        row("ap_3", Some(json!("retry"))),
        row("ap_4", Some(json!(["retry"]))),
        row("ap_5", Some(json!({"delivery": 7, "state": {}}))),
    ]);
    let base = spawn_cloud(vec![("/v1/approvals", "200 OK", list.to_string())]);
    let state = policy_at(&base, None).await;
    let rows = serde_json::to_value(policy_list_approvals(&state).await.expect("the list"))
        .expect("serialises");
    assert_eq!(rows.as_array().map(Vec::len), Some(5));
    for i in 0..4 {
        assert!(rows[i]["grant"].is_null(), "row {i}: {}", rows[i]["grant"]);
    }
    assert!(
        rows[4]["grant"]["delivery"].is_null(),
        "{}",
        rows[4]["grant"]
    );
    assert!(rows[4]["grant"]["state"].is_null(), "{}", rows[4]["grant"]);
}

#[tokio::test]
async fn cancelling_a_grant_asks_wardryx_to_cancel_it_and_journals_it() {
    let body = json!({"approval_id": APPROVAL, "grant": kept("cancelled")});
    let (base, seen) = spawn_recording_cloud(vec![(CANCEL_ROUTE, "200 OK", body.to_string())]);
    let (dir, bus) = scratch();
    let state = policy_at(&base, Some(bus)).await;
    let outcome = policy_cancel_grant(APPROVAL.to_string(), &state, &ApproverKey::NotConfigured)
        .await
        .expect("cancelled");
    let answer = serde_json::to_value(&outcome).expect("serialises");
    assert_eq!(answer["grant"]["state"], json!("cancelled"));
    assert_eq!(answer["bus_recorded"], json!(true), "{answer}");
    {
        let seen = seen.lock().expect("seen");
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].method, "POST");
        assert_eq!(seen[0].path, CANCEL_ROUTE);
        assert_eq!(seen[0].header("authorization"), Some("Bearer test-token"));
    }
    let journal = std::fs::read_to_string(dir.join("console.ndjson")).expect("the journal");
    assert!(journal.contains("console.cancel_grant"), "{journal}");
    assert!(journal.contains(APPROVAL), "{journal}");
}

#[tokio::test]
async fn a_refused_cancel_says_why_in_wardryxs_words_and_is_journaled() {
    let base = spawn_cloud(vec![(
        CANCEL_ROUTE,
        "409 Conflict",
        json!({"error": "this approval was already used"}).to_string(),
    )]);
    let (dir, bus) = scratch();
    let state = policy_at(&base, Some(bus)).await;
    let err = policy_cancel_grant(APPROVAL.to_string(), &state, &ApproverKey::NotConfigured)
        .await
        .expect_err("a used grant cannot be taken back");
    match err {
        PolicyError::Wardryx { status, message } => {
            assert_eq!(status, Some(409));
            assert!(message.contains("already used"), "{message}");
        }
        other => panic!("{other:?}"),
    }
    let journal = std::fs::read_to_string(dir.join("console.ndjson")).expect("the journal");
    assert!(journal.contains("console.cancel_grant"), "{journal}");
}

#[tokio::test]
async fn an_id_cannot_address_another_route() {
    let (base, seen) = spawn_recording_cloud(vec![]);
    let state = policy_at(&base, None).await;
    for id in ["", ".", ".."] {
        let err = policy_cancel_grant(id.to_string(), &state, &ApproverKey::NotConfigured)
            .await
            .expect_err("refused");
        assert!(
            matches!(err, PolicyError::Wardryx { status: None, .. }),
            "{id}: {err:?}"
        );
    }
    assert!(seen.lock().expect("seen").is_empty());
    let err = policy_cancel_grant(
        "ap_1/../../policies".to_string(),
        &state,
        &ApproverKey::NotConfigured,
    )
    .await
    .expect_err("the stub has no such route");
    assert!(matches!(err, PolicyError::Wardryx { .. }), "{err:?}");
    let seen = seen.lock().expect("seen");
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].path,
        "/v1/approvals/ap_1%2F..%2F..%2Fpolicies/cancel-grant"
    );
}

/// Every attempt against a wardryx that would cancel: what a refusal must not
/// reach.
fn cancelling_wardryx() -> (String, Arc<std::sync::Mutex<Vec<crate::cloud_stub::Seen>>>) {
    let body = json!({"approval_id": APPROVAL, "grant": kept("cancelled")});
    spawn_recording_cloud(vec![(CANCEL_ROUTE, "200 OK", body.to_string())])
}

fn keyed() -> ApproverKey {
    let signer = SoftwareSigner::from_scalar(&[7u8; 32]).expect("a test scalar");
    ApproverKey::Ready(Box::new(signer))
}

#[tokio::test]
async fn cancelling_with_an_approver_key_needs_the_passkey_a_decision_needs() {
    for (what, key) in [
        ("a key and no passkey", keyed()),
        (
            "a key file that cannot be used",
            ApproverKey::Failed("/etc/genaryx/approver.pem: not a key".to_string()),
        ),
    ] {
        let (base, seen) = cancelling_wardryx();
        let (dir, bus) = scratch();
        let state = policy_at(&base, Some(bus)).await;
        let err = policy_cancel_grant(APPROVAL.to_string(), &state, &key)
            .await
            .expect_err(what);
        assert!(
            matches!(err, PolicyError::ApproverStatement { .. }),
            "{what}: {err:?}"
        );
        assert!(seen.lock().expect("seen").is_empty(), "{what}");
        let journal = std::fs::read_to_string(dir.join("console.ndjson")).expect("the journal");
        assert!(journal.contains("console.cancel_grant"), "{journal}");
        assert!(journal.contains("refused before wardryx"), "{journal}");
    }
}

#[tokio::test]
async fn a_passkey_confirmed_cancel_goes_through_with_an_approver_key() {
    let (base, seen) = cancelling_wardryx();
    let state = policy_at(&base, None).await;
    let passkey = Some(ConsoleSignature {
        alg: "webauthn-es256".to_string(),
        fpr: "credential".to_string(),
    });
    let key = keyed();
    with_signature(
        passkey,
        policy_cancel_grant(APPROVAL.to_string(), &state, &key),
    )
    .await
    .expect("cancelled");
    assert_eq!(seen.lock().expect("seen").len(), 1);
}
