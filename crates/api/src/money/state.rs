//! Money-panel console-managed state: a paired `CloudClient` (or an honest
//! record of why there isn't one yet), plus everything a mutation needs to
//! journal a `console_command` onto the same bus the Bus Explorer tails.
//!
//! Bootstrap is non-blocking by design: `crates/web`'s `Ctx::bootstrap` calls
//! [`MoneyState::pending`] synchronously (managed immediately, so every
//! command has *something* to read from the instant the app starts) and
//! then `Ctx::resolve` spawns [`bootstrap`] on the async runtime in the
//! background, swapping the real result in once it resolves. This
//! deliberately avoids blocking inside `Ctx::bootstrap` itself: pairing is a
//! network round trip, and blocking app startup on it (or, back when this
//! ran inside the removed Tauri shell, risking a runtime-within-a-runtime
//! panic if `setup` ever turned out to already run inside Tauri's own async
//! context) is worse than a brief [`MoneyInner::Bootstrapping`] window the
//! frontend can render as "connecting...".
//!
//! Flow: [`env::discover`] -> build a [`CloudClient`] -> pair a fresh
//! [`SoftwareSigner`] -> `attach_device`. Every step is fallible and none of
//! them panics: any failure lands in [`MoneyInner::NoEnvironment`] or
//! [`MoneyInner::PairingFailed`], and the Money/Overview views render that
//! state instead of the app failing to launch (06 §0.5 fail-closed,
//! matching `live::bootstrap`'s own degrade-to-mock-data contract for the
//! Bus Explorer).

use super::env::{self, EnvSource, ResolvedEnv};
use genaryx_connectors::CloudClient;
use genaryx_signing::{Es256Signer, SoftwareSigner};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

/// How long [`bootstrap`] waits for discovery+pairing before giving up and
/// falling back to [`MoneyInner::PairingFailed`]. Generous enough for a cold
/// local `tokenfuse-cloud` process to answer, short enough that a genuinely
/// unreachable Cloud (e.g. a stale env-var URL) never hangs app startup.
const PAIRING_TIMEOUT: Duration = Duration::from_secs(10);

/// Where the console events file (`command::record`'s `console_events_path`)
/// and its companion `console.sqlite` live - i.e. the same live-wire events
/// directory `live::bootstrap` seeded, so a `console_command` line lands
/// exactly where the Bus Explorer's `IngestService` is already tailing (see
/// `live.rs`'s module docs). `None` means Phase-0 live-wire startup itself
/// failed (Bus Explorer is on mock data): mutations still reach the Cloud in
/// that case, they just cannot also be journaled locally, which
/// [`super::commands`] reports back to the caller rather than pretending it
/// happened.
#[derive(Debug, Clone)]
pub struct BusHandle {
    pub store_db_path: PathBuf,
    pub console_events_path: PathBuf,
}

/// The console's own NDJSON file, in the events directory the bus tails.
/// One writer, one chain, and no other product's chain to break.
///
/// This used to be `tokenfuse.ndjson`, chosen because the DEMO feeder never
/// appends there. That reasoning only ever covered demo mode. On a live box
/// the file is TokenFuse's own: its exporter seeds its chain from the file
/// tail once at open and advances it in memory, so a console line appended
/// while it holds the file makes its very next event name a predecessor that
/// is no longer the one on disk. Not a race, and not rare: it happens on
/// every console command issued while TokenFuse is running, and nothing
/// anywhere reports it, because both files still conform line by line.
///
/// The console is a producer on this bus in its own right (agent-passport
/// SPEC 6.2 carries a `console` row), so it gets a producer's file. The
/// live tailer re-lists the events directory every tick, so a file that did
/// not exist at startup is picked up as soon as the first command creates
/// it, exactly like `qryx.ndjson` and `mockryx.ndjson` already are.
const CONSOLE_EVENTS_FILE: &str = "console.ndjson";

