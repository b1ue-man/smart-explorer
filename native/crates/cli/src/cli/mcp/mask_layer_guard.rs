//! Smart Explorer's own data while a mask list is active (plan 2026-11-28,
//! S1 hardening K3): the se app data (mask store, sessions, settings) and the
//! agent hosts' configuration (hooks, managed settings) are out of reach of
//! the agent's se tools, so an agent cannot weaken the lock or read the store
//! through se itself. `engine::masks::guarded_paths` names these places.
//!
//! - The file tools refuse a target inside a guarded place
//!   ([`Reach::Entry`]); `remove`, `copy` and `move` also refuse a target
//!   that contains one ([`Reach::Tree`]), because they act on everything
//!   below it.
//! - Reading tools (`read`, `list`, `stat`, `root`: [`Reach::Look`];
//!   `grep`, `search`: [`Reach::LookTree`]) are refused only at se's own
//!   data and programs; the agent hosts' configuration is read like any
//!   other folder, masked (user 2026-11-30).
//! - The `se` tool refuses commands that name a guarded place, `se masks`
//!   (lists are changed only by the user, at a terminal or in the desktop
//!   app; the agent uses the `masks` tool), the internal elevated helper and
//!   removing the agent plugin.
//!
//! Paths are compared after resolving links of their existing part and
//! without regard to case on every system (a variant in case is refused
//! rather than let through). Without an active list nothing is refused, as
//! before. A project target (`project://`, or the project view of a local
//! path) is checked at its path in this device's own folder (`local_path`,
//! plan 2026-12-08-project-sync C2, B2-03), exactly like that local path;
//! another device's version has none and stays with the rule of non-local
//! backends. The tool `project` has its local folders and files checked
//! the same way before it runs ([`guard_path`], `project_tool.rs`).
use super::session::Session;
use super::targets::Resolved;
use crate::masks::MaskSet;
use std::path::{Path, PathBuf};

/// What a tool does with its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// Changes the target itself (write, edit, apply_patch, mkdir).
    Entry,
    /// Changes the target and everything below it (remove, copy, move,
    /// replace).
    Tree,
    /// Reads the target itself (list, stat, read, root).
    Look,
    /// Reads the target and everything below it (grep, search).
    LookTree,
}

/// [`guard`] with the session's active lists.
pub(super) fn check(session: &Session, target: &Resolved, reach: Reach) -> Result<(), String> {
    guard(&*session.masks.set()?, target, reach)
}

/// Refuses `target` when it touches a guarded place while `set` is active.
pub(super) fn guard(set: &MaskSet, target: &Resolved, reach: Reach) -> Result<(), String> {
    if set.is_empty() {
        return Ok(());
    }
    let local = match target.local_path.as_deref() {
        Some(path) => path,
        None if target.backend.is_local() => target.path.as_str(),
        None => return Ok(()),
    };
    guard_path(set, &target.spec, Path::new(local), reach)
}

/// Refuses the local `path`, named `spec` in the refusal, when it touches a
/// guarded place while `set` is active: the local path of a tool's target,
/// or a folder or file the tool `project` names (plan
/// 2026-12-08-project-sync, review finding R3-N-05).
pub(super) fn guard_path(
    set: &MaskSet,
    spec: &str,
    path: &Path,
    reach: Reach,
) -> Result<(), String> {
    if set.is_empty() {
        return Ok(());
    }
    let (places, what) = match reach {
        Reach::Look | Reach::LookTree => (
            crate::masks::read_guarded_paths(),
            "Smart Explorer's own data or programs",
        ),
        Reach::Entry | Reach::Tree => (
            crate::masks::guarded_paths(),
            "Smart Explorer's own data or programs or an agent host's configuration",
        ),
    };
    guard_local(&places, path, reach).map_err(|place| {
        format!(
            "{spec} {} {what} ({}); se tools leave these alone while a mask list is active",
            if place.within {
                "is inside"
            } else {
                "contains"
            },
            place.path.display()
        )
    })
}

/// The guarded place a path touches.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Touched {
    pub(super) path: PathBuf,
    /// The path is inside the place (else it contains the place).
    pub(super) within: bool,
}

pub(super) fn guard_local(guarded: &[PathBuf], path: &Path, reach: Reach) -> Result<(), Touched> {
    let candidate = key(&effective(path));
    for place in guarded {
        let base = key(&effective(place));
        if base.is_empty() {
            continue;
        }
        if starts_with(&candidate, &base) {
            return Err(Touched {
                path: place.clone(),
                within: true,
            });
        }
        if matches!(reach, Reach::Tree | Reach::LookTree) && starts_with(&base, &candidate) {
            return Err(Touched {
                path: place.clone(),
                within: false,
            });
        }
    }
    Ok(())
}

