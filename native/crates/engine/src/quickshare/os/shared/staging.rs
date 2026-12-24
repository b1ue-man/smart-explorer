//! Host filesystem staging (link-safe directories, exclusive `.part` files,
//! atomic no-replace promotion) and symlink-safe outbound source collection.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::quickshare::core::inbound::{InboundFileSink, InboundStorage};
use crate::quickshare::core::outbound::{OutboundFileItem, OutboundSource};
use crate::quickshare::core::quarantine::{
    collision_candidate_name, guess_file_type_and_mime, sanitize_leaf_name,
};
use crate::quickshare::core::types::MAX_FILES_PER_TRANSFER;

use super::super::{platform, source_handle::Sources};

/// Ensures `root` and every relative subdirectory segment exist and are NOT
/// redirecting links (`crate::local_access::metadata_is_link_like` rejects
/// symlinks/junctions while allowing Windows 11 OneDrive cloud data reparse points).
pub fn ensure_safe_target_dir(root: &Path, sub_segments: &[String]) -> Result<PathBuf, String> {
    if root.as_os_str().is_empty() {
        return Err("Download-Ordner fehlt".into());
    }
    let mut target = root.to_owned();
    for segment in sub_segments {
        if sanitize_leaf_name(segment) != *segment {
            return Err("Ungültiges Quick-Share-Unterverzeichnis".into());
        }
        target.push(segment);
    }
    platform::ensure_directory(&target)
        .map_err(|e| format!("Zielordner `{}` sicher anlegen: {e}", target.display()))?;
    Ok(target)
}

/// Finds the deepest existing directory ancestor of `target` read-only without
/// creating directories or traversing symlinks/junctions (`U3`).
pub(crate) fn find_safe_existing_ancestor(target: &Path) -> Option<PathBuf> {
    let mut cur = target;
    loop {
        let probe = if cur.as_os_str().is_empty() {
            Path::new(".")
        } else {
            cur
        };
        match std::fs::symlink_metadata(probe) {
            Ok(meta) => {
                if crate::local_access::metadata_is_link_like(probe, &meta) || !meta.is_dir() {
                    return None;
                }
                return Some(probe.to_path_buf());
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if cur.as_os_str().is_empty() {
                    return None;
                }
                cur = cur.parent()?;
            }
            Err(_) => return None,
        }
    }
}

/// Exclusive `.part` staging file with automatic cleanup on drop unless promoted.
pub struct StagedFile {
    target_dir: PathBuf,
    sanitized_name: String,
    dir: platform::PinnedDirectory,
    part_name: PathBuf,
    file: File,
    declared_size: u64,
    written: u64,
    promoted: bool,
}

impl StagedFile {
    pub fn create(
        target_dir: PathBuf,
        sanitized_name: String,
        transfer_id: &str,
        payload_id: i64,
        declared_size: u64,
    ) -> Result<Self, String> {
        let mut nonce = [0u8; 4];
        getrandom::getrandom(&mut nonce).map_err(|e| format!("Staging-Zufallsquelle: {e}"))?;
        let nonce_hex = u32::from_be_bytes(nonce);
        let clean_tid = sanitize_leaf_name(transfer_id);
        let part_name = format!(".se-qs-{clean_tid}-{payload_id}-{nonce_hex:08x}.part");
        let single_leaf = |name: &str| {
            Path::new(name).file_name() == Some(std::ffi::OsStr::new(name))
        };
        if !single_leaf(&part_name) || sanitize_leaf_name(&sanitized_name) != sanitized_name {
            return Err("Ungültiger Quick-Share-Dateiname".into());
        }
        let dir = platform::PinnedDirectory::pin(&target_dir)
            .map_err(|e| format!("Zielordner fixieren: {e}"))?;
        let part_name = PathBuf::from(part_name);
        let file = dir.create(&part_name)
            .map_err(|e| format!("Staging-Datei anlegen: {e}"))?;
        Ok(Self {
            target_dir,
            sanitized_name,
            dir,
            part_name,
            file,
            declared_size,
            written: 0,
            promoted: false,
        })
    }

    pub fn promote_collision_free(self) -> Result<PathBuf, String> {
        self.promote_synced(File::sync_data)
    }

