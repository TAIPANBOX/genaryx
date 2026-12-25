//! Operator-facing WireGuard peer provisioning: mint the signed-in operator a
//! fresh peer against THIS box's own WireGuard server, so their laptop or
//! phone reaches the console over the tunnel instead of an SSH forward, and
//! revoke that peer when the device is gone.
//!
//! ## Not the same WireGuard as `commands::remote_wg_connect`
//!
//! [`super::commands::remote_wg_connect`] dials the console OUT to a remote
//! box over its own `wireguard-go`, using a keypair the console owns. This
//! module is the OPPOSITE direction: the server already runs here, and these
//! commands mint a peer so a human's device can dial IN. The two share only
//! the protocol.
//!
//! ## Two backends, chosen by what is actually reachable
//!
//! The console runs in a container on a single-box install, and a container
//! has no `NET_ADMIN`, no `/dev/net/tun` and no `wg` binary. The previous
//! version of this module shelled `wg` unconditionally and therefore refused
//! outright in exactly the deployment the product ships, which left the SSH
//! forward as the real answer while the UI offered a button that could not
//! work.
//!
//! So peer management goes through [`PeerBackend`]:
//!
//! - [`PeerBackend::Uapi`] talks to `wireguard-go`'s userspace API socket. The
//!   privileged sidecar holds the tunnel; this process holds a unix socket and
//!   needs no capability at all. This is the single-box and cluster path.
//! - [`PeerBackend::Shell`] shells `wg` against a kernel interface, for a
//!   console running directly on a box whose WireGuard someone brought up with
//!   `wg-quick`. Unchanged behaviour for that deployment.
//!
//! Resolution is by evidence, never by guessing the environment: a socket that
//! answers wins, then a `wg` binary that runs, then an honest refusal naming
//! both roads not taken.
//!
//! ## Nothing shells for keys or QR any more
//!
//! Keys are Curve25519, generated in memory by
//! [`genaryx_connectors::WgKeypair`] with exactly `wg genkey`'s clamping, and
//! the QR is rendered as SVG in Rust. `wg`, `wg genkey`, `wg pubkey` and
//! `qrencode` are no longer required for the container path at all: three
//! fewer binaries that the image must ship and that can be missing at 2am.
//!
//! ## Addresses are allocated, not assumed
//!
//! The address comes from [`genaryx_connectors::next_free_client_ip`], which
//! reads the live peer list first. The previous fixed `10.9.0.2` meant the
//! second device issued silently superseded the first, because WireGuard keeps
//! one owner per `/32`: the first laptop simply stopped receiving, with
//! nothing anywhere reporting an error.
//!
//! ## The endpoint host is configuration, never a guess
//!
//! A client `.conf` must name the address the device dials back on, and no
//! interface can report it. It comes from `GENARYX_WG_ENDPOINT_HOST`, which
//! `install.sh` writes. When it is absent this refuses and says so: the
//! previous default was one specific box's public IP, so every other
//! deployment issued configs pointing at a machine that was not theirs.
//!
//! ## Side-effect honesty
//!
//! Issuing really adds a live peer, and revoking really removes one. The
//! client's private key is returned exactly once, to the browser that asked,
//! over the console's authenticated transport: never logged, never written to
//! disk, never recoverable afterwards.

use genaryx_connectors::bounded::{self, RunError};
use genaryx_connectors::{
    InterfaceState, UapiSocket, WgKeypair, WgUapiError, hex_to_b64, next_free_client_ip,
};
use serde::Serialize;
use std::process::Command;

/// The tunnel subnet's server address: what an issued client routes back
/// through the tunnel, and the address the console answers on from inside it.
const SERVER_TUNNEL_IP: &str = "10.9.0.1";

/// Where the console itself listens, behind the tunnel's TLS terminator.
const CONSOLE_PORT: u16 = 7420;

/// The URL an operator should open once their tunnel is up.
///
/// Read from `GENARYX_WEB_ORIGIN` rather than assembled from the tunnel IP,
/// because those two answers diverged the moment the console moved behind TLS:
/// the plain `http://10.9.0.1:7420` this used to hand out is now a closed port,
/// so the card was telling operators to open an address that refuses
/// connections. The origin is the same value WebAuthn is bound to, which is
/// exactly the address that has to work.
fn console_tunnel_url() -> String {
    match std::env::var("GENARYX_WEB_ORIGIN") {
        Ok(origin) if !origin.trim().is_empty() => origin.trim().to_string(),
        // No TLS configured: the console is served plainly on the tunnel
        // address, which is what the forwarder points at in that case.
        _ => format!("http://{SERVER_TUNNEL_IP}:{CONSOLE_PORT}"),
    }
}

/// `GENARYX_WG_IFACE` override, `wg-op` otherwise. The same name `install.sh`
/// brings the sidecar up with.
fn iface_name() -> String {
    std::env::var("GENARYX_WG_IFACE").unwrap_or_else(|_| "wg-op".to_string())
}

/// Where the daemon answers, and how.
///
/// `GENARYX_WG_UAPI_SOCKET` keeps its meaning: a filesystem path when it looks
/// like one, which is the sidecar case and every deployment that exists today.
/// Anything else is read as `host:port`, which is the daemon in ANOTHER pod,
/// and then two more values are required rather than defaulted:
///
///   GENARYX_WG_UAPI_CERT   the proxy's certificate, pinned as the only root
///   GENARYX_WG_UAPI_TOKEN  the bearer the proxy checks
///
/// Required, not optional, and the reason is worth stating: a missing
/// certificate would otherwise mean "trust nothing", which fails every
/// handshake with an error about the server, and a missing token would mean
/// "send an empty bearer", which fails as an authorisation error. Both read as
/// the far end being broken. Absent configuration is named as absent
/// configuration instead.
fn uapi_endpoint() -> Result<UapiSocket, WgOperatorError> {
    let raw = std::env::var("GENARYX_WG_UAPI_SOCKET").unwrap_or_default();
    if raw.is_empty() {
        return Ok(UapiSocket::for_interface(&iface_name()));
    }
    if raw.starts_with('/') || !raw.contains(':') {
        return Ok(UapiSocket::at(raw));
    }
    let cert = std::env::var("GENARYX_WG_UAPI_CERT").unwrap_or_default();
    let token = std::env::var("GENARYX_WG_UAPI_TOKEN").unwrap_or_default();
    if cert.is_empty() || token.is_empty() {
        let missing = match (cert.is_empty(), token.is_empty()) {
            (true, true) => "GENARYX_WG_UAPI_CERT and GENARYX_WG_UAPI_TOKEN are",
            (true, false) => "GENARYX_WG_UAPI_CERT is",
            _ => "GENARYX_WG_UAPI_TOKEN is",
        };
        return Err(WgOperatorError::Misconfigured {
            message: format!(
                "GENARYX_WG_UAPI_SOCKET is {raw}, which is a network endpoint rather than a \
                 path, but {missing} not set. Reaching a tunnel daemon in another pod needs \
                 the proxy's certificate to pin and the bearer it checks; both are written \
                 into this console's Secret by install.sh."
            ),
        });
    }
    Ok(UapiSocket::tls(raw, cert, token))
}

// ============================================================================
// DTOs
// ============================================================================

