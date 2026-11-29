use super::*;
use async_trait::async_trait;
use ossiframe_core::{CancelToken, CommandSpec, ExecResult, Executor};
use std::net::SocketAddr;
/// What the fake server does with each forward channel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Remote {
    /// Echoes everything back.
    Echo,
    /// Reads until EOF, then replies "pong" and closes (needs half-close).
    ReplyAfterEof,
    /// Refuses the channel.
    Refuse,
    /// Never answers the open.
    Hang,
}
struct FakeConn {
    remote: Remote,
    opens: AtomicUsize,
}
#[async_trait]
impl Executor for FakeConn {
    async fn run(&self, _: &CommandSpec, _: &CancelToken) -> Result<ExecResult, ExecError> {
        Err(ExecError::Channel("no commands in this fake".into()))
    }
}
#[async_trait]
impl Connection for FakeConn {
    fn is_closed(&self) -> bool {
        false
    }
    async fn close(&self) {}
    async fn open_forward(
        &self,
        _host: &str,
        _port: u16,
        _orig: u16,
    ) -> Result<Box<dyn ForwardIo>, ExecError> {
        self.opens.fetch_add(1, Ordering::SeqCst);
        match self.remote {
            Remote::Refuse => {
                return Err(ExecError::Channel(
                    "the server does not allow port forwarding (administratively prohibited)"
                        .into(),
                ));
            }
            Remote::Hang => std::future::pending::<()>().await,
            _ => {}
        }
        let (ours, mut theirs) = tokio::io::duplex(64 * 1024);
        let mode = self.remote;
        tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            if mode == Remote::Echo {
                loop {
                    match theirs.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if theirs.write_all(&buf[..n]).await.is_err() {
                                break;
                            }
                        }
                    }
                }
                let _ = theirs.shutdown().await;
            } else {
                let mut got = Vec::new();
                let _ = theirs.read_to_end(&mut got).await;
                let _ = theirs.write_all(b"pong").await;
                let _ = theirs.shutdown().await;
            }
        });
        Ok(Box::new(ours))
    }
}
fn target(server: &str, remote: Remote) -> (TunnelTarget, Arc<FakeConn>) {
    let conn = Arc::new(FakeConn {
        remote,
        opens: AtomicUsize::new(0),
    });
    (
        TunnelTarget {
            server_id: server.into(),
            conn: conn.clone(),
        },
        conn,
    )
}
fn spec(port: u16) -> TunnelSpec {
    TunnelSpec::parse(port, "127.0.0.1", 3306).unwrap()
}
async fn connect(port: u16) -> TcpStream {
    TcpStream::connect(SocketAddr::from((LOOPBACK, port)))
        .await
        .unwrap()
}
async fn until<F: Fn() -> bool>(f: F) {
    // Up to 10 s: CI runners are slower than a laptop when tests run in parallel.
    for _ in 0..2000 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("condition not reached");
}
fn status_of(t: &Tunnels, server: &str, id: &str) -> TunnelStatus {
    t.status(server)
        .into_iter()
        .find(|s| s.tunnel_id == id)
        .unwrap()
}
// ---- validation ----
#[test]
fn hostile_input_is_rejected_and_ipv6_destinations_are_allowed() {
    for port in [0, 80, 1023] {
        assert!(
            TunnelSpec::parse(port, "127.0.0.1", 3306).is_err(),
            "{port}"
        );
    }
    assert!(TunnelSpec::parse(1024, "127.0.0.1", 0).is_err());
    for host in [
        "",
        "-oProxyCommand=x",
        "a b",
        "db\n",
        "x;y",
        &"a".repeat(254),
    ] {
        assert!(TunnelSpec::parse(13306, host, 3306).is_err(), "{host:?}");
    }
    for host in ["127.0.0.1", "::1", "fd00::10", "db.internal", "10.0.0.5"] {
        assert!(TunnelSpec::parse(13306, host, 3306).is_ok(), "{host}");
    }
    assert!(parse_name("  MySQL  ").is_ok());
    for bad in ["", "   ", "a\u{1b}b", &"n".repeat(65)] {
        assert!(parse_name(bad).is_err(), "{bad:?}");
    }
    assert!(parse_preset("mysql").is_ok());
    assert!(parse_preset("socks").is_err());
}
#[test]
fn listeners_are_ipv4_loopback_only() {
    assert_eq!(LOOPBACK, Ipv4Addr::new(127, 0, 0, 1));
}
// ---- forwarding ----
#[tokio::test]
async fn listening_is_reported_separately_from_destination_reachability() {
    let t = Tunnels::new();
    let port = t.suggest_port().unwrap();
    let (tg, _) = target("s", Remote::Echo);
    let st = t.start(tg, "a", spec(port)).await.unwrap();
    assert_eq!(st.listener, ListenerState::Listening);
    assert_eq!(st.destination, DestinationState::Untested);
    let mut c = connect(port).await;
    c.write_all(b"hello").await.unwrap();
    let mut buf = [0u8; 5];
    c.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"hello");
    let s = status_of(&t, "s", "a");
    assert_eq!(s.destination, DestinationState::Reachable);
    assert_eq!(
        (s.bytes_sent, s.bytes_received, s.open_connections),
        (5, 5, 1)
    );
    drop(c);
    until(|| status_of(&t, "s", "a").open_connections == 0).await;
    assert_eq!(status_of(&t, "s", "a").total_connections, 1);
    assert!(t.stop("a").await);
}
#[tokio::test]
async fn a_refused_destination_keeps_listening_and_reports_why() {
    let t = Tunnels::new();
    let port = t.suggest_port().unwrap();
    let (tg, _) = target("s", Remote::Refuse);
    t.start(tg, "a", spec(port)).await.unwrap();
    let mut c = connect(port).await;
    let mut buf = Vec::new();
    let _ = c.read_to_end(&mut buf).await;
    until(|| status_of(&t, "s", "a").destination == DestinationState::Refused).await;
    let s = status_of(&t, "s", "a");
    assert_eq!(s.listener, ListenerState::Listening);
    assert!(
        s.destination_message
            .unwrap()
            .contains("administratively prohibited")
    );
    assert_eq!(s.total_connections, 0);
    t.stop("a").await;
}
#[tokio::test]
async fn half_close_is_preserved() {
    let t = Tunnels::new();
    let port = t.suggest_port().unwrap();
    let (tg, _) = target("s", Remote::ReplyAfterEof);
    t.start(tg, "a", spec(port)).await.unwrap();
    let mut c = connect(port).await;
    c.write_all(b"ping").await.unwrap();
    c.shutdown().await.unwrap();
    let mut reply = Vec::new();
    c.read_to_end(&mut reply).await.unwrap();
    assert_eq!(reply, b"pong");
    t.stop("a").await;
}
// ---- limits, stop and cleanup ----
#[tokio::test]
async fn pending_opens_count_toward_the_limit_and_stop_cancels_them() {
    let t = Tunnels::new();
    let port = t.suggest_port().unwrap();
    let (tg, conn) = target("s", Remote::Hang);
    t.start(tg, "a", spec(port)).await.unwrap();
    let mut clients = Vec::new();
    for _ in 0..MAX_CONNECTIONS_PER_TUNNEL {
        clients.push(connect(port).await);
    }
    until(|| status_of(&t, "s", "a").pending_opens == MAX_CONNECTIONS_PER_TUNNEL).await;
    let mut extra = connect(port).await;
    let mut buf = Vec::new();
    let _ = extra.read_to_end(&mut buf).await;
    until(|| status_of(&t, "s", "a").rejected_connections == 1).await;
    assert_eq!(
        conn.opens.load(Ordering::SeqCst),
        MAX_CONNECTIONS_PER_TUNNEL
    );
    assert!(t.stop("a").await);
    // Every pending open was cancelled and the port is free again.
    let s = status_of(&t, "s", "a");
    assert_eq!(
        (s.listener, s.pending_opens, s.open_connections),
        (ListenerState::Stopped, 0, 0)
    );
    assert_eq!(s.stop_reason, Some(StopReason::Stopped));
    assert!(
        std::net::TcpListener::bind((LOOPBACK, port)).is_ok(),
        "no orphan listener"
    );
    for mut c in clients {
        let mut b = Vec::new();
        let _ = c.read_to_end(&mut b).await;
    }
}
#[tokio::test]
async fn stop_closes_active_connections_and_releases_the_port() {
    let t = Tunnels::new();
    let port = t.suggest_port().unwrap();
    let (tg, _) = target("s", Remote::Echo);
    t.start(tg, "a", spec(port)).await.unwrap();
    let mut c = connect(port).await;
    c.write_all(b"x").await.unwrap();
    let mut one = [0u8; 1];
    c.read_exact(&mut one).await.unwrap();
    t.stop("a").await;
    let mut rest = Vec::new();
    let r = tokio::time::timeout(Duration::from_secs(2), c.read_to_end(&mut rest)).await;
    assert!(r.is_ok(), "the connection was closed");
    assert!(std::net::TcpListener::bind((LOOPBACK, port)).is_ok());
    assert!(!t.is_running("a"));
    assert!(!t.stop("a").await, "a second stop finds nothing");
}
#[tokio::test]
async fn port_conflicts_are_detected() {
    let t = Tunnels::new();
    let held = std::net::TcpListener::bind((LOOPBACK, 0)).unwrap();
    let busy = held.local_addr().unwrap().port();
    let (tg, _) = target("s", Remote::Echo);
    assert_eq!(
        t.start(tg, "a", spec(busy)).await.unwrap_err(),
        TunnelError::PortInUse {
            port: busy,
            by: None
        }
    );
    assert!(!t.is_running("a"));
    drop(held);
    let port = t.suggest_port().unwrap();
    let (tg, _) = target("s", Remote::Echo);
    t.start(tg, "a", spec(port)).await.unwrap();
    let (tg, _) = target("s", Remote::Echo);
    assert_eq!(
        t.start(tg, "b", spec(port)).await.unwrap_err(),
        TunnelError::PortInUse {
            port,
            by: Some("a".into())
        }
    );
    let (tg, _) = target("s", Remote::Echo);
    assert_eq!(
        t.start(tg, "a", spec(port)).await.unwrap_err(),
        TunnelError::AlreadyRunning
    );
    t.stop("a").await;
}
#[tokio::test]
async fn running_tunnels_are_limited_per_server_and_in_total() {
    let t = Tunnels::new();
    let mut n = 0;
    for server in ["s", "t"] {
        for i in 0..MAX_RUNNING_PER_SERVER {
            let (tg, _) = target(server, Remote::Echo);
            let port = t.suggest_port().unwrap();
            t.start(tg, &format!("{server}{i}"), spec(port))
                .await
                .unwrap();
            n += 1;
        }
    }
    assert_eq!(n, MAX_RUNNING_TOTAL);
    let (tg, _) = target("s", Remote::Echo);
    let p = t.suggest_port().unwrap();
    assert!(matches!(
        t.start(tg, "s-over", spec(p)).await,
        Err(TunnelError::Limit(_))
    ));
    let (tg, _) = target("u", Remote::Echo);
    assert!(matches!(
        t.start(tg, "u0", spec(p)).await,
        Err(TunnelError::Limit(_))
    ));
    for server in ["s", "t"] {
        t.close_server(server).await;
    }
    assert!(
        t.status("s")
            .iter()
            .all(|s| s.listener == ListenerState::Stopped)
    );
}
#[tokio::test]
async fn disconnect_stops_every_tunnel_of_the_server_only() {
    let t = Tunnels::new();
    let (p1, p2, p3) = (
        t.suggest_port().unwrap(),
        t.suggest_port().unwrap(),
        t.suggest_port().unwrap(),
    );
    t.start(target("s", Remote::Echo).0, "a", spec(p1))
        .await
        .unwrap();
    t.start(target("s", Remote::Echo).0, "b", spec(p2))
        .await
        .unwrap();
    t.start(target("other", Remote::Echo).0, "c", spec(p3))
        .await
        .unwrap();
    t.close_server("s").await;
    for id in ["a", "b"] {
        let s = status_of(&t, "s", id);
        assert_eq!(s.listener, ListenerState::Stopped);
        assert_eq!(s.stop_reason, Some(StopReason::Disconnected));
    }
    assert!(t.is_running("c"));
    assert!(std::net::TcpListener::bind((LOOPBACK, p1)).is_ok());
    t.stop("c").await;
}
