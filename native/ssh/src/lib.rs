//! Collie's minimal standalone SSH, TOFU, port-forwarding, and Herdr transport crate.

pub mod herdr;
pub mod ssh;
pub mod types;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use russh::ChannelMsg;
use tokio::runtime::Runtime;
use tokio::sync::{Mutex as AsyncMutex, mpsc};

use crate::ssh::{
    ForwardMap, SharedSession, ShellCommand, ShellHandle, ShellMap, connect_direct,
    connect_via_jump, exec_command, measure_rtt_ms, open_local_forward,
};
pub use crate::types::*;

static GLOBAL_RUNTIME: OnceLock<Result<Runtime, String>> = OnceLock::new();
static HERDR_SINK: OnceLock<Mutex<Option<SharedHerdrSink>>> = OnceLock::new();

pub fn native_runtime_handle() -> Result<tokio::runtime::Handle, String> {
    let rt = GLOBAL_RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
    });
    rt.as_ref().map(|r| r.handle().clone()).map_err(Clone::clone)
}

pub fn set_herdr_terminal_event_sink(sink: SharedHerdrSink) {
    let slot = HERDR_SINK.get_or_init(|| Mutex::new(None));
    *slot.lock().unwrap() = Some(sink);
}

pub fn get_herdr_terminal_event_sink() -> Option<SharedHerdrSink> {
    HERDR_SINK
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap()
        .clone()
}

pub struct HostRuntime {
    config: HostRuntimeConfig,
    sink: SharedRuntimeSink,
    trusted_hosts: Mutex<Vec<TrustedHostKey>>,
    session: AsyncMutex<Option<SharedSession>>,
    jump_session: AsyncMutex<Option<SharedSession>>,
    events_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    shells: ShellMap,
    forwards: ForwardMap,
    state: Mutex<HostStateSnapshot>,
    reconnect_attempt: AtomicU32,
    consecutive_exec_timeouts: AtomicU32,
}

pub fn create_native_host_runtime(
    config: HostRuntimeConfig,
    trusted_hosts: Vec<TrustedHostKey>,
    sink: SharedRuntimeSink,
) -> Result<Arc<HostRuntime>, HostRuntimeError> {
    Ok(Arc::new(HostRuntime {
        config,
        sink,
        trusted_hosts: Mutex::new(trusted_hosts),
        session: AsyncMutex::new(None),
        jump_session: AsyncMutex::new(None),
        events_task: Mutex::new(None),
        shells: Arc::new(Mutex::new(HashMap::new())),
        forwards: Arc::new(Mutex::new(HashMap::new())),
        state: Mutex::new(HostStateSnapshot::default()),
        reconnect_attempt: AtomicU32::new(0),
        consecutive_exec_timeouts: AtomicU32::new(0),
    }))
}

impl HostRuntime {
    pub fn runtime_id(&self) -> String {
        self.config.runtime_id.clone()
    }

    pub fn set_trusted_hosts(&self, hosts: Vec<TrustedHostKey>) {
        *self.trusted_hosts.lock().unwrap() = hosts;
    }

    fn pin_for(&self, host: &str, port: u16) -> Option<TrustedHostKey> {
        self.trusted_hosts
            .lock()
            .unwrap()
            .iter()
            .find(|k| k.host == host && k.port == port)
            .cloned()
    }

    pub fn host_state(&self) -> HostStateSnapshot {
        self.state.lock().unwrap().clone()
    }

    fn emit(&self, event: HostRuntimeEvent) {
        self.sink.event(event);
    }

    fn set_conn_state(&self, state: HostConnectionState, error: Option<String>) {
        let attempt = if state == HostConnectionState::Connected {
            self.reconnect_attempt.store(0, Ordering::Release);
            self.consecutive_exec_timeouts.store(0, Ordering::Release);
            0
        } else {
            self.reconnect_attempt.load(Ordering::Acquire)
        };
        self.emit(HostRuntimeEvent::ConnectionStateChanged {
            runtime_id: self.runtime_id(),
            status: HostRuntimeStatus {
                state,
                reconnect_attempt: attempt,
                error,
            },
        });
    }

