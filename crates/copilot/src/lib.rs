//! Felyx, the Genaryx AI copilot (D13), `crates/copilot`.
//!
//! Build contract: `docs/PHASE6.md`. Architecture: `itrat-console/13`, D13.
//!
//! # The model, in three sentences
//!
//! - **Read** tools execute autonomously (they are the same reads any viewer
//!   already has).
//! - **Propose** tools return a [`action::ProposedAction`] object; rendering it
//!   as a card and routing an acceptance into the EXISTING human-signed
//!   ceremony is the host's job. Nothing has happened yet.
//! - **Act does not exist.** This crate has NO dependency on `genaryx-signing`
//!   and holds no signer; it is structurally unable to produce an `X-Fuse`
//!   signature (D13.3/D13.4). "An AI cannot press the buttons" is a fact about
//!   the dependency graph, not a prompt.
//!
//! C0 (this cut) ships the read path only: the provider abstraction, the
//! loopback residency gate, the typed read-tool registry over the existing
//! connectors, the hand-rolled agent loop, and natural-language answers whose
//! numbers come from tools, never from the model doing arithmetic in prose.
//! [`action::ProposedAction`] is defined now but only emitted from C2.

// Tests may wait for a command of their own.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod action;
pub mod agent;
pub mod config;
mod grounding;
pub mod provider;
mod references;
pub mod residency;
pub mod resolver;
pub mod service;
pub mod tools;
pub mod untrusted;

#[cfg(all(test, unix))]
#[path = "../../connectors/src/test_exec.rs"]
mod test_exec;

pub use action::{ActionKind, CopilotAnnotation, ProposedAction, WithheldProposal};
pub use agent::{Answer, CopilotError, Felyx, ToolInvocation};
pub use config::{ConfigError, CopilotConfig, ProviderKind, SecretRef};
pub use provider::{
    ChatRequest, ChatTurn, FUSE_KEY_HEADER, FUSE_KEY_REDACTED, FuseKey, LlmProvider, Message,
    ProviderDescriptor, ProviderError, Role, ToolCall, ToolSpec, Usage, build_provider,
};
pub use service::CopilotService;
pub use tools::{Clients, TokenfuseTraces, ToolError, ToolRegistry};
pub use untrusted::{FencedResult, UntrustedText};
