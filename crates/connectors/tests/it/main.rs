//! This crate's integration tests, linked into ONE binary.
//!
//! Each file here used to be its own `tests/*.rs` target, so a change relinked
//! every one of them with the whole dependency tree inside; one binary is linked
//! once. Every test keeps its name and its file, and runs as
//! `cargo test -p <crate> --test it <file or test name>`.
//!
//! One binary is one process, so files that used to be isolated from each
//! other now share threads, the environment and statics. Audited when they
//! were merged (2026-10-06): scratch paths all carry a per-file prefix,
//! listeners bind port 0, and no file installs a global subscriber or hook.

// Tests may wait for a command of their own.
#![allow(clippy::disallowed_methods)]

mod cloud_client_stub_test;
mod cloud_rest_test;
mod cloud_sse_test;
mod engram_stand_in_test;
mod evidence_pack_test;
mod exit_gate_test;
mod identity_360_test;
mod idryx_agent_bom_test;
mod idryx_risk_test;
mod killer_demo_test;
mod live_shapes_test;
mod loopback;
mod run_cost_test;
mod stand_in;
mod stand_in_cli_test;
mod uapi_tls_pinning;
mod wardryx_test;

#[path = "../../src/test_exec.rs"]
mod test_exec;