/// [`operator_wg_config`]'s return: everything the frontend needs to show the
/// QR and offer the `.conf` download in one round trip.
#[derive(Debug, Clone, Serialize)]
pub struct RemoteWgOperatorConfigDto {
    /// The complete client `.conf` TEXT, private key included: what the
    /// Download button saves and what the QR encodes.
    pub conf: String,
    /// The QR as an inline SVG document. The frontend renders it directly or
    /// wraps it in a `data:image/svg+xml` URI; either way no binary image
    /// encoder is involved.
    pub qr_svg: String,
    pub client_ip: String,
    /// `host:port` the client dials.
    pub endpoint: String,
    pub server_public_key: String,
    /// The peer's public key, base64. The handle a later revoke names, and the
    /// only part of the issued identity worth keeping.
    pub peer_public_key: String,
    /// Where the console answers once the tunnel is up.
    pub console_tunnel_url: String,
}

/// One currently-authorized device.
#[derive(Debug, Clone, Serialize)]
pub struct RemoteWgPeerDto {
    /// Base64, the form `wg show` prints and a revoke names.
    pub public_key: String,
    pub allowed_ips: Vec<String>,
    /// Unix seconds of the last completed handshake, `None` if this device has
    /// never connected. A peer that was issued and never used looks exactly
    /// like one that was issued to the wrong person.
    pub last_handshake_unix: Option<u64>,
    pub endpoint: Option<String>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteWgPeersDto {
    pub iface: String,
    pub server_public_key: Option<String>,
    pub listen_port: Option<u16>,
    /// Which backend answered, so the UI can say where this came from rather
    /// than implying one uniform mechanism.
    pub backend: &'static str,
    pub peers: Vec<RemoteWgPeerDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteWgRevokeDto {
    pub public_key: String,
    /// False when the key was not configured to begin with. A revoke of an
    /// absent peer still succeeds (the end state is what was asked for), but
    /// saying which happened keeps the audit trail honest.
    pub was_present: bool,
    pub remaining_peers: usize,
}

// ============================================================================
// errors
// ============================================================================

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WgOperatorError {
    /// No WireGuard server this console can reach, by either backend. Carries
    /// the reason rather than a raw `command not found`, which reads like a
    /// missing package and sends the operator to install something that would
    /// change nothing.
    ServerNotConfigured { iface: String, message: String },
    /// Reachable, but the operation failed.
    Exec { message: String },
    /// The deployment is missing a value only it can supply.
    Misconfigured { message: String },
    /// Every address in the tunnel subnet is already assigned.
    SubnetExhausted { message: String },
}

/// Every other caller serialises this into JSON for the console, which is why
/// it went this long without a `Display`. A command-line caller has no JSON to
/// hand anyone, and `{:?}` would print the variant name and braces at an
/// operator who is trying to install the thing.
impl std::fmt::Display for WgOperatorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ServerNotConfigured { iface, message } => {
                write!(f, "no WireGuard server on {iface}: {message}")
            }
            Self::Exec { message } => write!(f, "{message}"),
            Self::Misconfigured { message } => write!(f, "{message}"),
            Self::SubnetExhausted { message } => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for WgOperatorError {}

fn exec_err(message: String) -> WgOperatorError {
    WgOperatorError::Exec { message }
}

fn not_configured(iface: &str, detail: impl std::fmt::Display) -> WgOperatorError {
    WgOperatorError::ServerNotConfigured {
        iface: iface.to_string(),
        message: format!("{detail}"),
    }
}

impl From<WgUapiError> for WgOperatorError {
    fn from(e: WgUapiError) -> Self {
        match e {
            WgUapiError::NoSocket(p) => WgOperatorError::ServerNotConfigured {
                iface: iface_name(),
                message: format!(
                    "the WireGuard tunnel is not running: no UAPI socket at {}. \
                     On a single-box install this is the `wg` service in compose.yaml; \
                     start it with `docker compose up -d wg`.",
                    p
                ),
            },
            other => exec_err(other.to_string()),
        }
    }
}

// ============================================================================
// backend selection
// ============================================================================

/// How this process reaches the WireGuard server.
#[derive(Debug, Clone)]
pub enum PeerBackend {
    /// `wireguard-go`'s userspace API socket, held by a sidecar.
    Uapi(UapiSocket),
    /// `wg` against a kernel interface on this same host.
    Shell { iface: String },
}

impl PeerBackend {
    pub fn label(&self) -> &'static str {
        match self {
            PeerBackend::Uapi(_) => "uapi",
            PeerBackend::Shell { .. } => "wg",
        }
    }
}

/// Whether this console is inside a container. Not used to refuse any more,
/// only to word the refusal: the UAPI backend works perfectly well in one.
fn containerised() -> Option<&'static str> {
    if std::env::var_os("KUBERNETES_SERVICE_HOST").is_some() {
        return Some("a Kubernetes pod");
    }
    if std::path::Path::new("/.dockerenv").exists()
        || std::path::Path::new("/run/.containerenv").exists()
    {
        return Some("a container");
    }
    None
}

/// Pick a backend by evidence: a UAPI socket that exists, else a `wg` binary
/// that runs, else refuse and name both.
fn resolve_backend() -> Result<PeerBackend, WgOperatorError> {
    let iface = iface_name();
    let sock = uapi_endpoint()?;
    if sock.exists() {
        return Ok(PeerBackend::Uapi(sock));
    }
    // A NETWORK endpoint that did not answer must not fall through. The `wg`
    // fallback below exists for a host install where the binary is genuinely
    // present; on a console configured to reach another pod, silently shelling
    // out to a kernel interface that does not exist there turns "the proxy is
    // down" into "no WireGuard server this console can reach", naming a socket
    // path nobody configured. Refuse, and name what was actually tried.
    if sock.is_network() {
        return Err(not_configured(
            &iface,
            format!(
                "the tunnel daemon at {} did not answer. It is in another pod, so there is \
                 no local interface to fall back to: check that the wg pod is running and \
                 that a NetworkPolicy admits this one.",
                sock.describe()
            ),
        ));
    }
    if bounded::system(Command::new("wg").arg("--version")).is_ok() {
        return Ok(PeerBackend::Shell { iface });
    }
    let where_ = containerised().unwrap_or("this host");
    Err(not_configured(
        &iface,
        format!(
            "no WireGuard server this console can reach. It looked for a userspace API \
             socket at {} (the `wg` sidecar service, which is how {where_} is meant to \
             reach one) and for a `wg` binary on PATH (a kernel interface on this host). \
             Neither answered. On a single-box install: `docker compose up -d wg`.",
            sock.describe()
        ),
    ))
}

// ============================================================================
// backend operations
// ============================================================================

