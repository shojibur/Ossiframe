//! Interactive terminal sessions (ADR-0008), compiled only with the
//! `terminal` feature.
//!
//! A session is a PTY channel on a server's existing connection. It is driven
//! only by the user's keystrokes, through the commands of the `ssh-terminal`
//! module. Sessions do not use `with_connection` or the per-server guard, so
//! they never block or wait for an operation.
//!
//! Terminal input and output are never logged, stored, put in an error
//! message or sent anywhere except the session's own sink. `Debug` output
//! shows counts and lengths only.
use crate::session::Connection;
use async_trait::async_trait;
use ossiframe_core::ExecError;
use ossiframe_ssh::ShellEvent;
use serde::Serialize;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Largest input accepted per write.
pub const MAX_WRITE: usize = 64 * 1024;
pub const MAX_COLS: u16 = 500;
pub const MAX_ROWS: u16 = 200;
pub const MAX_PER_SERVER: usize = 4;
pub const MAX_TOTAL: usize = 8;
/// Output bytes sent to the terminal view but not yet acknowledged as
/// written. Forwarding waits at this limit, and the bounded shell queue then
/// makes the SSH reader wait, so a fast producer is paced by the view.
pub const MAX_UNACKED: u64 = 256 * 1024;
/// Largest single acknowledgement accepted.
pub const MAX_ACK: u64 = 16 * 1024 * 1024;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Input side of an open shell. Implemented for the SSH shell channel; tests
/// use fakes.
#[async_trait]
pub trait ShellIo: Send + Sync {
    async fn write(&self, data: &[u8]) -> Result<(), ExecError>;
    async fn resize(&self, cols: u16, rows: u16) -> Result<(), ExecError>;
    /// Best effort and bounded.
    async fn close(&self);
}

#[async_trait]
impl ShellIo for ossiframe_ssh::ShellSession {
    async fn write(&self, data: &[u8]) -> Result<(), ExecError> {
        ossiframe_ssh::ShellSession::write(self, data).await
    }
    async fn resize(&self, cols: u16, rows: u16) -> Result<(), ExecError> {
        ossiframe_ssh::ShellSession::resize(self, cols, rows).await
    }
    async fn close(&self) {
        ossiframe_ssh::ShellSession::close(self).await;
    }
}

/// An open shell: its input side and its bounded output queue.
pub type OpenedShell = (Arc<dyn ShellIo>, mpsc::Receiver<ShellEvent>);

/// Why a session ended. Serialized as the `reason` of the closed message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseReason {
    /// The shell ended; the exit code is in the message when known.
    Exited,
    /// The connection ended: disconnect, connection lost, or server removed.
    Disconnected,
    /// The pinned host key or the server identity changed.
    IdentityChanged,
    ClosedByUser,
    /// The channel failed or the window went away.
    Error,
}

/// What a session sends to its own sink, in order: `Opened`, any number of
/// `Data`, then exactly one `Closed`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TerminalMessage {
    Opened {
        user: String,
        operation_active: bool,
    },
    /// Base64 of raw output bytes. The bytes may end in the middle of a UTF-8
    /// sequence, so the frontend decodes them with a streaming decoder.
    Data { data: String },
    Closed {
        reason: CloseReason,
        exit_code: Option<u32>,
    },
}

impl fmt::Debug for TerminalMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TerminalMessage::Opened { .. } => write!(f, "Opened"),
            TerminalMessage::Data { data } => write!(f, "Data({} chars)", data.len()),
            TerminalMessage::Closed { reason, exit_code } => {
                write!(f, "Closed({reason:?}, {exit_code:?})")
            }
        }
    }
}

