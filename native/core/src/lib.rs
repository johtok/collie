//! Native Collie session engine, independent of Makepad and Android.

pub mod profile;
pub mod store;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use russh::keys::{
    Algorithm, EcdsaCurve, PrivateKey,
    ssh_key::{self, private::RsaKeypair},
};
use tokio::sync::oneshot;
pub use collie_ssh::{HerdrAgentStatus, HostFreshness, HostStateSnapshot};
use collie_ssh::{
    HerdrTerminalControlEvent, HerdrTerminalEventSink, HostConnectionState, HostHerdrBackend,
    HostRuntime, HostRuntimeConfig, HostRuntimeError, HostRuntimeEvent, HostRuntimeEventSink,
    HostSshConfig, HostSshCredential, TrustedHostKey, create_native_host_runtime,
    native_runtime_handle, set_herdr_terminal_event_sink,
};

/// Post-quantum hybrid SSH key exchange preferred first by russh / OpenSSH 9.9+.
pub const PQ_KEX_ALGORITHM: &str = "mlkem768x25519-sha256";
pub const DEFAULT_SHELL_ID: &str = "native-shell";
pub const HERDR_TERMINAL_PREFIX: &str = "herdr:";
pub const HERDR_PINNED_LABEL: &str = "herdr.pinned";
const SHELL: &str = DEFAULT_SHELL_ID;
const MAX_CHUNK: usize = 16 * 1024;
const QUEUE_CHUNKS: usize = 128;

pub fn herdr_shell_id(herdr_terminal_id: &str) -> String {
    format!("{HERDR_TERMINAL_PREFIX}{herdr_terminal_id}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalAlert {
    pub terminal_id: String,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalChunk {
    pub terminal_id: String,
    pub full: bool,
    pub bytes: Vec<u8>,
}

type HerdrRoute = (mpsc::SyncSender<TerminalChunk>, Arc<State>);

fn herdr_routes() -> &'static Mutex<HashMap<String, HerdrRoute>> {
    static ROUTES: OnceLock<Mutex<HashMap<String, HerdrRoute>>> = OnceLock::new();
    ROUTES.get_or_init(|| Mutex::new(HashMap::new()))
}

struct HerdrTerminalRouter;

impl HerdrTerminalEventSink for HerdrTerminalRouter {
    fn terminal_frame(
        &self,
        client_key: String,
        terminal_id: String,
        _sequence: u64,
        _width: u16,
        _height: u16,
        full: bool,
        base64_bytes: String,
    ) {
        let Some(bytes) = decode_base64(&base64_bytes) else {
            return;
        };
        let route = herdr_routes().lock().unwrap().get(&client_key).cloned();
        let Some((tx, state)) = route else {
            return;
        };
        if matches!(state.get(), Status::Closed(_)) {
            return;
        }
        let prefixed = herdr_shell_id(&terminal_id);
        let mut first = true;
        if bytes.is_empty() && full {
            let _ = tx.try_send(TerminalChunk {
                terminal_id: prefixed,
                full: true,
                bytes: Vec::new(),
            });
            (state.wake)();
            return;
        }
        for chunk in bytes.chunks(MAX_CHUNK) {
            let is_full = full && first;
            first = false;
            if tx
                .send(TerminalChunk {
                    terminal_id: prefixed.clone(),
                    full: is_full,
                    bytes: chunk.to_vec(),
                })
                .is_err()
            {
                break;
            }
            (state.wake)();
        }
    }

    fn control(&self, client_key: String, terminal_id: String, event: HerdrTerminalControlEvent) {
        let alert = match event {
            HerdrTerminalControlEvent::Notify { text, body, .. } => Some(TerminalAlert {
                terminal_id: herdr_shell_id(&terminal_id),
                title: text,
                body: body.unwrap_or_default(),
            }),
            HerdrTerminalControlEvent::TerminalBell { count } if count > 0 => Some(TerminalAlert {
                terminal_id: herdr_shell_id(&terminal_id),
                title: "Agent bell".into(),
                body: "Attention requested in Herdr session.".into(),
            }),
            _ => None,
        };
        if let Some(alert) = alert
            && let Some((_, state)) = herdr_routes().lock().unwrap().get(&client_key).cloned()
        {
            *state.terminal_alert.lock().unwrap() = Some(alert);
            (state.wake)();
        }
    }
}

fn ensure_herdr_terminal_sink() {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        set_herdr_terminal_event_sink(Arc::new(HerdrTerminalRouter));
    });
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

const HARNESS_PROBE_CMD: &str = r#"PATH="$HOME/.local/bin:$HOME/.cargo/bin:$HOME/.npm-global/bin:$HOME/.bun/bin:/usr/local/bin:/opt/homebrew/bin:$PATH"; for b in pi claude codex opencode agy; do command -v "$b" >/dev/null 2>&1 && printf '%s\n' "$b"; done; true"#;
const PORTS_PROBE_CMD: &str = r#"(ss -tlnH 2>/dev/null | awk '{print $4}') || (lsof -nP -iTCP -sTCP:LISTEN 2>/dev/null | awk 'NR>1{print $9}') || (netstat -tln 2>/dev/null | awk 'NR>2{print $4}'); true"#;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListeningPort {
    pub host: Option<String>,
    pub port: u16,
}

impl ListeningPort {
    pub fn target(&self) -> String {
        match &self.host {
            Some(h) if h.contains(':') && !h.starts_with('[') => format!("[{h}]:{}", self.port),
            Some(h) => format!("{h}:{}", self.port),
            None => self.port.to_string(),
        }
    }

    pub fn label(&self) -> String {
        format!(":{}", self.port)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunnelInfo {
    pub id: String,
    pub remote_url: String,
    pub local_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TunnelEvent {
    Opened(TunnelInfo),
    Closed(String),
    Error(String),
}

pub fn normalize_tunnel_target(input: &str) -> Result<String, &'static str> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err("Enter a remote port (e.g. 3000) or URL (e.g. localhost:5173).");
    }
    let port_str = trimmed.strip_prefix(':').unwrap_or(trimmed);
    if let Ok(port) = port_str.parse::<u16>() {
        if port == 0 {
            return Err("Enter a port between 1 and 65535.");
        }
        return Ok(format!("http://127.0.0.1:{port}"));
    }
    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https://", r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("http://", r)
    } else {
        ("http://", trimmed)
    };
    // Always tunnel the full port origin (strip any path, query, or fragment).
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest).trim();
    if authority.is_empty() {
        return Err("Enter a remote port (e.g. 3000) or URL (e.g. localhost:5173).");
    }
    Ok(format!("{scheme}{authority}"))
}