    pub async fn connect(&self) -> Result<(), HostRuntimeError> {
        self.set_conn_state(HostConnectionState::Connecting, None);
        let target_pin = self.pin_for(&self.config.ssh.host, self.config.ssh.port);
        let handle = if let Some(jump_cfg) = self.config.jump_hosts.first() {
            let jump_pin = self.pin_for(&jump_cfg.host, jump_cfg.port);
            let jump = connect_direct(jump_cfg, jump_pin).await.inspect_err(|e| {
                self.set_conn_state(HostConnectionState::Failed, Some(e.to_string()));
            })?;
            let target = connect_via_jump(&jump, &self.config.ssh, target_pin)
                .await
                .inspect_err(|e| {
                    self.set_conn_state(HostConnectionState::Failed, Some(e.to_string()));
                })?;
            *self.jump_session.lock().await = Some(Arc::new(AsyncMutex::new(jump)));
            target
        } else {
            connect_direct(&self.config.ssh, target_pin)
                .await
                .inspect_err(|e| {
                    self.set_conn_state(HostConnectionState::Failed, Some(e.to_string()));
                })?
        };
        let shared = Arc::new(AsyncMutex::new(handle));
        *self.session.lock().await = Some(shared.clone());
        self.set_conn_state(HostConnectionState::Connected, None);

        // Fire one quick RTT probe
        if let Ok(rtt) = measure_rtt_ms(&shared).await {
            self.emit(HostRuntimeEvent::LatencyMeasured {
                runtime_id: self.runtime_id(),
                measurement: HostLatencyMeasurement {
                    ssh_rtt_ms: rtt,
                    total_ms: rtt,
                    runtime_overhead_ms: 0.0,
                },
            });
        }

        // Discover herdr-core (or legacy herdr) sessions immediately, then stream live events.
        if self.config.herdr_enabled {
            let _ = self.refresh_herdr_state(&shared).await;
            self.start_herdr_events_watcher(shared.clone());
        }
        Ok(())
    }

    /// Maintain a single persistent `herdr-core events --json` SSH channel so session
    /// and Edge Scrubber updates trigger immediately (< 20ms) instead of waiting for 5s polling.
    fn start_herdr_events_watcher(&self, session: SharedSession) {
        if let Some(old) = self.events_task.lock().unwrap().take() {
            old.abort();
        }
        let runtime_id = self.runtime_id();
        let sink = self.sink.clone();
        let task = tokio::spawn(async move {
            let mut channel = {
                let guard = session.lock().await;
                match guard.channel_open_session().await {
                    Ok(ch) => ch,
                    Err(_) => return,
                }
            };
            if channel.exec(true, herdr::HERDR_EVENTS_CMD).await.is_err() {
                return;
            }
            let mut last_notify = tokio::time::Instant::now() - Duration::from_secs(1);
            while let Some(msg) = channel.wait().await {
                match msg {
                    ChannelMsg::Data { data } if data.contains(&b'\n') => {
                        if last_notify.elapsed() >= Duration::from_millis(180) {
                            last_notify = tokio::time::Instant::now();
                            sink.event(HostRuntimeEvent::HostStateChanged {
                                runtime_id: runtime_id.clone(),
                                state: HostStateSnapshot {
                                    revision: 0,
                                    freshness: HostFreshness::Fresh,
                                    error: None,
                                    snapshot: None,
                                },
                            });
                        }
                    }
                    ChannelMsg::Eof | ChannelMsg::ExitStatus { .. } => break,
                    _ => {}
                }
            }
        });
        *self.events_task.lock().unwrap() = Some(task);
    }

    pub async fn refresh_herdr_now(&self) {
        if !self.config.herdr_enabled {
            return;
        }
        let session = self.session.lock().await.clone();
        if let Some(shared) = session {
            let _ = self.refresh_herdr_state(&shared).await;
        } else {
            self.set_conn_state(
                HostConnectionState::Reconnecting,
                Some("SSH session closed".into()),
            );
        }
    }

