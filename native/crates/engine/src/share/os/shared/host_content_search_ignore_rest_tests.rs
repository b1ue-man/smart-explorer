//! Ignore files of a host content search within the session's read limits
//! (plan 2026-11-28 part E, R4): the folders above an export root count as
//! far as another export of the session holds them, a `.git` file's
//! repository where an export holds it; an exported connection reads its
//! folders between its root and the search root through itself, never
//! above its root, and searches itself only where no such folder holds
//! ignore files.
use super::super::{run, tree, Shared, Totals};
use super::Covers;
use crate::agent_proto::{ContentEvent, ContentQuery, ContentSummary};
use crate::share::{
    export_config::ExportAccess,
    fs::{ShareExportConfig, SharedRoot},
    fs_access::FsAccess,
    fs_host_policy_task_tests::text,
    fs_response::{FsContentEvent, FsContentMessage, FsContentQuery},
    wire::{FsContentSearch, FsResponse},
};
use crate::vfs::{Backend, Scheme, VfsMeta, VfsResult};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};
use tokio::sync::mpsc;

const NEEDLE: &str = "one needle here\n";

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn access(exports: &[(&str, &PathBuf)]) -> FsAccess {
    FsAccess::dynamic(ShareExportConfig {
        roots: exports
            .iter()
            .map(|(label, path)| {
                SharedRoot::new(*label, text(path)).with_access(ExportAccess::ReadOnly)
            })
            .collect(),
        ..Default::default()
    })
}