/// Where a session's messages go (a Tauri `Channel` in the app).
pub trait TerminalSink: Send + Sync {
    /// Returns false when the receiver is gone.
    fn send(&self, msg: TerminalMessage) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TerminalError {
    #[error("terminal session not found")]
    NotFound,
    #[error("input is larger than {MAX_WRITE} bytes")]
    TooLarge,
    #[error("terminal size must be 1 to {MAX_COLS} columns and 1 to {MAX_ROWS} rows")]
    BadSize,
    #[error("at most {MAX_PER_SERVER} terminals per server")]
    ServerLimit,
    #[error("at most {MAX_TOTAL} terminals in total")]
    TotalLimit,
    #[error("terminal window is gone")]
    Gone,
    #[error("{0}")]
    Shell(ExecError),
}

pub fn valid_size(cols: u16, rows: u16) -> bool {
    (1..=MAX_COLS).contains(&cols) && (1..=MAX_ROWS).contains(&rows)
}

/// Parameters for [`Terminals::open`].
pub struct OpenRequest {
    pub server_id: String,
    /// Host key fingerprint pinned when the session opened.
    pub pin_sha256: String,
    pub user: String,
    pub operation_active: bool,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalInfo {
    pub session_id: String,
    pub opened_at: String,
}

/// Bytes sent to the view and not yet acknowledged.
#[derive(Default)]
struct Flow {
    unacked: Mutex<u64>,
    room: tokio::sync::Notify,
}

impl Flow {
    /// Waits until fewer than [`MAX_UNACKED`] bytes are outstanding.
    async fn wait_room(&self) {
        loop {
            let notified = self.room.notified();
            if *lock(&self.unacked) < MAX_UNACKED {
                return;
            }
            notified.await;
        }
    }

    fn sent(&self, n: usize) {
        *lock(&self.unacked) += n as u64;
    }

    fn ack(&self, n: u64) {
        let mut u = lock(&self.unacked);
        *u = u.saturating_sub(n);
        drop(u);
        self.room.notify_waiters();
    }
}

/// Sends messages while the session is open and never after `Closed`.
struct Gate {
    sink: Arc<dyn TerminalSink>,
    closed: Mutex<bool>,
}

impl Gate {
    fn data(&self, bytes: &[u8]) -> bool {
        let closed = lock(&self.closed);
        !*closed
            && self.sink.send(TerminalMessage::Data {
                data: base64(bytes),
            })
    }

    /// Sends `Closed` once. Returns false if it was already sent.
    fn close(&self, reason: CloseReason, exit_code: Option<u32>) -> bool {
        let mut closed = lock(&self.closed);
        if *closed {
            return false;
        }
        *closed = true;
        let _ = self
            .sink
            .send(TerminalMessage::Closed { reason, exit_code });
        true
    }
}

struct Entry {
    server_id: String,
    pin_sha256: String,
    opened_at: String,
    seq: u64,
    io: Arc<dyn ShellIo>,
    gate: Arc<Gate>,
    flow: Arc<Flow>,
    pump: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct State {
    sessions: HashMap<String, Entry>,
    /// Sessions being opened, counted against the limits.
    pending: HashMap<String, usize>,
    next_seq: u64,
}

impl State {
    fn count(&self, server_id: &str) -> (usize, usize) {
        let per = self
            .sessions
            .values()
            .filter(|e| e.server_id == server_id)
            .count()
            + self.pending.get(server_id).copied().unwrap_or(0);
        let total = self.sessions.len() + self.pending.values().sum::<usize>();
        (per, total)
    }

