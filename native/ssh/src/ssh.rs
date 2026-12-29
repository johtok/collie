//! Minimal `russh` transport: direct + jump host, TOFU pins, PTY shells, and port forwards.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use russh::client::{self, AuthResult, Config, Handle, Handler};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key};
use russh::{ChannelMsg, MethodKind, Preferred};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, Mutex as AsyncMutex};
use tokio::task::JoinHandle;

use crate::types::{
    HostKeyChallenge, HostRuntimeError, HostSshConfig, HostSshCredential, TrustedHostKey,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Stable deterministic local port in `35_000..=54_999` so browser refreshes reuse tunnels.
pub fn stable_tunnel_port(remote_host: &str, remote_port: u16) -> u16 {
    let mut hash: u32 = 2_166_136_261;
    for b in remote_host.bytes() {
        hash ^= u32::from(b);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash ^= u32::from(remote_port);
    hash = hash.wrapping_mul(16_777_619);
    35_000 + (hash % 20_000) as u16
}

pub struct TofuHandler {
    host: String,
    port: u16,
    trusted: Option<TrustedHostKey>,
    outcome: Arc<Mutex<Option<HostRuntimeError>>>,
}

impl Handler for TofuHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let pk = match server_public_key {
            PublicKeyOrCertificate::PublicKey { key, .. } => key,
            PublicKeyOrCertificate::Certificate(_) => {
                *self.outcome.lock().unwrap() = Some(HostRuntimeError::UnsupportedHostCertificate);
                return Ok(false);
            }
        };
        let key_type = pk.algorithm().to_string();
        let fingerprint = pk.fingerprint(HashAlg::Sha256).to_string();
        let public_key = match pk.to_openssh() {
            Ok(s) => s,
            Err(_) => {
                *self.outcome.lock().unwrap() =
                    Some(HostRuntimeError::SshTransportFailure("Invalid server key".into()));
                return Ok(false);
            }
        };
        let challenge = HostKeyChallenge {
            host: self.host.clone(),
            port: self.port,
            key_type: key_type.clone(),
            fingerprint,
            public_key: public_key.clone(),
        };
        match &self.trusted {
            Some(pin) => {
                let server_blob = public_key.split_whitespace().nth(1).unwrap_or(public_key.trim());
                let pin_blob = pin
                    .public_key
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or(pin.public_key.trim());
                let type_ok = pin.key_type.trim().is_empty() || pin.key_type.trim() == key_type;
                if type_ok && server_blob == pin_blob {
                    Ok(true)
                } else {
                    *self.outcome.lock().unwrap() = Some(HostRuntimeError::HostKeyChanged(challenge));
                    Ok(false)
                }
            }
            None => {
                *self.outcome.lock().unwrap() = Some(HostRuntimeError::HostKeyUnknown(challenge));
                Ok(false)
            }
        }
    }
}

fn client_config() -> Arc<Config> {
    Arc::new(Config {
        preferred: Preferred {
            kex: Preferred::DEFAULT.kex,
            cipher: std::borrow::Cow::Borrowed(&[
                russh::cipher::CHACHA20_POLY1305,
                russh::cipher::AES_128_GCM,
                russh::cipher::AES_256_GCM,
                russh::cipher::AES_256_CTR,
            ]),
            ..Preferred::default()
        },
        // Disable Nagle so keystrokes, joystick moves, and scroll wheel flush instantly.
        nodelay: true,
        // Larger SSH flow-control window & packet size for faster uploads, bursts, and tunnels.
        window_size: 4 * 1024 * 1024,
        maximum_packet_size: 65536,
        inactivity_timeout: None,
        keepalive_interval: Some(Duration::from_secs(10)),
        keepalive_max: 3,
        ..Config::default()
    })
}

