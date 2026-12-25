//! `genaryx-web`: the Genaryx console, served over HTTP from inside the
//! customer's own perimeter.
//!
//! This process runs beside the customer's stack, on their box. It reads the
//! same `~/.taipan/environments/` descriptors the former desktop console once
//! read, and answers every request by calling `genaryx-api` directly - the
//! same functions the Tauri shell used to wrap. No run, spend figure,
//! identity or policy decision leaves the customer's network to render this
//! UI, and it-rat.com has no route to it at all: the site documents the
//! product, it never sees the data.
//!
//! Reaching it is the operator's own tunnel (D11). The default bind is
//! loopback for exactly that reason, and binding wider says so out loud.

// Tests may wait for a command of their own.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod auth;
mod config;
mod ctx;
mod dispatch;
mod doctor;
mod lifecycle;
mod oidc;
mod roles;
mod throttle;
mod webauthn;

use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use clap::{Parser, Subcommand};
use config::Config;
use ctx::Ctx;
use futures_util::stream::Stream;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::IsTerminal;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Parser)]
#[command(
    name = "genaryx-web",
    version,
    about = "Genaryx console, served on your own box"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Generate the console's preview key: the private key goes to a new file
    /// only its owner can read, and the recipient wardryx reads as
    /// `WARDRYX_PREVIEW_RECIPIENT` is printed (CLAUDE.md invariant 48).
    PreviewKey {
        /// The file to write the private key to; it must not exist.
        #[arg(long)]
        out: PathBuf,
        /// DHKEM(X25519) instead of the default X-Wing (ML-KEM-768 with X25519).
        #[arg(long)]
        x25519: bool,
    },
    /// Print the public JWKS of an approver key file: the key set wardryx reads
    /// as its approver keys (`WARDRYX_APPROVER_JWKS`).
    ApproverJwks {
        /// The PKCS#8 PEM key file the console signs approver statements with.
        #[arg(long)]
        key_file: PathBuf,
    },
    /// Serve the console.
    Serve {
        /// Address to listen on. Default is loopback: bind your tunnel's
        /// address (for example 10.9.0.1:7420) to reach it from a paired
        /// device, never 0.0.0.0 unless something in front terminates TLS.
        #[arg(long, default_value = "127.0.0.1:7420")]
        bind: SocketAddr,
        /// Where the operator record lives.
        #[arg(long)]
        state_dir: Option<PathBuf>,
        /// Directory of the built web UI. Omit to serve the API only, which
        /// is what a `vite dev` front end wants.
        #[arg(long)]
        ui: Option<PathBuf>,
        /// Mark the session cookie Secure. Only with TLS in front, since the
        /// browser then refuses to send it over plain HTTP.
        #[arg(long)]
        secure_cookies: bool,
    },
    /// Say, per plane, whether it resolved your stack and if not exactly what
    /// is missing. Exits non-zero when something is wrong, so it can gate a
    /// deploy.
    Doctor,
    /// Set the single operator account. The password is read from stdin, so
    /// it never appears in the process list.
    SetPassword {
        #[arg(long)]
        username: String,
        #[arg(long)]
        state_dir: Option<PathBuf>,
    },
    /// Issue the operator's own WireGuard device and print it here.
    ///
    /// This exists because of an ordering nobody can get out of: the console
    /// is reachable only through the tunnel, and the tunnel needs a config the
    /// console issues. Told to "issue yourself a device from the console", an
    /// operator with no tunnel yet has nowhere to click. Somebody has to hand
    /// out the FIRST config from outside the browser, and the only channel
    /// that exists before a tunnel does is the one the operator used to
    /// install this in the first place.
    ///
    /// The `.conf` goes to STDOUT and everything else to STDERR, so
    /// `... issue-device > box.conf` saves the file and still shows the QR.
    IssueDevice {
        /// Force ANSI colour on the QR.
        ///
        /// Needed because this process usually cannot tell. Run through
        /// `kubectl exec` without a TTY, its stderr is a pipe whichever way
        /// the operator's own terminal is set up, so the automatic check says
        /// "not a terminal" exactly when a human is watching. Colour is what
        /// makes the QR scannable on a dark background (render_qr_terminal),
        /// so the caller that knows has to say.
        #[arg(long, conflicts_with = "no_color")]
        color: bool,
        /// Force it off, for output that is being captured.
        #[arg(long)]
        no_color: bool,
        /// Skip the QR entirely. For a laptop, where the `.conf` is imported
        /// as a file and a QR is decoration.
        #[arg(long)]
        no_qr: bool,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "genaryx_web=info,tower_http=warn".into()),
        )
        .init();

    match Cli::parse().cmd {
        Cmd::PreviewKey { out, x25519 } => {
            match genaryx_api::policy::preview::generate_key_file(&out, x25519) {
                Ok(recipient) => println!("{recipient}"),
                Err(e) => {
                    eprintln!("genaryx-web: {e}");
                    std::process::exit(1);
                }
            }
        }
        Cmd::ApproverJwks { key_file } => {
            match genaryx_api::policy::approver::jwks_for_key_file(&key_file) {
                Ok(json) => println!("{json}"),
                Err(e) => {
                    eprintln!("genaryx-web: {e}");
                    std::process::exit(1);
                }
            }
        }
        Cmd::Doctor => {
            let report = doctor::run();
            doctor::print(&report);
            if !report.all_ok() {
                std::process::exit(1);
            }
        }
        Cmd::SetPassword {
            username,
            state_dir,
        } => {
            let dir = state_dir.unwrap_or_else(Config::default_state_dir);
            let path = dir.join("operator.json");
            let mut pw = String::new();
            if std::io::stdin()
                .lines()
                .next()
                .map(|l| {
                    pw = l.unwrap_or_default();
                })
                .is_none()
            {
                eprintln!("genaryx-web: no password on stdin");
                std::process::exit(2);
            }
            match auth::set_operator(&path, &username, pw.trim_end_matches(['\r', '\n'])) {
                Ok(()) => {
                    println!("operator '{username}' set in {}", path.display());
                    // On stderr, so stdout stays the one line scripts may read.
                    eprintln!(
                        "a console already running with no operator picks this account up at \
                         its next sign-in; one that already holds an operator keeps the \
                         previous password until it is restarted"
                    );
                }
                Err(e) => {
                    eprintln!("genaryx-web: {e}");
                    std::process::exit(1);
                }
            }
        }
        Cmd::IssueDevice {
            color,
            no_color,
            no_qr,
        } => {
            // No bus: this runs as a one-shot process with no console actor
            // around it, so there is no signature or operator identity to
            // attribute the action to. Passing None makes the journal record
            // it honestly as unattributed rather than inventing an author.
            let issued = match genaryx_api::remote::wg_operator::operator_wg_config(None).await {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("genaryx-web: could not issue a device: {e}");
                    std::process::exit(1);
                }
            };
            if !no_qr {
                // Explicit beats the guess in both directions; the guess is
                // only right when a human runs this directly on the box.
                let ansi = color || (!no_color && std::io::stderr().is_terminal());
                match genaryx_api::remote::wg_operator::render_qr_terminal(&issued.conf, ansi) {
                    Ok(qr) => eprintln!("\n{qr}"),
                    // A QR is a convenience; the config above is the thing.
                    // Failing the whole command over the decoration would mean
                    // minting a peer and then refusing to hand over its config.
                    Err(e) => eprintln!("genaryx-web: no QR ({e}); the config below still works"),
                }
            }
            eprintln!(
                "\n  device      {}\n  address     {}\n  endpoint    {}\n  console     {}\n",
                issued.peer_public_key,
                issued.client_ip,
                issued.endpoint,
                issued.console_tunnel_url,
            );
            eprintln!(
                "  The config on stdout carries this device's PRIVATE key. It is not\n  \
                 stored here and cannot be shown again: issue another device if it is\n  \
                 lost, and revoke {} from the console.\n",
                issued.peer_public_key,
            );
            print!("{}", issued.conf);
        }
        Cmd::Serve {
            bind,
            state_dir,
            ui,
            secure_cookies,
        } => {
            // Resolved eagerly, before this box serves a single request: a
            // revoke key is a credential that cuts an agent's authority, and
            // one variable set without the other (or a key file that cannot
            // be read) is a configuration mistake to refuse at boot, never a
            // half-working delegation_revoke discovered mid-incident. See
            // `genaryx_api::delegation::env`'s module doc.
            let delegation = match genaryx_api::delegation::env::resolve_from_env() {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("genaryx-web: {e}");
                    std::process::exit(1);
                }
            };
            // The closure secret the same way, and for the same reason: a
            // secret nobody could rely on (unreadable, empty, or under 32
            // bytes) stops the console rather than signing with it. Unset is
            // a normal box that answers "not configured" when asked to close.
            let closure = match genaryx_api::money::closure::ClosureConfig::resolve_from_env() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("genaryx-web: {e}");
                    std::process::exit(1);
                }
            };
            let cfg = Config {
                bind,
                state_dir: state_dir.unwrap_or_else(Config::default_state_dir),
                ui_dir: ui,
                secure_cookies,
                require_passkey: Config::require_passkey_from_env(),
                delegation,
                closure,
                approver_key_file: Config::approver_key_file_from_env(),
                preview_key_file: Config::preview_key_file_from_env(),
            };
            if let Some(note) = config::legacy_require_passkey_notice(
                std::env::var_os(config::LEGACY_REQUIRE_PASSKEY_ENV).is_some(),
            ) {
                tracing::warn!("{note}");
            }
            serve(cfg).await;
        }
    }
}

async fn serve(cfg: Config) {
    cfg.warn_if_exposed();
    cfg.announce_passkey_policy();
    if auth::load(&cfg.operator_file()).is_none() {
        tracing::warn!(
            file = %cfg.operator_file().display(),
            "no operator account yet: run `genaryx-web set-password --username <name>` \
             (password on stdin). Every sign-in is refused until it has run; after that \
             the next one picks the account up, with no restart."
        );
    }

    // Say which panels will be empty and why, before serving a single request.
    // An operator who never runs `doctor` still gets told.
    doctor::log(&doctor::run());

    // The console's own bus, fed exactly as the desktop shell feeds it. The
    // sender is created first and handed to the feeder, so every event the
    // feeder produces lands on the same channel the SSE streams read.
    let (events_tx, _) = tokio::sync::broadcast::channel(512);
    let bus = match genaryx_api::bus::feed::bootstrap(SseSink(events_tx.clone())) {
        Ok(b) => genaryx_api::bus::AppState {
            events_dir: Some(b.events_dir),
            source_events_dir: Some(b.source_events_dir),
            mode: b.mode,
        },
        Err(e) => {
            // Fail-closed, exactly as the desktop shell does: a bus that will
            // not open degrades the Bus Explorer, it never stops the console
            // serving the planes that are fine.
            tracing::error!(error = %e, "bus startup failed; the Bus Explorer will be empty");
            genaryx_api::bus::AppState {
                events_dir: None,
                source_events_dir: None,
                mode: genaryx_api::bus::BusMode::Unavailable {
                    reason: e.to_string(),
                },
            }
        }
    };
    let ctx = Arc::new(Ctx::bootstrap(cfg, bus, events_tx));
    ctx.resolve();

    let app = app(Arc::clone(&ctx));
    let listener = match tokio::net::TcpListener::bind(ctx.cfg.bind).await {
        Ok(l) => l,
        Err(e) => {
            tracing::error!(bind = %ctx.cfg.bind, error = %e, "cannot bind");
            std::process::exit(1);
        }
    };
    tracing::info!(bind = %ctx.cfg.bind, "genaryx-web ready");
    let make = app.into_make_service_with_connect_info::<SocketAddr>();
    if let Err(e) = axum::serve(listener, make).await {
        tracing::error!(error = %e, "server stopped");
    }
}

/// Build the router for a resolved [`Ctx`]. Extracted from [`serve`] so the
/// same routes are exercised by tests (via `oneshot`) rather than only bound
/// to a socket. The static-file fallback is attached only when a UI dir is
/// configured, exactly as in production.
fn app(ctx: Arc<Ctx>) -> Router {
    let api = Router::new()
        .route("/auth/session", get(session))
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/webauthn/passkeys", get(webauthn_list))
        .route("/webauthn/passkeys/remove", post(webauthn_remove))
        .route("/webauthn/register/start", post(webauthn_register_start))
        .route("/webauthn/register/finish", post(webauthn_register_finish))
        .route("/webauthn/action/start", post(webauthn_action_start))
        .route("/command/{name}", post(command))
        .route("/events", get(events));

    let mut app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .nest("/api", api);

    if let Some(dir) = ctx.cfg.ui_dir.clone() {
        // A single-page app: unknown paths are routes, not missing files, so
        // they fall back to index.html rather than 404ing.
        let index = dir.join("index.html");
        app = app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)));
    }

    // 1 MiB, well under axum's own built-in 2 MiB default for Bytes-based
    // extractors (Json among them): this router's largest legitimate body is
    // a WebAuthn attestation, and a lower explicit cap here is the one that
    // actually reflects what this console expects to receive, rather than a
    // number chosen for something else.
    app.layer(DefaultBodyLimit::max(1 << 20))
        .layer(security_header(
            axum::http::header::CONTENT_SECURITY_POLICY,
            CONTENT_SECURITY_POLICY,
        ))
        .layer(security_header(axum::http::header::X_FRAME_OPTIONS, "DENY"))
        .layer(security_header(
            axum::http::header::X_CONTENT_TYPE_OPTIONS,
            "nosniff",
        ))
        .layer(security_header(
            axum::http::header::REFERRER_POLICY,
            "no-referrer",
        ))
        .with_state(ctx)
}

/// What every response may load and where it may be framed (F-017). The
/// console is one page: its own script, style, image and font files, and its
/// own API. Nothing may frame it, and nothing else may load. `style-src` keeps
/// `'unsafe-inline'` for now, because the UI's component styles are not yet
/// all in files. Tightening that is a separate change.
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

/// One response header, set on every response the router produces.
fn security_header(
    name: axum::http::HeaderName,
    value: &'static str,
) -> SetResponseHeaderLayer<axum::http::HeaderValue> {
    SetResponseHeaderLayer::overriding(name, axum::http::HeaderValue::from_static(value))
}

/// Bridges the shared bus feeder onto this process's broadcast channel.
struct SseSink(tokio::sync::broadcast::Sender<genaryx_api::events::UiEvent>);

impl genaryx_api::bus::feed::EventSink for SseSink {
    fn emit(&self, event: genaryx_api::events::UiEvent) {
        // A send with no subscribers is not an error: nobody has the console
        // open, and the store still has the event when they do.
        let _ = self.0.send(event);
    }
}

// ---------------------------------------------------------------------------
// auth
// ---------------------------------------------------------------------------

/// Either login shape: a local `username`+`password`, or an OIDC `id_token`.
/// All fields optional so one endpoint accepts both; `login` decides which
/// path by what is present (a token takes precedence).
#[derive(Deserialize)]
struct Credentials {
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    id_token: Option<String>,
}

/// Who the caller is, and whether this box has an operator at all.
///
/// Answering "not configured" to an anonymous caller is deliberate: it is the
/// difference between a first-run box that needs setting up and a box whose
/// password you do not know, and the operator standing in front of it needs
/// to be told which.
async fn session(State(ctx): State<Arc<Ctx>>, jar: CookieJar) -> Response {
    let configured = ctx.operator().is_some();
    let info = jar
        .get(auth::COOKIE)
        .and_then(|c| ctx.sessions.touch(c.value()));
    Json(json!({
        "configured": configured,
        "signed_in": info.is_some(),
        "user": info.as_ref().map(|i| i.user.clone()),
        "role": info.as_ref().map(|i| i.role.as_str()),
        "method": info.as_ref().map(|i| i.method.as_str()),
        // Whether the "Sign in with your organization" option should show.
        "oidc_available": ctx.oidc.is_some(),
    }))
    .into_response()
}

