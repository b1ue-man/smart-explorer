//! Sparse data. Missing pages read through the surviving basis prefix and
//! then as zeroes. A changed page masks the *whole* page, including its
//! implicit zero tail. Data and logical size always commit together.
#[cfg(windows)]
use super::super::host::errors as libc;
use super::delta::{number, unsigned};
use super::{err, sql, Attr, Class, Delta, Kind, Node, State, R};
use rusqlite::{params, Connection};
use std::sync::Arc;
use std::time::SystemTime;

const PAGE: u64 = 32 * 1024;

fn aligned(offset: u64) -> u64 {
    offset - offset % PAGE
}

fn span(db: &Connection, n: &Node, base: &[u8], start: u64, end: u64) -> R<Vec<u8>> {
    let len = usize::try_from(end - start).map_err(|_| err(libc::EOVERFLOW))?;
    let mut out = Vec::new();
    out.try_reserve_exact(len).map_err(|_| err(libc::ENOMEM))?;
    out.resize(len, 0);
    if start < n.prefix {
        let data = base
            .get(start as usize..end.min(n.prefix) as usize)
            .ok_or_else(|| err(libc::EIO))?;
        out[..data.len()].copy_from_slice(data);
    }
    if !n.private || len == 0 {
        return Ok(out);
    }
    let mut q = db
        .prepare_cached("SELECT off,data FROM blocks WHERE ino=?1 AND off>=?2 AND off<?3")
        .map_err(sql)?;
    let mut rows = q
        .query(params![
            number(n.ino)?,
            number(aligned(start))?,
            number(end)?
        ])
        .map_err(sql)?;
    while let Some(row) = rows.next().map_err(sql)? {
        let at = unsigned(row.get(0).map_err(sql)?)?;
        let data = row
            .get_ref(1)
            .map_err(sql)?
            .as_blob()
            .map_err(|_| err(libc::EIO))?;
        if aligned(at) != at || data.len() > PAGE as usize {
            return Err(err(libc::EIO));
        }
        let lo = at.max(start);
        let hi = end.min(at + PAGE);
        let dst = &mut out[(lo - start) as usize..(hi - start) as usize];
        dst.fill(0);
        let skip = (lo - at) as usize;
        if skip < data.len() {
            let count = dst.len().min(data.len() - skip);
            dst[..count].copy_from_slice(&data[skip..skip + count]);
        }
    }
    Ok(out)
}

fn trim_zeros(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1)]
}

fn page(db: &Connection, node: &Node, base: &[u8], off: u64, data: &[u8]) -> R<()> {
    let inherited = if off < node.prefix {
        let end = node.prefix.min(off + data.len() as u64);
        base.get(off as usize..end as usize)
            .ok_or_else(|| err(libc::EIO))?
    } else {
        &[]
    };
    let data = trim_zeros(data);
    if data == trim_zeros(inherited) {
        if node.private {
            db.prepare_cached("DELETE FROM blocks WHERE ino=?1 AND off=?2")
                .map_err(sql)?
                .execute(params![number(node.ino)?, number(off)?])
                .map_err(sql)?;
        }
    } else {
        db.prepare_cached("INSERT OR REPLACE INTO blocks VALUES(?1,?2,?3)")
            .map_err(sql)?
            .execute(params![number(node.ino)?, number(off)?, data])
            .map_err(sql)?;
    }
    Ok(())
}

fn has_blocks(db: &Connection, ino: u64) -> R<bool> {
    db.prepare_cached("SELECT EXISTS(SELECT 1 FROM blocks WHERE ino=?1)")
        .map_err(sql)?
        .query_row([number(ino)?], |row| row.get(0))
        .map_err(sql)
}

impl State {
    fn original(&mut self, n: &Node) -> R<Arc<Vec<u8>>> {
        match n.source() {
            Some(path) => self.basis.bytes(path),
            None if n.prefix == 0 => Ok(Arc::default()),
            None => Err(err(libc::EIO)),
        }
    }

    pub(in super::super) fn read(&mut self, ino: u64, offset: u64, size: u32) -> R<Vec<u8>> {
        let n = self.node(ino)?.clone();
        n.regular()?;
        if offset >= n.size || size == 0 {
            return Ok(Vec::new());
        }
        let end = n.size.min(offset.saturating_add(u64::from(size)));
        if let Some(data) = self.basis.package_range(ino, &n.path, offset, end)? {
            return Ok(data);
        }
        let base = if offset < n.prefix {
            self.original(&n)?
        } else {
            Arc::default()
        };
        span(&self.delta.db, &n, &base, offset, end)
    }