    fn promote_synced(mut self, sync: impl FnOnce(&File) -> io::Result<()>) -> Result<PathBuf, String> {
        if self.written != self.declared_size {
            return Err(format!(
                "Datei `{}` unvollständig ({} != {} Bytes)",
                self.sanitized_name, self.written, self.declared_size
            ));
        }
        self.file.flush()
            .map_err(|e| format!("Staging-Datei `{}` flushen: {e}", self.sanitized_name))?;
        sync(&self.file)
            .map_err(|e| format!("Staging-Datei `{}` synchronisieren: {e}", self.sanitized_name))?;
        for attempt in 0..=1008u32 {
            let mut rnd = [0u8; 4];
            let _ = getrandom::getrandom(&mut rnd);
            let candidate_name =
                collision_candidate_name(&self.sanitized_name, attempt, u32::from_be_bytes(rnd));
            let dest = self.target_dir.join(&candidate_name);
            match self.dir.promote(&self.part_name, &self.file, Path::new(&candidate_name)) {
                Ok(()) => {
                    self.promoted = true;
                    return Ok(dest);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => {
                    return Err(format!(
                        "Atomare Promotion nach `{}` fehlgeschlagen: {e}",
                        dest.display()
                    ));
                }
            }
        }
        Err(format!(
            "Kein freier Zieldateiname für `{}` gefunden",
            self.sanitized_name
        ))
    }
}

impl InboundFileSink for StagedFile {
    fn write_chunk(&mut self, offset: u64, data: &[u8]) -> Result<(), String> {
        if offset != self.written {
            return Err(format!(
                "Dateioffset-Sprung für `{}` ({offset} != {})",
                self.sanitized_name, self.written
            ));
        }
        let next = self
            .written
            .checked_add(data.len() as u64)
            .ok_or_else(|| "Dateigrößenüberlauf".to_string())?;
        if next > self.declared_size {
            return Err(format!(
                "Datei `{}` überschreitet deklarierte Größe ({next} > {})",
                self.sanitized_name, self.declared_size
            ));
        }
        if !data.is_empty() {
            self.file.write_all(data)
                .map_err(|e| format!("Schreiben in `{}` fehlgeschlagen: {e}", self.sanitized_name))?;
            self.written = next;
        }
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<PathBuf, String> {
        (*self).promote_collision_free()
    }
}

impl Drop for StagedFile {
    fn drop(&mut self) {
        if !self.promoted {
            if let Err(error) = self.dir.remove(&self.part_name, &self.file) {
                let _ = writeln!(io::stderr(), "Quick Share: Staging-Datei nicht entfernt: {error}");
            }
        }
    }
}

pub struct FsInboundStorage {
    download_dir: PathBuf,
}

impl FsInboundStorage {
    pub fn new(download_dir: PathBuf) -> Self {
        Self { download_dir }
    }
}

impl InboundStorage for FsInboundStorage {
    fn set_download_dir(&mut self, dir: PathBuf) {
        self.download_dir = dir;
    }

    fn available_space(&self) -> Option<u64> {
        let ancestor = find_safe_existing_ancestor(&self.download_dir)?;
        platform::available_disk_space(&ancestor)
    }

    fn open_file_sink(
        &self,
        transfer_id: &str,
        payload_id: i64,
        sub_segments: &[String],
        sanitized_name: &str,
        declared_size: u64,
    ) -> Result<Box<dyn InboundFileSink>, String> {
        let dir = ensure_safe_target_dir(&self.download_dir, sub_segments)?;
        let staged = StagedFile::create(
            dir,
            sanitized_name.to_string(),
            transfer_id,
            payload_id,
            declared_size,
        )?;
        Ok(Box::new(staged))
    }

