//! A mount lives for one lease only. Its name is not a resume token.
//! Nothing under the mountpoint is ever used as delta storage.
mod basis;
#[cfg(windows)]
#[path = "windows/host.rs"]
mod host;
#[cfg(windows)]
#[path = "windows/profile.rs"]
mod profile;
#[cfg(windows)]
pub use profile::run_ghost_profile;
#[cfg(windows)]
#[path = "windows/volume.rs"]
mod volume;
#[cfg(windows)]
pub(in crate::project::os) use volume::recover;
#[cfg(unix)]
mod epoch;
#[cfg(unix)]
pub(in crate::project::os) use epoch::recover;
#[cfg(unix)]
mod fs;
#[cfg_attr(windows, path = "windows/launch.rs")]
mod launch;
#[cfg(windows)]
pub use launch::run_ghost_tool;
mod moves;
#[cfg_attr(windows, path = "windows/rights.rs")]
mod rights;
mod state;

use super::agent::tree::{self, Stamp, Tree};
#[cfg(unix)]
use super::store::new_project_id;
use crate::elevate::ElevatedSpec;
use crate::local_access::ConfinedDirectory as Dir;
use crate::project::ProjectRecord;
use crate::support_dirs as private;
use basis::Basis;
use state::State;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicBool, Arc, Mutex};
use std::time::SystemTime;

pub(super) use rights::snapshot;
pub(super) use rights::{check_target, make_dir, preflight, prepare};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub(super) enum Kind {
    File,
    Dir,
    Link(String),
}
#[derive(Clone, Debug)]
pub(super) struct Attr {
    pub ino: u64,
    pub kind: Kind,
    pub size: u64,
    pub perm: u32,
    pub modified: SystemTime,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Class {
    Source,
    Package,
    Scratch,
    Deny,
}

pub(super) struct Policy {
    filter: tree::Filter,
    exclusions: Option<Arc<basis::Exclusions>>,
}
impl Policy {
    fn new(record: &ProjectRecord) -> io::Result<Self> {
        Ok(Self {
            filter: tree::Filter::new(record).map_err(io::Error::other)?,
            exclusions: None,
        })
    }

