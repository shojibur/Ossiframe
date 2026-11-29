//! Local port forwarding (ADR-0010), compiled only with the `tunnels`
//! feature. A public API: trusted apps can start and stop tunnels from their
//! own code; the `ssh-tunnel` module's commands are one user of it.
//!
//! A running tunnel is a listener on `127.0.0.1:<local port>`. Each accepted
//! socket reserves a connection slot, then opens a `direct-tcpip` channel on
//! the server's existing connection. Pending opens count toward the limits.
//! Stop cancels pending opens and connections and drops the listener before
//! it returns. Nothing starts or reconnects automatically.
//!
//! Forwarded data is never logged, stored or inspected; only byte counts
//! are kept. Forwarding is not read-only: clients used through a tunnel can
//! change remote services.
use crate::session::Connection;
use ossiframe_core::{ExecError, Hostname};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
/// The only listen address. Not configurable.
pub const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
pub const MIN_LOCAL_PORT: u16 = 1024;
pub const MAX_RUNNING_PER_SERVER: usize = 8;
pub const MAX_RUNNING_TOTAL: usize = 16;
/// Connections per tunnel, pending channel opens included.
pub const MAX_CONNECTIONS_PER_TUNNEL: usize = 16;
pub const MAX_CONNECTIONS_TOTAL: usize = 64;
pub const MAX_NAME_CHARS: usize = 64;
/// Stopped tunnel statuses kept so the page can show why a tunnel stopped.
const MAX_STOPPED_STATUSES: usize = 64;
/// Copy buffer per direction of a connection.
const BUFFER: usize = 16 * 1024;
/// Pause after a failed `accept` (for example too many open files).
const ACCEPT_BACKOFF: Duration = Duration::from_millis(50);
/// Presets the UI offers. Stored as plain names.
pub const PRESETS: &[&str] = &["mysql", "postgresql", "redis", "http", "https", "custom"];
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
/// A forwarded byte stream from the connection. `shutdown` ends only the
/// write direction.
pub trait ForwardIo: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> ForwardIo for T {}
// ---- errors and validation -------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TunnelError {
    #[error("{field}: {message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    /// `by` is the id of the running tunnel of this app that holds the port,
    /// or `None` when another program on this computer holds it.
    #[error("port {port} is already in use on this computer")]
    PortInUse { port: u16, by: Option<String> },
    #[error("{0}")]
    Limit(String),
    #[error("the tunnel is already running")]
    AlreadyRunning,
    #[error("the local port could not be opened: {0}")]
    Bind(String),
}
fn invalid(field: &'static str, message: &str) -> TunnelError {
    TunnelError::Invalid {
        field,
        message: message.into(),
    }
}
/// Where a tunnel listens and what it reaches, validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelSpec {
    local_port: u16,
    remote_host: String,
    remote_port: u16,
}
impl TunnelSpec {
    /// Local port 1024 to 65535; remote host an IPv4 or IPv6 literal or a
    /// hostname; remote port 1 to 65535.
    pub fn parse(
        local_port: u16,
        remote_host: &str,
        remote_port: u16,
    ) -> Result<Self, TunnelError> {
        if local_port < MIN_LOCAL_PORT {
            return Err(invalid("localPort", "must be 1024 to 65535"));
        }
        if remote_port == 0 {
            return Err(invalid("remotePort", "must be 1 to 65535"));
        }
        let host = Hostname::parse(remote_host).map_err(|e| invalid("remoteHost", &e.reason))?;
        Ok(Self {
            local_port,
            remote_host: host.as_str().to_owned(),
            remote_port,
        })
    }
    pub fn local_port(&self) -> u16 {
        self.local_port
    }
    pub fn remote_host(&self) -> &str {
        &self.remote_host
    }
    pub fn remote_port(&self) -> u16 {
        self.remote_port
    }
}
/// A tunnel name: 1 to 64 characters after trimming, no control characters.
pub fn parse_name(s: &str) -> Result<String, TunnelError> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > MAX_NAME_CHARS {
        return Err(invalid("name", "must be 1 to 64 characters"));
    }
    if s.chars().any(char::is_control) {
        return Err(invalid("name", "cannot contain control characters"));
    }
    Ok(s.to_owned())
}
pub fn parse_preset(s: &str) -> Result<String, TunnelError> {
    PRESETS
        .iter()
        .find(|p| **p == s)
        .map(|p| (*p).to_owned())
        .ok_or_else(|| invalid("preset", "is not a known preset"))
}
// ---- status ----------------------------------------------------------------------------
/// Whether the local port is open. Says nothing about the destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ListenerState {
    Listening,
    Stopped,
}
/// Whether the server could open a channel to the destination, from the
/// latest channel open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DestinationState {
    /// No connection has been made through the tunnel since it started.
    Untested,
    Reachable,
    Refused,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StopReason {
    /// Stopped by the user or the app.
    Stopped,
    /// The server disconnected, was removed, or its host key changed.
    Disconnected,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelStatus {
    pub tunnel_id: String,
    pub server_id: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
    pub listener: ListenerState,
    pub destination: DestinationState,
    /// Why the latest channel open was refused.
    pub destination_message: Option<String>,
    pub destination_checked_at: Option<String>,
    pub open_connections: usize,
    pub pending_opens: usize,
    pub total_connections: u64,
    /// Sockets closed at once because a limit was reached.
    pub rejected_connections: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub last_error: Option<String>,
    pub stop_reason: Option<StopReason>,
    pub started_at: String,
    pub stopped_at: Option<String>,
}
#[derive(Default)]
struct Destination {
    state: Option<bool>,
    message: Option<String>,
    at: Option<String>,
}
#[derive(Default)]
struct Stats {
    pending: AtomicUsize,
    open: AtomicUsize,
    total: AtomicU64,
    rejected: AtomicU64,
    sent: AtomicU64,
    received: AtomicU64,
    destination: Mutex<Destination>,
    last_error: Mutex<Option<String>>,
}
impl Stats {
    fn reached(&self) {
        let mut d = lock(&self.destination);
        d.state = Some(true);
        d.message = None;
        d.at = Some(crate::store::now());
    }
    fn refused(&self, message: String) {
        let mut d = lock(&self.destination);
        d.state = Some(false);
        d.message = Some(message.clone());
        d.at = Some(crate::store::now());
        drop(d);
        *lock(&self.last_error) = Some(message);
    }
}
/// Increments a gauge and decrements it when dropped, also when the task
/// holding it is aborted.
struct Gauge {
    stats: Arc<Stats>,
    which: fn(&Stats) -> &AtomicUsize,
}
impl Gauge {
    fn new(stats: &Arc<Stats>, which: fn(&Stats) -> &AtomicUsize) -> Self {
        which(stats).fetch_add(1, Ordering::SeqCst);
        Self {
            stats: stats.clone(),
            which,
        }
    }
}
impl Drop for Gauge {
    fn drop(&mut self) {
        (self.which)(&self.stats).fetch_sub(1, Ordering::SeqCst);
    }
}
// ---- manager ---------------------------------------------------------------------------
/// What a tunnel needs from the service: the server and its live connection.
pub struct TunnelTarget {
    pub server_id: String,
    pub conn: Arc<dyn Connection>,
}
struct Running {
    server_id: String,
    spec: TunnelSpec,
    stats: Arc<Stats>,
    /// Connection slots in use (pending opens and open connections).
    slots: usize,
    stop: watch::Sender<bool>,
    done: watch::Receiver<bool>,
    reason: Option<StopReason>,
    started_at: String,
}
#[derive(Default)]
struct State {
    running: HashMap<String, Running>,
    slots_total: usize,
    stopped: HashMap<String, TunnelStatus>,
    stopped_order: VecDeque<String>,
}
/// The running tunnels of one app. Cloning shares them.
#[derive(Clone, Default)]
pub struct Tunnels {
    state: Arc<Mutex<State>>,
}
impl fmt::Debug for Tunnels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tunnels")
            .field("running", &lock(&self.state).running.len())
            .finish()
    }
}
/// A reserved connection slot, released when dropped.
struct Slot {
    state: Arc<Mutex<State>>,
    tunnel_id: String,
}
impl Drop for Slot {
    fn drop(&mut self) {
        let mut st = lock(&self.state);
        st.slots_total = st.slots_total.saturating_sub(1);
        if let Some(r) = st.running.get_mut(&self.tunnel_id) {
            r.slots = r.slots.saturating_sub(1);
        }
    }
}
fn snapshot(
    id: &str,
    r: &Running,
    listener: ListenerState,
    stopped_at: Option<String>,
) -> TunnelStatus {
    let d = lock(&r.stats.destination);
    TunnelStatus {
        tunnel_id: id.to_owned(),
        server_id: r.server_id.clone(),
        local_port: r.spec.local_port,
        remote_host: r.spec.remote_host.clone(),
        remote_port: r.spec.remote_port,
        listener,
        destination: match d.state {
            None => DestinationState::Untested,
            Some(true) => DestinationState::Reachable,
            Some(false) => DestinationState::Refused,
        },
        destination_message: d.message.clone(),
        destination_checked_at: d.at.clone(),
        open_connections: r.stats.open.load(Ordering::SeqCst),
        pending_opens: r.stats.pending.load(Ordering::SeqCst),
        total_connections: r.stats.total.load(Ordering::SeqCst),
        rejected_connections: r.stats.rejected.load(Ordering::SeqCst),
        bytes_sent: r.stats.sent.load(Ordering::Relaxed),
        bytes_received: r.stats.received.load(Ordering::Relaxed),
        last_error: lock(&r.stats.last_error).clone(),
        stop_reason: r.reason,
        started_at: r.started_at.clone(),
        stopped_at,
    }
}
impl Tunnels {
    pub fn new() -> Self {
        Self::default()
    }
    /// Starts listening on `127.0.0.1:<local port>` and forwarding to the
    /// spec's destination through `target`. `tunnel_id` names the tunnel in
    /// this app (the module uses the saved configuration's id).
    pub async fn start(
        &self,
        target: TunnelTarget,
        tunnel_id: &str,
        spec: TunnelSpec,
    ) -> Result<TunnelStatus, TunnelError> {
        if tunnel_id.is_empty() || tunnel_id.len() > 64 {
            return Err(invalid("tunnelId", "must be 1 to 64 bytes"));
        }
        let (stop_tx, stop_rx) = watch::channel(false);
        let (done_tx, done_rx) = watch::channel(false);
        let stats = Arc::new(Stats::default());
        // Reserve the id, the counts and the port before binding.
        {
            let mut st = lock(&self.state);
            if st.running.contains_key(tunnel_id) {
                return Err(TunnelError::AlreadyRunning);
            }
            if let Some((id, _)) = st
                .running
                .iter()
                .find(|(_, r)| r.spec.local_port == spec.local_port)
            {
                return Err(TunnelError::PortInUse {
                    port: spec.local_port,
                    by: Some(id.clone()),
                });
            }
            let per = st
                .running
                .values()
                .filter(|r| r.server_id == target.server_id)
                .count();
            if per >= MAX_RUNNING_PER_SERVER {
                return Err(TunnelError::Limit(format!(
                    "at most {MAX_RUNNING_PER_SERVER} running tunnels per server"
                )));
            }
            if st.running.len() >= MAX_RUNNING_TOTAL {
                return Err(TunnelError::Limit(format!(
                    "at most {MAX_RUNNING_TOTAL} running tunnels in total"
                )));
            }
            st.running.insert(
                tunnel_id.to_owned(),
                Running {
                    server_id: target.server_id.clone(),
                    spec: spec.clone(),
                    stats: stats.clone(),
                    slots: 0,
                    stop: stop_tx,
                    done: done_rx,
                    reason: None,
                    started_at: crate::store::now(),
                },
            );
        }
        let listener = match TcpListener::bind((LOOPBACK, spec.local_port)).await {
            Ok(l) => l,
            Err(e) => {
                lock(&self.state).running.remove(tunnel_id);
                return Err(if e.kind() == std::io::ErrorKind::AddrInUse {
                    TunnelError::PortInUse {
                        port: spec.local_port,
                        by: None,
                    }
                } else {
                    TunnelError::Bind(e.kind().to_string())
                });
            }
        };
        let me = self.clone();
        let id = tunnel_id.to_owned();
        tokio::spawn(async move {
            me.serve(listener, target.conn, &id, spec, stats, stop_rx)
                .await;
            let _ = done_tx.send(true);
        });
        let mut st = lock(&self.state);
        st.stopped.remove(tunnel_id);
        st.stopped_order.retain(|i| i != tunnel_id);
        // `None` only if a stop already removed it.
        st.running
            .get(tunnel_id)
            .map(|r| snapshot(tunnel_id, r, ListenerState::Listening, None))
            .ok_or_else(|| TunnelError::Bind("stopped while starting".into()))
    }
    fn reserve(&self, tunnel_id: &str) -> Option<Slot> {
        let mut st = lock(&self.state);
        if st.slots_total >= MAX_CONNECTIONS_TOTAL {
            return None;
        }
        let r = st.running.get_mut(tunnel_id)?;
        if r.slots >= MAX_CONNECTIONS_PER_TUNNEL || r.reason.is_some() {
            return None;
        }
        r.slots += 1;
        st.slots_total += 1;
        Some(Slot {
            state: self.state.clone(),
            tunnel_id: tunnel_id.to_owned(),
        })
    }
    async fn serve(
        &self,
        listener: TcpListener,
        conn: Arc<dyn Connection>,
        id: &str,
        spec: TunnelSpec,
        stats: Arc<Stats>,
        mut stop: watch::Receiver<bool>,
    ) {
        let mut tasks = JoinSet::new();
        loop {
            tokio::select! {
                _ = stop.changed() => break,
                Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
                accepted = listener.accept() => match accepted {
                    Ok((sock, peer)) => match self.reserve(id) {
                        Some(slot) => {
                            tasks.spawn(forward_one(sock, peer.port(), conn.clone(), spec.clone(), stats.clone(), slot));
                        }
                        None => {
                            stats.rejected.fetch_add(1, Ordering::SeqCst);
                            drop(sock);
                        }
                    },
                    Err(e) => {
                        *lock(&stats.last_error) = Some(format!("accept failed ({})", e.kind()));
                        tokio::time::sleep(ACCEPT_BACKOFF).await;
                    }
                },
            }
        }
        // Cancel pending opens and connections, wait for them, then release
        // the port.
        tasks.abort_all();
        while tasks.join_next().await.is_some() {}
        drop(listener);
    }
    /// Stops a tunnel and returns once its listener and every connection
    /// are gone. Returns false if it was not running.
    pub async fn stop(&self, tunnel_id: &str) -> bool {
        self.stop_with(tunnel_id, StopReason::Stopped).await
    }
    async fn stop_with(&self, tunnel_id: &str, reason: StopReason) -> bool {
        let mut done = {
            let mut st = lock(&self.state);
            let Some(r) = st.running.get_mut(tunnel_id) else {
                return false;
            };
            r.reason.get_or_insert(reason);
            let _ = r.stop.send(true);
            r.done.clone()
        };
        // Err means the task ended without signalling (it panicked): done too.
        let _ = done.wait_for(|d| *d).await;
        let mut st = lock(&self.state);
        if let Some(r) = st.running.remove(tunnel_id) {
            let status = snapshot(
                tunnel_id,
                &r,
                ListenerState::Stopped,
                Some(crate::store::now()),
            );
            st.stopped.insert(tunnel_id.to_owned(), status);
            st.stopped_order.retain(|i| i != tunnel_id);
            st.stopped_order.push_back(tunnel_id.to_owned());
            while st.stopped_order.len() > MAX_STOPPED_STATUSES {
                if let Some(old) = st.stopped_order.pop_front() {
                    st.stopped.remove(&old);
                }
            }
        }
        true
    }
    /// Stops every tunnel of a server because its connection ended. Called
    /// on disconnect, connection loss, server removal and host key change.
    pub async fn close_server(&self, server_id: &str) {
        let ids: Vec<String> = lock(&self.state)
            .running
            .iter()
            .filter(|(_, r)| r.server_id == server_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            self.stop_with(&id, StopReason::Disconnected).await;
        }
    }
    /// Running and recently stopped tunnels of a server.
    pub fn status(&self, server_id: &str) -> Vec<TunnelStatus> {
        let st = lock(&self.state);
        let mut out: Vec<TunnelStatus> = st
            .running
            .iter()
            .filter(|(_, r)| r.server_id == server_id)
            .map(|(id, r)| snapshot(id, r, ListenerState::Listening, None))
            .collect();
        out.extend(
            st.stopped
                .values()
                .filter(|s| s.server_id == server_id && !st.running.contains_key(&s.tunnel_id))
                .cloned(),
        );
        out
    }
    pub fn is_running(&self, tunnel_id: &str) -> bool {
        lock(&self.state).running.contains_key(tunnel_id)
    }
    /// Drops the kept status of a stopped tunnel (for example after its
    /// configuration was deleted).
    pub fn forget(&self, tunnel_id: &str) {
        let mut st = lock(&self.state);
        st.stopped.remove(tunnel_id);
        st.stopped_order.retain(|i| i != tunnel_id);
    }
    /// A local port that was free a moment ago. Advisory: another program
    /// can take it before the tunnel starts.
    pub fn suggest_port(&self) -> Result<u16, TunnelError> {
        for _ in 0..16 {
            let l = std::net::TcpListener::bind((LOOPBACK, 0))
                .map_err(|e| TunnelError::Bind(e.kind().to_string()))?;
            let port = l
                .local_addr()
                .map_err(|e| TunnelError::Bind(e.kind().to_string()))?
                .port();
            if port >= MIN_LOCAL_PORT
                && !lock(&self.state)
                    .running
                    .values()
                    .any(|r| r.spec.local_port == port)
            {
                return Ok(port);
            }
        }
        Err(TunnelError::Bind("no free port found".into()))
    }
}
async fn forward_one(
    sock: TcpStream,
    peer_port: u16,
    conn: Arc<dyn Connection>,
    spec: TunnelSpec,
    stats: Arc<Stats>,
    _slot: Slot,
) {
    let pending = Gauge::new(&stats, |s| &s.pending);
    let opened = conn
        .open_forward(&spec.remote_host, spec.remote_port, peer_port)
        .await;
    drop(pending);
    let remote = match opened {
        Ok(r) => r,
        Err(e) => {
            stats.refused(match e {
                ExecError::Channel(m) => m,
                other => other.to_string(),
            });
            return;
        }
    };
    stats.reached();
    stats.total.fetch_add(1, Ordering::SeqCst);
    let _open = Gauge::new(&stats, |s| &s.open);
    let _ = sock.set_nodelay(true);
    pump(sock, remote, &stats).await;
}
/// Copies both directions. EOF on one side shuts down only the other
/// side's write direction, so half-closed connections keep working.
async fn pump(sock: TcpStream, remote: Box<dyn ForwardIo>, stats: &Stats) {
    let (mut local_read, mut local_write) = sock.into_split();
    let (mut remote_read, mut remote_write) = tokio::io::split(remote);
    let up = async {
        copy_counted(&mut local_read, &mut remote_write, &stats.sent).await;
        let _ = remote_write.shutdown().await;
    };
    let down = async {
        copy_counted(&mut remote_read, &mut local_write, &stats.received).await;
        let _ = local_write.shutdown().await;
    };
    tokio::join!(up, down);
}
async fn copy_counted<R, W>(r: &mut R, w: &mut W, counter: &AtomicU64)
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut buf = vec![0u8; BUFFER];
    loop {
        let n = match r.read(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        if w.write_all(&buf[..n]).await.is_err() {
            return;
        }
        counter.fetch_add(n as u64, Ordering::Relaxed);
    }
}
#[cfg(test)]
#[path = "tunnels_tests.rs"]
mod tests;