/// The files with hits of a finished host search below `path`.
fn files(access: &FsAccess, path: &str, ignore: bool) -> Vec<String> {
    let mut query = ContentQuery::text("needle");
    query.respect_ignore_files = ignore;
    let (tx, mut rx) = mpsc::channel(1024);
    let request = FsContentSearch {
        path: path.into(),
        query: FsContentQuery::from(&query),
    };
    run(
        request,
        access.clone(),
        tx,
        Arc::new(AtomicBool::new(false)),
        Arc::new(Totals::default()),
    )
    .expect("the search runs");
    let mut found = Vec::new();
    while let Ok(item) = rx.try_recv() {
        if let FsResponse::ContentSearch {
            message: FsContentMessage::Events { events },
        } = item.expect("no failure in the stream")
        {
            for event in events {
                if let FsContentEvent::Hits { rel, .. } = event {
                    found.push(rel);
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

#[test]
fn ignore_rest_task_host_reads_above_the_export_root_only_through_another_export() {
    let directory = tempfile::tempdir().unwrap();
    let base = directory.path().canonicalize().unwrap();
    let repo = base.join("Repo");
    write(&repo, ".git/HEAD", "ref: refs/heads/main\n");
    write(&repo, ".git/info/exclude", "local.cfg\n");
    write(&repo, ".gitignore", "*.log\n");
    for rel in ["src/a.txt", "src/b.log", "src/local.cfg"] {
        write(&repo, rel, NEEDLE);
    }
    let src = repo.join("src");
    // The session also holds the repository: its files above `Src` count.
    let both = access(&[("Repo", &repo), ("Src", &src)]);
    assert_eq!(files(&both, "/Src", true), ["a.txt"]);
    assert_eq!(
        files(&both, "/", true),
        ["Repo/src/a.txt", "Src/a.txt"],
        "each export as if searched itself"
    );
    // The session holds `Src` only: its root is the edge.
    let only = access(&[("Src", &src)]);
    assert_eq!(files(&only, "/Src", true), ["a.txt", "b.log", "local.cfg"]);
    assert_eq!(files(&both, "/Src", false).len(), 3, "without the flag");
}

#[test]
fn ignore_rest_task_host_git_file_repository_only_through_an_export() {
    let directory = tempfile::tempdir().unwrap();
    let base = directory.path().canonicalize().unwrap();
    let main = base.join("main");
    let wt = base.join("wt");
    write(&main, ".git/HEAD", "ref: refs/heads/main\n");
    write(&main, ".git/worktrees/wt/HEAD", "ref: refs/heads/wt\n");
    write(&main, ".git/worktrees/wt/commondir", "../..\n");
    write(&main, ".git/info/exclude", "only-wt.txt\n");
    write(&wt, ".git", "gitdir: ../main/.git/worktrees/wt\n");
    for rel in ["f.txt", "only-wt.txt", "sub/g.txt", "sub/only-wt.txt"] {
        write(&wt, rel, NEEDLE);
    }
    let both = access(&[("Wt", &wt), ("Main", &main)]);
    assert_eq!(files(&both, "/Wt", true), ["f.txt", "sub/g.txt"]);
    // Below the work tree root its `.git` file is read as a folder above.
    assert_eq!(files(&both, "/Wt/sub", true), ["g.txt"]);
    // The session does not hold the shared repository: it is not read.
    let only = access(&[("Wt", &wt)]);
    assert_eq!(files(&only, "/Wt", true).len(), 4);
}

/// A connection in memory (`path → content`, folders implied) that records
/// every folder listed and every own search.
struct Connection {
    files: BTreeMap<String, String>,
    listed: Mutex<Vec<String>>,
    own_searches: AtomicUsize,
}

fn unsupported<T>() -> VfsResult<T> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

impl Backend for Connection {
    fn scheme(&self) -> Scheme {
        Scheme::Sftp
    }
    fn root_display(&self) -> String {
        "/srv/conn".into()
    }
    fn list_dir(&self, path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.listed.lock().unwrap().push(path.to_string());
        let prefix = format!("{}/", path.trim_end_matches('/'));
        let mut entries: BTreeMap<String, VfsMeta> = BTreeMap::new();
        for file in self.files.keys() {
            if let Some(rest) = file.strip_prefix(&prefix) {
                let (name, is_dir) = match rest.split_once('/') {
                    Some((folder, _)) => (folder, true),
                    None => (rest, false),
                };
                let meta = VfsMeta {
                    name: name.to_string(),
                    is_dir,
                    ..VfsMeta::default()
                };
                entries.insert(name.to_string(), meta);
            }
        }
        Ok(entries.into_values().collect())
    }
    fn stat(&self, path: &str) -> VfsResult<VfsMeta> {
        Ok(VfsMeta {
            is_dir: !self.files.contains_key(path),
            ..VfsMeta::default()
        })
    }
    fn open_read(&self, path: &str) -> VfsResult<Box<dyn Read + Send>> {
        let text = self.files.get(path).ok_or(io::ErrorKind::NotFound)?;
        Ok(Box::new(io::Cursor::new(text.clone().into_bytes())))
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
        true
    }
    fn content_search(
        &self,
        _root: &str,
        _query: &ContentQuery,
        _tx: crossbeam_channel::Sender<ContentEvent>,
        _cancel: &AtomicBool,
    ) -> VfsResult<Option<ContentSummary>> {
        self.own_searches.fetch_add(1, Ordering::Relaxed);
        Ok(Some(ContentSummary::default()))
    }
}

#[test]
fn ignore_rest_task_host_connection_reads_between_its_root_and_the_search_root() {
    let files: BTreeMap<String, String> = [
        ("/srv/.ignore", "*.md\n"),
        ("/srv/main/.git/HEAD", "x\n"),
        ("/srv/main/.git/worktrees/wt/HEAD", "x\n"),
        ("/srv/main/.git/worktrees/wt/commondir", "../..\n"),
        ("/srv/main/.git/info/exclude", "only.txt\n"),
        ("/srv/conn/repo/.git/HEAD", "x\n"),
        ("/srv/conn/repo/.gitignore", "*.log\n"),
        ("/srv/conn/repo/src/a.md", NEEDLE),
        ("/srv/conn/repo/src/b.log", NEEDLE),
        // A `.git` file whose repository lies outside the connection's root.
        (
            "/srv/conn/repo/src/wt/.git",
            "gitdir: /srv/main/.git/worktrees/wt\n",
        ),
        ("/srv/conn/repo/src/wt/only.txt", NEEDLE),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_string(), text.to_string()))
    .collect();
    let connection = Arc::new(Connection {
        files,
        listed: Mutex::new(Vec::new()),
        own_searches: AtomicUsize::new(0),
    });
    let mut query = ContentQuery::text("needle");
    query.respect_ignore_files = true;
    let access = FsAccess::dynamic(ShareExportConfig::default());
    let (stream, _rx) = mpsc::channel(16);
    let (cancel, totals) = (AtomicBool::new(false), Totals::default());
    let shared = Shared {
        query: &query,
        access: &access,
        cancel: &cancel,
        halt: AtomicBool::new(false),
        limited: AtomicBool::new(false),
        tx: &stream,
        totals: &totals,
        matched: AtomicU64::new(0),
        skipped: AtomicU64::new(0),
        covers: Covers::default(),
    };
    let search = |root: &str, ignores: &tree::RemoteIgnores| {
        let (tx, rx) = crossbeam_channel::unbounded();
        tree::search(&shared, &*connection, root, &query, ignores, tx, &cancel).expect("search");
        let mut found: Vec<String> = rx
            .try_iter()
            .filter_map(|event| match event {
                ContentEvent::Hits { rel, .. } => Some(rel),
                _ => None,
            })
            .collect();
        found.sort();
        found.dedup();
        found
    };
    let below = ["repo".to_string(), "src".to_string()];
    let ignores = tree::RemoteIgnores::new(connection.clone(), "/srv/conn", Vec::new())
        .read_between(&shared, "/srv/conn/repo/src", &below)
        .expect("the search root lies below the connection's root");
    assert_eq!(
        search("/srv/conn/repo/src", &ignores),
        ["a.md", "wt/only.txt"]
    );
    assert_eq!(connection.own_searches.load(Ordering::Relaxed), 0);
    let listed = connection.listed.lock().unwrap().clone();
    assert!(
        listed.iter().all(|path| path.starts_with("/srv/conn")),
        "nothing above the connection's root is read: {listed:?}"
    );
    // A search root that does not lie that deep below the root.
    assert!(
        tree::RemoteIgnores::new(connection.clone(), "/srv/other", Vec::new())
            .read_between(&shared, "/srv/conn/repo/src", &below)
            .is_none()
    );
    // At the connection's root the connection searches itself.
    let edge = tree::RemoteIgnores::new(connection.clone(), "/srv/conn", Vec::new());
    search("/srv/conn", &edge);
    assert_eq!(connection.own_searches.load(Ordering::Relaxed), 1);
}
