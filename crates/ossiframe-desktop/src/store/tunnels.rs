//! Saved tunnel configurations (S11, ADR-0010), compiled only with the
//! `tunnels` feature. The table has its own ordered migration list and
//! version table, applied when the store opens and kept apart from the
//! shared migrations, so apps without the feature (Doctor) never get it.
//! A schema change appends to [`TUNNEL_MIGRATIONS`]; entries are never
//! edited or removed. No secret is stored.
use super::{Store, StoreError, now};
use rusqlite::{Connection, OptionalExtension, params};
/// At most this many saved tunnels per server.
pub const MAX_TUNNELS_PER_SERVER: usize = 32;
const TUNNEL_MIGRATIONS: &[&str] = &["CREATE TABLE tunnel_configs (
        id TEXT PRIMARY KEY,
        server_id TEXT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        local_port INTEGER NOT NULL UNIQUE,
        remote_host TEXT NOT NULL,
        remote_port INTEGER NOT NULL,
        preset TEXT NOT NULL,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
    );
    CREATE INDEX tunnel_configs_server ON tunnel_configs(server_id);"];
pub(super) fn migrate_tunnels(conn: &mut Connection) -> Result<(), StoreError> {
    let tx = conn.transaction()?;
    tx.execute(
        "CREATE TABLE IF NOT EXISTS tunnel_schema_version (version INTEGER NOT NULL)",
        [],
    )?;
    let current: i64 = tx.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM tunnel_schema_version",
        [],
        |r| r.get(0),
    )?;
    for (i, sql) in TUNNEL_MIGRATIONS.iter().enumerate() {
        let version = i as i64 + 1;
        if version > current {
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO tunnel_schema_version (version) VALUES (?1)",
                [version],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}
/// A saved tunnel. Values are validated by `crate::tunnels` before they get here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TunnelConfigRecord {
    pub id: String,
    pub server_id: String,
    pub name: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
    pub preset: String,
    pub created_at: String,
    pub updated_at: String,
}
/// Result of saving a tunnel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunnelSave {
    Saved,
    /// Another saved tunnel of this app uses the local port.
    PortTaken {
        name: String,
    },
    /// The server already has [`MAX_TUNNELS_PER_SERVER`] tunnels.
    Limit,
}
const COLS: &str =
    "id, server_id, name, local_port, remote_host, remote_port, preset, created_at, updated_at";
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<TunnelConfigRecord> {
    Ok(TunnelConfigRecord {
        id: r.get(0)?,
        server_id: r.get(1)?,
        name: r.get(2)?,
        local_port: r.get(3)?,
        remote_host: r.get(4)?,
        remote_port: r.get(5)?,
        preset: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}
impl Store {
    pub fn list_tunnels(&self, server_id: &str) -> Result<Vec<TunnelConfigRecord>, StoreError> {
        let db = self.db();
        let mut stmt = db.prepare(&format!(
            "SELECT {COLS} FROM tunnel_configs WHERE server_id=?1 ORDER BY name COLLATE NOCASE"
        ))?;
        let rows = stmt
            .query_map([server_id], row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn get_tunnel(&self, id: &str) -> Result<TunnelConfigRecord, StoreError> {
        self.db()
            .query_row(
                &format!("SELECT {COLS} FROM tunnel_configs WHERE id=?1"),
                [id],
                row,
            )
            .optional()?
            .ok_or(StoreError::NotFound)
    }
    /// Inserts a new tunnel or updates the one with the same id (its
    /// server cannot change). Checks the per-server limit and the local port
    /// in one transaction.
    pub fn save_tunnel(&self, rec: &TunnelConfigRecord) -> Result<TunnelSave, StoreError> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let taken: Option<String> = tx
            .query_row(
                "SELECT name FROM tunnel_configs WHERE local_port=?1 AND id<>?2",
                params![rec.local_port, rec.id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(name) = taken {
            return Ok(TunnelSave::PortTaken { name });
        }
        let existing: Option<String> = tx
            .query_row(
                "SELECT server_id FROM tunnel_configs WHERE id=?1",
                [&rec.id],
                |r| r.get(0),
            )
            .optional()?;
        match existing {
            Some(server) if server != rec.server_id => return Err(StoreError::NotFound),
            Some(_) => {
                tx.execute(
                    "UPDATE tunnel_configs SET name=?2, local_port=?3, remote_host=?4, remote_port=?5, preset=?6, updated_at=?7 WHERE id=?1",
                    params![rec.id, rec.name, rec.local_port, rec.remote_host, rec.remote_port, rec.preset, now()],
                )?;
            }
            None => {
                let count: i64 = tx.query_row(
                    "SELECT COUNT(*) FROM tunnel_configs WHERE server_id=?1",
                    [&rec.server_id],
                    |r| r.get(0),
                )?;
                if count as usize >= MAX_TUNNELS_PER_SERVER {
                    return Ok(TunnelSave::Limit);
                }
                let ts = now();
                tx.execute(
                    &format!("INSERT INTO tunnel_configs ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)"),
                    params![rec.id, rec.server_id, rec.name, rec.local_port, rec.remote_host, rec.remote_port, rec.preset, ts],
                )?;
            }
        }
        tx.commit()?;
        Ok(TunnelSave::Saved)
    }
    /// Deletes a tunnel. Returns false if it did not exist.
    pub fn delete_tunnel(&self, id: &str) -> Result<bool, StoreError> {
        Ok(self
            .db()
            .execute("DELETE FROM tunnel_configs WHERE id=?1", [id])?
            > 0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::record;
    fn rec(id: &str, server: &str, port: u16) -> TunnelConfigRecord {
        TunnelConfigRecord {
            id: id.into(),
            server_id: server.into(),
            name: format!("t-{id}"),
            local_port: port,
            remote_host: "127.0.0.1".into(),
            remote_port: 3306,
            preset: "mysql".into(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }
    #[test]
    fn migrations_are_versioned_and_rerun_safely() {
        let s = Store::open_in_memory().unwrap();
        // Opening again on the same connection is a no-op.
        migrate_tunnels(&mut s.db()).unwrap();
        let v: i64 = s
            .db()
            .query_row("SELECT MAX(version) FROM tunnel_schema_version", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, TUNNEL_MIGRATIONS.len() as i64);
        let n: i64 = s
            .db()
            .query_row("SELECT COUNT(*) FROM tunnel_schema_version", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(n, TUNNEL_MIGRATIONS.len() as i64);
    }
    #[test]
    fn local_ports_are_unique_across_servers_and_the_limit_holds() {
        let s = Store::open_in_memory().unwrap();
        s.insert(&record("a")).unwrap();
        s.insert(&record("b")).unwrap();
        assert_eq!(
            s.save_tunnel(&rec("1", "a", 13306)).unwrap(),
            TunnelSave::Saved
        );
        assert_eq!(
            s.save_tunnel(&rec("2", "b", 13306)).unwrap(),
            TunnelSave::PortTaken { name: "t-1".into() }
        );
        // Updating a tunnel keeps its own port.
        assert_eq!(
            s.save_tunnel(&rec("1", "a", 13306)).unwrap(),
            TunnelSave::Saved
        );
        // A tunnel cannot move to another server.
        assert_eq!(
            s.save_tunnel(&rec("1", "b", 13307)),
            Err(StoreError::NotFound)
        );
        for i in 1..MAX_TUNNELS_PER_SERVER {
            let id = format!("x{i}");
            assert_eq!(
                s.save_tunnel(&rec(&id, "a", 20000 + i as u16)).unwrap(),
                TunnelSave::Saved
            );
        }
        assert_eq!(
            s.save_tunnel(&rec("over", "a", 30000)).unwrap(),
            TunnelSave::Limit
        );
        assert_eq!(s.list_tunnels("a").unwrap().len(), MAX_TUNNELS_PER_SERVER);
    }
    #[test]
    fn tunnels_are_deleted_with_their_server() {
        let s = Store::open_in_memory().unwrap();
        s.insert(&record("a")).unwrap();
        s.save_tunnel(&rec("1", "a", 13306)).unwrap();
        s.delete("a").unwrap();
        assert!(s.list_tunnels("a").unwrap().is_empty());
        assert_eq!(s.get_tunnel("1"), Err(StoreError::NotFound));
    }
}
