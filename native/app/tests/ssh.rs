use collie_core::{
    Authentication, Endpoint, Geometry, HerdrAgentStatus, HostFreshness, KeyAlgorithm, LoginKey,
    Session, Status,
};
use russh::{
    Channel, ChannelId, Pty, keys,
    server::{self, Server as _},
};
use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, copy_bidirectional},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};

#[derive(Clone, Default)]
struct Fixture {
    authentications: Arc<AtomicU64>,
    key_attempts: Arc<AtomicU64>,
    authorized_key: Option<keys::PublicKey>,
    forwarded: Arc<AtomicU64>,
    target: Option<u16>,
    shell_channel: Option<ChannelId>,
    herdr: bool,
}

impl Fixture {
    fn admit_key(&self, user: &str, key: &keys::PublicKey) -> server::Auth {
        if user == "fixture" && self.authorized_key.as_ref() == Some(key) {
            server::Auth::Accept
        } else {
            server::Auth::reject()
        }
    }
}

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
        self.authentications.fetch_add(1, Ordering::Relaxed);
        Ok(
            if self.authorized_key.is_none() && user == "fixture" && password == "fixture-password"
            {
                server::Auth::Accept
            } else {
                server::Auth::reject()
            },
        )
    }

    async fn auth_publickey_offered(
        &mut self,
        user: &str,
        offer: server::PublicKeyOffer<'_>,
    ) -> Result<server::Auth, Self::Error> {
        self.key_attempts.fetch_add(1, Ordering::Relaxed);
        Ok(self.admit_key(user, offer.public_key))
    }

    async fn auth_publickey(
        &mut self,
        user: &str,
        key: server::VerifiedPublicKey<'_>,
    ) -> Result<server::Auth, Self::Error> {
        Ok(self.admit_key(user, key.public_key))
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

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<server::Msg>,
        host: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        // This fixture can only connect to its explicitly configured local peer.
        if let Some(target) = self.target
            && host == "127.0.0.1"
            && port == u32::from(target)
            && let Ok(mut peer) = TcpStream::connect(("127.0.0.1", target)).await
        {
            self.forwarded.fetch_add(1, Ordering::Relaxed);
            reply.accept().await;
            tokio::spawn(async move {
                let _ = copy_bidirectional(&mut channel.into_stream(), &mut peer).await;
            });
        }
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        command: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        let command = std::str::from_utf8(command).unwrap();
        let (code, response) = if self.herdr && command.starts_with("printf %s") {
            (0, "/fixture")
        } else if self.herdr && command.contains("whip_legacy=herdr") {
            (0, "herdr fixture")
        } else {
            (1, "")
        };
        if !response.is_empty() {
            session.data(channel, response.as_bytes().to_vec())?;
        }
        session.exit_status_request(channel, code)?;
        session.eof(channel)?;
        session.close(channel)
    }

    async fn channel_open_direct_streamlocal(
        &mut self,
        channel: Channel<server::Msg>,
        path: &str,
        reply: server::ChannelOpenHandle,
        _: &mut server::Session,
    ) -> Result<(), Self::Error> {
        if self.herdr && path == "/fixture/.config/herdr/sessions/work/herdr.sock" {
            reply.accept().await;
            tokio::spawn(herdr_fixture(channel));
        }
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
        self.shell_channel = Some(channel);
        session.channel_success(channel)?;
        session.data(channel, b"\x1b[32mready\x1b[0m\r\n".to_vec())
    }

    async fn data(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        if self.shell_channel == Some(channel) {
            session.data(channel, data.to_vec())?;
        }
        Ok(())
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

async fn herdr_fixture(channel: Channel<server::Msg>) {
    use serde_json::{Value, json};
    let mut stream = BufReader::new(channel.into_stream());
    let mut line = String::new();
    stream.read_line(&mut line).await.unwrap();
    let request: Value = serde_json::from_str(&line).unwrap();
    let method = request["method"].as_str().unwrap();
    let result = match method {
        "ping" => json!({"type":"pong", "protocol":22, "version":"fixture"}),
        "session.snapshot" => json!({"type":"session_snapshot", "snapshot":{
            "version":"fixture", "protocol":22,
            "agents":[], "layouts":[],
            "tabs":[{"tab_id":"tab", "workspace_id":"ws", "number":1, "label":"main",
                "focused":true, "pane_count":1, "agent_status":"blocked"}],
            "workspaces":[{"workspace_id":"ws", "number":1, "label":"project",
                "focused":true, "pane_count":1, "tab_count":1, "active_tab_id":"tab", "agent_status":"blocked"}],
            "panes":[{"pane_id":"p1", "terminal_id":"term1", "workspace_id":"ws", "tab_id":"tab",
                "focused":true, "label":"review", "agent":"pi", "agent_status":"blocked", "revision":0}]
        }}),
        "events.subscribe" => json!({"type":"subscription_started"}),
        _ => json!({}),
    };
    let response = json!({"id":request["id"], "result":result});
    if stream
        .get_mut()
        .write_all(format!("{response}\n").as_bytes())
        .await
        .is_ok()
        && method == "events.subscribe"
    {
        line.clear();
        let _ = stream.read_line(&mut line).await;
    }
}

fn endpoint(port: u16, pin: &str) -> Endpoint {
    Endpoint {
        host: "127.0.0.1".into(),
        port,
        username: "fixture".into(),
        server_key: pin.into(),
        authentication: Authentication::Password("fixture-password".into()),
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

#[tokio::test]
async fn ssh_fixture_checks_host_pin_and_transports_shell_bytes_and_resize() {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = socket.local_addr().unwrap().port();
    let server_key = test_key();
    let pin = server_key.public_key().to_openssh().unwrap();
    let mut fixture = Fixture::default();
    let calls = fixture.authentications.clone();
    let serve = tokio::spawn(async move {
        let config = Arc::new(server::Config {
            keys: vec![server_key],
            ..Default::default()
        });
        fixture.run_on_socket(config, &socket).await.unwrap();
    });

    let start = |key: &str| {
        Session::start(
            endpoint(port, key),
            vec![],
            None,
            Geometry::default(),
            || {},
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
    drop(session);

    let reopened = start(&pin);
    wait_until(|| (reopened.status() != Status::Connecting).then_some(())).await;
    assert_eq!(reopened.status(), Status::Ready);
    wait_output(&reopened, b"\x1b[32mready\x1b[0m\r\n").await;
    drop(reopened);
    serve.abort();
}

async fn serve(fixture: Fixture) -> (u16, String, tokio::task::JoinHandle<()>) {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = socket.local_addr().unwrap().port();
    let key = test_key();
    let pin = key.public_key().to_openssh().unwrap();
    let config = Arc::new(server::Config {
        keys: vec![key],
        ..Default::default()
    });
    let task = tokio::spawn(async move {
        let mut fixture = fixture;
        fixture.run_on_socket(config, &socket).await.unwrap();
    });
    (port, pin, task)
}

#[tokio::test]
async fn jump_and_target_have_independent_pins_and_live_shells_do_not_cross() {
    let target = Fixture::default();
    let (port, pin, target_task) = serve(target.clone()).await;
    let jump = Fixture {
        target: Some(port),
        ..Fixture::default()
    };
    let (jump_port, jump_pin, jump_task) = serve(jump.clone()).await;
    let start = |pin: &str, jumps| {
        Session::start(endpoint(port, pin), jumps, None, Geometry::default(), || {}).unwrap()
    };
    let direct = start(&pin, vec![]);
    wait_until(|| (direct.status() != Status::Connecting).then_some(())).await;
    assert_eq!(direct.status(), Status::Ready);
    wait_output(&direct, b"ready").await;

    let wrong_jump = start(&pin, vec![endpoint(jump_port, &pin)]);
    wait_until(|| matches!(wrong_jump.status(), Status::Closed(_)).then_some(())).await;
    assert_eq!(jump.authentications.load(Ordering::Relaxed), 0);
    assert_eq!(jump.forwarded.load(Ordering::Relaxed), 0);

    let wrong_target = start(&jump_pin, vec![endpoint(jump_port, &jump_pin)]);
    wait_until(|| matches!(wrong_target.status(), Status::Closed(_)).then_some(())).await;
    assert_eq!(jump.forwarded.load(Ordering::Relaxed), 1);
    assert_eq!(target.authentications.load(Ordering::Relaxed), 1);

    let via_jump = start(&pin, vec![endpoint(jump_port, &jump_pin)]);
    wait_until(|| (via_jump.status() != Status::Connecting).then_some(())).await;
    assert_eq!(via_jump.status(), Status::Ready);
    assert_eq!(jump.forwarded.load(Ordering::Relaxed), 2);
    wait_output(&via_jump, b"ready").await;
    direct.input(b"direct echo".to_vec()).unwrap();
    via_jump.input(b"jump echo".to_vec()).unwrap();
    assert_eq!(wait_until(|| direct.try_output()).await, b"direct echo");
    assert_eq!(wait_until(|| via_jump.try_output()).await, b"jump echo");

    drop(via_jump);
    direct.input(b"still open".to_vec()).unwrap();
    wait_output(&direct, b"still open").await;
    for session in [wrong_jump, wrong_target, direct] {
        drop(session);
    }
    jump_task.abort();
    target_task.abort();
}

#[tokio::test]
async fn generated_key_logs_in_to_a_key_only_host_after_host_pin_verification() {
    let login_key = LoginKey::generate().unwrap();
    let public = login_key.public_key().unwrap();
    assert!(public.starts_with("ssh-ed25519 "));
    let fixture = Fixture {
        authorized_key: Some(keys::PublicKey::from_openssh(&public).unwrap()),
        ..Fixture::default()
    };
    let (port, pin, task) = serve(fixture.clone()).await;
    let connect = |pin: &str, authentication| {
        Session::start(
            Endpoint {
                authentication,
                ..endpoint(port, pin)
            },
            vec![],
            None,
            Geometry::default(),
            || {},
        )
        .unwrap()
    };
    let wrong_pin = test_key().public_key().to_openssh().unwrap();
    let rejected = connect(&wrong_pin, Authentication::GeneratedKey(login_key.clone()));
    wait_until(|| matches!(rejected.status(), Status::Closed(_)).then_some(())).await;
    assert_eq!(fixture.key_attempts.load(Ordering::Relaxed), 0);

    let other_key = LoginKey::generate().unwrap();
    let unauthorized = connect(&pin, Authentication::GeneratedKey(other_key));
    wait_until(|| matches!(unauthorized.status(), Status::Closed(_)).then_some(())).await;

    let authorized = connect(&pin, Authentication::GeneratedKey(login_key));
    wait_until(|| (authorized.status() != Status::Connecting).then_some(())).await;
    assert_eq!(authorized.status(), Status::Ready);
    wait_output(&authorized, b"ready").await;
    authorized.input(b"public-key auth works".to_vec()).unwrap();
    wait_output(&authorized, b"public-key auth works").await;
    assert!(fixture.key_attempts.load(Ordering::Relaxed) >= 2);
    assert_eq!(fixture.authentications.load(Ordering::Relaxed), 0);
    drop(authorized);
    task.abort();
}

#[tokio::test]
async fn reads_named_herdr_session_over_authenticated_ssh_without_taking_over_shell() {
    let (port, pin, task) = serve(Fixture {
        herdr: true,
        ..Fixture::default()
    })
    .await;
    let session = Session::start(
        endpoint(port, &pin),
        vec![],
        Some("work".into()),
        Geometry::default(),
        || {},
    )
    .unwrap();
    wait_until(|| (session.status() != Status::Connecting).then_some(())).await;
    assert_eq!(session.status(), Status::Ready);
    let state = session.herdr_state();
    assert_eq!(state.freshness, HostFreshness::Fresh, "{:?}", state.error);
    let snapshot = state.snapshot.unwrap();
    assert_eq!(snapshot.workspaces[0].label, "project");
    assert_eq!(snapshot.panes[0].agent.as_deref(), Some("pi"));
    assert_eq!(snapshot.panes[0].agent_status, HerdrAgentStatus::Blocked);
    wait_output(&session, b"ready").await;
    session.input(b"plain shell".to_vec()).unwrap();
    wait_output(&session, b"plain shell").await;
    drop(session);
    task.abort();
}


#[tokio::test]
async fn tofu_prompts_before_auth_and_connects_after_trusting_host_key() {
    let fixture = Fixture::default();
    let calls = fixture.authentications.clone();
    let (port, pin, task) = serve(fixture).await;

    let first = Session::start(endpoint(port, ""), vec![], None, Geometry::default(), || {})
        .unwrap();
    wait_until(|| (first.status() != Status::Connecting).then_some(())).await;
    assert_eq!(first.status(), Status::VerifyHostKey);
    assert_eq!(calls.load(Ordering::Relaxed), 0);

    let prompt = first.host_key_prompt().expect("expected TOFU host key prompt");
    assert_eq!(prompt.host, "127.0.0.1");
    assert_eq!(prompt.port, port);
    assert!(prompt.fingerprint.starts_with("SHA256:"));
    assert_eq!(prompt.openssh_line(), pin);
    drop(first);

    let trusted = Session::start(
        endpoint(port, &prompt.openssh_line()),
        vec![],
        None,
        Geometry::default(),
        || {},
    )
    .unwrap();
    wait_until(|| (trusted.status() != Status::Connecting).then_some(())).await;
    assert_eq!(trusted.status(), Status::Ready);
    wait_output(&trusted, b"ready").await;
    drop(trusted);
    task.abort();
}

#[tokio::test]
async fn imported_user_private_key_logs_in_over_ssh() {
    let raw = test_key();
    let pem = raw
        .to_openssh(keys::ssh_key::LineEnding::LF)
        .unwrap()
        .to_string();
    let imported = LoginKey::from_private_key(&pem, None).unwrap();
    let public = imported.public_key().unwrap();
    let fixture = Fixture {
        authorized_key: Some(keys::PublicKey::from_openssh(&public).unwrap()),
        ..Fixture::default()
    };
    let (port, pin, task) = serve(fixture.clone()).await;

    let session = Session::start(
        Endpoint {
            authentication: Authentication::GeneratedKey(imported),
            ..endpoint(port, &pin)
        },
        vec![],
        None,
        Geometry::default(),
        || {},
    )
    .unwrap();
    wait_until(|| (session.status() != Status::Connecting).then_some(())).await;
    assert_eq!(session.status(), Status::Ready);
    wait_output(&session, b"ready").await;
    session.input(b"imported key works".to_vec()).unwrap();
    wait_output(&session, b"imported key works").await;
    assert_eq!(fixture.authentications.load(Ordering::Relaxed), 0);
    drop(session);
    task.abort();
}


#[tokio::test]
async fn generated_rsa_and_ecdsa_keys_authenticate_over_ssh() {
    for algo in [KeyAlgorithm::EcdsaP256, KeyAlgorithm::Rsa2048] {
        let login_key = LoginKey::generate_with(algo).unwrap();
        let public = login_key.public_key().unwrap();
        let fixture = Fixture {
            authorized_key: Some(keys::PublicKey::from_openssh(&public).unwrap()),
            ..Fixture::default()
        };
        let (port, pin, task) = serve(fixture.clone()).await;

        let session = Session::start(
            Endpoint {
                authentication: Authentication::GeneratedKey(login_key),
                ..endpoint(port, &pin)
            },
            vec![],
            None,
            Geometry::default(),
            || {},
        )
        .unwrap();
        wait_until(|| (session.status() != Status::Connecting).then_some(())).await;
        assert_eq!(session.status(), Status::Ready, "failed for {algo:?}");
        wait_output(&session, b"ready").await;
        assert_eq!(fixture.authentications.load(Ordering::Relaxed), 0);
        drop(session);
        task.abort();
    }
}

#[tokio::test]
async fn opens_additional_harness_shell_on_existing_ssh_session() {
    let (port, pin, task) = serve(Fixture::default()).await;
    let session = Session::start(endpoint(port, &pin), vec![], None, Geometry::default(), || {})
        .unwrap();
    wait_until(|| (session.status() != Status::Connecting).then_some(())).await;
    assert_eq!(session.status(), Status::Ready);

    session
        .open_harness_shell(
            "harness-1".into(),
            Some("pi".into()),
            Some("~/work".into()),
            Geometry::default(),
        )
        .unwrap();

    let mut seen_harness = Vec::new();
    wait_until(|| {
        while let Some((tid, chunk)) = session.try_shell_output() {
            if tid == "harness-1" {
                seen_harness.extend_from_slice(&chunk);
            }
        }
        seen_harness
            .windows(b"pi\r".len())
            .any(|w| w == b"pi\r")
            .then_some(())
    })
    .await;
    drop(session);
    task.abort();
}

#[tokio::test]
#[ignore = "requires live collie-herdr-host container on 127.0.0.1:2224"]
async fn live_container_ssh_herdr_core_and_tunnel() {
    let ep = Endpoint {
        host: "127.0.0.1".into(),
        port: 2224,
        username: "collie".into(),
        server_key: String::new(), // Exercise real TOFU first-connect flow
        authentication: Authentication::Password("collie-test".into()),
    };
    let first = Session::start(ep, vec![], None, Geometry::default(), || {}).unwrap();

    // 1. Expect TOFU host key prompt against live OpenSSH 10.0p1 container
    wait_until(|| (first.status() != Status::Connecting).then_some(())).await;
    assert_eq!(first.status(), Status::VerifyHostKey);
    let prompt = first.host_key_prompt().expect("expected TOFU prompt");
    assert_eq!(prompt.key_type, "ssh-ed25519");
    let trusted_line = prompt.openssh_line();
    drop(first);

    // 2. Reconnect with trusted host key and authenticate
    let ep = Endpoint {
        host: "127.0.0.1".into(),
        port: 2224,
        username: "collie".into(),
        server_key: trusted_line,
        authentication: Authentication::Password("collie-test".into()),
    };
    let session = Session::start(ep, vec![], None, Geometry::default(), || {}).unwrap();
    wait_until(|| (session.status() == Status::Ready).then_some(())).await;

    // 3. Query live herdr-core and tiny OpenAI-compatible model endpoint inside container
    session
        .input(
            b"herdr-core ls && curl -sf http://127.0.0.1:8080/v1/models && echo COLLIE_E2E_OK\r"
                .to_vec(),
        )
        .unwrap();
    let mut out = Vec::new();
    wait_until(|| {
        while let Some((_tid, chunk)) = session.try_shell_output() {
            out.extend_from_slice(&chunk);
        }
        let s = String::from_utf8_lossy(&out);
        (s.contains("demo / api") && s.contains("collie-tiny-test") && s.contains("COLLIE_E2E_OK"))
            .then_some(())
    })
    .await;

    // 4. Open SSH loopback tunnel to demo_web.py on container's 127.0.0.1:3000
    session.open_tunnel("http://127.0.0.1:3000").unwrap();
    let local_url = wait_until(|| {
        while let Some(ev) = session.take_tunnel_event() {
            if let collie_core::TunnelEvent::Opened(info) = ev {
                return Some(info.local_url);
            }
        }
        None
    })
    .await;

    let addr = local_url
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap()
        .to_owned();
    let mut stream = TcpStream::connect(&addr).await.unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut resp = String::new();
    tokio::io::AsyncReadExt::read_to_string(&mut stream, &mut resp)
        .await
        .unwrap();
    assert!(
        resp.contains("collie tunnel works!"),
        "unexpected tunnel HTTP response: {resp}"
    );
}
