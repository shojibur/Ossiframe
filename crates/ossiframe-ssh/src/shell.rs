//! Interactive shell channel (ADR-0008), compiled only with the `terminal`
//! feature. A PTY channel on the existing connection: it reuses the
//! authentication and the pinned host key and opens no new connection.
//!
//! Nothing here logs, stores or formats terminal data. `Debug` output shows
//! lengths only.
use crate::exec::SshExecutor;
use ossiframe_core::ExecError;
use russh::client::Msg;
use russh::{ChannelMsg, ChannelReadHalf, ChannelWriteHalf};
use std::fmt;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;
use tokio::sync::mpsc;

/// Largest output event. Smaller messages from the server are joined up to
/// this size when they are already waiting.
pub const MAX_OUTPUT_CHUNK: usize = 16 * 1024;
/// Events the output queue holds. When it is full the reader waits, which
/// stops reading the channel and so applies SSH flow control to the server.
pub const OUTPUT_QUEUE: usize = 64;
/// Limit for the PTY and shell requests to be accepted.
const OPEN_TIMEOUT: Duration = Duration::from_secs(15);
const TERM: &str = "xterm-256color";

/// What the shell produced. No `Debug` of the payload.
#[derive(PartialEq, Eq)]
pub enum ShellEvent {
    /// Raw bytes. They may end in the middle of a UTF-8 sequence.
    Output(Vec<u8>),
    /// The server reported that the shell ended. `None` when it ended on a
    /// signal. Not sent when the channel closed without a report.
    Exit(Option<u32>),
    /// The channel is closed. Always the last event.
    Closed,
}

impl fmt::Debug for ShellEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShellEvent::Output(b) => write!(f, "Output({} bytes)", b.len()),
            ShellEvent::Exit(c) => write!(f, "Exit({c:?})"),
            ShellEvent::Closed => write!(f, "Closed"),
        }
    }
}

/// A PTY shell channel. Input goes through `write` and `resize`; output
/// comes from the receiver returned by `take_output`.
pub struct ShellSession {
    writer: ChannelWriteHalf<Msg>,
    output: Option<mpsc::Receiver<ShellEvent>>,
}

impl fmt::Debug for ShellSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShellSession").finish_non_exhaustive()
    }
}

fn err(e: russh::Error, closed: bool) -> ExecError {
    if closed {
        ExecError::ConnectionLost
    } else {
        // russh error text does not contain channel data.
        ExecError::Channel(e.to_string().chars().take(200).collect())
    }
}

impl SshExecutor {
    /// Opens a shell with a PTY on the existing connection. Callers validate
    /// the size (columns 1 to 500, rows 1 to 200).
    pub async fn open_shell(&self, cols: u16, rows: u16) -> Result<ShellSession, ExecError> {
        if self.is_closed() {
            return Err(ExecError::ConnectionLost);
        }
        let closed = || self.is_closed();
        let mut ch = self
            .handle()
            .channel_open_session()
            .await
            .map_err(|e| err(e, closed()))?;
        let setup = async {
            ch.request_pty(true, TERM, cols.into(), rows.into(), 0, 0, &[])
                .await?;
            ch.request_shell(true).await?;
            // One reply per request, in order. Output that arrives before the
            // second reply is kept, not dropped.
            let mut early = Vec::new();
            let mut replies = 0;
            while replies < 2 {
                match ch.wait().await {
                    Some(ChannelMsg::Success) => replies += 1,
                    Some(ChannelMsg::Failure) => return Ok(Err("refused")),
                    Some(ChannelMsg::Data { data }) => early.extend_from_slice(&data),
                    Some(ChannelMsg::Close) | None => return Ok(Err("closed")),
                    Some(_) => {}
                }
            }
            Ok::<_, russh::Error>(Ok(early))
        };
        let early = match tokio::time::timeout(OPEN_TIMEOUT, setup).await {
            Ok(Ok(Ok(early))) => early,
            Ok(Ok(Err(why))) => {
                let _ = ch.close().await;
                return Err(ExecError::Channel(format!(
                    "the server did not start a shell ({why})"
                )));
            }
            Ok(Err(e)) => {
                let _ = ch.close().await;
                return Err(err(e, closed()));
            }
            Err(_) => {
                let _ = ch.close().await;
                return Err(ExecError::Timeout);
            }
        };
        let (reader, writer) = ch.split();
        let (tx, rx) = mpsc::channel(OUTPUT_QUEUE);
        tokio::spawn(pump(reader, tx, early));
        Ok(ShellSession {
            writer,
            output: Some(rx),
        })
    }
}

