//! One local agent view per stdio session. A pinned working root shadows
//! (does not replace) the previous root. No ambient/global cwd changes.
use super::args::Args;
use super::root_path::{self, RootKind, WorkRoot};
use super::session::Session;
use crate::project::{self, agent::View};
use crate::vfs::{BackendHandle, ConfinedLocalBackend};
use std::ops::Deref;
use std::sync::{Arc, Mutex};

pub(super) struct Binding {
    pub root: Arc<WorkRoot>,
    pub backend: BackendHandle,
    // Release every backend directory pin before dropping the mount.
    pub view: View,
}

impl Binding {
    pub fn new(view: View) -> Result<Self, String> {
        let path = view
            .path()
            .to_str()
            .ok_or("Arbeitsordner ist kein UTF-8-Pfad")?
            .replace('\\', "/");
        let backend = Arc::new(
            ConfinedLocalBackend::open(&path)
                .map_err(|e| format!("Sicht {} nicht einhängbar: {e}", view.id()))?,
        );
        view.verify_work().map_err(|e| e.to_string())?;
        let root = Arc::new(WorkRoot {
            spec: path.clone(),
            kind: RootKind::Local,
            path,
        });
        Ok(Self {
            view,
            root,
            backend,
        })
    }

    pub fn map(&self, spec: &str) -> Result<String, String> {
        self.view.verify_work().map_err(|e| e.to_string())?;
        let spec = spec.trim().replace('\\', "/");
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
        let meta = self.backend.stat(&path).map_err(|e| e.to_string())?;
        if !meta.is_dir || meta.is_symlink {
            return Err("Arbeitsordner muss ein Ordner der Sicht sein".into());
        }
        Ok(path)
    }
}

#[derive(Default)]
pub(super) struct Slot(Mutex<Option<Arc<Binding>>>, std::sync::atomic::AtomicBool);
impl Slot {
    pub fn get(&self) -> Option<Arc<Binding>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    // The exclusive call permit already excludes running jobs and file
    // calls. A direct writer on the FUSE path must be checked separately.
    pub fn disconnect(&self) -> Result<(), String> {
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(b) = slot.as_ref() {
            if !b.view.is_ghost() {
                slot.take();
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
        let Binding {
            view,
            backend,
            root: _,
        } = binding;
        drop(backend);
        view.close().map_err(|e| {
            self.1.store(true, std::sync::atomic::Ordering::Release);
            format!("{e}; MCP neu verbinden und Sicht wiederaufnehmen")
        })
    }

    pub fn set(&self, binding: Option<Binding>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = binding.map(Arc::new);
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

pub(super) fn admit(session: &Arc<Session>, name: &str, args: &Args<'_>) -> Result<Call, String> {
    let gate = session.view_gate.clone();
    let busy = "Sichtwechsel: laufende Aufrufe und Jobs zuerst beenden";
    let permit: Box<dyn Send + Sync> = if name == "project" && view_call(args) {
        let permit = gate.try_write_owned().map_err(|_| busy)?;
        if session.jobs.list().iter().any(|job| job.end().is_none()) {
            return Err(busy.into());
        }
        Box::new(permit)
    } else {
        let permit = gate.try_read_owned().map_err(|_| busy)?;
        if let Some(binding) = session.targets.view.get() {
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
                "shell" | "write" | "edit" | "mkdir" | "remove" | "apply_patch" | "copy"
                | "move" | "replace" => !binding.view.merged().map_err(|e| e.to_string())?,
                _ => false,
            };
            if !allowed {
                return Err(
                    "In dieser Agentensicht nicht verfügbar; zuerst project view_close".into(),
                );
            }
        }
        Box::new(permit)
    };
    if session
        .targets
        .view
        .1
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return Err("Ghost-Sicht unterbrochen; MCP neu verbinden".into());
    }
    Ok(Call {
        session: session.clone(),
        _permit: permit,
    })
}
