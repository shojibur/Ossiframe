//! SFTP channel (ADR-0009), compiled only with the `sftp` feature. An SFTP
//! subsystem channel on the existing connection: it reuses the authentication
//! and the pinned host key and opens no new connection. Requests are typed
//! SFTP packets from `russh-sftp`, never shell commands.
//!
//! No russh or russh-sftp type appears in this module's public API. Nothing
//! here logs, stores or formats file data, and no error contains it. Every
//! loop that collects data is bounded by its caller's limit.
use crate::exec::SshExecutor;
use ossiframe_core::ExecError;
use russh::ChannelMsg;
use russh_sftp::client::RawSftpSession;
use russh_sftp::client::error::Error as RawError;
use russh_sftp::extensions::POSIX_RENAME;
use russh_sftp::protocol::{FileAttributes, OpenFlags, SftpHandle, StatusCode};
use std::fmt;
use std::time::Duration;
/// Limit for the subsystem request and the SFTP version exchange.
const OPEN_TIMEOUT: Duration = Duration::from_secs(15);
/// Limit for each SFTP request.
pub const REQUEST_TIMEOUT_SECS: u64 = 30;
/// Longest server message kept in an error.
const MAX_MESSAGE: usize = 200;
/// Why an SFTP request failed. Messages never contain file data.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SftpError {
    #[error("no such file or directory")]
    NotFound,
    #[error("permission denied")]
    PermissionDenied,
    /// The server's generic failure, with its (capped) message.
    #[error("the server refused the request: {0}")]
    Failure(String),
    #[error("the server does not support this request")]
    Unsupported,
    #[error("the request timed out")]
    Timeout,
    #[error("connection lost")]
    ConnectionLost,
    #[error("SFTP protocol error: {0}")]
    Protocol(String),
}
fn cap(s: &str) -> String {
    s.chars().take(MAX_MESSAGE).collect()
}
fn map(e: RawError) -> SftpError {
    match e {
        RawError::Status(s) => match s.status_code {
            StatusCode::NoSuchFile => SftpError::NotFound,
            StatusCode::PermissionDenied => SftpError::PermissionDenied,
            StatusCode::OpUnsupported => SftpError::Unsupported,
            StatusCode::NoConnection | StatusCode::ConnectionLost => SftpError::ConnectionLost,
            StatusCode::Eof => SftpError::Protocol("unexpected end of data".into()),
            StatusCode::Ok => SftpError::Protocol("unexpected status".into()),
            StatusCode::Failure | StatusCode::BadMessage => {
                SftpError::Failure(cap(&s.error_message))
            }
        },
        RawError::Timeout => SftpError::Timeout,
        // The stream to the channel broke, or the session was closed.
        RawError::IO(_) | RawError::UnexpectedBehavior(_) => SftpError::ConnectionLost,
        RawError::Limited(m) => SftpError::Protocol(cap(&m)),
        RawError::UnexpectedPacket => SftpError::Protocol("unexpected packet".into()),
    }
}
fn is_eof(e: &RawError) -> bool {
    matches!(e, RawError::Status(s) if s.status_code == StatusCode::Eof)
}
/// Kind of a remote entry, from the file type bits of its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
    /// FIFO, socket, device, or no type reported.
    Other,
}
/// Attributes of a remote entry, as reported by the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteAttrs {
    pub kind: EntryKind,
    pub size: Option<u64>,
    /// Seconds since the Unix epoch.
    pub mtime: Option<u32>,
    /// Permission bits (`mode & 0o7777`).
    pub permissions: Option<u32>,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
}
impl From<&FileAttributes> for RemoteAttrs {
    fn from(a: &FileAttributes) -> Self {
        let kind = match a.permissions.map(|m| m & 0o170_000) {
            Some(0o040_000) => EntryKind::Dir,
            Some(0o100_000) => EntryKind::File,
            Some(0o120_000) => EntryKind::Symlink,
            _ => EntryKind::Other,
        };
        Self {
            kind,
            size: a.size,
            mtime: a.mtime,
            permissions: a.permissions.map(|m| m & 0o7777),
            uid: a.uid,
            gid: a.gid,
        }
    }
}
/// One directory entry. The name is raw bytes: the server need not use UTF-8.
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteEntry {
    pub name: Vec<u8>,
    pub attrs: RemoteAttrs,
}
impl fmt::Debug for RemoteEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteEntry")
            .field("name_len", &self.name.len())
            .field("attrs", &self.attrs)
            .finish()
    }
}
/// An open remote file or directory handle. Opaque bytes chosen by the
/// server; [`RemoteHandle::from_bytes`] exists for fakes in tests.
pub struct RemoteHandle(SftpHandle);
impl RemoteHandle {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(SftpHandle::from(bytes))
    }
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}
impl fmt::Debug for RemoteHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RemoteHandle")
    }
}
/// An SFTP session on one connection.
pub struct SftpClient {
    raw: RawSftpSession,
    posix_rename: bool,
}
impl fmt::Debug for SftpClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SftpClient")
            .field("posix_rename", &self.posix_rename)
            .finish_non_exhaustive()
    }
}
impl SshExecutor {
    /// Opens an SFTP subsystem channel on the existing connection.
    pub async fn open_sftp(&self) -> Result<SftpClient, ExecError> {
        if self.is_closed() {
            return Err(ExecError::ConnectionLost);
        }
        let channel_err = |e: russh::Error| {
            if self.is_closed() {
                ExecError::ConnectionLost
            } else {
                // russh error text does not contain channel data.
                ExecError::Channel(cap(&e.to_string()))
            }
        };
        let mut ch = self
            .handle()
            .channel_open_session()
            .await
            .map_err(channel_err)?;
        let setup = async {
            ch.request_subsystem(true, "sftp").await?;
            loop {
                match ch.wait().await {
                    Some(ChannelMsg::Success) => return Ok(Ok(())),
                    Some(ChannelMsg::Failure) => return Ok(Err("refused")),
                    Some(ChannelMsg::Close) | None => return Ok(Err("closed")),
                    Some(_) => {}
                }
            }
        };
        match tokio::time::timeout(OPEN_TIMEOUT, setup).await {
            Ok(Ok(Ok(()))) => {}
            Ok(Ok(Err(why))) => {
                let _ = ch.close().await;
                return Err(ExecError::Channel(format!(
                    "the server did not start SFTP ({why})"
                )));
            }
            Ok(Err(e)) => {
                let _ = ch.close().await;
                return Err(channel_err(e));
            }
            Err(_) => {
                let _ = ch.close().await;
                return Err(ExecError::Timeout);
            }
        }
        let raw = RawSftpSession::new(ch.into_stream());
        raw.set_timeout(REQUEST_TIMEOUT_SECS);
        let version = match tokio::time::timeout(OPEN_TIMEOUT, raw.init()).await {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => {
                let _ = raw.close_session();
                return Err(ExecError::Channel(format!(
                    "SFTP did not start: {}",
                    map(e)
                )));
            }
            Err(_) => {
                let _ = raw.close_session();
                return Err(ExecError::Timeout);
            }
        };
        let posix_rename = version
            .extensions
            .get(POSIX_RENAME)
            .is_some_and(|v| v == "1");
        Ok(SftpClient { raw, posix_rename })
    }
}
impl SftpClient {
    /// True when the server supports `posix-rename@openssh.com` (atomic replace).
    pub fn supports_posix_rename(&self) -> bool {
        self.posix_rename
    }
    /// The absolute, resolved form of `path`.
    pub async fn realpath(&self, path: &str) -> Result<Vec<u8>, SftpError> {
        let name = self.raw.realpath(path).await.map_err(map)?;
        name.files
            .into_iter()
            .next()
            .map(|f| f.filename.into_bytes())
            .ok_or_else(|| SftpError::Protocol("empty realpath reply".into()))
    }
    /// Attributes, following symlinks.
    pub async fn stat(&self, path: &str) -> Result<RemoteAttrs, SftpError> {
        let a = self.raw.stat(path).await.map_err(map)?;
        Ok(RemoteAttrs::from(&a.attrs))
    }
    /// Attributes of the entry itself (a symlink is not followed).
    pub async fn lstat(&self, path: &str) -> Result<RemoteAttrs, SftpError> {
        let a = self.raw.lstat(path).await.map_err(map)?;
        Ok(RemoteAttrs::from(&a.attrs))
    }
    pub async fn readlink(&self, path: &str) -> Result<Vec<u8>, SftpError> {
        let name = self.raw.readlink(path).await.map_err(map)?;
        name.files
            .into_iter()
            .next()
            .map(|f| f.filename.into_bytes())
            .ok_or_else(|| SftpError::Protocol("empty readlink reply".into()))
    }
    pub async fn open_dir(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        let h = self.raw.opendir(path).await.map_err(map)?;
        Ok(RemoteHandle(h.handle))
    }
    /// The next batch of entries, without `.` and `..`, or `None` at the end.
    /// The caller stops calling at its own limit.
    pub async fn read_dir(&self, h: &RemoteHandle) -> Result<Option<Vec<RemoteEntry>>, SftpError> {
        match self.raw.readdir(h.0.clone()).await {
            Ok(name) => Ok(Some(
                name.files
                    .into_iter()
                    .filter(|f| f.filename.as_bytes() != b"." && f.filename.as_bytes() != b"..")
                    .map(|f| RemoteEntry {
                        attrs: RemoteAttrs::from(&f.attrs),
                        name: f.filename.into_bytes(),
                    })
                    .collect(),
            )),
            Err(e) if is_eof(&e) => Ok(None),
            Err(e) => Err(map(e)),
        }
    }
    pub async fn open_read(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        let h = self
            .raw
            .open(path, OpenFlags::READ, FileAttributes::empty())
            .await
            .map_err(map)?;
        Ok(RemoteHandle(h.handle))
    }
    /// Creates a new file for writing. Fails if any entry already exists at
    /// `path` (O_EXCL), so it never truncates or follows an existing entry.
    pub async fn create_exclusive(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        let h = self
            .raw
            .open(
                path,
                OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE,
                FileAttributes::empty(),
            )
            .await
            .map_err(map)?;
        Ok(RemoteHandle(h.handle))
    }
    /// Reads at most `len` bytes at `offset`, or `None` at the end of the file.
    pub async fn read(
        &self,
        h: &RemoteHandle,
        offset: u64,
        len: u32,
    ) -> Result<Option<Vec<u8>>, SftpError> {
        match self.raw.read(h.0.clone(), offset, len).await {
            Ok(d) => Ok(Some(d.data)),
            Err(e) if is_eof(&e) => Ok(None),
            Err(e) => Err(map(e)),
        }
    }
    pub async fn write(
        &self,
        h: &RemoteHandle,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<(), SftpError> {
        self.raw
            .write(h.0.clone(), offset, data)
            .await
            .map(|_| ())
            .map_err(map)
    }
    pub async fn close(&self, h: RemoteHandle) -> Result<(), SftpError> {
        self.raw.close(h.0).await.map(|_| ()).map_err(map)
    }
    pub async fn mkdir(&self, path: &str) -> Result<(), SftpError> {
        self.raw
            .mkdir(path, FileAttributes::empty())
            .await
            .map(|_| ())
            .map_err(map)
    }
    /// SFTP rename. OpenSSH refuses it when the target exists.
    pub async fn rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        self.raw.rename(from, to).await.map(|_| ()).map_err(map)
    }
    /// Atomic replace (`posix-rename@openssh.com`). Callers check
    /// [`Self::supports_posix_rename`] first.
    pub async fn posix_rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        if !self.posix_rename {
            return Err(SftpError::Unsupported);
        }
        self.raw
            .posix_rename(from, to)
            .await
            .map(|_| ())
            .map_err(map)
    }
    pub async fn remove_file(&self, path: &str) -> Result<(), SftpError> {
        self.raw.remove(path).await.map(|_| ()).map_err(map)
    }
    pub async fn remove_dir(&self, path: &str) -> Result<(), SftpError> {
        self.raw.rmdir(path).await.map(|_| ()).map_err(map)
    }
    /// Ends the session and closes the channel stream.
    pub fn close_session(&self) {
        let _ = self.raw.close_session();
    }
}
impl Drop for SftpClient {
    fn drop(&mut self) {
        let _ = self.raw.close_session();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use russh_sftp::protocol::Status;
    fn status(code: StatusCode, msg: &str) -> RawError {
        RawError::Status(Status {
            id: 1,
            status_code: code,
            error_message: msg.into(),
            language_tag: String::new(),
        })
    }
    #[test]
    fn errors_map_to_typed_values_with_capped_messages() {
        assert_eq!(
            map(status(StatusCode::NoSuchFile, "x")),
            SftpError::NotFound
        );
        assert_eq!(
            map(status(StatusCode::PermissionDenied, "x")),
            SftpError::PermissionDenied
        );
        assert_eq!(
            map(status(StatusCode::OpUnsupported, "x")),
            SftpError::Unsupported
        );
        assert_eq!(
            map(status(StatusCode::ConnectionLost, "x")),
            SftpError::ConnectionLost
        );
        assert_eq!(
            map(RawError::IO("broken".into())),
            SftpError::ConnectionLost
        );
        assert_eq!(map(RawError::Timeout), SftpError::Timeout);
        let long = "m".repeat(5_000);
        match map(status(StatusCode::Failure, &long)) {
            SftpError::Failure(m) => assert_eq!(m.chars().count(), MAX_MESSAGE),
            other => panic!("{other:?}"),
        }
        assert!(is_eof(&status(StatusCode::Eof, "")));
    }
    #[test]
    fn kinds_come_from_the_mode_type_bits() {
        let attrs = |m: Option<u32>| FileAttributes {
            permissions: m,
            ..FileAttributes::empty()
        };
        assert_eq!(
            RemoteAttrs::from(&attrs(Some(0o040_755))).kind,
            EntryKind::Dir
        );
        assert_eq!(
            RemoteAttrs::from(&attrs(Some(0o100_644))).kind,
            EntryKind::File
        );
        assert_eq!(
            RemoteAttrs::from(&attrs(Some(0o120_777))).kind,
            EntryKind::Symlink
        );
        assert_eq!(
            RemoteAttrs::from(&attrs(Some(0o010_644))).kind,
            EntryKind::Other
        );
        assert_eq!(
            RemoteAttrs::from(&attrs(Some(0o020_644))).kind,
            EntryKind::Other
        );
        assert_eq!(RemoteAttrs::from(&attrs(None)).kind, EntryKind::Other);
        assert_eq!(
            RemoteAttrs::from(&attrs(Some(0o104_755))).permissions,
            Some(0o4755)
        );
    }
}
