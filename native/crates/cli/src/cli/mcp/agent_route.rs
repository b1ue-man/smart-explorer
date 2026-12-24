//! One local agent view per stdio session. A verified working root shadows
//! (does not replace) the previous root. No ambient/global cwd changes.
use super::args::Args;
use super::root_path::{self, RootKind, WorkRoot};
use super::session::Session;
use crate::project::{self, agent::View};
use crate::vfs::BackendHandle;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub(super) struct Binding {
    pub root: Arc<WorkRoot>,
    pinned: Option<BackendHandle>,
    // Release every backend directory pin before dropping the mount.
    pub view: View,
}

impl Binding {
    fn open_backend(view: &View) -> Result<BackendHandle, String> {
        view.work_backend()
            .map_err(|e| format!("Sicht {} nicht einhängbar: {e}", view.id()))
    }

    pub fn backend(&self) -> Result<BackendHandle, String> {
        match &self.pinned {
            Some(backend) => Ok(backend.clone()),
            None => Self::open_backend(&self.view),
        }
    }

    pub fn new(view: View) -> Result<Self, String> {
        let path = view
            .path()
            .to_str()
            .ok_or("Arbeitsordner ist kein UTF-8-Pfad")?
            .replace('\\', "/");
        // Dokany is hosted by this process. Keep its verified directory
        // handles on the resolved operation, not on the idle MCP session.
        let backend = Self::open_backend(&view)?;
        let per_operation = cfg!(windows) && view.is_ghost();
        let pinned = (!per_operation).then_some(backend);
        let root = Arc::new(WorkRoot {
            spec: path.clone(),
            kind: RootKind::Local,
            path,
        });
        Ok(Self { view, root, pinned })
    }

    pub fn map(&self, spec: &str) -> Result<String, String> {
        self.view.verify_work().map_err(|e| e.to_string())?;
        if !spec.is_empty() && spec.trim().is_empty() {
            return Err("a target path must not be blank".into());
        }
        let spec = spec.replace('\\', "/");
        let record = self.view.project();
        let outside = "Ziel außerhalb der lokalen Agentensicht";
        let relative = if project::is_project_locator(&spec) {
            let at = project::parse_locator(&spec)?;
            if (at.project != record.id && at.project != record.name)
                || at
                    .device
                    .as_deref()
                    .is_some_and(|s| s != project::THIS_DEVICE)
            {
                return Err(outside.into());
            }
            at.path
        } else if root_path::is_relative(&spec) {
            spec
        } else {
            let project = record.root.replace('\\', "/");
            let mapped = [self.root.path.as_str(), project.as_str()]
                .into_iter()
                .find_map(|s| {
                    let base = s.trim_end_matches('/');
                    #[cfg(windows)]
                    {
                        use crate::mount::windows_ordinal_key as key;
                        let mut parts = spec.split('/');
                        for segment in base.split('/') {
                            if key(parts.next()?) != key(segment) {
                                return None;
                            }
                        }
                        Some(parts.collect::<Vec<_>>().join("/"))
                    }
                    #[cfg(not(windows))]
                    if spec == base {
                        Some(String::new())
                    } else {
                        spec.strip_prefix(base)?
                            .strip_prefix('/')
                            .map(str::to_owned)
                    }
                })
                .ok_or(outside)?;
            mapped
        };
        let rel = root_path::normalize_relative(&relative, &self.root.spec)?;
        if rel.contains(':') || rel.split('/').any(|s| s.ends_with(['.', ' '])) {
            return Err(outside.into());
        }
        Ok(root_path::join_spec(&self.root.path, &rel))
    }

    /// Map cwd through the same confined backend as file tools. Ghost
    /// shells translate it to the private namespace only at launch.
    pub fn cwd(&self, spec: &str) -> Result<String, String> {
        let path = self.map(spec)?;
        let meta = self.backend()?.stat(&path).map_err(|e| e.to_string())?;
        if !meta.is_dir || meta.is_symlink {
            return Err("Arbeitsordner muss ein Ordner der Sicht sein".into());
        }
        Ok(path)
    }
}

/// Capture at call entry, without pinning a mount or waiting for a close.
/// A view ID (or None) alone cannot detect close/resume or open/close.
#[derive(PartialEq, Eq)]
pub(super) struct Generation(u64);

#[derive(Default)]
pub(super) struct Slot {
    binding: Mutex<Option<Arc<Binding>>>,
    generation: AtomicU64,
    interrupted: AtomicBool,
}

impl Slot {
    pub(super) fn generation(&self) -> Generation {
        Generation(self.generation.load(Ordering::Acquire))
    }

