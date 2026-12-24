//! The names of "Replace in Files" on a local folder (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2): the content first and read
//! back, then the names of files (also binary ones) and folders, deepest
//! first, the root keeping its name; collisions, taken names and invalid
//! names stay with their reason; a change of case alone; undo brings names
//! and contents back; a dry run and a cancel change nothing.
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use super::{order, Planned};
use crate::agent_proto::{ContentQuery, TextMode};
use crate::vfs::{
    content_replace_with, BackendHandle, LocalBackend, ReplaceEvent, ReplaceJournal,
    ReplaceRequest, ReplaceRunState, ReplaceSelection, ReplaceSummary, ReplaceTargets,
};

const ALL: ReplaceTargets = ReplaceTargets {
    content: true,
    file_names: true,
    folder_names: true,
};

struct Fixture {
    dir: tempfile::TempDir,
    root: String,
    journal: ReplaceJournal,
}

/// An empty root folder named `name` with its journal beside it.
fn fixture(name: &str) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(name);
    std::fs::create_dir_all(&root).unwrap();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [5u8; 32]);
    Fixture {
        root: root.to_string_lossy().replace('\\', "/"),
        dir,
        journal,
    }
}

impl Fixture {
    fn at(&self, rel: &str) -> std::path::PathBuf {
        Path::new(&self.root).join(rel)
    }

    fn write(&self, rel: &str, content: &[u8]) {
        let path = self.at(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.at(rel)).unwrap()
    }

    /// The names the folder `rel` lists, sorted.
    fn names(&self, rel: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.at(rel))
            .unwrap()
            .map(|item| item.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn run(&self, request: &ReplaceRequest, cancel: bool) -> (ReplaceSummary, Vec<ReplaceEvent>) {
        let backend = LocalBackend::new(&self.root);
        let events = Mutex::new(Vec::new());
        let emit = |event: ReplaceEvent| {
            events.lock().unwrap().push(event);
            true
        };
        let cancel = AtomicBool::new(cancel);
        let summary = content_replace_with(
            &self.journal,
            &backend,
            &self.root,
            request,
            &self.root,
            &emit,
            &cancel,
        )
        .unwrap();
        (summary, events.into_inner().unwrap())
    }

    fn undo(&self, id: &str) -> crate::vfs::UndoSummary {
        let backend: BackendHandle = Arc::new(LocalBackend::new(&self.root));
        self.journal.undo(id, &|_| Ok(backend.clone())).unwrap()
    }
}

fn request(
    mode: TextMode,
    pattern: &str,
    replacement: &str,
    targets: ReplaceTargets,
) -> ReplaceRequest {
    let mut query = ContentQuery::text(pattern);
    query.mode = mode;
    query.match_case = true;
    ReplaceRequest {
        query,
        replacement: replacement.to_string(),
        selection: ReplaceSelection::All,
        dry_run: false,
        targets,
    }
}

/// `(rel_before, rel_after, folder)` of every `Renamed`, in order.
fn renamed(events: &[ReplaceEvent]) -> Vec<(String, String, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            ReplaceEvent::Renamed {
                rel_before,
                rel_after,
                folder,
                ..
            } => Some((rel_before.clone(), rel_after.clone(), *folder)),
            _ => None,
        })
        .collect()
}

/// The reason keys of the skips, by path.
fn skips(events: &[ReplaceEvent]) -> BTreeMap<String, &'static str> {
    events
        .iter()
        .filter_map(|event| match event {
            ReplaceEvent::Skipped { rel, reason } => Some((rel.clone(), reason.key())),
            _ => None,
        })
        .collect()
}

fn owned(items: &[(&str, &str, bool)]) -> Vec<(String, String, bool)> {
    items
        .iter()
        .map(|(before, after, folder)| (before.to_string(), after.to_string(), *folder))
        .collect()
}

