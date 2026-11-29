//! The replace journal cannot fill its volume (plan
//! docs/plaene/2026-11-28-ersetzen-masken-shell, part E, R3): a backup
//! without room beyond the reserve leaves its file unchanged and skipped
//! with the reason, every replaced file stays restorable; the history names
//! each run's size and the journal's total, a single run can be discarded.
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use super::super::replace_journal::space::{
    backup_need, check, record_need, reserve, JournalSpace, SpaceProbe,
};
use crate::agent_proto::{ContentQuery, ReplaceSkip};
use crate::vfs::{
    content_replace_with, LocalBackend, ReplaceEvent, ReplaceJournal, ReplaceRequest,
    ReplaceRunState, ReplaceSelection, ReplaceSummary,
};

const GIB: u64 = 1024 * 1024 * 1024;

fn probe(available: u64, total: Option<u64>) -> SpaceProbe {
    Arc::new(move |_: &Path| Ok(JournalSpace { available, total }))
}

fn replace(
    journal: &ReplaceJournal,
    root: &str,
    from: &str,
    to: &str,
) -> (ReplaceSummary, Vec<ReplaceEvent>) {
    let mut query = ContentQuery::text(from);
    query.match_case = true;
    let request = ReplaceRequest {
        query,
        replacement: to.to_string(),
        selection: ReplaceSelection::All,
        dry_run: false,
        targets: Default::default(),
    };
    let events = Mutex::new(Vec::new());
    let emit = |event: ReplaceEvent| {
        events.lock().unwrap().push(event);
        true
    };
    let backend = LocalBackend::new(root);
    let summary = content_replace_with(
        journal,
        &backend,
        root,
        &request,
        root,
        &emit,
        &AtomicBool::new(false),
    )
    .unwrap();
    (summary, events.into_inner().unwrap())
}

fn skipped(events: &[ReplaceEvent]) -> Vec<(String, ReplaceSkip)> {
    events
        .iter()
        .filter_map(|event| match event {
            ReplaceEvent::Skipped { rel, reason } => Some((rel.clone(), reason.clone())),
            _ => None,
        })
        .collect()
}

/// A tree with a small and a large file that both contain „Welt“.
fn tree() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("tree");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("a.txt"), "Hallo Welt\n").unwrap();
    std::fs::write(
        root.join("gross.txt"),
        format!("Welt\n{}", "x".repeat(512 * 1024)),
    )
    .unwrap();
    (dir, root.to_string_lossy().replace('\\', "/"))
}

/// The reserve is Android's low-storage threshold: 5 % of the volume, at
/// most 500 MiB; a backup fits when it leaves the reserve free besides
/// what the run already holds.
#[test]
fn replace_rest_task_journal_reserve_and_space_check() {
    assert_eq!(reserve(Some(1000)), 50);
    assert_eq!(reserve(Some(4 * GIB)), 4 * GIB / 20);
    assert_eq!(reserve(Some(100 * GIB)), 500 * 1024 * 1024);
    assert_eq!(reserve(None), 500 * 1024 * 1024);
    let space = JournalSpace {
        available: 1000,
        total: Some(1000),
    };
    assert_eq!(check(space, 0, 950), Ok(()));
    assert_eq!(
        check(space, 0, 951),
        Err(ReplaceSkip::JournalFull {
            needed: 951,
            available: 1000,
            reserve: 50
        })
    );
    assert_eq!(
        check(space, 100, 900),
        Err(ReplaceSkip::JournalFull {
            needed: 900,
            available: 900,
            reserve: 50
        })
    );
    // A backup counts the sealed original and its record twice.
    let record = record_need(&["a.txt", "/x/a.txt"]);
    let (need, rewrite) = backup_need(10, record);
    assert!(need > 10 + 2 * record && rewrite == record);
    let message = ReplaceSkip::JournalFull {
        needed: 3 * 1024 * 1024,
        available: 512,
        reserve: 50,
    }
    .message();
    assert!(
        message.contains("nötig 3,0 MiB") && message.contains("frei 512 B"),
        "{message}"
    );
}

