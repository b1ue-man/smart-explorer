//! Handle-bound parent directory identity + controlled descent for MCP direct
//! local mutations (split from `project_guard.rs`, plan R2-C, Tor 2 T2-02).
use super::ProjectGuard;
use crate::local_access::ConfinedDirectory;
use crate::project::{AccessReach, Change};
use std::path::{Component, Path, PathBuf};

/// Handle-bound parent directory identity + policy target.
/// Retains the actual `ConfinedDirectory` handle so mutations execute relative
/// to the verified directory descriptor and re-verify both policy and OS
/// directory identity before publish, rename, or deletion.
pub(in crate::cli::mcp) struct LocalBinding {
    pub(in crate::cli::mcp) path: PathBuf,
    pub(in crate::cli::mcp) change: Change,
    pub(in crate::cli::mcp) reach: AccessReach,
    pub(in crate::cli::mcp) parent_path: PathBuf,
    parent_identity: String,
    pub(in crate::cli::mcp) parent_handle: ConfinedDirectory,
}

impl Clone for LocalBinding {
    fn clone(&self) -> Self {
        Self {
            path: self.path.clone(),
            change: self.change,
            reach: self.reach,
            parent_path: self.parent_path.clone(),
            parent_identity: self.parent_identity.clone(),
            parent_handle: self.parent_handle.clone(),
        }
    }
}

impl LocalBinding {
    /// Constructs a binding directly from an already-descended, verified
    /// [`ConfinedDirectory`] handle and its OS identity (used by
    /// `GuardedBackend::confined_local_root`; Tor 2 R5-02).
    pub(in crate::cli::mcp) fn from_retained(
        parent_path: PathBuf,
        parent_handle: ConfinedDirectory,
        parent_identity: String,
        change: Change,
        reach: AccessReach,
    ) -> Self {
        Self {
            path: parent_path.clone(),
            change,
            reach,
            parent_path,
            parent_identity,
            parent_handle,
        }
    }

    /// Captures the deepest existing ancestor directory via `ConfinedDirectory`
    /// and records its OS identity.
    pub(in crate::cli::mcp) fn capture(
        path: &Path,
        change: Change,
        reach: AccessReach,
    ) -> Result<Self, String> {
        let mut cursor = path.parent().unwrap_or(path).to_path_buf();
        loop {
            match ConfinedDirectory::open_root(&cursor) {
                Ok(dir) => {
                    let identity = dir.identity().map_err(|e| {
                        format!(
                            "Smart Explorer Projektschutz: Verzeichnisidentität von `{}` nicht bestimmbar ({e}).",
                            cursor.display()
                        )
                    })?;
                    return Ok(Self {
                        path: path.to_path_buf(),
                        change,
                        reach,
                        parent_path: cursor,
                        parent_identity: identity,
                        parent_handle: dir,
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    let Some(parent) = cursor.parent() else {
                        return Err(format!(
                            "Smart Explorer Projektschutz: kein bestehendes Elternverzeichnis für `{}` gefunden.",
                            path.display()
                        ));
                    };
                    if parent == cursor {
                        return Err(format!(
                            "Smart Explorer Projektschutz: Elternverzeichnis von `{}` nicht erreichbar.",
                            path.display()
                        ));
                    }
                    cursor = parent.to_path_buf();
                }
                Err(error) => {
                    return Err(format!(
                        "Smart Explorer Projektschutz: Elternverzeichnis `{}` nicht prüfbar ({error}).",
                        cursor.display()
                    ));
                }
            }
        }
    }

    /// Walks down from the verified retained `parent_handle` to `stop_at`,
    /// creating missing intermediate directories one step at a time relative
    /// to each verified handle after checking fresh protection policy (Tor 2 T2-02).
    pub(in crate::cli::mcp) fn ensure_descend_to(
        &mut self,
        stop_at: &Path,
        guard: &ProjectGuard,
    ) -> Result<(), String> {
        self.reverify(guard)?;
        let Ok(rel) = stop_at.strip_prefix(&self.parent_path) else {
            return Ok(());
        };
        let mut cur_path = self.parent_path.clone();
        let mut cur_dir = self.parent_handle.clone();
        for comp in rel.components() {
            let Component::Normal(seg) = comp else {
                continue;
            };
            cur_path.push(seg);
            guard
                .fresh()
                .check_local_reach(&cur_path, Change::Entry, AccessReach::Entry)?;
            cur_dir = match cur_dir.child(seg) {
                Ok(existing) => existing,
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                    cur_dir.create_dir(seg).map_err(|e| {
                        format!(
                            "Smart Explorer Projektschutz: Verzeichnis `{}` nicht anlegbar ({e}).",
                            cur_path.display()
                        )
                    })?
                }
                Err(err) => {
                    return Err(format!(
                        "Smart Explorer Projektschutz: Verzeichnis `{}` nicht erreichbar ({err}).",
                        cur_path.display()
                    ));
                }
            };
        }
        let identity = cur_dir.identity().map_err(|e| {
            format!(
                "Smart Explorer Projektschutz: Verzeichnisidentität von `{}` nicht lesbar ({e}).",
                cur_path.display()
            )
        })?;
        self.parent_path = cur_path;
        self.parent_handle = cur_dir;
        self.parent_identity = identity;
        Ok(())
    }

    /// Ensures the immediate parent directory of `self.path` exists and is
    /// handle-bound under verified directories (Tor 2 T2-02).
    pub(in crate::cli::mcp) fn ensure_parent(
        &mut self,
        guard: &ProjectGuard,
    ) -> Result<(), String> {
        let Some(parent) = self.path.parent().map(Path::to_path_buf) else {
            return self.reverify(guard);
        };
        self.ensure_descend_to(&parent, guard)
    }

    /// Re-verifies BOTH fresh protection snapshot AND unchanged OS directory
    /// identity (comparing retained handle AND live path) immediately before mutation.
    pub(in crate::cli::mcp) fn reverify(&self, guard: &ProjectGuard) -> Result<(), String> {
        guard
            .fresh()
            .check_local_reach(&self.path, self.change, self.reach)?;
        let held_id = self.parent_handle.identity().map_err(|error| {
            format!(
                "Smart Explorer Projektschutz: gehaltene Elternidentität von `{}` nicht lesbar ({error}).",
                self.parent_path.display()
            )
        })?;
        if held_id != self.parent_identity {
            return Err(format!(
                "Smart Explorer Projektschutz: gehaltenes Elternverzeichnis `{}` hat seine Identität geändert – Ausführung abgebrochen.",
                self.parent_path.display()
            ));
        }
        let reopened = ConfinedDirectory::open_root(&self.parent_path).map_err(|error| {
            format!(
                "Smart Explorer Projektschutz: Elternverzeichnis `{}` vor Ausführung nicht mehr öffnbar ({error}).",
                self.parent_path.display()
            )
        })?;
        let current = reopened.identity().map_err(|error| {
            format!(
                "Smart Explorer Projektschutz: Elternverzeichnis-Identität von `{}` nicht lesbar ({error}).",
                self.parent_path.display()
            )
        })?;
        if current != self.parent_identity {
            return Err(format!(
                "Smart Explorer Projektschutz: Elternverzeichnis `{}` wurde während des Vorgangs ausgetauscht – Ausführung abgebrochen.",
                self.parent_path.display()
            ));
        }
        Ok(())
    }
}