    fn save_text_file(
        &self,
        transfer_id: &str,
        payload_id: i64,
        title: Option<&str>,
        text: &str,
    ) -> Result<PathBuf, String> {
        let dir = ensure_safe_target_dir(&self.download_dir, &[])?;
        let base = title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("quickshare-text");
        let clean = sanitize_leaf_name(base);
        let file_name = if clean.to_ascii_lowercase().ends_with(".txt") {
            clean
        } else {
            sanitize_leaf_name(&format!("{clean}.txt"))
        };
        let bytes = text.as_bytes();
        let mut staged = StagedFile::create(
            dir,
            file_name,
            transfer_id,
            payload_id,
            bytes.len() as u64,
        )?;
        staged.write_chunk(0, bytes)?;
        staged.promote_collision_free()
    }
}

pub struct CollectedSendFiles {
    pub items: Vec<OutboundFileItem>,
    pub total_bytes: u64,
    pub skipped_links: Vec<String>,
}

/// Collects regular local files from input paths (expanding directories recursively
/// without ever following symlinks or Windows junctions). Rejects empty folders (`B9`).
pub fn collect_send_files(paths: &[PathBuf]) -> Result<CollectedSendFiles, String> {
    collect_with_sources(paths, &mut Sources::default())
}

pub(super) fn collect_with_sources(
    paths: &[PathBuf], sources: &mut Sources,
) -> Result<CollectedSendFiles, String> {
    if paths.is_empty() {
        return Err("Keine Dateien oder Ordner zum Senden angegeben".into());
    }
    let mut items = Vec::new();
    let mut skipped_links = Vec::new();
    let mut total_bytes: u64 = 0;

    for raw in paths {
        let meta = std::fs::symlink_metadata(raw)
            .map_err(|e| format!("Quelle `{}` nicht lesbar: {e}", raw.display()))?;
        if crate::local_access::metadata_is_link_like(raw, &meta) {
            skipped_links.push(raw.display().to_string());
            continue;
        }
        if meta.is_file() {
            let name = raw
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("Dateiname `{}` ist kein gültiges UTF-8", raw.display()))?
                .to_string();
            push_file_item(raw, name, None, meta.len(), &mut items, &mut total_bytes, sources)?;
        } else if meta.is_dir() {
            let root_name = raw
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("Ordnername `{}` ist kein gültiges UTF-8", raw.display()))?
                .to_string();
            let before = items.len();
            walk_dir_no_links(
                raw,
                &root_name,
                0,
                &mut items,
                &mut total_bytes,
                &mut skipped_links,
                sources,
            )?;
            if items.len() == before {
                return Err(format!(
                    "Ordner `{}` enthält keine regulären Dateien zum Senden",
                    raw.display()
                ));
            }
        } else {
            return Err(format!(
                "Quelle `{}` ist weder reguläre Datei noch Ordner",
                raw.display()
            ));
        }
    }
    if items.is_empty() {
        return Err("Keine sendbaren regulären Dateien gefunden (nur Links oder leer)".into());
    }
    Ok(CollectedSendFiles {
        items,
        total_bytes,
        skipped_links,
    })
}

fn walk_dir_no_links(
    dir: &Path,
    rel_parent: &str,
    depth: usize,
    items: &mut Vec<OutboundFileItem>,
    total_bytes: &mut u64,
    skipped_links: &mut Vec<String>,
    sources: &mut Sources,
) -> Result<(), String> {
    if depth >= 16 {
        return Err(format!(
            "Quellordner `{}` überschreitet maximale Verschachtelungstiefe (16)",
            dir.display()
        ));
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("Ordner `{}` lesen: {e}", dir.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Ordnereintrag in `{}` lesen: {e}", dir.display()))?
        .into_iter()
        .map(|e| e.path())
        .collect();
    entries.sort();

    for path in entries {
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("Metadaten von `{}` lesen: {e}", path.display()))?;
        if crate::local_access::metadata_is_link_like(&path, &meta) {
            skipped_links.push(path.display().to_string());
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("Eintrag `{}` ist kein gültiges UTF-8", path.display()))?
            .to_string();
        if meta.is_file() {
            push_file_item(
                &path,
                name,
                Some(rel_parent.to_string()),
                meta.len(),
                items,
                total_bytes,
                sources,
            )?;
        } else if meta.is_dir() {
            let next_parent = format!("{rel_parent}/{name}");
            walk_dir_no_links(
                &path,
                &next_parent,
                depth + 1,
                items,
                total_bytes,
                skipped_links,
                sources,
            )?;
        }
    }
    Ok(())
}

fn push_file_item(
    path: &Path,
    name: String,
    parent_folder: Option<String>,
    size: u64,
    items: &mut Vec<OutboundFileItem>,
    total_bytes: &mut u64,
    sources: &mut Sources,
) -> Result<(), String> {
    if items.len() >= MAX_FILES_PER_TRANSFER {
        return Err(format!(
            "Quick Share erlaubt maximal {MAX_FILES_PER_TRANSFER} Dateien je Übertragung"
        ));
    }
    *total_bytes = total_bytes
        .checked_add(size)
        .ok_or_else(|| "Gesamtgröße der Quelldateien überläuft u64".to_string())?;
    sources.remember(path)?;
    let (file_type, mime_type) = guess_file_type_and_mime(&name);
    items.push(OutboundFileItem {
        source: OutboundSource::Path(path.to_path_buf()),
        name,
        parent_folder,
        size,
        file_type,
        mime_type: mime_type.to_string(),
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_sync_failure_removes_stage_without_publication() {
        let dir = tempfile::tempdir().unwrap();
        let mut file = StagedFile::create(dir.path().into(), "data".into(), "test", 42, 3).unwrap();
        file.write_chunk(0, b"abc").unwrap();
        let error = file.promote_synced(|_| Err(io::Error::other("sync failed"))).unwrap_err();
        assert!(error.contains("sync failed"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
