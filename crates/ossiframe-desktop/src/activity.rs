//! Per-server exclusion between managed operations and file writes
//! (ADR-0009). One registry per app, owned by `ServerService`.
//!
//! Under one mutex: an operation claim fails while file writes are active on
//! the server, and a file write fails while an operation claim is held. At
//! most one operation claim per server exists at a time; any number of file
//! writes may run together. A guard releases its claim when dropped.
//!
//! This covers this app instance only. Persisted unresolved operations are
//! checked separately by the caller, and other installations are stopped by
//! the remote operation lock.
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
#[derive(Default)]
struct Slot {
    operation: bool,
    file_writes: usize,
}
#[derive(Default)]
pub struct ServerActivity {
    slots: Mutex<HashMap<String, Slot>>,
}
impl fmt::Debug for ServerActivity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerActivity")
            .field("servers", &self.lock().len())
            .finish()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Operation,
    FileWrite,
}
/// Releases its claim when dropped.
pub struct ActivityGuard {
    owner: Arc<ServerActivity>,
    server_id: String,
    kind: Kind,
}
impl fmt::Debug for ActivityGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ActivityGuard({:?})", self.kind)
    }
}
impl ServerActivity {
    pub fn new() -> Arc<Self> {
        Arc::default()
    }
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Slot>> {
        self.slots.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Claims the server for a managed operation, a reconcile or a
    /// resolution. `None` while another claim or any file write is active.
    pub fn try_operation(self: &Arc<Self>, server_id: &str) -> Option<ActivityGuard> {
        let mut slots = self.lock();
        let slot = slots.entry(server_id.to_owned()).or_default();
        if slot.operation || slot.file_writes > 0 {
            return None;
        }
        slot.operation = true;
        Some(self.guard(server_id, Kind::Operation))
    }
    /// Claims the server for one file write (a write request or an upload).
    /// `None` while an operation claim is held.
    pub fn try_file_write(self: &Arc<Self>, server_id: &str) -> Option<ActivityGuard> {
        let mut slots = self.lock();
        let slot = slots.entry(server_id.to_owned()).or_default();
        if slot.operation {
            return None;
        }
        slot.file_writes += 1;
        Some(self.guard(server_id, Kind::FileWrite))
    }
    fn guard(self: &Arc<Self>, server_id: &str, kind: Kind) -> ActivityGuard {
        ActivityGuard {
            owner: self.clone(),
            server_id: server_id.to_owned(),
            kind,
        }
    }
}
impl Drop for ActivityGuard {
    fn drop(&mut self) {
        let mut slots = self.owner.lock();
        if let Some(slot) = slots.get_mut(&self.server_id) {
            match self.kind {
                Kind::Operation => slot.operation = false,
                Kind::FileWrite => slot.file_writes = slot.file_writes.saturating_sub(1),
            }
            if !slot.operation && slot.file_writes == 0 {
                slots.remove(&self.server_id);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operations_and_file_writes_exclude_each_other() {
        let a = ServerActivity::new();
        let op = a.try_operation("s").unwrap();
        assert!(a.try_operation("s").is_none(), "one operation claim");
        assert!(
            a.try_file_write("s").is_none(),
            "no write during an operation"
        );
        assert!(
            a.try_file_write("other").is_some(),
            "other servers are free"
        );
        drop(op);
        let w1 = a.try_file_write("s").unwrap();
        let w2 = a.try_file_write("s").unwrap();
        assert!(a.try_operation("s").is_none(), "no operation during writes");
        drop(w1);
        assert!(a.try_operation("s").is_none(), "one write is still active");
        drop(w2);
        drop(a.try_operation("s").expect("free again"));
        assert!(a.lock().is_empty(), "released slots are removed");
    }
    #[test]
    fn concurrent_claims_never_overlap() {
        let a = ServerActivity::new();
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let a = a.clone();
                std::thread::spawn(move || {
                    for _ in 0..500 {
                        if i % 2 == 0 {
                            if let Some(_g) = a.try_operation("s") {
                                let s = a.lock();
                                assert_eq!(s["s"].file_writes, 0);
                            }
                        } else if let Some(_g) = a.try_file_write("s") {
                            let s = a.lock();
                            assert!(!s["s"].operation);
                        }
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert!(a.lock().is_empty(), "all claims released");
    }
}