    pub(in super::super) fn write(&mut self, ino: u64, offset: u64, data: &[u8]) -> R<u32> {
        let mut n = self.node(ino)?.clone();
        self.can_edit(&n)?;
        n.regular()?;
        let count = u32::try_from(data.len()).map_err(|_| err(libc::EFBIG))?;
        if count == 0 {
            return Ok(0);
        }
        let end = offset
            .checked_add(u64::from(count))
            .filter(|v| *v <= i64::MAX as u64)
            .ok_or_else(|| err(libc::EFBIG))?;
        let from = aligned(offset);
        let to = n.size.max(end).min(aligned(end - 1) + PAGE);
        let base = if from < n.prefix || offset == n.prefix {
            self.original(&n)?
        } else {
            Arc::default()
        };
        // Full aligned writes (including sequential build output) go straight
        // to SQLite; a partial update reads at most its covering pages.
        let mut staging;
        let pages: &[u8] = if from == offset && to == end {
            data
        } else {
            staging = span(&self.delta.db, &n, &base, from, to)?;
            staging[(offset - from) as usize..(end - from) as usize].copy_from_slice(data);
            &staging
        };
        if offset <= n.prefix {
            // Sequentially rewriting the same bytes after O_TRUNC can
            // discard even the first page without a private content copy.
            n.prefix = n.prefix.max(end.min(base.len() as u64));
        }
        n.size = n.size.max(end);
        n.modified = SystemTime::now();
        let tx = self.delta.db.transaction().map_err(sql)?;
        for (i, chunk) in pages.chunks(PAGE as usize).enumerate() {
            page(&tx, &n, &base, from + i as u64 * PAGE, chunk)?;
        }
        n.private = has_blocks(&tx, ino)?;
        Delta::save(&tx, &n)?;
        tx.commit().map_err(sql)?;
        self.update(n);
        Ok(count)
    }

    pub(in super::super) fn setattr(
        &mut self,
        ino: u64,
        perm: Option<u32>,
        size: Option<u64>,
        mtime: Option<SystemTime>,
    ) -> R<Attr> {
        let mut n = self.node(ino)?.clone();
        self.can_edit(&n)?;
        if matches!(n.kind, Kind::Link(_)) {
            return Err(err(libc::EROFS));
        }
        if let Some(size) = size {
            n.regular()?;
            if size > i64::MAX as u64 {
                return Err(err(libc::EFBIG));
            }
        }
        let size = size.unwrap_or(n.size);
        let perm = perm.map_or(n.perm, |p| p & 0o777);
        let modified = mtime.unwrap_or_else(|| {
            if n.size == size {
                n.modified
            } else {
                SystemTime::now()
            }
        });
        if n.size == size && perm == n.perm && n.modified == modified {
            return Ok(n.attr());
        }
        let cut = n.private && size < n.size;
        let base = if cut && size % PAGE != 0 && aligned(size) < n.prefix {
            self.original(&n)?
        } else {
            Arc::default()
        };
        let tx = self.delta.db.transaction().map_err(sql)?;
        n.prefix = n.prefix.min(size);
        if cut {
            tx.execute(
                "DELETE FROM blocks WHERE ino=?1 AND off>=?2",
                params![number(ino)?, number(size)?],
            )
            .map_err(sql)?;
            if size % PAGE != 0 {
                let tail = span(&tx, &n, &base, aligned(size), size)?;
                page(&tx, &n, &base, aligned(size), &tail)?;
            }
            n.private = has_blocks(&tx, ino)?;
        }
        n.size = size;
        n.perm = perm;
        n.modified = modified;
        Delta::save(&tx, &n)?;
        tx.commit().map_err(sql)?;
        let attr = n.attr();
        self.update(n);
        Ok(attr)
    }

    fn update(&mut self, n: Node) {
        if !n.detached {
            self.edited.insert(n.ino);
        }
        let reclaimed = !n.private && self.nodes.get(&n.ino).is_some_and(|old| old.private);
        self.nodes.insert(n.ino, n);
        if reclaimed {
            let _ = self.delta.sync();
        }
    }

    // A temp-file replacement (or a nonsequential rewrite after truncate)
    // can restore the original contents with a different inode. Only rebind
    // after a byte comparison; never map the new name to the old handle.
    pub(super) fn reuse_identical(&mut self, n: &mut Node) -> R<()> {
        if n.detached
            || n.kind != Kind::File
            || n.size == 0
            || (!n.private && n.prefix == n.size)
            || (n.source() == Some(n.path.as_str()) && n.prefix == n.size)
            || !self
                .basis
                .entries()
                .get(&n.path)
                .is_some_and(|a| a.kind == Kind::File && a.size == n.size)
        {
            return Ok(());
        }
        let expected = self.basis.bytes(&n.path)?;
        let base = if n.prefix != 0 {
            self.original(n)?
        } else {
            Arc::default()
        };
        for (index, chunk) in expected.chunks(PAGE as usize).enumerate() {
            let from = index as u64 * PAGE;
            if span(&self.delta.db, n, &base, from, from + chunk.len() as u64)? != chunk {
                return Ok(());
            }
        }
        n.origin = Some(n.path.clone());
        n.prefix = n.size;
        n.private = false;
        Ok(())
    }

    pub(super) fn compact(&mut self, ino: u64) -> R<()> {
        let mut n = self.node(ino)?.clone();
        if n.detached || self.policy.classify(&n.path, false) != Class::Source || n.prefix == n.size
        {
            return Ok(());
        }
        self.reuse_identical(&mut n)?;
        if n.prefix == n.size && !n.private {
            let tx = self.delta.db.transaction().map_err(sql)?;
            tx.execute("DELETE FROM blocks WHERE ino=?1", [number(ino)?])
                .map_err(sql)?;
            Delta::save(&tx, &n)?;
            tx.commit().map_err(sql)?;
            self.update(n);
        }
        Ok(())
    }
}