/// Room for the small file only: it is replaced and restorable, the large
/// one stays unchanged with the reason; without room for the run's own
/// record nothing is changed; a probe that fails changes nothing either.
#[test]
fn replace_rest_task_journal_skips_backups_without_room() {
    let (dir, root) = tree();
    let total = Some(GIB);
    let base = 2 * record_need(&[root.as_str(), root.as_str(), "Welt", "Erde"]);
    let small = backup_need(
        11,
        record_need(&["a.txt", format!("{root}/a.txt").as_str()]),
    )
    .0;
    let room = reserve(total) + base + small + 4096;
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [5u8; 32])
        .with_space_probe(probe(room, total));
    let (summary, events) = replace(&journal, &root, "Welt", "Erde");
    assert_eq!(summary.files_changed, 1, "{events:?}");
    let read = |rel: &str| std::fs::read_to_string(Path::new(&root).join(rel)).unwrap();
    assert_eq!(read("a.txt"), "Hallo Erde\n");
    assert!(read("gross.txt").starts_with("Welt\n"));
    let skips = skipped(&events);
    assert_eq!(skips.len(), 1, "{skips:?}");
    assert_eq!(skips[0].0, "gross.txt");
    assert!(
        matches!(skips[0].1, ReplaceSkip::JournalFull { reserve: kept, .. } if kept == reserve(total)),
        "{skips:?}"
    );
    assert_eq!(skips[0].1.key(), "journal_full");
    let id = summary.undo_id.expect("the small file is in the journal");
    let resolve = |_: &str| -> crate::vfs::VfsResult<crate::vfs::BackendHandle> {
        Ok(Arc::new(LocalBackend::new(&root)))
    };
    let undone = journal.undo(&id, &resolve).unwrap();
    assert_eq!(
        (undone.restored, undone.skipped.len()),
        (vec!["a.txt".to_string()], 0)
    );
    assert_eq!(read("a.txt"), "Hallo Welt\n");

    // Not even the run's own record fits: nothing changes, no run stays.
    let tight = ReplaceJournal::open_at(dir.path().join("eng"), [5u8; 32])
        .with_space_probe(probe(reserve(total), total));
    let (summary, events) = replace(&tight, &root, "Welt", "Erde");
    assert_eq!((summary.files_changed, summary.undo_id.clone()), (0, None));
    let skips = skipped(&events);
    assert_eq!(skips.len(), 2, "{skips:?}");
    assert!(skips.iter().all(|(_, reason)| matches!(reason, ReplaceSkip::BackupFailed(text) if text.contains("zu wenig freier Platz"))), "{skips:?}");
    assert!(tight.history().unwrap().is_empty());
    assert_eq!(read("a.txt"), "Hallo Welt\n");

    // The room cannot be read: nothing changes.
    let blind: SpaceProbe = Arc::new(|_: &Path| Err(std::io::Error::other("kein statvfs")));
    let blind =
        ReplaceJournal::open_at(dir.path().join("blind"), [5u8; 32]).with_space_probe(blind);
    let (summary, events) = replace(&blind, &root, "Welt", "Erde");
    assert_eq!(summary.files_changed, 0);
    assert!(skipped(&events)
        .iter()
        .all(|(_, reason)| matches!(reason, ReplaceSkip::BackupFailed(_))));
    assert_eq!(read("a.txt"), "Hallo Welt\n");
}

/// The history names each run's bytes, the journal's total is their sum,
/// one run is discarded with the bytes it freed; a run whose record cannot
/// be read is listed as unreadable and can be discarded too.
#[test]
fn replace_rest_task_journal_history_sizes_and_discard_per_run() {
    let (dir, root) = tree();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [6u8; 32]);
    assert_eq!(journal.total_bytes(), 0);
    let first = replace(&journal, &root, "Welt", "Erde").0.undo_id.unwrap();
    let second = replace(&journal, &root, "Erde", "Mond").0.undo_id.unwrap();
    let runs = journal.history().unwrap();
    assert_eq!(runs.len(), 2);
    for run in &runs {
        // Each run keeps the sealed original of the large file at least.
        assert!(run.bytes > 512 * 1024, "{} {}", run.id, run.bytes);
    }
    let sum: u64 = runs.iter().map(|run| run.bytes).sum();
    assert_eq!(journal.total_bytes(), sum);
    let freed = journal.discard(&first).unwrap();
    assert_eq!(
        Some(freed),
        runs.iter().find(|run| run.id == first).map(|run| run.bytes)
    );
    let left = journal.history().unwrap();
    assert_eq!(
        left.iter().map(|run| run.id.as_str()).collect::<Vec<_>>(),
        [second.as_str()]
    );
    assert_eq!(journal.total_bytes(), sum - freed);
    // A run folder with a record of another key.
    let broken = dir.path().join("journal").join("20261128-000000-0000abcd");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("run.sealed"), b"kein Journal").unwrap();
    let listed = journal.history().unwrap();
    let unreadable = listed
        .iter()
        .find(|run| run.id == "20261128-000000-0000abcd")
        .expect("listed");
    assert_eq!(
        (unreadable.state, unreadable.bytes),
        (ReplaceRunState::Unreadable, 12)
    );
    assert_eq!(unreadable.state.key(), "unreadable");
    assert_eq!(journal.discard("20261128-000000-0000abcd").unwrap(), 12);
    assert_eq!(journal.history().unwrap().len(), 1);
}