async fn authenticate(
    session: &mut Handle<TofuHandler>,
    username: &str,
    credential: &HostSshCredential,
) -> Result<(), HostRuntimeError> {
    let result = match credential {
        HostSshCredential::Password { password } => session
            .authenticate_password(username, password)
            .await
            .map_err(|e| HostRuntimeError::AuthenticationFailure(e.to_string()))?,
        HostSshCredential::Key {
            private_key,
            passphrase,
        } => {
            let key = decode_secret_key(private_key, passphrase.as_deref())
                .map_err(|e| HostRuntimeError::AuthenticationFailure(format!("Bad key: {e}")))?;
            let hash_alg = if key.algorithm().is_rsa() {
                session.best_supported_rsa_hash().await.ok().flatten().flatten()
            } else {
                None
            };
            let key_with_hash = PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg);
            session
                .authenticate_publickey(username, key_with_hash)
                .await
                .map_err(|e| HostRuntimeError::AuthenticationFailure(e.to_string()))?
        }
        HostSshCredential::None => {
            let _ = session
                .authenticate_none(username)
                .await
                .map_err(|e| HostRuntimeError::AuthenticationFailure(e.to_string()))?;
            return Err(HostRuntimeError::AuthenticationFailure(
                "No SSH credentials provided.".into(),
            ));
        }
    };
    match result {
        AuthResult::Success => Ok(()),
        AuthResult::Failure {
            remaining_methods, ..
        } => {
            let hint = if remaining_methods.contains(&MethodKind::PublicKey) {
                "SSH key authentication rejected."
            } else {
                "SSH authentication failed."
            };
            Err(HostRuntimeError::AuthenticationFailure(hint.into()))
        }
    }
}

pub async fn connect_direct(
    cfg: &HostSshConfig,
    trusted: Option<TrustedHostKey>,
) -> Result<Handle<TofuHandler>, HostRuntimeError> {
    let outcome = Arc::new(Mutex::new(None));
    let handler = TofuHandler {
        host: cfg.host.clone(),
        port: cfg.port,
        trusted,
        outcome: outcome.clone(),
    };
    let addr = format!("{}:{}", cfg.host, cfg.port);
    let connect_res = tokio::time::timeout(CONNECT_TIMEOUT, client::connect(client_config(), addr, handler))
        .await
        .map_err(|_| HostRuntimeError::SshTransportFailure("SSH connection timed out.".into()))?;
    let mut session = match connect_res {
        Ok(s) => s,
        Err(e) => {
            if let Some(pin_err) = outcome.lock().unwrap().take() {
                return Err(pin_err);
            }
            return Err(HostRuntimeError::SshTransportFailure(e.to_string()));
        }
    };
    authenticate(&mut session, &cfg.username, &cfg.credential).await?;
    Ok(session)
}

pub async fn connect_via_jump(
    jump: &Handle<TofuHandler>,
    target: &HostSshConfig,
    trusted: Option<TrustedHostKey>,
) -> Result<Handle<TofuHandler>, HostRuntimeError> {
    let outcome = Arc::new(Mutex::new(None));
    let handler = TofuHandler {
        host: target.host.clone(),
        port: target.port,
        trusted,
        outcome: outcome.clone(),
    };
    let channel = jump
        .channel_open_direct_tcpip(&target.host, u32::from(target.port), "127.0.0.1", 0)
        .await
        .map_err(|e| HostRuntimeError::SshTransportFailure(format!("Jump forward failed: {e}")))?;
    let connect_res = tokio::time::timeout(
        CONNECT_TIMEOUT,
        client::connect_stream(client_config(), channel.into_stream(), handler),
    )
    .await
    .map_err(|_| HostRuntimeError::SshTransportFailure("Jump target SSH timed out.".into()))?;
    let mut session = match connect_res {
        Ok(s) => s,
        Err(e) => {
            if let Some(pin_err) = outcome.lock().unwrap().take() {
                return Err(pin_err);
            }
            return Err(HostRuntimeError::SshTransportFailure(e.to_string()));
        }
    };
    authenticate(&mut session, &target.username, &target.credential).await?;
    Ok(session)
}

