//! Local port forwarding channels (ADR-0010), compiled only with the
//! `forward` feature. A `direct-tcpip` channel on the existing connection:
//! it reuses the authentication and the pinned host key, opens no new
//! connection and runs no remote command.
//!
//! No russh type appears in this module's public API. Nothing here logs,
//! stores or inspects forwarded data.
use crate::exec::SshExecutor;
use ossiframe_core::ExecError;
use russh::ChannelStream;
use russh::client::Msg;
use std::fmt;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
/// Limit for the server to accept or refuse a channel open.
pub const FORWARD_OPEN_TIMEOUT: Duration = Duration::from_secs(15);
/// Originator address reported to the server: the loopback listener.
const ORIGINATOR: &str = "127.0.0.1";
/// A forwarded byte stream. `shutdown` sends SSH EOF and keeps the read
/// side open (half-close).
pub struct ForwardStream(Pin<Box<ChannelStream<Msg>>>);
impl fmt::Debug for ForwardStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ForwardStream")
    }
}
impl AsyncRead for ForwardStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        self.0.as_mut().poll_read(cx, buf)
    }
}
impl AsyncWrite for ForwardStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.0.as_mut().poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.0.as_mut().poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.0.as_mut().poll_shutdown(cx)
    }
}
fn refusal(f: &russh::ChannelOpenFailure) -> String {
    use russh::ChannelOpenFailure as F;
    match f {
        F::AdministrativelyProhibited => {
            "the server does not allow port forwarding (administratively prohibited)".into()
        }
        F::ConnectFailed => "the server could not connect to the destination".into(),
        F::UnknownChannelType => "the server does not support port forwarding".into(),
        F::ResourceShortage => "the server is out of resources for forwarding".into(),
        F::Other { code, reason } => {
            let reason: String = reason
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect();
            format!("the server refused forwarding (code {code}): {reason}")
        }
    }
}
impl SshExecutor {
    /// Opens a `direct-tcpip` channel to `host:port` as seen from the server.
    /// Callers validate `host` and `port`. `originator_port` is the local
    /// client's port, reported to the server.
    pub async fn open_forward(
        &self,
        host: &str,
        port: u16,
        originator_port: u16,
    ) -> Result<ForwardStream, ExecError> {
        if self.is_closed() {
            return Err(ExecError::ConnectionLost);
        }
        let open = self.handle().channel_open_direct_tcpip(
            host,
            u32::from(port),
            ORIGINATOR,
            u32::from(originator_port),
        );
        match tokio::time::timeout(FORWARD_OPEN_TIMEOUT, open).await {
            Ok(Ok(ch)) => Ok(ForwardStream(Box::pin(ch.into_stream()))),
            Ok(Err(russh::Error::ChannelOpenFailure(f))) => Err(ExecError::Channel(refusal(&f))),
            Ok(Err(_)) if self.is_closed() => Err(ExecError::ConnectionLost),
            // russh error text does not contain channel data.
            Ok(Err(e)) => Err(ExecError::Channel(
                e.to_string().chars().take(200).collect(),
            )),
            Err(_) => Err(ExecError::Timeout),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refusals_are_readable_and_bounded() {
        use russh::ChannelOpenFailure as F;
        assert!(refusal(&F::AdministrativelyProhibited).contains("does not allow"));
        let long = F::Other {
            code: 9,
            reason: format!("\u{1b}[2J{}", "x".repeat(5_000)),
        };
        let m = refusal(&long);
        assert!(!m.contains('\u{1b}'));
        assert!(m.len() < 300, "{}", m.len());
    }
}