    /// Lightweight keepalive probe for non-Herdr SSH hosts.
    /// Marks the session as `Reconnecting` and clears the dead handle on failure.
    pub async fn probe_or_mark_dropped(&self) -> bool {
        let session = self.session.lock().await.clone();
        let Some(shared) = session else {
            self.set_conn_state(
                HostConnectionState::Reconnecting,
                Some("SSH session closed".into()),
            );
            return false;
        };
        match exec_command(&shared, "true", Duration::from_secs(10)).await {
            Ok(_) => {
                self.consecutive_exec_timeouts.store(0, Ordering::Release);
                true
            }
            Err(err) => {
                let msg = err.to_string();
                // OpenSSH returns ConnectFailed when MaxSessions (default 10) is temporarily
                // saturated; the underlying SSH transport is still healthy — don't tear it down.
                if msg.contains("ConnectFailed") {
                    return true;
                }
                // Tolerate a single brief WireGuard/cellular timeout before dropping the session.
                if msg.contains("timed out")
                    && self.consecutive_exec_timeouts.fetch_add(1, Ordering::AcqRel) == 0
                {
                    return true;
                }
                self.consecutive_exec_timeouts.store(0, Ordering::Release);
                *self.session.lock().await = None;
                *self.jump_session.lock().await = None;
                self.set_conn_state(
                    HostConnectionState::Reconnecting,
                    Some(format!("Connection dropped: {msg}")),
                );
                false
            }
        }
    }

    pub async fn refresh_herdr_state(&self, session: &SharedSession) -> Result<(), HostRuntimeError> {
        let out = exec_command(session, herdr::HERDR_LS_CMD, Duration::from_secs(10)).await;
        let (rev, had_fresh) = {
            let st = self.state.lock().unwrap();
            (
                st.revision + 1,
                st.freshness == HostFreshness::Fresh
                    && st.snapshot.as_ref().is_some_and(|s| !s.panes.is_empty()),
            )
        };
        let next = match out {
            Ok(bytes) => {
                self.consecutive_exec_timeouts.store(0, Ordering::Release);
                let text = String::from_utf8_lossy(&bytes);
                match herdr::parse_core_ls_json(&text, &self.config.session_name) {
                    Ok(snapshot) if !snapshot.panes.is_empty() => HostStateSnapshot {
                        revision: rev,
                        freshness: HostFreshness::Fresh,
                        error: None,
                        snapshot: Some(snapshot),
                    },
                    _ => match herdr::fetch_legacy_snapshot(session, &self.config.session_name).await {
                        Ok(snapshot) => HostStateSnapshot {
                            revision: rev,
                            freshness: HostFreshness::Fresh,
                            error: None,
                            snapshot: Some(snapshot),
                        },
                        Err(_) if had_fresh => {
                            // Keep the previous valid snapshot across transient empty replies.
                            return Ok(());
                        }
                        Err(_) => HostStateSnapshot {
                            revision: rev,
                            freshness: HostFreshness::Unavailable,
                            error: Some("no herdr found".into()),
                            snapshot: None,
                        },
                    },
                }
            }
            Err(err) => {
                let msg = err.to_string();
                // OpenSSH returns ConnectFailed when MaxSessions (default 10) is temporarily
                // saturated; the SSH transport itself is alive — preserve the snapshot and
                // skip this poll instead of tearing down every open shell.
                if msg.contains("ConnectFailed") {
                    return Ok(());
                }
                // Tolerate a single brief WireGuard/cellular timeout before tearing down
                // every open shell; keep the last valid snapshot until the next poll.
                if msg.contains("timed out")
                    && self.consecutive_exec_timeouts.fetch_add(1, Ordering::AcqRel) == 0
                {
                    return Ok(());
                }
                self.consecutive_exec_timeouts.store(0, Ordering::Release);
                // Transport failure means the SSH connection itself dropped — trigger reconnect
                // instead of silently pretending Herdr disappeared.
                *self.session.lock().await = None;
                *self.jump_session.lock().await = None;
                self.set_conn_state(
                    HostConnectionState::Reconnecting,
                    Some(format!("Connection dropped: {msg}")),
                );
                HostStateSnapshot {
                    revision: rev,
                    freshness: HostFreshness::Unavailable,
                    error: Some(msg),
                    snapshot: None,
                }
            }
        };
        self.set_herdr_state(next);
        Ok(())
    }

    pub async fn disconnect(&self) {
        self.set_conn_state(HostConnectionState::Disconnecting, None);
        if let Some(task) = self.events_task.lock().unwrap().take() {
            task.abort();
        }
        for (_, sh) in self.shells.lock().unwrap().drain() {
            let _ = sh.tx.send(ShellCommand::Close);
            sh.task.abort();
        }
        for (_, fw) in self.forwards.lock().unwrap().drain() {
            fw.task.abort();
        }
        *self.session.lock().await = None;
        *self.jump_session.lock().await = None;
        self.set_conn_state(HostConnectionState::Disconnected, None);
    }

