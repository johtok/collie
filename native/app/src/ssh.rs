use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use makepad_widgets::SignalToUI;
use tokio::sync::oneshot;
use whip_ssh::{
    HostConnectionState, HostHerdrBackend, HostRuntime, HostRuntimeConfig, HostRuntimeError,
    HostRuntimeEvent, HostRuntimeEventSink, HostSshConfig, HostSshCredential, TrustedHostKey,
    create_host_runtime, native_runtime_handle, set_host_runtime_event_sink, set_trusted_host_keys,
};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
const SHELL: &str = "native-shell";
const MAX_CHUNK: usize = 16 * 1024;
const QUEUE_CHUNKS: usize = 16;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Ready,
    Closed(&'static str),
}

struct State {
    status: Mutex<Status>,
}

impl State {
    fn update(&self, status: Status) {
        let mut current = self.status.lock().unwrap();
        if !matches!(*current, Status::Closed(_)) {
            *current = status;
            SignalToUI::set_ui_signal();
        }
    }

    fn get(&self) -> Status {
        *self.status.lock().unwrap()
    }
}

struct Events {
    runtime_id: String,
    bytes: mpsc::SyncSender<Vec<u8>>,
    state: Arc<State>,
}

impl HostRuntimeEventSink for Events {
    fn event(&self, event: HostRuntimeEvent) {
        match event {
            HostRuntimeEvent::SshShellData {
                runtime_id,
                terminal_id,
                bytes,
            } if runtime_id == self.runtime_id && terminal_id == SHELL => {
                // Whip calls the shell data consumer on its blocking delivery
                // worker. The SSH input/resize writer uses a separate task.
                for chunk in bytes.chunks(MAX_CHUNK) {
                    if matches!(self.state.get(), Status::Closed(_))
                        || self.bytes.send(chunk.to_vec()).is_err()
                    {
                        break;
                    }
                    SignalToUI::set_ui_signal();
                }
            }
            HostRuntimeEvent::SshShellClosed {
                runtime_id,
                terminal_id,
                ..
            } if runtime_id == self.runtime_id && terminal_id == SHELL => {
                self.state.update(Status::Closed(
                    "Remote shell closed. Connect again to start a new shell.",
                ));
            }
            HostRuntimeEvent::ConnectionStateChanged { runtime_id, status }
                if runtime_id == self.runtime_id && self.state.get() == Status::Ready =>
            {
                if status.state != HostConnectionState::Connected {
                    self.state.update(Status::Closed(
                        "SSH disconnected. Connect again to start a new shell.",
                    ));
                }
            }
            _ => {}
        }
    }
}

pub struct Session {
    runtime: Arc<HostRuntime>,
    receiver: mpsc::Receiver<Vec<u8>>,
    state: Arc<State>,
    // Dropping the owner cancels setup/attachment and disconnects the runtime.
    _stop: oneshot::Sender<()>,
}

