//! Disposable scan data lives outside library backups. A missing, locked or
//! damaged cache is a miss. Play always reopens the actual archive.
use super::{MAX_ENTRIES, MAX_SIZE, Member, inspect, rom, safe_name};
use rusqlite::{Connection, params};
use std::{
    fs::Metadata,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Default)]
pub(in crate::library) struct Cache {
    path: Option<PathBuf>,
    db: Option<Connection>,
    changes: Vec<(String, Stamp, Vec<u8>)>,
    pub hits: usize,
}

#[derive(Clone, Copy)]
struct Stamp {
    size: u64,
    created: u64,
    modified: u64,
}

fn open(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_millis(100))?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS listings (
        id TEXT PRIMARY KEY, size INTEGER, created INTEGER, modified INTEGER, members BLOB
    )",
    )?;
    Ok(db)
}

impl Cache {
    pub fn new(database: Option<&Path>) -> Self {
        Self {
            path: database.map(|p| p.with_extension("archives.sqlite3")),
            ..Default::default()
        }
    }

    fn load(&self, path: &Path, key: &str, stamp: Stamp) -> Option<Vec<Member>> {
        let mut stmt = self
            .db
            .as_ref()?
            .prepare_cached(
                "SELECT members FROM listings WHERE id=? AND size=? AND created=? AND modified=?
             AND length(members) <= 8388608",
            )
            .ok()?;
        let bytes: Vec<u8> = stmt
            .query_row(
                params![key, stamp.size, stamp.created, stamp.modified],
                |r| r.get(0),
            )
            .ok()?;
        let mut members: Vec<Member> = serde_json::from_slice(&bytes).ok()?;
        if members.len() > MAX_ENTRIES {
            return None;
        }
        let mut remaining = MAX_SIZE;
        for member in &mut members {
            remaining = remaining.checked_sub(member.size)?;
            if member.size == 0
                || !safe_name(&member.name)
                || !rom(Path::new(&member.name))
                || member
                    .product
                    .as_ref()
                    .is_some_and(|s| s.len() != 4 || !s.bytes().all(|b| b.is_ascii_alphanumeric()))
            {
                return None;
            }
            member.path = path.to_owned();
        }
        Some(members)
    }

    pub fn list(&mut self, path: &Path, key: &str, meta: &Metadata) -> Result<Vec<Member>, String> {
        if let Some(file) = self.path.take() {
            self.db = open(&file).ok();
        }
        let stamp = Stamp {
            size: meta.len(),
            created: meta.creation_time(),
            modified: meta.last_write_time(),
        };
        if stamp.size > MAX_SIZE {
            return Err(super::TOO_LARGE.into());
        }
        if let Some(members) = self.load(path, key, stamp) {
            self.hits += 1;
            return Ok(members);
        }
        let members = inspect(path)?;
        if self.db.is_some()
            && let Ok(bytes) = serde_json::to_vec(&members)
        {
            self.changes.push((key.to_owned(), stamp, bytes));
        }
        Ok(members)
    }

    pub fn save(self) {
        if self.changes.is_empty() {
            return;
        }
        let Some(mut db) = self.db else { return };
        let Ok(tx) = db.transaction() else { return };
        {
            let Ok(mut insert) = tx.prepare("INSERT OR REPLACE INTO listings VALUES (?,?,?,?,?)")
            else {
                return;
            };
            for (id, stamp, bytes) in self.changes {
                let _ = insert.execute(params![
                    id,
                    stamp.size,
                    stamp.created,
                    stamp.modified,
                    bytes
                ]);
            }
        }
        let _ = tx.commit();
    }
}
