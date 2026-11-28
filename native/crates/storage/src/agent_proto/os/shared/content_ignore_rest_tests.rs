//! Ignore files as git reads them (plan 2026-11-28 part E, R4): a `.git`
//! file leads through `gitdir:` and `commondir` to the shared repository's
//! `info/exclude` (locally and through a `/`-separated namespace, with an
//! absolute `gitdir` of another machine mapped only by its back link),
//! `core.excludesFile` follows git's config files and defaults and applies
//! after `info/exclude`, relative to the work tree root, inside a work tree
//! only; the folders above a root are read through any namespace.
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use super::global::{parse, Machine};
use super::{IgnoreChain, IgnoreFiles, ParentIgnore};
use crate::agent_proto::{search_local_tree, ContentEvent, ContentQuery, TreeEntry, TreeKind};

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn hit_files(root: &Path, ignore: bool) -> Vec<String> {
    let mut query = ContentQuery::text("needle");
    query.respect_ignore_files = ignore;
    let found = Mutex::new(Vec::new());
    let emit = |event: ContentEvent| {
        if let ContentEvent::Hits {
            rel, last: true, ..
        } = event
        {
            found.lock().unwrap().push(rel);
        }
        true
    };
    search_local_tree(root, &query, &emit, &AtomicBool::new(false)).expect("search");
    let mut found = found.into_inner().unwrap();
    found.sort();
    found
}

#[test]
fn ignore_rest_task_git_file_reads_the_shared_info_exclude() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path();
    // A main repository, a linked work tree (relative and absolute `gitdir`)
    // and a submodule whose repository has no `commondir`.
    write(base, "main/.git/HEAD", "ref: refs/heads/main\n");
    write(base, "main/.git/info/exclude", "shared.txt\n");
    write(base, "main/.git/worktrees/wt/HEAD", "ref: refs/heads/wt\n");
    write(base, "main/.git/worktrees/wt/commondir", "../..\n");
    write(base, "main/.git/modules/sub/HEAD", "ref: refs/heads/main\n");
    write(base, "main/.git/modules/sub/info/exclude", "sub-only.txt\n");
    write(base, "wt/.git", "gitdir: ../main/.git/worktrees/wt\n");
    write(
        base,
        "abs/.git",
        &format!(
            "gitdir: {}\r\n",
            base.join("main/.git/worktrees/wt").display()
        ),
    );
    write(base, "main/sub/.git", "gitdir: ../.git/modules/sub\n");
    write(base, "broken/.git", "gitdir: ../nowhere\n");
    for folder in ["wt", "abs", "main/sub", "broken"] {
        for name in ["a.txt", "shared.txt", "sub-only.txt"] {
            write(base, &format!("{folder}/{name}"), "a needle\n");
        }
    }
    assert_eq!(hit_files(&base.join("wt"), true), ["a.txt", "sub-only.txt"]);
    assert_eq!(
        hit_files(&base.join("abs"), true),
        ["a.txt", "sub-only.txt"]
    );
    assert_eq!(
        hit_files(&base.join("main/sub"), true),
        ["a.txt", "shared.txt"]
    );
    assert_eq!(
        hit_files(&base.join("broken"), true).len(),
        3,
        "a `gitdir` that is no repository excludes nothing"
    );
    assert_eq!(
        hit_files(&base.join("wt"), false).len(),
        3,
        "without the flag"
    );
    // The same through the reader of the folder above a search root.
    let folder = base.join("wt");
    let parents = super::local_parents(&folder.join("deeper"));
    assert_eq!(parents[0].lead, "deeper");
    assert_eq!(
        parents[0].files.exclude.as_deref(),
        Some(&b"shared.txt\n"[..])
    );
    assert!(parents[0].files.has_git);
}

/// A `/`-separated namespace in memory: `path → content`.
fn reader<'m>(
    files: &'m BTreeMap<&'static str, &'static str>,
) -> impl Fn(&str) -> Option<Vec<u8>> + 'm {
    move |path: &str| files.get(path).map(|text| text.as_bytes().to_vec())
}