/// Content first and read back, then the names deepest first (also of a
/// binary file); the root keeps its name; undo restores names and content.
#[test]
fn replace_names_task_content_then_names_deepest_first_and_undo() {
    let fixture = fixture("Welt");
    fixture.write("Welt.txt", b"Welt\n");
    fixture.write("WeltOrdner/Welt-innen.txt", b"Hallo Welt\n");
    fixture.write("WeltOrdner/sub/Welt.bin", b"\0Welt");
    fixture.write("andere.txt", b"keine Treffer\n");
    let (summary, events) = fixture.run(&request(TextMode::Normal, "Welt", "Erde", ALL), false);
    assert_eq!(
        (
            summary.files_changed,
            summary.replacements,
            summary.names_changed
        ),
        (2, 2, 4),
        "{events:?}"
    );
    assert!(!summary.canceled);
    assert_eq!(
        renamed(&events),
        owned(&[
            ("WeltOrdner/sub/Welt.bin", "WeltOrdner/sub/Erde.bin", false),
            (
                "WeltOrdner/Welt-innen.txt",
                "WeltOrdner/Erde-innen.txt",
                false
            ),
            ("Welt.txt", "Erde.txt", false),
            ("WeltOrdner", "ErdeOrdner", true),
        ])
    );
    // The binary file is no text to replace in, but its name is replaced.
    assert_eq!(
        skips(&events).get("WeltOrdner/sub/Welt.bin"),
        Some(&"binary")
    );
    assert_eq!(fixture.read("Erde.txt"), b"Erde\n");
    assert_eq!(fixture.read("ErdeOrdner/Erde-innen.txt"), b"Hallo Erde\n");
    assert_eq!(fixture.read("ErdeOrdner/sub/Erde.bin"), b"\0Welt");
    assert_eq!(fixture.names(""), ["Erde.txt", "ErdeOrdner", "andere.txt"]);
    // The root keeps its name.
    assert!(fixture.dir.path().join("Welt").is_dir());
    assert!(!fixture.dir.path().join("Erde").exists());
    let id = summary.undo_id.clone().expect("undo id");
    let history = fixture.journal.history().unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!((history[0].files_changed, history[0].names_changed), (2, 4));
    let undone = fixture.undo(&id);
    assert!(undone.skipped.is_empty(), "{:?}", undone.skipped);
    assert_eq!(undone.renames_undone.len(), 4);
    let mut restored = undone.restored.clone();
    restored.sort();
    assert_eq!(restored, ["Welt.txt", "WeltOrdner/Welt-innen.txt"]);
    assert_eq!(fixture.names(""), ["Welt.txt", "WeltOrdner", "andere.txt"]);
    assert_eq!(fixture.names("WeltOrdner"), ["Welt-innen.txt", "sub"]);
    assert_eq!(fixture.names("WeltOrdner/sub"), ["Welt.bin"]);
    assert_eq!(fixture.read("Welt.txt"), b"Welt\n");
    assert_eq!(fixture.read("WeltOrdner/Welt-innen.txt"), b"Hallo Welt\n");
    assert_eq!(
        fixture.journal.history().unwrap()[0].state,
        ReplaceRunState::Undone
    );
}

