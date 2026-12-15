//! A view tracks regular files. Do not equate errors, links, or excluded
//! subtrees with deletions. All data I/O is relative to retained handles.
use super::{cancelled, platform, Dir, ProjectRecord};
use crate::project::{within, ProjectRules};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::sync::atomic::AtomicBool;

pub(in crate::project::os) const TEXT_LIMIT: u64 = 2 * 1024 * 1024;
const MAX_ENTRIES: usize = 250_000;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(in crate::project::os) struct Stamp {
    pub hash: String,
    pub size: u64,
    pub exec: u32,
}

impl Stamp {
    pub fn read(mut file: File) -> io::Result<Self> {
        let exec = platform::executable(&file.metadata()?);
        let mut digest = Sha256::new();
        let size = io::copy(&mut file, &mut digest)?;
        Ok(Self {
            hash: format!("{:x}", digest.finalize()),
            size,
            exec,
        })
    }

    pub fn bytes(data: &[u8], exec: u32) -> Self {
        Self {
            hash: format!("{:x}", Sha256::digest(data)),
            size: data.len() as u64,
            exec,
        }
    }
}

#[derive(Default, Eq, PartialEq, Serialize, Deserialize)]
pub(in crate::project::os) struct Tree {
    pub files: BTreeMap<String, Stamp>,
    pub omitted: BTreeSet<String>,
}

pub(in crate::project::os) fn component(s: &str) -> io::Result<()> {
    if s.is_empty()
        || matches!(s, "." | "..")
        || s.contains([':', '/', '\\', '\0'])
        || s.ends_with(['.', ' '])
        || s.trim() != s
    {
        return Err(io::Error::other(format!(
            "Nicht eindeutig adressierbarer Name: {s:?}"
        )));
    }
    Ok(())
}

pub(super) fn parent<'a>(root: &Dir, path: &'a str, create: bool) -> io::Result<(Dir, &'a OsStr)> {
    publishing_parent(root, path, create, false)
}

pub(super) fn publishing_parent<'a>(
    root: &Dir,
    path: &'a str,
    create: bool,
    ghost: bool,
) -> io::Result<(Dir, &'a OsStr)> {
    let mut parts = path.split('/').peekable();
    let mut dir = root.clone();
    let mut walked = 0;
    while let Some(part) = parts.next() {
        component(part)?;
        let name = OsStr::new(part);
        if parts.peek().is_none() {
            return Ok((dir, name));
        }
        walked += part.len() + usize::from(walked != 0);
        dir = match dir.child(name) {
            Err(e) if create && e.kind() == io::ErrorKind::NotFound => {
                if ghost {
                    super::ghost::make_dir(&dir, name, &path[..walked])?
                } else {
                    dir.create_dir(name)?
                }
            }
            other => other?,
        };
    }
    Err(io::Error::other("Dateiname fehlt"))
}

pub(in crate::project::os) fn open(root: &Dir, path: &str) -> io::Result<File> {
    let (dir, name) = parent(root, path, false)?;
    dir.open_file(name, false, false, false, false)
}