#[test]
fn ignore_rest_task_git_file_maps_a_foreign_absolute_gitdir_by_its_back_link() {
    // An FTP or WebDAV server serves `/home/u` of its disk as `/`.
    let mut files = BTreeMap::from([
        ("/main/.git/worktrees/wt/HEAD", "ref: refs/heads/wt\n"),
        ("/main/.git/worktrees/wt/gitdir", "/home/u/wt/.git\n"),
        ("/main/.git/worktrees/wt/commondir", "../..\n"),
        ("/main/.git/info/exclude", "shared.txt\n"),
    ]);
    let dot_git = b"gitdir: /home/u/main/.git/worktrees/wt\n";
    let read = reader(&files);
    assert_eq!(
        IgnoreFiles::git_file_exclude("/wt", dot_git, &read).as_deref(),
        Some(&b"shared.txt\n"[..])
    );
    // Another `.git` file of the same repository's name: the back link
    // names `/home/u/wt/.git`, not this one.
    assert_eq!(
        IgnoreFiles::git_file_exclude("/other", dot_git, &read),
        None
    );
    // An absolute `commondir` maps with the same dropped prefix.
    drop(read);
    files.insert("/main/.git/worktrees/wt/commondir", "/home/u/main/.git\n");
    let read = reader(&files);
    assert!(IgnoreFiles::git_file_exclude("/wt", dot_git, &read).is_some());
    // A Windows `gitdir` (Git for Windows writes `C:/…`).
    let windows = BTreeMap::from([
        ("/main/.git/worktrees/wt/HEAD", "x\n"),
        ("/main/.git/worktrees/wt/gitdir", "C:/Users/u/wt/.git\n"),
        ("/main/.git/info/exclude", "win.txt\n"),
        ("/main/.git/worktrees/wt/commondir", "../..\n"),
    ]);
    let read = reader(&windows);
    let dot_git = b"gitdir: C:/Users/u/main/.git/worktrees/wt\n";
    assert_eq!(
        IgnoreFiles::git_file_exclude("/wt", dot_git, &read).as_deref(),
        Some(&b"win.txt\n"[..])
    );
    // Not a `gitdir:` line, or a relative path that leads nowhere.
    assert_eq!(
        IgnoreFiles::git_file_exclude("/wt", b"ref: x\n", &read),
        None
    );
    assert_eq!(
        IgnoreFiles::git_file_exclude("/wt", b"gitdir: ../none\n", &read),
        None
    );
    assert_eq!(IgnoreFiles::locate_git_path("/a/b", "../c/./d"), "/a/c/d");
    assert_eq!(IgnoreFiles::locate_git_path("/a", "C:\\x\\y"), "C:/x/y");
    assert_eq!(IgnoreFiles::gitdir_line(b"gitdir: x y\r\n"), Some("x y"));
}

/// A machine with the variables `vars`, the files `files` and the folders
/// `dirs`.
fn excludes(
    vars: &[(&str, &str)],
    files: &[(&str, &str)],
    dirs: &[&str],
    windows: bool,
) -> Option<PathBuf> {
    let vars: HashMap<String, OsString> = vars
        .iter()
        .map(|(name, value)| (name.to_string(), OsString::from(value)))
        .collect();
    let files: HashMap<PathBuf, Vec<u8>> = files
        .iter()
        .map(|(path, text)| (PathBuf::from(path), text.as_bytes().to_vec()))
        .collect();
    let dirs: Vec<PathBuf> = dirs.iter().map(PathBuf::from).collect();
    let machine = Machine {
        var: &|name| vars.get(name).cloned(),
        read: &|path| files.get(path).cloned(),
        is_dir: &|path| dirs.iter().any(|dir| dir == path),
        windows,
    };
    machine.excludes_file()
}

