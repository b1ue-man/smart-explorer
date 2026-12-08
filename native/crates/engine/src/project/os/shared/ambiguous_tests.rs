//! Plan C3 „Sichtbarkeit“: the ambiguous excluded folders `status` names,
//! within depth 6 and the entry limit, with the rule that takes each back
//! in. Folders live in a temporary directory; no app data is touched.
use std::path::Path;

use super::*;

fn folders(root: &Path, paths: &[&str]) {
    for path in paths {
        std::fs::create_dir_all(root.join(path)).unwrap();
    }
}

fn whole() -> Vec<String> {
    vec![".".to_string()]
}

#[test]
fn project_sync_task_status_names_ambiguous_build_folders_within_limits() {
    let dir = tempfile::tempdir().unwrap();
    folders(
        dir.path(),
        &[
            "target",
            "src/bin",
            "app/build",
            "a/b/c/d/e/dist",
            "a/b/c/d/e/f/obj",
            "node_modules/pkg/build",
        ],
    );
    let root = dir.path().to_string_lossy().into_owned();
    let rules: Vec<String> = Vec::new();

    // Level 6 is searched, level 7 not; `src/bin` is taken back in by the
    // built-in rule; an excluded folder is not entered.
    let found = search(&root, &whole(), &rules, &[], MAX_DEPTH, MAX_ENTRIES);
    assert_eq!(found.stopped, None);
    assert_eq!(
        found.folders,
        [
            "a/b/c/d/e/dist – mit `!a/b/c/d/e/dist` einschließen",
            "app/build – mit `!app/build` einschließen",
            "target – mit `!/target` einschließen",
        ]
    );

    // The suggested rule takes the folder back in.
    let taken = ["!/target".to_string()];
    let lines = search(&root, &whole(), &taken, &[], MAX_DEPTH, MAX_ENTRIES).folders;
    assert!(
        !lines.iter().any(|line| line.starts_with("target ")),
        "{lines:?}"
    );

    // The rules decide below the work folder, as in its setup: the work
    // folder `src` lies in a folder named `src`, so its `bin` is synced and
    // not named (Tor 2 R1-B-01); the work folder `app` names its `build`.
    let found = search(
        &root,
        &["src".to_string()],
        &rules,
        &[],
        MAX_DEPTH,
        MAX_ENTRIES,
    );
    assert_eq!(found.folders, Vec::<String>::new());
    let found = search(
        &root,
        &["app".to_string()],
        &rules,
        &[],
        MAX_DEPTH,
        MAX_ENTRIES,
    );
    assert_eq!(found.folders, ["app/build – mit `!/build` einschließen"]);
    // A build name in another letter case is named too, on every platform,
    // as the pairs compare without it (Tor 2 R13-N-02).
    folders(dir.path(), &["web/Bin"]);
    let found = search(
        &root,
        &["web".to_string()],
        &rules,
        &[],
        MAX_DEPTH,
        MAX_ENTRIES,
    );
    assert!(
        found.folders.len() == 1 && found.folders[0].starts_with("web/Bin – mit `!"),
        "{:?}",
        found.folders
    );

    // More entries than the limit: the search stops and says so.
    let found = search(&root, &whole(), &rules, &[], MAX_DEPTH, 3);
    let stopped = found.stopped.unwrap_or_default();
    assert!(stopped.contains("nach 3 Einträgen"), "{stopped}");
    assert!(stopped.contains("Arbeitsordner `.`"), "{stopped}");
}