    pub async fn open_ssh_shell(
        &self,
        terminal_id: String,
        cols: u32,
        rows: u32,
        initial_command: Option<String>,
    ) -> Result<(), HostRuntimeError> {
        let session = self
            .session
            .lock()
            .await
            .clone()
            .ok_or_else(|| HostRuntimeError::RuntimeDisconnected("SSH not connected.".into()))?;
        let mut channel = {
            let guard = session.lock().await;
            guard
                .channel_open_session()
                .await
                .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?
        };
        channel
            .request_pty(false, "xterm-256color", cols.max(2), rows.max(1), 0, 0, &[])
            .await
            .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?;
        if let Some(cmd) = initial_command {
            channel
                .exec(true, cmd)
                .await
                .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?;
        } else {
            channel
                .request_shell(true)
                .await
                .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?;
        }

        let (tx, mut rx) = mpsc::unbounded_channel::<ShellCommand>();
        let sink = self.sink.clone();
        let rid = self.runtime_id();
        let tid = terminal_id.clone();
        let shells = self.shells.clone();

        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    cmd = rx.recv() => {
                        match cmd {
                            Some(ShellCommand::Input(data)) => {
                                if channel.data(&data[..]).await.is_err() {
                                    break;
                                }
                            }
                            Some(ShellCommand::Resize { cols, rows }) => {
                                let _ = channel.window_change(cols.max(2), rows.max(1), 0, 0).await;
                            }
                            Some(ShellCommand::Close) | None => {
                                let _ = channel.eof().await;
                                let _ = channel.close().await;
                                break;
                            }
                        }
                    }
                    msg = channel.wait() => {
                        match msg {
                            Some(ChannelMsg::Data { data }) => {
                                sink.event(HostRuntimeEvent::SshShellData {
                                    runtime_id: rid.clone(),
                                    terminal_id: tid.clone(),
                                    bytes: data.to_vec(),
                                });
                            }
                            Some(ChannelMsg::ExtendedData { data, .. }) => {
                                sink.event(HostRuntimeEvent::SshShellData {
                                    runtime_id: rid.clone(),
                                    terminal_id: tid.clone(),
                                    bytes: data.to_vec(),
                                });
                            }
                            Some(ChannelMsg::ExitStatus { .. }) | Some(ChannelMsg::Eof) | None => {
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }
            shells.lock().unwrap().remove(&tid);
            sink.event(HostRuntimeEvent::SshShellClosed {
                runtime_id: rid,
                terminal_id: tid,
                reason: "closed".into(),
            });
        });

        self.shells
            .lock()
            .unwrap()
            .insert(terminal_id, ShellHandle { tx, task });
        Ok(())
    }

    pub fn send_ssh_shell_input(&self, terminal_id: &str, bytes: Vec<u8>) {
        if let Some(sh) = self.shells.lock().unwrap().get(terminal_id) {
            let _ = sh.tx.send(ShellCommand::Input(bytes));
        }
    }

    pub fn resize_shell_raw(&self, terminal_id: &str, cols: u32, rows: u32) {
        if let Some(sh) = self.shells.lock().unwrap().get(terminal_id) {
            let _ = sh.tx.send(ShellCommand::Resize { cols, rows });
        }
    }

    pub fn close_ssh_shell(&self, terminal_id: String) {
        if let Some(sh) = self.shells.lock().unwrap().remove(&terminal_id) {
            let _ = sh.tx.send(ShellCommand::Close);
            sh.task.abort();
        }
    }

    pub fn close_terminal(&self, terminal_id: String) {
        self.close_ssh_shell(terminal_id);
    }

    /// Persist pin/unpin state on a `herdr-core` terminal via `label <t> herdr.pinned=1|0`.
    pub async fn set_herdr_pin(&self, terminal_id: &str, pinned: bool) -> Result<(), HostRuntimeError> {
        let cmd = herdr::pin_command(terminal_id, pinned);
        let _ = self.exec_command(&cmd, Duration::from_secs(6)).await?;
        Ok(())
    }

