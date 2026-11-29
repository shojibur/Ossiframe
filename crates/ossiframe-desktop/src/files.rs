//! SFTP file sessions (ADR-0009), compiled only with the `files` feature.
//!
//! A session is an SFTP channel on a server's existing connection, driven
//! only by the user's actions on the Files page through the commands of the
//! `ssh-filesystem` module. Sessions do not use `with_connection` or the
//! per-server guard. File writes take a claim in the shared
//! [`ServerActivity`] registry instead, so they and managed operations
//! exclude each other.
//!
//! Every session starts read-only and is tied to one connection object: a
//! new connection gets a new, read-only session. File contents, previews and
//! transfer data are never logged, stored or put in an error message.
//!
//! The `~/.ssh` protection is best-effort and not race-proof: the server can
//! change between the check and the request.
use crate::activity::{ActivityGuard, ServerActivity};
use crate::session::Connection;
use crate::store::Store;
use async_trait::async_trait;
use ossiframe_core::ExecError;
pub use ossiframe_ssh::SftpError;
use ossiframe_ssh::{EntryKind, RemoteAttrs, RemoteEntry, RemoteHandle, SftpClient};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
/// Entries collected per listing. Collection stops here.
pub const MAX_ENTRIES: usize = 10_000;
/// Bytes read for a preview.
pub const PREVIEW_BYTES: usize = 256 * 1024;
/// A NUL byte in this prefix marks a file as binary.
pub const BINARY_SNIFF: usize = 8 * 1024;
/// Bytes per SFTP read or write request.
pub const CHUNK: u32 = 32 * 1024;
pub const MAX_TRANSFERS_PER_SERVER: usize = 2;
pub const MAX_TRANSFERS_TOTAL: usize = 4;
/// Finished transfers kept for the transfers list.
pub const MAX_HISTORY: usize = 50;
pub const MAX_PATH_BYTES: usize = 4096;
pub const MAX_NAME_BYTES: usize = 255;
/// Upload selections kept between picking a file and starting the upload.
pub const MAX_PENDING_UPLOADS: usize = 8;
pub const UPLOAD_SELECTION_TTL: Duration = Duration::from_secs(600);
/// Smallest gap between two progress events of one transfer.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
/// Longest original name kept in a temporary file name.
const TEMP_NAME_PREFIX: usize = 200;
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
// ---- SFTP client seam ----------------------------------------------------------------
/// The SFTP requests the file manager uses. Implemented for the SSH SFTP
/// client; tests use fakes.
#[async_trait]
pub trait SftpIo: Send + Sync {
    fn supports_posix_rename(&self) -> bool;
    async fn realpath(&self, path: &str) -> Result<Vec<u8>, SftpError>;
    async fn stat(&self, path: &str) -> Result<RemoteAttrs, SftpError>;
    async fn lstat(&self, path: &str) -> Result<RemoteAttrs, SftpError>;
    async fn readlink(&self, path: &str) -> Result<Vec<u8>, SftpError>;
    async fn open_dir(&self, path: &str) -> Result<RemoteHandle, SftpError>;
    async fn read_dir(&self, h: &RemoteHandle) -> Result<Option<Vec<RemoteEntry>>, SftpError>;
    async fn open_read(&self, path: &str) -> Result<RemoteHandle, SftpError>;
    async fn create_exclusive(&self, path: &str) -> Result<RemoteHandle, SftpError>;
    async fn read(
        &self,
        h: &RemoteHandle,
        offset: u64,
        len: u32,
    ) -> Result<Option<Vec<u8>>, SftpError>;
    async fn write(&self, h: &RemoteHandle, offset: u64, data: Vec<u8>) -> Result<(), SftpError>;
    async fn close(&self, h: RemoteHandle) -> Result<(), SftpError>;
    async fn mkdir(&self, path: &str) -> Result<(), SftpError>;
    async fn rename(&self, from: &str, to: &str) -> Result<(), SftpError>;
    async fn posix_rename(&self, from: &str, to: &str) -> Result<(), SftpError>;
    async fn remove_file(&self, path: &str) -> Result<(), SftpError>;
    async fn remove_dir(&self, path: &str) -> Result<(), SftpError>;
    fn close_session(&self);
}
#[async_trait]
impl SftpIo for SftpClient {
    fn supports_posix_rename(&self) -> bool {
        SftpClient::supports_posix_rename(self)
    }
    async fn realpath(&self, path: &str) -> Result<Vec<u8>, SftpError> {
        SftpClient::realpath(self, path).await
    }
    async fn stat(&self, path: &str) -> Result<RemoteAttrs, SftpError> {
        SftpClient::stat(self, path).await
    }
    async fn lstat(&self, path: &str) -> Result<RemoteAttrs, SftpError> {
        SftpClient::lstat(self, path).await
    }
    async fn readlink(&self, path: &str) -> Result<Vec<u8>, SftpError> {
        SftpClient::readlink(self, path).await
    }
    async fn open_dir(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        SftpClient::open_dir(self, path).await
    }
    async fn read_dir(&self, h: &RemoteHandle) -> Result<Option<Vec<RemoteEntry>>, SftpError> {
        SftpClient::read_dir(self, h).await
    }
    async fn open_read(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        SftpClient::open_read(self, path).await
    }
    async fn create_exclusive(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        SftpClient::create_exclusive(self, path).await
    }
    async fn read(
        &self,
        h: &RemoteHandle,
        offset: u64,
        len: u32,
    ) -> Result<Option<Vec<u8>>, SftpError> {
        SftpClient::read(self, h, offset, len).await
    }
    async fn write(&self, h: &RemoteHandle, offset: u64, data: Vec<u8>) -> Result<(), SftpError> {
        SftpClient::write(self, h, offset, data).await
    }
    async fn close(&self, h: RemoteHandle) -> Result<(), SftpError> {
        SftpClient::close(self, h).await
    }
    async fn mkdir(&self, path: &str) -> Result<(), SftpError> {
        SftpClient::mkdir(self, path).await
    }
    async fn rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        SftpClient::rename(self, from, to).await
    }
    async fn posix_rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        SftpClient::posix_rename(self, from, to).await
    }
    async fn remove_file(&self, path: &str) -> Result<(), SftpError> {
        SftpClient::remove_file(self, path).await
    }
    async fn remove_dir(&self, path: &str) -> Result<(), SftpError> {
        SftpClient::remove_dir(self, path).await
    }
    fn close_session(&self) {
        SftpClient::close_session(self);
    }
}
// ---- errors ----------------------------------------------------------------------------
/// Why a file request was refused or failed. Never contains file data.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FilesError {
    #[error("{field}: {message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    #[error("the file session is read-only")]
    ReadOnly,
    #[error("this app was built without file changes")]
    WriteNotBuilt,
    #[error(
        "an Ossiframe operation is running or unresolved on this server, or file changes are in progress"
    )]
    Busy,
    #[error("the SSH access directory (~/.ssh) and the folders that contain it are protected")]
    Protected,
    #[error("an entry with this name already exists")]
    Exists,
    #[error("the directory is not empty")]
    NotEmpty,
    #[error("only regular files can be previewed or transferred")]
    NotRegularFile,
    #[error("no such file or directory")]
    NotFound,
    #[error("permission denied for the SSH user")]
    PermissionDenied,
    #[error("the server does not support this request")]
    Unsupported,
    #[error("{0}")]
    Limit(String),
    #[error(
        "result unknown: the connection dropped before the server replied; reconnect and refresh to check"
    )]
    ResultUnknown,
    #[error("the typed name does not match")]
    ConfirmationMismatch,
    #[error("the path is not valid UTF-8")]
    NotUtf8,
    #[error("the upload selection was not found or has expired")]
    UnknownUpload,
    #[error("transfer not found")]
    UnknownTransfer,
    #[error("{0}")]
    Sftp(SftpError),
    #[error("{0}")]
    Open(ExecError),
    #[error("local file: {0}")]
    Local(String),
}
/// A read request failed.
fn read_err(e: SftpError) -> FilesError {
    match e {
        SftpError::NotFound => FilesError::NotFound,
        SftpError::PermissionDenied => FilesError::PermissionDenied,
        SftpError::Unsupported => FilesError::Unsupported,
        other => FilesError::Sftp(other),
    }
}
/// A write request failed. Without a reply its effect is unknown.
fn write_err(e: SftpError) -> FilesError {
    match e {
        SftpError::ConnectionLost | SftpError::Timeout => FilesError::ResultUnknown,
        other => read_err(other),
    }
}
fn local_err(e: std::io::Error) -> FilesError {
    FilesError::Local(e.kind().to_string())
}
// ---- validation ------------------------------------------------------------------------
/// An absolute remote path: at most 4,096 bytes, no NUL.
pub fn parse_path(s: &str) -> Result<String, FilesError> {
    let bad = |m: &str| FilesError::Invalid {
        field: "path",
        message: m.into(),
    };
    if !s.starts_with('/') {
        return Err(bad("must be absolute"));
    }
    if s.len() > MAX_PATH_BYTES {
        return Err(bad("is longer than 4096 bytes"));
    }
    if s.contains('\0') {
        return Err(bad("contains NUL"));
    }
    Ok(s.to_owned())
}
/// A new entry name: one component of 1 to 255 bytes, not `.` or `..`,
/// without `/`, NUL or control characters.
pub fn parse_name(s: &str) -> Result<String, FilesError> {
    let bad = |m: &str| FilesError::Invalid {
        field: "name",
        message: m.into(),
    };
    if s.is_empty() || s.len() > MAX_NAME_BYTES {
        return Err(bad("must be 1 to 255 bytes"));
    }
    if s == "." || s == ".." {
        return Err(bad("cannot be . or .."));
    }
    if s.contains('/') {
        return Err(bad("cannot contain /"));
    }
    if s.chars().any(char::is_control) {
        return Err(bad("cannot contain control characters"));
    }
    Ok(s.to_owned())
}
fn join(dir: &str, name: &str) -> String {
    if dir.ends_with('/') {
        format!("{dir}{name}")
    } else {
        format!("{dir}/{name}")
    }
}
/// Splits a path into its parent and final name. `None` for `/` or a path
/// whose final component is `.` or `..`.
fn split_parent(path: &str) -> Option<(String, String)> {
    let trimmed = path.trim_end_matches('/');
    let i = trimmed.rfind('/')?;
    let name = &trimmed[i + 1..];
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    let parent = if i == 0 { "/" } else { &trimmed[..i] };
    Some((parent.to_owned(), name.to_owned()))
}
fn utf8(bytes: Vec<u8>) -> Result<String, FilesError> {
    String::from_utf8(bytes).map_err(|_| FilesError::NotUtf8)
}
/// Display form of a remote name: lossy UTF-8 with control characters
/// escaped. Returns `None` as the second value when the name cannot be used
/// in a path (not UTF-8, or has control characters).
fn display_name(raw: &[u8]) -> (String, Option<String>) {
    let lossy = String::from_utf8_lossy(raw);
    let mut shown = String::with_capacity(lossy.len());
    for c in lossy.chars() {
        if c.is_control() {
            shown.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            shown.push(c);
        }
    }
    let usable = std::str::from_utf8(raw)
        .ok()
        .filter(|s| !s.chars().any(char::is_control) && !s.contains('/'))
        .map(str::to_owned);
    (shown, usable)
}
// ---- protection ------------------------------------------------------------------------
/// `p` is `root` or inside it.
fn within(p: &str, root: &str) -> bool {
    if root == "/" {
        return true;
    }
    p == root
        || p.strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}