#[test]
fn ignore_rest_task_excludes_file_follows_git_config() {
    let home = [("HOME", "/h")];
    let path = |text: &str| Some(PathBuf::from(text));
    // The default: `$XDG_CONFIG_HOME/git/ignore`, else `~/.config/git/ignore`.
    assert_eq!(
        excludes(&home, &[], &[], false),
        path("/h/.config/git/ignore")
    );
    assert_eq!(
        excludes(
            &[("HOME", "/h"), ("XDG_CONFIG_HOME", "/x")],
            &[],
            &[],
            false
        ),
        path("/x/git/ignore")
    );
    assert_eq!(
        excludes(&[("HOME", "/h"), ("XDG_CONFIG_HOME", "")], &[], &[], false),
        path("/h/.config/git/ignore"),
        "an empty XDG_CONFIG_HOME counts as unset"
    );
    assert_eq!(excludes(&[], &[], &[], false), None);
    // `~/.gitconfig` is read after the XDG config and wins; `~/` expands.
    let xdg = (
        "/h/.config/git/config",
        "[core]\n\texcludesFile = /from/xdg\n",
    );
    let user = (
        "/h/.gitconfig",
        "[Core]\n  ExcludesFile = \"~/my ignore\" # c\n",
    );
    assert_eq!(excludes(&home, &[xdg], &[], false), path("/from/xdg"));
    assert_eq!(
        excludes(&home, &[xdg, user], &[], false),
        path("/h/my ignore")
    );
    // The system file comes first (lowest), GIT_CONFIG_NOSYSTEM skips it.
    let system = ("/etc/gitconfig", "[core]\nexcludesfile=/sys/ignore\n");
    assert_eq!(excludes(&home, &[system], &[], false), path("/sys/ignore"));
    assert_eq!(
        excludes(&home, &[system, xdg], &[], false),
        path("/from/xdg")
    );
    assert_eq!(
        excludes(
            &[("HOME", "/h"), ("GIT_CONFIG_NOSYSTEM", "1")],
            &[system],
            &[],
            false
        ),
        path("/h/.config/git/ignore")
    );
    assert_eq!(
        excludes(
            &[("HOME", "/h"), ("GIT_CONFIG_SYSTEM", "/s/cfg")],
            &[("/s/cfg", "[core]\nexcludesFile = /s/ignore\n")],
            &[],
            false
        ),
        path("/s/ignore")
    );
    // GIT_CONFIG_GLOBAL replaces both global files.
    assert_eq!(
        excludes(
            &[("HOME", "/h"), ("GIT_CONFIG_GLOBAL", "/g/cfg")],
            &[user, ("/g/cfg", "[core]\nexcludesFile = /g/ignore\n")],
            &[],
            false
        ),
        path("/g/ignore")
    );
    // `[include] path` is read where it stands, relative to its file.
    let including = (
        "/h/.gitconfig",
        "[core]\nexcludesFile = /first\n[include]\npath = more.cfg\n",
    );
    let included = ("/h/more.cfg", "[core]\nexcludesFile = /second\n");
    assert_eq!(
        excludes(&home, &[including, included], &[], false),
        path("/second")
    );
    // A subsection is another section; `~user/`, `%(prefix)/` and
    // relative values name no file here.
    let sub = ("/h/.gitconfig", "[core \"x\"]\nexcludesFile = /sub\n");
    assert_eq!(
        excludes(&home, &[sub], &[], false),
        path("/h/.config/git/ignore")
    );
    for value in ["~other/x", "%(prefix)/x", "relative/x"] {
        let file = format!("[core]\nexcludesFile = {value}\n");
        assert_eq!(
            excludes(&home, &[("/h/.gitconfig", file.as_str())], &[], false),
            None,
            "{value}"
        );
    }
    // Git for Windows: HOMEDRIVE+HOMEPATH when that folder exists, else
    // USERPROFILE; HOME first.
    let windows_vars = [
        ("HOMEDRIVE", "H:"),
        ("HOMEPATH", "\\share"),
        ("USERPROFILE", "C:\\Users\\u"),
    ];
    assert_eq!(
        excludes(&windows_vars, &[], &["H:\\share"], true),
        Some(
            PathBuf::from("H:\\share")
                .join(".config")
                .join("git")
                .join("ignore")
        )
    );
    assert_eq!(
        excludes(&windows_vars, &[], &[], true),
        Some(
            PathBuf::from("C:\\Users\\u")
                .join(".config")
                .join("git")
                .join("ignore")
        )
    );
    assert_eq!(
        excludes(&windows_vars, &[], &[], false),
        None,
        "not on Unix"
    );
}

#[test]
fn ignore_rest_task_git_config_values_parse_as_git_reads_them() {
    let entries = parse(
        "# comment\n[core]\n\tbare = false\n\texcludesFile = \"a \\\"q\\\" b\" ; c\n\
         [Section \"Sub\"]\nkey\n[other]\nlong = one \\\n two\n",
    );
    let entry = |section: &str, key: &str, value: &str| {
        (section.to_string(), key.to_string(), value.to_string())
    };
    assert_eq!(
        entries,
        [
            entry("core", "bare", "false"),
            entry("core", "excludesfile", "a \"q\" b"),
            entry("section.Sub", "key", "true"),
            entry("other", "long", "one  two"),
        ]
    );
}

fn files(gitignore: Option<&str>, exclude: Option<&str>, git: bool) -> IgnoreFiles {
    IgnoreFiles {
        ignore: None,
        gitignore: gitignore.map(|text| text.as_bytes().to_vec()),
        exclude: exclude.map(|text| text.as_bytes().to_vec()),
        has_git: git,
    }
}