/// The client address the server recorded for this request. `serve` records
/// it. A request driven through the router directly, as the tests drive it,
/// has none, and is throttled as "unknown".
struct Peer(Option<std::net::IpAddr>);

impl<S: Send + Sync> axum::extract::FromRequestParts<S> for Peer {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<axum::extract::ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip());
        Ok(Peer(ip))
    }
}

/// The answer to a password sign-in the throttle holds back (F-017): 429, with
/// `Retry-After` in whole seconds.
fn too_many_sign_ins(wait: std::time::Duration) -> Response {
    let secs = wait.as_secs().max(1);
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(axum::http::header::RETRY_AFTER, secs.to_string())],
        Json(json!({
            "error": "too many failed sign-ins; wait before trying again",
            "retry_after": secs,
        })),
    )
        .into_response()
}

async fn login(
    State(ctx): State<Arc<Ctx>>,
    jar: CookieJar,
    peer: Peer,
    Json(body): Json<Credentials>,
) -> Response {
    // An OIDC token takes precedence when present (and configured). The local
    // account stays as break-glass either way.
    let resolved = if let Some(token) = body.id_token.as_deref().filter(|t| !t.trim().is_empty()) {
        let Some(cfg) = ctx.oidc.as_ref() else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"error": "OIDC is not configured on this box"})),
            )
                .into_response();
        };
        match oidc::verify(cfg, token).await {
            // Never log the token (a bearer secret); log only the mapped user.
            Some(v) => {
                tracing::info!(user = %v.username, role = %v.role.as_str(), "signed in (oidc)");
                (v.username, v.role, auth::Method::Oidc)
            }
            None => {
                tracing::warn!("oidc sign-in refused");
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({"error": "the ID token was not accepted"})),
                )
                    .into_response();
            }
        }
    } else {
        let Some(op) = ctx.operator() else {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"error": "no operator account on this box yet"})),
            )
                .into_response();
        };
        let username = body.username.as_deref().unwrap_or_default();
        let password = body.password.as_deref().unwrap_or_default();
        // F-017: the keys are checked before the password is tried, so a held
        // key costs no password hash. Every failure counts against both keys.
        let now = std::time::Instant::now();
        let account = throttle::login_key("user", username);
        let address = throttle::login_key(
            "addr",
            &peer
                .0
                .map_or_else(|| "unknown".to_owned(), |ip| ip.to_string()),
        );
        let held = [
            ctx.sign_in_accounts.check(&account, now),
            ctx.sign_in_addresses.check(&address, now),
        ]
        .into_iter()
        .filter_map(Result::err)
        .max();
        if let Some(wait) = held {
            tracing::warn!(user = %username, "sign-in held back by the throttle");
            return too_many_sign_ins(wait);
        }
        if !auth::verify(&op, username, password) {
            ctx.sign_in_accounts.record_failure(&account, now);
            ctx.sign_in_addresses.record_failure(&address, now);
            tracing::warn!(user = %username, "sign-in refused");
            // One message for both failures: the endpoint must not say which
            // half was wrong.
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": "wrong username or password"})),
            )
                .into_response();
        }
        ctx.sign_in_accounts.record_success(&account);
        ctx.sign_in_addresses.record_success(&address);
        tracing::info!(user = %op.username, "signed in (local)");
        // The local owner account is the box's break-glass admin.
        (op.username, roles::Role::Admin, auth::Method::Local)
    };

    let (user, role, method) = resolved;
    let id = ctx.sessions.create(&user, role, method);
    let mut cookie = Cookie::new(auth::COOKIE, id);
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Strict);
    cookie.set_path("/");
    cookie.set_secure(config::cookie_is_secure(
        ctx.cfg.secure_cookies,
        &ctx.webauthn_rp.origin,
    ));
    (
        jar.add(cookie),
        Json(json!({
            "signed_in": true, "user": user,
            "role": role.as_str(), "method": method.as_str(),
        })),
    )
        .into_response()
}

async fn logout(State(ctx): State<Arc<Ctx>>, jar: CookieJar) -> Response {
    if let Some(c) = jar.get(auth::COOKIE) {
        ctx.sessions.revoke(c.value());
    }
    let mut gone = Cookie::from(auth::COOKIE);
    gone.set_path("/");
    gone.set_secure(config::cookie_is_secure(
        ctx.cfg.secure_cookies,
        &ctx.webauthn_rp.origin,
    ));
    (jar.remove(gone), Json(json!({"signed_in": false}))).into_response()
}

/// Reject anything without a live session.
// axum's `Response` is a large value, and clippy would rather it were boxed.
// It is deliberately not: a ready-made `Response` IS the error here (the exact
// status and JSON body the browser should get), and boxing it would add an
// allocation and a deref at every call site to satisfy a lint about a type we
// do not control.
#[allow(clippy::result_large_err)]
fn guard(ctx: &Arc<Ctx>, jar: &CookieJar) -> Result<auth::SessionInfo, Response> {
    jar.get(auth::COOKIE)
        .and_then(|c| ctx.sessions.touch(c.value()))
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": "not signed in"})),
            )
                .into_response()
        })
}

// ---------------------------------------------------------------------------
// WebAuthn ceremony (docs/CONSOLE-IDP.md, B3/2)
// ---------------------------------------------------------------------------

/// The two ceremony names that are NOT dispatchable commands: each names an
/// endpoint of the passkey lifecycle rather than something
/// `POST /api/command/<name>` could ever run, and `action/start` mints a
/// challenge bound to one exactly as it does for a sensitive command.
///
/// Deliberately not rows of the command table in `roles.rs`, which is the
/// DISPATCH list the command chokepoint reads: a name that cannot be dispatched
/// has no business in it.
const REMOVE_PASSKEY_CEREMONY: &str = "webauthn_remove_passkey";
const ENROLL_PASSKEY_CEREMONY: &str = "webauthn_enroll_passkey";

/// `POST /api/webauthn/action/start`'s body: which command the operator is
/// about to confirm, with the exact args the later dispatch will carry.
#[derive(Deserialize)]
struct ActionStart {
    command: String,
    #[serde(default)]
    args: Value,
}

/// The assertion envelope the browser sends back in `x-genaryx-webauthn`
/// (base64url of this JSON): the WebAuthn response's raw fields, each
/// base64url exactly as the frontend encodes the API's ArrayBuffers.
#[derive(Deserialize)]
struct AssertionEnvelope {
    credential_id: String,
    client_data_json: String,
    authenticator_data: String,
    signature: String,
}

/// `POST /api/webauthn/register/start`'s body. Optional in the request (an
/// enrollment that proves itself with an assertion sends no body at all), so
/// the handler takes it as `Option<Json<_>>`.
#[derive(Deserialize, Default)]
struct RegisterStart {
    /// The local operator account's password, the factor for a FIRST
    /// enrollment (see [`webauthn_register_start`]).
    #[serde(default)]
    operator_password: Option<String>,
}

/// `POST /api/webauthn/passkeys/remove`'s body.
#[derive(Deserialize)]
struct RemovePasskey {
    /// The enrolled credential to drop, base64url, exactly as
    /// `GET /api/webauthn/passkeys` reports it.
    credential_id: String,
    /// The local operator account's password (`genaryx-web set-password`).
    /// Required to remove the LAST enrolled passkey, and accepted in place of
    /// an assertion for any other - see [`webauthn_remove`] for why.
    #[serde(default)]
    operator_password: Option<String>,
}

/// `POST /api/webauthn/register/finish`'s body.
#[derive(Deserialize)]
struct RegisterFinish {
    #[serde(default)]
    label: String,
    credential_id: String,
    client_data_json: String,
    attestation_object: String,
}

/// The caller's enrolled passkeys (public metadata only) plus whether the
/// ceremony is required for them - the frontend's one probe before rendering
/// either the "confirm with your passkey" flow or the software-signed badge.
async fn webauthn_list(State(ctx): State<Arc<Ctx>>, jar: CookieJar) -> Response {
    let session = match guard(&ctx, &jar) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let store = match ctx.passkeys.as_ref() {
        Ok(s) => s,
        Err(e) => return store_unavailable(e),
    };
    let keys: Vec<_> = store
        .for_user(&session.user)
        .into_iter()
        .map(|k| {
            json!({
                "credential_id": k.credential_id,
                "label": k.label,
                "created_at": k.created_at,
            })
        })
        .collect();
    Json(json!({
        "passkeys": keys,
        // "will this caller's next sensitive command need an assertion", which
        // is simply "have they enrolled anything".
        "webauthn_required": !keys.is_empty(),
        // "does this box refuse a sensitive command from a caller with none",
        // so the panel can say that BEFORE the operator finds out by being
        // refused. Independent of the line above: the policy is the box's,
        // enrollment is the caller's.
        "policy_requires_passkey": ctx.cfg.require_passkey,
    }))
    .into_response()
}

/// Mint a registration challenge and return the exact
/// `PublicKeyCredentialCreationOptions` the frontend spreads into
/// `navigator.credentials.create` (decoding challenge/user.id browser-side).
///
/// Enrolling used to need nothing but a live session cookie, which is the one
/// thing this whole ceremony exists to distrust: an attacker holding a stolen
/// admin session on a box where nobody had enrolled yet could add their own
/// authenticator and then satisfy every per-action ceremony from it. "A
/// stolen session cannot pull the switch" was not true on that path, and it
/// was the COMMON path, because the software-signed fallback meant most boxes
/// had nobody enrolled.
///
/// So a challenge is minted only against a factor the session does not carry:
///
/// - **Nothing enrolled yet**: the operator password, the box's break-glass
///   credential (`genaryx-web set-password`). It is also what the recovery
///   path after a lost key lands on, so the two ends meet.
/// - **Something enrolled already**: a fresh assertion from one of those
///   keys. While a working authenticator exists, the phishing-resistant proof
///   is the one to demand, and it means the password alone cannot QUIETLY add
///   a second authenticator beside the operator's own: it would first have to
///   remove theirs ([`webauthn_remove`]), which is visible in this very list.
///
/// The factor gates the START, so no registration ceremony can even begin
/// without it; `register/finish` then rides on the one-shot, user-bound
/// challenge this mints, exactly as before.
async fn webauthn_register_start(
    State(ctx): State<Arc<Ctx>>,
    jar: CookieJar,
    headers: HeaderMap,
    body: Option<Json<RegisterStart>>,
) -> Response {
    let session = match guard(&ctx, &jar) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let store = match ctx.passkeys.as_ref() {
        Ok(s) => s,
        Err(e) => return store_unavailable(e),
    };
    let Json(body) = body.unwrap_or_default();

    if store.has_any(&session.user) {
        let Some(header) = headers.get("x-genaryx-webauthn") else {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "error": "you already have an enrolled passkey: confirm with it before \
                              enrolling another, so a session on its own cannot add one",
                    "webauthn": "assertion_required",
                })),
            )
                .into_response();
        };
        if let Err(refusal) = verify_assertion_header(
            &ctx,
            &session,
            store,
            ENROLL_PASSKEY_CEREMONY,
            &json!({}),
            header,
        ) {
            return refusal;
        }
    } else {
        let Some(password) = body.operator_password.as_deref() else {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "error": "enrolling the first passkey needs the operator password (the one \
                              `genaryx-web set-password` set): a session alone is what the \
                              ceremony exists to defend against, so it cannot mint the key that \
                              would satisfy it",
                    "webauthn": "password_required",
                })),
            )
                .into_response();
        };
        if let Err(refusal) = operator_password_ok(&ctx, password) {
            return refusal;
        }
    }

    let challenge = match ctx
        .webauthn_pending
        .mint(&session.user, webauthn::Purpose::Register)
    {
        Ok(c) => c,
        Err(e) => return ceremony_refused(&e),
    };
    Json(json!({
        "challenge": challenge,
        "rp": { "id": ctx.webauthn_rp.rp_id, "name": "Genaryx" },
        "user": {
            "id": B64URL.encode(session.user.as_bytes()),
            "name": session.user,
            "displayName": session.user,
        },
        "pubKeyCredParams": [ { "type": "public-key", "alg": -7 } ],
        "timeout": 120000,
        "attestation": "none",
        "authenticatorSelection": { "userVerification": "preferred" }
    }))
    .into_response()
}

/// Verify a `navigator.credentials.create` response and enroll the passkey.
async fn webauthn_register_finish(
    State(ctx): State<Arc<Ctx>>,
    jar: CookieJar,
    Json(body): Json<RegisterFinish>,
) -> Response {
    let session = match guard(&ctx, &jar) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let store = match ctx.passkeys.as_ref() {
        Ok(s) => s,
        Err(e) => return store_unavailable(e),
    };
    let Ok(client_data) = B64URL.decode(&body.client_data_json) else {
        return bad_request("client_data_json is not base64url");
    };
    let Ok(attestation) = B64URL.decode(&body.attestation_object) else {
        return bad_request("attestation_object is not base64url");
    };
    let Some(challenge) = challenge_of(&client_data) else {
        return bad_request("clientDataJSON carries no challenge");
    };
    match ctx.webauthn_pending.take(&session.user, &challenge) {
        Ok(webauthn::Purpose::Register) => {}
        Ok(_) => return ceremony_refused(&webauthn::WebAuthnError::Mismatch("ceremony purpose")),
        Err(e) => return ceremony_refused(&e),
    }
    let verified = match webauthn::verify_registration(
        &ctx.webauthn_rp,
        &challenge,
        &client_data,
        &attestation,
    ) {
        Ok(v) => v,
        Err(e) => return ceremony_refused(&e),
    };
    if verified.credential_id != body.credential_id {
        return ceremony_refused(&webauthn::WebAuthnError::Mismatch("credential id"));
    }
    let record = webauthn::PasskeyRecord {
        credential_id: verified.credential_id,
        public_key_x963: verified.public_key_x963,
        sign_count: verified.sign_count,
        created_at: chrono::Utc::now().to_rfc3339(),
        label: if body.label.trim().is_empty() {
            "passkey".into()
        } else {
            body.label.trim().to_string()
        },
    };
    let credential_id = record.credential_id.clone();
    if let Err(e) = store.add(&session.user, record) {
        return ceremony_refused(&e);
    }
    tracing::info!(
        user = %session.user, credential = %credential_id,
        user_verified = verified.user_verified,
        "webauthn passkey enrolled"
    );
    Json(json!({ "enrolled": true, "credential_id": credential_id })).into_response()
}

