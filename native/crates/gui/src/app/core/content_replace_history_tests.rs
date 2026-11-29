//! „Ersetzen-Verlauf“ on the desktop without frames: the lines of the runs
//! with their sizes, the total, which backend a run restores through, and
//! a journal listed, discarded and undone as the window does it.
use super::{history_line, list_of, resolve_for, total_line, HistoryList};
use crate::agent_proto::{ContentQuery, ReplaceRequest, ReplaceSelection, ReplaceSkip, TextMode};
use crate::app::text_tools::TextPlace;
use crate::vfs::{LocalBackend, ReplaceJournal, ReplaceRun, ReplaceRunState};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn sample(location: &str, root: &str, bytes: u64) -> ReplaceRun {
    ReplaceRun {
        id: "20261128-120000-0000abcd".into(),
        created_ms: 0,
        location: location.into(),
        root: root.into(),
        pattern: "foo".into(),
        replacement: "bar".into(),
        mode: TextMode::Normal,
        files_changed: 2,
        replacements: 1,
        names_changed: 0,
        state: ReplaceRunState::Applied,
        bytes,
    }
}

#[test]
fn replace_rest_task_desktop_history_lines_sizes_and_resolution() {
    let run = sample("/srv/p", "/srv/p", 3 * 1024 * 1024 / 2);
    assert_eq!(
        history_line(&run),
        " – „foo“ → „bar“ in /srv/p: 1 Stelle in 2 Dateien, angewendet, 1,5 MiB"
    );
    let mut broken = sample("", "", 12);
    broken.state = ReplaceRunState::Unreadable;
    assert_eq!(
        history_line(&broken),
        "20261128-120000-0000abcd – nicht lesbar (anderer Schlüssel oder beschädigt), 12 B"
    );
    let list = HistoryList {
        runs: vec![run.clone(), broken],
        total: 2048,
    };
    assert_eq!(total_line(&list), "2 Läufe, 2,0 KiB insgesamt");
    // A run of this computer restores locally from any window; a remote one
    // only from a window on its place.
    assert!(resolve_for(&TextPlace::local(), &run).is_ok());
    let remote = sample("sftp://u@h:22/srv/p", "/srv/p", 1);
    let error = resolve_for(&TextPlace::local(), &remote).err().unwrap();
    assert!(error.contains("nicht verbunden"), "{error}");
    let backend: crate::vfs::BackendHandle = Arc::new(LocalBackend::new("/srv/p"));
    let mut place = TextPlace::remote(backend, "Server".into());
    place.endpoint = Some("sftp://u@h:22".into());
    assert!(resolve_for(&place, &remote).is_ok());
    let labelled = sample("@Anderer:/srv/p", "/srv/p", 1);
    assert!(resolve_for(&place, &labelled).is_err());
}

/// The window's reading of a journal: the runs with their sizes and the
/// total; after „Verwerfen“ one run less; „Rückgängig“ through the backend
/// `resolve_for` gives.
#[test]
fn replace_rest_task_desktop_history_lists_discards_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tree");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "foo\n").unwrap();
    let root = root.to_string_lossy().replace('\\', "/");
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [2u8; 32]);
    let backend = LocalBackend::new(&root);
    let mut ids = Vec::new();
    for (from, to) in [("foo", "bar"), ("bar", "baz")] {
        let mut query = ContentQuery::text(from);
        query.match_case = true;
        let request = ReplaceRequest {
            query,
            replacement: to.into(),
            selection: ReplaceSelection::All,
            dry_run: false,
            targets: Default::default(),
        };
        let summary = crate::vfs::content_replace_with(
            &journal,
            &backend,
            &root,
            &request,
            &root,
            &|_| true,
            &AtomicBool::new(false),
        )
        .unwrap();
        ids.push(summary.undo_id.unwrap());
    }
    let list = list_of(&journal).unwrap();
    assert_eq!(list.runs.len(), 2);
    assert_eq!(
        list.total,
        list.runs.iter().map(|run| run.bytes).sum::<u64>()
    );
    assert!(
        total_line(&list).ends_with(&format!("{} insgesamt", ReplaceSkip::size_text(list.total)))
    );
    journal.discard(&ids[0]).unwrap();
    let list = list_of(&journal).unwrap();
    assert_eq!(list.runs.len(), 1);
    let run = &list.runs[0];
    let backend = resolve_for(&TextPlace::local(), run).unwrap();
    let resolve =
        |_: &str| -> crate::vfs::VfsResult<crate::vfs::BackendHandle> { Ok(backend.clone()) };
    let undone = journal.undo(&run.id, &resolve).unwrap();
    assert_eq!(undone.restored, vec!["a.txt".to_string()]);
    assert_eq!(
        std::fs::read_to_string(std::path::Path::new(&root).join("a.txt")).unwrap(),
        "bar\n"
    );
}