impl BusHandle {
    /// `store_dir` holds the console's own SQLite; `source_dir` is where the
    /// products write their NDJSON and where this bus tails.
    ///
    /// These are two different directories in a live deployment, and conflating
    /// them is not cosmetic: a `console_command` appended into the store
    /// directory lands somewhere nothing tails and nothing keeps, so the action
    /// never reaches the bus and never reaches an evidence pack, while every
    /// individual command still reports success.
    pub fn from_dirs(store_dir: &std::path::Path, source_dir: &std::path::Path) -> Self {
        Self {
            store_db_path: store_dir.join("console.sqlite"),
            console_events_path: source_dir.join(CONSOLE_EVENTS_FILE),
        }
    }
}

/// A paired, ready-to-use Cloud connection plus everything
/// [`super::commands`]'s mutation handlers need to build a
/// `genaryx_core::CommandRecord`. Cheap to clone (an `Arc`ed client plus a
/// handful of small strings/paths), so callers can clone it out of the
/// [`MoneyState`] lock and make their (possibly slow) HTTP calls without
/// holding that lock for the duration.
#[derive(Clone)]
pub struct MoneyClient {
    pub client: Arc<CloudClient>,
    pub source: EnvSource,
    pub cloud_url: String,
    /// Sanitized, `agent_id`-safe org label (07 §1 `[a-z0-9.-]+`) the paired
    /// device's `org` resolved to; feeds `command::record`'s `org_domain`.
    pub org_domain: String,
    /// `user://<org_domain>/<local OS user>` - the `on_behalf_of` principal
    /// for every mutation this process issues (there is no separate login
    /// system in the desktop shell; the OS user is the closest honest
    /// identity available).
    pub operator: String,
    pub host: String,
    /// The attached signer's honest assurance label (`"software-signed"`
    /// today; `"secure-enclave"` once a hardware signer is wired in a later
    /// wave) - `CommandRecord::sig_fpr`. Captured at pairing time since
    /// `CloudClient` does not expose the attached device's signer back out.
    pub sig_fpr: &'static str,
    pub bus: Option<BusHandle>,
}

/// The Money panel's whole state machine. `Ready` is the only variant able
/// to serve reads/mutations; the others are honest, displayable reasons it
/// is not (yet, or ever), surfaced to the UI instead of a generic error
/// (spec: "never crash", "leave the money surface in a clean state").
pub enum MoneyInner {
    /// The initial state from [`MoneyState::pending`], until the
    /// background [`bootstrap`] task resolves. Never persists for long, but
    /// is a real, renderable state rather than a gap the frontend has to
    /// paper over with its own "loading" guess.
    Bootstrapping,
    /// [`env::discover`] found nothing usable: no `taipan up` descriptor and
    /// no `TOKENFUSE_CLOUD_ADMIN_KEY`.
    NoEnvironment,
    /// An environment resolved, but building the client, pairing, or
    /// attaching the device failed (Cloud unreachable, pairing rejected,
    /// timed out, ...).
    PairingFailed {
        source: EnvSource,
        cloud_url: String,
        reason: String,
    },
    Ready(MoneyClient),
}

/// Console-managed state wrapping [`MoneyInner`] in an async mutex so a later
/// reconnect (not wired to a command yet, but the shape supports one) can
/// atomically swap the whole state, while individual read/mutation commands
/// only hold the lock long enough to clone out a [`MoneyClient`] (see this
/// module's docs) before making any network call.
pub struct MoneyState {
    pub inner: Mutex<MoneyInner>,
}

impl MoneyState {
    /// The synchronous, immediately-manageable starting state (see this
    /// module's docs: `setup` calls this directly, then spawns [`bootstrap`]
    /// to replace it once discovery+pairing resolves).
    #[must_use]
    pub fn pending() -> Self {
        Self {
            inner: Mutex::new(MoneyInner::Bootstrapping),
        }
    }
}