    pub(super) fn generation_u64(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    // Publish only after the transition, still under the exclusive permit.
    fn changed(&self) {
        if self.generation.fetch_add(1, Ordering::Release) == u64::MAX {
            // Never admit a ticket from a previous cycle.
            self.interrupted.store(true, Ordering::Release);
        }
    }

    pub fn get(&self) -> Option<Arc<Binding>> {
        self.binding
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
    // The exclusive call permit already excludes running jobs and file
    // calls. A direct writer on the FUSE path must be checked separately.
    pub fn disconnect(&self) -> Result<(), String> {
        let mut slot = self.binding.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = slot.as_ref() {
            if !b.view.is_ghost() {
                slot.take();
                self.changed();
                return Ok(());
            }
            if Arc::strong_count(b) != 1 {
                return Err("Sicht noch belegt".into());
            }
            b.view.prepare_close().map_err(|e| e.to_string())?;
        }
        let Some(binding) = slot.take() else {
            return Err("Keine Sicht".into());
        };
        let binding = Arc::try_unwrap(binding).map_err(|b| {
            *slot = Some(b);
            "Sicht noch belegt"
        })?;
        let Binding { view, pinned, .. } = binding;
        drop(pinned);
        let result = view.close().map_err(|e| {
            self.interrupted.store(true, Ordering::Release);
            format!("{e}; MCP neu verbinden und Sicht wiederaufnehmen")
        });
        self.changed();
        result
    }

    pub fn set(&self, binding: Option<Binding>) {
        let mut slot = self.binding.lock().unwrap_or_else(|e| e.into_inner());
        *slot = binding.map(Arc::new);
        self.changed();
    }
}

pub(super) fn view_call(args: &Args<'_>) -> bool {
    args.value("action")
        .and_then(|v| v.as_str())
        .is_some_and(|s| s.starts_with("view_"))
}

// Moved into the blocking operation, so cancelling its RPC does not drop
// the gate before the actual file operation or background job handoff.
pub(super) struct Call {
    session: Arc<Session>,
    _permit: Box<dyn Send + Sync>,
}
impl Deref for Call {
    type Target = Session;
    fn deref(&self) -> &Session {
        &self.session
    }
}

const BUSY: &str = "Sichtwechsel: laufende Aufrufe und Jobs zuerst beenden";

fn permit(
    gate: Arc<tokio::sync::RwLock<()>>,
    slot: &Slot,
    entered: Generation,
    exclusive: bool,
) -> Result<Box<dyn Send + Sync>, String> {
    let permit: Box<dyn Send + Sync> = if exclusive {
        Box::new(gate.try_write_owned().map_err(|_| BUSY)?)
    } else {
        Box::new(gate.try_read_owned().map_err(|_| BUSY)?)
    };
    // Masks and runtime negotiation ran without the permit. Check under it
    // before consulting the binding, and retain it through the worker handoff.
    if slot.interrupted.load(Ordering::Acquire) || slot.binding.is_poisoned() {
        return Err("Ghost-Sicht unterbrochen; MCP neu verbinden".into());
    }
    if entered != slot.generation() {
        return Err("Sichtwechsel während des Aufrufs; aktive Agentensicht prüfen".into());
    }
    Ok(permit)
}

pub(super) fn admit(
    session: &Arc<Session>,
    entered: Generation,
    name: &str,
    args: &Args<'_>,
) -> Result<Call, String> {
    let slot = &session.targets.view;
    let exclusive = name == "project" && view_call(args);
    let permit = permit(session.view_gate.clone(), slot, entered, exclusive)?;
    if exclusive {
        if session.jobs.list().iter().any(|job| job.end().is_none()) {
            return Err(BUSY.into());
        }
    } else if let Some(binding) = slot.get() {
        if name == "shell" && !binding.view.is_ghost() {
            // Refuse the common mistake of pasting the absolute original
            // path into a command. Not an interpreter or a sandbox.
            let key = |s: &str| s.replace('\\', "/").to_lowercase();
            let original = key(&binding.view.project().root);
            for field in ["command", "argv", "env", "stdin"] {
                if args.value(field).is_some_and(|v| {
                    key(&v.to_string().replace("\\\\", "/"))
                        .contains(original.trim_end_matches('/'))
                }) {
                    return Err(
                        "Shell nennt den Originalpfad; relativ zu work_path arbeiten".into(),
                    );
                }
            }
        }
        let allowed = match name {
            "job_status" | "job_cancel" | "job_input" | "status" | "list" | "stat" | "read"
            | "grep" | "search" => true,
            "root" => args.opt_string("action")?.as_deref().unwrap_or("show") == "show",
            "project" => matches!(args.string("action")?.as_str(), "status" | "list" | "wait"),
            "shell" | "write" | "edit" | "mkdir" | "remove" | "apply_patch" | "copy" | "move"
            | "replace" => !binding.view.merged().map_err(|e| e.to_string())?,
            _ => false,
        };
        if !allowed {
            return Err("In dieser Agentensicht nicht verfügbar; zuerst project view_close".into());
        }
    }
    Ok(Call {
        session: session.clone(),
        _permit: permit,
    })
}

#[test]
fn agent_view_task_generation_changes_before_admission() {
    // Split precisely at the two sides of the await. A view change may
    // complete even when, afterwards, the slot looks exactly as before.
    let slot = Slot::default();
    let gate = Arc::default();
    for transitions in [1, 2] {
        let read = slot.generation();
        let write = slot.generation();
        for _ in 0..transitions {
            let _guard = permit(Arc::clone(&gate), &slot, slot.generation(), true).unwrap();
            slot.set(None);
        }
        for (ticket, exclusive) in [(read, false), (write, true)] {
            let failure = permit(gate.clone(), &slot, ticket, exclusive)
                .err()
                .unwrap();
            assert!(failure.contains("Sichtwechsel während"));
        }
        let _ongoing = permit(gate.clone(), &slot, slot.generation(), false).unwrap();
        assert!(permit(gate.clone(), &slot, slot.generation(), false).is_ok());
        assert!(permit(gate.clone(), &slot, slot.generation(), true).is_err());
    }
}