/// Names only: two entries that would share a name, a name another entry
/// has, an empty name and a hidden folder keep their names with the reason;
/// a folder and the file in it are renamed and come back with undo; the
/// content stays; a cancel renames nothing.
#[test]
fn replace_names_task_conflicts_keep_names_and_names_only_leave_content() {
    let fixture = fixture("baum");
    fixture.write("datei-alt.txt", b"-alt\n");
    fixture.write("datei-neu.txt", b"x\n");
    fixture.write("bericht-alt.txt", b"alt\n");
    fixture.write("bericht.txt", b"bleibt\n");
    fixture.write("-alt", b"leer\n");
    fixture.write("ordner-alt/notiz-alt.txt", b"notiz\n");
    fixture.write(".versteckt-alt/x.txt", b"x\n");
    let names_only = ReplaceTargets {
        content: false,
        file_names: true,
        folder_names: true,
    };
    let request = request(TextMode::Regex, "-(alt|neu)", "", names_only);
    let before = fixture.names("");
    let (canceled, _) = fixture.run(&request, true);
    assert!(canceled.canceled);
    assert_eq!(canceled.names_changed, 0);
    assert_eq!(fixture.names(""), before);
    let (summary, events) = fixture.run(&request, false);
    assert_eq!(
        (summary.files_changed, summary.names_changed),
        (0, 2),
        "{events:?}"
    );
    assert_eq!(
        renamed(&events),
        owned(&[
            ("ordner-alt/notiz-alt.txt", "ordner-alt/notiz.txt", false),
            ("ordner-alt", "ordner", true),
        ])
    );
    let expected: BTreeMap<String, &str> = [
        ("-alt", "name_invalid"),
        ("bericht-alt.txt", "name_exists"),
        ("datei-alt.txt", "name_collision"),
        ("datei-neu.txt", "name_collision"),
    ]
    .into_iter()
    .map(|(rel, key)| (rel.to_string(), key))
    .collect();
    assert_eq!(skips(&events), expected);
    assert_eq!(
        fixture.names(""),
        [
            "-alt",
            ".versteckt-alt",
            "bericht-alt.txt",
            "bericht.txt",
            "datei-alt.txt",
            "datei-neu.txt",
            "ordner"
        ]
    );
    assert_eq!(fixture.names("ordner"), ["notiz.txt"]);
    assert_eq!(fixture.read("datei-alt.txt"), b"-alt\n");
    assert_eq!(fixture.read("bericht.txt"), b"bleibt\n");
    let undone = fixture.undo(&summary.undo_id.expect("undo id"));
    assert!(undone.skipped.is_empty(), "{:?}", undone.skipped);
    assert!(undone.restored.is_empty());
    assert_eq!(fixture.names(""), before);
    assert_eq!(fixture.names("ordner-alt"), ["notiz-alt.txt"]);
}

/// A change of case alone: a dry run reports it and changes nothing (no
/// journal run); the run renames file and folder, leaves no interim name
/// and undo turns both back.
#[test]
fn replace_names_task_case_only_rename_and_dry_run_change_nothing() {
    let fixture = fixture("fall");
    fixture.write("klein.txt", b"klein\n");
    fixture.write("kleinordner/x.txt", b"x\n");
    let mut dry = request(TextMode::Normal, "klein", "Klein", ALL);
    dry.dry_run = true;
    let (preview, events) = fixture.run(&dry, false);
    assert_eq!(
        (preview.files_changed, preview.names_changed),
        (1, 2),
        "{events:?}"
    );
    assert_eq!(preview.undo_id, None);
    assert_eq!(
        renamed(&events),
        owned(&[
            ("klein.txt", "Klein.txt", false),
            ("kleinordner", "Kleinordner", true),
        ])
    );
    assert_eq!(fixture.names(""), ["klein.txt", "kleinordner"]);
    assert_eq!(fixture.read("klein.txt"), b"klein\n");
    assert!(fixture.journal.history().unwrap().is_empty());
    let (summary, events) = fixture.run(&request(TextMode::Normal, "klein", "Klein", ALL), false);
    assert_eq!(
        (summary.files_changed, summary.names_changed),
        (1, 2),
        "{events:?}"
    );
    assert_eq!(fixture.names(""), ["Klein.txt", "Kleinordner"]);
    assert_eq!(fixture.names("Kleinordner"), ["x.txt"]);
    assert_eq!(fixture.read("Klein.txt"), b"Klein\n");
    let undone = fixture.undo(&summary.undo_id.expect("undo id"));
    assert!(undone.skipped.is_empty(), "{:?}", undone.skipped);
    assert_eq!(fixture.names(""), ["klein.txt", "kleinordner"]);
    assert_eq!(fixture.read("klein.txt"), b"klein\n");
}

