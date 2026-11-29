//! SSH transport for Ossiframe, built on russh.
//!
//! No russh type appears in this crate's public API. The host key is checked
//! during the handshake, before any credential is sent.

mod connect;
mod exec;
#[cfg(feature = "forward")]
mod forward;
#[cfg(feature = "sftp")]
mod sftp;
#[cfg(feature = "terminal")]
mod shell;

pub use connect::{AuthMethod, ConnectError, ConnectOptions, ConnectTarget, connect};
pub use exec::SshExecutor;
#[cfg(feature = "forward")]
pub use forward::{FORWARD_OPEN_TIMEOUT, ForwardStream};
#[cfg(feature = "sftp")]
pub use sftp::{
    EntryKind, REQUEST_TIMEOUT_SECS, RemoteAttrs, RemoteEntry, RemoteHandle, SftpClient, SftpError,
};
#[cfg(feature = "terminal")]
pub use shell::{MAX_OUTPUT_CHUNK, OUTPUT_QUEUE, ShellEvent, ShellSession};
