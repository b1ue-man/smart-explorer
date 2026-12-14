//! Publishing one file of `apply_patch` whole or not at all, as `write`
//! publishes (`file_write.rs`), wrapped in `GuardedBackend` so every stage,
//! promote and removal executes through handle-bound verification (Tor 2 T2-02).
use super::super::agent_route::Binding;
use super::super::file_tools::etag;
use super::super::project_guard::{LocalBinding, ProjectGuard};
use crate::cli::link_paths::resolve_destination;
use crate::cli::private_file::PrivateFile;
use crate::cli::target::Target;
use crate::cli::tree_guard::DestinationState;
use crate::cli::tree_observer::TreeObserver;
use crate::cli::tree_ops::TreeRequest;
use std::cell::RefCell;
use std::io::Write;
use std::sync::Arc;

/// The state a file must still have when it is published or removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Expect {
    /// It did not exist when the patch was computed.
    Missing,
    /// The file with this etag.
    Etag(String),
}

fn changed(path: &str) -> String {
    format!("{path} changed since the patch was computed (etag mismatch); read it again")
}

/// Publishes `bytes` at `target` if it is still in the state `expect`;
/// returns the new etag.
#[cfg(test)]
pub(super) fn publish(target: &Target, bytes: &[u8], expect: &Expect) -> Result<String, String> {
    publish_guarded(target, bytes, expect, None, None, &ProjectGuard::new(None))
}

/// Guarded variant of [`publish`] that keeps BOTH original and resolved
/// `LocalBinding`s, ensures missing parents under verified handles, and
/// executes stage/promote through [`GuardedBackend`].
pub(super) fn publish_guarded(
    target: &Target,
    bytes: &[u8],
    expect: &Expect,
    binding: Option<&LocalBinding>,
    view_binding: Option<Arc<Binding>>,
    project: &ProjectGuard,
) -> Result<String, String> {
    let resolved = resolve_destination(target)?;
    let destination = resolved.as_ref().unwrap_or(target);
    let mut bindings = Vec::new();
    if let Some(orig) = binding.cloned() {
        if resolved.is_some() {
            let mut res_bound = project.bind_local_path(
                std::path::Path::new(&destination.path),
                crate::project::Change::Entry,
                crate::project::AccessReach::Entry,
            )?;
            res_bound.ensure_parent(project)?;
            bindings.push(orig);
            bindings.push(res_bound);
        } else {
            let mut direct = orig;
            direct.ensure_parent(project)?;
            bindings.push(direct);
        }
    }
    let guarded_dest = project.guard_target(destination, bindings, view_binding)?;
    let (source, mut file) = PrivateFile::create("smart-explorer-mcp-patch-")?;
    file.write_all(bytes)
        .and_then(|()| file.flush())
        .map_err(|error| format!("cannot create a private staging file: {error}"))?;
    drop(file);
    let refused = RefCell::new(None::<String>);
    let check = |state: &DestinationState| -> Result<(), String> {
        let ok = match (state, expect) {
            (DestinationState::Directory(_), _) => {
                return Err(format!("{} is a directory", target.path))
            }
            (DestinationState::Missing, Expect::Missing) => true,
            (DestinationState::File(meta), Expect::Etag(expected)) => etag(meta) == *expected,
            _ => false,
        };
        if ok {
            Ok(())
        } else {
            *refused.borrow_mut() = Some(changed(&target.path));
            Err("changed".to_string())
        }
    };
    let observer = TreeObserver::default();
    let request = TreeRequest {
        resume: false,
        recursive: false,
        force: true,
        expected_root: None,
        destination_check: Some(&check),
        observer: &observer,
    };
    let outcome = source.publish(&*guarded_dest.backend, &guarded_dest.path, &request);
    if let Some(message) = refused.borrow_mut().take() {
        return Err(message);
    }
    outcome?;
    let meta = guarded_dest
        .backend
        .stat(&guarded_dest.path)
        .map_err(|error| format!("written, but cannot read back {}: {error}", target.path))?;
    Ok(etag(&meta))
}

/// Removes the file at `target` through `GuardedBackend` if it still has `expected`.
pub(super) fn remove(
    target: &Target,
    expected: &str,
    binding: Option<&LocalBinding>,
    view_binding: Option<Arc<Binding>>,
    project: &ProjectGuard,
) -> Result<(), String> {
    let guarded =
        project.guard_target(target, binding.cloned().into_iter().collect(), view_binding)?;
    let meta = guarded
        .backend
        .stat(&guarded.path)
        .map_err(|error| format!("cannot read {}: {error}", target.path))?;
    if meta.is_dir || meta.is_symlink || meta.special {
        return Err(format!("{} is not a regular file", target.path));
    }
    if etag(&meta) != expected {
        return Err(changed(&target.path));
    }
    guarded
        .backend
        .remove_file(&guarded.path)
        .map_err(|error| format!("cannot delete {}: {error}", target.path))
}