impl ShellSession {
    /// The output queue. Returns `None` after the first call.
    pub fn take_output(&mut self) -> Option<mpsc::Receiver<ShellEvent>> {
        self.output.take()
    }

    /// Sends keystrokes or pasted text to the shell. Callers bound the size.
    pub async fn write(&self, data: &[u8]) -> Result<(), ExecError> {
        self.writer
            .data(data)
            .await
            .map_err(|e| ExecError::Channel(e.to_string().chars().take(200).collect()))
    }

    /// Tells the server the window changed. Callers validate the size.
    pub async fn resize(&self, cols: u16, rows: u16) -> Result<(), ExecError> {
        self.writer
            .window_change(cols.into(), rows.into(), 0, 0)
            .await
            .map_err(|e| ExecError::Channel(e.to_string().chars().take(200).collect()))
    }

    /// Ends input and closes the channel. Best effort and bounded; it does
    /// not prove the remote shell stopped.
    pub async fn close(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            let _ = self.writer.eof().await;
            let _ = self.writer.close().await;
        })
        .await;
    }
}

/// Polls once without waiting.
fn now(rx: &mut ChannelReadHalf) -> Poll<Option<ChannelMsg>> {
    let mut cx = Context::from_waker(Waker::noop());
    let fut = rx.wait();
    pin!(fut).as_mut().poll(&mut cx)
}

struct State {
    buf: Vec<u8>,
    /// `Some(None)`: ended on a signal.
    exit: Option<Option<u32>>,
    ended: bool,
}

impl State {
    fn absorb(&mut self, msg: Option<ChannelMsg>) {
        match msg {
            Some(ChannelMsg::Data { data }) => self.buf.extend_from_slice(&data),
            Some(ChannelMsg::ExitStatus { exit_status }) => self.exit = Some(Some(exit_status)),
            Some(ChannelMsg::ExitSignal { .. }) => self.exit = Some(None),
            Some(ChannelMsg::Close) | None => self.ended = true,
            // Stderr is merged into the PTY. Everything else is not output.
            Some(_) => {}
        }
    }
}

/// Reads the channel into the bounded queue. Awaiting a full queue stops
/// reading the channel, so nothing is dropped and memory stays bounded to
/// the queue plus one read.
async fn pump(mut rx: ChannelReadHalf, tx: mpsc::Sender<ShellEvent>, early: Vec<u8>) {
    let mut st = State {
        buf: early,
        exit: None,
        ended: false,
    };
    loop {
        if st.buf.is_empty() && !st.ended {
            let msg = rx.wait().await;
            st.absorb(msg);
        }
        // Join what is already waiting, up to one chunk.
        while !st.ended && st.buf.len() < MAX_OUTPUT_CHUNK {
            match now(&mut rx) {
                Poll::Ready(msg) => st.absorb(msg),
                Poll::Pending => break,
            }
        }
        while !st.buf.is_empty() {
            let n = st.buf.len().min(MAX_OUTPUT_CHUNK);
            let chunk: Vec<u8> = st.buf.drain(..n).collect();
            if tx.send(ShellEvent::Output(chunk)).await.is_err() {
                return;
            }
        }
        if st.ended {
            if let Some(code) = st.exit {
                let _ = tx.send(ShellEvent::Exit(code)).await;
            }
            let _ = tx.send(ShellEvent::Closed).await;
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_shows_no_data() {
        let e = ShellEvent::Output(b"secret-token".to_vec());
        assert_eq!(format!("{e:?}"), "Output(12 bytes)");
    }

    #[test]
    fn absorb_collects_data_exit_and_close() {
        let mut s = State {
            buf: Vec::new(),
            exit: None,
            ended: false,
        };
        s.absorb(Some(ChannelMsg::Data {
            data: b"ab".as_slice().into(),
        }));
        s.absorb(Some(ChannelMsg::ExitStatus { exit_status: 3 }));
        assert_eq!(
            (s.buf.as_slice(), s.exit, s.ended),
            (&b"ab"[..], Some(Some(3)), false)
        );
        s.absorb(None);
        assert!(s.ended);
    }
}