pub(super) fn require_absent(root: &Dir, path: &str) -> io::Result<()> {
    match parent(root, path, false).and_then(|(dir, name)| dir.entry(name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(io::Error::other(format!(
            "{path}: anderer Eintrag statt Datei, keine Löschung"
        ))),
    }
}

pub(in crate::project::os) fn current(root: &Dir, path: &str) -> io::Result<Option<Stamp>> {
    match open(root, path) {
        Ok(file) => Stamp::read(file).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(super) fn text(root: &Dir, path: &str, stamp: &Stamp) -> io::Result<Option<String>> {
    if stamp.size > TEXT_LIMIT {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    open(root, path)?
        .take(TEXT_LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if Stamp::bytes(&bytes, stamp.exec) != *stamp {
        return Err(io::Error::other(format!(
            "{path}: Inhalt inzwischen geändert"
        )));
    }
    Ok(String::from_utf8(bytes).ok().filter(|s| !s.contains('\0')))
}

pub(in crate::project::os) struct Filter {
    global: ProjectRules,
    folders: Vec<(String, ProjectRules)>,
}
impl Filter {
    pub(in crate::project::os) fn new(record: &ProjectRecord) -> Result<Self, String> {
        let shared = record.shared.as_ref().ok_or("Projektdefinition fehlt")?;
        if shared.dissolved || shared.id != record.id {
            return Err("Projekt nicht mehr gültig".into());
        }
        let fixed = crate::masks::host_setting_tails();
        let mut folders = Vec::new();
        for folder in record.work_folders().iter().filter(|s| s.as_str() != ".") {
            folders.push((
                folder.clone(),
                ProjectRules::compile_in(&shared.rules, fixed, folder)?,
            ));
        }
        Ok(Self {
            global: ProjectRules::compile(&shared.rules, fixed)?,
            folders,
        })
    }

    pub(in crate::project::os) fn keep(&self, path: &str, directory: bool) -> bool {
        let fold = platform::fold_case();
        let mut rules = &self.global;
        let mut rel = path;
        for (folder, local) in &self.folders {
            if directory && within(folder, path, fold) {
                return true;
            }
            if within(path, folder, fold) {
                rules = local;
                rel = path
                    .splitn(folder.split('/').count() + 1, '/')
                    .nth(folder.split('/').count())
                    .unwrap_or("");
                break;
            }
        }
        !rules.excludes(rel, directory) || (directory && rules.enters(rel))
    }
}

struct Scan<'a> {
    filter: Filter,
    tree: Tree,
    seen: usize,
    cancel: &'a AtomicBool,
}

pub(super) fn scan(
    record: &ProjectRecord,
    source: &Dir,
    copy: Option<(&Dir, &Dir)>,
    cancel: &AtomicBool,
) -> io::Result<Tree> {
    let mut scan = Scan {
        filter: Filter::new(record).map_err(io::Error::other)?,
        tree: Tree::default(),
        seen: 0,
        cancel,
    };
    scan.walk(source, "", copy, 0)?;
    Ok(scan.tree)
}

impl Scan<'_> {
    fn walk(
        &mut self,
        dir: &Dir,
        prefix: &str,
        copy: Option<(&Dir, &Dir)>,
        depth: usize,
    ) -> io::Result<()> {
        if depth > 128 {
            return Err(io::Error::other("Zu tiefer Projektbaum"));
        }
        for item in dir.list()? {
            cancelled(self.cancel)?;
            self.seen += 1;
            if self.seen > MAX_ENTRIES {
                return Err(io::Error::other("Zu viele Einträge für eine Agentensicht"));
            }
            let item = item?;
            let name = item
                .name
                .to_str()
                .ok_or_else(|| io::Error::other("Nicht-UTF-8-Dateiname"))?;
            component(name)?;
            let path = format!("{prefix}{name}");
            let key = path.to_lowercase();
            if name.eq_ignore_ascii_case(".git")
                || name.eq_ignore_ascii_case(".se-project")
                || crate::masks::host_setting_tails()
                    .iter()
                    .any(|tail| key == *tail || key.ends_with(&format!("/{tail}")))
            {
                continue;
            }
            let entry = dir.entry(&item.name)?;
            let meta = entry.metadata()?;
            if !self.filter.keep(&path, meta.is_dir()) {
                continue;
            }
            let class = crate::local_access::classify_open_file(&entry)?;
            if class.link_like || class.special || !(meta.is_dir() || meta.is_file()) {
                self.tree.omitted.insert(path);
            } else if meta.is_dir() {
                let child = dir.child(&item.name)?;
                let sub = match copy {
                    Some((work, base)) => {
                        Some((work.create_dir(&item.name)?, base.create_dir(&item.name)?))
                    }
                    None => None,
                };
                self.walk(
                    &child,
                    &format!("{path}/"),
                    sub.as_ref().map(|(a, b)| (a, b)),
                    depth + 1,
                )?;
            } else {
                let mut file = dir.open_file(&item.name, false, false, false, false)?;
                let stamp = if let Some((work, base)) = copy {
                    let mut out = work.open_file(&item.name, true, true, false, true)?;
                    io::copy(&mut file, &mut out)?;
                    platform::set_mode(&out, &out.metadata()?, platform::executable(&meta))?;
                    out.sync_all()?;
                    drop(out);
                    let read = || work.open_file(&item.name, false, false, false, false);
                    let stamp = Stamp::read(read()?)?;
                    if stamp.size <= TEXT_LIMIT {
                        let mut saved = base.open_file(&item.name, true, true, false, true)?;
                        io::copy(&mut read()?, &mut saved)?;
                        saved.sync_all()?;
                    }
                    stamp
                } else {
                    Stamp::read(file)?
                };
                self.tree.files.insert(path, stamp);
            }
        }
        // Make the copied children durable before the resumable index.
        // Lost entries could otherwise look like edits after a hard crash.
        if let Some((work, base)) = copy {
            platform::flush_parent(work)?;
            platform::flush_parent(base)?;
        }
        Ok(())
    }
}