    /// Spawn a new background `herdr-core` terminal running an optional harness binary.
    /// Returns the created terminal address (e.g. `"t4"`).
    pub async fn spawn_herdr_terminal(
        &self,
        harness: Option<&str>,
        workdir: Option<&str>,
        name: Option<&str>,
    ) -> Result<String, HostRuntimeError> {
        let cmd = herdr::run_command(harness, workdir, name);
        let bytes = self.exec_command(&cmd, Duration::from_secs(12)).await?;
        let out = String::from_utf8_lossy(&bytes);
        herdr::parse_run_address(&out).ok_or_else(|| {
            HostRuntimeError::SshTransportFailure(
                "herdr-core did not return a terminal address.".into(),
            )
        })
    }

    pub async fn exec_command(&self, command: &str, timeout: Duration) -> Result<Vec<u8>, HostRuntimeError> {
        let session = self
            .session
            .lock()
            .await
            .clone()
            .ok_or_else(|| HostRuntimeError::RuntimeDisconnected("SSH not connected.".into()))?;
        exec_command(&session, command, timeout).await
    }

    /// Upload raw bytes (e.g. a picked photo/screenshot) to a remote file over SSH.
    /// Returns the created remote path so it can be pasted directly into an agent chat.
    pub async fn upload_remote_file(
        &self,
        remote_path: &str,
        bytes: &[u8],
    ) -> Result<String, HostRuntimeError> {
        let session = self
            .session
            .lock()
            .await
            .clone()
            .ok_or_else(|| HostRuntimeError::RuntimeDisconnected("SSH not connected.".into()))?;
        let quoted = herdr::shell_quote(remote_path);
        // Restrict uploaded images to owner-only (0600) and refuse to overwrite/clobber
        // an existing file or follow a pre-existing symlink in /tmp.
        let cmd = format!("umask 077 && set -C && cat > {quoted}");
        let mut channel = {
            let guard = session.lock().await;
            guard
                .channel_open_session()
                .await
                .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?
        };
        channel
            .exec(true, cmd)
            .await
            .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?;
        for chunk in bytes.chunks(16 * 1024) {
            channel
                .data(chunk)
                .await
                .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?;
        }
        channel
            .eof()
            .await
            .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?;
        while let Some(msg) = channel.wait().await {
            if let ChannelMsg::ExitStatus { exit_status } = msg
                && exit_status != 0
            {
                return Err(HostRuntimeError::SshTransportFailure(format!(
                    "Upload failed (exit {exit_status})"
                )));
            }
        }
        Ok(remote_path.to_owned())
    }

    pub async fn open_local_port_forward(
        &self,
        key: String,
        remote_host: String,
        remote_port: u16,
    ) -> Result<u16, HostRuntimeError> {
        if let Some(existing) = self.forwards.lock().unwrap().get(&key) {
            return Ok(existing.local_port);
        }
        let session = self
            .session
            .lock()
            .await
            .clone()
            .ok_or_else(|| HostRuntimeError::RuntimeDisconnected("SSH not connected.".into()))?;
        let forward = open_local_forward(session, remote_host, remote_port).await?;
        let port = forward.local_port;
        self.forwards.lock().unwrap().insert(key, forward);
        Ok(port)
    }

    pub fn close_local_port_forward(&self, key: &str) {
        if let Some(fw) = self.forwards.lock().unwrap().remove(key) {
            fw.task.abort();
        }
    }

    pub fn set_herdr_state(&self, snapshot: HostStateSnapshot) {
        *self.state.lock().unwrap() = snapshot.clone();
        self.emit(HostRuntimeEvent::HostStateChanged {
            runtime_id: self.runtime_id(),
            state: snapshot,
        });
    }

    pub fn set_monitoring_state(&self, _active: bool, _foreground: bool, _suspended: bool) {}

