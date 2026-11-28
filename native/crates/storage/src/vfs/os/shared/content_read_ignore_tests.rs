//! Ignore files of a search that reads through a backend (FTP/FTPS, WebDAV,
//! SMB, Google Drive, SFTP without agent, an agent without
//! `content_search_ignore_v1`): the folders above the search root up to the
//! top of the backend, and a `.git` file's repository, are read through the
//! backend as git reads them; without the flag nothing changes.
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use crate::agent_proto::{ContentEvent, ContentQuery, ContentSummary};
use crate::vfs::{content_search, Backend, Scheme, VfsMeta, VfsResult};

/// Files in memory; folders implied. `own_search` answers like an agent
/// without `content_search_ignore_v1`: not offered with the flag.
struct Served {
    files: BTreeMap<String, Vec<u8>>,
    listed: Mutex<Vec<String>>,
    own_search: bool,
}

impl Served {
    fn new(files: &[(&str, &str)], own_search: bool) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, text)| (path.to_string(), text.as_bytes().to_vec()))
                .collect(),
            listed: Mutex::new(Vec::new()),
            own_search,
        }
    }
}

fn unsupported<T>() -> VfsResult<T> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

impl Backend for Served {
    fn scheme(&self) -> Scheme {
        Scheme::Ftp
    }

    fn root_display(&self) -> String {
        "/".into()
    }

    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.listed.lock().unwrap().push(path.to_string());
        let prefix = format!("{}/", path.trim_end_matches('/'));
        let mut entries: BTreeMap<String, VfsMeta> = BTreeMap::new();
        for (file, content) in &self.files {
            let Some(rest) = file.strip_prefix(&prefix) else {
                continue;
            };
            let (name, is_dir) = match rest.split_once('/') {
                Some((folder, _)) => (folder, true),
                None => (rest, false),
            };
            entries.insert(
                name.to_string(),
                VfsMeta {
                    name: name.to_string(),
                    is_dir,
                    size: content.len() as u64,
                    ..VfsMeta::default()
                },
            );
        }
        if entries.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, path.to_string()));
        }
        Ok(entries.into_values().collect())
    }

    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        let name = path.rsplit('/').next().unwrap_or_default().to_string();
        Ok(VfsMeta {
            is_dir: !self.files.contains_key(path),
            name,
            ..VfsMeta::default()
        })
    }

    fn open_read(&self, path: &str) -> VfsResult<Box<dyn Read + Send>> {
        let content = self
            .files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        Ok(Box::new(io::Cursor::new(content)))
    }

    fn open_write(&self, _path: &str) -> VfsResult<Box<dyn Write + Send>> {
        unsupported()
    }

    fn rename(&self, _src: &str, _dst: &str) -> VfsResult<()> {
        unsupported()
    }

    fn remove_file(&self, _path: &str) -> VfsResult<()> {
        unsupported()
    }

    fn remove_dir(&self, _path: &str) -> VfsResult<()> {
        unsupported()
    }

    fn mkdir_all(&self, _path: &str) -> VfsResult<()> {
        unsupported()
    }

    fn supports_content_search(&self) -> bool {
        self.own_search
    }

    fn content_search(
        &self,
        _root: &str,
        query: &ContentQuery,
        _tx: crossbeam_channel::Sender<ContentEvent>,
        _cancel: &AtomicBool,
    ) -> VfsResult<Option<ContentSummary>> {
        if !self.own_search || query.respect_ignore_files {
            return Ok(None);
        }
        Ok(Some(ContentSummary::default()))
    }
}

fn hit_files(backend: &dyn Backend, root: &str, ignore: bool) -> Vec<String> {
    let mut query = ContentQuery::text("needle");
    query.respect_ignore_files = ignore;
    let (tx, rx) = crossbeam_channel::unbounded();
    content_search(backend, root, &query, tx, &AtomicBool::new(false)).expect("search");
    let mut files: Vec<String> = rx
        .try_iter()
        .filter_map(|event| match event {
            ContentEvent::Hits { rel, .. } => Some(rel),
            _ => None,
        })
        .collect();
    files.sort();
    files.dedup();
    files
}

const NEEDLE: &str = "a needle\n";

fn served(own_search: bool) -> Served {
    Served::new(
        &[
            ("/.ignore", "*.bak\n"),
            ("/www/.ignore", "*.md\n"),
            ("/www/.gitignore", "*.txt\n"),
            ("/www/repo/.git/HEAD", "ref: refs/heads/main\n"),
            ("/www/repo/.git/info/exclude", "local.cfg\n"),
            ("/www/repo/.gitignore", "*.log\n/src/gen/\n"),
            ("/www/repo/src/a.txt", NEEDLE),
            ("/www/repo/src/b.log", NEEDLE),
            ("/www/repo/src/c.md", NEEDLE),
            ("/www/repo/src/d.bak", NEEDLE),
            ("/www/repo/src/local.cfg", NEEDLE),
            ("/www/repo/src/gen/e.txt", NEEDLE),
            // A linked work tree below the search root.
            (
                "/www/repo/src/wt/.git",
                "gitdir: ../../../main/.git/worktrees/wt\n",
            ),
            ("/www/repo/src/wt/f.txt", NEEDLE),
            ("/www/repo/src/wt/only-wt.txt", NEEDLE),
            ("/www/main/.git/HEAD", "ref: refs/heads/main\n"),
            ("/www/main/.git/worktrees/wt/HEAD", "ref: refs/heads/wt\n"),
            ("/www/main/.git/worktrees/wt/commondir", "../..\n"),
            ("/www/main/.git/info/exclude", "only-wt.txt\n"),
        ],
        own_search,
    )
}

#[test]
fn ignore_rest_task_backend_search_reads_parents_and_git_files() {
    let backend = served(false);
    assert_eq!(
        hit_files(&backend, "/www/repo/src", true),
        ["a.txt", "wt/f.txt"],
        "`.gitignore`, `info/exclude` and `.ignore` above the root, the \
         linked work tree's shared `info/exclude`"
    );
    let listed = backend.listed.lock().unwrap().clone();
    assert!(listed.iter().any(|path| path == "/"), "{listed:?}");
    assert_eq!(
        hit_files(&backend, "/www/repo/src", false).len(),
        8,
        "without the flag every file"
    );
    // A backend whose own search does not take the flag (an older agent)
    // reads through itself with the same result.
    let older = served(true);
    assert_eq!(
        hit_files(&older, "/www/repo/src", true),
        ["a.txt", "wt/f.txt"]
    );
}