/// Refuses a source inside a protected root or an ancestor of one.
fn check_source(resolved: &str, protected: &[String]) -> Result<(), FilesError> {
    if protected
        .iter()
        .any(|root| within(resolved, root) || within(root, resolved))
    {
        Err(FilesError::Protected)
    } else {
        Ok(())
    }
}
/// Refuses a destination inside a protected root.
fn check_dest(resolved: &str, protected: &[String]) -> Result<(), FilesError> {
    if protected.iter().any(|root| within(resolved, root)) {
        Err(FilesError::Protected)
    } else {
        Ok(())
    }
}
// ---- public data ---------------------------------------------------------------------
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    ReadOnly,
    ReadWrite,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    File,
    Dir,
    Symlink,
    Other,
}
impl From<EntryKind> for FileKind {
    fn from(k: EntryKind) -> Self {
        match k {
            EntryKind::File => FileKind::File,
            EntryKind::Dir => FileKind::Dir,
            EntryKind::Symlink => FileKind::Symlink,
            EntryKind::Other => FileKind::Other,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    /// Display name, with control characters escaped.
    pub name: String,
    /// `None` when the name cannot round-trip (not UTF-8 or control
    /// characters); such entries cannot be acted on.
    pub path: Option<String>,
    pub kind: FileKind,
    pub size: Option<u64>,
    /// Seconds since the Unix epoch.
    pub modified: Option<u32>,
    /// Permission bits (`mode & 0o7777`).
    pub permissions: Option<u32>,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
}
fn entry(name: &[u8], dir: &str, a: &RemoteAttrs) -> FileEntry {
    let (shown, usable) = display_name(name);
    FileEntry {
        path: usable.map(|n| join(dir, &n)),
        name: shown,
        kind: a.kind.into(),
        size: a.size,
        modified: a.mtime,
        permissions: a.permissions,
        uid: a.uid,
        gid: a.gid,
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    /// Resolved path of the directory.
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<FileEntry>,
    /// Collection stopped at [`MAX_ENTRIES`].
    pub truncated: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryDetail {
    pub entry: FileEntry,
    /// Display form of a symlink's target.
    pub link_target: Option<String>,
}
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// `None` for a binary file.
    pub text: Option<String>,
    pub binary: bool,
    pub truncated: bool,
    pub size: Option<u64>,
}
impl fmt::Debug for Preview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Preview")
            .field("text_len", &self.text.as_ref().map(String::len))
            .field("binary", &self.binary)
            .field("truncated", &self.truncated)
            .finish()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub home: String,
    pub user: String,
    pub mode: Mode,
    /// The server supports atomic replace (needed to overwrite on upload).
    pub atomic_replace: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferKind {
    Upload,
    Download,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TransferState {
    Running,
    Completed,
    Cancelled,
    Failed,
    /// The connection ended during the transfer.
    Interrupted,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferInfo {
    pub id: String,
    pub server_id: String,
    pub kind: TransferKind,
    /// File name (not a local path).
    pub name: String,
    pub remote_path: String,
    pub bytes: u64,
    pub total: u64,
    pub state: TransferState,
    pub message: Option<String>,
    /// A remote temporary file that could not be removed.
    pub partial_path: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
}
/// Messages on a transfer's own sink: any number of `Progress`, then one
/// `Finished`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TransferEvent {
    Progress { bytes: u64, total: u64 },
    Finished { transfer: TransferInfo },
}
/// Where a transfer's events go (a Tauri `Channel` in the app).
pub trait TransferSink: Send + Sync {
    fn send(&self, event: TransferEvent) -> bool;
}
/// A local file the user picked for upload, kept under a single-use token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadSelection {
    pub token: String,
    pub name: String,
    pub size: u64,
}
/// What the file manager needs from the service: the live connection and
/// the login user.
pub struct FilesTarget {
    pub server_id: String,
    pub conn: Arc<dyn Connection>,
    pub user: String,
}
// ---- manager --------------------------------------------------------------------------
struct Session {
    conn: Arc<dyn Connection>,
    client: Arc<dyn SftpIo>,
    home: String,
    protected: Vec<String>,
    user: String,
}
struct Entry {
    session: Arc<Session>,
    mode: Mode,
}
const STOP_NONE: u8 = 0;
const STOP_USER: u8 = 1;
const STOP_DISCONNECT: u8 = 2;
struct Live {
    info: TransferInfo,
    bytes: Arc<AtomicU64>,
    stop: Arc<AtomicU8>,
}
#[derive(Default)]
struct Book {
    live: HashMap<String, Live>,
    history: VecDeque<TransferInfo>,
}
struct Pending {
    path: PathBuf,
    name: String,
    at: Instant,
}
struct Inner {
    store: Arc<Store>,
    activity: Arc<ServerActivity>,
    servers: Mutex<HashMap<String, Entry>>,
    opening: tokio::sync::Mutex<()>,
    book: Mutex<Book>,
    uploads: Mutex<HashMap<String, Pending>>,
}
/// The file sessions and transfers of one app. Cloning shares them.
#[derive(Clone)]
pub struct Files {
    inner: Arc<Inner>,
}
impl fmt::Debug for Files {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Files")
            .field("sessions", &lock(&self.inner.servers).len())
            .finish()
    }
}
fn same_conn(a: &Arc<dyn Connection>, b: &Arc<dyn Connection>) -> bool {
    std::ptr::eq(Arc::as_ptr(a) as *const (), Arc::as_ptr(b) as *const ())
}
fn random_suffix() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_owned()
}
/// `.<name>.ossiframe-part-<random>`, within the name length limit.
fn temp_name(name: &str) -> String {
    let mut end = name.len().min(TEMP_NAME_PREFIX);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    format!(".{}.ossiframe-part-{}", &name[..end], random_suffix())
}
impl Files {
    pub fn new(store: Arc<Store>, activity: Arc<ServerActivity>) -> Self {
        Self {
            inner: Arc::new(Inner {
                store,
                activity,
                servers: Mutex::default(),
                opening: tokio::sync::Mutex::new(()),
                book: Mutex::default(),
                uploads: Mutex::default(),
            }),
        }
    }
    /// The session for this exact connection. A session from an older
    /// connection is closed and dropped.
    fn current(&self, t: &FilesTarget) -> Option<Arc<Session>> {
        let mut servers = lock(&self.inner.servers);
        match servers.get(&t.server_id) {
            Some(e) if same_conn(&e.session.conn, &t.conn) => Some(e.session.clone()),
            Some(_) => {
                if let Some(old) = servers.remove(&t.server_id) {
                    old.session.client.close_session();
                }
                None
            }
            None => None,
        }
    }
    async fn session(&self, t: &FilesTarget) -> Result<Arc<Session>, FilesError> {
        if let Some(s) = self.current(t) {
            return Ok(s);
        }
        let _opening = self.inner.opening.lock().await;
        if let Some(s) = self.current(t) {
            return Ok(s);
        }
        let client = t.conn.open_sftp().await.map_err(FilesError::Open)?;
        let opened = async {
            let home = utf8(client.realpath(".").await.map_err(read_err)?)?;
            let ssh = join(&home, ".ssh");
            let mut protected = vec![ssh.clone()];
            if let Ok(Ok(real)) = client.realpath(&ssh).await.map(String::from_utf8)
                && real != ssh
                && real.starts_with('/')
            {
                protected.push(real);
            }
            Ok::<_, FilesError>((home, protected))
        };
        let (home, protected) = match opened.await {
            Ok(v) => v,
            Err(e) => {
                client.close_session();
                return Err(e);
            }
        };
        let session = Arc::new(Session {
            conn: t.conn.clone(),
            client,
            home,
            protected,
            user: t.user.clone(),
        });
        let old = lock(&self.inner.servers).insert(
            t.server_id.clone(),
            Entry {
                session: session.clone(),
                mode: Mode::ReadOnly,
            },
        );
        if let Some(old) = old {
            old.session.client.close_session();
        }
        Ok(session)
    }
    /// Drops a session whose SFTP channel died while the connection lives,
    /// so the next request opens a new (read-only) one.
    fn forget_if_dead(&self, t: &FilesTarget, s: &Arc<Session>, e: &FilesError) {
        let dead = matches!(
            e,
            FilesError::Sftp(SftpError::ConnectionLost) | FilesError::ResultUnknown
        );
        if dead {
            let mut servers = lock(&self.inner.servers);
            if servers
                .get(&t.server_id)
                .is_some_and(|e| Arc::ptr_eq(&e.session, s))
            {
                servers.remove(&t.server_id);
                s.client.close_session();
            }
        }
    }
    fn mode_of(&self, server_id: &str, s: &Arc<Session>) -> Mode {
        lock(&self.inner.servers)
            .get(server_id)
            .filter(|e| Arc::ptr_eq(&e.session, s))
            .map_or(Mode::ReadOnly, |e| e.mode)
    }
    /// Checks the mode, then claims a file write, then refuses persisted
    /// unresolved operations. The guard is held for the whole write.
    fn begin_write(&self, t: &FilesTarget, s: &Arc<Session>) -> Result<ActivityGuard, FilesError> {
        if self.mode_of(&t.server_id, s) != Mode::ReadWrite {
            return Err(FilesError::ReadOnly);
        }
        let guard = self
            .inner
            .activity
            .try_file_write(&t.server_id)
            .ok_or(FilesError::Busy)?;
        let unresolved = self
            .inner
            .store
            .has_unresolved_operation(&t.server_id)
            .map_err(|e| FilesError::Local(e.to_string()))?;
        if unresolved {
            return Err(FilesError::Busy);
        }
        Ok(guard)
    }
    /// `parent realpath + final name`: the final component is not followed.
    async fn resolve_entry(&self, s: &Session, path: &str) -> Result<(String, String), FilesError> {
        let (parent, name) = split_parent(path).ok_or(FilesError::Protected)?;
        let parent = utf8(s.client.realpath(&parent).await.map_err(read_err)?)?;
        Ok((join(&parent, &name), name))
    }
    async fn resolve_dir(&self, s: &Session, dir: &str) -> Result<String, FilesError> {
        utf8(s.client.realpath(dir).await.map_err(read_err)?)
    }
    // ---- reads ----
    pub async fn info(&self, t: &FilesTarget) -> Result<SessionInfo, FilesError> {
        let s = self.session(t).await?;
        Ok(SessionInfo {
            home: s.home.clone(),
            user: s.user.clone(),
            mode: self.mode_of(&t.server_id, &s),
            atomic_replace: s.client.supports_posix_rename(),
        })
    }
    /// Switches the mode of the current session. `writes_built` is false in
    /// apps built without write commands, which then refuse read/write.
    pub async fn set_mode(
        &self,
        t: &FilesTarget,
        mode: Mode,
        writes_built: bool,
    ) -> Result<Mode, FilesError> {
        if mode == Mode::ReadWrite && !writes_built {
            return Err(FilesError::WriteNotBuilt);
        }
        let s = self.session(t).await?;
        let mut servers = lock(&self.inner.servers);
        match servers.get_mut(&t.server_id) {
            Some(e) if Arc::ptr_eq(&e.session, &s) => {
                e.mode = mode;
                Ok(mode)
            }
            _ => Err(FilesError::Sftp(SftpError::ConnectionLost)),
        }
    }
    pub async fn list(&self, t: &FilesTarget, path: &str) -> Result<Listing, FilesError> {
        let path = parse_path(path)?;
        let s = self.session(t).await?;
        let r = self.collect(&s, &path).await;
        if let Err(e) = &r {
            self.forget_if_dead(t, &s, e);
        }
        r
    }
    async fn collect(&self, s: &Session, path: &str) -> Result<Listing, FilesError> {
        let dir = self.resolve_dir(s, path).await?;
        let h = s.client.open_dir(&dir).await.map_err(read_err)?;
        let mut entries = Vec::new();
        let mut truncated = false;
        let result = async {
            while let Some(batch) = s.client.read_dir(&h).await.map_err(read_err)? {
                for e in batch {
                    if entries.len() == MAX_ENTRIES {
                        truncated = true;
                        break;
                    }
                    entries.push(entry(&e.name, &dir, &e.attrs));
                }
                if truncated {
                    break;
                }
            }
            Ok::<_, FilesError>(())
        }
        .await;
        let _ = s.client.close(h).await;
        result?;
        Ok(Listing {
            parent: split_parent(&dir).map(|(p, _)| p),
            path: dir,
            entries,
            truncated,
        })
    }
    pub async fn stat(&self, t: &FilesTarget, path: &str) -> Result<EntryDetail, FilesError> {
        let path = parse_path(path)?;
        let s = self.session(t).await?;
        let r = async {
            let (parent, raw_name) = match split_parent(&path) {
                Some((p, n)) => (p, n.into_bytes()),
                None => ("/".to_owned(), b"/".to_vec()),
            };
            let a = s.client.lstat(&path).await.map_err(read_err)?;
            let link_target = if a.kind == EntryKind::Symlink {
                let target = s.client.readlink(&path).await.map_err(read_err)?;
                Some(display_name(&target).0)
            } else {
                None
            };
            let mut e = entry(&raw_name, &parent, &a);
            e.path = Some(path.clone());
            Ok(EntryDetail {
                entry: e,
                link_target,
            })
        }
        .await;
        if let Err(e) = &r {
            self.forget_if_dead(t, &s, e);
        }
        r
    }
    /// The first [`PREVIEW_BYTES`] of a regular file.
    pub async fn preview(&self, t: &FilesTarget, path: &str) -> Result<Preview, FilesError> {
        let path = parse_path(path)?;
        let s = self.session(t).await?;
        let r = read_preview(&*s.client, &path).await;
        if let Err(e) = &r {
            self.forget_if_dead(t, &s, e);
        }
        r
    }
    // ---- writes ----
    pub async fn mkdir(
        &self,
        t: &FilesTarget,
        dir: &str,
        name: &str,
    ) -> Result<String, FilesError> {
        let dir = parse_path(dir)?;
        let name = parse_name(name)?;
        let s = self.session(t).await?;
        let _guard = self.begin_write(t, &s)?;
        let r = async {
            let dest = join(&self.resolve_dir(&s, &dir).await?, &name);
            check_dest(&dest, &s.protected)?;
            s.client.mkdir(&dest).await.map_err(|e| match e {
                SftpError::Failure(_) => FilesError::Exists,
                other => write_err(other),
            })?;
            Ok(dest)
        }
        .await;
        if let Err(e) = &r {
            self.forget_if_dead(t, &s, e);
        }
        r
    }
    /// Renames or moves `from` to `to_dir/to_name`. Never overwrites.
    pub async fn rename(
        &self,
        t: &FilesTarget,
        from: &str,
        to_dir: &str,
        to_name: &str,
    ) -> Result<String, FilesError> {
        let from = parse_path(from)?;
        let to_dir = parse_path(to_dir)?;
        let to_name = parse_name(to_name)?;
        let s = self.session(t).await?;
        let _guard = self.begin_write(t, &s)?;
        let r = async {
            let (src, _) = self.resolve_entry(&s, &from).await?;
            check_source(&src, &s.protected)?;
            let dest = join(&self.resolve_dir(&s, &to_dir).await?, &to_name);
            check_dest(&dest, &s.protected)?;
            if dest == src {
                return Ok(dest);
            }
            match s.client.lstat(&dest).await {
                Ok(_) => return Err(FilesError::Exists),
                Err(SftpError::NotFound) => {}
                Err(e) => return Err(read_err(e)),
            }
            s.client.rename(&src, &dest).await.map_err(write_err)?;
            Ok(dest)
        }
        .await;
        if let Err(e) = &r {
            self.forget_if_dead(t, &s, e);
        }
        r
    }
    /// Deletes a file, symlink (the link) or empty directory. `confirm` must
    /// equal the entry's name.
    pub async fn delete(
        &self,
        t: &FilesTarget,
        path: &str,
        confirm: &str,
    ) -> Result<(), FilesError> {
        let path = parse_path(path)?;
        let s = self.session(t).await?;
        let _guard = self.begin_write(t, &s)?;
        let r = async {
            let (src, name) = self.resolve_entry(&s, &path).await?;
            if confirm != name {
                return Err(FilesError::ConfirmationMismatch);
            }
            check_source(&src, &s.protected)?;
            let a = s.client.lstat(&src).await.map_err(read_err)?;
            if a.kind == EntryKind::Dir {
                let h = s.client.open_dir(&src).await.map_err(read_err)?;
                let first = s.client.read_dir(&h).await;
                let _ = s.client.close(h).await;
                if first.map_err(read_err)?.is_some_and(|b| !b.is_empty()) {
                    return Err(FilesError::NotEmpty);
                }
                s.client.remove_dir(&src).await.map_err(|e| match e {
                    SftpError::Failure(_) => FilesError::NotEmpty,
                    other => write_err(other),
                })
            } else {
                s.client.remove_file(&src).await.map_err(write_err)
            }
        }
        .await;
        if let Err(e) = &r {
            self.forget_if_dead(t, &s, e);
        }
        r
    }
    // ---- transfers ----
    fn reserve(
        &self,
        server_id: &str,
        kind: TransferKind,
        name: &str,
        remote_path: &str,
        total: u64,
    ) -> Result<(String, Arc<AtomicU64>, Arc<AtomicU8>), FilesError> {
        let mut book = lock(&self.inner.book);
        let per = book
            .live
            .values()
            .filter(|l| l.info.server_id == server_id)
            .count();
        if per >= MAX_TRANSFERS_PER_SERVER {
            return Err(FilesError::Limit(format!(
                "at most {MAX_TRANSFERS_PER_SERVER} transfers per server"
            )));
        }
        if book.live.len() >= MAX_TRANSFERS_TOTAL {
            return Err(FilesError::Limit(format!(
                "at most {MAX_TRANSFERS_TOTAL} transfers in total"
            )));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let bytes = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicU8::new(STOP_NONE));
        book.live.insert(
            id.clone(),
            Live {
                info: TransferInfo {
                    id: id.clone(),
                    server_id: server_id.to_owned(),
                    kind,
                    name: name.to_owned(),
                    remote_path: remote_path.to_owned(),
                    bytes: 0,
                    total,
                    state: TransferState::Running,
                    message: None,
                    partial_path: None,
                    started_at: crate::store::now(),
                    finished_at: None,
                },
                bytes: bytes.clone(),
                stop: stop.clone(),
            },
        );
        Ok((id, bytes, stop))
    }
    fn finish(&self, id: &str, out: Outcome) -> Option<TransferInfo> {
        let mut book = lock(&self.inner.book);
        let live = book.live.remove(id)?;
        let mut info = live.info;
        info.bytes = live.bytes.load(Ordering::Relaxed);
        info.state = out.state;
        info.message = out.message;
        info.partial_path = out.partial;
        info.finished_at = Some(crate::store::now());
        book.history.push_back(info.clone());
        while book.history.len() > MAX_HISTORY {
            book.history.pop_front();
        }
        Some(info)
    }
    fn snapshot(&self, id: &str) -> Option<TransferInfo> {
        let book = lock(&self.inner.book);
        book.live.get(id).map(|l| {
            let mut i = l.info.clone();
            i.bytes = l.bytes.load(Ordering::Relaxed);
            i
        })
    }
    /// Running and finished transfers of a server, newest first.
    pub fn transfers(&self, server_id: &str) -> Vec<TransferInfo> {
        let book = lock(&self.inner.book);
        let mut out: Vec<TransferInfo> = book
            .live
            .values()
            .filter(|l| l.info.server_id == server_id)
            .map(|l| {
                let mut i = l.info.clone();
                i.bytes = l.bytes.load(Ordering::Relaxed);
                i
            })
            .collect();
        out.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        out.extend(
            book.history
                .iter()
                .rev()
                .filter(|i| i.server_id == server_id)
                .cloned(),
        );
        out
    }
    /// Stops a running transfer after its current chunk.
    pub fn cancel(&self, id: &str) -> Result<(), FilesError> {
        let book = lock(&self.inner.book);
        let live = book.live.get(id).ok_or(FilesError::UnknownTransfer)?;
        let _ =
            live.stop
                .compare_exchange(STOP_NONE, STOP_USER, Ordering::SeqCst, Ordering::SeqCst);
        Ok(())
    }
    /// Checks a remote file for download and returns its name and size.
    pub async fn check_download(
        &self,
        t: &FilesTarget,
        path: &str,
    ) -> Result<(String, u64), FilesError> {
        let path = parse_path(path)?;
        let s = self.session(t).await?;
        let (_, name) = split_parent(&path).ok_or(FilesError::NotRegularFile)?;
        let a = s.client.stat(&path).await.map_err(read_err)?;
        if a.kind != EntryKind::File {
            return Err(FilesError::NotRegularFile);
        }
        Ok((name, a.size.unwrap_or(0)))
    }
    /// Downloads `path` to `target`. `replace` is true only when the target
    /// existed and the user confirmed replacing it in the save dialog.
    pub async fn start_download(
        &self,
        t: &FilesTarget,
        path: &str,
        target: PathBuf,
        replace: bool,
        sink: Arc<dyn TransferSink>,
    ) -> Result<TransferInfo, FilesError> {
        let path = parse_path(path)?;
        let s = self.session(t).await?;
        let (_, name) = split_parent(&path).ok_or(FilesError::NotRegularFile)?;
        let a = s.client.stat(&path).await.map_err(read_err)?;
        if a.kind != EntryKind::File {
            return Err(FilesError::NotRegularFile);
        }
        let total = a.size.unwrap_or(0);
        let dir = target
            .parent()
            .ok_or_else(|| FilesError::Local("the chosen location has no folder".into()))?;
        let target_name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| name.clone());
        let temp = dir.join(temp_name(&target_name));
        let (id, bytes, stop) =
            self.reserve(&t.server_id, TransferKind::Download, &name, &path, total)?;
        let file = match tokio::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .await
        {
            Ok(f) => f,
            Err(e) => {
                self.finish(
                    &id,
                    Outcome::failed(format!(
                        "could not create the temporary file ({})",
                        e.kind()
                    )),
                );
                return Err(local_err(e));
            }
        };
        let info = self.snapshot(&id).ok_or(FilesError::UnknownTransfer)?;
        let me = self.clone();
        let client = s.client.clone();
        tokio::spawn(async move {
            let mut progress = Progress::new(sink.clone(), bytes, total);
            let out = run_download(
                &*client,
                &path,
                total,
                file,
                &temp,
                &target,
                replace,
                &stop,
                &mut progress,
            )
            .await;
            if let Some(info) = me.finish(&id, out) {
                let _ = sink.send(TransferEvent::Finished { transfer: info });
            }
        });
        Ok(info)
    }
    /// Keeps a local file the user picked for a later upload.
    pub fn select_upload(&self, path: PathBuf) -> Result<UploadSelection, FilesError> {
        let meta = std::fs::metadata(&path).map_err(local_err)?;
        if !meta.is_file() {
            return Err(FilesError::NotRegularFile);
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(FilesError::NotUtf8)?;
        let name = parse_name(name)?;
        let token = uuid::Uuid::new_v4().to_string();
        let mut uploads = lock(&self.inner.uploads);
        uploads.retain(|_, p| p.at.elapsed() < UPLOAD_SELECTION_TTL);
        while uploads.len() >= MAX_PENDING_UPLOADS {
            let oldest = uploads
                .iter()
                .min_by_key(|(_, p)| p.at)
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => uploads.remove(&k),
                None => break,
            };
        }
        uploads.insert(
            token.clone(),
            Pending {
                path,
                name: name.clone(),
                at: Instant::now(),
            },
        );
        Ok(UploadSelection {
            token,
            name,
            size: meta.len(),
        })
    }
    /// Uploads a picked file into `dir`. Without `overwrite` an existing
    /// target is refused; with it the server must support atomic replace.
    pub async fn start_upload(
        &self,
        t: &FilesTarget,
        dir: &str,
        token: &str,
        overwrite: bool,
        sink: Arc<dyn TransferSink>,
    ) -> Result<TransferInfo, FilesError> {
        let dir = parse_path(dir)?;
        let s = self.session(t).await?;
        let guard = self.begin_write(t, &s)?;
        let pending = {
            let mut uploads = lock(&self.inner.uploads);
            uploads
                .remove(token)
                .filter(|p| p.at.elapsed() < UPLOAD_SELECTION_TTL)
                .ok_or(FilesError::UnknownUpload)?
        };
        let dir = self.resolve_dir(&s, &dir).await?;
        let dest = join(&dir, &pending.name);
        let temp = join(&dir, &temp_name(&pending.name));
        check_dest(&dest, &s.protected)?;
        check_dest(&temp, &s.protected)?;
        match s.client.lstat(&dest).await {
            Ok(a) if !overwrite || a.kind == EntryKind::Dir => return Err(FilesError::Exists),
            Ok(_) if !s.client.supports_posix_rename() => return Err(FilesError::Unsupported),
            Ok(_) | Err(SftpError::NotFound) => {}
            Err(e) => return Err(read_err(e)),
        }
        let file = tokio::fs::File::open(&pending.path)
            .await
            .map_err(local_err)?;
        let meta = file.metadata().await.map_err(local_err)?;
        if !meta.is_file() {
            return Err(FilesError::NotRegularFile);
        }
        let total = meta.len();
        let (id, bytes, stop) = self.reserve(
            &t.server_id,
            TransferKind::Upload,
            &pending.name,
            &dest,
            total,
        )?;
        let handle = match s.client.create_exclusive(&temp).await {
            Ok(h) => h,
            Err(e) => {
                let err = write_err(e);
                self.finish(&id, Outcome::failed(err.to_string()));
                return Err(err);
            }
        };
        let info = self.snapshot(&id).ok_or(FilesError::UnknownTransfer)?;
        let me = self.clone();
        let client = s.client.clone();
        tokio::spawn(async move {
            let _guard = guard;
            let mut progress = Progress::new(sink.clone(), bytes, total);
            let out = run_upload(
                &*client,
                file,
                total,
                handle,
                &temp,
                &dest,
                overwrite,
                &stop,
                &mut progress,
            )
            .await;
            if let Some(info) = me.finish(&id, out) {
                let _ = sink.send(TransferEvent::Finished { transfer: info });
            }
        });
        Ok(info)
    }
    // ---- lifecycle ----
    /// Closes the server's session and interrupts its transfers. Called on
    /// disconnect, server removal and host key change.
    pub fn close_server(&self, server_id: &str) {
        if let Some(e) = lock(&self.inner.servers).remove(server_id) {
            e.session.client.close_session();
        }
        let book = lock(&self.inner.book);
        for l in book.live.values().filter(|l| l.info.server_id == server_id) {
            l.stop.store(STOP_DISCONNECT, Ordering::SeqCst);
        }
    }
}
// ---- transfer bodies -------------------------------------------------------------------
struct Outcome {
    state: TransferState,
    message: Option<String>,
    partial: Option<String>,
}
impl Outcome {
    fn completed() -> Self {
        Self {
            state: TransferState::Completed,
            message: None,
            partial: None,
        }
    }
    fn failed(message: String) -> Self {
        Self {
            state: TransferState::Failed,
            message: Some(message),
            partial: None,
        }
    }
    fn stopped(stop: &AtomicU8) -> Self {
        if stop.load(Ordering::SeqCst) == STOP_DISCONNECT {
            Self::interrupted()
        } else {
            Self {
                state: TransferState::Cancelled,
                message: None,
                partial: None,
            }
        }
    }
    fn interrupted() -> Self {
        Self {
            state: TransferState::Interrupted,
            message: Some("the connection ended during the transfer".into()),
            partial: None,
        }
    }
    fn from_sftp(e: SftpError, stop: &AtomicU8) -> Self {
        if e == SftpError::ConnectionLost || stop.load(Ordering::SeqCst) == STOP_DISCONNECT {
            Self::interrupted()
        } else {
            Self::failed(read_err(e).to_string())
        }
    }
}
struct Progress {
    sink: Arc<dyn TransferSink>,
    bytes: Arc<AtomicU64>,
    total: u64,
    last: Option<Instant>,
}
impl Progress {
    fn new(sink: Arc<dyn TransferSink>, bytes: Arc<AtomicU64>, total: u64) -> Self {
        Self {
            sink,
            bytes,
            total,
            last: None,
        }
    }
    fn add(&mut self, n: usize) {
        let now = self.bytes.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
        if self.last.is_none_or(|t| t.elapsed() >= PROGRESS_INTERVAL) {
            self.last = Some(Instant::now());
            let _ = self.sink.send(TransferEvent::Progress {
                bytes: now,
                total: self.total,
            });
        }
    }
}
fn stopped(stop: &AtomicU8) -> bool {
    stop.load(Ordering::SeqCst) != STOP_NONE
}
#[allow(clippy::too_many_arguments)]
async fn run_download(
    client: &dyn SftpIo,
    path: &str,
    total: u64,
    mut file: tokio::fs::File,
    temp: &Path,
    target: &Path,
    replace: bool,
    stop: &AtomicU8,
    progress: &mut Progress,
) -> Outcome {
    let body = async {
        let h = client
            .open_read(path)
            .await
            .map_err(|e| Outcome::from_sftp(e, stop))?;
        let mut offset = 0u64;
        let read = async {
            while offset < total {
                if stopped(stop) {
                    return Err(Outcome::stopped(stop));
                }
                let len = (total - offset).min(u64::from(CHUNK)) as u32;
                let Some(data) = client
                    .read(&h, offset, len)
                    .await
                    .map_err(|e| Outcome::from_sftp(e, stop))?
                else {
                    break;
                };
                if data.is_empty() {
                    break;
                }
                // Never more than the size seen at the start.
                let take = data.len().min((total - offset) as usize);
                file.write_all(&data[..take]).await.map_err(|e| {
                    Outcome::failed(format!("could not write the local file ({})", e.kind()))
                })?;
                offset += take as u64;
                progress.add(take);
            }
            Ok(())
        }
        .await;
        let _ = client.close(h).await;
        read?;
        file.flush().await.and(file.sync_all().await).map_err(|e| {
            Outcome::failed(format!("could not write the local file ({})", e.kind()))
        })?;
        drop(file);
        finalize_local(temp, target, replace).map_err(Outcome::failed)
    }
    .await;
    match body {
        Ok(()) => Outcome::completed(),
        Err(out) => {
            let _ = std::fs::remove_file(temp);
            out
        }
    }
}
/// Moves the finished temporary file into place. Without `replace` it uses
/// a hard link, which fails if a file appeared at the target meanwhile.
fn finalize_local(temp: &Path, target: &Path, replace: bool) -> Result<(), String> {
    if replace {
        return std::fs::rename(temp, target)
            .map_err(|e| format!("could not move the file into place ({})", e.kind()));
    }
    match std::fs::hard_link(temp, target) {
        Ok(()) => {
            let _ = std::fs::remove_file(temp);
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            Err("a file appeared at the destination; nothing was replaced".into())
        }
        Err(e) => Err(format!("could not move the file into place ({})", e.kind())),
    }
}
#[allow(clippy::too_many_arguments)]
async fn run_upload(
    client: &dyn SftpIo,
    mut file: tokio::fs::File,
    total: u64,
    handle: RemoteHandle,
    temp: &str,
    dest: &str,
    overwrite: bool,
    stop: &AtomicU8,
    progress: &mut Progress,
) -> Outcome {
    let mut buf = vec![0u8; CHUNK as usize];
    let mut offset = 0u64;
    let written = async {
        while offset < total {
            if stopped(stop) {
                return Err(Outcome::stopped(stop));
            }
            let want = (total - offset).min(u64::from(CHUNK)) as usize;
            let n = file.read(&mut buf[..want]).await.map_err(|e| {
                Outcome::failed(format!("could not read the local file ({})", e.kind()))
            })?;
            if n == 0 {
                break;
            }
            client
                .write(&handle, offset, buf[..n].to_vec())
                .await
                .map_err(|e| Outcome::from_sftp(e, stop))?;
            offset += n as u64;
            progress.add(n);
        }
        Ok(())
    }
    .await;
    let closed = client.close(handle).await;
    let result = match (written, closed) {
        (Err(out), _) => Err(out),
        (Ok(()), Err(e)) => Err(Outcome::from_sftp(e, stop)),
        (Ok(()), Ok(())) => {
            let moved = if overwrite {
                client.posix_rename(temp, dest).await
            } else {
                client.rename(temp, dest).await
            };
            match moved {
                Ok(()) => Ok(()),
                Err(SftpError::ConnectionLost) => Err(Outcome::interrupted()),
                Err(e) => {
                    let appeared = client.lstat(dest).await.is_ok();
                    Err(Outcome::failed(if appeared && !overwrite {
                        "a file appeared at the destination; nothing was replaced".into()
                    } else {
                        read_err(e).to_string()
                    }))
                }
            }
        }
    };
    match result {
        Ok(()) => Outcome::completed(),
        Err(mut out) => {
            if client.remove_file(temp).await.is_err() {
                out.partial = Some(temp.to_owned());
            }
            out
        }
    }
}
async fn read_preview(client: &dyn SftpIo, path: &str) -> Result<Preview, FilesError> {
    let a = client.stat(path).await.map_err(read_err)?;
    if a.kind != EntryKind::File {
        return Err(FilesError::NotRegularFile);
    }
    let h = client.open_read(path).await.map_err(read_err)?;
    let mut data = Vec::new();
    let read = async {
        while data.len() < PREVIEW_BYTES {
            let len = (PREVIEW_BYTES - data.len()).min(CHUNK as usize) as u32;
            match client
                .read(&h, data.len() as u64, len)
                .await
                .map_err(read_err)?
            {
                Some(chunk) if !chunk.is_empty() => {
                    let take = chunk.len().min(PREVIEW_BYTES - data.len());
                    data.extend_from_slice(&chunk[..take]);
                }
                _ => break,
            }
        }
        Ok::<_, FilesError>(())
    }
    .await;
    let _ = client.close(h).await;
    read?;
    let truncated = match a.size {
        Some(size) => size > data.len() as u64,
        None => data.len() == PREVIEW_BYTES,
    };
    Ok(preview_of(data, truncated, a.size))
}
fn preview_of(data: Vec<u8>, truncated: bool, size: Option<u64>) -> Preview {
    let binary = Preview {
        text: None,
        binary: true,
        truncated,
        size,
    };
    if data[..data.len().min(BINARY_SNIFF)].contains(&0) {
        return binary;
    }
    let text = match String::from_utf8(data) {
        Ok(t) => t,
        Err(e) => {
            // A cut at the preview bound may split one UTF-8 sequence.
            let incomplete_tail = e.utf8_error().error_len().is_none();
            let valid = e.utf8_error().valid_up_to();
            let bytes = e.into_bytes();
            if !(truncated && incomplete_tail) {
                return binary;
            }
            match String::from_utf8(bytes[..valid].to_vec()) {
                Ok(t) => t,
                Err(_) => return binary,
            }
        }
    };
    Preview {
        text: Some(text),
        binary: false,
        truncated,
        size,
    }
}
#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