/// A name another entry of the folder gives up is taken after it (a chain);
/// a cycle keeps its names. Journal records from before the names stay
/// readable.
#[test]
fn replace_names_task_order_frees_names_first_and_old_records_stay_readable() {
    let planned = |from: &str, to: &str| Planned {
        parent: String::new(),
        from: from.to_string(),
        to: to.to_string(),
        folder: false,
        replacements: 1,
    };
    let key = |name: &str| name.to_lowercase();
    let chain = [planned("a", "b"), planned("b", "c"), planned("x", "X")];
    let (ordered, cyclic) = order(chain.iter().collect(), &key);
    let ordered: Vec<(&str, &str)> = ordered
        .iter()
        .map(|item| (item.from.as_str(), item.to.as_str()))
        .collect();
    assert_eq!(ordered, [("b", "c"), ("x", "X"), ("a", "b")]);
    assert!(cyclic.is_empty());
    let cycle = [planned("p", "q"), planned("q", "p")];
    let (ordered, cyclic) = order(cycle.iter().collect(), &key);
    assert!(ordered.is_empty());
    assert_eq!(cyclic.len(), 2);
    let run: crate::vfs::replace_journal::RunRecord = serde_json::from_str(
        r#"{"id":"20261128-120000-0000abcd","created_ms":1,"location":"/srv","root":"/srv",
            "pattern":"a","replacement":"b","mode":"normal","state":"applied",
            "files_changed":2,"replacements":3}"#,
    )
    .unwrap();
    assert_eq!((run.files_changed, run.names_changed), (2, 0));
    let rename: crate::vfs::replace_journal_rename::RenameRecord = serde_json::from_str(
        r#"{"index":0,"rel_before":"a","rel_after":"b","path_before":"/srv/a",
            "path_after":"/srv/b","folder":false,"replacements":1,"status":"applied"}"#,
    )
    .unwrap();
    assert_eq!(rename.via, None);
}

/// A rename chain in one folder (`a.txt -> aa.txt`, `aa.txt -> aaaa.txt`)
/// verifies every step without reporting a false `VerifyFailed` (`R1-1-004`).
#[test]
fn replace_names_task_chain_renames_verify_without_false_failure() {
    let fixture = fixture("kette");
    fixture.write("a.txt", b"eins\n");
    fixture.write("aa.txt", b"zwei\n");
    let names_only = ReplaceTargets {
        content: false,
        file_names: true,
        folder_names: false,
    };
    let mut dry = request(TextMode::Normal, "a", "aa", names_only);
    dry.dry_run = true;
    let (preview, preview_events) = fixture.run(&dry, false);
    assert_eq!(
        (preview.names_changed, preview.skipped),
        (2, 0),
        "{preview_events:?}"
    );

    let (summary, events) = fixture.run(&request(TextMode::Normal, "a", "aa", names_only), false);
    assert_eq!((summary.names_changed, summary.skipped), (2, 0), "{events:?}");
    assert_eq!(fixture.names(""), ["aa.txt", "aaaa.txt"]);
    assert_eq!(fixture.read("aa.txt"), b"eins\n");
    assert_eq!(fixture.read("aaaa.txt"), b"zwei\n");

    let id = summary.undo_id.expect("undo id");
    assert_eq!(fixture.journal.history().unwrap()[0].names_changed, 2);
    let undone = fixture.undo(&id);
    assert!(undone.skipped.is_empty(), "{:?}", undone.skipped);
    assert_eq!(undone.renames_undone.len(), 2);
    assert_eq!(fixture.names(""), ["a.txt", "aa.txt"]);
    assert_eq!(fixture.read("a.txt"), b"eins\n");
    assert_eq!(fixture.read("aa.txt"), b"zwei\n");
}

