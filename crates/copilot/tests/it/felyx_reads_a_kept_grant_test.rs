//! What Felyx reads of a grant wardryx kept (CLAUDE.md invariant 46): the five
//! fields the console knows and nothing else a server put beside them, through
//! the same `ToolRegistry::dispatch` the agent loop uses.

use genaryx_connectors::WardryxClient;
use genaryx_copilot::{Clients, ToolRegistry};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

const RAW: &str = "invented-claims-segment.invented-signature-segment";

/// Answers one request with 200 and `body`.
fn spawn_stub(body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind stub listener");
    let addr = listener.local_addr().expect("stub local addr");
    std::thread::spawn(move || {
        if let Ok((stream, _)) = listener.accept() {
            let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
            let mut line = String::new();
            while reader.read_line(&mut line).expect("read the request") > 0 {
                if line.ends_with("\r\n\r\n") {
                    break;
                }
            }
            let mut out = stream;
            write!(
                out,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .expect("write the response");
        }
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn felyx_reads_only_the_known_fields_of_a_kept_grant() {
    let list = json!([{
        "approval_id": "ap_1",
        "agent_id": "agent://example.invalid/agents/held",
        "run_id": "run-held",
        "requested_at": "2026-12-29T12:00:00Z",
        "decision": "grant",
        "pending": false,
        "context": {},
        "grant": {"delivery": "retry", "state": "waiting", "token": RAW},
    }]);
    let wardryx =
        WardryxClient::new(&spawn_stub(list.to_string()), "test-token").expect("wardryx client");
    let registry = ToolRegistry::new(Clients {
        wardryx: Some(wardryx),
        ..Default::default()
    });
    let result: Value = registry
        .dispatch("approvals_inbox", &json!({}))
        .await
        .expect("the tool");
    let seen = result.to_string();
    assert!(!seen.contains("invented-signature-segment"), "{seen}");
    assert!(seen.contains("waiting"), "{seen}");
}