/// Remove one enrolled passkey.
///
/// An enrolled passkey used to be permanent: `PasskeyStore` could add and
/// count, and nothing could take one away, so an operator whose only
/// authenticator was lost or wiped was 428'd out of every sensitive command
/// with no way back except hand-editing `passkeys.json` on the box - shell
/// access to the box you reach THROUGH this console, as the emergency path
/// for the emergency console.
///
/// The authority to remove is deliberately never the session, since the
/// session is the exact thing the ceremony defends against:
///
/// - **While another passkey remains**: a fresh, one-shot WebAuthn assertion
///   bound to this exact credential id, from any of the caller's own enrolled
///   keys. This is the ordinary "I lost one of my two" flow, and it demands
///   the strongest proof that is still available.
/// - **The last one**: the operator password (`genaryx-web set-password`),
///   and only that. An assertion from the key being removed is a fine proof
///   of possession, and still not enough: this is the removal that takes the
///   whole box back to session-only (or, by default, to refusing outright),
///   so it is the box owner's decision. It is also the
///   only rule that works in the case that matters, a lost key, where no
///   assertion can be produced at all.
/// - The password is accepted for a non-last removal too. That adds no
///   authority it did not already have (holding it, one can remove the others
///   one at a time and then the last), and it removes the one lockout the
///   assertion-only rule would create: every enrolled key lost at once.
///
/// So the recovery story is: operator password removes what is left, and the
/// first enrollment after that needs the same password again
/// ([`webauthn_register_start`]). A stolen session alone gets neither.
async fn webauthn_remove(
    State(ctx): State<Arc<Ctx>>,
    jar: CookieJar,
    headers: HeaderMap,
    Json(body): Json<RemovePasskey>,
) -> Response {
    let session = match guard(&ctx, &jar) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let store = match ctx.passkeys.as_ref() {
        Ok(s) => s,
        Err(e) => return store_unavailable(e),
    };
    let keys = store.for_user(&session.user);
    if !keys.iter().any(|k| k.credential_id == body.credential_id) {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error": format!("webauthn: {}", webauthn::WebAuthnError::UnknownCredential)})),
        )
            .into_response();
    }
    let is_last = keys.len() == 1;

    // A supplied password is answered on its own terms: wrong is a refusal,
    // never a quiet fall-through to the assertion path.
    let password_ok = match body.operator_password.as_deref() {
        Some(pw) => match operator_password_ok(&ctx, pw) {
            Ok(()) => true,
            Err(refusal) => return refusal,
        },
        None => false,
    };

    if is_last && !password_ok {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "this is the last enrolled passkey: removing it needs the operator \
                          password (the one `genaryx-web set-password` set), because it is what \
                          takes this console back to session-only",
                "webauthn": "password_required",
            })),
        )
            .into_response();
    }
    if !password_ok {
        let Some(header) = headers.get("x-genaryx-webauthn") else {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "error": "removing a passkey needs a fresh confirmation from an enrolled \
                              passkey, or the operator password: a session alone cannot take the \
                              ceremony away",
                    "webauthn": "assertion_required",
                })),
            )
                .into_response();
        };
        let bound = json!({ "credential_id": body.credential_id });
        if let Err(refusal) = verify_assertion_header(
            &ctx,
            &session,
            store,
            REMOVE_PASSKEY_CEREMONY,
            &bound,
            header,
        ) {
            return refusal;
        }
    }

    let remaining = match store.remove(&session.user, &body.credential_id, password_ok) {
        Ok(n) => n,
        Err(e) => return ceremony_refused(&e),
    };
    tracing::warn!(
        user = %session.user, credential = %body.credential_id, remaining,
        by = if password_ok { "operator password" } else { "passkey assertion" },
        "webauthn passkey removed"
    );
    Json(json!({
        "removed": true,
        "credential_id": body.credential_id,
        "remaining": remaining,
    }))
    .into_response()
}

/// Check the local operator account's password, the box's break-glass factor
/// for the passkey lifecycle (first enrollment, last removal).
///
/// Reuses `auth::verify` untouched, including its deliberate refusal to
/// short-circuit on the username, so a wrong password always costs the same
/// Argon2 verification. The username handed to it is the operator record's
/// OWN: who the caller is was settled by the session, and what is being
/// proven here is knowledge of the box credential, not that the signed-in
/// name (an OIDC `sub`, say) happens to match the local account's.
#[allow(clippy::result_large_err)]
fn operator_password_ok(ctx: &Arc<Ctx>, password: &str) -> Result<(), Response> {
    let Some(op) = ctx.operator() else {
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "this box has no operator account, so there is no password to prove: \
                          run `genaryx-web set-password --username <name>` on the box first",
                "webauthn": "no_operator_account",
            })),
        )
            .into_response());
    };
    if !auth::verify(&op, &op.username, password) {
        tracing::warn!("operator password refused for a passkey lifecycle change");
        return Err((
            StatusCode::FORBIDDEN,
            Json(json!({"error": "the operator password was not accepted"})),
        )
            .into_response());
    }
    Ok(())
}

/// Mint a per-action challenge bound to the exact command + args the operator
/// is about to confirm, and say which credentials may answer it.
async fn webauthn_action_start(
    State(ctx): State<Arc<Ctx>>,
    jar: CookieJar,
    Json(body): Json<ActionStart>,
) -> Response {
    let session = match guard(&ctx, &jar) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let store = match ctx.passkeys.as_ref() {
        Ok(s) => s,
        Err(e) => return store_unavailable(e),
    };
    let keys = store.for_user(&session.user);
    if keys.is_empty() {
        return bad_request("no passkey enrolled; enroll one before starting an action ceremony");
    }
    let ceremonial = roles::ceremony_commands().any(|c| c == body.command.as_str())
        || body.command == REMOVE_PASSKEY_CEREMONY
        || body.command == ENROLL_PASSKEY_CEREMONY;
    if !ceremonial {
        return bad_request("this command carries no webauthn ceremony");
    }
    let args_sha256 = genaryx_signing::body_sha256_hex(canonical_args(&body.args).as_bytes());
    let challenge = match ctx.webauthn_pending.mint(
        &session.user,
        webauthn::Purpose::Action {
            command: body.command.clone(),
            args_sha256,
        },
    ) {
        Ok(c) => c,
        Err(e) => return ceremony_refused(&e),
    };
    Json(json!({
        "challenge": challenge,
        "rp_id": ctx.webauthn_rp.rp_id,
        "timeout": 120000,
        "user_verification": "required",
        "allow_credentials": keys
            .iter()
            .map(|k| json!({ "type": "public-key", "id": k.credential_id }))
            .collect::<Vec<_>>(),
    }))
    .into_response()
}

/// The per-action gate. Runs AFTER the role gate and BEFORE dispatch, only
/// for the commands whose row carries the ceremony. Fail-closed everywhere: a corrupt store, a
/// stale/foreign/replayed challenge, a binding mismatch, or a bad signature
/// all refuse. The only pass-throughs are a verified assertion, or a caller
/// with no passkey enrolled at all - the documented trial fallback, which the
/// next increment records as "software-signed" in the command journal.
// A ready-made `Response` IS the refusal here, same shape and same rationale
// as `guard` above - see its comment on why boxing it would be worse.
#[allow(clippy::result_large_err)]
fn webauthn_gate(
    ctx: &Arc<Ctx>,
    session: &auth::SessionInfo,
    name: &str,
    args: &Value,
    headers: &HeaderMap,
) -> Result<Option<genaryx_api::console_actor::ConsoleSignature>, Response> {
    let store = match ctx.passkeys.as_ref() {
        Ok(s) => s,
        Err(e) => return Err(store_unavailable(e)),
    };
    if !store.has_any(&session.user) {
        // The default: no enrolled passkey means no ceremony is possible, so
        // the command is REFUSED, and the refusal says how to enrol one. A
        // bare 403 here would read as a role problem, which it is not.
        if ctx.cfg.require_passkey {
            tracing::warn!(
                user = %session.user, command = %name,
                "webauthn: a passkey is required and none is enrolled; refused"
            );
            return Err((
                StatusCode::FORBIDDEN,
                Json(json!({
                    "error": format!(
                        "this console requires a passkey for {name}, and you have none \
                         enrolled: enrol one under Session > Passkeys, then run this again"
                    ),
                    "webauthn": "enrollment_required",
                })),
            )
                .into_response());
        }
        // The explicit fallback (GENARYX_WEB_ALLOW_SOFTWARE_CEREMONY): the
        // plane's own transport-signing fields stay, which on this shell
        // honestly read "software-signed". Logged at warning level on every
        // use, because it is a downgrade the operator chose.
        tracing::warn!(
            user = %session.user, command = %name,
            "webauthn: software-signed fallback, because GENARYX_WEB_ALLOW_SOFTWARE_CEREMONY \
             is set and no passkey is enrolled"
        );
        return Ok(None);
    }
    let Some(header) = headers.get("x-genaryx-webauthn") else {
        return Err((
            StatusCode::PRECONDITION_REQUIRED,
            Json(json!({
                "error": "a webauthn assertion is required for this command",
                "webauthn": "required",
            })),
        )
            .into_response());
    };
    let record = verify_assertion_header(ctx, session, store, name, args, header)?;
    Ok(Some(genaryx_api::console_actor::ConsoleSignature {
        alg: "webauthn-es256".to_string(),
        fpr: record.credential_id,
    }))
}

/// Verify one `x-genaryx-webauthn` header against a ceremony bound to
/// `bound_to` + `args`, and answer with the enrolled passkey that signed it.
///
/// The cryptographic middle of the gate, shared by everything that demands a
/// fresh confirmation: the sensitive-command gate above, the passkey removal
/// ([`webauthn_remove`]) and the additional enrollment
/// ([`webauthn_register_start`]). Every step is fail-closed, and the challenge
/// is consumed one-shot by the `take` below whatever happens afterwards.
#[allow(clippy::result_large_err)]
fn verify_assertion_header(
    ctx: &Arc<Ctx>,
    session: &auth::SessionInfo,
    store: &webauthn::PasskeyStore,
    bound_to: &str,
    args: &Value,
    header: &axum::http::HeaderValue,
) -> Result<webauthn::PasskeyRecord, Response> {
    let envelope: AssertionEnvelope = match header
        .to_str()
        .ok()
        .and_then(|s| B64URL.decode(s).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
    {
        Some(e) => e,
        None => return Err(bad_request("x-genaryx-webauthn is not base64url(JSON)")),
    };
    let Ok(client_data) = B64URL.decode(&envelope.client_data_json) else {
        return Err(bad_request("client_data_json is not base64url"));
    };
    let Ok(auth_data) = B64URL.decode(&envelope.authenticator_data) else {
        return Err(bad_request("authenticator_data is not base64url"));
    };
    let Ok(signature) = B64URL.decode(&envelope.signature) else {
        return Err(bad_request("signature is not base64url"));
    };
    let Some(challenge) = challenge_of(&client_data) else {
        return Err(bad_request("clientDataJSON carries no challenge"));
    };
    let purpose = ctx
        .webauthn_pending
        .take(&session.user, &challenge)
        .map_err(|e| ceremony_refused(&e))?;
    let (bound_command, bound_args) = match purpose {
        webauthn::Purpose::Action {
            command,
            args_sha256,
        } => (command, args_sha256),
        webauthn::Purpose::Register => {
            return Err(ceremony_refused(&webauthn::WebAuthnError::Mismatch(
                "ceremony purpose",
            )));
        }
    };
    if bound_command != bound_to {
        return Err(ceremony_refused(&webauthn::WebAuthnError::Mismatch(
            "bound command",
        )));
    }
    if bound_args != genaryx_signing::body_sha256_hex(canonical_args(args).as_bytes()) {
        return Err(ceremony_refused(&webauthn::WebAuthnError::Mismatch(
            "bound arguments",
        )));
    }
    let record = match store
        .for_user(&session.user)
        .into_iter()
        .find(|k| k.credential_id == envelope.credential_id)
    {
        Some(r) => r,
        None => return Err(ceremony_refused(&webauthn::WebAuthnError::WrongUser)),
    };
    let verified = webauthn::verify_assertion(
        &ctx.webauthn_rp,
        &challenge,
        &record,
        &client_data,
        &auth_data,
        &signature,
    )
    .map_err(|e| ceremony_refused(&e))?;
    if let Err(e) =
        store.update_sign_count(&session.user, &record.credential_id, verified.sign_count)
    {
        // The signature already verified; a failed counter persist weakens
        // only the clone heuristic, so say so loudly rather than refusing an
        // action the operator just physically confirmed.
        tracing::warn!(error = %e, "webauthn: could not persist sign count");
    }
    tracing::info!(
        user = %session.user, bound_to = %bound_to, credential = %record.credential_id,
        user_verified = verified.user_verified,
        "webauthn assertion verified"
    );
    Ok(record)
}

/// The canonical serialization both `action/start` and the gate hash:
/// `serde_json::Value` maps are key-sorted, so the same parsed args always
/// serialize to the same bytes and the binding cannot drift on key order.
fn canonical_args(args: &Value) -> String {
    args.to_string()
}

/// Pull the echoed challenge string out of a raw clientDataJSON.
fn challenge_of(client_data_json: &[u8]) -> Option<String> {
    serde_json::from_slice::<Value>(client_data_json)
        .ok()?
        .get("challenge")?
        .as_str()
        .map(str::to_string)
}

fn store_unavailable(why: &str) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({"error": format!("passkey store unavailable: {why}")})),
    )
        .into_response()
}

fn bad_request(msg: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({"error": msg}))).into_response()
}

fn ceremony_refused(e: &webauthn::WebAuthnError) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({"error": format!("webauthn: {e}")})),
    )
        .into_response()
}

// ---------------------------------------------------------------------------
// commands and live events
// ---------------------------------------------------------------------------

async fn command(
    State(ctx): State<Arc<Ctx>>,
    jar: CookieJar,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Option<Json<Value>>,
) -> Response {
    let session = match guard(&ctx, &jar) {
        Ok(s) => s,
        Err(r) => return r,
    };

    // Role gate (docs/CONSOLE-IDP.md): refuse before dispatch if the caller is
    // below the command's required role. One place, not per-plane.
    let need = roles::required_role(&name);
    if session.role < need {
        tracing::warn!(user = %session.user, role = %session.role.as_str(), command = %name, "role gate refused");
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"error": format!("role {} required", need.as_str())})),
        )
            .into_response();
    }

    let args = body.map(|Json(v)| v).unwrap_or_else(|| json!({}));

    // Per-action WebAuthn ceremony (docs/CONSOLE-IDP.md, B3/2): the
    // privileged few need a fresh hardware assertion on top of the role,
    // AFTER the role gate and BEFORE dispatch. Signing in gets you the
    // console; it does not get you the kill. A verified ceremony rides into
    // the command journal as sig_alg/sig_fpr (the assertion's algorithm +
    // credential id); the no-passkey trial fallback keeps the plane's own
    // honest "software-signed" fields.
    let webauthn_signature = if roles::requires_ceremony(&name) {
        match webauthn_gate(&ctx, &session, &name, &args, &headers) {
            Ok(sig) => sig,
            Err(refusal) => return refusal,
        }
    } else {
        None
    };
    // Attribute any journaled mutation to the signed-in human, not the OS
    // account running this process, and carry the WebAuthn ceremony's
    // signature fields alongside (both genaryx_api::console_actor task-locals;
    // a None signature is simply no override).
    let result = genaryx_api::console_actor::with_actor(
        Some(session.user.clone()),
        genaryx_api::console_actor::with_signature(
            webauthn_signature,
            dispatch::dispatch(&ctx, &name, args),
        ),
    )
    .await;
    match result {
        Ok(r) => r,
        Err(r) => r,
    }
}

/// The live bus, as Server-Sent Events, plus (multiplexed onto the SAME
/// connection) any live remote-tail lines.
///
/// The browser receives the bus feed as an `EventSource` (the removed
/// desktop shell delivered the same feed as a Tauri event, with an identical
/// payload and cadence, so the panels that redraw on a new event needed no
/// change when the web shell became the only one). The bus rides the
/// `bus`-named SSE event, unchanged from before the Remote panel moved here;
/// a remote tail's lines/ended marker ride their own `remote:tail-line`/
/// `remote:tail-ended` named events instead of being folded into the `bus`
/// shape they do not fit (see `ctx::RemoteTailEvent`'s own doc comment) - one
/// `EventSource` in the browser, one `addEventListener` per name.
async fn events(
    State(ctx): State<Arc<Ctx>>,
    jar: CookieJar,
) -> Result<Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>>, Response> {
    guard(&ctx, &jar)?;

    let bus_rx = ctx.events.subscribe();
    let bus_stream = futures_util::stream::unfold(bus_rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".into());
                    return Some((Ok(Event::default().event("bus").data(data)), rx));
                }
                // Lagged: this reader fell behind the bounded channel. Keep
                // the stream open and carry on from the newest events rather
                // than tearing the page's connection down.
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::debug!(dropped = n, "SSE reader lagged");
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    });

    let tail_rx = ctx.remote_tail.subscribe();
    let tail_stream = futures_util::stream::unfold(tail_rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => {
                    let (name, data) = match &ev {
                        ctx::RemoteTailEvent::Line(line) => (
                            "remote:tail-line",
                            serde_json::to_string(line).unwrap_or_else(|_| "{}".into()),
                        ),
                        ctx::RemoteTailEvent::Ended(ended) => (
                            "remote:tail-ended",
                            serde_json::to_string(ended).unwrap_or_else(|_| "{}".into()),
                        ),
                    };
                    return Some((Ok(Event::default().event(name).data(data)), rx));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::debug!(dropped = n, "remote-tail SSE reader lagged");
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    });

    let stream = futures_util::stream::select(bus_stream, tail_stream);
    Ok(Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::default()))
}