/// One `<cli> <args>` invocation's trimmed stdout on a clean exit.
fn run(cli: &str, args: &[&str]) -> Result<String, WgOperatorError> {
    let out = bounded::system(Command::new(cli).args(args)).map_err(|e| match e {
        RunError::Io(e) if e.kind() == std::io::ErrorKind::NotFound => exec_err(format!(
            "{cli}: command not found (is it installed and on PATH?)"
        )),
        RunError::Io(e) => exec_err(format!("could not run {cli}: {e}")),
        RunError::Stopped(why) => exec_err(format!("{cli} {why}")),
    })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(exec_err(format!(
            "{cli} {} exited {}: {stderr}",
            args.join(" "),
            out.status.code().unwrap_or(-1)
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Parse `wg show <iface> dump` into the same shape the UAPI parser produces,
/// so everything downstream is backend-agnostic.
///
/// The first line is the interface (private key, public key, listen port,
/// fwmark); every later line is a peer (public key, preshared key, endpoint,
/// allowed ips, latest handshake, rx, tx, keepalive), tab-separated.
fn parse_wg_dump(dump: &str) -> InterfaceState {
    use genaryx_connectors::PeerState;
    let mut state = InterfaceState::default();
    for (i, line) in dump.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        if i == 0 {
            // Field 0 is the interface's PRIVATE key and is deliberately not
            // read: nothing here needs it, so it never enters a struct.
            if let Some(pk) = f.get(1).filter(|s| !s.is_empty() && **s != "(none)") {
                state.public_key_hex = genaryx_connectors::b64_to_hex(pk).ok();
            }
            state.listen_port = f.get(2).and_then(|s| s.parse().ok());
            continue;
        }
        let Some(pk_b64) = f.first().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Ok(public_key_hex) = genaryx_connectors::b64_to_hex(pk_b64) else {
            continue;
        };
        state.peers.push(PeerState {
            public_key_hex,
            allowed_ips: f
                .get(3)
                .filter(|s| !s.is_empty() && **s != "(none)")
                .map(|s| s.split(',').map(|c| c.trim().to_string()).collect())
                .unwrap_or_default(),
            last_handshake_unix: f
                .get(4)
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|n| *n != 0),
            endpoint: f
                .get(2)
                .filter(|s| !s.is_empty() && **s != "(none)")
                .map(|s| s.to_string()),
            rx_bytes: f.get(5).and_then(|s| s.parse().ok()).unwrap_or(0),
            tx_bytes: f.get(6).and_then(|s| s.parse().ok()).unwrap_or(0),
        });
    }
    state
}

fn read_state(backend: &PeerBackend) -> Result<InterfaceState, WgOperatorError> {
    match backend {
        PeerBackend::Uapi(sock) => Ok(sock.state()?),
        PeerBackend::Shell { iface } => {
            let dump = run("wg", &["show", iface, "dump"]).map_err(|e| match e {
                WgOperatorError::Exec { message } => {
                    not_configured(iface, format!("interface '{iface}' is not up ({message})"))
                }
                other => other,
            })?;
            Ok(parse_wg_dump(&dump))
        }
    }
}

fn add_peer(
    backend: &PeerBackend,
    public_key_hex: &str,
    client_ip: &str,
) -> Result<(), WgOperatorError> {
    let allowed = format!("{client_ip}/32");
    match backend {
        PeerBackend::Uapi(sock) => Ok(sock.add_peer(public_key_hex, &[allowed])?),
        PeerBackend::Shell { iface } => {
            let b64 = hex_to_b64(public_key_hex).map_err(|e| exec_err(e.to_string()))?;
            run("wg", &["set", iface, "peer", &b64, "allowed-ips", &allowed])?;
            // Best effort: the peer is already live either way, so a failure
            // to persist must not fail the command.
            if let Err(e) = run("wg-quick", &["save", iface]) {
                eprintln!("genaryx: wg-quick save {iface} failed, peer is live regardless: {e:?}");
            }
            Ok(())
        }
    }
}

fn remove_peer(backend: &PeerBackend, public_key_hex: &str) -> Result<(), WgOperatorError> {
    match backend {
        PeerBackend::Uapi(sock) => Ok(sock.remove_peer(public_key_hex)?),
        PeerBackend::Shell { iface } => {
            let b64 = hex_to_b64(public_key_hex).map_err(|e| exec_err(e.to_string()))?;
            run("wg", &["set", iface, "peer", &b64, "remove"])?;
            if let Err(e) = run("wg-quick", &["save", iface]) {
                eprintln!("genaryx: wg-quick save {iface} failed, peer is gone regardless: {e:?}");
            }
            Ok(())
        }
    }
}

// ============================================================================
// rendering
// ============================================================================

/// The address a device dials back on. Configuration only: no interface can
/// report it, and guessing it hands the operator a config pointing at someone
/// else's machine.
fn endpoint_host() -> Result<String, WgOperatorError> {
    match std::env::var("GENARYX_WG_ENDPOINT_HOST") {
        Ok(h) if !h.trim().is_empty() => Ok(h.trim().to_string()),
        _ => Err(WgOperatorError::Misconfigured {
            message: "GENARYX_WG_ENDPOINT_HOST is not set, so there is no address to put in \
                      the client config. It is the public address of THIS box, the one a \
                      phone dials from outside; nothing on the interface can report it. \
                      install.sh writes it into .env; set it there and restart the console."
                .to_string(),
        }),
    }
}

/// The client `.conf`: what the Download button saves and the QR encodes.
fn render_conf(
    client_private_key_b64: &str,
    client_ip: &str,
    server_public_key_b64: &str,
    endpoint: &str,
) -> String {
    format!(
        "[Interface]\nPrivateKey = {client_private_key_b64}\nAddress = {client_ip}/32\n\n\
         [Peer]\nPublicKey = {server_public_key_b64}\nEndpoint = {endpoint}\n\
         AllowedIPs = {SERVER_TUNNEL_IP}/32\nPersistentKeepalive = 25\n"
    )
}

/// The config as a scannable QR, SVG. Pure Rust: no `qrencode`, no PNG codec.
fn render_qr_svg(text: &str) -> Result<String, WgOperatorError> {
    use qrcode::QrCode;
    use qrcode::render::svg;
    let code = QrCode::new(text.as_bytes())
        .map_err(|e| exec_err(format!("could not encode the config as a QR: {e}")))?;
    let doc = code
        .render::<svg::Color>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .build();
    // The renderer emits a standalone XML document. The frontend inlines this
    // into HTML, where a leading `<?xml ... ?>` declaration is invalid, so the
    // prolog is trimmed and only the `<svg>` element is handed out.
    Ok(match doc.find("<svg") {
        Some(i) => doc[i..].to_string(),
        None => doc,
    })
}

/// The same config as a QR a phone can scan off a terminal.
///
/// `ansi` decides how it is coloured, and the choice is not cosmetic. A QR is
/// dark modules on a LIGHT field. Printed as plain block characters, the light
/// field is whatever the terminal's background happens to be, so on the dark
/// terminal most operators use the code comes out inverted, and a scanner that
/// does not try both polarities simply never sees it. With `ansi` the colours
/// are stated per line, black on white, and the terminal's theme stops
/// mattering.
///
/// Pass `false` when the output is redirected: escape codes in a file are
/// noise, and there is nothing to scan there anyway.
pub fn render_qr_terminal(text: &str, ansi: bool) -> Result<String, WgOperatorError> {
    use qrcode::QrCode;
    use qrcode::render::unicode::Dense1x2;
    let code = QrCode::new(text.as_bytes())
        .map_err(|e| exec_err(format!("could not encode the config as a QR: {e}")))?;
    // Two vertical modules per character cell, so the code stays square in a
    // terminal where cells are about twice as tall as they are wide.
    let art = code
        .render::<Dense1x2>()
        .module_dimensions(1, 1)
        .quiet_zone(true)
        .build();
    if !ansi {
        return Ok(art);
    }
    // Per line rather than once around the whole block: a terminal that wraps a
    // long line would otherwise carry the colour to the wrapped remainder and
    // paint the rest of the screen.
    Ok(art
        .lines()
        .map(|l| format!("\x1b[30;107m{l}\x1b[0m"))
        .collect::<Vec<_>>()
        .join("\n"))
}

// ============================================================================
// audit
// ============================================================================

/// Journal one peer-lifecycle action onto the console's own command journal
/// and the event bus.
///
/// Issuing a peer hands out a road into the control plane and revoking one
/// takes an operator's access away; both already require a passkey. Until this
/// existed, the strongest evidence the console produces - a human physically
/// confirming that grant on their own authenticator - was written to a log line
/// and nowhere else, so an evidence pack could show a kill but not who was
/// given the keys. `money_kill_run` and `policy_decide_approval` have journaled
/// their whole lives; this is the same act and was the odd one out.
///
/// Best-effort by design: the peer is already live on the interface by the time
/// this runs, so a journal failure must not turn a completed grant into a
/// reported error. It is logged loudly instead, because an unjournaled
/// privileged action is exactly the thing an operator needs to know about.
fn journal_peer_action(
    bus: Option<&crate::money::state::BusHandle>,
    action: &str,
    target: &str,
    detail: String,
) {
    // The whole body of this moved to `crate::journal` when the lifecycle
    // blocks needed exactly the same record and had none at all. Kept as a
    // named wrapper so this module's call sites still read as what they are.
    let _ =
        crate::journal::record_console_action(bus, action, target, serde_json::json!({}), detail);
}

fn issue_blocking() -> Result<RemoteWgOperatorConfigDto, WgOperatorError> {
    let backend = resolve_backend()?;
    let iface = iface_name();
    // Resolved BEFORE minting anything: failing after a peer is live would
    // leave an authorized device nobody holds a config for.
    let host = endpoint_host()?;
    issue_on(&backend, &iface, &host, console_tunnel_url)
}

/// The body of [`issue_blocking`] once the backend, the interface name and
/// the endpoint host are resolved, so it runs against a daemon a test stands
/// up without reading the environment.
fn issue_on(
    backend: &PeerBackend,
    iface: &str,
    host: &str,
    tunnel_url: fn() -> String,
) -> Result<RemoteWgOperatorConfigDto, WgOperatorError> {
    let state = read_state(backend)?;
    let server_public_key = state.public_key_b64().ok_or_else(|| {
        not_configured(
            iface,
            format!("interface '{iface}' reports no public key, so it is not a running server"),
        )
    })?;
    let listen_port = state.listen_port.ok_or_else(|| {
        not_configured(iface, format!("interface '{iface}' reports no listen port"))
    })?;

    let client_ip =
        next_free_client_ip(&state).ok_or_else(|| WgOperatorError::SubnetExhausted {
            message: format!(
                "every address in 10.9.0.0/24 is already assigned ({} peers). \
             Revoke a device before issuing another; handing out a duplicate address \
             would break a working device to serve a new one.",
                state.peers.len()
            ),
        })?;

    let keypair = WgKeypair::generate()
        .map_err(|e| exec_err(format!("could not generate a client keypair: {e}")))?;
    let client_public_hex = keypair.public_hex();
    let client_private_b64 =
        hex_to_b64(&keypair.private_hex()).map_err(|e| exec_err(e.to_string()))?;
    let client_public_b64 = hex_to_b64(&client_public_hex).map_err(|e| exec_err(e.to_string()))?;

    // Authorize before rendering: the operator must never walk away with a
    // config that was never going to connect.
    add_peer(backend, &client_public_hex, &client_ip)?;

    let endpoint = format!("{host}:{listen_port}");
    let conf = render_conf(
        &client_private_b64,
        &client_ip,
        &server_public_key,
        &endpoint,
    );
    let qr_svg = render_qr_svg(&conf)?;

    Ok(RemoteWgOperatorConfigDto {
        conf,
        qr_svg,
        client_ip,
        endpoint,
        server_public_key,
        peer_public_key: client_public_b64,
        console_tunnel_url: tunnel_url(),
    })
}

fn peers_blocking() -> Result<RemoteWgPeersDto, WgOperatorError> {
    let backend = resolve_backend()?;
    peers_on(&backend, iface_name)
}

/// The body of [`peers_blocking`] once the backend is resolved.
fn peers_on(
    backend: &PeerBackend,
    iface: fn() -> String,
) -> Result<RemoteWgPeersDto, WgOperatorError> {
    let state = read_state(backend)?;
    Ok(RemoteWgPeersDto {
        iface: iface(),
        server_public_key: state.public_key_b64(),
        listen_port: state.listen_port,
        backend: backend.label(),
        peers: state
            .peers
            .iter()
            .map(|p| RemoteWgPeerDto {
                public_key: hex_to_b64(&p.public_key_hex)
                    .unwrap_or_else(|_| p.public_key_hex.clone()),
                allowed_ips: p.allowed_ips.clone(),
                last_handshake_unix: p.last_handshake_unix,
                endpoint: p.endpoint.clone(),
                rx_bytes: p.rx_bytes,
                tx_bytes: p.tx_bytes,
            })
            .collect(),
    })
}

fn revoke_blocking(public_key_b64: &str) -> Result<RemoteWgRevokeDto, WgOperatorError> {
    let backend = resolve_backend()?;
    revoke_on(&backend, public_key_b64)
}

/// The body of [`revoke_blocking`] once the backend is resolved.
fn revoke_on(
    backend: &PeerBackend,
    public_key_b64: &str,
) -> Result<RemoteWgRevokeDto, WgOperatorError> {
    let hex = genaryx_connectors::b64_to_hex(public_key_b64).map_err(|e| {
        WgOperatorError::Misconfigured {
            message: format!("not a WireGuard public key: {e}"),
        }
    })?;
    let before = read_state(backend)?;
    let was_present = before.has_peer(&hex);
    remove_peer(backend, &hex)?;
    let after = read_state(backend)?;
    Ok(RemoteWgRevokeDto {
        public_key: public_key_b64.to_string(),
        was_present,
        remaining_peers: after.peers.len(),
    })
}

/// Mint the signed-in operator a fresh WireGuard peer against this box's own
/// server. Runs the blocking work on the pool, like every other connector call.
pub async fn operator_wg_config(
    bus: Option<&crate::money::state::BusHandle>,
) -> Result<RemoteWgOperatorConfigDto, WgOperatorError> {
    // The journal write happens on THIS task, not inside the blocking one:
    // `console_actor`'s signature and operator live in a task-local scope that
    // `spawn_blocking` does not carry across, so recording in there would lose
    // the very passkey attribution this exists to capture.
    let issued = tokio::task::spawn_blocking(issue_blocking)
        .await
        .unwrap_or_else(|e| {
            Err(exec_err(format!(
                "operator wg config task failed to run: {e}"
            )))
        })?;
    journal_peer_action(
        bus,
        "console.issue_wg_peer",
        &issued.peer_public_key,
        format!("issued:{}", issued.client_ip),
    );
    Ok(issued)
}

/// Every device currently authorized on the tunnel.
pub async fn operator_wg_peers() -> Result<RemoteWgPeersDto, WgOperatorError> {
    tokio::task::spawn_blocking(peers_blocking)
        .await
        .unwrap_or_else(|e| {
            Err(exec_err(format!(
                "operator wg peers task failed to run: {e}"
            )))
        })
}

/// Revoke one device. The key stops completing a handshake as soon as the
/// daemon applies it.
pub async fn operator_wg_revoke(
    public_key_b64: String,
    bus: Option<&crate::money::state::BusHandle>,
) -> Result<RemoteWgRevokeDto, WgOperatorError> {
    let key_for_record = public_key_b64.clone();
    let revoked = tokio::task::spawn_blocking(move || revoke_blocking(&public_key_b64))
        .await
        .unwrap_or_else(|e| {
            Err(exec_err(format!(
                "operator wg revoke task failed to run: {e}"
            )))
        })?;
    journal_peer_action(
        bus,
        "console.revoke_wg_peer",
        &key_for_record,
        format!(
            "revoked:was_present={} remaining={}",
            revoked.was_present, revoked.remaining_peers
        ),
    );
    Ok(revoked)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER_B64: &str = "6PLBoLPUlYZ3obLD1OX2BxgpOktcbX6PkBI0Vniivt8=";
    const PEER_B64: &str = "qhG7Iswz3UTuVf9md4iZABEiM0RVZneImZAKq7zN3v8=";

    #[test]
    fn a_wg_dump_parses_into_the_same_shape_as_uapi() {
        let dump = format!(
            "PRIVATEKEYPRIVATEKEYPRIVATEKEYPRIVATEKEYPRI=\t{SERVER_B64}\t51820\toff\n\
             {PEER_B64}\t(none)\t203.0.113.7:54321\t10.9.0.4/32\t1769000000\t4096\t8192\t25\n"
        );
        let state = parse_wg_dump(&dump);
        assert_eq!(state.listen_port, Some(51820));
        assert_eq!(state.public_key_b64().as_deref(), Some(SERVER_B64));
        assert_eq!(
            state.peers.len(),
            1,
            "the interface line must not become a peer"
        );
        let p = &state.peers[0];
        assert_eq!(p.allowed_ips, vec!["10.9.0.4/32"]);
        assert_eq!(p.last_handshake_unix, Some(1769000000));
        assert_eq!((p.rx_bytes, p.tx_bytes), (4096, 8192));
    }

    #[test]
    fn a_dump_never_carries_the_interface_private_key_into_state() {
        let dump =
            format!("PRIVATEKEYPRIVATEKEYPRIVATEKEYPRIVATEKEYPRI=\t{SERVER_B64}\t51820\toff\n");
        let rendered = format!("{:?}", parse_wg_dump(&dump));
        assert!(!rendered.contains("PRIVATEKEY"));
    }

    #[test]
    fn a_never_connected_peer_reports_none_not_the_epoch() {
        let dump = format!(
            "priv=\t{SERVER_B64}\t51820\toff\n{PEER_B64}\t(none)\t(none)\t10.9.0.2/32\t0\t0\t0\toff\n"
        );
        let state = parse_wg_dump(&dump);
        assert_eq!(state.peers[0].last_handshake_unix, None);
        assert_eq!(state.peers[0].endpoint, None, "(none) is not an endpoint");
    }

    #[test]
    fn the_conf_routes_only_the_tunnel_not_the_whole_internet() {
        let conf = render_conf("PRIV=", "10.9.0.3", SERVER_B64, "198.51.100.9:51820");
        assert!(
            conf.contains(&format!("AllowedIPs = {SERVER_TUNNEL_IP}/32")),
            "a 0.0.0.0/0 config would silently route the operator's whole device through the box"
        );
        assert!(conf.contains("Address = 10.9.0.3/32"));
        assert!(conf.contains("Endpoint = 198.51.100.9:51820"));
        assert!(conf.contains("PersistentKeepalive = 25"));
    }

    #[test]
    fn a_network_endpoint_without_its_certificate_or_bearer_refuses_by_name() {
        // Absent configuration must be named as absent configuration. Without
        // this, a missing certificate means "trust nothing" and fails every
        // handshake with an error about the SERVER, and a missing bearer sends
        // an empty one and fails as authorisation. Both read as the far end
        // being broken, which is an hour spent on the wrong pod.
        //
        // Safety: single-threaded test, every var restored below.
        let saved: Vec<_> = [
            "GENARYX_WG_UAPI_SOCKET",
            "GENARYX_WG_UAPI_CERT",
            "GENARYX_WG_UAPI_TOKEN",
        ]
        .iter()
        .map(|k| (*k, std::env::var(k).ok()))
        .collect();
        unsafe {
            std::env::set_var("GENARYX_WG_UAPI_SOCKET", "wg.agent-stack:9090");
            std::env::remove_var("GENARYX_WG_UAPI_CERT");
            std::env::remove_var("GENARYX_WG_UAPI_TOKEN");
        }

        let err = match uapi_endpoint().unwrap_err() {
            WgOperatorError::Misconfigured { message } => message,
            other => panic!("absent configuration must be Misconfigured, got {other:?}"),
        };

        unsafe {
            for (k, v) in saved {
                match v {
                    Some(v) => std::env::set_var(k, v),
                    None => std::env::remove_var(k),
                }
            }
        }
        assert!(
            err.contains("GENARYX_WG_UAPI_CERT"),
            "names the cert: {err}"
        );
        assert!(
            err.contains("GENARYX_WG_UAPI_TOKEN"),
            "names the token: {err}"
        );
    }

    #[test]
    fn a_path_is_still_a_path_and_never_read_as_an_address() {
        // The same variable carries both shapes, so the discrimination has to
        // be exact: every deployment that exists today passes a path.
        let saved = std::env::var("GENARYX_WG_UAPI_SOCKET").ok();
        unsafe { std::env::set_var("GENARYX_WG_UAPI_SOCKET", "/var/run/wireguard/console.sock") };
        let sock = uapi_endpoint().expect("a path needs no certificate");
        assert!(
            !sock.is_network(),
            "a path must not become a network endpoint"
        );
        unsafe {
            match saved {
                Some(v) => std::env::set_var("GENARYX_WG_UAPI_SOCKET", v),
                None => std::env::remove_var("GENARYX_WG_UAPI_SOCKET"),
            }
        }
    }

    #[test]
    fn a_missing_endpoint_host_refuses_rather_than_guessing() {
        // Safety: single-threaded test, and the var is restored below.
        let saved = std::env::var("GENARYX_WG_ENDPOINT_HOST").ok();
        unsafe { std::env::remove_var("GENARYX_WG_ENDPOINT_HOST") };
        let err = endpoint_host().unwrap_err();
        assert!(matches!(err, WgOperatorError::Misconfigured { .. }));
        unsafe { std::env::set_var("GENARYX_WG_ENDPOINT_HOST", "  198.51.100.9  ") };
        assert_eq!(endpoint_host().unwrap(), "198.51.100.9", "trimmed, not raw");
        match saved {
            Some(v) => unsafe { std::env::set_var("GENARYX_WG_ENDPOINT_HOST", v) },
            None => unsafe { std::env::remove_var("GENARYX_WG_ENDPOINT_HOST") },
        }
    }

    #[test]
    fn the_qr_encodes_the_whole_config_and_is_an_svg() {
        let conf = render_conf("PRIV=", "10.9.0.3", SERVER_B64, "198.51.100.9:51820");
        let svg = render_qr_svg(&conf).unwrap();
        assert!(
            svg.starts_with("<svg"),
            "must be inline SVG, no image codec involved"
        );
        assert!(svg.len() > 500, "a real QR, not an empty canvas");
    }

    /// A QR that draws but does not scan fails silently: it looks finished on
    /// screen, and the only way to find out is a phone that reads nothing. So
    /// this reads the drawing BACK. Each character of the Dense1x2 rendering
    /// carries two vertically stacked modules, so the matrix can be rebuilt
    /// from the art alone and compared with what the encoder produced.
    ///
    /// It also pins the polarity. `█` has to mean two DARK modules; swap the
    /// colours and every assertion below inverts, which is exactly the bug an
    /// operator would meet as "my phone just will not read it".
    #[test]
    fn the_terminal_qr_carries_the_same_modules_the_encoder_produced() {
        use qrcode::{Color, QrCode};

        let conf = render_conf("PRIV=", "10.9.0.3", SERVER_B64, "198.51.100.9:51820");
        let art = render_qr_terminal(&conf, false).unwrap();
        let code = QrCode::new(conf.as_bytes()).unwrap();
        let width = code.width();
        let colors = code.to_colors();

        // Rebuild the matrix from the characters. The renderer adds a quiet
        // zone, so the drawing is wider and taller than the code itself and
        // the offset has to be found rather than assumed.
        let rows: Vec<Vec<char>> = art.lines().map(|l| l.chars().collect()).collect();
        let mut grid: Vec<Vec<bool>> = Vec::new();
        for row in &rows {
            let mut top = Vec::with_capacity(row.len());
            let mut bot = Vec::with_capacity(row.len());
            for &c in row {
                let (t, b) = match c {
                    '█' => (true, true),
                    '▀' => (true, false),
                    '▄' => (false, true),
                    ' ' => (false, false),
                    other => panic!("unexpected character {other:?} in the rendering"),
                };
                top.push(t);
                bot.push(b);
            }
            grid.push(top);
            grid.push(bot);
        }

        let quiet_x = grid[0].len().saturating_sub(width) / 2;
        let dark_rows: Vec<usize> = (0..grid.len())
            .filter(|&y| grid[y].iter().any(|&d| d))
            .collect();
        let quiet_y = *dark_rows.first().expect("the drawing is entirely blank");

        let mut compared = 0usize;
        for y in 0..width {
            for x in 0..width {
                let want = colors[y * width + x] == Color::Dark;
                let got = grid[quiet_y + y][quiet_x + x];
                assert_eq!(
                    got, want,
                    "module ({x},{y}) differs: the drawing is not this QR"
                );
                compared += 1;
            }
        }
        assert_eq!(compared, width * width, "every module was compared");

        // And the colour path only wraps the same art, so it must not add or
        // drop a single module.
        let ansi = render_qr_terminal(&conf, true).unwrap();
        let stripped: String = ansi.replace("\x1b[30;107m", "").replace("\x1b[0m", "");
        assert_eq!(
            stripped, art,
            "colour changed the drawing, not just its colour"
        );
        assert!(
            ansi.contains("\x1b["),
            "colour was asked for and not applied"
        );
        assert!(
            !art.contains("\x1b["),
            "no escape codes when colour was not asked for"
        );
    }

    #[test]
    fn the_backend_label_names_which_road_answered() {
        assert_eq!(PeerBackend::Uapi(UapiSocket::at("/x")).label(), "uapi");
        assert_eq!(
            PeerBackend::Shell {
                iface: "wg-op".into()
            }
            .label(),
            "wg"
        );
    }

    // ---- a stand-in wireguard-go UAPI daemon on a temp unix socket ----
    //
    // Issue, list and revoke run end to end against it through the real
    // `UapiSocket`, so nothing here needs `wg`, a tun device or the
    // environment.

    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    /// A test-only interface key; its public half below is the value `wg
    /// pubkey` prints for it (the connector's own fixture), so a broken
    /// derivation cannot pass.
    const SERVER_PRIV_HEX: &str =
        "1111111111111111111111111111111111111111111111111111111111111111";
    const SERVER_PUB_HEX: &str = "7b4e909bbe7ffe44c465a220037d608ee35897d31ef972f07f74892cb0f73f13";
    const PEER_A_HEX: &str = "aa11bb22cc33dd44ee55ff6677889900112233445566778899aabbccddeeff00";
    const PEER_B_HEX: &str = "bb11cc22dd33ee44ff5500667788990011223344556677889900aabbccddeeff";

    #[derive(Default)]
    struct Daemon {
        private_key_hex: Option<String>,
        listen_port: Option<u16>,
        peers: Vec<(String, Vec<String>)>,
        set_errno: i64,
        requests: Vec<String>,
    }

    fn answer(state: &Mutex<Daemon>, req: &str) -> String {
        let mut d = state.lock().unwrap();
        d.requests.push(req.to_string());
        if req.starts_with("get=1") {
            let mut out = String::new();
            if let Some(k) = &d.private_key_hex {
                out.push_str(&format!("private_key={k}\n"));
            }
            if let Some(p) = d.listen_port {
                out.push_str(&format!("listen_port={p}\n"));
            }
            for (key, ips) in &d.peers {
                out.push_str(&format!("public_key={key}\n"));
                for ip in ips {
                    out.push_str(&format!("allowed_ip={ip}\n"));
                }
            }
            out.push_str("errno=0\n\n");
            return out;
        }
        if d.set_errno != 0 {
            return format!("errno={}\n\n", d.set_errno);
        }
        let key = req
            .lines()
            .find_map(|l| l.strip_prefix("public_key="))
            .unwrap_or_default()
            .to_string();
        let ips: Vec<String> = req
            .lines()
            .filter_map(|l| l.strip_prefix("allowed_ip="))
            .map(str::to_string)
            .collect();
        d.peers.retain(|(k, _)| *k != key);
        if !req.lines().any(|l| l == "remove=true") {
            d.peers.push((key, ips));
        }
        "errno=0\n\n".to_string()
    }

    struct FakeDaemon {
        path: std::path::PathBuf,
        state: Arc<Mutex<Daemon>>,
        stop: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }

    impl FakeDaemon {
        fn start(daemon: Daemon) -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "gx-wgop-{}-{}.sock",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_file(&path);
            let listener = UnixListener::bind(&path).expect("bind a test UAPI socket");
            let state = Arc::new(Mutex::new(daemon));
            let stop = Arc::new(AtomicBool::new(false));
            let (st, sp) = (state.clone(), stop.clone());
            let thread = std::thread::spawn(move || {
                for conn in listener.incoming() {
                    if sp.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(mut conn) = conn else { continue };
                    let mut req = String::new();
                    if conn.read_to_string(&mut req).is_err() {
                        continue;
                    }
                    let reply = answer(&st, &req);
                    let _ = conn.write_all(reply.as_bytes());
                }
            });
            Self {
                path,
                state,
                stop,
                thread: Some(thread),
            }
        }

        fn backend(&self) -> PeerBackend {
            PeerBackend::Uapi(UapiSocket::at(self.path.clone()))
        }

        fn requests(&self) -> Vec<String> {
            self.state.lock().unwrap().requests.clone()
        }

        fn peers(&self) -> Vec<(String, Vec<String>)> {
            self.state.lock().unwrap().peers.clone()
        }
    }

    impl Drop for FakeDaemon {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            // Wake the accept loop so it sees the flag and returns.
            let _ = UnixStream::connect(&self.path);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn serving_daemon(peers: Vec<(String, Vec<String>)>) -> FakeDaemon {
        FakeDaemon::start(Daemon {
            private_key_hex: Some(SERVER_PRIV_HEX.to_string()),
            listen_port: Some(51820),
            peers,
            ..Daemon::default()
        })
    }

    fn not_configured_message(err: WgOperatorError) -> (String, String) {
        match err {
            WgOperatorError::ServerNotConfigured { iface, message } => (iface, message),
            other => panic!("expected ServerNotConfigured, got {other:?}"),
        }
    }

    fn missing_socket_backend(tag: &str) -> PeerBackend {
        PeerBackend::Uapi(UapiSocket::at(
            std::env::temp_dir().join(format!("gx-wgop-missing-{tag}-{}.sock", std::process::id())),
        ))
    }

    #[test]
    fn issuing_adds_the_next_free_address_and_hands_out_the_matching_private_key() {
        let daemon = serving_daemon(vec![(
            PEER_A_HEX.to_string(),
            vec!["10.9.0.2/32".to_string()],
        )]);
        let dto = issue_on(&daemon.backend(), "wg-op", "198.51.100.9", || {
            "https://console.test:7443".to_string()
        })
        .expect("a running server issues");

        assert_eq!(dto.client_ip, "10.9.0.3", ".2 is taken, so .3 is next");
        assert_eq!(dto.endpoint, "198.51.100.9:51820");
        assert_eq!(dto.server_public_key, hex_to_b64(SERVER_PUB_HEX).unwrap());
        assert_eq!(dto.console_tunnel_url, "https://console.test:7443");
        assert!(dto.conf.contains("Address = 10.9.0.3/32"));
        assert!(
            dto.conf
                .contains(&format!("PublicKey = {}", dto.server_public_key))
        );
        assert!(dto.conf.contains("Endpoint = 198.51.100.9:51820"));
        assert!(dto.qr_svg.starts_with("<svg"));

        // The private key in the conf is the half of the peer the daemon
        // was told to authorize, not some other key.
        let private_b64 = dto
            .conf
            .lines()
            .find_map(|l| l.strip_prefix("PrivateKey = "))
            .expect("a private key line");
        let private_hex = genaryx_connectors::b64_to_hex(private_b64).unwrap();
        let mut bytes = [0u8; 32];
        for (i, b) in bytes.iter_mut().enumerate() {
            *b = u8::from_str_radix(&private_hex[2 * i..2 * i + 2], 16).unwrap();
        }
        assert_eq!(
            WgKeypair::from_private(bytes).public_b64(),
            dto.peer_public_key
        );

        let peer_hex = genaryx_connectors::b64_to_hex(&dto.peer_public_key).unwrap();
        let peers = daemon.peers();
        assert_eq!(peers.len(), 2, "the existing device stays");
        assert_eq!(peers[0].0, PEER_A_HEX);
        assert_eq!(peers[1], (peer_hex, vec!["10.9.0.3/32".to_string()]));
        assert_eq!(daemon.requests().len(), 2, "one get, one set");
    }

    #[test]
    fn an_interface_without_a_key_is_not_a_server_and_nothing_is_added() {
        let daemon = FakeDaemon::start(Daemon {
            listen_port: Some(51820),
            ..Daemon::default()
        });
        let (iface, message) = not_configured_message(
            issue_on(&daemon.backend(), "wg-op", "198.51.100.9", String::new)
                .expect_err("no server key"),
        );
        assert_eq!(iface, "wg-op");
        assert_eq!(
            message,
            "interface 'wg-op' reports no public key, so it is not a running server"
        );
        assert_eq!(daemon.requests().len(), 1, "only the read, no set");
        assert!(daemon.peers().is_empty());
    }

    #[test]
    fn an_interface_without_a_listen_port_is_refused_by_name() {
        let daemon = FakeDaemon::start(Daemon {
            private_key_hex: Some(SERVER_PRIV_HEX.to_string()),
            ..Daemon::default()
        });
        let (_, message) = not_configured_message(
            issue_on(&daemon.backend(), "wg-x", "198.51.100.9", String::new).expect_err("no port"),
        );
        assert_eq!(message, "interface 'wg-x' reports no listen port");
        assert_eq!(daemon.requests().len(), 1);
    }

    #[test]
    fn a_full_subnet_refuses_rather_than_reusing_an_address() {
        let peers: Vec<(String, Vec<String>)> = (2u32..=254)
            .map(|n| (format!("{n:064x}"), vec![format!("10.9.0.{n}/32")]))
            .collect();
        let daemon = serving_daemon(peers);
        match issue_on(&daemon.backend(), "wg-op", "198.51.100.9", String::new) {
            Err(WgOperatorError::SubnetExhausted { message }) => {
                assert!(message.contains("(253 peers)"), "{message}");
            }
            other => panic!("expected SubnetExhausted, got {other:?}"),
        }
        assert_eq!(daemon.requests().len(), 1, "no peer is added");
        assert_eq!(daemon.peers().len(), 253);
    }

    #[test]
    fn a_daemon_that_refuses_the_set_fails_the_issue_with_its_errno() {
        let daemon = FakeDaemon::start(Daemon {
            private_key_hex: Some(SERVER_PRIV_HEX.to_string()),
            listen_port: Some(51820),
            set_errno: -13,
            ..Daemon::default()
        });
        match issue_on(&daemon.backend(), "wg-op", "198.51.100.9", String::new) {
            Err(WgOperatorError::Exec { message }) => {
                assert_eq!(message, "wireguard UAPI refused the operation: errno=-13");
            }
            other => panic!("expected Exec, got {other:?}"),
        }
        assert!(daemon.peers().is_empty());
    }

    #[test]
    fn the_peer_list_is_backend_agnostic_and_keeps_an_unreadable_key_verbatim() {
        let daemon = serving_daemon(vec![
            (PEER_A_HEX.to_string(), vec!["10.9.0.2/32".to_string()]),
            ("not-a-hex-key".to_string(), vec![]),
        ]);
        let dto = peers_on(&daemon.backend(), || "wg-test".to_string()).expect("listed");
        assert_eq!(dto.iface, "wg-test");
        assert_eq!(dto.backend, "uapi");
        assert_eq!(dto.listen_port, Some(51820));
        assert_eq!(
            dto.server_public_key,
            Some(hex_to_b64(SERVER_PUB_HEX).unwrap())
        );
        assert_eq!(dto.peers.len(), 2);
        assert_eq!(dto.peers[0].public_key, hex_to_b64(PEER_A_HEX).unwrap());
        assert_eq!(dto.peers[0].allowed_ips, vec!["10.9.0.2/32".to_string()]);
        assert_eq!(dto.peers[0].last_handshake_unix, None);
        assert_eq!(dto.peers[1].public_key, "not-a-hex-key");
        assert!(dto.peers[1].allowed_ips.is_empty());
    }

    #[test]
    fn revoking_a_present_peer_removes_only_that_peer() {
        let daemon = serving_daemon(vec![
            (PEER_A_HEX.to_string(), vec!["10.9.0.2/32".to_string()]),
            (PEER_B_HEX.to_string(), vec!["10.9.0.3/32".to_string()]),
        ]);
        let key = hex_to_b64(PEER_A_HEX).unwrap();
        let dto = revoke_on(&daemon.backend(), &key).expect("revoked");
        assert_eq!(dto.public_key, key);
        assert!(dto.was_present);
        assert_eq!(dto.remaining_peers, 1);
        let peers = daemon.peers();
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0].0, PEER_B_HEX);
        let requests = daemon.requests();
        assert_eq!(requests.len(), 3, "read, remove, read again");
        assert!(requests[1].contains(&format!("public_key={PEER_A_HEX}")));
        assert!(requests[1].contains("remove=true"));
    }

    #[test]
    fn revoking_an_unknown_key_succeeds_and_says_it_was_not_there() {
        let daemon = serving_daemon(vec![(
            PEER_B_HEX.to_string(),
            vec!["10.9.0.3/32".to_string()],
        )]);
        let dto = revoke_on(&daemon.backend(), &hex_to_b64(PEER_A_HEX).unwrap()).expect("ok");
        assert!(!dto.was_present);
        assert_eq!(dto.remaining_peers, 1);
        assert_eq!(daemon.peers().len(), 1);
    }

    #[test]
    fn revoking_something_that_is_not_a_key_refuses_before_any_exchange() {
        let backend = missing_socket_backend("revoke-bad-key");
        for bad in ["not base64 at all!", "AAAA"] {
            match revoke_on(&backend, bad) {
                Err(WgOperatorError::Misconfigured { message }) => {
                    assert!(
                        message.starts_with("not a WireGuard public key: "),
                        "{message}"
                    );
                }
                other => panic!("expected Misconfigured for {bad:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_missing_socket_reads_as_a_server_that_is_not_running() {
        let backend = missing_socket_backend("read");
        let (_, message) = not_configured_message(
            peers_on(&backend, || "wg-op".to_string()).expect_err("no socket"),
        );
        assert!(
            message.starts_with("the WireGuard tunnel is not running: no UAPI socket at "),
            "{message}"
        );
        assert!(message.contains("docker compose up -d wg"));
        let (_, message) = not_configured_message(
            revoke_on(&backend, &hex_to_b64(PEER_A_HEX).unwrap()).expect_err("no socket"),
        );
        assert!(message.contains("no UAPI socket at"));
    }

    #[test]
    fn a_uapi_error_other_than_a_missing_socket_is_an_exec_error() {
        match WgOperatorError::from(WgUapiError::Errno(-1)) {
            WgOperatorError::Exec { message } => {
                assert_eq!(message, "wireguard UAPI refused the operation: errno=-1");
            }
            other => panic!("expected Exec, got {other:?}"),
        }
        match WgOperatorError::from(WgUapiError::Malformed("bad")) {
            WgOperatorError::Exec { message } => {
                assert_eq!(message, "wireguard UAPI response malformed: bad");
            }
            other => panic!("expected Exec, got {other:?}"),
        }
    }

    #[test]
    fn every_error_displays_as_its_own_message() {
        assert_eq!(
            not_configured("wg-op", "down").to_string(),
            "no WireGuard server on wg-op: down"
        );
        assert_eq!(exec_err("boom".to_string()).to_string(), "boom");
        assert_eq!(
            WgOperatorError::Misconfigured {
                message: "unset".to_string()
            }
            .to_string(),
            "unset"
        );
        assert_eq!(
            WgOperatorError::SubnetExhausted {
                message: "full".to_string()
            }
            .to_string(),
            "full"
        );
    }

    #[test]
    fn a_cli_that_is_not_installed_is_named_as_not_found() {
        match run("genaryx-test-no-such-cli-7f3a", &["--version"]) {
            Err(WgOperatorError::Exec { message }) => assert_eq!(
                message,
                "genaryx-test-no-such-cli-7f3a: command not found (is it installed and on PATH?)"
            ),
            other => panic!("expected Exec, got {other:?}"),
        }
    }

    #[test]
    fn a_wg_dump_skips_what_it_cannot_read_and_splits_allowed_ips() {
        let dump = format!(
            "priv=\t(none)\tnot-a-port\toff\n\
             \n\
             \t(none)\t(none)\t10.9.0.9/32\t0\t0\t0\toff\n\
             not-base64!!\t(none)\t(none)\t10.9.0.8/32\t0\t0\t0\toff\n\
             {PEER_B64}\t(none)\t198.51.100.7:4000\t10.9.0.2/32, 10.9.0.3/32\tlater\tx\t7\toff\n\
             {SERVER_B64}\t(none)\t\t(none)\n"
        );
        let state = parse_wg_dump(&dump);
        assert_eq!(state.public_key_hex, None, "(none) is no key");
        assert_eq!(state.listen_port, None, "not a port");
        assert_eq!(state.peers.len(), 2, "unreadable peers are skipped");
        let p = &state.peers[0];
        assert_eq!(
            p.public_key_hex,
            genaryx_connectors::b64_to_hex(PEER_B64).unwrap()
        );
        assert_eq!(p.allowed_ips, vec!["10.9.0.2/32", "10.9.0.3/32"]);
        assert_eq!(p.endpoint.as_deref(), Some("198.51.100.7:4000"));
        assert_eq!(p.last_handshake_unix, None, "not a number");
        assert_eq!((p.rx_bytes, p.tx_bytes), (0, 7));
        let short = &state.peers[1];
        assert!(short.allowed_ips.is_empty(), "(none) routes nothing");
        assert_eq!(short.endpoint, None, "an empty endpoint is none");
        assert_eq!((short.rx_bytes, short.tx_bytes), (0, 0));
    }

    #[test]
    fn a_config_too_long_for_a_qr_is_an_error_not_a_blank_code() {
        let huge = "x".repeat(8000);
        for result in [render_qr_svg(&huge), render_qr_terminal(&huge, true)] {
            match result {
                Err(WgOperatorError::Exec { message }) => {
                    assert!(
                        message.starts_with("could not encode the config as a QR: "),
                        "{message}"
                    );
                }
                other => panic!("expected Exec, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_peer_action_is_journaled_into_the_consoles_own_chain() {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "genaryx-wgop-journal-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let bus = crate::money::state::BusHandle::from_dirs(&dir, &dir);
        journal_peer_action(
            Some(&bus),
            "console.revoke_wg_peer",
            PEER_B64,
            "revoked:was_present=true remaining=0".to_string(),
        );
        let body = std::fs::read_to_string(&bus.console_events_path).unwrap_or_default();
        let lines: Vec<&str> = body.lines().filter(|l| !l.trim().is_empty()).collect();
        assert_eq!(lines.len(), 1, "exactly one record");
        let v: serde_json::Value = serde_json::from_str(lines[0]).expect("a JSON line");
        assert_eq!(v["type"], "console_command");
        assert_eq!(v["data"]["action"], "console.revoke_wg_peer");
        assert_eq!(v["data"]["target"], PEER_B64);
        assert_eq!(
            v["data"]["verify_result"],
            "revoked:was_present=true remaining=0"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