#[test]
fn ignore_rest_task_excludes_apply_after_info_exclude_inside_a_work_tree() {
    let global = b"*.tmp\n/top.txt\nkept.log\n";
    let root = IgnoreChain::default()
        .with_excludes(Some(global))
        .child("", &files(Some("!kept.log\n"), Some("!keep.tmp\n"), true));
    assert!(root.ignored("a.tmp", false));
    assert!(
        !root.ignored("keep.tmp", false),
        "info/exclude before excludes"
    );
    assert!(
        !root.ignored("kept.log", false),
        ".gitignore before excludes"
    );
    assert!(root.ignored("top.txt", false));
    assert!(
        !root.ignored("sub/top.txt", false),
        "anchored at the work tree root"
    );
    // A search below the work tree root: relative to that root.
    let parents = [ParentIgnore {
        lead: "src".into(),
        files: files(None, None, true),
    }];
    let below = IgnoreChain::above_root(&parents)
        .with_excludes(Some(global))
        .child("", &IgnoreFiles::default());
    assert!(below.ignored("x.tmp", false));
    assert!(
        !below.ignored("top.txt", false),
        "`/top.txt` lies above `src`"
    );
    // Outside a work tree the excludes do not apply.
    let loose = IgnoreChain::default()
        .with_excludes(Some(global))
        .child("", &IgnoreFiles::default());
    assert!(!loose.ignored("a.tmp", false));
    assert!(!IgnoreChain::default()
        .with_excludes(None)
        .child("", &files(None, None, true))
        .ignored("a.tmp", false));
}

/// A namespace of folders and files in memory, listed as a backend lists.
struct Tree {
    files: BTreeMap<String, String>,
    listed: Mutex<Vec<String>>,
}

impl Tree {
    fn new(files: &[(&str, &str)]) -> Self {
        Self {
            files: files
                .iter()
                .map(|(path, text)| (path.to_string(), text.to_string()))
                .collect(),
            listed: Mutex::new(Vec::new()),
        }
    }

    fn list(&self, folder: &str) -> Option<Vec<TreeEntry>> {
        self.listed.lock().unwrap().push(folder.to_string());
        let prefix = format!("{}/", folder.trim_end_matches('/'));
        let mut entries: BTreeMap<String, TreeKind> = BTreeMap::new();
        for path in self.files.keys() {
            if let Some(rest) = path.strip_prefix(&prefix) {
                let (name, kind) = match rest.split_once('/') {
                    Some((name, _)) => (name, TreeKind::Folder),
                    None => (rest, TreeKind::File),
                };
                entries.insert(name.to_string(), kind);
            }
        }
        Some(
            entries
                .into_iter()
                .map(|(name, kind)| TreeEntry {
                    name,
                    kind,
                    hidden: false,
                    size: 0,
                    mtime_ms: 0,
                    id: None,
                })
                .collect(),
        )
    }

    fn open(&self, path: &str, _: &TreeEntry) -> Option<Vec<u8>> {
        self.files.get(path).map(|text| text.as_bytes().to_vec())
    }
}

#[test]
fn ignore_rest_task_walk_up_reads_the_folders_above_any_root() {
    let tree = Tree::new(&[
        ("/srv/repo/.gitignore", "*.log\n"),
        ("/srv/repo/.git/HEAD", "x\n"),
        ("/srv/repo/.git/info/exclude", "local.txt\n"),
        ("/srv/repo/src/a.txt", "x"),
        ("/srv/.gitignore", "*.txt\n"),
        ("/srv/.ignore", "*.md\n"),
        ("/.ignore", "*.bak\n"),
    ]);
    let parents =
        ParentIgnore::walk_up("/srv/repo/src", &|path| tree.list(path), &|path, listed| {
            tree.open(path, listed)
        });
    let leads: Vec<&str> = parents.iter().map(|parent| parent.lead.as_str()).collect();
    assert_eq!(leads, ["src", "repo/src", "srv/repo/src"]);
    assert!(parents[0].files.has_git);
    assert_eq!(
        parents[0].files.exclude.as_deref(),
        Some(&b"local.txt\n"[..])
    );
    assert_eq!(
        parents[1].files.gitignore, None,
        "above the work tree root only `.ignore`"
    );
    assert_eq!(parents[1].files.ignore.as_deref(), Some(&b"*.md\n"[..]));
    let chain = IgnoreChain::above_root(&parents).child("", &IgnoreFiles::default());
    assert!(chain.ignored("b.log", false));
    assert!(chain.ignored("local.txt", false));
    assert!(chain.ignored("c.md", false) && chain.ignored("d.bak", false));
    assert!(!chain.ignored("a.txt", false));
    // A folder read once per lookup; a `.git` file through the namespace.
    let linked = Tree::new(&[
        ("/w/.git", "gitdir: ../m/.git/worktrees/w\n"),
        ("/m/.git/worktrees/w/HEAD", "x\n"),
        ("/m/.git/worktrees/w/commondir", "../..\n"),
        ("/m/.git/info/exclude", "only-w.txt\n"),
    ]);
    let files = IgnoreFiles::read_folder("/w", &|path| linked.list(path), &|path, listed| {
        linked.open(path, listed)
    });
    assert_eq!(files.exclude.as_deref(), Some(&b"only-w.txt\n"[..]));
    assert!(files.has_git);
    let listed = linked.listed.lock().unwrap().clone();
    let mut unique = listed.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        listed.len(),
        unique.len(),
        "every folder listed once: {listed:?}"
    );
}