    pub async fn execute(&self, command: String) -> Result<String, HostRuntimeError> {
        let bytes = self.exec_command(&command, Duration::from_secs(10)).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub async fn recover(&self, force: bool, reason: String) -> Result<(), HostRuntimeError> {
        if force || self.session.lock().await.is_none() {
            let attempt = self.reconnect_attempt.fetch_add(1, Ordering::AcqRel) + 1;
            let delay_ms = (5_000u64.saturating_mul(1u64 << attempt.saturating_sub(1).min(4)))
                .min(60_000);
            self.emit(HostRuntimeEvent::ReconnectScheduled {
                runtime_id: self.runtime_id(),
                attempt,
                delay_ms,
                reason,
            });
            match self.connect().await {
                Ok(()) => {
                    self.reconnect_attempt.store(0, Ordering::Release);
                    self.emit(HostRuntimeEvent::Reconnected {
                        runtime_id: self.runtime_id(),
                        generation: u64::from(attempt),
                        restored_terminals: 0,
                    });
                }
                Err(err) => {
                    *self.session.lock().await = None;
                    *self.jump_session.lock().await = None;
                    self.set_conn_state(
                        HostConnectionState::Reconnecting,
                        Some(format!("Reconnect failed: {err}")),
                    );
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    pub async fn start_web_preview(
        &self,
        remote_url: String,
    ) -> Result<PreviewHandle, HostRuntimeError> {
        let (host, port) = parse_remote_host_port(&remote_url)?;
        let key = format!("{host}:{port}");
        let local_port = self
            .open_local_port_forward(key.clone(), host, port)
            .await?;
        Ok(PreviewHandle {
            preview_id: key,
            local_url: format!("http://127.0.0.1:{local_port}"),
            display_url: Some(remote_url),
        })
    }

    pub async fn stop_preview(&self, preview_id: String) -> Result<(), HostRuntimeError> {
        self.close_local_port_forward(&preview_id);
        Ok(())
    }

    pub fn ssh_shell_input(&self, terminal_id: String, bytes: Vec<u8>) -> Result<(), HostRuntimeError> {
        self.send_ssh_shell_input(&terminal_id, bytes);
        Ok(())
    }

    pub fn terminal_input(&self, terminal_id: String, text: String) -> Result<(), HostRuntimeError> {
        let key = format!("herdr:{terminal_id}");
        self.send_ssh_shell_input(&key, text.into_bytes());
        Ok(())
    }

    pub fn resize_ssh_shell(
        &self,
        terminal_id: String,
        cols: u32,
        rows: u32,
        _cell_width: u32,
        _cell_height: u32,
        _force: bool,
    ) -> Result<(), HostRuntimeError> {
        self.resize_shell_raw(&terminal_id, cols, rows);
        Ok(())
    }

    pub fn resize_terminal(
        &self,
        terminal_id: String,
        cols: u32,
        rows: u32,
        _cell_width: u32,
        _cell_height: u32,
        _force: bool,
    ) -> Result<(), HostRuntimeError> {
        let key = format!("herdr:{terminal_id}");
        self.resize_shell_raw(&key, cols, rows);
        Ok(())
    }

    pub async fn open_terminal(
        &self,
        terminal_id: String,
        _create: bool,
        cols: u32,
        rows: u32,
        _cell_width: u32,
        _cell_height: u32,
    ) -> Result<(), HostRuntimeError> {
        let key = format!("herdr:{terminal_id}");
        let cmd = herdr::attach_command(&terminal_id);
        self.open_ssh_shell(key, cols, rows, Some(cmd)).await
    }
}

fn parse_remote_host_port(raw: &str) -> Result<(String, u16), HostRuntimeError> {
    let trimmed = raw.trim();
    let without_scheme = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or(trimmed);
    let authority = without_scheme.split('/').next().unwrap_or(without_scheme);
    let (host, port_str) = authority
        .rsplit_once(':')
        .ok_or_else(|| HostRuntimeError::InvalidArgument(format!("Missing port in {raw}")))?;
    let port: u16 = port_str
        .parse()
        .map_err(|_| HostRuntimeError::InvalidArgument(format!("Bad port in {raw}")))?;
    if port == 0 {
        return Err(HostRuntimeError::InvalidArgument("Port must be 1..=65535.".into()));
    }
    let unbracketed = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    if unbracketed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(HostRuntimeError::InvalidArgument("Invalid host characters.".into()));
    }
    let host = if unbracketed.is_empty() {
        "127.0.0.1"
    } else {
        unbracketed
    };
    Ok((host.to_owned(), port))
}

#[cfg(test)]
mod tests {
    use super::ssh::stable_tunnel_port;

    #[test]
    fn stable_tunnel_port_is_deterministic_and_in_range() {
        let a = stable_tunnel_port("127.0.0.1", 3000);
        let b = stable_tunnel_port("127.0.0.1", 3000);
        let c = stable_tunnel_port("127.0.0.1", 8080);
        assert_eq!(a, b);
        assert!((35_000..=54_999).contains(&a));
        assert!((35_000..=54_999).contains(&c));
        assert_ne!(a, c);
    }
}