// ---------------------------------------------------------------------------
// tests: the auth + role gate on /api/command (docs/CONSOLE-IDP.md, B3/1)
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Method;
    use crate::roles::Role;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    /// A state directory of this test's own. Named per call because cargo runs
    /// these on parallel threads in one process, and a directory keyed only by
    /// pid would be shared (the passkey store is a FILE, so two tests sharing
    /// one would see each other's enrollments).
    fn test_dir() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "gw-gate-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ))
    }

    /// A hermetic Ctx over `dir`: no UI, an unavailable bus, and every plane
    /// left in its pending state (never `resolve()`d, so no network and no
    /// background tasks). Enough to exercise the auth, role and passkey gates,
    /// which run entirely BEFORE any plane is touched.
    fn ctx_at(dir: PathBuf, require_passkey: bool) -> Arc<Ctx> {
        let cfg = Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir,
            ui_dir: None,
            secure_cookies: false,
            require_passkey,
            delegation: genaryx_api::delegation::env::RevokeConfig::NotConfigured,
            closure: genaryx_api::money::closure::ClosureConfig::NotConfigured,
            approver_key_file: None,
            preview_key_file: None,
        };
        let (events_tx, _) = tokio::sync::broadcast::channel(512);
        let bus = genaryx_api::bus::AppState {
            events_dir: None,
            source_events_dir: None,
            mode: genaryx_api::bus::BusMode::Unavailable {
                reason: "test".into(),
            },
        };
        Arc::new(Ctx::bootstrap(cfg, bus, events_tx))
    }

    fn test_ctx() -> Arc<Ctx> {
        ctx_at(test_dir(), false)
    }

    /// A console configured the strict way (the default, which is what
    /// `GENARYX_WEB_ALLOW_SOFTWARE_CEREMONY` being unset means): the ceremony
    /// is mandatory, and a sensitive command with nobody enrolled is refused
    /// rather than falling back. Set on the resolved `Config` here
    /// rather than through the environment on purpose: the env is
    /// process-global and cargo runs these tests on parallel threads, so an
    /// env-var switch would leak between them.
    fn strict_ctx() -> Arc<Ctx> {
        ctx_at(test_dir(), true)
    }

    async fn post_command(ctx: &Arc<Ctx>, name: &str, cookie: Option<&str>) -> StatusCode {
        let mut req = Request::builder()
            .method("POST")
            .uri(format!("/api/command/{name}"))
            .header("content-type", "application/json");
        if let Some(c) = cookie {
            req = req.header("cookie", format!("{}={}", auth::COOKIE, c));
        }
        let req = req.body(Body::from("{}")).unwrap();
        app(Arc::clone(ctx)).oneshot(req).await.unwrap().status()
    }

    #[tokio::test]
    async fn a_command_without_a_session_is_401() {
        let ctx = test_ctx();
        assert_eq!(
            post_command(&ctx, "money_status", None).await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn a_viewer_is_403_on_an_admin_command_with_the_role_message() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("carol", Role::Viewer, Method::Oidc);
        // The router, driven directly, so we can read the body too.
        let req = Request::builder()
            .method("POST")
            .uri("/api/command/money_kill_run")
            .header("content-type", "application/json")
            .header("cookie", format!("{}={}", auth::COOKIE, sid))
            .body(Body::from("{}"))
            .unwrap();
        let resp = app(Arc::clone(&ctx)).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"], "role admin required");
    }

    #[tokio::test]
    async fn a_viewer_passes_the_gate_on_a_read() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("carol", Role::Viewer, Method::Oidc);
        // money_status is a viewer command: the gate must let it through. The
        // pending plane answers with its own status (never 401/403).
        let status = post_command(&ctx, "money_status", Some(&sid)).await;
        assert_ne!(status, StatusCode::UNAUTHORIZED);
        assert_ne!(status, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn an_admin_passes_the_gate_on_an_admin_command() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        // The gate lets an admin through to dispatch; dispatch then answers on
        // its own (no cloud in this test), but it is never the 403 gate.
        let status = post_command(&ctx, "money_kill_run", Some(&sid)).await;
        assert_ne!(status, StatusCode::FORBIDDEN);
        assert_ne!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn an_unknown_command_needs_admin_then_404s_not_403_for_admin() {
        let ctx = test_ctx();
        // A viewer is stopped by the fail-closed gate (unknown => admin).
        let sid_v = ctx.sessions.create("carol", Role::Viewer, Method::Oidc);
        assert_eq!(
            post_command(&ctx, "no_such_command", Some(&sid_v)).await,
            StatusCode::FORBIDDEN
        );
        // An admin passes the gate; dispatch then reports the unknown name.
        let sid_a = ctx.sessions.create("alice", Role::Admin, Method::Local);
        assert_ne!(
            post_command(&ctx, "no_such_command", Some(&sid_a)).await,
            StatusCode::FORBIDDEN
        );
    }

    // -- request body size cap ------------------------------------------

    /// axum's own built-in default (no layer needed) refuses `Bytes`-based
    /// extractors, `Json` among them, a body over exactly 2 MiB
    /// (2_097_152 bytes: `axum_core::ext_traits::request::DEFAULT_LIMIT`).
    /// This test sends a body of exactly that many bytes, which the
    /// built-in default does NOT refuse (it is a ceiling, not a floor under
    /// it), so it only turns 413 once this router sets its own, lower cap.
    /// The router's largest legitimate body is a WebAuthn attestation, well
    /// under 1 MiB.
    #[tokio::test]
    async fn a_two_mib_login_body_is_refused_by_the_routers_own_cap() {
        let ctx = test_ctx();
        let oversized = vec![b'x'; 2 * 1024 * 1024];
        let req = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(oversized))
            .unwrap();
        let resp = app(Arc::clone(&ctx)).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }

    // -- the per-action WebAuthn gate (docs/CONSOLE-IDP.md, B3/2) ------------

    use crate::webauthn::test_support;

    /// POST a command with an optional `x-genaryx-webauthn` header and body.
    async fn post_command_with(
        ctx: &Arc<Ctx>,
        name: &str,
        cookie: &str,
        assertion: Option<&str>,
        body: &str,
    ) -> StatusCode {
        let mut req = Request::builder()
            .method("POST")
            .uri(format!("/api/command/{name}"))
            .header("content-type", "application/json")
            .header("cookie", format!("{}={}", auth::COOKIE, cookie));
        if let Some(a) = assertion {
            req = req.header("x-genaryx-webauthn", a);
        }
        let req = req.body(Body::from(body.to_string())).unwrap();
        app(Arc::clone(ctx)).oneshot(req).await.unwrap().status()
    }

    /// Drive `POST /api/webauthn/action/start` through the real router and
    /// return the minted challenge.
    async fn start_action(ctx: &Arc<Ctx>, cookie: &str, command: &str, args: &str) -> String {
        let req = Request::builder()
            .method("POST")
            .uri("/api/webauthn/action/start")
            .header("content-type", "application/json")
            .header("cookie", format!("{}={}", auth::COOKIE, cookie))
            .body(Body::from(format!(
                "{{\"command\":\"{command}\",\"args\":{args}}}"
            )))
            .unwrap();
        let resp = app(Arc::clone(ctx)).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "action/start must succeed");
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        v["challenge"].as_str().unwrap().to_string()
    }

    /// Build the browser-side assertion header for `challenge`, signed by the
    /// test authenticator.
    fn assertion_header(ctx: &Arc<Ctx>, challenge: &str) -> String {
        let s = test_support::signer();
        let cd = test_support::client_data("webauthn.get", challenge, &ctx.webauthn_rp.origin);
        let ad = test_support::auth_data(&ctx.webauthn_rp.rp_id, 0x05, 1, None);
        let sig = test_support::assert_sign(&s, &ad, &cd);
        let envelope = json!({
            "credential_id": test_support::enrolled(&s, 0).credential_id,
            "client_data_json": B64URL.encode(&cd),
            "authenticator_data": B64URL.encode(&ad),
            "signature": B64URL.encode(&sig),
        });
        B64URL.encode(envelope.to_string())
    }

    fn enroll_test_passkey(ctx: &Arc<Ctx>, user: &str) {
        let s = test_support::signer();
        ctx.passkeys
            .as_ref()
            .expect("test store opens")
            .add(user, test_support::enrolled(&s, 0))
            .unwrap();
    }

    /// Enroll a SECOND authenticator for `user`, under its own credential id.
    fn enroll_test_passkey_id(ctx: &Arc<Ctx>, user: &str, cred_id: &[u8]) {
        let s = test_support::signer();
        ctx.passkeys
            .as_ref()
            .expect("test store opens")
            .add(user, test_support::enrolled_with_id(&s, cred_id, 0))
            .unwrap();
    }

    /// Like [`assertion_header`], for an authenticator with a chosen
    /// credential id (the removal ceremony has to say WHICH enrolled key
    /// answered, and the removal tests enroll two).
    fn assertion_header_for(ctx: &Arc<Ctx>, challenge: &str, cred_id: &[u8]) -> String {
        let s = test_support::signer();
        let cd = test_support::client_data("webauthn.get", challenge, &ctx.webauthn_rp.origin);
        let ad = test_support::auth_data(&ctx.webauthn_rp.rp_id, 0x05, 1, None);
        let sig = test_support::assert_sign(&s, &ad, &cd);
        let envelope = json!({
            "credential_id": test_support::enrolled_with_id(&s, cred_id, 0).credential_id,
            "client_data_json": B64URL.encode(&cd),
            "authenticator_data": B64URL.encode(&ad),
            "signature": B64URL.encode(&sig),
        });
        B64URL.encode(envelope.to_string())
    }

    /// POST any `/api` route with a session cookie, an optional
    /// `x-genaryx-webauthn` header and a JSON body; return the status AND the
    /// parsed body, because these gates are as much about the message the
    /// operator reads as about the number.
    async fn post_api(
        ctx: &Arc<Ctx>,
        uri: &str,
        cookie: &str,
        assertion: Option<&str>,
        body: Value,
    ) -> (StatusCode, Value) {
        let mut req = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .header("cookie", format!("{}={}", auth::COOKIE, cookie));
        if let Some(a) = assertion {
            req = req.header("x-genaryx-webauthn", a);
        }
        let resp = app(Arc::clone(ctx))
            .oneshot(req.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let parsed = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, parsed)
    }

    /// Give this box the local operator account whose password is the
    /// break-glass factor for the passkey lifecycle (first enrollment, last
    /// removal). Written through the real `auth::set_operator` and nothing
    /// else: the console picks it up from disk on its next read, as a running
    /// console does after `genaryx-web set-password` (invariant 23).
    fn set_test_operator(ctx: &Arc<Ctx>, password: &str) {
        auth::set_operator(&ctx.cfg.operator_file(), "ops", password).unwrap();
    }

    fn enrolled_ids(ctx: &Arc<Ctx>, user: &str) -> Vec<String> {
        ctx.passkeys
            .as_ref()
            .expect("test store opens")
            .for_user(user)
            .into_iter()
            .map(|k| k.credential_id)
            .collect()
    }

    // -- removing a passkey (defect 1: enrolled, then unremovable) -----------

    #[tokio::test]
    async fn a_passkey_is_removed_by_a_caller_who_confirms_with_an_enrolled_one() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice"); // cred-1
        enroll_test_passkey_id(&ctx, "alice", b"cred-2");
        let victim = B64URL.encode(b"cred-2");

        let challenge = start_action(
            &ctx,
            &sid,
            "webauthn_remove_passkey",
            &json!({ "credential_id": victim }).to_string(),
        )
        .await;
        let header = assertion_header_for(&ctx, &challenge, b"cred-1");

        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            Some(&header),
            json!({ "credential_id": victim }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        assert_eq!(body["removed"], true);
        assert_eq!(body["remaining"], 1);
        assert_eq!(enrolled_ids(&ctx, "alice"), vec![B64URL.encode(b"cred-1")]);
    }

    #[tokio::test]
    async fn removing_a_passkey_on_a_session_alone_is_refused() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        enroll_test_passkey_id(&ctx, "alice", b"cred-2");
        let victim = B64URL.encode(b"cred-2");

        // Nothing but the cookie: the exact thing the ceremony exists to
        // defend against must not be able to take the ceremony away.
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            None,
            json!({ "credential_id": victim }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["webauthn"], "assertion_required");
        assert_eq!(enrolled_ids(&ctx, "alice").len(), 2);

        // A wrong operator password is no better.
        set_test_operator(&ctx, "correct horse battery");
        let (status, _) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            None,
            json!({ "credential_id": victim, "operator_password": "not the password" }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(enrolled_ids(&ctx, "alice").len(), 2);

        // Nor is an assertion bound to a DIFFERENT credential than the one
        // being removed: the challenge names what it authorizes.
        let challenge = start_action(
            &ctx,
            &sid,
            "webauthn_remove_passkey",
            &json!({ "credential_id": B64URL.encode(b"cred-1") }).to_string(),
        )
        .await;
        let header = assertion_header_for(&ctx, &challenge, b"cred-1");
        let (status, _) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            Some(&header),
            json!({ "credential_id": victim }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(enrolled_ids(&ctx, "alice").len(), 2);
    }

    #[tokio::test]
    async fn the_last_passkey_goes_only_to_the_operator_password() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let only = B64URL.encode(b"cred-1");
        set_test_operator(&ctx, "correct horse battery");

        // An assertion from the key itself is a fine proof of possession and
        // still not enough: this removal is what downgrades the whole box.
        let challenge = start_action(
            &ctx,
            &sid,
            "webauthn_remove_passkey",
            &json!({ "credential_id": only }).to_string(),
        )
        .await;
        let header = assertion_header_for(&ctx, &challenge, b"cred-1");
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            Some(&header),
            json!({ "credential_id": only }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["webauthn"], "password_required");
        assert_eq!(enrolled_ids(&ctx, "alice").len(), 1);

        // The operator password is the recovery path, and it works with no
        // authenticator at all - the case a lost key leaves behind.
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            None,
            json!({ "credential_id": only, "operator_password": "correct horse battery" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        assert_eq!(body["remaining"], 0);
        assert!(enrolled_ids(&ctx, "alice").is_empty());
    }

    // -- enrolling a passkey (defect 3: gated by the session it defends) ----

    /// `POST /api/webauthn/register/start` with an optional operator password
    /// and an optional assertion header.
    async fn register_start(
        ctx: &Arc<Ctx>,
        cookie: &str,
        password: Option<&str>,
        assertion: Option<&str>,
    ) -> (StatusCode, Value) {
        let body = match password {
            Some(pw) => json!({ "operator_password": pw }),
            None => json!({}),
        };
        post_api(ctx, "/api/webauthn/register/start", cookie, assertion, body).await
    }

    /// Finish a registration the way the browser would, for `cred_id`.
    async fn register_finish(
        ctx: &Arc<Ctx>,
        cookie: &str,
        challenge: &str,
        cred_id: &[u8],
    ) -> (StatusCode, Value) {
        let (client_data, attestation) = test_support::registration_response(
            &ctx.webauthn_rp.rp_id,
            &ctx.webauthn_rp.origin,
            challenge,
            cred_id,
        );
        post_api(
            ctx,
            "/api/webauthn/register/finish",
            cookie,
            None,
            json!({
                "label": "a test authenticator",
                "credential_id": B64URL.encode(cred_id),
                "client_data_json": B64URL.encode(&client_data),
                "attestation_object": B64URL.encode(&attestation),
            }),
        )
        .await
    }

    #[tokio::test]
    async fn enrolling_a_first_passkey_on_a_session_alone_is_refused() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("mallory", Role::Admin, Method::Oidc);
        set_test_operator(&ctx, "correct horse battery");

        // A stolen admin session, on a box where nobody has enrolled yet, is
        // exactly the case the ceremony exists for: it must not be able to
        // mint itself an authenticator and then satisfy the ceremony from it.
        let (status, body) = register_start(&ctx, &sid, None, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["webauthn"], "password_required");
        assert!(body["challenge"].is_null(), "no challenge is minted");

        let (status, _) = register_start(&ctx, &sid, Some("not the password"), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(enrolled_ids(&ctx, "mallory").is_empty());
    }

    #[tokio::test]
    async fn a_first_enrollment_takes_the_operator_password() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        set_test_operator(&ctx, "correct horse battery");

        let (status, body) = register_start(&ctx, &sid, Some("correct horse battery"), None).await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        let challenge = body["challenge"].as_str().expect("a challenge").to_string();

        let (status, body) = register_finish(&ctx, &sid, &challenge, b"cred-1").await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        assert_eq!(body["enrolled"], true);
        assert_eq!(enrolled_ids(&ctx, "alice"), vec![B64URL.encode(b"cred-1")]);
    }

    #[tokio::test]
    async fn an_additional_enrollment_takes_an_assertion_from_an_enrolled_passkey() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        set_test_operator(&ctx, "correct horse battery");
        enroll_test_passkey(&ctx, "alice"); // cred-1

        // With a passkey already enrolled, the password is no longer the
        // factor: the strongest proof available is a touch of the key that is
        // already protecting this account, so that is what is demanded.
        let (status, body) = register_start(&ctx, &sid, Some("correct horse battery"), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["webauthn"], "assertion_required");

        let challenge = start_action(&ctx, &sid, "webauthn_enroll_passkey", "{}").await;
        let header = assertion_header_for(&ctx, &challenge, b"cred-1");
        let (status, body) = register_start(&ctx, &sid, None, Some(&header)).await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        let challenge = body["challenge"].as_str().expect("a challenge").to_string();

        let (status, body) = register_finish(&ctx, &sid, &challenge, b"cred-2").await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        assert_eq!(enrolled_ids(&ctx, "alice").len(), 2);
    }

    // -- a console that can make the ceremony mandatory (defect 2) ----------

    /// GET any `/api` route with a session cookie; status plus parsed body.
    async fn get_api(ctx: &Arc<Ctx>, uri: &str, cookie: &str) -> (StatusCode, Value) {
        let req = Request::builder()
            .method("GET")
            .uri(uri)
            .header("cookie", format!("{}={}", auth::COOKIE, cookie))
            .body(Body::empty())
            .unwrap();
        let resp = app(Arc::clone(ctx)).oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn with_the_ceremony_required_and_nothing_enrolled_every_sensitive_command_is_refused() {
        let ctx = strict_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);

        for command in roles::ceremony_commands() {
            let (status, body) = post_api(
                &ctx,
                &format!("/api/command/{command}"),
                &sid,
                None,
                json!({}),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{command} body: {body}");
            assert_eq!(body["webauthn"], "enrollment_required", "{command}");
            // Actionable, not a bare 403: it has to say what to do about it.
            let error = body["error"].as_str().unwrap_or_default();
            assert!(error.contains("passkey"), "{command}: {error}");
            assert!(error.contains("enrol"), "{command}: {error}");
        }

        // And the probe says so too, so the panel can explain it before the
        // operator finds out by being refused.
        let (status, body) = get_api(&ctx, "/api/webauthn/passkeys", &sid).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["policy_requires_passkey"], true);
    }

    #[tokio::test]
    async fn by_default_a_sensitive_command_with_nobody_enrolled_is_refused() {
        // The production default, read through the seam the binary uses:
        // with the fallback switch unset, the passkey is required. The gate
        // is called directly, so no command is dispatched while the default
        // is still wrong.
        let ctx = ctx_at(test_dir(), crate::config::require_passkey_from_switch(""));
        let session = auth::SessionInfo {
            user: "alice".into(),
            role: Role::Admin,
            method: Method::Local,
        };
        for command in roles::ceremony_commands() {
            let refusal = webauthn_gate(&ctx, &session, command, &json!({}), &HeaderMap::new());
            let Err(response) = refusal else {
                panic!(
                    "{command}: the default let a sensitive command through with nobody enrolled"
                );
            };
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{command}");
        }
    }

    #[tokio::test]
    async fn by_default_the_probe_says_the_passkey_policy_is_on() {
        let ctx = ctx_at(test_dir(), crate::config::require_passkey_from_switch(""));
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        let (status, body) = get_api(&ctx, "/api/webauthn/passkeys", &sid).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["policy_requires_passkey"], true);
    }

    #[tokio::test]
    async fn by_default_the_first_passkey_enrols_on_the_password_and_then_the_ceremony_runs() {
        let ctx = ctx_at(test_dir(), crate::config::require_passkey_from_switch(""));
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        set_test_operator(&ctx, "correct horse battery");

        // Before any enrolment the default refuses the command and says how
        // to get out of the refusal.
        let (status, body) =
            post_api(&ctx, "/api/command/money_kill_run", &sid, None, json!({})).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["webauthn"], "enrollment_required");

        // The enrolment path: the first passkey needs the operator password,
        // not the session alone.
        let (status, body) = register_start(&ctx, &sid, None, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["webauthn"], "password_required");
        let (status, body) = register_start(&ctx, &sid, Some("correct horse battery"), None).await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        let challenge = body["challenge"].as_str().expect("a challenge").to_string();
        let (status, body) = register_finish(&ctx, &sid, &challenge, b"cred-1").await;
        assert_eq!(status, StatusCode::OK, "body: {body}");

        // Enrolled: the same command now asks for the assertion, which is the
        // ordinary retry signal and not the enrolment refusal.
        let (status, body) =
            post_api(&ctx, "/api/command/money_kill_run", &sid, None, json!({})).await;
        assert_eq!(status, StatusCode::PRECONDITION_REQUIRED, "body: {body}");
        assert_eq!(body["webauthn"], "required");
    }

    #[tokio::test]
    async fn with_the_ceremony_optional_the_fallback_still_runs_and_is_still_software_signed() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);

        // Today's behaviour, unchanged by the new setting's default.
        let status = post_command_with(&ctx, "money_kill_run", &sid, None, "{}").await;
        assert_ne!(status, StatusCode::FORBIDDEN);
        assert_ne!(status, StatusCode::PRECONDITION_REQUIRED);
        assert_ne!(status, StatusCode::UNAUTHORIZED);

        let (_, body) = get_api(&ctx, "/api/webauthn/passkeys", &sid).await;
        assert_eq!(body["policy_requires_passkey"], false);

        // "Journaled software-signed" is exactly this: the gate hands the
        // command layer NO ceremony override, so `CommandRecord`'s own
        // transport-signing fields are what the journal carries.
        let session = auth::SessionInfo {
            user: "alice".into(),
            role: Role::Admin,
            method: Method::Local,
        };
        let signature = webauthn_gate(
            &ctx,
            &session,
            "money_kill_run",
            &json!({}),
            &HeaderMap::new(),
        )
        .expect("the fallback passes the gate");
        assert!(signature.is_none(), "the fallback overrides nothing");
        let journaled = genaryx_api::console_actor::with_signature(signature, async {
            genaryx_api::console_actor::signature_or("es256", "software-signed")
        })
        .await;
        assert_eq!(
            journaled,
            ("es256".to_string(), "software-signed".to_string())
        );
    }

    #[tokio::test]
    async fn with_the_ceremony_required_an_enrolled_caller_takes_the_ordinary_path() {
        let ctx = strict_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");

        // Enrolled and no assertion: the ordinary 428 retry signal, NOT the
        // enrollment refusal (the frontend retries on exactly this shape).
        let (status, body) =
            post_api(&ctx, "/api/command/money_kill_run", &sid, None, json!({})).await;
        assert_eq!(status, StatusCode::PRECONDITION_REQUIRED, "body: {body}");
        assert_eq!(body["webauthn"], "required");

        // And the full ceremony passes exactly as it does without the setting.
        let challenge = start_action(&ctx, &sid, "money_kill_run", "{}").await;
        let header = assertion_header(&ctx, &challenge);
        let status = post_command_with(&ctx, "money_kill_run", &sid, Some(&header), "{}").await;
        assert_ne!(status, StatusCode::PRECONDITION_REQUIRED);
        assert_ne!(status, StatusCode::FORBIDDEN);
        assert_ne!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_corrupt_passkey_store_refuses_removal_instead_of_reading_empty() {
        let dir = test_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("passkeys.json"), "{ not json").unwrap();
        let ctx = ctx_at(dir, false);
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);

        // An unreadable store must not read as "nobody enrolled": both the
        // removal and the sensitive command refuse.
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            None,
            json!({ "credential_id": B64URL.encode(b"cred-1") }),
        )
        .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "body: {body}");
        assert_eq!(
            post_command_with(&ctx, "money_kill_run", &sid, None, "{}").await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn a_sensitive_command_with_a_passkey_and_no_assertion_is_428() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        assert_eq!(
            post_command_with(&ctx, "money_kill_run", &sid, None, "{}").await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    #[tokio::test]
    async fn a_sensitive_command_with_no_passkey_falls_back_software_signed() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        // No enrollment: the gate lets dispatch answer (trial fallback).
        let status = post_command_with(&ctx, "money_kill_run", &sid, None, "{}").await;
        assert_ne!(status, StatusCode::PRECONDITION_REQUIRED);
        assert_ne!(status, StatusCode::FORBIDDEN);
        assert_ne!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_read_command_never_asks_for_an_assertion() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        assert_ne!(
            post_command_with(&ctx, "money_status", &sid, None, "{}").await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    #[tokio::test]
    async fn the_role_gate_still_runs_before_the_webauthn_gate() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("carol", Role::Viewer, Method::Oidc);
        enroll_test_passkey(&ctx, "carol");
        // A viewer gets the ROLE refusal, never a webauthn 428: privilege
        // first, ceremony second.
        assert_eq!(
            post_command_with(&ctx, "money_kill_run", &sid, None, "{}").await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn the_full_ceremony_passes_and_its_challenge_is_one_shot() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");

        let challenge = start_action(&ctx, &sid, "money_kill_run", "{}").await;
        let header = assertion_header(&ctx, &challenge);

        // A genuine assertion passes the gate; the pending plane answers
        // downstream (whatever it answers, it is not the gate's refusals).
        let status = post_command_with(&ctx, "money_kill_run", &sid, Some(&header), "{}").await;
        assert_ne!(status, StatusCode::PRECONDITION_REQUIRED);
        assert_ne!(status, StatusCode::FORBIDDEN);
        assert_ne!(status, StatusCode::UNAUTHORIZED);

        // Replaying the SAME assertion must refuse: the challenge was
        // consumed by the first dispatch.
        assert_eq!(
            post_command_with(&ctx, "money_kill_run", &sid, Some(&header), "{}").await,
            StatusCode::FORBIDDEN
        );
    }

    // -- delegation_revoke: role gate, ceremony gate, argument binding -------
    //
    // Bound in features/the-console-revokes-a-delegation.feature. Mirrors the
    // money_kill_run tests just above exactly - same gate, same shape - since
    // delegation_revoke is admin-only and sensitive-ceremony-gated for the
    // same reason money_kill_run is (CLAUDE.md invariant 11).

    #[tokio::test]
    async fn a_viewer_is_refused_by_the_role_gate_on_delegation_revoke() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("carol", Role::Viewer, Method::Oidc);
        let (status, body) = post_api(
            &ctx,
            "/api/command/delegation_revoke",
            &sid,
            None,
            json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["error"], "role admin required");
    }

    #[tokio::test]
    async fn an_approver_is_refused_by_the_role_gate_on_delegation_revoke() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("dave", Role::Approver, Method::Oidc);
        let (status, body) = post_api(
            &ctx,
            "/api/command/delegation_revoke",
            &sid,
            None,
            json!({}),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "body: {body}");
        assert_eq!(body["error"], "role admin required");
    }

    #[tokio::test]
    async fn delegation_revoke_with_a_passkey_and_no_assertion_is_428() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        assert_eq!(
            post_command_with(&ctx, "delegation_revoke", &sid, None, "{}").await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    #[tokio::test]
    async fn delegation_revoke_with_a_valid_assertion_runs() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");

        let args =
            json!({ "subject": "agent://acme.example/bot/a", "reason": "compromised" }).to_string();
        let challenge = start_action(&ctx, &sid, "delegation_revoke", &args).await;
        let header = assertion_header(&ctx, &challenge);

        // A genuine assertion passes the gate; whatever dispatch answers next
        // (this test's Ctx has no vouchryx configured, so it is a 422
        // "not_configured" refusal from the COMMAND, not the gate), it is
        // never one of the gate's own refusals.
        let status = post_command_with(&ctx, "delegation_revoke", &sid, Some(&header), &args).await;
        assert_ne!(status, StatusCode::PRECONDITION_REQUIRED);
        assert_ne!(status, StatusCode::FORBIDDEN);
        assert_ne!(status, StatusCode::UNAUTHORIZED);
    }

    // -- policy_grant_tool: the role gate, then the same ceremony as a grant ---

    #[tokio::test]
    async fn an_approver_is_refused_by_the_role_gate_on_a_standing_grant() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("dave", Role::Approver, Method::Oidc);
        enroll_test_passkey(&ctx, "dave");
        assert_eq!(
            post_command_with(&ctx, "policy_grant_tool", &sid, None, "{}").await,
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn a_standing_grant_with_a_passkey_and_no_assertion_is_428() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        assert_eq!(
            post_command_with(&ctx, "policy_grant_tool", &sid, None, "{}").await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    #[tokio::test]
    async fn a_standing_grant_with_a_valid_assertion_passes_the_gate() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = json!({ "id": "ap_1" }).to_string();
        let challenge = start_action(&ctx, &sid, "policy_grant_tool", &args).await;
        let header = assertion_header(&ctx, &challenge);
        // This Ctx has no wardryx, so the COMMAND answers next, and whatever it
        // says, it is not one of the gate's refusals.
        let status = post_command_with(&ctx, "policy_grant_tool", &sid, Some(&header), &args).await;
        assert_ne!(status, StatusCode::PRECONDITION_REQUIRED);
        assert_ne!(status, StatusCode::FORBIDDEN);
        assert_ne!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn an_assertion_for_one_hold_does_not_open_another() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let asked = json!({ "id": "ap_1" }).to_string();
        let challenge = start_action(&ctx, &sid, "policy_grant_tool", &asked).await;
        let header = assertion_header(&ctx, &challenge);
        let other = json!({ "id": "ap_2" }).to_string();
        assert_eq!(
            post_command_with(&ctx, "policy_grant_tool", &sid, Some(&header), &other).await,
            StatusCode::FORBIDDEN
        );
    }

    // -- agent_stop / agent_lift: role gate, ceremony gate, the ceremony
    //    recorded as the first step ------------------------------------------
    //
    // Bound in features/the-console-stops-an-agent.feature. Stopping an agent
    // bans it at vouchryx and kills its runs, so it takes the passkey ceremony
    // and the admin role, like delegation_revoke and money_kill_run.

    #[tokio::test]
    async fn a_viewer_or_approver_is_refused_by_the_role_gate_on_agent_stop_and_lift() {
        let ctx = test_ctx();
        for (user, role) in [("carol", Role::Viewer), ("dave", Role::Approver)] {
            let sid = ctx.sessions.create(user, role, Method::Oidc);
            for command in ["agent_stop", "agent_lift"] {
                let (status, body) = post_api(
                    &ctx,
                    &format!("/api/command/{command}"),
                    &sid,
                    None,
                    json!({ "subject": "agent://acme.example/bots/a", "reason": "x" }),
                )
                .await;
                assert_eq!(status, StatusCode::FORBIDDEN, "{user} {command}: {body}");
                assert_eq!(body["error"], "role admin required", "{user} {command}");
            }
        }
    }

    #[tokio::test]
    async fn agent_stop_with_a_passkey_and_no_assertion_is_428() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = json!({ "subject": "agent://acme.example/bots/a", "reason": "x" }).to_string();
        assert_eq!(
            post_command_with(&ctx, "agent_stop", &sid, None, &args).await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    #[tokio::test]
    async fn agent_lift_with_a_passkey_and_no_assertion_is_428() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = json!({ "subject": "agent://acme.example/bots/a", "reason": "x" }).to_string();
        assert_eq!(
            post_command_with(&ctx, "agent_lift", &sid, None, &args).await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    /// A genuine assertion passes the gate and reaches the command, and the
    /// command's first step names the assertion that confirmed it. This test's
    /// Ctx has no vouchryx and no Cloud, so the stop is refused by the COMMAND
    /// (422, not stopped), never by the gate.
    #[tokio::test]
    async fn agent_stop_with_a_valid_assertion_reaches_the_command_and_records_the_ceremony() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = json!({ "subject": "agent://acme.example/bots/a", "reason": "compromised" });
        let challenge = start_action(&ctx, &sid, "agent_stop", &args.to_string()).await;
        let header = assertion_header(&ctx, &challenge);

        let (status, body) =
            post_api(&ctx, "/api/command/agent_stop", &sid, Some(&header), args).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["kind"], "not_stopped", "{body}");
        let first = &body["outcome"]["steps"][0];
        assert_eq!(first["step"], "ceremony", "{body}");
        assert_eq!(first["verify_result"], "confirmed:webauthn-es256", "{body}");
        let ban = &body["outcome"]["steps"][1];
        assert_eq!(ban["step"], "ban", "{body}");
        assert_eq!(ban["ok"], json!(false), "{body}");
    }

    #[tokio::test]
    async fn agent_lift_with_a_valid_assertion_reaches_the_command_and_records_the_ceremony() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = json!({ "subject": "agent://acme.example/bots/a", "reason": "cleared" });
        let challenge = start_action(&ctx, &sid, "agent_lift", &args.to_string()).await;
        let header = assertion_header(&ctx, &challenge);

        let (status, body) =
            post_api(&ctx, "/api/command/agent_lift", &sid, Some(&header), args).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["kind"], "not_lifted", "{body}");
        let first = &body["outcome"]["steps"][0];
        assert_eq!(first["step"], "ceremony", "{body}");
        assert_eq!(first["verify_result"], "confirmed:webauthn-es256", "{body}");
    }

    // -- money_close_retained (D8): role gate and ceremony gate ---------------
    //
    // Bound in features/the-console-closes-a-retained-reservation.feature.
    // Same shape as the delegation_revoke tests above: closing a retained
    // reservation settles money on the gateway, the same class of act as a
    // budget change, so it takes money_set_budget's role and the ceremony.

    fn close_args() -> String {
        json!({
            "reservation_id": 7,
            "expected_revision": "0011223344556677",
            "evidence_kind": "observed",
            "observed_microusd": 4210,
            "evidence_ref": "invoice INV-2026-10 line 14"
        })
        .to_string()
    }

    #[tokio::test]
    async fn a_viewer_or_approver_is_refused_by_the_role_gate_on_money_close_retained() {
        let ctx = test_ctx();
        for (who, role) in [("carol", Role::Viewer), ("dave", Role::Approver)] {
            let sid = ctx.sessions.create(who, role, Method::Oidc);
            let (status, body) = post_api(
                &ctx,
                "/api/command/money_close_retained",
                &sid,
                None,
                json!({}),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{who}: {body}");
            assert_eq!(body["error"], "role admin required");
        }
    }

    #[tokio::test]
    async fn money_close_retained_without_an_assertion_is_428() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        assert_eq!(
            post_command_with(&ctx, "money_close_retained", &sid, None, &close_args()).await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    #[tokio::test]
    async fn money_close_retained_with_a_valid_assertion_reaches_the_command() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = close_args();
        let challenge = start_action(&ctx, &sid, "money_close_retained", &args).await;
        let header = assertion_header(&ctx, &challenge);
        // This Ctx holds no closure secret, so the COMMAND answers its own
        // 422 not_configured: proof the gate let the assertion through.
        let (status, body) = post_api(
            &ctx,
            "/api/command/money_close_retained",
            &sid,
            Some(&header),
            serde_json::from_str(&args).unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["kind"], "not_configured", "{body}");
    }

    // -- a person's grant reaches the operator, and nothing else (invariant 46) --

    /// The token the stub wardryx mints. Invented: its signature says so, and
    /// the console never verifies one.
    fn fake_approval_token() -> String {
        let claims = json!({
            "agent_id": "agent://example.invalid/agents/held",
            "run_id": "run-held",
            "tools": ["fetch_url"],
            "max_cost_usd": 0.5,
            "exp": 4_102_444_800_i64,
            "nonce": "not-a-real-nonce",
        });
        format!(
            "{}.fake-signature-of-a-console-test",
            B64URL.encode(claims.to_string())
        )
    }

    /// A stub wardryx on a loopback port: every connection gets `body`.
    fn spawn_wardryx(body: String) -> String {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind stub");
        let base = format!("http://{}", listener.local_addr().expect("stub address"));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream);
                let mut request_body = 0usize;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                        break;
                    }
                    let length = line
                        .split_once(':')
                        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                        .and_then(|(_, value)| value.trim().parse().ok());
                    request_body = length.unwrap_or(request_body);
                }
                let _ = reader.read_exact(&mut vec![0u8; request_body]);
                let mut out = reader.into_inner();
                let _ = write!(
                    out,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = out.flush();
            }
        });
        base
    }

    /// What one grant did, driven through the real router and the real
    /// ceremony against a stub wardryx.
    struct RouterGrant {
        status: StatusCode,
        cache_control: Option<String>,
        body: Value,
        dir: PathBuf,
    }

    async fn grant_through_the_router() -> RouterGrant {
        let dir = test_dir();
        let bus_dir = dir.join("bus");
        std::fs::create_dir_all(&bus_dir).expect("bus dir");
        let ctx = ctx_at(dir.clone(), false);
        let base = spawn_wardryx(
            json!({
                "approval_id": "ap_1",
                "decision": "grant",
                "approval_token": fake_approval_token(),
            })
            .to_string(),
        );
        *ctx.policy.inner.lock().await = genaryx_api::policy::state::PolicyInner::Ready(
            genaryx_api::policy::state::PolicyClient {
                client: Arc::new(
                    genaryx_connectors::WardryxClient::new(base.as_str(), "test-token")
                        .expect("wardryx client"),
                ),
                source: genaryx_api::policy::env::EnvSource::EnvFallback,
                wardryx_url: base.clone(),
                org_domain: "wardryx.local".to_string(),
                operator: "user://wardryx.local/test".to_string(),
                host: "test".to_string(),
                sig_alg: "none",
                sig_fpr: "bearer-admin",
                bus: Some(genaryx_api::policy::state::BusHandle::from_dirs(
                    &bus_dir, &bus_dir,
                )),
            },
        );

        let sid = ctx.sessions.create("alice", Role::Approver, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = json!({ "id": "ap_1", "decision": "grant" }).to_string();
        let challenge = start_action(&ctx, &sid, "policy_decide_approval", &args).await;
        let assertion = assertion_header(&ctx, &challenge);
        let req = Request::builder()
            .method("POST")
            .uri("/api/command/policy_decide_approval")
            .header("content-type", "application/json")
            .header("cookie", format!("{}={}", auth::COOKIE, sid))
            .header("x-genaryx-webauthn", assertion)
            .body(Body::from(args))
            .unwrap();
        let resp = app(Arc::clone(&ctx)).oneshot(req).await.unwrap();
        let status = resp.status();
        let cache_control = resp
            .headers()
            .get("cache-control")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        RouterGrant {
            status,
            cache_control,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            dir,
        }
    }

    fn files_under(dir: &std::path::Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut pending = vec![dir.to_path_buf()];
        while let Some(next) = pending.pop() {
            for entry in std::fs::read_dir(&next).expect("read dir").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let bytes = std::fs::read(&path).expect("read file");
                    files.push((path, bytes));
                }
            }
        }
        files
    }

    #[tokio::test]
    async fn a_grant_through_the_router_answers_the_raw_token_and_keeps_no_copy() {
        let grant = grant_through_the_router().await;
        assert_eq!(grant.status, StatusCode::OK, "{}", grant.body);
        let token = fake_approval_token();
        assert_eq!(grant.body["approval_token"], json!(token));
        assert_eq!(grant.body["bus_recorded"], true, "{}", grant.body);
        assert_eq!(grant.cache_control.as_deref(), Some("no-store"));

        // Did not fail is not did run: the journal is there to be read.
        let files = files_under(&grant.dir);
        let names: Vec<String> = files.iter().map(|(p, _)| p.display().to_string()).collect();
        assert!(
            names.iter().any(|n| n.ends_with("console.ndjson")),
            "{names:?}"
        );
        for (path, bytes) in &files {
            for needle in std::iter::once(token.as_str()).chain(token.split('.')) {
                let found = bytes
                    .windows(needle.len())
                    .any(|window| window == needle.as_bytes());
                assert!(!found, "{} holds {needle}", path.display());
            }
        }
    }

    const CHILD_REACHED_THE_GRANT: &str = "the child reached the grant";

    /// Run by [`a_granted_token_reaches_no_log_line`] in a process of its own,
    /// because a subscriber is process-wide and `eprintln!` goes to the real
    /// stderr: only a parent can read everything this one writes.
    #[tokio::test]
    #[ignore = "a_granted_token_reaches_no_log_line runs this as a child process"]
    async fn grant_with_every_log_on() {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(std::io::stderr)
            .init();
        let grant = grant_through_the_router().await;
        assert_eq!(grant.status, StatusCode::OK);
        assert!(grant.body["bus_recorded"] == true, "the journal failed");
        assert!(
            grant.body["approval_token"].is_string(),
            "no token to keep out of the log"
        );
        println!("{CHILD_REACHED_THE_GRANT}");
    }

    #[test]
    fn a_granted_token_reaches_no_log_line() {
        let child = std::process::Command::new(std::env::current_exe().expect("this test binary"))
            .args([
                "tests::grant_with_every_log_on",
                "--exact",
                "--ignored",
                "--nocapture",
            ])
            .output()
            .expect("run the child");
        let stdout = String::from_utf8_lossy(&child.stdout);
        let stderr = String::from_utf8_lossy(&child.stderr);
        assert!(child.status.success(), "the child failed: {stderr}");

        // Did not fail is not did run. The child reached the grant, a line the
        // decide path really logs is in what was read, and so is the subscriber.
        assert!(
            stdout.contains(CHILD_REACHED_THE_GRANT),
            "measured nothing: {stdout}"
        );
        assert!(
            stderr.contains("is sent without an approver statement"),
            "this capture did not see the decide path's own log line"
        );
        assert!(
            stderr.contains("webauthn assertion verified"),
            "this capture did not see the subscriber"
        );

        let token = fake_approval_token();
        for needle in std::iter::once(token.as_str()).chain(token.split('.')) {
            assert!(!stdout.contains(needle), "stdout holds {needle}");
            assert!(!stderr.contains(needle), "stderr holds {needle}");
        }
    }

    #[tokio::test]
    async fn a_viewer_may_list_retained_reservations() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("carol", Role::Viewer, Method::Oidc);
        let (status, body) = post_api(
            &ctx,
            "/api/command/money_list_retained",
            &sid,
            None,
            json!({}),
        )
        .await;
        // The plane is pending in this Ctx, so the command answers its own
        // "bootstrapping" refusal; what matters is that no gate refused.
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["kind"], "bootstrapping", "{body}");
    }

    // A unit's central month cap: money_set_budget's role and the ceremony.

    fn unit_cap_args() -> String {
        json!({ "unit": "w2x", "budget_usd": 0.007168, "reason": "B8 lab cap" }).to_string()
    }

    #[tokio::test]
    async fn a_viewer_or_approver_is_refused_by_the_role_gate_on_money_set_unit_budget() {
        let ctx = test_ctx();
        for (who, role) in [("carol", Role::Viewer), ("dave", Role::Approver)] {
            let sid = ctx.sessions.create(who, role, Method::Oidc);
            let (status, body) = post_api(
                &ctx,
                "/api/command/money_set_unit_budget",
                &sid,
                None,
                serde_json::from_str(&unit_cap_args()).unwrap(),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{who}: {body}");
            assert_eq!(body["error"], "role admin required");
        }
    }

    #[tokio::test]
    async fn money_set_unit_budget_without_an_assertion_is_428() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        assert_eq!(
            post_command_with(&ctx, "money_set_unit_budget", &sid, None, &unit_cap_args()).await,
            StatusCode::PRECONDITION_REQUIRED
        );
    }

    #[tokio::test]
    async fn money_set_unit_budget_with_a_valid_assertion_reaches_the_command() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");
        let args = unit_cap_args();
        let challenge = start_action(&ctx, &sid, "money_set_unit_budget", &args).await;
        let header = assertion_header(&ctx, &challenge);
        // The money plane is pending in this Ctx, so the COMMAND answers its
        // own "bootstrapping" refusal: proof the gate let the assertion through.
        let (status, body) = post_api(
            &ctx,
            "/api/command/money_set_unit_budget",
            &sid,
            Some(&header),
            serde_json::from_str(&args).unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["kind"], "bootstrapping", "{body}");
    }

    #[tokio::test]
    async fn a_viewer_may_read_unit_caps() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("carol", Role::Viewer, Method::Oidc);
        let (status, body) =
            post_api(&ctx, "/api/command/money_units", &sid, None, json!({})).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["kind"], "bootstrapping", "{body}");
    }

    #[tokio::test]
    async fn an_assertion_bound_to_another_command_or_args_is_refused() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);
        enroll_test_passkey(&ctx, "alice");

        // Bound to money_set_budget, replayed against money_kill_run.
        let challenge = start_action(&ctx, &sid, "money_set_budget", "{}").await;
        let header = assertion_header(&ctx, &challenge);
        assert_eq!(
            post_command_with(&ctx, "money_kill_run", &sid, Some(&header), "{}").await,
            StatusCode::FORBIDDEN
        );

        // Bound to one args shape, dispatched with another.
        let challenge = start_action(&ctx, &sid, "money_kill_run", "{\"run_id\":\"a\"}").await;
        let header = assertion_header(&ctx, &challenge);
        assert_eq!(
            post_command_with(
                &ctx,
                "money_kill_run",
                &sid,
                Some(&header),
                "{\"run_id\":\"b\"}"
            )
            .await,
            StatusCode::FORBIDDEN
        );
    }

    // -- F-017: user verification, sign-in throttle, headers, cookie ---------

    /// A hermetic Ctx whose relying-party origin is `origin`, as a console
    /// behind TLS has it. Set before the Ctx is shared, the way `serve` sets it.
    fn ctx_with_origin(origin: &str) -> Arc<Ctx> {
        let cfg = Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            state_dir: test_dir(),
            ui_dir: None,
            secure_cookies: false,
            require_passkey: false,
            delegation: genaryx_api::delegation::env::RevokeConfig::NotConfigured,
            closure: genaryx_api::money::closure::ClosureConfig::NotConfigured,
            approver_key_file: None,
            preview_key_file: None,
        };
        let (events_tx, _) = tokio::sync::broadcast::channel(512);
        let bus = genaryx_api::bus::AppState {
            events_dir: None,
            source_events_dir: None,
            mode: genaryx_api::bus::BusMode::Unavailable {
                reason: "test".into(),
            },
        };
        let mut ctx = Ctx::bootstrap(cfg, bus, events_tx);
        ctx.webauthn_rp.origin = origin.to_string();
        Arc::new(ctx)
    }

    /// The same assertion [`assertion_header`] builds, with the authenticator
    /// flags chosen by the caller: `0x01` is presence only, `0x05` adds user
    /// verification.
    fn assertion_header_with_flags(ctx: &Arc<Ctx>, challenge: &str, flags: u8) -> String {
        let s = test_support::signer();
        let cd = test_support::client_data("webauthn.get", challenge, &ctx.webauthn_rp.origin);
        let ad = test_support::auth_data(&ctx.webauthn_rp.rp_id, flags, 1, None);
        let sig = test_support::assert_sign(&s, &ad, &cd);
        let envelope = json!({
            "credential_id": test_support::enrolled(&s, 0).credential_id,
            "client_data_json": B64URL.encode(&cd),
            "authenticator_data": B64URL.encode(&ad),
            "signature": B64URL.encode(&sig),
        });
        B64URL.encode(envelope.to_string())
    }

    /// `POST /api/auth/login` from `peer` (when the server recorded one),
    /// through the real router. Returns the status, the headers and the body.
    async fn sign_in_from(
        ctx: &Arc<Ctx>,
        peer: Option<SocketAddr>,
        username: &str,
        password: &str,
    ) -> (StatusCode, HeaderMap, Value) {
        let mut req = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "username": username, "password": password }).to_string(),
            ))
            .unwrap();
        if let Some(addr) = peer {
            req.extensions_mut()
                .insert(axum::extract::ConnectInfo(addr));
        }
        let resp = app(Arc::clone(ctx)).oneshot(req).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            headers,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// A ceremony confirmed with a presence-only tap is refused, and the same
    /// ceremony confirmed with user verification runs.
    #[tokio::test]
    async fn a_ceremony_refuses_a_presence_only_assertion() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        enroll_test_passkey(&ctx, "alice");
        let args = "{\"run_id\":\"a\"}";
        let challenge = start_action(&ctx, &sid, "money_kill_run", args).await;
        let tap = assertion_header_with_flags(&ctx, &challenge, 0x01);
        assert_eq!(
            post_command_with(&ctx, "money_kill_run", &sid, Some(&tap), args).await,
            StatusCode::FORBIDDEN,
            "a tap without verification must not run a kill"
        );
    }

    #[tokio::test]
    async fn a_ceremony_accepts_a_verified_assertion() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        enroll_test_passkey(&ctx, "alice");
        let args = "{\"run_id\":\"a\"}";
        let challenge = start_action(&ctx, &sid, "money_kill_run", args).await;
        let verified = assertion_header_with_flags(&ctx, &challenge, 0x05);
        let status = post_command_with(&ctx, "money_kill_run", &sid, Some(&verified), args).await;
        assert_ne!(
            status,
            StatusCode::FORBIDDEN,
            "a verified assertion reaches the command"
        );
        assert_ne!(status, StatusCode::PRECONDITION_REQUIRED);
    }

    /// The browser is told to ask for verification, not merely to accept it.
    #[tokio::test]
    async fn the_action_start_asks_the_authenticator_to_verify_the_user() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Local);
        enroll_test_passkey(&ctx, "alice");
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/action/start",
            &sid,
            None,
            json!({ "command": "money_kill_run", "args": { "run_id": "a" } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["user_verification"], "required", "{body}");
    }

    #[tokio::test]
    async fn every_response_carries_the_security_headers() {
        let ctx = test_ctx();
        for uri in ["/healthz", "/api/auth/session", "/no/such/page"] {
            let req = Request::builder()
                .method("GET")
                .uri(uri)
                .body(Body::empty())
                .unwrap();
            let resp = app(Arc::clone(&ctx)).oneshot(req).await.unwrap();
            let h = resp.headers();
            let csp = h
                .get("content-security-policy")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default();
            assert!(csp.contains("default-src 'self'"), "{uri}: CSP is {csp:?}");
            assert!(
                csp.contains("frame-ancestors 'none'"),
                "{uri}: CSP is {csp:?}"
            );
            assert!(csp.contains("object-src 'none'"), "{uri}: CSP is {csp:?}");
            assert_eq!(
                h.get("x-frame-options").and_then(|v| v.to_str().ok()),
                Some("DENY"),
                "{uri}"
            );
            assert_eq!(
                h.get("x-content-type-options")
                    .and_then(|v| v.to_str().ok()),
                Some("nosniff"),
                "{uri}"
            );
            assert_eq!(
                h.get("referrer-policy").and_then(|v| v.to_str().ok()),
                Some("no-referrer"),
                "{uri}"
            );
        }
    }

    /// Ten wrong passwords for one account, each from a different address,
    /// hold the account back: even the right password is refused, with a wait.
    #[tokio::test]
    async fn the_sign_in_is_throttled_per_account_after_repeated_failures() {
        let ctx = test_ctx();
        set_test_operator(&ctx, "correct horse battery");
        for i in 0..10u8 {
            let peer = Some(SocketAddr::from(([10, 0, 0, i], 40000)));
            let (status, _, body) = sign_in_from(&ctx, peer, "ops", "wrong password").await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "attempt {i}: {body}");
        }
        let peer = Some(SocketAddr::from(([10, 0, 1, 1], 40000)));
        let (status, headers, body) =
            sign_in_from(&ctx, peer, "ops", "correct horse battery").await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
        let retry = headers
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        assert!(
            retry > 0,
            "Retry-After names the wait in seconds: {headers:?}"
        );
    }

    /// Thirty failures for different names from one address hold that
    /// address back, and leave another address free to sign in.
    #[tokio::test]
    async fn the_sign_in_is_throttled_per_client_address() {
        let ctx = test_ctx();
        set_test_operator(&ctx, "correct horse battery");
        let peer = Some(SocketAddr::from(([10, 0, 0, 9], 40000)));
        for i in 0..30 {
            let (status, _, body) = sign_in_from(&ctx, peer, &format!("guess-{i}"), "x").await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "attempt {i}: {body}");
        }
        let (status, _, body) = sign_in_from(&ctx, peer, "ops", "correct horse battery").await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
        let other = Some(SocketAddr::from(([10, 0, 0, 10], 40000)));
        let (status, _, body) = sign_in_from(&ctx, other, "ops", "correct horse battery").await;
        assert_eq!(
            status,
            StatusCode::OK,
            "another address is not held back: {body}"
        );
    }

    #[tokio::test]
    async fn the_session_cookie_is_secure_over_tls() {
        let ctx = ctx_with_origin("https://console.example");
        set_test_operator(&ctx, "correct horse battery");
        let (status, headers, body) =
            sign_in_from(&ctx, None, "ops", "correct horse battery").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let cookie = headers
            .get("set-cookie")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        assert!(
            cookie.contains("Secure"),
            "served over TLS, so Secure: {cookie:?}"
        );
    }

    #[tokio::test]
    async fn the_session_cookie_stays_plain_over_plain_http() {
        let ctx = ctx_with_origin("http://localhost:7420");
        set_test_operator(&ctx, "correct horse battery");
        let (status, headers, body) =
            sign_in_from(&ctx, None, "ops", "correct horse battery").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let cookie = headers
            .get("set-cookie")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        assert!(
            !cookie.contains("Secure"),
            "plain http keeps its cookie: {cookie:?}"
        );
    }

    // -- an operator set while the console runs (stack-k8s GOTCHAS 50) ------

    /// `POST /api/auth/login` with a local username and password, through the
    /// real router. Returns the status and the parsed body.
    async fn login_local(ctx: &Arc<Ctx>, username: &str, password: &str) -> (StatusCode, Value) {
        let req = Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "username": username, "password": password }).to_string(),
            ))
            .unwrap();
        let resp = app(Arc::clone(ctx)).oneshot(req).await.unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// `GET /api/auth/session` with no cookie: the call the sign-in page makes
    /// first, to choose between "this box has no operator yet" and the form.
    async fn session_answer(ctx: &Arc<Ctx>) -> Value {
        let req = Request::builder()
            .method("GET")
            .uri("/api/auth/session")
            .body(Body::empty())
            .unwrap();
        let resp = app(Arc::clone(ctx)).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    /// The defect, end to end through the router. A console started before
    /// its operator existed read `operator.json` once, at startup, so
    /// `genaryx-web set-password` against it reported success and every
    /// sign-in still answered 503 until a restart (stack-k8s GOTCHAS 50,
    /// measured on Docker Compose with genaryx-console v1.1.34). The record is
    /// written with `auth::set_operator`, the call the CLI makes, and the
    /// context's own copy is never touched.
    #[tokio::test]
    async fn an_operator_set_after_start_signs_in_without_a_restart() {
        let ctx = test_ctx();

        let (status, body) = login_local(&ctx, "ops", "correct horse battery").await;
        assert_eq!(
            status,
            StatusCode::SERVICE_UNAVAILABLE,
            "no operator yet: {body}"
        );
        assert_eq!(body["error"], "no operator account on this box yet");

        // `genaryx-web set-password --username ops`, the console still running.
        auth::set_operator(&ctx.cfg.operator_file(), "ops", "correct horse battery").unwrap();

        let (status, body) = login_local(&ctx, "ops", "not the password at all").await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "a wrong password is still refused: {body}"
        );

        let (status, body) = login_local(&ctx, "ops", "correct horse battery").await;
        assert_eq!(status, StatusCode::OK, "signs in with no restart: {body}");
        assert_eq!(body["signed_in"], true);
        assert_eq!(body["user"], "ops");
        assert_eq!(body["method"], "local");

        // Once picked up it is held like one loaded at startup: a second
        // set-password on the running console does not replace it.
        auth::set_operator(&ctx.cfg.operator_file(), "ops", "a different passphrase").unwrap();
        let (status, _) = login_local(&ctx, "ops", "a different passphrase").await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "a held operator is not re-read"
        );
        let (status, body) = login_local(&ctx, "ops", "correct horse battery").await;
        assert_eq!(
            status,
            StatusCode::OK,
            "the held password still signs in: {body}"
        );
    }

    /// The sign-in page asks `/api/auth/session` first and, on
    /// `configured: false`, tells the operator to run set-password: the very
    /// command they have just run. It has to read the same record sign-in does.
    #[tokio::test]
    async fn the_session_route_says_configured_once_an_operator_is_set_after_start() {
        let ctx = test_ctx();
        assert_eq!(session_answer(&ctx).await["configured"], false);

        auth::set_operator(&ctx.cfg.operator_file(), "ops", "correct horse battery").unwrap();

        let answer = session_answer(&ctx).await;
        assert_eq!(answer["configured"], true, "{answer}");
        assert_eq!(
            answer["signed_in"], false,
            "configured is not signed in: {answer}"
        );
    }

    /// The third reader of the record: the operator password that enrolls the
    /// first passkey. An admin who signed in through the IdP on a box whose
    /// operator was set after start has to be able to use it too.
    #[tokio::test]
    async fn a_first_enrollment_takes_an_operator_password_set_after_start() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("alice", Role::Admin, Method::Oidc);

        auth::set_operator(&ctx.cfg.operator_file(), "ops", "correct horse battery").unwrap();

        let (status, body) = register_start(&ctx, &sid, Some("correct horse battery"), None).await;
        assert_eq!(status, StatusCode::OK, "body: {body}");
        assert!(
            body["challenge"].is_string(),
            "a challenge is minted: {body}"
        );
    }

    /// Reading the record on the request path means a sign-in can read it
    /// while set-password is still writing it. Every strict prefix of a real
    /// record has to count as no operator, never as a record that is then
    /// held and refuses the real password until a restart, and the complete
    /// file has to sign in.
    #[tokio::test]
    async fn a_half_written_operator_file_is_never_picked_up() {
        // A real record, written the way the CLI writes it, somewhere else.
        let scratch = test_dir();
        let scratch_file = scratch.join("operator.json");
        auth::set_operator(&scratch_file, "ops", "correct horse battery").unwrap();
        let whole = std::fs::read(&scratch_file).unwrap();
        let _ = std::fs::remove_dir_all(&scratch);

        let ctx = test_ctx();
        let file = ctx.cfg.operator_file();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        for cut in 0..whole.len() {
            std::fs::write(&file, &whole[..cut]).unwrap();
            let (status, body) = login_local(&ctx, "ops", "correct horse battery").await;
            assert_eq!(
                status,
                StatusCode::SERVICE_UNAVAILABLE,
                "{cut} of {} bytes must not be an operator: {body}",
                whole.len()
            );
        }

        std::fs::write(&file, &whole).unwrap();
        let (status, body) = login_local(&ctx, "ops", "correct horse battery").await;
        assert_eq!(
            status,
            StatusCode::OK,
            "the complete record signs in: {body}"
        );
    }

    /// The half of the rule this change leaves alone: an operator the console
    /// already holds is never read again, so a password changed with
    /// set-password on a running console keeps the previous one working until
    /// a restart. A control, green before the fix and after it; it goes red if
    /// the record is re-read on every request.
    #[tokio::test]
    async fn an_operator_loaded_at_startup_is_not_reread_from_disk() {
        let dir = test_dir();
        auth::set_operator(&dir.join("operator.json"), "ops", "correct horse battery").unwrap();
        let ctx = ctx_at(dir, false);

        auth::set_operator(&ctx.cfg.operator_file(), "ops", "a different passphrase").unwrap();

        let (status, _) = login_local(&ctx, "ops", "a different passphrase").await;
        assert_eq!(
            status,
            StatusCode::UNAUTHORIZED,
            "the new password is not picked up"
        );
        let (status, body) = login_local(&ctx, "ops", "correct horse battery").await;
        assert_eq!(
            status,
            StatusCode::OK,
            "the held password still signs in: {body}"
        );
    }

    // -- routes and branches the gate tests above do not reach -------------

    /// A hermetic context like [`ctx_at`], with a UI directory of the test's
    /// choosing and no IdP whatever the environment the suite runs in says:
    /// these tests assert what a box WITHOUT one answers.
    fn ctx_with(dir: PathBuf, ui_dir: Option<PathBuf>) -> Arc<Ctx> {
        let cfg = Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            state_dir: dir,
            ui_dir,
            secure_cookies: false,
            require_passkey: false,
            delegation: genaryx_api::delegation::env::RevokeConfig::NotConfigured,
            closure: genaryx_api::money::closure::ClosureConfig::NotConfigured,
            approver_key_file: None,
            preview_key_file: None,
        };
        let (events_tx, _) = tokio::sync::broadcast::channel(512);
        let bus = genaryx_api::bus::AppState {
            events_dir: None,
            source_events_dir: None,
            mode: genaryx_api::bus::BusMode::Unavailable {
                reason: "test".into(),
            },
        };
        let mut ctx = Ctx::bootstrap(cfg, bus, events_tx);
        ctx.oidc = None;
        Arc::new(ctx)
    }

    /// Any request through the router; status, headers and the raw body.
    async fn raw(ctx: &Arc<Ctx>, req: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
        let resp = app(Arc::clone(ctx)).oneshot(req).await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        (status, headers, bytes.to_vec())
    }

    /// GET with no session cookie.
    async fn get_anon(ctx: &Arc<Ctx>, uri: &str) -> (StatusCode, Value) {
        let req = Request::builder()
            .method("GET")
            .uri(uri)
            .body(Body::empty())
            .unwrap();
        let (status, _, bytes) = raw(ctx, req).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    /// POST a JSON body with no session cookie.
    async fn post_anon(ctx: &Arc<Ctx>, uri: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder()
            .method("POST")
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let (status, _, bytes) = raw(ctx, req).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn signing_out_revokes_the_session_and_expires_its_cookie() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);
        assert_ne!(
            post_command(&ctx, "money_status", Some(&sid)).await,
            StatusCode::UNAUTHORIZED
        );

        let req = Request::builder()
            .method("POST")
            .uri("/api/auth/logout")
            .header("cookie", format!("{}={}", auth::COOKIE, sid))
            .body(Body::empty())
            .unwrap();
        let (status, headers, bytes) = raw(&ctx, req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            json!({ "signed_in": false })
        );
        let cookie = headers
            .get("set-cookie")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default();
        assert!(
            cookie.starts_with(&format!("{}=", auth::COOKIE)),
            "the cookie is replaced: {cookie:?}"
        );
        assert!(!cookie.contains(&sid), "the session id is not sent back");

        // The session is gone on the server too, not only in the browser.
        assert_eq!(
            post_command(&ctx, "money_status", Some(&sid)).await,
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn signing_out_with_no_session_still_answers_signed_out() {
        let ctx = test_ctx();
        let (status, body) = post_anon(&ctx, "/api/auth/logout", json!({})).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "signed_in": false }));
    }

    #[tokio::test]
    async fn the_session_route_names_the_signed_in_user_role_and_method() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("viewer", Role::Viewer, Method::Oidc);
        let (status, body) = get_api(&ctx, "/api/auth/session", &sid).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["signed_in"], true, "{body}");
        assert_eq!(body["user"], "viewer");
        assert_eq!(body["role"], Role::Viewer.as_str());
        assert_eq!(body["method"], Method::Oidc.as_str());
        assert_eq!(body["configured"], false, "no operator.json on this box");
        assert_eq!(body["oidc_available"], ctx.oidc.is_some());

        // A cookie naming no live session is simply signed out.
        let (status, body) = get_api(&ctx, "/api/auth/session", "no-such-session").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["signed_in"], false);
        assert_eq!(body["user"], Value::Null);
        assert_eq!(body["role"], Value::Null);
    }

    #[tokio::test]
    async fn an_id_token_on_a_box_with_no_identity_provider_is_503() {
        let ctx = ctx_with(test_dir(), None);
        let (status, body) = post_anon(
            &ctx,
            "/api/auth/login",
            json!({ "id_token": "header.payload.signature" }),
        )
        .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"], "OIDC is not configured on this box");

        // A blank token is no token: the local account answers instead.
        let (status, body) = post_anon(
            &ctx,
            "/api/auth/login",
            json!({ "id_token": "   ", "username": "ops", "password": "x" }),
        )
        .await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["error"], "no operator account on this box yet");
    }

    #[tokio::test]
    async fn the_passkey_list_needs_a_session_and_says_what_the_box_requires() {
        let ctx = test_ctx();
        let (status, body) = get_anon(&ctx, "/api/webauthn/passkeys").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"], "not signed in");

        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);
        let (status, body) = get_api(&ctx, "/api/webauthn/passkeys", &sid).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["passkeys"], json!([]));
        assert_eq!(body["webauthn_required"], false);
        assert_eq!(body["policy_requires_passkey"], false);

        enroll_test_passkey(&ctx, "admin");
        let (_, body) = get_api(&ctx, "/api/webauthn/passkeys", &sid).await;
        let keys = body["passkeys"].as_array().expect("a list");
        assert_eq!(keys.len(), 1, "{body}");
        assert_eq!(keys[0]["credential_id"], B64URL.encode(b"cred-1"));
        assert_eq!(keys[0]["label"], "test key");
        assert_eq!(body["webauthn_required"], true);

        // Another caller's list is their own.
        let other = ctx.sessions.create("other", Role::Admin, Method::Local);
        let (_, body) = get_api(&ctx, "/api/webauthn/passkeys", &other).await;
        assert_eq!(body["passkeys"], json!([]));

        // The box's policy is reported whatever the caller has enrolled.
        let firm = strict_ctx();
        let sid = firm.sessions.create("admin", Role::Admin, Method::Local);
        let (_, body) = get_api(&firm, "/api/webauthn/passkeys", &sid).await;
        assert_eq!(body["policy_requires_passkey"], true);
        assert_eq!(body["webauthn_required"], false);
    }

    #[tokio::test]
    async fn a_corrupt_passkey_store_answers_503_on_every_passkey_route() {
        let dir = test_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("passkeys.json"), "{ not json").unwrap();
        let ctx = ctx_at(dir.clone(), false);
        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);

        let (status, body) = get_api(&ctx, "/api/webauthn/passkeys", &sid).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(
            body["error"]
                .as_str()
                .is_some_and(|e| e.starts_with("passkey store unavailable")),
            "{body}"
        );
        for (uri, body) in [
            (
                "/api/webauthn/register/start",
                json!({ "operator_password": "x" }),
            ),
            (
                "/api/webauthn/register/finish",
                json!({ "credential_id": "c", "client_data_json": "",
                        "attestation_object": "" }),
            ),
            (
                "/api/webauthn/action/start",
                json!({ "command": "money_kill_run", "args": {} }),
            ),
        ] {
            let (status, answer) = post_api(&ctx, uri, &sid, None, body).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{uri}: {answer}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn an_action_ceremony_needs_an_enrolled_passkey_and_a_ceremonial_command() {
        let ctx = test_ctx();
        let (status, _) = post_anon(
            &ctx,
            "/api/webauthn/action/start",
            json!({ "command": "money_kill_run" }),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);

        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/action/start",
            &sid,
            None,
            json!({ "command": "money_kill_run", "args": {} }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["error"],
            "no passkey enrolled; enroll one before starting an action ceremony"
        );

        enroll_test_passkey(&ctx, "admin");
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/action/start",
            &sid,
            None,
            json!({ "command": "money_status", "args": {} }),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["error"], "this command carries no webauthn ceremony");

        // The passkey lifecycle's own ceremony names are accepted, and the
        // answer lists exactly the caller's enrolled credentials.
        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/action/start",
            &sid,
            None,
            json!({ "command": "webauthn_remove_passkey",
                    "args": { "credential_id": B64URL.encode(b"cred-1") } }),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body["challenge"].as_str().is_some_and(|c| !c.is_empty()));
        assert_eq!(body["rp_id"], ctx.webauthn_rp.rp_id.as_str());
        assert_eq!(
            body["allow_credentials"],
            json!([{ "type": "public-key", "id": B64URL.encode(b"cred-1") }])
        );
    }

    #[tokio::test]
    async fn a_registration_that_does_not_parse_is_refused_before_anything_is_enrolled() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);
        let finish = |client_data: String, attestation: String| {
            json!({
                "credential_id": B64URL.encode(b"cred-9"),
                "client_data_json": client_data,
                "attestation_object": attestation,
            })
        };
        let origin = ctx.webauthn_rp.origin.clone();
        let never_minted = test_support::client_data("webauthn.create", "never-minted", &origin);
        let no_challenge = B64URL.encode(br#"{"type":"webauthn.create"}"#);
        let cases = [
            (
                finish("!!!".into(), String::new()),
                StatusCode::BAD_REQUEST,
                "client_data_json is not base64url",
            ),
            (
                finish(B64URL.encode(b"{}"), "!!!".into()),
                StatusCode::BAD_REQUEST,
                "attestation_object is not base64url",
            ),
            (
                finish(no_challenge, String::new()),
                StatusCode::BAD_REQUEST,
                "clientDataJSON carries no challenge",
            ),
            (
                finish(B64URL.encode(never_minted), String::new()),
                StatusCode::FORBIDDEN,
                "webauthn:",
            ),
        ];
        for (body, want, message) in cases {
            let (status, answer) =
                post_api(&ctx, "/api/webauthn/register/finish", &sid, None, body).await;
            assert_eq!(status, want, "{answer}");
            assert!(
                answer["error"]
                    .as_str()
                    .is_some_and(|e| e.starts_with(message)),
                "{answer}"
            );
        }

        // A challenge minted for an action is not a registration challenge.
        let purpose = webauthn::Purpose::Action {
            command: "money_kill_run".to_string(),
            args_sha256: "00".to_string(),
        };
        let challenge = ctx.webauthn_pending.mint("admin", purpose).unwrap();
        let client_data = test_support::client_data("webauthn.create", &challenge, &origin);
        let (status, answer) = post_api(
            &ctx,
            "/api/webauthn/register/finish",
            &sid,
            None,
            finish(B64URL.encode(client_data), String::new()),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{answer}");
        assert!(enrolled_ids(&ctx, "admin").is_empty());
    }

    #[tokio::test]
    async fn a_malformed_assertion_is_refused_before_any_signature_is_checked() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);
        enroll_test_passkey(&ctx, "admin");
        let args = json!({ "run_id": "run-1", "reason": "runaway spend" });
        let envelope = |client_data: &str, auth_data: &str, signature: &str| {
            let fields = json!({
                "credential_id": B64URL.encode(b"cred-1"),
                "client_data_json": client_data,
                "authenticator_data": auth_data,
                "signature": signature,
            });
            B64URL.encode(fields.to_string())
        };
        let with_challenge = B64URL.encode(br#"{"challenge":"c"}"#);
        let cases = [
            (
                "%%%".to_string(),
                "x-genaryx-webauthn is not base64url(JSON)",
            ),
            (
                B64URL.encode(b"not json"),
                "x-genaryx-webauthn is not base64url(JSON)",
            ),
            (envelope("!!!", "", ""), "client_data_json is not base64url"),
            (
                envelope(&with_challenge, "!!!", ""),
                "authenticator_data is not base64url",
            ),
            (
                envelope(&with_challenge, "", "!!!"),
                "signature is not base64url",
            ),
            (
                envelope(&B64URL.encode(b"{}"), "", ""),
                "clientDataJSON carries no challenge",
            ),
        ];
        for (header, message) in cases {
            let (status, body) = post_api(
                &ctx,
                "/api/command/money_kill_run",
                &sid,
                Some(&header),
                args.clone(),
            )
            .await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{message}: {body}");
            assert_eq!(body["error"], message);
        }
    }

    #[tokio::test]
    async fn an_assertion_on_a_registration_challenge_or_from_an_unknown_key_is_refused() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);
        enroll_test_passkey(&ctx, "admin");
        let args = json!({ "run_id": "run-1", "reason": "runaway spend" });

        let purpose = webauthn::Purpose::Register;
        let challenge = ctx.webauthn_pending.mint("admin", purpose).unwrap();
        let header = assertion_header(&ctx, &challenge);
        let (status, body) = post_api(
            &ctx,
            "/api/command/money_kill_run",
            &sid,
            Some(&header),
            args.clone(),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert!(
            body["error"]
                .as_str()
                .is_some_and(|e| e.starts_with("webauthn:")),
            "{body}"
        );

        // Bound to exactly this command and these arguments, and signed by a
        // credential this caller never enrolled.
        let challenge = start_action(&ctx, &sid, "money_kill_run", &args.to_string()).await;
        let header = assertion_header_for(&ctx, &challenge, b"cred-unknown");
        let (status, body) = post_api(
            &ctx,
            "/api/command/money_kill_run",
            &sid,
            Some(&header),
            args,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert!(
            body["error"]
                .as_str()
                .is_some_and(|e| e.starts_with("webauthn:")),
            "{body}"
        );
    }

    #[tokio::test]
    async fn removing_an_unknown_passkey_is_404_and_a_box_with_no_operator_has_no_password() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("admin", Role::Admin, Method::Local);
        enroll_test_passkey(&ctx, "admin");

        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            None,
            json!({ "credential_id": B64URL.encode(b"cred-404") }),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert!(
            body["error"]
                .as_str()
                .is_some_and(|e| e.starts_with("webauthn:")),
            "{body}"
        );

        let (status, body) = post_api(
            &ctx,
            "/api/webauthn/passkeys/remove",
            &sid,
            None,
            json!({ "credential_id": B64URL.encode(b"cred-1"), "operator_password": "anything" }),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert_eq!(body["webauthn"], "no_operator_account");
        assert_eq!(enrolled_ids(&ctx, "admin").len(), 1);

        let fresh = ctx.sessions.create("fresh", Role::Admin, Method::Local);
        let (status, body) = register_start(&ctx, &fresh, Some("anything"), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
        assert_eq!(body["webauthn"], "no_operator_account");
    }

    #[tokio::test]
    async fn the_live_stream_needs_a_session() {
        let ctx = test_ctx();
        let (status, body) = get_anon(&ctx, "/api/events").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["error"], "not signed in");
    }

    #[tokio::test]
    async fn the_live_stream_carries_the_bus_and_the_remote_tail_under_their_own_names() {
        let ctx = test_ctx();
        let sid = ctx.sessions.create("viewer", Role::Viewer, Method::Local);
        let req = Request::builder()
            .method("GET")
            .uri("/api/events")
            .header("cookie", format!("{}={}", auth::COOKIE, sid))
            .body(Body::empty())
            .unwrap();
        let resp = app(Arc::clone(&ctx)).oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        assert!(
            content_type.starts_with("text/event-stream"),
            "{content_type}"
        );

        use genaryx_api::remote::commands::{RemoteTailEnded, RemoteTailLine};
        let event = genaryx_api::events::mock_events(1).remove(0);
        let agent = event.agent_id.clone();
        assert!(ctx.events.send(event).is_ok(), "the stream is subscribed");
        let tail = ctx::RemoteTailEvent::Line(RemoteTailLine {
            path: "/var/log/app.log".to_string(),
            line: "tail-line-marker".to_string(),
        });
        assert!(ctx.remote_tail.send(tail).is_ok(), "the tail listens");
        let ended = ctx::RemoteTailEvent::Ended(RemoteTailEnded {
            path: "/var/log/app.log".to_string(),
            reason: "tail-ended-marker".to_string(),
        });
        assert!(ctx.remote_tail.send(ended).is_ok());

        let mut body = resp.into_body();
        let mut seen = String::new();
        let wait = std::time::Duration::from_secs(2);
        for _ in 0..8 {
            if seen.contains(&agent)
                && seen.contains("tail-line-marker")
                && seen.contains("tail-ended-marker")
            {
                break;
            }
            let frame = tokio::time::timeout(wait, body.frame())
                .await
                .expect("a frame within two seconds")
                .expect("the stream stays open")
                .expect("a readable frame");
            if let Ok(data) = frame.into_data() {
                seen.push_str(&String::from_utf8_lossy(&data));
            }
        }
        assert!(seen.contains(&agent), "the bus event arrives: {seen}");
        assert!(seen.contains("remote:tail-line"), "{seen}");
        assert!(seen.contains("tail-line-marker"), "{seen}");
        assert!(seen.contains("remote:tail-ended"), "{seen}");
        assert!(seen.contains("tail-ended-marker"), "{seen}");
    }

    #[tokio::test]
    async fn a_ui_directory_is_served_and_an_unknown_path_falls_back_to_its_index() {
        let ui = test_dir();
        std::fs::create_dir_all(&ui).unwrap();
        std::fs::write(
            ui.join("index.html"),
            "<!doctype html><title>console-index</title>",
        )
        .unwrap();
        std::fs::write(ui.join("app.js"), "console.log('ui-bundle');").unwrap();
        let ctx = ctx_with(test_dir(), Some(ui.clone()));

        for (uri, marker) in [
            ("/app.js", "ui-bundle"),
            ("/incidents/42", "console-index"),
            ("/", "console-index"),
        ] {
            let req = Request::builder()
                .method("GET")
                .uri(uri)
                .body(Body::empty())
                .unwrap();
            let (status, h, bytes) = raw(&ctx, req).await;
            assert_eq!(status, StatusCode::OK, "{uri}");
            assert!(
                String::from_utf8_lossy(&bytes).contains(marker),
                "{uri} serves {marker}"
            );
            assert_eq!(
                h.get("x-frame-options").and_then(|v| v.to_str().ok()),
                Some("DENY"),
                "{uri}"
            );
        }

        // The API and the probe are not shadowed by the fallback.
        let (status, body) = get_anon(&ctx, "/api/auth/session").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["signed_in"], false);
        let req = Request::builder()
            .method("GET")
            .uri("/healthz")
            .body(Body::empty())
            .unwrap();
        let (status, _, bytes) = raw(&ctx, req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(bytes, b"ok".to_vec());
        let _ = std::fs::remove_dir_all(ui);
    }
}