/// Returns true when an HTTP(S) URL printed in a remote terminal points to the
/// remote host's loopback/unspecified interface and therefore needs an SSH tunnel
/// to be reachable from the phone's browser.
pub fn is_loopback_remote_url(url: &str) -> bool {
    let rest = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"));
    let Some(rest) = rest else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if let Some(inner) = host_port.strip_prefix('[') {
        inner.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    let lower = host.to_ascii_lowercase();
    matches!(lower.as_str(), "localhost" | "0.0.0.0" | "::1" | "::")
        || lower.starts_with("127.")
        || lower.ends_with(".localhost")
}

fn parse_listening_ports(stdout: &str) -> Vec<ListeningPort> {
    let mut ports: Vec<ListeningPort> = Vec::new();
    for line in stdout.lines() {
        let token = line.trim();
        let Some((host_raw, port_part)) = token.rsplit_once(':') else {
            continue;
        };
        let digits: String = port_part
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        let Ok(port) = digits.parse::<u16>() else {
            continue;
        };
        if !(80..49_152).contains(&port) || port == 22 {
            continue;
        }
        let clean_host = host_raw
            .trim()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split('%')
            .next()
            .unwrap_or("")
            .trim();
        let specific_host = match clean_host {
            "" | "*" | "0.0.0.0" | "::" | "::1" | "127.0.0.1" | "localhost" => None,
            h if h.starts_with("127.") => None,
            h => Some(h.to_owned()),
        };
        if let Some(existing) = ports.iter_mut().find(|p| p.port == port) {
            // Prefer loopback/wildcard (host: None) when a port listens on both loopback and LAN.
            if specific_host.is_none() {
                existing.host = None;
            }
        } else {
            ports.push(ListeningPort {
                host: specific_host,
                port,
            });
        }
    }
    ports.sort_by_key(|p| p.port);
    ports.truncate(12);
    ports
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HarnessInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub binary: &'static str,
    pub installed: bool,
}

pub fn default_harnesses() -> Vec<HarnessInfo> {
    vec![
        HarnessInfo {
            id: "pi",
            name: "Pi Agent",
            binary: "pi",
            installed: false,
        },
        HarnessInfo {
            id: "claude",
            name: "Claude Code",
            binary: "claude",
            installed: false,
        },
        HarnessInfo {
            id: "codex",
            name: "Codex CLI",
            binary: "codex",
            installed: false,
        },
        HarnessInfo {
            id: "opencode",
            name: "OpenCode",
            binary: "opencode",
            installed: false,
        },
        HarnessInfo {
            id: "agy",
            name: "Antigravity CLI",
            binary: "agy",
            installed: false,
        },
        HarnessInfo {
            id: "sh",
            name: "Interactive Shell",
            binary: "sh",
            installed: true,
        },
    ]
}

fn parse_detected_harnesses(stdout: &str) -> Vec<HarnessInfo> {
    let found: Vec<&str> = stdout.lines().map(str::trim).collect();
    default_harnesses()
        .into_iter()
        .map(|mut h| {
            if h.id != "sh" {
                h.installed = found.contains(&h.binary);
            }
            h
        })
        .collect()
}

/// Build a safe startup shell command for launching a harness in an optional working directory.
pub fn build_harness_launch_cmd(harness: Option<&str>, workdir: Option<&str>) -> Option<Vec<u8>> {
    let clean_harness = harness
        .map(str::trim)
        .filter(|h| !h.is_empty() && *h != "sh")
        .filter(|h| {
            h.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        });
    let clean_dir = workdir
        .map(str::trim)
        .filter(|d| !d.is_empty() && !d.chars().any(char::is_control));

    let mut cmd = String::new();
    if let Some(dir) = clean_dir {
        if dir == "~" || dir.starts_with("~/") {
            let suffix = dir.strip_prefix("~/").unwrap_or("");
            if suffix.is_empty() {
                cmd.push_str("cd \"$HOME\"");
            } else {
                let escaped = suffix.replace('\'', "'\\''");
                cmd.push_str(&format!("cd \"$HOME\"/'{escaped}'"));
            }
        } else {
            let escaped = dir.replace('\'', "'\\''");
            cmd.push_str(&format!("cd '{escaped}'"));
        }
    }
    if let Some(bin) = clean_harness {
        if !cmd.is_empty() {
            cmd.push_str(" && ");
        }
        cmd.push_str(bin);
    }
    if cmd.is_empty() {
        None
    } else {
        cmd.push('\r');
        Some(cmd.into_bytes())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub cols: u32,
    pub rows: u32,
    pub cell_width: u32,
    pub cell_height: u32,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            cols: 40,
            rows: 20,
            cell_width: 8,
            cell_height: 20,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostKeyPrompt {
    pub host: String,
    pub port: u16,
    pub key_type: String,
    pub fingerprint: String,
    pub public_key: String,
}

impl HostKeyPrompt {
    pub fn openssh_line(&self) -> String {
        let trimmed = self.public_key.trim();
        if trimmed.contains(char::is_whitespace) {
            trimmed.to_owned()
        } else {
            format!("{} {}", self.key_type, trimmed)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Ready,
    Reconnecting,
    VerifyHostKey,
    Closed(&'static str),
}

struct State {
    status: Mutex<Status>,
    host_key_prompt: Mutex<Option<HostKeyPrompt>>,
    harnesses: Mutex<Option<Vec<HarnessInfo>>>,
    listening_ports: Mutex<Vec<ListeningPort>>,
    tunnels: Mutex<Vec<TunnelInfo>>,
    closed_shells: Mutex<Vec<String>>,
    tunnel_event: Mutex<Option<TunnelEvent>>,
    terminal_alert: Mutex<Option<TerminalAlert>>,
    last_error: Mutex<Option<String>>,
    latency_ms: AtomicU32,
    reconnect_attempt: AtomicU32,
    herdr_changed: AtomicBool,
    tunnels_need_restore: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl State {
    fn update(&self, status: Status) {
        let mut current = self.status.lock().unwrap();
        if !matches!(*current, Status::Closed(_)) {
            *current = status;
            drop(current);
            (self.wake)();
        }
    }

    fn get(&self) -> Status {
        *self.status.lock().unwrap()
    }
}

struct Events {
    bytes: mpsc::SyncSender<TerminalChunk>,
    state: Arc<State>,
}

impl HostRuntimeEventSink for Events {
    fn event(&self, event: HostRuntimeEvent) {
        match event {
            HostRuntimeEvent::SshShellData {
                terminal_id, bytes, ..
            } => {
                // Shell data arrives on the transport crate's blocking delivery
                // worker. The SSH input/resize writer uses a separate task.
                for chunk in bytes.chunks(MAX_CHUNK) {
                    if matches!(self.state.get(), Status::Closed(_))
                        || self
                            .bytes
                            .send(TerminalChunk {
                                terminal_id: terminal_id.clone(),
                                full: false,
                                bytes: chunk.to_vec(),
                            })
                            .is_err()
                    {
                        break;
                    }
                    (self.state.wake)();
                }
            }
            HostRuntimeEvent::SshShellClosed { terminal_id, .. } => {
                // Only auto-close when the SSH transport is healthy (Status::Ready);
                // during Reconnecting we preserve shells so HostRuntime can restore them.
                if matches!(self.state.get(), Status::Ready) {
                    self.state.closed_shells.lock().unwrap().push(terminal_id);
                }
                (self.state.wake)();
            }
            HostRuntimeEvent::HostStateChanged { .. } => {
                self.state.herdr_changed.store(true, Ordering::Release);
                (self.state.wake)();
            }
            HostRuntimeEvent::LatencyMeasured { measurement, .. } => {
                let rtt = measurement.ssh_rtt_ms.max(1.0).round() as u32;
                self.state.latency_ms.store(rtt, Ordering::Release);
                (self.state.wake)();
            }
            HostRuntimeEvent::ReconnectScheduled { attempt, .. } => {
                self.state.reconnect_attempt.store(attempt, Ordering::Release);
                if matches!(self.state.get(), Status::Ready | Status::Reconnecting) {
                    self.state.update(Status::Reconnecting);
                }
            }
            HostRuntimeEvent::Reconnected { .. } => {
                self.state.reconnect_attempt.store(0, Ordering::Release);
                if !self.state.tunnels.lock().unwrap().is_empty() {
                    self.state
                        .tunnels_need_restore
                        .store(true, Ordering::Release);
                }
                if matches!(self.state.get(), Status::Reconnecting) {
                    self.state.update(Status::Ready);
                }
            }
            HostRuntimeEvent::ConnectionStateChanged { status, .. } => match status.state {
                HostConnectionState::Connected => {
                    self.state.reconnect_attempt.store(0, Ordering::Release);
                    *self.state.last_error.lock().unwrap() = None;
                    if matches!(self.state.get(), Status::Reconnecting) {
                        if !self.state.tunnels.lock().unwrap().is_empty() {
                            self.state
                                .tunnels_need_restore
                                .store(true, Ordering::Release);
                        }
                        self.state.update(Status::Ready);
                    }
                }
                HostConnectionState::Reconnecting | HostConnectionState::Connecting => {
                    if let Some(err) = status.error {
                        *self.state.last_error.lock().unwrap() = Some(err);
                    }
                    let current = self.state.reconnect_attempt.load(Ordering::Acquire);
                    let next = if status.reconnect_attempt > 0 {
                        status.reconnect_attempt
                    } else {
                        current.max(1)
                    };
                    self.state.reconnect_attempt.store(next, Ordering::Release);
                    if matches!(self.state.get(), Status::Ready | Status::Reconnecting) {
                        self.state.update(Status::Reconnecting);
                    }
                }
                HostConnectionState::Failed | HostConnectionState::Disconnected => {
                    if let Some(err) = status.error {
                        *self.state.last_error.lock().unwrap() = Some(err);
                    }
                    // Never drop an established connection automatically — stay in
                    // Reconnecting and let the persistent keep-alive watchdog retry
                    // until the user explicitly disconnects or closes the app.
                    if matches!(self.state.get(), Status::Ready | Status::Reconnecting) {
                        let next = self
                            .state
                            .reconnect_attempt
                            .load(Ordering::Acquire)
                            .saturating_add(1);
                        self.state.reconnect_attempt.store(next, Ordering::Release);
                        self.state.update(Status::Reconnecting);
                    }
                }
                HostConnectionState::Disconnecting => {}
            },
            HostRuntimeEvent::FatalError { .. } => {
                // Keep established sessions alive through network/transport faults so the
                // persistent keep-alive watchdog can re-establish SSH seamlessly.
                if matches!(self.state.get(), Status::Ready | Status::Reconnecting) {
                    let next = self
                        .state
                        .reconnect_attempt
                        .load(Ordering::Acquire)
                        .saturating_add(1);
                    self.state.reconnect_attempt.store(next, Ordering::Release);
                    self.state.update(Status::Reconnecting);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAlgorithm {
    Ed25519,
    EcdsaP256,
    EcdsaP384,
    Rsa2048,
    Rsa4096,
}

impl KeyAlgorithm {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ed25519 => "ed25519",
            Self::EcdsaP256 => "ecdsa-p256",
            Self::EcdsaP384 => "ecdsa-p384",
            Self::Rsa2048 => "rsa-2048",
            Self::Rsa4096 => "rsa-4096",
        }
    }
}

/// In-memory SSH login identity (either generated or imported by the user).
/// Only its public part and fingerprint are exposed to the UI.
#[derive(Clone)]
pub struct LoginKey(PrivateKey);

impl LoginKey {
    pub fn generate() -> Result<Self, &'static str> {
        Self::generate_with(KeyAlgorithm::Ed25519)
    }

    pub fn generate_with(algo: KeyAlgorithm) -> Result<Self, &'static str> {
        let mut rng = ssh_key::rand_core::UnwrapErr(getrandom::SysRng);
        let key = match algo {
            KeyAlgorithm::Ed25519 => PrivateKey::random(&mut rng, Algorithm::Ed25519),
            KeyAlgorithm::EcdsaP256 => PrivateKey::random(
                &mut rng,
                Algorithm::Ecdsa {
                    curve: EcdsaCurve::NistP256,
                },
            ),
            KeyAlgorithm::EcdsaP384 => PrivateKey::random(
                &mut rng,
                Algorithm::Ecdsa {
                    curve: EcdsaCurve::NistP384,
                },
            ),
            KeyAlgorithm::Rsa2048 => RsaKeypair::random(&mut rng, 2048).map(PrivateKey::from),
            KeyAlgorithm::Rsa4096 => RsaKeypair::random(&mut rng, 4096).map(PrivateKey::from),
        };
        key.map(Self)
            .map_err(|_| "Could not generate an SSH key.")
    }

    pub fn from_private_key(pem: &str, passphrase: Option<&str>) -> Result<Self, &'static str> {
        let trimmed = pem.trim();
        if trimmed.is_empty() {
            return Err("Paste or copy an SSH private key first.");
        }
        if trimmed.len() > 64 * 1024 {
            return Err("SSH private key exceeds 64 KiB.");
        }
        let pass = passphrase.filter(|p| !p.is_empty());
        if trimmed.starts_with("PuTTY-User-Key-File") {
            return PrivateKey::from_ppk(trimmed, pass.map(str::to_owned))
                .map(Self)
                .map_err(|_| {
                    "Could not unlock PuTTY PPK private key. Check the key format and passphrase."
                });
        }
        russh::keys::decode_secret_key(trimmed, pass)
            .map(Self)
            .map_err(|_| "Could not unlock SSH private key. Check the key format and passphrase.")
    }

    pub fn public_key(&self) -> Result<String, &'static str> {
        self.0
            .public_key()
            .to_openssh()
            .map_err(|_| "Could not encode the public key.")
    }

    pub fn fingerprint(&self) -> String {
        self.0
            .public_key()
            .fingerprint(ssh_key::HashAlg::Sha256)
            .to_string()
    }

    pub fn algorithm_name(&self) -> String {
        self.0.algorithm().to_string()
    }

    pub fn to_openssh_private_key(&self) -> Result<String, &'static str> {
        self.0
            .to_openssh(ssh_key::LineEnding::LF)
            .map(|s| s.to_string())
            .map_err(|_| "Could not encode the SSH private key.")
    }
}

#[allow(clippy::large_enum_variant)]
pub enum Authentication {
    Password(String),
    GeneratedKey(LoginKey),
}

pub struct Endpoint {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub server_key: String,
    pub authentication: Authentication,
}

impl Endpoint {
    fn into_hop(self) -> Result<(Option<TrustedHostKey>, HostSshConfig), &'static str> {
        let host = self.host.trim().to_owned();
        let username = self.username.trim().to_owned();
        if host.is_empty() || username.is_empty() || self.port == 0 {
            return Err("Each SSH hop needs a hostname, valid port and username.");
        }
        let server_key = self.server_key.trim();
        let pin = if server_key.is_empty() {
            None
        } else {
            let Some((key_type, public_key)) = parse_public_key(server_key) else {
                return Err("Enter a valid SSH server public key or leave blank for TOFU.");
            };
            Some(TrustedHostKey {
                host: host.clone(),
                port: self.port,
                key_type: key_type.into(),
                public_key: public_key.into(),
            })
        };
        let credential = match self.authentication {
            Authentication::Password(password) => HostSshCredential::Password { password },
            Authentication::GeneratedKey(key) => HostSshCredential::Key {
                private_key: key
                    .0
                    .to_openssh(ssh_key::LineEnding::LF)
                    .map_err(|_| "Could not load the generated SSH key.")?
                    .to_string(),
                passphrase: None,
            },
        };
        let ssh = HostSshConfig {
            host,
            port: self.port,
            username,
            credential,
            forward_agent: false,
        };
        Ok((pin, ssh))
    }
}

pub struct Session {
    runtime: Arc<HostRuntime>,
    runtime_id: String,
    receiver: mpsc::Receiver<TerminalChunk>,
    state: Arc<State>,
    // Dropping the owner cancels setup/attachment and disconnects the runtime.
    _stop: oneshot::Sender<()>,
}

impl Drop for Session {
    fn drop(&mut self) {
        herdr_routes().lock().unwrap().remove(&self.runtime_id);
    }
}

impl Session {
    pub fn start(
        endpoint: Endpoint,
        jumps: Vec<Endpoint>,
        herdr_session: Option<String>,
        geometry: Geometry,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, &'static str> {
        ensure_herdr_terminal_sink();
        let (target_pin, ssh) = endpoint.into_hop()?;
        let (mut pins, jump_hosts): (Vec<_>, Vec<_>) = jumps
            .into_iter()
            .map(Endpoint::into_hop)
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .unzip();
        pins.push(target_pin);
        let runtime_handle = native_runtime_handle().map_err(|_| "Could not initialize SSH.")?;
        let state = Arc::new(State {
            status: Mutex::new(Status::Connecting),
            host_key_prompt: Mutex::new(None),
            harnesses: Mutex::new(None),
            listening_ports: Mutex::new(Vec::new()),
            tunnels: Mutex::new(Vec::new()),
            closed_shells: Mutex::new(Vec::new()),
            tunnel_event: Mutex::new(None),
            terminal_alert: Mutex::new(None),
            last_error: Mutex::new(None),
            latency_ms: AtomicU32::new(0),
            reconnect_attempt: AtomicU32::new(0),
            herdr_changed: AtomicBool::new(false),
            tunnels_need_restore: AtomicBool::new(false),
            wake: Box::new(wake),
        });
        let (bytes, receiver) = mpsc::sync_channel(QUEUE_CHUNKS);
        let herdr_enabled = herdr_session.is_some();
        let runtime = create_native_host_runtime(
            HostRuntimeConfig {
                runtime_id: String::new(),
                ssh,
                jump_hosts,
                herdr_enabled,
                herdr_backend: HostHerdrBackend::Auto,
                session_name: herdr_session.unwrap_or_default().trim().to_owned(),
                herdr_command: String::new(),
                socket_path: None,
                cached_socket_path: None,
            },
            pins.into_iter().flatten().collect(),
            Arc::new(Events {
                bytes: bytes.clone(),
                state: state.clone(),
            }),
        )
        .map_err(|_| "Invalid SSH configuration or server key.")?;
        let runtime_id = runtime.runtime_id();
        herdr_routes()
            .lock()
            .unwrap()
            .insert(runtime_id.clone(), (bytes, state.clone()));
        let (stop, mut cancelled) = oneshot::channel();
        let worker = runtime.clone();
        let status = state.clone();
        runtime_handle.spawn(async move {
            let Geometry {
                cols,
                rows,
                ..
            } = geometry;
            let setup = async {
                worker.connect().await?;
                // Always enable HostRuntime monitoring so keepalive probes, automatic
                // reconnect, Herdr reconciliation, and SSH latency measurements stay live.
                worker.set_monitoring_state(true, true, false);
                worker
                    .open_ssh_shell(SHELL.into(), cols, rows, None)
                    .await
            };
            tokio::select! {
                _ = &mut cancelled => {},
                result = setup => match result {
                    Ok(()) => {
                        status.update(Status::Ready);
                        let probe_worker = worker.clone();
                        let probe_state = status.clone();
                        tokio::spawn(async move {
                            let detected = match probe_worker
                                .execute(HARNESS_PROBE_CMD.into())
                                .await
                            {
                                Ok(stdout) => parse_detected_harnesses(&stdout),
                                Err(_) => default_harnesses(),
                            };
                            *probe_state.harnesses.lock().unwrap() = Some(detected);
                            if let Ok(ports_out) = probe_worker
                                .execute(PORTS_PROBE_CMD.into())
                                .await
                            {
                                *probe_state.listening_ports.lock().unwrap() =
                                    parse_listening_ports(&ports_out);
                            }
                            (probe_state.wake)();
                        });
                        // Persistent keep-alive watchdog with exponential backoff
                        // (5s → 10s → 20s → 40s → 60s max) so unreachable networks
                        // do not hammer SSH or drain battery.
                        let mut tick =
                            tokio::time::interval(std::time::Duration::from_secs(5));
                        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                        let mut backoff_secs: u64 = 5;
                        let mut next_retry_at: Option<tokio::time::Instant> = None;
                        let mut ready_ticks: u64 = 0;
                        loop {
                            tokio::select! {
                                _ = &mut cancelled => break,
                                _ = tick.tick() => {
                                    if status.get() == Status::Reconnecting {
                                        let now = tokio::time::Instant::now();
                                        let due = next_retry_at.is_none_or(|at| now >= at);
                                        if due {
                                            match worker
                                                .recover(false, "persistent keep-alive".to_owned())
                                                .await
                                            {
                                                Ok(()) => {
                                                    backoff_secs = 5;
                                                    next_retry_at = None;
                                                }
                                                Err(_) => {
                                                    next_retry_at = Some(
                                                        tokio::time::Instant::now()
                                                            + std::time::Duration::from_secs(
                                                                backoff_secs,
                                                            ),
                                                    );
                                                    backoff_secs = (backoff_secs * 2).min(60);
                                                }
                                            }
                                        }
                                    } else if status.get() == Status::Ready {
                                        backoff_secs = 5;
                                        next_retry_at = None;
                                        ready_ticks = ready_ticks.wrapping_add(1);
                                        // Reduce SSH channel churn (avoid OpenSSH MaxSessions 10 limit):
                                        // live herdr-core events already push changes immediately, so
                                        // poll every 20s (4 × 5s) as a safety net.
                                        if ready_ticks.is_multiple_of(4) {
                                            if herdr_enabled {
                                                worker.refresh_herdr_now().await;
                                            } else {
                                                let _ = worker.probe_or_mark_dropped().await;
                                            }
                                        }
                                        if status.tunnels_need_restore.swap(false, Ordering::AcqRel)
                                        {
                                        let saved: Vec<String> = status
                                            .tunnels
                                            .lock()
                                            .unwrap()
                                            .iter()
                                            .map(|t| t.remote_url.clone())
                                            .collect();
                                        let mut restored = Vec::with_capacity(saved.len());
                                        for remote_url in saved {
                                            if let Ok(preview) =
                                                worker.start_web_preview(remote_url.clone()).await
                                            {
                                                restored.push(TunnelInfo {
                                                    id: preview.preview_id,
                                                    remote_url: preview
                                                        .display_url
                                                        .unwrap_or(remote_url),
                                                    local_url: preview.local_url,
                                                });
                                            }
                                        }
                                        *status.tunnels.lock().unwrap() = restored;
                                        (status.wake)();
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(HostRuntimeError::HostKeyUnknown(challenge)) => {
                        *status.host_key_prompt.lock().unwrap() = Some(HostKeyPrompt {
                            host: challenge.host,
                            port: challenge.port,
                            key_type: challenge.key_type,
                            fingerprint: challenge.fingerprint,
                            public_key: challenge.public_key,
                        });
                        status.update(Status::VerifyHostKey);
                    }
                    Err(error) => status.update(Status::Closed(ssh_error(error))),
                },
            }
            let _ = worker.disconnect().await;
        });
        Ok(Self {
            runtime,
            runtime_id,
            receiver,
            state,
            _stop: stop,
        })
    }

    pub fn status(&self) -> Status {
        self.state.get()
    }

    pub fn latency_ms(&self) -> Option<u32> {
        let ms = self.state.latency_ms.load(Ordering::Acquire);
        (ms > 0).then_some(ms)
    }

    pub fn reconnect_attempt(&self) -> u32 {
        self.state.reconnect_attempt.load(Ordering::Acquire)
    }

    pub fn last_error(&self) -> Option<String> {
        self.state.last_error.lock().unwrap().clone()
    }

    pub fn recover_now(&self) {
        if !matches!(self.status(), Status::Ready | Status::Reconnecting) {
            return;
        }
        let Ok(runtime_handle) = native_runtime_handle() else {
            return;
        };
        let worker = self.runtime.clone();
        runtime_handle.spawn(async move {
            let _ = worker.recover(true, "foreground resume".to_owned()).await;
        });
    }

    pub fn host_key_prompt(&self) -> Option<HostKeyPrompt> {
        self.state.host_key_prompt.lock().unwrap().clone()
    }

    pub fn herdr_state(&self) -> HostStateSnapshot {
        self.runtime.host_state()
    }

    pub fn take_herdr_change(&self) -> bool {
        self.state.herdr_changed.swap(false, Ordering::AcqRel)
    }

    pub fn detected_harnesses(&self) -> Option<Vec<HarnessInfo>> {
        self.state.harnesses.lock().unwrap().clone()
    }

    pub fn listening_ports(&self) -> Vec<ListeningPort> {
        self.state.listening_ports.lock().unwrap().clone()
    }

    pub fn active_tunnels(&self) -> Vec<TunnelInfo> {
        self.state.tunnels.lock().unwrap().clone()
    }

    pub fn take_tunnel_event(&self) -> Option<TunnelEvent> {
        self.state.tunnel_event.lock().unwrap().take()
    }

    pub fn take_terminal_alert(&self) -> Option<TerminalAlert> {
        self.state.terminal_alert.lock().unwrap().take()
    }

    pub fn refresh_listening_ports(&self) {
        if self.status() != Status::Ready {
            return;
        }
        let Ok(runtime_handle) = native_runtime_handle() else {
            return;
        };
        let worker = self.runtime.clone();
        let state = self.state.clone();
        runtime_handle.spawn(async move {
            if let Ok(stdout) = worker.execute(PORTS_PROBE_CMD.into()).await {
                *state.listening_ports.lock().unwrap() = parse_listening_ports(&stdout);
                (state.wake)();
            }
        });
    }

    pub fn open_tunnel(&self, target: &str) -> Result<String, &'static str> {
        if self.status() != Status::Ready {
            return Err("SSH is not connected.");
        }
        let remote_url = normalize_tunnel_target(target)?;
        // Reuse an already-active tunnel for the same full-port origin.
        if let Some(existing) = self
            .state
            .tunnels
            .lock()
            .unwrap()
            .iter()
            .find(|t| normalize_tunnel_target(&t.remote_url).ok().as_deref() == Some(remote_url.as_str()))
            .cloned()
        {
            *self.state.tunnel_event.lock().unwrap() = Some(TunnelEvent::Opened(existing));
            (self.state.wake)();
            return Ok(remote_url);
        }
        let runtime_handle = native_runtime_handle().map_err(|_| "Could not initialize SSH.")?;
        let worker = self.runtime.clone();
        let state = self.state.clone();
        let display = remote_url.clone();
        runtime_handle.spawn(async move {
            match worker.start_web_preview(remote_url.clone()).await {
                Ok(preview) => {
                    let info = TunnelInfo {
                        id: preview.preview_id,
                        remote_url: preview.display_url.unwrap_or(remote_url),
                        local_url: preview.local_url,
                    };
                    state.tunnels.lock().unwrap().push(info.clone());
                    *state.tunnel_event.lock().unwrap() = Some(TunnelEvent::Opened(info));
                }
                Err(error) => {
                    *state.tunnel_event.lock().unwrap() =
                        Some(TunnelEvent::Error(format!("Tunnel failed: {error}")));
                }
            }
            (state.wake)();
        });
        Ok(display)
    }

    pub fn close_tunnel(&self, tunnel_id: String) {
        let Ok(runtime_handle) = native_runtime_handle() else {
            return;
        };
        let worker = self.runtime.clone();
        let state = self.state.clone();
        runtime_handle.spawn(async move {
            let _ = worker.stop_preview(tunnel_id.clone()).await;
            state.tunnels.lock().unwrap().retain(|t| t.id != tunnel_id);
            *state.tunnel_event.lock().unwrap() = Some(TunnelEvent::Closed(tunnel_id));
            (state.wake)();
        });
    }

    /// Quietly re-opens previously active tunnels after an Activity/process restart
    /// without firing `TunnelEvent::Opened` (so the external browser is not unexpectedly launched).
    pub fn restore_tunnels(&self, targets: Vec<String>) {
        if self.status() != Status::Ready || targets.is_empty() {
            return;
        }
        let Ok(runtime_handle) = native_runtime_handle() else {
            return;
        };
        let worker = self.runtime.clone();
        let state = self.state.clone();
        runtime_handle.spawn(async move {
            let mut changed = false;
            for raw in targets {
                let Ok(remote_url) = normalize_tunnel_target(&raw) else {
                    continue;
                };
                if state
                    .tunnels
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|t| t.remote_url == remote_url)
                {
                    continue;
                }
                if let Ok(preview) = worker.start_web_preview(remote_url.clone()).await {
                    let info = TunnelInfo {
                        id: preview.preview_id,
                        remote_url: preview.display_url.unwrap_or(remote_url),
                        local_url: preview.local_url,
                    };
                    state.tunnels.lock().unwrap().push(info);
                    changed = true;
                }
            }
            if changed {
                (state.wake)();
            }
        });
    }

    /// Persist pin/unpin state directly in Herdr (`herdr.pinned=1|0`) so desktop, CLI,
    /// and other Collie devices stay in sync.
    pub fn set_herdr_pin(&self, herdr_terminal_id: String, pinned: bool) {
        if self.status() != Status::Ready {
            return;
        }
        let Ok(runtime_handle) = native_runtime_handle() else {
            return;
        };
        let worker = self.runtime.clone();
        let state = self.state.clone();
        runtime_handle.spawn(async move {
            if worker.set_herdr_pin(&herdr_terminal_id, pinned).await.is_ok() {
                state.herdr_changed.store(true, Ordering::Release);
                (state.wake)();
            }
        });
    }

    /// Spawn a new persistent `herdr-core` terminal running an optional harness binary,
    /// attach to it immediately, and notify `on_done` with `Ok(herdr_terminal_address)` or `Err`.
    pub fn spawn_herdr_harness<F>(
        &self,
        harness: Option<String>,
        workdir: Option<String>,
        name: Option<String>,
        geometry: Geometry,
        on_done: F,
    ) -> Result<(), &'static str>
    where
        F: FnOnce(Result<String, String>) + Send + 'static,
    {
        if self.status() != Status::Ready {
            return Err("SSH is not connected.");
        }
        let runtime_handle = native_runtime_handle().map_err(|_| "Could not initialize SSH.")?;
        let worker = self.runtime.clone();
        let state = self.state.clone();
        runtime_handle.spawn(async move {
            let res = worker
                .spawn_herdr_terminal(harness.as_deref(), workdir.as_deref(), name.as_deref())
                .await;
            let outcome = match res {
                Ok(addr) => {
                    let Geometry {
                        cols,
                        rows,
                        cell_width,
                        cell_height,
                    } = geometry;
                    let _ = worker
                        .open_terminal(addr.clone(), false, cols, rows, cell_width, cell_height)
                        .await;
                    state.herdr_changed.store(true, Ordering::Release);
                    Ok(addr)
                }
                Err(e) => Err(e.to_string()),
            };
            on_done(outcome);
            (state.wake)();
        });
        Ok(())
    }

    pub fn open_harness_shell(
        &self,
        terminal_id: String,
        harness: Option<String>,
        workdir: Option<String>,
        geometry: Geometry,
    ) -> Result<(), &'static str> {
        if self.status() != Status::Ready {
            return Err("SSH is not connected.");
        }
        let runtime_handle = native_runtime_handle().map_err(|_| "Could not initialize SSH.")?;
        let worker = self.runtime.clone();
        let state = self.state.clone();
        let launch_bytes = build_harness_launch_cmd(harness.as_deref(), workdir.as_deref());
        runtime_handle.spawn(async move {
            let Geometry {
                cols,
                rows,
                ..
            } = geometry;
            if worker
                .open_ssh_shell(terminal_id.clone(), cols, rows, None)
                .await
                .is_ok()
            {
                if let Some(bytes) = launch_bytes {
                    let _ = worker.ssh_shell_input(terminal_id, bytes);
                }
                (state.wake)();
            }
        });
        Ok(())
    }

    pub fn take_closed_shell(&self) -> Option<String> {
        let mut guard = self.state.closed_shells.lock().unwrap();
        if guard.is_empty() {
            None
        } else {
            Some(guard.remove(0))
        }
    }

    pub fn close_shell(&self, terminal_id: &str) {
        if let Some(herdr_id) = terminal_id.strip_prefix(HERDR_TERMINAL_PREFIX) {
            self.runtime.close_terminal(herdr_id.to_owned());
        } else {
            self.runtime.close_ssh_shell(terminal_id.to_owned());
        }
        (self.state.wake)();
    }

    pub fn open_herdr_pane(
        &self,
        herdr_terminal_id: String,
        geometry: Geometry,
    ) -> Result<(), &'static str> {
        if self.status() != Status::Ready {
            return Err("SSH is not connected.");
        }
        let runtime_handle = native_runtime_handle().map_err(|_| "Could not initialize SSH.")?;
        let worker = self.runtime.clone();
        let state = self.state.clone();
        runtime_handle.spawn(async move {
            let Geometry {
                cols,
                rows,
                cell_width,
                cell_height,
            } = geometry;
            let _ = worker
                .open_terminal(
                    herdr_terminal_id,
                    false,
                    cols,
                    rows,
                    cell_width,
                    cell_height,
                )
                .await;
            (state.wake)();
        });
        Ok(())
    }

    pub fn input(&self, bytes: Vec<u8>) -> Result<(), &'static str> {
        self.input_for(SHELL, bytes)
    }

    pub fn input_for(&self, terminal_id: &str, bytes: Vec<u8>) -> Result<(), &'static str> {
        if self.status() != Status::Ready {
            return Err("SSH is not connected.");
        }
        if let Some(herdr_tid) = terminal_id.strip_prefix(HERDR_TERMINAL_PREFIX) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            return self
                .runtime
                .terminal_input(herdr_tid.to_owned(), text)
                .map_err(|_| "Could not send input to Herdr pane.");
        }
        self.runtime
            .ssh_shell_input(terminal_id.to_owned(), bytes)
            .map_err(|_| "SSH could not send input.")
    }

    pub fn resize(&self, geometry: Geometry) -> bool {
        self.resize_for(SHELL, geometry)
    }

    pub fn resize_for(&self, terminal_id: &str, geometry: Geometry) -> bool {
        if self.status() != Status::Ready {
            return false;
        }
        if let Some(herdr_tid) = terminal_id.strip_prefix(HERDR_TERMINAL_PREFIX) {
            return self
                .runtime
                .resize_terminal(
                    herdr_tid.to_owned(),
                    geometry.cols,
                    geometry.rows,
                    geometry.cell_width,
                    geometry.cell_height,
                    false,
                )
                .is_ok();
        }
        self.runtime
            .resize_ssh_shell(
                terminal_id.to_owned(),
                geometry.cols,
                geometry.rows,
                geometry.cell_width,
                geometry.cell_height,
                false,
            )
            .is_ok()
    }

    pub fn try_output(&self) -> Option<Vec<u8>> {
        self.receiver.try_recv().ok().map(|chunk| chunk.bytes)
    }

    pub fn try_shell_output(&self) -> Option<(String, Vec<u8>)> {
        self.receiver
            .try_recv()
            .ok()
            .map(|chunk| (chunk.terminal_id, chunk.bytes))
    }

    pub fn try_terminal_chunk(&self) -> Option<TerminalChunk> {
        self.receiver.try_recv().ok()
    }

    /// Upload an image/file over SSH to `/tmp/collie-upload-<epoch_ms>.<ext>` and
    /// insert its remote path (with trailing space, no auto-enter) into `terminal_id`.
    /// Calls `on_done` on the async worker with `Ok(remote_path)` or `Err(message)`.
    pub fn upload_image_and_insert<F>(
        &self,
        terminal_id: String,
        ext: &str,
        bytes: Vec<u8>,
        on_done: F,
    ) -> Result<(), &'static str>
    where
        F: FnOnce(Result<String, String>) + Send + 'static,
    {
        if self.status() != Status::Ready {
            return Err("SSH is not connected.");
        }
        if bytes.is_empty() {
            return Err("Selected image is empty.");
        }
        if bytes.len() > MAX_IMAGE_UPLOAD_BYTES {
            return Err("Image is larger than 20 MB.");
        }
        let runtime_handle = native_runtime_handle().map_err(|_| "Could not initialize SSH.")?;
        let worker = self.runtime.clone();
        let state = self.state.clone();
        let remote_path = build_upload_path(ext);
        runtime_handle.spawn(async move {
            let result = worker.upload_remote_file(&remote_path, &bytes).await;
            let outcome = match result {
                Ok(path) => {
                    let insert = format!("{path} ");
                    let pasted = if let Some(herdr_tid) = terminal_id.strip_prefix(HERDR_TERMINAL_PREFIX) {
                        worker
                            .terminal_input(herdr_tid.to_owned(), insert)
                            .map_err(|_| "Could not send input to Herdr pane.")
                    } else {
                        worker
                            .ssh_shell_input(terminal_id, insert.into_bytes())
                            .map_err(|_| "SSH could not send input.")
                    };
                    match pasted {
                        Ok(()) => Ok(path),
                        Err(err) => Err(format!("Uploaded to {path}, but paste failed: {err}")),
                    }
                }
                Err(err) => Err(format!("Image upload failed: {err}")),
            };
            on_done(outcome);
            (state.wake)();
        });
        Ok(())
    }
}

pub const MAX_IMAGE_UPLOAD_BYTES: usize = 20 * 1024 * 1024;

pub fn sanitize_upload_ext(ext: &str) -> &'static str {
    let cleaned = ext
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    match cleaned.as_str() {
        // Images
        "png" => "png",
        "jpg" | "jpeg" => "jpg",
        "webp" => "webp",
        "gif" => "gif",
        "bmp" => "bmp",
        "heic" | "heif" => "heic",
        "svg" => "svg",
        // Documents & text
        "pdf" => "pdf",
        "txt" | "text" => "txt",
        "md" | "markdown" => "md",
        "csv" => "csv",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "xml" => "xml",
        "log" => "log",
        // Code & web
        "html" | "htm" => "html",
        "css" => "css",
        "js" | "mjs" => "js",
        "ts" | "mts" => "ts",
        "py" => "py",
        "rs" => "rs",
        "c" => "c",
        "h" => "h",
        "cpp" | "cc" | "cxx" => "cpp",
        "sh" | "bash" => "sh",
        // Archives & media
        "zip" => "zip",
        "tar" => "tar",
        "gz" | "tgz" => "gz",
        "mp3" => "mp3",
        "wav" => "wav",
        "mp4" => "mp4",
        _ => "bin",
    }
}

pub fn build_upload_path(ext: &str) -> String {
    let safe_ext = sanitize_upload_ext(ext);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut rnd = [0u8; 8];
    let _ = getrandom::fill(&mut rnd);
    let nonce = u64::from_le_bytes(rnd);
    format!("/tmp/collie-upload-{ms}-{nonce:016x}.{safe_ext}")
}

fn parse_public_key(line: &str) -> Option<(&str, &str)> {
    let mut fields = line.split_whitespace();
    let key_type = fields.next()?;
    let key = fields.next()?;
    ((key_type.starts_with("ssh-") || key_type.starts_with("ecdsa-")) && key.len() <= 16_384)
        .then_some((key_type, key))
}

fn ssh_error(error: HostRuntimeError) -> &'static str {
    match error {
        HostRuntimeError::HostKeyUnknown(_) | HostRuntimeError::HostKeyChanged(_) => {
            "The SSH server key does not match the pinned key."
        }
        HostRuntimeError::AuthenticationFailure(_) => "SSH authentication failed.",
        HostRuntimeError::UnsupportedHostCertificate => "SSH host certificates are not supported.",
        _ => "Could not open the SSH shell. Check the address and network.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_openssh_public_key_line_but_not_fingerprint_or_known_hosts_line() {
        assert_eq!(
            parse_public_key("ssh-ed25519 AAAA example"),
            Some(("ssh-ed25519", "AAAA"))
        );
        assert_eq!(parse_public_key("SHA256:abc"), None);
        assert_eq!(parse_public_key("example.com ssh-ed25519 AAAA"), None);
    }

    #[test]
    fn imports_unencrypted_and_passphrase_protected_private_keys() {
        let mut rng = ssh_key::rand_core::UnwrapErr(getrandom::SysRng);
        let imported_gen = LoginKey::generate().unwrap();
        let raw = imported_gen.0;
        let expected_pub = raw.public_key().to_openssh().unwrap();

        let plain_pem = raw.to_openssh(ssh_key::LineEnding::LF).unwrap().to_string();
        let imported = LoginKey::from_private_key(&plain_pem, None).unwrap();
        assert_eq!(imported.public_key().unwrap(), expected_pub);
        assert!(imported.fingerprint().starts_with("SHA256:"));
        assert_eq!(imported.algorithm_name(), "ssh-ed25519");

        let encrypted = raw.encrypt(&mut rng, "test-passphrase").unwrap();
        let enc_pem = encrypted
            .to_openssh(ssh_key::LineEnding::LF)
            .unwrap()
            .to_string();
        assert!(LoginKey::from_private_key(&enc_pem, None).is_err());
        assert!(LoginKey::from_private_key(&enc_pem, Some("wrong")).is_err());
        let unlocked = LoginKey::from_private_key(&enc_pem, Some("test-passphrase")).unwrap();
        assert_eq!(unlocked.public_key().unwrap(), expected_pub);

        assert!(LoginKey::from_private_key("", None).is_err());
        assert!(LoginKey::from_private_key("not-a-private-key", None).is_err());
    }

    #[test]
    fn generates_ed25519_ecdsa_and_rsa_keys_and_prefers_pq_hybrid_kex() {
        assert_eq!(
            russh::Preferred::default().kex.first().map(|k| k.as_ref()),
            Some(PQ_KEX_ALGORITHM)
        );
        for (algo, prefix) in [
            (KeyAlgorithm::Ed25519, "ssh-ed25519 "),
            (KeyAlgorithm::EcdsaP256, "ecdsa-sha2-nistp256 "),
            (KeyAlgorithm::EcdsaP384, "ecdsa-sha2-nistp384 "),
            (KeyAlgorithm::Rsa2048, "ssh-rsa "),
        ] {
            let key = LoginKey::generate_with(algo).unwrap();
            let pub_line = key.public_key().unwrap();
            assert!(
                pub_line.starts_with(prefix),
                "{algo:?} expected {prefix}, got {pub_line}"
            );
            assert!(key.fingerprint().starts_with("SHA256:"));
        }
    }

    #[test]
    fn parses_detected_harnesses_and_builds_safe_launch_commands() {
        let detected = parse_detected_harnesses("pi\nclaude\n");
        assert!(detected.iter().find(|h| h.id == "pi").unwrap().installed);
        assert!(detected.iter().find(|h| h.id == "claude").unwrap().installed);
        assert!(!detected.iter().find(|h| h.id == "codex").unwrap().installed);
        assert!(detected.iter().find(|h| h.id == "sh").unwrap().installed);

        assert_eq!(build_harness_launch_cmd(Some("sh"), None), None);
        assert_eq!(
            build_harness_launch_cmd(Some("pi"), None),
            Some(b"pi\r".to_vec())
        );
        assert_eq!(
            build_harness_launch_cmd(Some("claude"), Some("~/git/api")),
            Some(b"cd \"$HOME\"/'git/api' && claude\r".to_vec())
        );
        // Rejects shell injection in harness binary name
        assert_eq!(build_harness_launch_cmd(Some("pi; rm -rf /"), None), None);
        assert_eq!(
            decode_base64("aGVsbG8gd29ybGQ=").as_deref(),
            Some(&b"hello world"[..])
        );
        assert_eq!(decode_base64("").as_deref(), Some(&b""[..]));
        assert_eq!(
            normalize_tunnel_target("3000").unwrap(),
            "http://127.0.0.1:3000"
        );
        assert_eq!(
            normalize_tunnel_target(":5173").unwrap(),
            "http://127.0.0.1:5173"
        );
        assert_eq!(
            normalize_tunnel_target("localhost:8080/app").unwrap(),
            "http://localhost:8080"
        );
        assert!(normalize_tunnel_target("0").is_err());
        assert_eq!(
            parse_listening_ports(
                "127.0.0.1:3000\n100.92.23.94:8766\n0.0.0.0:22\n*:5173\n127.0.0.1:54321\n"
            ),
            vec![
                ListeningPort {
                    host: None,
                    port: 3000,
                },
                ListeningPort {
                    host: None,
                    port: 5173,
                },
                ListeningPort {
                    host: Some("100.92.23.94".into()),
                    port: 8766,
                },
            ]
        );
        assert!(is_loopback_remote_url("http://localhost:3000/app"));
        assert!(is_loopback_remote_url("http://127.0.0.1:5173"));
        assert!(is_loopback_remote_url("http://0.0.0.0:8080"));
        assert!(is_loopback_remote_url("http://[::1]:4000/test"));
        assert!(!is_loopback_remote_url("http://100.92.23.94:8766/collie-v10-arm64.apk"));
        assert!(!is_loopback_remote_url("https://github.com/omacom/omarchy"));
        assert_eq!(sanitize_upload_ext("PNG"), "png");
        assert_eq!(sanitize_upload_ext(".jpeg"), "jpg");
        assert_eq!(sanitize_upload_ext("webp"), "webp");
        assert_eq!(sanitize_upload_ext("gif"), "gif");
        assert_eq!(sanitize_upload_ext("../sh;rm -rf /"), "png");
        let p = build_upload_path(".JPG");
        assert!(p.starts_with("/tmp/collie-upload-"));
        assert!(p.ends_with(".jpg"));
    }
}
