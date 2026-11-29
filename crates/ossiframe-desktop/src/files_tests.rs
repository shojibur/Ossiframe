use super::*;
use crate::store::tests::{insert_running_operation, record};
use ossiframe_core::{CancelToken, CommandSpec, ExecResult, Executor};
use std::sync::atomic::{AtomicBool, AtomicUsize};
const HOME: &str = "/home/u";
#[derive(Clone)]
enum Node {
    Dir,
    File(Vec<u8>),
    Fifo,
}
/// In-memory SFTP server. Paths are absolute strings; `links` maps a path
/// to what `realpath` resolves it to.
#[derive(Default)]
struct FakeSftp {
    nodes: Mutex<HashMap<String, Node>>,
    links: Mutex<HashMap<String, String>>,
    handles: Mutex<HashMap<Vec<u8>, (String, usize)>>,
    next: AtomicUsize,
    readdir_calls: AtomicUsize,
    /// Entries per `read_dir` batch.
    batch: usize,
    fail_writes: AtomicBool,
    fail_removes: AtomicBool,
    /// Writes wait while this is set.
    hold_writes: AtomicBool,
    posix_rename: bool,
}
impl FakeSftp {
    fn new() -> Arc<Self> {
        let f = Self {
            batch: 100,
            posix_rename: true,
            ..Default::default()
        };
        for d in ["/", "/home", HOME, "/home/u/.ssh", "/srv"] {
            f.nodes.lock().unwrap().insert(d.into(), Node::Dir);
        }
        f.nodes.lock().unwrap().insert(
            "/home/u/.ssh/authorized_keys".into(),
            Node::File(b"ssh-ed25519 AAAA".to_vec()),
        );
        Arc::new(f)
    }
    fn put(&self, path: &str, node: Node) {
        self.nodes.lock().unwrap().insert(path.into(), node);
    }
    fn has(&self, path: &str) -> bool {
        self.nodes.lock().unwrap().contains_key(path)
    }
    fn names_in(&self, dir: &str) -> Vec<String> {
        let prefix = if dir == "/" {
            "/".to_owned()
        } else {
            format!("{dir}/")
        };
        let mut v: Vec<String> = self
            .nodes
            .lock()
            .unwrap()
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
            .filter(|rest| !rest.is_empty() && !rest.contains('/'))
            .collect();
        v.sort();
        v
    }
    fn attrs(node: &Node) -> RemoteAttrs {
        let (kind, size) = match node {
            Node::Dir => (EntryKind::Dir, 0),
            Node::File(d) => (EntryKind::File, d.len() as u64),
            Node::Fifo => (EntryKind::Other, 0),
        };
        RemoteAttrs {
            kind,
            size: Some(size),
            mtime: Some(0),
            permissions: Some(0o644),
            uid: Some(1000),
            gid: Some(1000),
        }
    }
    fn handle(&self, path: &str) -> RemoteHandle {
        let n = self.next.fetch_add(1, Ordering::SeqCst);
        let key = n.to_le_bytes().to_vec();
        self.handles
            .lock()
            .unwrap()
            .insert(key.clone(), (path.into(), 0));
        RemoteHandle::from_bytes(key)
    }
    fn path_of(&self, h: &RemoteHandle) -> String {
        self.handles.lock().unwrap()[h.as_bytes()].0.clone()
    }
}
#[async_trait]
impl SftpIo for FakeSftp {
    fn supports_posix_rename(&self) -> bool {
        self.posix_rename
    }
    async fn realpath(&self, path: &str) -> Result<Vec<u8>, SftpError> {
        if path == "." {
            return Ok(HOME.into());
        }
        let p = if path.len() > 1 {
            path.trim_end_matches('/')
        } else {
            path
        };
        let p = self
            .links
            .lock()
            .unwrap()
            .get(p)
            .cloned()
            .unwrap_or_else(|| p.to_owned());
        Ok(p.into_bytes())
    }
    async fn stat(&self, path: &str) -> Result<RemoteAttrs, SftpError> {
        let real = String::from_utf8(self.realpath(path).await?).unwrap();
        self.nodes
            .lock()
            .unwrap()
            .get(&real)
            .map(Self::attrs)
            .ok_or(SftpError::NotFound)
    }
    async fn lstat(&self, path: &str) -> Result<RemoteAttrs, SftpError> {
        if self.links.lock().unwrap().contains_key(path) {
            let mut a = Self::attrs(&Node::Dir);
            a.kind = EntryKind::Symlink;
            return Ok(a);
        }
        self.nodes
            .lock()
            .unwrap()
            .get(path)
            .map(Self::attrs)
            .ok_or(SftpError::NotFound)
    }
    async fn readlink(&self, path: &str) -> Result<Vec<u8>, SftpError> {
        self.links
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .map(String::into_bytes)
            .ok_or(SftpError::NotFound)
    }
    async fn open_dir(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        match self.nodes.lock().unwrap().get(path) {
            Some(Node::Dir) => {}
            Some(_) => return Err(SftpError::Failure("not a directory".into())),
            None => return Err(SftpError::NotFound),
        }
        Ok(self.handle(path))
    }
    async fn read_dir(&self, h: &RemoteHandle) -> Result<Option<Vec<RemoteEntry>>, SftpError> {
        self.readdir_calls.fetch_add(1, Ordering::SeqCst);
        let (dir, pos) = self.handles.lock().unwrap()[h.as_bytes()].clone();
        let names = self.names_in(&dir);
        if pos >= names.len() {
            return Ok(None);
        }
        let end = (pos + self.batch).min(names.len());
        self.handles
            .lock()
            .unwrap()
            .get_mut(h.as_bytes())
            .unwrap()
            .1 = end;
        let nodes = self.nodes.lock().unwrap();
        Ok(Some(
            names[pos..end]
                .iter()
                .map(|n| RemoteEntry {
                    name: n.clone().into_bytes(),
                    attrs: Self::attrs(&nodes[&join(&dir, n)]),
                })
                .collect(),
        ))
    }
    async fn open_read(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        if !self.has(path) {
            return Err(SftpError::NotFound);
        }
        Ok(self.handle(path))
    }
    async fn create_exclusive(&self, path: &str) -> Result<RemoteHandle, SftpError> {
        if self.has(path) {
            return Err(SftpError::Failure("exists".into()));
        }
        self.put(path, Node::File(Vec::new()));
        Ok(self.handle(path))
    }
    async fn read(
        &self,
        h: &RemoteHandle,
        offset: u64,
        len: u32,
    ) -> Result<Option<Vec<u8>>, SftpError> {
        let path = self.path_of(h);
        let Some(Node::File(d)) = self.nodes.lock().unwrap().get(&path).cloned() else {
            return Err(SftpError::Failure("not a file".into()));
        };
        let start = offset as usize;
        if start >= d.len() {
            return Ok(None);
        }
        let end = (start + len as usize).min(d.len());
        Ok(Some(d[start..end].to_vec()))
    }
    async fn write(&self, h: &RemoteHandle, offset: u64, data: Vec<u8>) -> Result<(), SftpError> {
        while self.hold_writes.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        if self.fail_writes.load(Ordering::SeqCst) {
            return Err(SftpError::Failure("no space left".into()));
        }
        let path = self.path_of(h);
        let mut nodes = self.nodes.lock().unwrap();
        let Some(Node::File(d)) = nodes.get_mut(&path) else {
            return Err(SftpError::NotFound);
        };
        let start = offset as usize;
        if d.len() < start + data.len() {
            d.resize(start + data.len(), 0);
        }
        d[start..start + data.len()].copy_from_slice(&data);
        Ok(())
    }
    async fn close(&self, h: RemoteHandle) -> Result<(), SftpError> {
        self.handles.lock().unwrap().remove(h.as_bytes());
        Ok(())
    }
    async fn mkdir(&self, path: &str) -> Result<(), SftpError> {
        if self.has(path) {
            return Err(SftpError::Failure("exists".into()));
        }
        self.put(path, Node::Dir);
        Ok(())
    }
    async fn rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        if self.has(to) {
            return Err(SftpError::Failure("exists".into()));
        }
        let n = self
            .nodes
            .lock()
            .unwrap()
            .remove(from)
            .ok_or(SftpError::NotFound)?;
        self.put(to, n);
        Ok(())
    }
    async fn posix_rename(&self, from: &str, to: &str) -> Result<(), SftpError> {
        let n = self
            .nodes
            .lock()
            .unwrap()
            .remove(from)
            .ok_or(SftpError::NotFound)?;
        self.put(to, n);
        Ok(())
    }
    async fn remove_file(&self, path: &str) -> Result<(), SftpError> {
        if self.fail_removes.load(Ordering::SeqCst) {
            return Err(SftpError::ConnectionLost);
        }
        self.nodes
            .lock()
            .unwrap()
            .remove(path)
            .map(|_| ())
            .ok_or(SftpError::NotFound)
    }
    async fn remove_dir(&self, path: &str) -> Result<(), SftpError> {
        if !self.names_in(path).is_empty() {
            return Err(SftpError::Failure("not empty".into()));
        }
        self.nodes
            .lock()
            .unwrap()
            .remove(path)
            .map(|_| ())
            .ok_or(SftpError::NotFound)
    }
    fn close_session(&self) {}
}
struct FakeConn {
    sftp: Arc<FakeSftp>,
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
    async fn open_sftp(&self) -> Result<Arc<dyn SftpIo>, ExecError> {
        Ok(self.sftp.clone())
    }
}
#[derive(Default)]
struct Sink(Mutex<Vec<TransferEvent>>);
impl TransferSink for Sink {
    fn send(&self, e: TransferEvent) -> bool {
        self.0.lock().unwrap().push(e);
        true
    }
}
impl Sink {
    fn finished(&self) -> Option<TransferInfo> {
        self.0.lock().unwrap().iter().find_map(|e| match e {
            TransferEvent::Finished { transfer } => Some(transfer.clone()),
            TransferEvent::Progress { .. } => None,
        })
    }
}
struct H {
    files: Files,
    store: Arc<Store>,
    activity: Arc<ServerActivity>,
    sftp: Arc<FakeSftp>,
    t: FilesTarget,
}
fn h() -> H {
    let store = Arc::new(Store::open_in_memory().unwrap());
    store.insert(&record("s")).unwrap();
    let activity = ServerActivity::new();
    let sftp = FakeSftp::new();
    let t = FilesTarget {
        server_id: "s".into(),
        conn: Arc::new(FakeConn { sftp: sftp.clone() }),
        user: "u".into(),
    };
    H {
        files: Files::new(store.clone(), activity.clone()),
        store,
        activity,
        sftp,
        t,
    }
}
async fn writable(h: &H) {
    h.files.set_mode(&h.t, Mode::ReadWrite, true).await.unwrap();
}
async fn wait_finished(sink: &Sink) -> TransferInfo {
    // Up to 10 s: CI runners are slower than a laptop when tests run in parallel.
    for _ in 0..2000 {
        if let Some(i) = sink.finished() {
            return i;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("transfer did not finish");
}
fn local_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ossiframe-files-{tag}-{}", random_suffix()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
// ---- validation ----
#[test]
fn hostile_paths_and_names_are_rejected() {
    assert!(parse_path("/var/www").is_ok());
    for bad in ["", "relative", "./x", "/a\0b"] {
        assert!(parse_path(bad).is_err(), "{bad:?}");
    }
    assert!(parse_path(&format!("/{}", "a".repeat(MAX_PATH_BYTES))).is_err());
    assert!(parse_name("report.txt").is_ok());
    assert!(parse_name("ünïcode file").is_ok());
    for bad in [
        "",
        ".",
        "..",
        "a/b",
        "/",
        "a\0b",
        "a\nb",
        "a\u{1b}[31m",
        "\u{7f}",
    ] {
        assert!(parse_name(bad).is_err(), "{bad:?}");
    }
    assert!(parse_name(&"a".repeat(MAX_NAME_BYTES)).is_ok());
    assert!(parse_name(&"a".repeat(MAX_NAME_BYTES + 1)).is_err());
}
#[test]
fn odd_remote_names_are_escaped_and_not_actionable() {
    let (shown, usable) = display_name(b"evil\x1b[2Jname");
    assert_eq!(shown, "evil\\u{1b}[2Jname");
    assert_eq!(usable, None);
    let (_, usable) = display_name(b"bad\xffutf8");
    assert_eq!(usable, None);
    let (shown, usable) = display_name(b"ok.txt");
    assert_eq!(
        (shown.as_str(), usable.as_deref()),
        ("ok.txt", Some("ok.txt"))
    );
}
#[test]
fn temp_names_are_unique_hidden_and_bounded() {
    let a = temp_name("x.txt");
    let b = temp_name("x.txt");
    assert_ne!(a, b);
    assert!(a.starts_with(".x.txt.ossiframe-part-"));
    let long = temp_name(&"é".repeat(127));
    assert!(long.len() <= MAX_NAME_BYTES, "{}", long.len());
}
// ---- protection ----
#[test]
fn the_ssh_subtree_and_its_ancestors_are_protected() {
    let p = vec!["/home/u/.ssh".to_owned(), "/etc/keys/u".to_owned()];
    for src in [
        "/",
        "/home",
        "/home/u",
        "/home/u/.ssh",
        "/home/u/.ssh/authorized_keys",
        "/home/u/.ssh/sub/x",
        "/etc",
        "/etc/keys/u/authorized_keys",
    ] {
        assert_eq!(check_source(src, &p), Err(FilesError::Protected), "{src}");
    }
    for ok in [
        "/home/u/site",
        "/home/u/.sshx",
        "/home/u/.ssh_old",
        "/srv/www",
        "/etc/nginx",
    ] {
        assert!(check_source(ok, &p).is_ok(), "{ok}");
    }
    for dest in [
        "/home/u/.ssh/new",
        "/home/u/.ssh/authorized_keys",
        "/etc/keys/u/x",
    ] {
        assert_eq!(check_dest(dest, &p), Err(FilesError::Protected), "{dest}");
    }
    for ok in ["/home/u/new", "/home/u/.sshx", "/srv/a"] {
        assert!(check_dest(ok, &p).is_ok(), "{ok}");
    }
}
#[tokio::test]
async fn protection_uses_resolved_parents_and_both_ssh_forms() {
    let h = h();
    // ~/.ssh is a symlink elsewhere, and an alias directory points into it.
    h.sftp
        .links
        .lock()
        .unwrap()
        .insert("/home/u/.ssh".into(), "/etc/keys/u".into());
    h.sftp
        .links
        .lock()
        .unwrap()
        .insert("/home/u/alias".into(), "/etc/keys/u".into());
    h.sftp.put("/etc", Node::Dir);
    h.sftp.put("/etc/keys", Node::Dir);
    h.sftp.put("/etc/keys/u", Node::Dir);
    h.sftp
        .put("/etc/keys/u/authorized_keys", Node::File(b"k".to_vec()));
    writable(&h).await;
    let r = h.files.mkdir(&h.t, "/home/u/alias", "x").await;
    assert_eq!(r, Err(FilesError::Protected));
    let r = h
        .files
        .delete(&h.t, "/etc/keys/u/authorized_keys", "authorized_keys")
        .await;
    assert_eq!(r, Err(FilesError::Protected));
    let r = h.files.rename(&h.t, "/home/u", "/srv", "u").await;
    assert_eq!(r, Err(FilesError::Protected));
    h.sftp.put("/home/u/note", Node::File(b"n".to_vec()));
    let r = h
        .files
        .rename(&h.t, "/home/u/note", "/home/u/alias", "note")
        .await;
    assert_eq!(r, Err(FilesError::Protected));
    assert!(h.sftp.has("/etc/keys/u/authorized_keys"));
    assert!(h.sftp.has("/home/u/note"));
}
// ---- modes ----
#[tokio::test]
async fn writes_need_read_write_mode_and_a_build_with_writes() {
    let h = h();
    assert_eq!(h.files.info(&h.t).await.unwrap().mode, Mode::ReadOnly);
    assert_eq!(
        h.files.mkdir(&h.t, HOME, "a").await,
        Err(FilesError::ReadOnly)
    );
    assert_eq!(
        h.files.set_mode(&h.t, Mode::ReadWrite, false).await,
        Err(FilesError::WriteNotBuilt)
    );
    assert_eq!(
        h.files.mkdir(&h.t, HOME, "a").await,
        Err(FilesError::ReadOnly)
    );
    writable(&h).await;
    assert_eq!(h.files.mkdir(&h.t, HOME, "a").await, Ok("/home/u/a".into()));
}
#[tokio::test]
async fn a_new_connection_or_a_close_resets_to_read_only() {
    let h = h();
    writable(&h).await;
    let other = FilesTarget {
        server_id: "s".into(),
        conn: Arc::new(FakeConn {
            sftp: h.sftp.clone(),
        }),
        user: "u".into(),
    };
    assert_eq!(h.files.info(&other).await.unwrap().mode, Mode::ReadOnly);
    assert_eq!(
        h.files.mkdir(&other, HOME, "a").await,
        Err(FilesError::ReadOnly)
    );
    writable(&h).await;
    h.files.close_server("s");
    assert_eq!(h.files.info(&h.t).await.unwrap().mode, Mode::ReadOnly);
}
// ---- operation exclusion ----
#[tokio::test]
async fn writes_are_refused_during_an_operation_and_block_operations() {
    let h = h();
    writable(&h).await;
    let claim = h.activity.try_operation("s").unwrap();
    assert_eq!(h.files.mkdir(&h.t, HOME, "a").await, Err(FilesError::Busy));
    drop(claim);
    insert_running_operation(&h.store, "op1", "s");
    assert_eq!(h.files.mkdir(&h.t, HOME, "a").await, Err(FilesError::Busy));
    assert!(!h.sftp.has("/home/u/a"));
    // Reads continue.
    assert!(h.files.list(&h.t, HOME).await.is_ok());
}
#[tokio::test]
async fn an_upload_holds_off_operations_until_it_ends() {
    let h = h();
    writable(&h).await;
    let dir = local_dir("hold");
    let local = dir.join("big.bin");
    std::fs::write(&local, vec![7u8; 4 * CHUNK as usize]).unwrap();
    let sel = h.files.select_upload(local).unwrap();
    let sink = Arc::new(Sink::default());
    h.sftp.hold_writes.store(true, Ordering::SeqCst);
    h.files
        .start_upload(&h.t, HOME, &sel.token, false, sink.clone())
        .await
        .unwrap();
    assert!(
        h.activity.try_operation("s").is_none(),
        "no operation during an upload"
    );
    h.sftp.hold_writes.store(false, Ordering::SeqCst);
    assert_eq!(wait_finished(&sink).await.state, TransferState::Completed);
    assert!(
        h.activity.try_operation("s").is_some(),
        "released after the upload"
    );
    let _ = std::fs::remove_dir_all(dir);
}
// ---- listing and preview bounds ----
#[tokio::test]
async fn listing_stops_collecting_at_the_bound() {
    let h = h();
    h.sftp.put("/srv/many", Node::Dir);
    for i in 0..(MAX_ENTRIES + 450) {
        h.sftp
            .put(&format!("/srv/many/f{i:05}"), Node::File(Vec::new()));
    }
    let l = h.files.list(&h.t, "/srv/many").await.unwrap();
    assert_eq!(l.entries.len(), MAX_ENTRIES);
    assert!(l.truncated);
    // 100 entries per batch: 100 batches fill the bound, one more shows
    // there is more. Nothing after that is read.
    assert_eq!(
        h.sftp.readdir_calls.load(Ordering::SeqCst),
        MAX_ENTRIES / 100 + 1
    );
    let small = h.files.list(&h.t, "/srv").await.unwrap();
    assert!(!small.truncated);
    assert_eq!(small.parent.as_deref(), Some("/"));
}
#[tokio::test]
async fn previews_are_bounded_and_refuse_binary_and_special_files() {
    let h = h();
    h.sftp.put("/srv/a.txt", Node::File(b"hello".to_vec()));
    h.sftp
        .put("/srv/big.txt", Node::File(vec![b'x'; PREVIEW_BYTES + 10]));
    h.sftp.put("/srv/bin", Node::File(vec![1, 0, 2]));
    h.sftp.put("/srv/fifo", Node::Fifo);
    let p = h.files.preview(&h.t, "/srv/a.txt").await.unwrap();
    assert_eq!((p.text.as_deref(), p.truncated), (Some("hello"), false));
    let p = h.files.preview(&h.t, "/srv/big.txt").await.unwrap();
    assert_eq!(p.text.unwrap().len(), PREVIEW_BYTES);
    assert!(p.truncated);
    assert!(h.files.preview(&h.t, "/srv/bin").await.unwrap().binary);
    assert_eq!(
        h.files.preview(&h.t, "/srv/fifo").await,
        Err(FilesError::NotRegularFile)
    );
    assert_eq!(
        h.files.preview(&h.t, "/srv").await,
        Err(FilesError::NotRegularFile)
    );
}
#[test]
fn a_utf8_sequence_cut_at_the_bound_is_not_binary() {
    let mut data = "a".repeat(10).into_bytes();
    data.extend_from_slice(&"é".as_bytes()[..1]);
    let p = preview_of(data.clone(), true, Some(100));
    assert_eq!(p.text.as_deref(), Some("aaaaaaaaaa"));
    assert!(
        preview_of(data, false, Some(11)).binary,
        "a cut inside the file is binary"
    );
}
// ---- delete, rename ----
#[tokio::test]
async fn delete_needs_the_typed_name_and_refuses_non_empty_directories() {
    let h = h();
    writable(&h).await;
    h.sftp.put("/srv/d", Node::Dir);
    h.sftp.put("/srv/d/x", Node::File(Vec::new()));
    h.sftp.put("/srv/f", Node::File(Vec::new()));
    assert_eq!(
        h.files.delete(&h.t, "/srv/f", "g").await,
        Err(FilesError::ConfirmationMismatch)
    );
    assert_eq!(
        h.files.delete(&h.t, "/srv/d", "d").await,
        Err(FilesError::NotEmpty)
    );
    assert!(h.sftp.has("/srv/d/x"));
    assert_eq!(h.files.delete(&h.t, "/srv/f", "f").await, Ok(()));
    assert!(!h.sftp.has("/srv/f"));
    assert_eq!(
        h.files.delete(&h.t, "/", "/").await,
        Err(FilesError::Protected)
    );
}
#[tokio::test]
async fn rename_and_move_never_overwrite() {
    let h = h();
    writable(&h).await;
    h.sftp.put("/srv/a", Node::File(b"a".to_vec()));
    h.sftp.put("/srv/b", Node::File(b"b".to_vec()));
    assert_eq!(
        h.files.rename(&h.t, "/srv/a", "/srv", "b").await,
        Err(FilesError::Exists)
    );
    assert_eq!(
        h.files.rename(&h.t, "/srv/a", HOME, "a").await,
        Ok("/home/u/a".into())
    );
    assert!(matches!(h.sftp.nodes.lock().unwrap()["/srv/b"], Node::File(ref d) if d == b"b"));
}
// ---- transfers ----
#[tokio::test]
async fn transfer_slots_are_limited_per_server_and_in_total() {
    let h = h();
    let r = |s: &str| h.files.reserve(s, TransferKind::Download, "f", "/f", 1);
    let a = r("s").unwrap().0;
    r("s").unwrap();
    assert!(matches!(r("s"), Err(FilesError::Limit(_))));
    r("t").unwrap();
    r("t").unwrap();
    assert!(matches!(r("u"), Err(FilesError::Limit(_))));
    h.files.finish(&a, Outcome::completed());
    assert!(r("s").is_ok());
}
#[tokio::test]
async fn history_keeps_the_last_fifty() {
    let h = h();
    for _ in 0..(MAX_HISTORY + 7) {
        let (id, ..) = h
            .files
            .reserve("s", TransferKind::Download, "f", "/f", 1)
            .unwrap();
        h.files.finish(&id, Outcome::completed());
    }
    assert_eq!(h.files.transfers("s").len(), MAX_HISTORY);
}
#[tokio::test]
async fn upload_goes_through_an_exclusive_temp_file_and_refuses_overwrite() {
    let h = h();
    writable(&h).await;
    let dir = local_dir("up");
    let local = dir.join("site.txt");
    std::fs::write(&local, b"new content").unwrap();
    h.sftp.put("/srv/site.txt", Node::File(b"old".to_vec()));
    let sel = h.files.select_upload(local.clone()).unwrap();
    let sink = Arc::new(Sink::default());
    let r = h
        .files
        .start_upload(&h.t, "/srv", &sel.token, false, sink.clone())
        .await;
    assert_eq!(r.err(), Some(FilesError::Exists));
    // The selection is single-use.
    let r = h
        .files
        .start_upload(&h.t, "/srv", &sel.token, true, sink.clone())
        .await;
    assert_eq!(r.err(), Some(FilesError::UnknownUpload));
    let sel = h.files.select_upload(local).unwrap();
    h.files
        .start_upload(&h.t, "/srv", &sel.token, true, sink.clone())
        .await
        .unwrap();
    let done = wait_finished(&sink).await;
    assert_eq!(done.state, TransferState::Completed, "{:?}", done.message);
    assert!(
        matches!(h.sftp.nodes.lock().unwrap()["/srv/site.txt"], Node::File(ref d) if d == b"new content")
    );
    assert!(
        h.sftp
            .names_in("/srv")
            .iter()
            .all(|n| !n.contains("ossiframe-part"))
    );
    let _ = std::fs::remove_dir_all(dir);
}
#[tokio::test]
async fn overwrite_needs_atomic_replace_support() {
    let mut fake = FakeSftp::new();
    Arc::get_mut(&mut fake).unwrap().posix_rename = false;
    let mut h = h();
    h.sftp = fake.clone();
    h.t.conn = Arc::new(FakeConn { sftp: fake.clone() });
    writable(&h).await;
    let dir = local_dir("atomic");
    let local = dir.join("x");
    std::fs::write(&local, b"1").unwrap();
    fake.put("/srv/x", Node::File(b"0".to_vec()));
    let sel = h.files.select_upload(local).unwrap();
    let r = h
        .files
        .start_upload(&h.t, "/srv", &sel.token, true, Arc::new(Sink::default()))
        .await;
    assert_eq!(r.err(), Some(FilesError::Unsupported));
    let _ = std::fs::remove_dir_all(dir);
}
#[tokio::test]
async fn failed_uploads_remove_the_temp_file_or_report_it() {
    let h = h();
    writable(&h).await;
    let dir = local_dir("fail");
    let local = dir.join("a.bin");
    std::fs::write(&local, b"data").unwrap();
    h.sftp.fail_writes.store(true, Ordering::SeqCst);
    let sel = h.files.select_upload(local.clone()).unwrap();
    let sink = Arc::new(Sink::default());
    h.files
        .start_upload(&h.t, "/srv", &sel.token, false, sink.clone())
        .await
        .unwrap();
    let done = wait_finished(&sink).await;
    assert_eq!(done.state, TransferState::Failed);
    assert_eq!(done.partial_path, None);
    assert!(
        h.sftp.names_in("/srv").is_empty(),
        "{:?}",
        h.sftp.names_in("/srv")
    );
    h.sftp.fail_removes.store(true, Ordering::SeqCst);
    let sel = h.files.select_upload(local).unwrap();
    let sink = Arc::new(Sink::default());
    h.files
        .start_upload(&h.t, "/srv", &sel.token, false, sink.clone())
        .await
        .unwrap();
    let done = wait_finished(&sink).await;
    let partial = done.partial_path.expect("partial path reported");
    assert!(
        partial.starts_with("/srv/.a.bin.ossiframe-part-"),
        "{partial}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
#[tokio::test]
async fn downloads_refuse_special_files_and_never_clobber_a_new_file() {
    let h = h();
    h.sftp.put("/srv/fifo", Node::Fifo);
    h.sftp.put("/srv/data.txt", Node::File(b"remote".to_vec()));
    let dir = local_dir("down");
    let sink = Arc::new(Sink::default());
    let r = h
        .files
        .start_download(&h.t, "/srv/fifo", dir.join("f"), false, sink.clone())
        .await;
    assert_eq!(r.err(), Some(FilesError::NotRegularFile));
    // A file appears at the target after the dialog: it is kept.
    let target = dir.join("data.txt");
    std::fs::write(&target, b"local").unwrap();
    h.files
        .start_download(&h.t, "/srv/data.txt", target.clone(), false, sink.clone())
        .await
        .unwrap();
    let done = wait_finished(&sink).await;
    assert_eq!(done.state, TransferState::Failed);
    assert_eq!(std::fs::read(&target).unwrap(), b"local");
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(leftovers.len(), 1, "temporary file removed: {leftovers:?}");
    // Replacing after the user confirmed it in the dialog.
    let sink = Arc::new(Sink::default());
    h.files
        .start_download(&h.t, "/srv/data.txt", target.clone(), true, sink.clone())
        .await
        .unwrap();
    assert_eq!(wait_finished(&sink).await.state, TransferState::Completed);
    assert_eq!(std::fs::read(&target).unwrap(), b"remote");
    let _ = std::fs::remove_dir_all(dir);
}
#[tokio::test]
async fn cancelled_downloads_leave_no_partial_file() {
    let h = h();
    h.sftp
        .put("/srv/big", Node::File(vec![1u8; 64 * CHUNK as usize]));
    let dir = local_dir("cancel");
    let sink = Arc::new(Sink::default());
    let target = dir.join("big");
    let info = h
        .files
        .start_download(&h.t, "/srv/big", target.clone(), false, sink.clone())
        .await
        .unwrap();
    h.files.cancel(&info.id).unwrap();
    let done = wait_finished(&sink).await;
    // It may have finished before the cancel landed; either way nothing partial remains.
    match done.state {
        TransferState::Cancelled => assert!(!target.exists()),
        TransferState::Completed => assert!(target.exists()),
        other => panic!("{other:?}"),
    }
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(
        names.iter().all(|n| !n.contains("ossiframe-part")),
        "{names:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
