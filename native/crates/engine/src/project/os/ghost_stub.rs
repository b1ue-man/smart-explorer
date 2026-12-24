//! A ghost request must never silently open a copy on an unsupported host.
use super::agent::tree::{Stamp, Tree};
#[cfg(not(target_os = "android"))]
use crate::elevate::ElevatedSpec;
use crate::local_access::ConfinedDirectory as Dir;
use crate::project::ProjectRecord;
use std::fs::{File, Metadata};
use std::io::{self, Result};
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn unsupported<T>() -> Result<T> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Ghost-Dateisichten benötigen Linux mit FUSE, Git und bubblewrap",
    ))
}

pub(super) fn recover(_: &Path, _: &Path) -> Result<()> {
    unsupported()
}

pub(super) enum Runtime {}
pub(super) struct Freeze;
impl Freeze {
    pub(super) fn seal(&mut self) {}
}

impl Runtime {
    pub(super) fn moves(
        &self,
    ) -> Result<std::collections::BTreeMap<String, std::collections::BTreeSet<String>>> {
        unsupported()
    }
    pub(super) fn mount(
        _: &ProjectRecord,
        _: &Path,
        _: &Path,
        _: Option<&str>,
        _: &AtomicBool,
    ) -> Result<(Self, String)> {
        unsupported()
    }
    pub(super) fn path(&self) -> &Path {
        match *self {}
    }
    pub(super) fn identity(&self) -> &str {
        match *self {}
    }
    pub(super) fn backend(&self) -> Result<crate::vfs::BackendHandle> {
        match *self {}
    }
    pub(super) fn omitted(&self) -> Result<Vec<String>> {
        unsupported()
    }
    pub(super) fn stop(&mut self) -> Result<()> {
        unsupported()
    }
    #[cfg(not(target_os = "android"))]
    pub(super) fn command(&self, _: &Path, _: ElevatedSpec) -> Result<ElevatedSpec> {
        unsupported()
    }
    pub(super) fn freeze(&self) -> Result<Freeze> {
        unsupported()
    }
    pub(super) fn diff(&self, _: &Dir, _: &ProjectRecord, _: &AtomicBool) -> Result<(Tree, Tree)> {
        unsupported()
    }
    pub(super) fn text(&self, _: &str, _: &Stamp) -> Result<Option<String>> {
        unsupported()
    }
}
pub(super) fn prepare(_: &str, _: &File, _: Option<&File>, _: &Dir, _: u32) -> Result<()> {
    unsupported()
}
pub(super) fn preflight(_: &Dir, _: &str, _: bool) -> Result<()> {
    unsupported()
}
pub(super) fn snapshot(_: &str, _: &File) -> Result<Metadata> {
    unsupported()
}
pub(super) fn check_target(_: &str, _: &Dir, _: &File, _: &Metadata) -> Result<()> {
    unsupported()
}
pub(super) fn make_dir(_: &Dir, _: &std::ffi::OsStr, _: &str) -> Result<Dir> {
    unsupported()
}