pub enum ShellCommand {
    Input(Vec<u8>),
    Resize { cols: u32, rows: u32 },
    Close,
}

pub struct ShellHandle {
    pub tx: mpsc::UnboundedSender<ShellCommand>,
    pub task: JoinHandle<()>,
}

pub type SharedSession = Arc<AsyncMutex<Handle<TofuHandler>>>;

const MAX_EXEC_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

/// Run a single short exec command over SSH and return stdout bytes.
pub async fn exec_command(
    session: &SharedSession,
    command: &str,
    timeout: Duration,
) -> Result<Vec<u8>, HostRuntimeError> {
    let channel = {
        let guard = session.lock().await;
        guard
            .channel_open_session()
            .await
            .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?
    };
    channel
        .exec(true, command)
        .await
        .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?;
    let mut out = Vec::new();
    let mut stream = channel;
    let res = tokio::time::timeout(timeout, async {
        while let Some(msg) = stream.wait().await {
            if let ChannelMsg::Data { data } = msg {
                if out.len().saturating_add(data.len()) > MAX_EXEC_OUTPUT_BYTES {
                    return Err(HostRuntimeError::SshTransportFailure(
                        "SSH exec output exceeded 4 MiB limit.".into(),
                    ));
                }
                out.extend_from_slice(&data);
            }
        }
        Ok(())
    })
    .await;
    match res {
        Ok(Ok(())) => Ok(out),
        Ok(Err(err)) => Err(err),
        Err(_) => Err(HostRuntimeError::SshTransportFailure("SSH exec timed out.".into())),
    }
}

/// Measure round-trip latency using a lightweight channel open + exec `true`.
pub async fn measure_rtt_ms(session: &SharedSession) -> Result<f64, HostRuntimeError> {
    let start = Instant::now();
    let _ = exec_command(session, "true", Duration::from_secs(5)).await?;
    Ok(start.elapsed().as_secs_f64() * 1000.0)
}

pub struct ActiveForward {
    pub local_port: u16,
    pub task: JoinHandle<()>,
}

pub async fn open_local_forward(
    session: SharedSession,
    remote_host: String,
    remote_port: u16,
) -> Result<ActiveForward, HostRuntimeError> {
    let preferred = stable_tunnel_port(&remote_host, remote_port);
    let listener = match TcpListener::bind(("127.0.0.1", preferred)).await {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?,
    };
    let local_port = listener
        .local_addr()
        .map_err(|e| HostRuntimeError::SshTransportFailure(e.to_string()))?
        .port();
    let task = tokio::spawn(async move {
        loop {
            let (mut socket, _) = match listener.accept().await {
                Ok(pair) => pair,
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
            };
            let sess = session.clone();
            let rh = remote_host.clone();
            tokio::spawn(async move {
                let channel = {
                    let guard = sess.lock().await;
                    guard
                        .channel_open_direct_tcpip(&rh, u32::from(remote_port), "127.0.0.1", 0)
                        .await
                };
                let Ok(channel) = channel else {
                    return;
                };
                let mut stream = channel.into_stream();
                let mut buf_a = [0u8; 8192];
                let mut buf_b = [0u8; 8192];
                loop {
                    tokio::select! {
                        r = socket.read(&mut buf_a) => {
                            match r {
                                Ok(0) | Err(_) => break,
                                Ok(n) => if stream.write_all(&buf_a[..n]).await.is_err() { break; }
                            }
                        }
                        r = stream.read(&mut buf_b) => {
                            match r {
                                Ok(0) | Err(_) => break,
                                Ok(n) => if socket.write_all(&buf_b[..n]).await.is_err() { break; }
                            }
                        }
                    }
                }
            });
        }
    });
    Ok(ActiveForward { local_port, task })
}

pub type ForwardMap = Arc<Mutex<HashMap<String, ActiveForward>>>;
pub type ShellMap = Arc<Mutex<HashMap<String, ShellHandle>>>;