/// Resolve an environment, pair a portable software device, and produce the
/// [`MoneyInner`] the caller should swap into managed state. `events_dir` is
/// the live-wire directory from `live::bootstrap` (`None` if that step
/// itself failed); see [`BusHandle`]. Never panics and never returns an
/// `Err`: every failure mode is a [`MoneyInner`] variant the UI can render.
pub async fn bootstrap(dirs: Option<(PathBuf, PathBuf)>) -> MoneyInner {
    let bus = dirs.map(|(store, source)| BusHandle::from_dirs(&store, &source));
    bootstrap_with(bus, env::discover(), PAIRING_TIMEOUT).await
}

/// The body of [`bootstrap`] over explicit inputs: the bus handle, whatever
/// [`env::discover`] resolved, and the pairing timeout. Split out so every
/// state transition can be driven from a test without the process
/// environment.
async fn bootstrap_with(
    bus: Option<BusHandle>,
    resolved: Option<ResolvedEnv>,
    timeout: Duration,
) -> MoneyInner {
    let Some(resolved) = resolved else {
        return MoneyInner::NoEnvironment;
    };

    match tokio::time::timeout(timeout, connect(&resolved)).await {
        Ok(Ok((client, org_domain, sig_fpr))) => {
            let operator = operator_principal(&org_domain);
            MoneyInner::Ready(MoneyClient {
                client: Arc::new(client),
                source: resolved.source,
                cloud_url: resolved.cloud_url,
                org_domain,
                operator,
                host: local_hostname(),
                sig_fpr,
                bus,
            })
        }
        Ok(Err(reason)) => MoneyInner::PairingFailed {
            source: resolved.source,
            cloud_url: resolved.cloud_url,
            reason,
        },
        Err(_elapsed) => MoneyInner::PairingFailed {
            source: resolved.source,
            cloud_url: resolved.cloud_url,
            reason: format!(
                "timed out after {:.0}s waiting for the Cloud to respond",
                timeout.as_secs_f64()
            ),
        },
    }
}

/// Build a [`CloudClient`], pair a fresh [`SoftwareSigner`] against it, and
/// attach the paired device - the one-time ceremony `bootstrap` runs before
/// the Money panel can serve anything. Returns the client plus the
/// sanitized org domain and the signer's assurance label, both needed by
/// every mutation afterward.
async fn connect(resolved: &ResolvedEnv) -> Result<(CloudClient, String, &'static str), String> {
    let mut client = CloudClient::new(resolved.cloud_url.clone(), resolved.admin_bearer.clone())
        .map_err(|e| e.to_string())?;

    let signer =
        SoftwareSigner::generate().map_err(|e| format!("could not generate a device key: {e}"))?;
    let sig_fpr = signer.assurance().label();

    let paired = client
        .pair(&resolved.admin_bearer, &signer)
        .await
        .map_err(|e| format!("device pairing failed: {e}"))?;
    let org_domain = sanitize_domain(&paired.org);

    client.attach_device(
        paired.device_id.clone(),
        paired.device_token.clone(),
        Box::new(signer),
    );
    Ok((client, org_domain, sig_fpr))
}

/// Fold `org` into the `agent_id`-safe charset `command::console_command_line`
/// requires (07 §1, `^agent://[a-z0-9.-]+/...`): lowercase, everything
/// outside `[a-z0-9.-]` becomes `-`. Mirrors `genaryx_core::command`'s own
/// private `sanitize_host` charset exactly (that function is not `pub`, so
/// this is a two-line, deliberately identical mirror rather than a new
/// convention). Falls back to `"genaryx.local"` if nothing survives (e.g. an
/// empty or entirely non-ASCII org name).
fn sanitize_domain(org: &str) -> String {
    let sanitized: String = org
        .trim()
        .chars()
        .map(|c| {
            let lower = c.to_ascii_lowercase();
            if lower.is_ascii_alphanumeric() || lower == '.' || lower == '-' {
                lower
            } else {
                '-'
            }
        })
        .collect();
    if sanitized.is_empty() {
        "genaryx.local".to_string()
    } else {
        sanitized
    }
}