/// The path with links of its existing part resolved; the missing rest (a
/// file about to be written) is appended as written.
fn effective(path: &Path) -> PathBuf {
    let mut missing = Vec::new();
    let mut current = path.to_path_buf();
    loop {
        if let Ok(real) = std::fs::canonicalize(&current) {
            let mut real = real;
            for name in missing.iter().rev() {
                real.push(name);
            }
            return real;
        }
        match (current.parent(), current.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name.to_os_string());
                current = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// Components compared without regard to case.
fn key(path: &Path) -> Vec<String> {
    path.components()
        .filter(|component| !matches!(component, std::path::Component::CurDir))
        .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

fn starts_with(path: &[String], base: &[String]) -> bool {
    path.len() >= base.len() && path[..base.len()] == *base
}

/// Why the `se` tool refuses `arguments`, if it does.
pub(super) fn cli_refusal(set: &MaskSet, arguments: &[String]) -> Option<String> {
    let help = arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h");
    let words: Vec<&str> = arguments
        .iter()
        .map(String::as_str)
        .filter(|argument| !argument.starts_with('-'))
        .collect();
    match words.as_slice() {
        ["masks", ..] if !help => {
            return Some(
                "`se masks` is for the user at a terminal or in the desktop app; list mask lists and add lists, entries and guarded folders with the `masks` tool".into(),
            )
        }
        ["project","view-run",..] => {
            return Some("Use project view_ghost, then shell in the bound MCP session".into())
        }
        ["elevated", ..] => {
            return Some("`se elevated` is an internal helper of the `shell` tool".into())
        }
        _ => {}
    }
    if set.is_empty() {
        return None;
    }
    if matches!(
        words.as_slice(),
        ["plugin", "uninstall" | "retire-installation", ..]
    ) {
        return Some(
            "removing the agent plugin is refused while a mask list is active; the user can run `se plugin uninstall` in a terminal".into(),
        );
    }
    arguments
        .iter()
        .any(|argument| crate::masks::refers_to_guarded(argument).is_some())
        .then(|| {
            "this command names Smart Explorer's own data or programs or an agent host's configuration, which se tools leave alone while a mask list is active".into()
        })
}

/// Project targets (plan 2026-12-08-project-sync M3): the mask guard at the
/// local path, the view only for `ls`/`stat`/`cat` and `list`/`stat`/`read`.
#[cfg(test)]
mod project_tests {
    use super::{guard, Reach};
    use crate::cli::mcp::mask_layer::MaskLayer;
    use crate::cli::mcp::targets::Targets;
    use crate::cli::target;
    use crate::masks::{Actor, MaskSet, MaskStore, NewEntry};
    use crate::project::test_views::{self, TestViews};
    use crate::project::{DeviceSource, ProjectRecord, ProjectStore, Reach as DeviceReach, Role};
    use crate::share::OperationOrigin;
    use crate::vfs::{Backend, LocalBackend, Scheme};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    const PROJECT: &str = "0123456789abcdef0123456789abc3c1";

    /// A store with one enabled list: the mask lock is active.
    fn active_layer() -> (tempfile::TempDir, Arc<MaskLayer>) {
        let dir = tempfile::tempdir().unwrap();
        let store = MaskStore::open_at(dir.path(), [7u8; 32]).unwrap();
        let list = store.create_list(Actor::Gui, "Projekt").unwrap();
        let entries = vec![NewEntry::literal("Geheimprojekt").with_label("Projekt")];
        store.add_entries(Actor::Gui, list, entries).unwrap();
        (dir, Arc::new(MaskLayer::with_store(store)))
    }

    /// The project `demo` with its folder at `root`, seen with `devices`.
    fn views(dir: &Path, root: &Path, devices: Vec<DeviceSource>) -> TestViews {
        let store = ProjectStore::at(dir.join("projects"));
        let record = ProjectRecord {
            id: PROJECT.into(),
            name: "demo".into(),
            root: root.to_string_lossy().into_owned(),
            role: Role::Hub,
            hub_device_id: "hub-id".into(),
            members: Vec::new(),
            shared: None,
            protection: Default::default(),
        };
        store.save(&record).unwrap();
        TestViews {
            store,
            devices,
            cache_dir: dir.join("cache"),
            limit: Duration::from_secs(3),
            check: None,
        }
    }

    /// This device's folder `own/src/main.rs` and a laptop that alone holds
    /// `src/remote.rs`.
    fn two_folders(dir: &Path) -> (PathBuf, DeviceSource) {
        let (own, laptop) = (dir.join("own"), dir.join("laptop"));
        std::fs::create_dir_all(own.join("src")).unwrap();
        std::fs::create_dir_all(laptop.join("src")).unwrap();
        std::fs::write(own.join("src").join("main.rs"), "fn main() {}").unwrap();
        std::fs::write(laptop.join("src").join("remote.rs"), "// remote").unwrap();
        let root = laptop.to_string_lossy().into_owned();
        let device = DeviceSource {
            device_id: "laptop-id".into(),
            label: "Laptop".into(),
            reach: DeviceReach::Open(Arc::new(LocalBackend::new(&root)), root),
        };
        (own, device)
    }

    fn names(backend: &dyn Backend, path: &str) -> Vec<String> {
        let mut names: Vec<String> = backend
            .list_dir(path)
            .unwrap()
            .into_iter()
            .map(|meta| meta.name)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn project_sync_task_mask_guard_checks_project_targets_at_their_local_path() {
        let (_masks, layer) = active_layer();
        let set = layer.set().unwrap();
        // A project folder whose `.claude/settings.json` is guarded: the
        // folder that holds the guarded `.claude`, else se's app data.
        let root = crate::masks::guarded_paths()
            .iter()
            .find(|place| place.file_name().is_some_and(|name| name == ".claude"))
            .and_then(|place| place.parent().map(Path::to_path_buf))
            .unwrap_or_else(crate::support_dirs::app_data_dir);
        let settings = root.join(".claude").join("settings.json");
        let dir = tempfile::tempdir().unwrap();
        test_views::with(views(dir.path(), &root, Vec::new()), || {
            let targets = Targets::default();
            // MCP `write` on the local path, as without a project.
            let local = targets.resolve(&settings.to_string_lossy()).unwrap();
            let refused = guard(&set, &local, Reach::Entry).unwrap_err();
            assert!(refused.contains("leave these alone"), "{refused}");
            // The same file through `project://` is refused the same way.
            let view = targets
                .resolve("project://demo/.claude/settings.json")
                .unwrap();
            assert!(!view.backend.is_local());
            let checked = view.local_path.as_deref().map(Path::new);
            assert_eq!(checked, Some(settings.as_path()));
            let refused = guard(&set, &view, Reach::Entry).unwrap_err();
            assert!(refused.contains("leave these alone"), "{refused}");
            assert!(guard(&set, &view, Reach::Tree).is_err());
            // Without an active list nothing is refused, as before.
            assert!(guard(&MaskSet::empty(), &view, Reach::Entry).is_ok());
        });
    }

    #[test]
    fn project_sync_task_ls_in_a_project_folder_lists_remote_files() {
        let dir = tempfile::tempdir().unwrap();
        let (own, device) = two_folders(dir.path());
        test_views::with(views(dir.path(), &own, vec![device]), || {
            let src = own.join("src").to_string_lossy().into_owned();
            // `se ls`, `se stat`, `se cat`.
            let listed = target::resolve_view(&src, OperationOrigin::User).unwrap();
            assert_eq!(listed.backend.scheme(), Scheme::Project);
            let local = listed.local_path.as_deref().map(Path::new);
            assert_eq!(local, Some(Path::new(&src)));
            let shown = names(&*listed.backend, &listed.path);
            assert_eq!(shown, ["main.rs", "remote.rs"]);
            // The JSON's `devices` and `differs` come from the merged listing.
            let merged = crate::project::merged_listing(&listed.backend, &listed.path)
                .unwrap()
                .unwrap();
            let remote = merged.entry("remote.rs").unwrap();
            assert_eq!(remote.devices, ["Laptop"]);
            assert!(!remote.differs);
            // MCP `list`, `stat`, `read`.
            let targets = Targets::default();
            let resolved = targets.resolve_view(&src).unwrap();
            let file = format!("{}/remote.rs", resolved.path);
            assert_eq!(resolved.backend.stat(&file).unwrap().size, 9);
        });
    }

    #[test]
    fn project_sync_task_grep_in_a_project_folder_stays_local() {
        let dir = tempfile::tempdir().unwrap();
        let (own, device) = two_folders(dir.path());
        test_views::with(views(dir.path(), &own, vec![device]), || {
            let src = own.join("src").to_string_lossy().into_owned();
            // `se grep`, `se search`, copies and writes resolve the path itself.
            let plain = target::resolve(&src, OperationOrigin::User).unwrap();
            assert!(plain.backend.is_local());
            assert!(plain.local_path.is_none());
            assert_eq!(names(&*plain.backend, &plain.path), ["main.rs"]);
            // MCP `grep`, `search`, `write` and the other tools as well.
            let resolved = Targets::default().resolve(&src).unwrap();
            assert!(resolved.backend.is_local());
            assert_eq!(names(&*resolved.backend, &resolved.path), ["main.rs"]);
            // Outside every project the view is the local path.
            let outside = dir.path().join("laptop").to_string_lossy().into_owned();
            let listed = target::resolve_view(&outside, OperationOrigin::User).unwrap();
            assert!(listed.backend.is_local());
        });
    }
}