    fn unreserve(&mut self, server_id: &str) {
        if let Some(n) = self.pending.get_mut(server_id) {
            *n -= 1;
            if *n == 0 {
                self.pending.remove(server_id);
            }
        }
    }
}

/// The terminal sessions of one app. Cloning shares the same sessions.
#[derive(Clone, Default)]
pub struct Terminals {
    state: Arc<Mutex<State>>,
}

impl fmt::Debug for Terminals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Terminals")
            .field("sessions", &lock(&self.state).sessions.len())
            .finish()
    }
}

impl Terminals {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a shell on `conn` and starts forwarding its output to `sink`.
    /// The sink receives `Opened` first. Returns the session id.
    pub async fn open(
        &self,
        req: OpenRequest,
        conn: Arc<dyn Connection>,
        sink: Arc<dyn TerminalSink>,
    ) -> Result<String, TerminalError> {
        if !valid_size(req.cols, req.rows) {
            return Err(TerminalError::BadSize);
        }
        {
            let mut st = lock(&self.state);
            let (per, total) = st.count(&req.server_id);
            if per >= MAX_PER_SERVER {
                return Err(TerminalError::ServerLimit);
            }
            if total >= MAX_TOTAL {
                return Err(TerminalError::TotalLimit);
            }
            *st.pending.entry(req.server_id.clone()).or_default() += 1;
        }
        let opened = conn.open_shell(req.cols, req.rows).await;
        let (io, rx) = match opened {
            Ok(v) => v,
            Err(e) => {
                lock(&self.state).unreserve(&req.server_id);
                return Err(TerminalError::Shell(e));
            }
        };
        let gate = Arc::new(Gate {
            sink,
            closed: Mutex::new(false),
        });
        let first = TerminalMessage::Opened {
            user: req.user,
            operation_active: req.operation_active,
        };
        if !gate.sink.send(first) {
            lock(&self.state).unreserve(&req.server_id);
            io.close().await;
            return Err(TerminalError::Gone);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let flow = Arc::new(Flow::default());
        {
            let mut st = lock(&self.state);
            st.unreserve(&req.server_id);
            let seq = st.next_seq;
            st.next_seq += 1;
            st.sessions.insert(
                id.clone(),
                Entry {
                    server_id: req.server_id,
                    pin_sha256: req.pin_sha256,
                    opened_at: crate::store::now(),
                    seq,
                    io,
                    gate: gate.clone(),
                    flow: flow.clone(),
                    pump: None,
                },
            );
        }
        let handle = tokio::spawn(forward(self.clone(), id.clone(), conn, gate, flow, rx));
        // The session may already have ended; then there is nothing to keep.
        if let Some(e) = lock(&self.state).sessions.get_mut(&id) {
            e.pump = Some(handle);
        }
        Ok(id)
    }

    /// Sends the user's input to the shell. At most [`MAX_WRITE`] bytes.
    pub async fn write(&self, session_id: &str, data: &[u8]) -> Result<(), TerminalError> {
        if data.len() > MAX_WRITE {
            return Err(TerminalError::TooLarge);
        }
        let io = self.io(session_id)?;
        if let Err(e) = io.write(data).await {
            self.finish(session_id, CloseReason::Error, None).await;
            return Err(TerminalError::Shell(e));
        }
        Ok(())
    }

    pub async fn resize(
        &self,
        session_id: &str,
        cols: u16,
        rows: u16,
    ) -> Result<(), TerminalError> {
        if !valid_size(cols, rows) {
            return Err(TerminalError::BadSize);
        }
        let io = self.io(session_id)?;
        io.resize(cols, rows).await.map_err(TerminalError::Shell)
    }

    /// The view wrote `bytes` of output (xterm's write callback), which frees
    /// that much of the [`MAX_UNACKED`] window.
    pub fn ack(&self, session_id: &str, bytes: u64) -> Result<(), TerminalError> {
        if bytes == 0 || bytes > MAX_ACK {
            return Err(TerminalError::TooLarge);
        }
        let flow = lock(&self.state)
            .sessions
            .get(session_id)
            .map(|e| e.flow.clone())
            .ok_or(TerminalError::NotFound)?;
        flow.ack(bytes);
        Ok(())
    }

    /// Closes one session at the user's request. Unknown ids are not an error.
    pub async fn close(&self, session_id: &str) {
        self.finish(session_id, CloseReason::ClosedByUser, None)
            .await;
    }

    /// The server's sessions, oldest first.
    pub fn list(&self, server_id: &str) -> Vec<TerminalInfo> {
        let st = lock(&self.state);
        let mut v: Vec<_> = st
            .sessions
            .iter()
            .filter(|(_, e)| e.server_id == server_id)
            .map(|(id, e)| (e.seq, id.clone(), e.opened_at.clone()))
            .collect();
        v.sort();
        v.into_iter()
            .map(|(_, session_id, opened_at)| TerminalInfo {
                session_id,
                opened_at,
            })
            .collect()
    }

    /// Closes every session of one server (disconnect, connection lost,
    /// server removed, credentials or endpoint changed).
    pub async fn close_server(&self, server_id: &str, reason: CloseReason) {
        self.close_matching(|e| e.server_id == server_id, reason)
            .await;
    }

    /// Closes the server's sessions that were opened under a different pinned
    /// host key than `current`. `None` (no pin) differs from every session.
    pub async fn close_pin_changed(&self, server_id: &str, current: Option<&str>) {
        self.close_matching(
            |e| e.server_id == server_id && Some(e.pin_sha256.as_str()) != current,
            CloseReason::IdentityChanged,
        )
        .await;
    }

    /// Closes every session (app exit).
    pub async fn close_all(&self, reason: CloseReason) {
        self.close_matching(|_| true, reason).await;
    }

    pub fn count(&self) -> usize {
        lock(&self.state).sessions.len()
    }

    fn io(&self, session_id: &str) -> Result<Arc<dyn ShellIo>, TerminalError> {
        lock(&self.state)
            .sessions
            .get(session_id)
            .map(|e| e.io.clone())
            .ok_or(TerminalError::NotFound)
    }

    async fn close_matching(&self, pick: impl Fn(&Entry) -> bool, reason: CloseReason) {
        let taken: Vec<Entry> = {
            let mut st = lock(&self.state);
            let ids: Vec<String> = st
                .sessions
                .iter()
                .filter(|(_, e)| pick(e))
                .map(|(id, _)| id.clone())
                .collect();
            ids.iter().filter_map(|id| st.sessions.remove(id)).collect()
        };
        for e in taken {
            end(e, reason, None).await;
        }
    }

    /// Ends one session if it is still registered.
    async fn finish(&self, session_id: &str, reason: CloseReason, code: Option<u32>) {
        let entry = lock(&self.state).sessions.remove(session_id);
        if let Some(e) = entry {
            end(e, reason, code).await;
        }
    }
}

/// Sends the final message, stops forwarding and closes the channel.
async fn end(mut e: Entry, reason: CloseReason, code: Option<u32>) {
    e.gate.close(reason, code);
    if let Some(p) = e.pump.take() {
        p.abort();
    }
    e.io.close().await;
}

/// Moves output from the shell's bounded queue to the sink. It waits while
/// the view has [`MAX_UNACKED`] bytes outstanding; the queue then fills and
/// the SSH reader waits, so nothing is dropped and memory stays bounded.
async fn forward(
    terms: Terminals,
    id: String,
    conn: Arc<dyn Connection>,
    gate: Arc<Gate>,
    flow: Arc<Flow>,
    mut rx: mpsc::Receiver<ShellEvent>,
) {
    let mut exit: Option<Option<u32>> = None;
    loop {
        match rx.recv().await {
            Some(ShellEvent::Output(bytes)) => {
                flow.wait_room().await;
                if !gate.data(&bytes) {
                    terms.finish(&id, CloseReason::Error, None).await;
                    return;
                }
                flow.sent(bytes.len());
            }
            Some(ShellEvent::Exit(code)) => exit = Some(code),
            Some(ShellEvent::Closed) | None => break,
        }
    }
    let (reason, code) = match exit {
        Some(code) => (CloseReason::Exited, code),
        None if conn.is_closed() => (CloseReason::Disconnected, None),
        None => (CloseReason::Exited, None),
    };
    terms.finish(&id, reason, code).await;
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding. Used only to carry raw bytes in JSON.
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(char::from(B64[(n >> 18) as usize & 63]));
        out.push(char::from(B64[(n >> 12) as usize & 63]));
        out.push(if c.len() > 1 {
            char::from(B64[(n >> 6) as usize & 63])
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            char::from(B64[n as usize & 63])
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
pub(crate) mod testkit {
    use super::*;
    use ossiframe_core::{CancelToken, CommandSpec, ExecResult, Executor};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[derive(Default)]
    pub struct FakeShell {
        pub written: Mutex<Vec<u8>>,
        pub sizes: Mutex<Vec<(u16, u16)>>,
        pub closes: AtomicUsize,
    }

    #[async_trait]
    impl ShellIo for FakeShell {
        async fn write(&self, data: &[u8]) -> Result<(), ExecError> {
            lock(&self.written).extend_from_slice(data);
            Ok(())
        }
        async fn resize(&self, c: u16, r: u16) -> Result<(), ExecError> {
            lock(&self.sizes).push((c, r));
            Ok(())
        }
        async fn close(&self) {
            self.closes.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// A connection whose shells are fakes. Each open hands out the shell and
    /// the sender for its output.
    #[derive(Default)]
    pub struct ShellConn {
        pub closed: AtomicBool,
        pub opened: Mutex<Vec<(Arc<FakeShell>, mpsc::Sender<ShellEvent>)>>,
    }

    #[async_trait]
    impl Executor for ShellConn {
        async fn run(&self, _: &CommandSpec, _: &CancelToken) -> Result<ExecResult, ExecError> {
            Err(ExecError::Channel("unused".into()))
        }
    }

    #[async_trait]
    impl Connection for ShellConn {
        fn is_closed(&self) -> bool {
            self.closed.load(Ordering::SeqCst)
        }
        async fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }
        async fn open_shell(&self, _: u16, _: u16) -> Result<OpenedShell, ExecError> {
            let shell = Arc::new(FakeShell::default());
            let (tx, rx) = mpsc::channel(4);
            lock(&self.opened).push((shell.clone(), tx));
            Ok((shell, rx))
        }
    }

    #[derive(Default)]
    pub struct Recorder {
        pub msgs: Mutex<Vec<TerminalMessage>>,
        pub gone: AtomicBool,
    }

    impl TerminalSink for Recorder {
        fn send(&self, msg: TerminalMessage) -> bool {
            if self.gone.load(Ordering::SeqCst) {
                return false;
            }
            lock(&self.msgs).push(msg);
            true
        }
    }

    impl Recorder {
        pub fn all(&self) -> Vec<TerminalMessage> {
            lock(&self.msgs).clone()
        }
        pub fn closed(&self) -> Vec<TerminalMessage> {
            self.all()
                .into_iter()
                .filter(|m| matches!(m, TerminalMessage::Closed { .. }))
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::*;
    use super::*;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    fn req(server: &str, pin: &str) -> OpenRequest {
        OpenRequest {
            server_id: server.into(),
            pin_sha256: pin.into(),
            user: "ubuntu".into(),
            operation_active: false,
            cols: 80,
            rows: 24,
        }
    }

    async fn open(t: &Terminals, c: &Arc<ShellConn>, server: &str) -> (String, Arc<Recorder>) {
        let rec = Arc::new(Recorder::default());
        let id = t
            .open(req(server, "SHA256:a"), c.clone(), rec.clone())
            .await
            .unwrap();
        (id, rec)
    }

    async fn until(mut f: impl FnMut() -> bool) {
        for _ in 0..200 {
            if f() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("condition not reached");
    }

    fn closed(reason: CloseReason, exit_code: Option<u32>) -> TerminalMessage {
        TerminalMessage::Closed { reason, exit_code }
    }

    #[tokio::test]
    async fn opened_comes_first_and_output_is_base64() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (_, rec) = open(&t, &c, "a").await;
        let tx = lock(&c.opened)[0].1.clone();
        tx.send(ShellEvent::Output(b"hi\xc3".to_vec()))
            .await
            .unwrap();
        until(|| rec.all().len() == 2).await;
        assert_eq!(
            rec.all()[0],
            TerminalMessage::Opened {
                user: "ubuntu".into(),
                operation_active: false
            }
        );
        assert_eq!(
            rec.all()[1],
            TerminalMessage::Data {
                data: "aGnD".into()
            }
        );
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe]), "//4=");
    }

    fn data_bytes(rec: &Recorder) -> usize {
        rec.all()
            .iter()
            .map(|m| match m {
                // base64 of whole 3-byte groups: 4 chars per 3 bytes.
                TerminalMessage::Data { data } => data.len() / 4 * 3,
                _ => 0,
            })
            .sum()
    }

    #[tokio::test]
    async fn output_waits_for_the_view_to_acknowledge() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (id, rec) = open(&t, &c, "a").await;
        let tx = lock(&c.opened)[0].1.clone();
        let chunk = vec![b'x'; 48 * 1024];
        // The producer keeps pushing; only the window may reach the view.
        let producer = tokio::spawn(async move {
            for _ in 0..12 {
                if tx.send(ShellEvent::Output(chunk.clone())).await.is_err() {
                    break;
                }
            }
        });
        until(|| data_bytes(&rec) as u64 >= MAX_UNACKED).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        let held = data_bytes(&rec) as u64;
        assert!(
            held < MAX_UNACKED + 48 * 1024,
            "sent {held} bytes unacknowledged"
        );
        assert!(
            !producer.is_finished(),
            "the shell queue applies backpressure"
        );

        // Acknowledging lets the rest through.
        while !producer.is_finished() || (data_bytes(&rec) as u64) < 12 * 48 * 1024 {
            t.ack(&id, MAX_UNACKED).unwrap();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(data_bytes(&rec), 12 * 48 * 1024);

        assert_eq!(t.ack(&id, 0), Err(TerminalError::TooLarge));
        assert_eq!(t.ack(&id, MAX_ACK + 1), Err(TerminalError::TooLarge));
        assert_eq!(t.ack("nope", 1), Err(TerminalError::NotFound));
    }

    #[tokio::test]
    async fn write_is_bounded_and_reaches_the_shell() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (id, _) = open(&t, &c, "a").await;
        t.write(&id, &vec![b'x'; MAX_WRITE]).await.unwrap();
        assert_eq!(
            t.write(&id, &vec![b'x'; MAX_WRITE + 1]).await,
            Err(TerminalError::TooLarge)
        );
        assert_eq!(t.write("nope", b"x").await, Err(TerminalError::NotFound));
        assert_eq!(lock(&lock(&c.opened)[0].0.written).len(), MAX_WRITE);
    }

    #[tokio::test]
    async fn resize_is_bounded() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (id, _) = open(&t, &c, "a").await;
        for (cols, rows) in [(0, 24), (80, 0), (501, 24), (80, 201), (u16::MAX, 1)] {
            assert_eq!(t.resize(&id, cols, rows).await, Err(TerminalError::BadSize));
        }
        t.resize(&id, 500, 200).await.unwrap();
        t.resize(&id, 1, 1).await.unwrap();
        assert_eq!(*lock(&lock(&c.opened)[0].0.sizes), vec![(500, 200), (1, 1)]);
        let mut bad = req("a", "p");
        bad.cols = 0;
        assert_eq!(
            t.open(bad, c.clone(), Arc::new(Recorder::default())).await,
            Err(TerminalError::BadSize)
        );
    }

    #[tokio::test]
    async fn limits_per_server_and_total() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        for _ in 0..MAX_PER_SERVER {
            open(&t, &c, "a").await;
        }
        let r = t
            .open(req("a", "p"), c.clone(), Arc::new(Recorder::default()))
            .await;
        assert_eq!(r, Err(TerminalError::ServerLimit));
        for _ in 0..MAX_TOTAL - MAX_PER_SERVER {
            let server = if t.list("b").len() < MAX_PER_SERVER {
                "b"
            } else {
                "c"
            };
            open(&t, &c, server).await;
        }
        let r = t
            .open(req("d", "p"), c.clone(), Arc::new(Recorder::default()))
            .await;
        assert_eq!(r, Err(TerminalError::TotalLimit));
        assert_eq!(t.count(), MAX_TOTAL);
        // A failed open frees nothing it did not take.
        let (id, _) = (t.list("a")[0].session_id.clone(), ());
        t.close(&id).await;
        open(&t, &c, "a").await;
    }

    #[tokio::test]
    async fn close_server_closes_only_that_server() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (_, a1) = open(&t, &c, "a").await;
        let (_, a2) = open(&t, &c, "a").await;
        let (_, b1) = open(&t, &c, "b").await;
        t.close_server("a", CloseReason::Disconnected).await;
        assert_eq!(a1.closed(), vec![closed(CloseReason::Disconnected, None)]);
        assert_eq!(a2.closed(), vec![closed(CloseReason::Disconnected, None)]);
        assert!(b1.closed().is_empty());
        assert!(t.list("a").is_empty());
        assert_eq!(t.list("b").len(), 1);
        let opened = lock(&c.opened);
        assert_eq!(opened[0].0.closes.load(Ordering::SeqCst), 1);
        assert_eq!(opened[1].0.closes.load(Ordering::SeqCst), 1);
        assert_eq!(opened[2].0.closes.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn identity_change_closes_only_mismatching_pins() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let rec_old = Arc::new(Recorder::default());
        t.open(req("a", "SHA256:old"), c.clone(), rec_old.clone())
            .await
            .unwrap();
        let rec_same = Arc::new(Recorder::default());
        t.open(req("a", "SHA256:new"), c.clone(), rec_same.clone())
            .await
            .unwrap();
        t.close_pin_changed("a", Some("SHA256:new")).await;
        assert_eq!(
            rec_old.closed(),
            vec![closed(CloseReason::IdentityChanged, None)]
        );
        assert!(rec_same.closed().is_empty());
        t.close_pin_changed("a", None).await;
        assert_eq!(
            rec_same.closed(),
            vec![closed(CloseReason::IdentityChanged, None)]
        );
    }

    #[tokio::test]
    async fn shell_exit_closes_with_the_code() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (_, rec) = open(&t, &c, "a").await;
        let tx = lock(&c.opened)[0].1.clone();
        tx.send(ShellEvent::Output(b"bye".to_vec())).await.unwrap();
        tx.send(ShellEvent::Exit(Some(2))).await.unwrap();
        tx.send(ShellEvent::Closed).await.unwrap();
        until(|| !rec.closed().is_empty()).await;
        assert_eq!(rec.closed(), vec![closed(CloseReason::Exited, Some(2))]);
        // Output before the exit was delivered, and the session is gone.
        assert!(matches!(rec.all()[1], TerminalMessage::Data { .. }));
        assert_eq!(t.count(), 0);
        assert_eq!(lock(&c.opened)[0].0.closes.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn queue_end_reports_disconnect_only_when_the_connection_closed() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (_, rec) = open(&t, &c, "a").await;
        lock(&c.opened).remove(0);
        until(|| !rec.closed().is_empty()).await;
        assert_eq!(rec.closed(), vec![closed(CloseReason::Exited, None)]);

        let (_, rec) = open(&t, &c, "a").await;
        c.closed.store(true, Ordering::SeqCst);
        lock(&c.opened).remove(0);
        until(|| !rec.closed().is_empty()).await;
        assert_eq!(rec.closed(), vec![closed(CloseReason::Disconnected, None)]);
    }

    #[tokio::test]
    async fn closed_is_sent_once_and_nothing_follows_it() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (id, rec) = open(&t, &c, "a").await;
        t.close(&id).await;
        t.close(&id).await;
        t.close_server("a", CloseReason::Disconnected).await;
        let tx = lock(&c.opened)[0].1.clone();
        let _ = tx.send(ShellEvent::Output(b"late".to_vec())).await;
        tokio::time::sleep(Duration::from_millis(30)).await;
        let all = rec.all();
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[1], closed(CloseReason::ClosedByUser, None));
        assert_eq!(lock(&c.opened)[0].0.closes.load(Ordering::SeqCst), 1);
        assert_eq!(t.write(&id, b"x").await, Err(TerminalError::NotFound));
    }