/// `user://<org_domain>/<local-user>` - see [`MoneyClient::operator`]. Built
/// from `USER` (falling back to `"operator"`) since the desktop shell has no
/// login system of its own; the OS account running it is the honest
/// principal. `org_domain` is already [`sanitize_domain`]'d by the caller
/// (`connect`'s return value); the username itself is not run through it:
/// the schema only requires an `on_behalf_of` item to start with
/// `agent://`/`user://` (`agent-event.v0.2.schema.json`), so the local
/// username can pass through as-is.
fn operator_principal(org_domain: &str) -> String {
    let user = std::env::var("USER")
        .ok()
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| "operator".to_string());
    format!("user://{org_domain}/{user}")
}

/// Best-effort local hostname for `command::record`'s `host` parameter
/// (folded into the emitted `agent_id`, see `console_command_line`'s own
/// sanitizing). Dependency-free by design (no `libc`/`hostname` crate; this
/// task's spec only sanctions adding `genaryx-connectors`/`genaryx-signing`):
/// tries the `HOSTNAME` env var first, then shells out to the `hostname`
/// binary, then falls back to `"localhost"` - never a panic, mirroring
/// `taipan`'s own `util::hostname` fallback contract exactly.
fn local_hostname() -> String {
    if let Ok(h) = std::env::var("HOSTNAME")
        && !h.trim().is_empty()
    {
        return h;
    }
    genaryx_connectors::bounded::system(&mut std::process::Command::new("hostname"))
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "localhost".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_domain_lowercases_and_folds_bad_chars() {
        assert_eq!(sanitize_domain("Taipan-P1Full"), "taipan-p1full");
        assert_eq!(sanitize_domain("acme_corp inc"), "acme-corp-inc");
        assert_eq!(sanitize_domain(""), "genaryx.local");
        assert_eq!(sanitize_domain("   "), "genaryx.local");
        assert_eq!(sanitize_domain("default"), "default");
    }

    #[test]
    fn the_journal_writes_where_the_products_write_not_where_the_store_lives() {
        // These are different directories in a live deployment: the store is a
        // fresh per-launch temp dir, the source is the mounted volume every
        // product appends to and the bus tails. Sending a console_command to
        // the store directory puts it somewhere nothing tails and nothing
        // keeps, so the action disappears from the bus and from every evidence
        // pack, while the command itself still reports success.
        let store = std::path::PathBuf::from("/tmp/genaryx-store-abc123");
        let source = std::path::PathBuf::from("/var/lib/stack/events");
        let bus = BusHandle::from_dirs(&store, &source);
        assert_eq!(bus.store_db_path, store.join("console.sqlite"));
        assert_eq!(
            bus.console_events_path,
            source.join("console.ndjson"),
            "the events file must live in the tailed directory, never in the store's"
        );
    }

    /// The console writes its OWN file, and the point is what it does NOT
    /// write. A `console_command` appended into a product's file lands in the
    /// middle of that product's SPEC 6.5 chain: the product seeded its chain
    /// from the file tail when it opened the file and advances it in memory,
    /// so its next event names its own previous event while the predecessor
    /// on disk is the console's line. Every event that product writes from
    /// then on fails a chain walk, and nothing in the console reports it.
    #[test]
    fn the_console_never_writes_into_another_products_file() {
        let source = std::path::PathBuf::from("/var/lib/stack/events");
        let path = BusHandle::from_dirs(&std::path::PathBuf::from("/tmp/store"), &source)
            .console_events_path;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("a file name");

        // Every file a product on this bus writes (`genaryx_core::demo`'s own
        // source list, which mirrors the products that emit).
        for product in [
            "tokenfuse.ndjson",
            "wardryx.ndjson",
            "engram.ndjson",
            "verdryx.ndjson",
            "mockryx.ndjson",
            "qryx.ndjson",
        ] {
            assert_ne!(
                name, product,
                "the console must not append into {product}: it would break that \
                 product's hash chain on its very next event"
            );
        }
        assert_eq!(name, "console.ndjson");
    }

    #[test]
    fn operator_principal_is_a_conforming_user_principal() {
        let op = operator_principal("acme.example");
        assert!(op.starts_with("user://acme.example/"), "got {op:?}");
    }

    #[test]
    fn pending_starts_in_the_bootstrapping_state() {
        let state = MoneyState::pending();
        let guard = state
            .inner
            .try_lock()
            .expect("uncontended right after construction");
        assert!(matches!(&*guard, MoneyInner::Bootstrapping));
    }

    #[tokio::test]
    async fn bootstrap_never_panics_with_no_environment_available() {
        // This test does not touch `~/.taipan` or env vars; it only proves
        // `bootstrap` resolves to a `MoneyInner` rather than panicking or
        // hanging when `events_dir` is `None` (the Phase-0 live-wire-failed
        // case) - regardless of whether this box happens to have a real
        // `taipan up` environment or `TOKENFUSE_CLOUD_ADMIN_KEY` set, every
        // one of the resulting variants is a valid, renderable outcome.
        let inner = bootstrap(None).await;
        match inner {
            MoneyInner::Bootstrapping => {
                panic!("bootstrap must resolve past its own pending state")
            }
            MoneyInner::NoEnvironment | MoneyInner::PairingFailed { .. } | MoneyInner::Ready(_) => {
            }
        }
    }

    // ==========================================================================
    // live e2e: real tokenfuse-cloud, real pairing, a real signed mutation,
    // a real console_command appended and re-read back off disk.
    // ==========================================================================
    // Same gated, hermetic, single-test-function shape as
    // `crates/connectors/tests/it/cloud_rest_test.rs` (builds `tokenfuse-cloud`
    // from `~/Development/tokenfuse` with an explicit admin key in `TOKENFUSE_CLOUD_KEYS` on
    // a fresh ephemeral port, torn down after), reused here rather than
    // reimplemented from scratch. `env::discover` itself is already fully
    // covered by `env.rs`'s own fixture-based tests (no live server needed
    // for filesystem/JSON logic) so this exercises exactly the two things
    // that DO need one: `connect` (this module's pairing ceremony) and the
    // `CommandRecord` -> `command::record` journal path this task's spec
    // calls out by name.

    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::time::Instant;

    struct ChildGuard(Child);

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn free_port() -> Option<u16> {
        TcpListener::bind("127.0.0.1:0")
            .ok()
            .and_then(|l| l.local_addr().ok())
            .map(|a| a.port())
    }

    fn tokenfuse_repo() -> Option<PathBuf> {
        let home = std::env::var("HOME").ok()?;
        let dir = PathBuf::from(home).join("Development/tokenfuse");
        dir.join("Cargo.toml").is_file().then_some(dir)
    }

    fn build_and_spawn(repo: &std::path::Path, port: u16) -> Option<Child> {
        let build = Command::new("cargo")
            .args(["build", "--quiet", "-p", "tokenfuse-cloud"])
            .current_dir(repo)
            .status();
        match build {
            Ok(status) if status.success() => {}
            _ => {
                eprintln!("money::state live_e2e: SKIPPING: could not build tokenfuse-cloud");
                return None;
            }
        }
        let binary = repo.join("target/debug/tokenfuse-cloud");
        if !binary.is_file() {
            eprintln!(
                "money::state live_e2e: SKIPPING: {} is missing",
                binary.display()
            );
            return None;
        }
        Command::new(&binary)
            .env("TOKENFUSE_CLOUD_KEYS", "live-test-admin:default:admin")
            .env("PORT", port.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .ok()
    }

    async fn try_start_cloud() -> Option<(ChildGuard, String)> {
        let Some(repo) = tokenfuse_repo() else {
            eprintln!("money::state live_e2e: SKIPPING: ~/Development/tokenfuse not found");
            return None;
        };
        let Some(port) = free_port() else {
            eprintln!("money::state live_e2e: SKIPPING: could not reserve a port");
            return None;
        };
        let mut child = build_and_spawn(&repo, port)?;

        let base = format!("http://127.0.0.1:{port}");
        let http = reqwest::Client::new();
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                eprintln!(
                    "money::state live_e2e: SKIPPING: tokenfuse-cloud exited early ({status})"
                );
                return None;
            }
            if let Ok(resp) = http.get(format!("{base}/healthz")).send().await
                && resp.status().is_success()
            {
                return Some((ChildGuard(child), base));
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                eprintln!(
                    "money::state live_e2e: SKIPPING: tokenfuse-cloud never answered /healthz"
                );
                return None;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    #[tokio::test]
    async fn live_e2e_connect_summary_signed_kill_and_console_command_journal() {
        let Some((_guard, base)) = try_start_cloud().await else {
            return; // already explained why via eprintln! above
        };

        // ---- connect(): this module's own pairing ceremony, against a real
        // Cloud, using an explicit admin key for org "default", exactly the way
        // `env::discover_env_fallback` would resolve a locally-started Cloud. ----
        let resolved = ResolvedEnv {
            source: EnvSource::EnvFallback,
            cloud_url: base.clone(),
            admin_bearer: "live-test-admin".to_string(),
        };
        let (client, org_domain, sig_fpr) = connect(&resolved)
            .await
            .expect("connect() must pair against a live Cloud");
        assert_eq!(
            org_domain, "default",
            "the explicit admin key resolves org=default (unsanitized already-safe)"
        );
        assert_eq!(sig_fpr, "software-signed");
        assert!(client.has_device());

        // ---- a real read ----
        let summary = client.summary().await.expect("GET /v1/summary");
        assert_eq!(
            summary.runs, 0,
            "a freshly spawned process has an empty org view"
        );

        // ---- a real signed mutation ----
        let run_id = format!("money-state-live-e2e-{}", std::process::id());
        let killed = client
            .kill_run(&run_id)
            .await
            .expect("signed kill_run must be accepted (200)");
        assert_eq!(killed.killed, run_id);

        // ---- the exact CommandRecord shape commands.rs::finish_mutation
        // builds for a successful kill, journaled through the same public
        // genaryx_core::command::record entry point the Money panel's
        // mutation commands call. A kill is break-glass (Phase-2 wave 3B), so
        // `params` must carry the same non-empty "reason" money_kill_run
        // itself now requires before it ever calls the Cloud - the core's own
        // `require_break_glass_reason` refuses to journal a break_glass
        // record without one. ----
        let rec = genaryx_core::CommandRecord {
            operator: operator_principal(&org_domain),
            env: "local".to_string(),
            action: "console.kill_run".to_string(),
            target: run_id.clone(),
            params: serde_json::json!({ "reason": "live-e2e test kill" }),
            decision: "break_glass".to_string(),
            sig_alg: "es256".to_string(),
            sig_fpr: sig_fpr.to_string(),
            http_status: 200,
            verify_result: format!("killed:{}", killed.killed == run_id),
        };

        let scratch_dir = std::env::temp_dir().join(format!(
            "genaryx-money-state-live-e2e-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&scratch_dir).expect("create scratch dir");
        let db_path = scratch_dir.join("console.sqlite");
        let events_path = scratch_dir.join("tokenfuse.ndjson");
        let store = genaryx_core::store::Store::open(&db_path).expect("open scratch store");

        genaryx_core::command::record(&store, &events_path, &org_domain, "live-e2e-host", &rec)
            .expect("command::record must journal + append the console_command line");

        let body =
            std::fs::read_to_string(&events_path).expect("read the console events file back");
        let lines: Vec<&str> = body.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 1, "exactly one console_command line appended");

        let conformer = genaryx_core::Conformer::new().expect("embedded schemas must compile");
        let report = conformer.check_line(lines[0]);
        assert!(
            report.valid,
            "appended console_command must conform: {:?}\n  line: {}",
            report.errors, lines[0]
        );

        let value: serde_json::Value =
            serde_json::from_str(lines[0]).expect("parse the appended line");
        assert_eq!(
            value.get("source").and_then(|v| v.as_str()),
            Some("console")
        );
        assert_eq!(
            value.get("type").and_then(|v| v.as_str()),
            Some("console_command")
        );
        assert_eq!(
            value
                .get("data")
                .and_then(|d| d.get("verify_result"))
                .and_then(|v| v.as_str()),
            Some("killed:true")
        );

        eprintln!(
            "money::state live_e2e: PASSED - paired against {base}, summary read, signed kill of {run_id} \
             accepted, console_command appended to {} and conforms",
            events_path.display()
        );

        let _ = std::fs::remove_dir_all(&scratch_dir);
    }

    // ==========================================================================
    // pairing and the state machine against a loopback stub Cloud
    // ==========================================================================

    /// What one request to [`pairing_stub`] carried: its path and its
    /// `Authorization` header, if any.
    type SeenRequests = Arc<std::sync::Mutex<Vec<(String, Option<String>)>>>;

    /// A stub Cloud for the pairing ceremony: `POST /v1/pair/new` answers
    /// `pair_new_status` with a code, `POST /v1/pair` redeems it for a device
    /// of org `Acme Corp`. Every request's path and bearer is recorded.
    fn pairing_stub(pair_new_status: &'static str) -> (String, SeenRequests) {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the stub");
        let base = format!("http://{}", listener.local_addr().expect("stub address"));
        let seen: SeenRequests = Arc::default();
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                stream.set_read_timeout(Some(Duration::from_secs(5))).ok();
                let mut reader = BufReader::new(stream.try_clone().expect("clone the stream"));
                let mut request_line = String::new();
                if reader.read_line(&mut request_line).is_err() {
                    continue;
                }
                let path = request_line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .to_string();
                let mut authorization = None;
                let mut content_length = 0usize;
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).is_err() {
                        break;
                    }
                    let trimmed = header.trim_end();
                    if trimmed.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = trimmed.split_once(':') {
                        let name = name.trim().to_ascii_lowercase();
                        if name == "content-length" {
                            content_length = value.trim().parse().unwrap_or(0);
                        } else if name == "authorization" {
                            authorization = Some(value.trim().to_string());
                        }
                    }
                }
                let mut body = vec![0u8; content_length];
                reader.read_exact(&mut body).ok();
                log.lock()
                    .expect("request log")
                    .push((path.clone(), authorization));
                let (status, out) = match path.as_str() {
                    "/v1/pair/new" => (pair_new_status, r#"{"code":"ABCD2345","expires_unix":0}"#),
                    "/v1/pair" => (
                        "200 OK",
                        r#"{"device_id":"dev-1","org":"Acme Corp","role":"admin","device_token":"device-token-not-a-secret"}"#,
                    ),
                    _ => ("404 Not Found", r#"{"error":"not found"}"#),
                };
                let mut w = reader.into_inner();
                let _ = write!(
                    w,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
                    out.len()
                );
                let _ = w.flush();
            }
        });
        (base, seen)
    }

    fn resolved_at(base: &str) -> ResolvedEnv {
        ResolvedEnv {
            source: EnvSource::EnvFallback,
            cloud_url: base.to_string(),
            admin_bearer: "admin-key-not-a-secret".to_string(),
        }
    }

    /// `MoneyInner` has no `Debug` (it holds a live client), so a failed match
    /// names the variant it got instead.
    fn variant(inner: &MoneyInner) -> &'static str {
        match inner {
            MoneyInner::Bootstrapping => "Bootstrapping",
            MoneyInner::NoEnvironment => "NoEnvironment",
            MoneyInner::PairingFailed { .. } => "PairingFailed",
            MoneyInner::Ready(_) => "Ready",
        }
    }

    /// The ceremony mints a code with the admin key, redeems it with the code
    /// alone, attaches the device it was given, and folds the org into the
    /// `agent_id`-safe domain every journal line is written under.
    #[tokio::test]
    async fn connect_pairs_attaches_the_device_and_folds_the_org_into_a_domain() {
        let (base, seen) = pairing_stub("200 OK");
        let Ok((client, org_domain, sig_fpr)) = connect(&resolved_at(&base)).await else {
            panic!("connect must pair against a Cloud that answers both steps");
        };
        assert_eq!(org_domain, "acme-corp");
        assert_eq!(sig_fpr, "software-signed");
        assert!(
            client.has_device(),
            "the paired device must be attached, or every mutation fails closed"
        );

        let seen = seen.lock().expect("request log").clone();
        assert_eq!(seen.len(), 2, "exactly mint then redeem: {seen:?}");
        assert_eq!(seen[0].0, "/v1/pair/new");
        assert_eq!(
            seen[0].1.as_deref(),
            Some("Bearer admin-key-not-a-secret"),
            "minting a code is the admin key's act"
        );
        assert_eq!(seen[1].0, "/v1/pair");
        assert_eq!(
            seen[1].1, None,
            "the one-time code is the credential; the admin key is not sent twice"
        );
    }

    /// A Cloud that refuses the admin key leaves the panel `PairingFailed`,
    /// naming the environment it tried and the Cloud's own refusal.
    #[tokio::test]
    async fn a_refused_pairing_is_pairing_failed_with_the_clouds_reason() {
        let (base, seen) = pairing_stub("401 Unauthorized");
        let inner = bootstrap_with(None, Some(resolved_at(&base)), PAIRING_TIMEOUT).await;
        let (source, cloud_url, reason) = match inner {
            MoneyInner::PairingFailed {
                source,
                cloud_url,
                reason,
            } => (source, cloud_url, reason),
            other => panic!("expected PairingFailed, got {}", variant(&other)),
        };
        assert_eq!(source, EnvSource::EnvFallback);
        assert_eq!(cloud_url, base);
        assert!(
            reason.starts_with("device pairing failed:"),
            "the reason must say which step failed: {reason}"
        );
        assert!(reason.contains("401"), "the Cloud's status: {reason}");
        assert_eq!(
            seen.lock().expect("request log").len(),
            1,
            "a refused mint must not be followed by a redeem"
        );
    }

    /// A Cloud that accepts the connection and never answers is a timeout the
    /// panel can render, not a startup that hangs.
    #[tokio::test]
    async fn a_cloud_that_never_answers_is_pairing_failed_after_the_timeout() {
        // Bound and never accepted: the connection completes in the backlog and
        // the request is never answered.
        let silent = TcpListener::bind("127.0.0.1:0").expect("bind");
        let base = format!("http://{}", silent.local_addr().expect("address"));
        let started = Instant::now();
        let inner =
            bootstrap_with(None, Some(resolved_at(&base)), Duration::from_millis(300)).await;
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the timeout must bound the wait"
        );
        let reason = match inner {
            MoneyInner::PairingFailed { reason, .. } => reason,
            other => panic!("expected PairingFailed, got {}", variant(&other)),
        };
        assert!(
            reason.starts_with("timed out after"),
            "a timeout says so: {reason}"
        );
        drop(silent);
    }

    /// Nothing resolved is the clean "no environment" state, never a pairing
    /// attempt against a guessed URL.
    #[tokio::test]
    async fn nothing_resolved_is_no_environment() {
        let inner = bootstrap_with(None, None, PAIRING_TIMEOUT).await;
        assert!(
            matches!(inner, MoneyInner::NoEnvironment),
            "got {}",
            variant(&inner)
        );
    }

    #[test]
    fn the_operator_principal_names_the_org_domain_and_one_user_segment() {
        let op = operator_principal("acme-corp");
        let user = op
            .strip_prefix("user://acme-corp/")
            .expect("the user:// scheme and the org domain");
        assert!(!user.is_empty(), "a user segment is always present: {op}");
        assert!(!user.contains('/'), "one segment only: {op}");
    }
}