    fn classify(&self, path: &str, dir: bool) -> Class {
        if path.is_empty() {
            return if dir { Class::Source } else { Class::Deny };
        }
        // Fixed exclusions cannot be relaxed by a local work-folder rule
        // or by declaring their ancestor a private cache.
        let key = path.to_lowercase();
        if path.split('/').any(|p| tree::component(p).is_err())
            || key
                .split('/')
                .any(|p| matches!(p, ".git" | ".se-project" | ".worktrees"))
            || crate::masks::host_setting_tails().iter().any(|tail| {
                key == *tail
                    || key.ends_with(&format!("/{tail}"))
                    || key.starts_with(&format!("{tail}/"))
                    || key.contains(&format!("/{tail}/"))
            })
        {
            return Class::Deny;
        }
        // Fold fixed Windows names only; filter and Git rules get the original path.
        let special = if cfg!(windows) { key.as_str() } else { path };
        if let Some((before, after)) = package(path) {
            if !before.is_empty() && self.classify(before, true) != Class::Source {
                return Class::Deny;
            }
            let mut modules = true;
            #[cfg(windows)]
            let after = after.to_ascii_lowercase();
            for part in after.split('/') {
                if modules && matches!(part, ".vite" | ".vite-temp" | ".cache") {
                    return Class::Scratch;
                }
                modules = part == "node_modules";
            }
            return Class::Package;
        }
        let name = special.rsplit('/').next().unwrap_or("");
        if name.ends_with(".tsbuildinfo") {
            return Class::Scratch;
        }
        if self.filter.keep(path, dir) {
            if self
                .exclusions
                .as_ref()
                .is_some_and(|e| e.scratch(path, dir))
            {
                return Class::Scratch;
            }
            return Class::Source;
        }
        // Do not exclude src/**/build etc. from merge just by name.
        if special.split('/').any(|part| {
            matches!(
                part,
                "target"
                    | "dist"
                    | "build"
                    | ".vite"
                    | ".vite-temp"
                    | ".cache"
                    | ".gradle"
                    | ".next"
                    | ".turbo"
                    | "__pycache__"
            )
        }) {
            return Class::Scratch;
        }
        Class::Deny
    }
}

fn package(path: &str) -> Option<(&str, &str)> {
    let mut at = 0;
    for part in path.split('/') {
        if part == "node_modules" || cfg!(windows) && part.eq_ignore_ascii_case("node_modules") {
            return Some((
                path[..at].trim_end_matches('/'),
                path[at + part.len()..].trim_start_matches('/'),
            ));
        }
        at += part.len() + 1;
    }
    None
}

pub(in crate::project::os) struct Runtime {
    path: PathBuf,
    identity: String,
    #[cfg(unix)]
    bare: String,
    #[cfg(unix)]
    receipt: PathBuf,
    state: Arc<Mutex<Option<State>>>,
    #[cfg(windows)]
    session: Option<volume::Volume>,
    #[cfg(unix)]
    session: Option<fuser::BackgroundSession>,
    #[cfg(unix)]
    backend: Option<crate::vfs::BackendHandle>,
    update_lease: Option<crate::mcp_launcher::GhostViewLease>,
}

type Result<T> = io::Result<T>;

// Keep the OS error and its kind, but distinguish a missing Git input from
// a missing mount. Never put private host paths or command lines in the label.
fn stage(label: &'static str) -> impl FnOnce(io::Error) -> io::Error {
    move |e| match e.raw_os_error() {
        Some(_) => io::Error::new(e.kind(), format!("Ghost: {label}: {e}")),
        None => e,
    }
}

impl Runtime {
    pub(in crate::project::os) fn mount(
        record: &ProjectRecord,
        home: &Path,
        carrier: &Path,
        generation: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<(Self, String)> {
        let root = Path::new(&record.root);
        #[cfg(windows)]
        let canonical = volume::canonical(root).map_err(stage("Projektpfad"))?;
        #[cfg(unix)]
        let canonical = root.canonicalize()? == root;
        if !canonical || !crate::project::is_project_id(&record.id) {
            return Err(io::Error::other(
                "Ghost benötigt einen kanonischen lokalen Projektpfad",
            ));
        }
        let receipt = home.join("mount.json");
        recover(&receipt, carrier)?;
        let shared = private::app_data_dir().join("ghost-bases").join(&record.id);
        private::ensure_private_dir(&shared).map_err(stage("Basisablage"))?;
        let mut policy = Policy::new(record)?;
        let (key, basis) = match generation {
            None => Basis::capture(root, &shared, &policy, cancel).map_err(stage("Aufnahme"))?,
            Some(key) => (
                key.to_owned(),
                Basis::resume(root, &shared, key, &policy).map_err(stage("Wiederaufnahme"))?,
            ),
        };
        policy.exclusions = Some(basis.exclusions.clone());
        let mut state =
            State::open(home, basis, policy, generation.is_none()).map_err(stage("Delta"))?;
        if home.join("merged").try_exists()? {
            state.freeze()?;
        }
        let state = Arc::new(Mutex::new(Some(state)));
        let update_lease =
            crate::mcp_launcher::acquire_ghost_view_lease().map_err(io::Error::other)?;
        #[cfg(windows)]
        return volume::mount(state, home, cancel, update_lease).map(|runtime| (runtime, key));
        #[cfg(unix)]
        {
            let (probe, lookup) = crate::vfs::GhostMountProbe::pair()?;
            let path = carrier.join(new_project_id().map_err(io::Error::other)?);
            std::fs::create_dir(&path)?;
            private::ensure_private_dir(&path)?;
            let bare = Dir::open_root(&path)?.identity()?;
            let session = fs::mount(&path, state.clone(), lookup).map_err(|e| {
                let _ = std::fs::remove_dir(&path);
                io::Error::other(format!("Ghost: FUSE-Mount nicht möglich: {e}"))
            })?;
            let mut runtime = Self {
                path,
                receipt,
                bare,
                identity: String::new(),
                state,
                session: Some(session),
                backend: None,
                update_lease: Some(update_lease),
            };
            let mounted = Dir::open_root(&runtime.path)?;
            runtime.identity = mounted.identity()?;
            if !mounted.has_mount_identity() || runtime.identity == runtime.bare {
                return Err(io::Error::other("Keine eindeutige FUSE-Mountkennung"));
            }
            let prefix = runtime
                .path
                .to_str()
                .ok_or_else(|| io::Error::other("Ghost: kein UTF-8-Pfad"))?;
            if prefix.contains('\\') {
                return Err(io::Error::other("Ghost: mehrdeutiger Mountpfad"));
            }
            runtime.backend = Some(Arc::new(probe.bind(mounted, prefix)?));
            epoch::record(
                &runtime.receipt,
                &runtime.path,
                &runtime.bare,
                &runtime.identity,
            )?;
            Ok((runtime, key))
        }
    }

    pub(in crate::project::os) fn path(&self) -> &Path {
        &self.path
    }
    pub(in crate::project::os) fn identity(&self) -> &str {
        &self.identity
    }

    pub(in crate::project::os) fn backend(&self) -> Result<crate::vfs::BackendHandle> {
        #[cfg(windows)]
        return self
            .session
            .as_ref()
            .ok_or_else(|| io::Error::other("Ghost: Sicht abgelöst"))?
            .backend(&self.path, &self.identity);
        #[cfg(unix)]
        self.backend
            .clone()
            .ok_or_else(|| io::Error::other("Ghost: Sicht abgelöst"))
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
        let mut locked = self
            .state
            .lock()
            .map_err(|_| io::Error::other("Ghost: Zustand gesperrt"))?;
        f(locked
            .as_mut()
            .ok_or_else(|| io::Error::other("Ghost: Sicht abgelöst"))?)
    }

    pub(in crate::project::os) fn omitted(&self) -> Result<Vec<String>> {
        self.with(|s| Ok(s.basis().omitted().iter().cloned().collect()))
    }

    pub(in crate::project::os) fn command(
        &self,
        root: &Path,
        spec: ElevatedSpec,
    ) -> Result<ElevatedSpec> {
        #[cfg(unix)]
        return launch::wrap(&self.path, root, spec);
        #[cfg(windows)]
        self.session
            .as_ref()
            .ok_or_else(|| io::Error::other("Ghost getrennt"))?
            .command(&self.path, root, spec)
    }

    pub(in crate::project::os) fn freeze(&self) -> Result<Freeze<'_>> {
        self.with(|s| s.freeze())?;
        Ok(Freeze {
            runtime: self,
            sealed: false,
        })
    }

