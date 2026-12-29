//! Minimal types for Collie's standalone SSH, TOFU, tunneling, and Herdr transport.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HostHerdrBackend {
    #[default]
    Auto,
    Core,
    Legacy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HerdrAgentStatus {
    Working,
    Blocked,
    Done,
    Idle,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HostFreshness {
    #[default]
    Loading,
    Fresh,
    Stale,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HostConnectionState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Disconnecting,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostKeyChallenge {
    pub host: String,
    pub port: u16,
    pub key_type: String,
    pub fingerprint: String,
    pub public_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedHostKey {
    pub host: String,
    pub port: u16,
    pub key_type: String,
    pub public_key: String,
}

#[derive(Clone, PartialEq, Eq)]
pub enum HostSshCredential {
    Password {
        password: String,
    },
    Key {
        private_key: String,
        passphrase: Option<String>,
    },
    None,
}

impl std::fmt::Debug for HostSshCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Password { .. } => f
                .debug_struct("Password")
                .field("password", &"<redacted>")
                .finish(),
            Self::Key { passphrase, .. } => f
                .debug_struct("Key")
                .field("private_key", &"<redacted>")
                .field(
                    "passphrase",
                    &passphrase.as_ref().map(|_| "<redacted>"),
                )
                .finish(),
            Self::None => f.write_str("None"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostSshConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub credential: HostSshCredential,
    pub forward_agent: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRuntimeConfig {
    pub runtime_id: String,
    pub ssh: HostSshConfig,
    pub jump_hosts: Vec<HostSshConfig>,
    pub herdr_enabled: bool,
    pub herdr_backend: HostHerdrBackend,
    pub session_name: String,
    pub herdr_command: String,
    pub socket_path: Option<String>,
    pub cached_socket_path: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostLatencyMeasurement {
    pub ssh_rtt_ms: f64,
    pub total_ms: f64,
    pub runtime_overhead_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HostRuntimeStatus {
    pub state: HostConnectionState,
    pub reconnect_attempt: u32,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HerdrAgentSnapshot {
    pub pane_id: String,
    pub agent: Option<String>,
    pub agent_status: HerdrAgentStatus,
    pub state_labels: Option<HashMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HerdrPaneSnapshot {
    pub pane_id: String,
    pub terminal_id: String,
    pub workspace_id: String,
    pub tab_id: String,
    pub label: Option<String>,
    pub title: Option<String>,
    pub terminal_title: Option<String>,
    pub terminal_title_stripped: Option<String>,
    pub focused: bool,
    pub cwd: Option<String>,
    pub agent: Option<String>,
    pub display_agent: Option<String>,
    pub agent_status: HerdrAgentStatus,
    pub state_labels: Option<HashMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HerdrWorkspaceSnapshot {
    pub workspace_id: String,
    pub label: String,
    pub number: u32,
    pub focused: bool,
    pub agent_status: HerdrAgentStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HerdrSessionSnapshot {
    pub session_name: String,
    pub focused_pane_id: Option<String>,
    pub workspaces: Vec<HerdrWorkspaceSnapshot>,
    pub panes: Vec<HerdrPaneSnapshot>,
    pub agents: Vec<HerdrAgentSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HostStateSnapshot {
    pub revision: u64,
    pub freshness: HostFreshness,
    pub error: Option<String>,
    pub snapshot: Option<HerdrSessionSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HerdrTerminalControlEvent {
    Notify {
        text: String,
        body: Option<String>,
    },
    TerminalBell {
        count: u32,
    },
}

pub trait HerdrTerminalEventSink: Send + Sync {
    #[allow(clippy::too_many_arguments)]
    fn terminal_frame(
        &self,
        client_key: String,
        terminal_id: String,
        sequence: u64,
        width: u16,
        height: u16,
        full: bool,
        base64_bytes: String,
    );

    fn control(&self, client_key: String, terminal_id: String, event: HerdrTerminalControlEvent);
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostRuntimeEvent {
    ConnectionStateChanged {
        runtime_id: String,
        status: HostRuntimeStatus,
    },
    ReconnectScheduled {
        runtime_id: String,
        attempt: u32,
        delay_ms: u64,
        reason: String,
    },
    Reconnected {
        runtime_id: String,
        generation: u64,
        restored_terminals: u32,
    },
    SshShellData {
        runtime_id: String,
        terminal_id: String,
        bytes: Vec<u8>,
    },
    SshShellClosed {
        runtime_id: String,
        terminal_id: String,
        reason: String,
    },
    HostStateChanged {
        runtime_id: String,
        state: HostStateSnapshot,
    },
    LatencyMeasured {
        runtime_id: String,
        measurement: HostLatencyMeasurement,
    },
    FatalError {
        runtime_id: String,
        message: String,
    },
}

pub trait HostRuntimeEventSink: Send + Sync {
    fn event(&self, event: HostRuntimeEvent);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostRuntimeError {
    AuthenticationFailure(String),
    HostKeyUnknown(HostKeyChallenge),
    HostKeyChanged(HostKeyChallenge),
    UnsupportedHostCertificate,
    SshTransportFailure(String),
    HerdrUnavailable(String),
    RuntimeDisconnected(String),
    TerminalUnavailable(String),
    InvalidArgument(String),
}

impl fmt::Display for HostRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AuthenticationFailure(msg) => write!(f, "{msg}"),
            Self::HostKeyUnknown(_) => write!(f, "unknown SSH host key"),
            Self::HostKeyChanged(_) => write!(f, "SSH host key changed"),
            Self::UnsupportedHostCertificate => {
                write!(f, "SSH host certificates are not supported")
            }
            Self::SshTransportFailure(msg) => write!(f, "{msg}"),
            Self::HerdrUnavailable(msg) => write!(f, "{msg}"),
            Self::RuntimeDisconnected(msg) => write!(f, "{msg}"),
            Self::TerminalUnavailable(msg) => write!(f, "{msg}"),
            Self::InvalidArgument(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for HostRuntimeError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewHandle {
    pub preview_id: String,
    pub local_url: String,
    pub display_url: Option<String>,
}

/// Shared global sink for Herdr terminal stream events.
pub type SharedHerdrSink = Arc<dyn HerdrTerminalEventSink>;
/// Shared runtime event sink.
pub type SharedRuntimeSink = Arc<dyn HostRuntimeEventSink>;
