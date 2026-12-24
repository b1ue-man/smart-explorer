//! Per-transfer file identities; only the item being read keeps an open
//! handle. The path is never reopened to supply payload bytes.
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::source;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    identity: (u64, u64),
    size: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    fn read(file: &File) -> io::Result<Self> {
        let metadata = file.metadata()?;
        Ok(Self {
            identity: source::identity(file)?,
            size: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }

    fn verify(self, file: &File, offered: u64) -> io::Result<()> {
        if self.size != offered || self != Self::read(file)? {
            return Err(io::Error::other("Quelldatei seit Angebot verändert"));
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Sources(HashMap<PathBuf, Stamp>);

impl Sources {
    pub(crate) fn remember(&mut self, path: &Path) -> Result<(), String> {
        let stamp = source::open(path).and_then(|file| Stamp::read(&file))
            .map_err(|e| format!("Quelldatei `{}` erfassen: {e}", path.display()))?;
        if self.0.insert(path.to_owned(), stamp).is_some_and(|first| first != stamp) {
            return Err("Quelldatei beim Erfassen ausgetauscht".into());
        }
        Ok(())
    }

    pub(crate) async fn open(&self, path: &Path, size: u64) -> Result<tokio::fs::File, String> {
        let stamp = self.stamp(path)?;
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            let file = source::open(&path)?;
            stamp.verify(&file, size)?;
            Ok::<_, io::Error>(file)
        }).await.map_err(|e| format!("Quelldatei öffnen: {e}"))?
            .map(tokio::fs::File::from_std)
            .map_err(|e| format!("Quelldatei prüfen: {e}"))
    }

    pub(crate) async fn finish(
        &self, path: &Path, size: u64, file: tokio::fs::File,
    ) -> Result<(), String> {
        let stamp = self.stamp(path)?;
        let file = file.into_std().await;
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || {
            stamp.verify(&file, size)?;
            // Reject path replacement mid-stream too, even though no bytes
            // were read from the replacement.
            stamp.verify(&source::open(&path)?, size)
        }).await.map_err(|e| format!("Quelldatei abschließen: {e}"))?
            .map_err(|e| format!("Quelldatei abschließen: {e}"))
    }

    fn stamp(&self, path: &Path) -> Result<Stamp, String> {
        self.0.get(path).copied().ok_or_else(|| "Quelle nicht im Angebot".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickshare_source_identity_size_and_final_metadata_are_bound() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("item");
            std::fs::write(&path, b"").unwrap();
            let mut first = Sources::default();
            first.remember(&path).unwrap();
            let empty = first.open(&path, 0).await.unwrap();
            std::fs::write(&path, b"new").unwrap();
            assert!(first.finish(&path, 0, empty).await.is_err());
            assert!(first.open(&path, 0).await.is_err());

            let mut second = Sources::default();
            second.remember(&path).unwrap();
            std::fs::rename(&path, dir.path().join("original")).unwrap();
            std::fs::write(&path, b"alt").unwrap();
            assert!(second.open(&path, 3).await.is_err());
        });
    }
}
