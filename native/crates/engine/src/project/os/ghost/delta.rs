//! Only overlay rows live here, never a copy of the basis inventory. The
//! in-memory namespace is updated *after* the corresponding transaction.
#[cfg(windows)]
use super::super::host::errors as libc;
use super::{err, Node, FIRST_PRIVATE, R};
use crate::support_dirs as private;
use rusqlite::{params, Connection, OpenFlags};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io;
#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::time::Duration;

pub(super) struct Delta {
    pub db: Connection,
    // Drop after the connection (and its last WAL checkpoint).
    _lease: File,
}

pub(super) struct Recovered {
    pub next: u64,
    pub nodes: Vec<Node>,
    pub tombstones: BTreeSet<String>,
}

// SQLite INTEGER is signed. Never wrap a persisted offset or inode.
pub(super) fn number(value: u64) -> R<i64> {
    i64::try_from(value).map_err(|_| err(libc::EOVERFLOW))
}

pub(super) fn unsigned(value: i64) -> R<u64> {
    u64::try_from(value).map_err(|_| err(libc::EIO))
}

pub(super) fn sql(e: rusqlite::Error) -> io::Error {
    use rusqlite::ErrorCode;
    err(match e.sqlite_error_code() {
        Some(ErrorCode::DiskFull) => libc::ENOSPC,
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => libc::EBUSY,
        Some(ErrorCode::ReadOnly) => libc::EROFS,
        _ => libc::EIO,
    })
}

impl Delta {
    pub fn open(home: &Path, fresh: bool) -> R<(Self, Recovered)> {
        let dir = home.join("delta");
        let file = dir.join("overlay.sqlite");
        let guard = dir.join("lock");
        let owner = home
            .file_name()
            .ok_or_else(|| err(libc::EINVAL))?
            .as_encoded_bytes();
        if fresh {
            #[cfg(unix)]
            fs::DirBuilder::new().mode(0o700).create(&dir)?;
            #[cfg(windows)]
            fs::create_dir(&dir)?;
            private::ensure_private_dir(&dir)?;
            private::create_private_file(&guard)?;
        } else if !fs::symlink_metadata(&dir)?.is_dir() {
            return Err(err(libc::ENOTDIR));
        }
        let lease = private::open_private_file_rw(&guard)?;
        lease.try_lock().map_err(|_| err(libc::EBUSY))?;
        if fresh {
            private::create_private_file(&file)?;
        } else {
            // Validate the existing private file. No CREATE, URI parsing,
            // schema repair or "empty view" fallback on a failed resume.
            if private::open_private_file_rw(&file)?.metadata()?.len() == 0 {
                return Err(err(libc::EIO));
            }
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        let mut db = Connection::open_with_flags(&file, flags).map_err(sql)?;
        db.busy_timeout(Duration::ZERO).map_err(sql)?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF;
             PRAGMA temp_store=MEMORY;
             PRAGMA locking_mode=EXCLUSIVE;
             PRAGMA secure_delete=ON;",
        )
        .map_err(sql)?;
        if fresh {
            db.execute_batch("PRAGMA auto_vacuum=FULL;").map_err(sql)?;
        }
        let mode: String = db
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
            .map_err(sql)?;
        if mode != "wal" {
            return Err(err(libc::EIO));
        }
        // NORMAL in WAL mode commits each callback before acknowledgement,
        // without a drive flush per write. fsync/freeze explicitly checkpoint.
        db.execute_batch(
            "PRAGMA synchronous=NORMAL;
             PRAGMA wal_autocheckpoint=512;
             PRAGMA journal_size_limit=0;",
        )
        .map_err(sql)?;
        if fresh {
            let tx = db.transaction().map_err(sql)?;
            tx.execute_batch(
                "CREATE TABLE info (
                    id INTEGER PRIMARY KEY CHECK(id=1), version INTEGER NOT NULL,
                    owner BLOB NOT NULL, next INTEGER NOT NULL
                 );
                 CREATE TABLE nodes (
                    ino INTEGER PRIMARY KEY, detached INTEGER NOT NULL, body BLOB NOT NULL
                 );
                 CREATE TABLE gone (path TEXT PRIMARY KEY NOT NULL) WITHOUT ROWID;
                 CREATE TABLE blocks (
                    ino INTEGER NOT NULL, off INTEGER NOT NULL, data BLOB NOT NULL,
                    PRIMARY KEY(ino,off)
                 ) WITHOUT ROWID;",
            )
            .map_err(sql)?;
            tx.execute(
                "INSERT INTO info VALUES(1,1,?1,?2)",
                params![owner, number(FIRST_PRIVATE)?],
            )
            .map_err(sql)?;
            tx.commit().map_err(sql)?;
        }
        let next = db
            .query_row(
                "SELECT next FROM info WHERE id=1 AND version=1 AND owner=?1",
                [owner],
                |r| r.get(0),
            )
            .map_err(sql)?;
        let next = unsigned(next)?;
        if next < FIRST_PRIVATE {
            return Err(err(libc::EIO));
        }
        // A process death closes even the last fd of an unlinked file.
        let tx = db.transaction().map_err(sql)?;
        tx.execute_batch(
            "DELETE FROM blocks WHERE ino IN (SELECT ino FROM nodes WHERE detached=1);
             DELETE FROM nodes WHERE detached=1;",
        )
        .map_err(sql)?;
        tx.commit().map_err(sql)?;
        let mut nodes = Vec::new();
        {
            let mut query = db
                .prepare(
                    "SELECT ino,body,EXISTS(SELECT 1 FROM blocks b WHERE b.ino=n.ino)
                 FROM nodes n",
                )
                .map_err(sql)?;
            let mut rows = query.query([]).map_err(sql)?;
            while let Some(row) = rows.next().map_err(sql)? {
                let body: Vec<u8> = row.get(1).map_err(sql)?;
                let node: Node = serde_json::from_slice(&body).map_err(|_| err(libc::EIO))?;
                if node.ino != unsigned(row.get(0).map_err(sql)?)?
                    || node.detached
                    || node.private != row.get::<_, bool>(2).map_err(sql)?
                {
                    return Err(err(libc::EIO));
                }
                nodes.push(node);
            }
        }
        let tombstones = db
            .prepare("SELECT path FROM gone")
            .map_err(sql)?
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(sql)?
            .collect::<rusqlite::Result<_>>()
            .map_err(sql)?;
        let delta = Self { db, _lease: lease };
        delta.sync()?;
        if fresh {
            private::sync_private_dir(&dir)?;
            private::sync_private_dir(home)?;
        }
        Ok((
            delta,
            Recovered {
                next,
                nodes,
                tombstones,
            },
        ))
    }

    pub fn sync(&self) -> R<()> {
        let busy: i32 = self
            .db
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))
            .map_err(sql)?;
        if busy != 0 {
            return Err(err(libc::EBUSY));
        }
        Ok(())
    }

    pub fn save(db: &Connection, node: &Node) -> R<()> {
        let body = serde_json::to_vec(node).map_err(|_| err(libc::EIO))?;
        db.prepare_cached("INSERT OR REPLACE INTO nodes VALUES(?1,?2,?3)")
            .map_err(sql)?
            .execute(params![number(node.ino)?, node.detached, body])
            .map_err(sql)?;
        Ok(())
    }

    pub fn forget(db: &Connection, ino: u64) -> R<()> {
        let ino = number(ino)?;
        db.execute("DELETE FROM blocks WHERE ino=?1", [ino])
            .map_err(sql)?;
        db.execute("DELETE FROM nodes WHERE ino=?1", [ino])
            .map_err(sql)?;
        Ok(())
    }
}