/// When a reverse rename is blocked because the former file or folder name is
/// occupied again, dependent child renames and content restores stay open
/// instead of modifying the newly created occupant (`R1-1-003`).
#[test]
fn replace_names_task_undo_blocks_content_and_children_after_name_conflict() {
    // 1. Blocked file rename with both `new_sha256` and `original_sha256` occupants.
    let file_fixture = fixture("konflikt_datei");
    file_fixture.write("Welt.txt", b"Welt\n");
    file_fixture.write("frei.txt", b"Welt\n");
    let (summary, _) = file_fixture.run(&request(TextMode::Normal, "Welt", "Erde", ALL), false);
    assert_eq!((summary.files_changed, summary.names_changed), (2, 1));
    let id = summary.undo_id.expect("undo id");

    // Occupy `Welt.txt` with bytes matching `new_sha256` ("Erde\n").
    file_fixture.write("Welt.txt", b"Erde\n");
    let first_undo = file_fixture.undo(&id);
    assert_eq!(first_undo.restored, ["frei.txt"]);
    assert_eq!(file_fixture.read("frei.txt"), b"Welt\n");
    assert_eq!(file_fixture.read("Welt.txt"), b"Erde\n");
    assert_eq!(file_fixture.read("Erde.txt"), b"Erde\n");
    assert_eq!(
        file_fixture.journal.history().unwrap()[0].state,
        ReplaceRunState::PartlyUndone
    );

    // Occupy `Welt.txt` with bytes matching `original_sha256` ("Welt\n"):
    // must still NOT mark the content record restored while `Erde.txt` waits.
    file_fixture.write("Welt.txt", b"Welt\n");
    let second_undo = file_fixture.undo(&id);
    assert!(second_undo.restored.is_empty());
    assert_eq!(file_fixture.read("Erde.txt"), b"Erde\n");
    assert_eq!(
        file_fixture.journal.history().unwrap()[0].state,
        ReplaceRunState::PartlyUndone
    );

    // Free `Welt.txt`: third undo restores both name (`Erde.txt -> Welt.txt`) and content.
    std::fs::remove_file(file_fixture.at("Welt.txt")).unwrap();
    let third_undo = file_fixture.undo(&id);
    assert!(third_undo.skipped.is_empty(), "{:?}", third_undo.skipped);
    assert_eq!(third_undo.restored, ["Welt.txt"]);
    assert!(!file_fixture.at("Erde.txt").exists());
    assert_eq!(file_fixture.read("Welt.txt"), b"Welt\n");
    assert_eq!(
        file_fixture.journal.history().unwrap()[0].state,
        ReplaceRunState::Undone
    );

    // 2. Blocked parent folder rename blocks child renames and child content restores.
    let folder_fixture = fixture("konflikt_ordner");
    folder_fixture.write("WeltOrdner/Welt-innen.txt", b"Hallo Welt\n");
    let (summary, _) =
        folder_fixture.run(&request(TextMode::Normal, "Welt", "Erde", ALL), false);
    let folder_id = summary.undo_id.expect("undo id");

    // Create an unrelated `WeltOrdner/Erde-innen.txt` with matching `new_sha256`.
    folder_fixture.write("WeltOrdner/Erde-innen.txt", b"Hallo Erde\n");
    let blocked_undo = folder_fixture.undo(&folder_id);
    assert!(blocked_undo.restored.is_empty());
    assert!(blocked_undo.renames_undone.is_empty());
    assert_eq!(
        folder_fixture.read("WeltOrdner/Erde-innen.txt"),
        b"Hallo Erde\n"
    );
    assert!(!folder_fixture.at("WeltOrdner/Welt-innen.txt").exists());
    assert_eq!(
        folder_fixture.read("ErdeOrdner/Erde-innen.txt"),
        b"Hallo Erde\n"
    );

    std::fs::remove_dir_all(folder_fixture.at("WeltOrdner")).unwrap();
    let final_undo = folder_fixture.undo(&folder_id);
    assert!(final_undo.skipped.is_empty(), "{:?}", final_undo.skipped);
    assert_eq!(final_undo.restored, ["WeltOrdner/Welt-innen.txt"]);
    assert_eq!(
        folder_fixture.read("WeltOrdner/Welt-innen.txt"),
        b"Hallo Welt\n"
    );
    assert!(!folder_fixture.at("ErdeOrdner").exists());
}