impl Session {
    pub fn start(
        host: &str,
        port: u16,
        username: &str,
        host_key: &str,
        password: String,
        geometry: Geometry,
    ) -> Result<Self, &'static str> {
        if host.is_empty() || username.is_empty() {
            return Err("Enter a hostname and username.");
        }
        let Some((key_type, public_key)) = parse_public_key(host_key) else {
            return Err("Enter the verified server public key: algorithm followed by key data.");
        };
        let runtime_handle = native_runtime_handle().map_err(|_| "Could not initialize SSH.")?;
        set_trusted_host_keys(vec![TrustedHostKey {
            host: host.into(),
            port,
            key_type: key_type.into(),
            public_key: public_key.into(),
        }])
        .map_err(|_| "Invalid SSH server public key.")?;
        let runtime_id = format!(
            "makepad-ssh-{}",
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        let runtime = create_host_runtime(HostRuntimeConfig {
            runtime_id: runtime_id.clone(),
            ssh: HostSshConfig {
                tailcat_address: None,
                tailcat_private_key: None,
                tailcat_ssh_server: false,
                host: host.into(),
                port,
                username: username.into(),
                credential: HostSshCredential::Password { password },
                forward_agent: false,
            },
            jump_hosts: vec![],
            herdr_enabled: false,
            herdr_backend: HostHerdrBackend::Auto,
            session_name: String::new(),
            herdr_command: String::new(),
            socket_path: None,
            cached_socket_path: None,
        })
        .map_err(|_| "Invalid SSH configuration.")?;
        let state = Arc::new(State {
            status: Mutex::new(Status::Connecting),
        });
        let (bytes, receiver) = mpsc::sync_channel(QUEUE_CHUNKS);
        set_host_runtime_event_sink(Arc::new(Events {
            runtime_id,
            bytes,
            state: state.clone(),
        }));
        let (stop, mut cancelled) = oneshot::channel();
        let worker = runtime.clone();
        let status = state.clone();
        runtime_handle.spawn(async move {
            let Geometry {
                cols,
                rows,
                cell_width,
                cell_height,
            } = geometry;
            let setup = async {
                worker.connect().await?;
                worker
                    .open_ssh_shell(SHELL.into(), cols, rows, cell_width, cell_height)
                    .await
            };
            tokio::select! {
                _ = &mut cancelled => {},
                result = setup => match result {
                    Ok(()) => {
                        status.update(Status::Ready);
                        let _ = cancelled.await;
                    }
                    Err(error) => status.update(Status::Closed(ssh_error(error))),
                },
            }
            let _ = worker.disconnect().await;
        });
        Ok(Self {
            runtime,
            receiver,
            state,
            _stop: stop,
        })
    }

    pub fn status(&self) -> Status {
        self.state.get()
    }