    // Only delta names enter the three-way comparison. An absent FUSE
    // path without a recorded removal is an error, never a deletion.
    pub(in crate::project::os) fn diff(
        &self,
        mount: &Dir,
        record: &ProjectRecord,
        cancel: &AtomicBool,
    ) -> Result<(Tree, Tree)> {
        let mut policy = Policy::new(record)?;
        let mut base = Tree::default();
        let mut mine = Tree::default();
        let paths = self.with(|s| {
            policy.exclusions = Some(s.basis().exclusions.clone());
            Ok(s.changes())
        })?;
        for path in &paths {
            super::agent::cancelled(cancel)?;
            if policy.classify(path, false) != Class::Source {
                return Err(io::Error::other(format!(
                    "Ghost: nicht freigegebener Pfad {path}"
                )));
            }
            let (old, deleted) = self.with(|s| {
                let b = s.basis();
                if path
                    .match_indices('/')
                    .map(|(i, _)| &path[..i])
                    .chain([path.as_str()])
                    .any(|p| b.omitted().contains(p))
                {
                    return Err(io::Error::other(format!(
                        "{path}: bei Aufnahme ausgelassen"
                    )));
                }
                let old = match b.entries().get(path).cloned() {
                    Some(a) if a.kind == Kind::File => {
                        Some(Stamp::bytes(&b.bytes(path)?, a.perm & 0o111))
                    }
                    Some(_) => return Err(io::Error::other(format!("{path}: Typwechsel"))),
                    None => None,
                };
                Ok((old, s.deleted(path)))
            })?;
            let current = tree::current(mount, path)?;
            if current.is_none() && old.is_some() && !deleted {
                return Err(io::Error::other(format!("Ghost: Löschmarke fehlt: {path}")));
            }
            if let Some(before) = old {
                base.files.insert(path.clone(), before);
            }
            if let Some(after) = current {
                mine.files.insert(path.clone(), after);
            }
        }
        // The caller must not see even a partial set of names until it is
        // safe to read the corresponding originals for status and merge.
        // A second Git pass may read rules through our own mount. Never
        // hold the FUSE state mutex while waiting for these callbacks.
        let check = self.with(|s| Ok(s.basis().rule_check()))?;
        check(mount, &self.path, &paths, cancel)?;
        Ok((base, mine))
    }

    pub(in crate::project::os) fn text(&self, path: &str, stamp: &Stamp) -> Result<Option<String>> {
        if stamp.size > tree::TEXT_LIMIT {
            return Ok(None);
        }
        let data = self.with(|s| s.basis().bytes(path))?;
        if Stamp::bytes(&data, stamp.exec) != *stamp {
            return Err(io::Error::other("Ghost: Basis stimmt nicht mehr"));
        }
        Ok(std::str::from_utf8(&data)
            .ok()
            .filter(|s| !s.contains('\0'))
            .map(str::to_owned))
    }

    pub(in crate::project::os) fn stop(&mut self) -> Result<()> {
        // Revoke authority under the same mutex as every request. An
        // outstanding dirfd or O_PATH pin must not reach a resumed delta.
        let Some(session) = self.session.take() else {
            self.update_lease.take();
            return Ok(());
        };
        self.state.lock().unwrap_or_else(|e| e.into_inner()).take();
        #[cfg(windows)]
        {
            let result = session.finish();
            if result.is_ok() {
                self.update_lease.take();
            }
            return result;
        }
        #[cfg(unix)]
        {
            self.backend.take();
            drop(session);
            if Dir::open_root(&self.path)?.identity()? != self.bare {
                return Err(io::Error::other(
                    "Ghost: Mount noch belegt; Sicht bleibt gespeichert",
                ));
            }
            std::fs::remove_dir(&self.path)?;
            std::fs::remove_file(&self.receipt)?;
            self.update_lease.take();
            Ok(())
        }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

pub(in crate::project::os) struct Freeze<'a> {
    runtime: &'a Runtime,
    sealed: bool,
}
impl Freeze<'_> {
    pub(in crate::project::os) fn seal(&mut self) {
        self.sealed = true;
    }
}
impl Drop for Freeze<'_> {
    fn drop(&mut self) {
        if !self.sealed {
            let _ = self.runtime.with(|s| {
                s.thaw();
                Ok(())
            });
        }
    }
}