    #[tokio::test]
    async fn a_gone_sink_closes_the_session() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (_, rec) = open(&t, &c, "a").await;
        rec.gone.store(true, Ordering::SeqCst);
        let tx = lock(&c.opened)[0].1.clone();
        tx.send(ShellEvent::Output(b"x".to_vec())).await.unwrap();
        until(|| t.count() == 0).await;
        assert_eq!(lock(&c.opened)[0].0.closes.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn unsupported_connection_cannot_open_a_shell() {
        let t = Terminals::new();
        let c: Arc<dyn Connection> = Arc::new(crate::session::tests::FakeConn::default());
        let r = t
            .open(req("a", "p"), c, Arc::new(Recorder::default()))
            .await;
        assert!(matches!(r, Err(TerminalError::Shell(_))));
        assert_eq!(t.count(), 0);
        // The reservation was released.
        let ok = Arc::new(ShellConn::default());
        for _ in 0..MAX_PER_SERVER {
            open(&t, &ok, "a").await;
        }
    }

    #[tokio::test]
    async fn debug_output_shows_no_terminal_data() {
        let t = Terminals::new();
        let c = Arc::new(ShellConn::default());
        let (_, rec) = open(&t, &c, "a").await;
        let tx = lock(&c.opened)[0].1.clone();
        tx.send(ShellEvent::Output(b"hunter2".to_vec()))
            .await
            .unwrap();
        until(|| rec.all().len() == 2).await;
        let shown = format!(
            "{t:?} {:?} {:?}",
            rec.all(),
            ShellEvent::Output(b"hunter2".to_vec())
        );
        assert!(
            !shown.contains("hunter2") && !shown.contains(&base64(b"hunter2")),
            "{shown}"
        );
        assert!(shown.contains("Terminals"));
    }
}