    pub fn input(&self, bytes: Vec<u8>) -> Result<(), &'static str> {
        if self.status() != Status::Ready {
            return Err("SSH is not connected.");
        }
        self.runtime
            .ssh_shell_input(SHELL.into(), bytes)
            .map_err(|_| "SSH could not send input.")
    }

    pub fn resize(&self, geometry: Geometry) -> bool {
        self.status() == Status::Ready
            && self
                .runtime
                .resize_ssh_shell(
                    SHELL.into(),
                    geometry.cols,
                    geometry.rows,
                    geometry.cell_width,
                    geometry.cell_height,
                    false,
                )
                .is_ok()
    }

    pub fn try_output(&self) -> Option<Vec<u8>> {
        self.receiver.try_recv().ok()
    }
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
    use russh::{
        Channel, ChannelId, Pty, keys,
        server::{self, Server as _},
    };
    use std::{net::SocketAddr, time::Duration};
    use tokio::{
        net::TcpListener,
        time::{sleep, timeout},
    };

    #[derive(Clone, Default)]
    struct Fixture(Arc<AtomicU64>);

    impl server::Server for Fixture {
        type Handler = Self;
        fn new_client(&mut self, _: Option<SocketAddr>) -> Self {
            self.clone()
        }
    }

    impl server::Handler for Fixture {
        type Error = russh::Error;

        async fn auth_password(
            &mut self,
            user: &str,
            password: &str,
        ) -> Result<server::Auth, Self::Error> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(if user == "fixture" && password == "fixture-password" {
                server::Auth::Accept
            } else {
                server::Auth::reject()
            })
        }

        async fn channel_open_session(
            &mut self,
            _: Channel<server::Msg>,
            reply: server::ChannelOpenHandle,
            _: &mut server::Session,
        ) -> Result<(), Self::Error> {
            reply.accept().await;
            Ok(())
        }

        async fn pty_request(
            &mut self,
            channel: ChannelId,
            term: &str,
            cols: u32,
            rows: u32,
            _: u32,
            _: u32,
            _: &[(Pty, u32)],
            session: &mut server::Session,
        ) -> Result<(), Self::Error> {
            assert_eq!((term, cols, rows), ("xterm-256color", 40, 20));
            session.channel_success(channel)
        }

        async fn shell_request(
            &mut self,
            channel: ChannelId,
            session: &mut server::Session,
        ) -> Result<(), Self::Error> {
            session.channel_success(channel)?;
            session.data(channel, b"\x1b[32mready\x1b[0m\r\n".to_vec())
        }

        async fn data(
            &mut self,
            channel: ChannelId,
            data: &[u8],
            session: &mut server::Session,
        ) -> Result<(), Self::Error> {
            session.data(channel, data.to_vec())
        }

        async fn window_change_request(
            &mut self,
            channel: ChannelId,
            cols: u32,
            rows: u32,
            _: u32,
            _: u32,
            session: &mut server::Session,
        ) -> Result<(), Self::Error> {
            session.data(channel, format!("resize:{cols}x{rows}").into_bytes())
        }
    }

    fn test_key() -> keys::PrivateKey {
        let mut rng = keys::ssh_key::rand_core::UnwrapErr(keys::ssh_key::getrandom::SysRng);
        keys::PrivateKey::random(&mut rng, keys::Algorithm::Ed25519).unwrap()
    }

    async fn wait_until<T>(mut next: impl FnMut() -> Option<T>) -> T {
        timeout(Duration::from_secs(8), async {
            loop {
                if let Some(value) = next() {
                    return value;
                }
                sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("timed out waiting for fixture")
    }

    async fn wait_output(session: &Session, expected: &[u8]) {
        let mut bytes = vec![];
        wait_until(|| {
            if let Some(chunk) = session.try_output() {
                bytes.extend_from_slice(&chunk);
            }
            bytes
                .windows(expected.len())
                .any(|data| data == expected)
                .then_some(())
        })
        .await;
    }

    #[test]
    fn ssh_fixture_checks_host_pin_and_transports_shell_bytes_and_resize() {
        native_runtime_handle().unwrap().block_on(async {
            let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = socket.local_addr().unwrap().port();
            let server_key = test_key();
            let pin = server_key.public_key().to_openssh().unwrap();
            let mut fixture = Fixture::default();
            let calls = fixture.0.clone();
            let serve = tokio::spawn(async move {
                let config = Arc::new(server::Config {
                    keys: vec![server_key],
                    ..Default::default()
                });
                fixture.run_on_socket(config, &socket).await.unwrap();
            });

            let start = |key: &str| {
                Session::start(
                    "127.0.0.1",
                    port,
                    "fixture",
                    key,
                    "fixture-password".into(),
                    Geometry::default(),
                )
                .unwrap()
            };
            let wrong_pin = test_key().public_key().to_openssh().unwrap();
            let rejected = start(&wrong_pin);
            wait_until(|| matches!(rejected.status(), Status::Closed(_)).then_some(())).await;
            assert_eq!(
                rejected.status(),
                Status::Closed("The SSH server key does not match the pinned key.")
            );
            assert_eq!(calls.load(Ordering::Relaxed), 0);
            drop(rejected);

            let session = start(&pin);
            wait_until(|| (session.status() != Status::Connecting).then_some(())).await;
            assert_eq!(session.status(), Status::Ready);
            wait_output(&session, b"\x1b[32mready\x1b[0m\r\n").await;
            session.input(b"interactive input\r".to_vec()).unwrap();
            wait_output(&session, b"interactive input\r").await;
            assert!(session.resize(Geometry {
                cols: 78,
                rows: 25,
                ..Geometry::default()
            }));
            wait_output(&session, b"resize:78x25").await;
            let first_id = session.runtime.runtime_id();
            drop(session);

            let reopened = start(&pin);
            wait_until(|| (reopened.status() != Status::Connecting).then_some(())).await;
            assert_eq!(reopened.status(), Status::Ready);
            assert_ne!(reopened.runtime.runtime_id(), first_id);
            wait_output(&reopened, b"\x1b[32mready\x1b[0m\r\n").await;
            drop(reopened);
            serve.abort();
        });
    }

    #[test]
    fn accepts_openssh_public_key_line_but_not_fingerprint_or_known_hosts_line() {
        assert_eq!(
            parse_public_key("ssh-ed25519 AAAA example"),
            Some(("ssh-ed25519", "AAAA"))
        );
        assert_eq!(parse_public_key("SHA256:abc"), None);
        assert_eq!(parse_public_key("example.com ssh-ed25519 AAAA"), None);
    }
}
