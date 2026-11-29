//! Names in „In Dateien ersetzen“ on the desktop (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2) without frames: the
//! dialog's switches and what they ask the core for (names only over the
//! whole folder), the confirmation with the renames and the order, and a
//! run with names over a temporary folder through the surface's own event
//! mapping into its record (renames `alt → neu`, folders marked, the reason
//! of a name kept, file rows following the new names), then „Rückgängig“
//! and the line of „Ersetzen-Verlauf“.
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::agent_proto::{ContentQuery, ContentSummary, ReplaceSelection, ReplaceSkip};
use crate::app::content_search_dialog::FindForm;
use crate::app::content_search_results::{RecordState, SearchRecord};
use crate::vfs::{BackendHandle, LocalBackend, ReplaceJournal};

use super::super::content_replace_confirm::{confirm_lines, PreviewTotals};
use super::super::content_replace_results::{
    JobSelection, RenamedEntry, ReplaceJob, ReplaceParts, SelectedHit, UndoState,
};
use super::super::content_replace_run::{request, update, ReplaceUpdate};
use super::super::content_replace_tools::history::{history_line, list_of, undo_text};
use super::super::TextPlace;

const ALL_PARTS: ReplaceParts = ReplaceParts {
    content: true,
    file_names: true,
    folder_names: true,
};

fn names_job(root: &str, selection: JobSelection, parts: ReplaceParts) -> ReplaceJob {
    let mut query = ContentQuery::text("Bericht");
    query.match_case = true;
    ReplaceJob {
        query,
        root: root.into(),
        place: TextPlace::local(),
        replacement: "Report".into(),
        selection,
        source: None,
        parts,
    }
}

#[test]
fn replace_names_task_switches_request_and_confirmation() {
    // The dialog's switches: content on, names off, as every caller before.
    let form = FindForm::default();
    assert_eq!(form.replace_parts(), ReplaceParts::default());
    assert!(form.replace_content && !form.replace_file_names && !form.replace_folder_names);
    let none = FindForm {
        replace_content: false,
        ..FindForm::default()
    };
    assert!(none.check_parts().is_err(), "nothing chosen starts nothing");
    let only_folders = FindForm {
        replace_content: false,
        replace_folder_names: true,
        ..FindForm::default()
    };
    assert_eq!(
        only_folders.check_parts(),
        Ok(ReplaceParts {
            content: false,
            file_names: false,
            folder_names: true,
        })
    );

    // Over the whole folder the core gets the names; a selection of hits
    // replaces only content.
    let all = names_job("/p", JobSelection::All, ALL_PARTS);
    let core = request(&all, true);
    assert!(core.targets.content && core.targets.file_names && core.targets.folder_names);
    let hit = SelectedHit {
        rel: "a.txt".into(),
        line: 1,
        ranges: Vec::new(),
        size: 1,
        mtime_ms: 1,
    };
    let chosen = names_job("/p", JobSelection::Hits(vec![hit]), ALL_PARTS);
    let core = request(&chosen, false);
    assert!(matches!(core.selection, ReplaceSelection::Hits(_)));
    assert!(core.targets.content && !core.targets.names());

    // The confirmation names the renames and the order.
    let totals = PreviewTotals {
        files_searched: 4,
        files_changed: 1,
        replacements: 2,
        names_changed: 3,
        ..PreviewTotals::default()
    };
    let lines = confirm_lines(&all, &totals);
    assert!(lines.contains(&"2 Stellen in 1 Datei durch „Report“ ersetzen?".to_string()));
    assert!(lines.contains(&"3 Umbenennungen der Datei- und Ordnernamen mit „Report“?".to_string()));
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("Reihenfolge: zuerst Inhalte")),
        "{lines:?}"
    );
    assert!(lines
        .iter()
        .any(|line| line.contains("„Rückgängig“ benennt zurück")));
    let names_only = ReplaceParts {
        content: false,
        ..ALL_PARTS
    };
    let lines = confirm_lines(&names_job("/p", JobSelection::All, names_only), &totals);
    assert!(
        !lines.iter().any(|line| line.contains("Stellen in")),
        "{lines:?}"
    );
    assert!(lines.iter().any(|line| line.starts_with("Nur Namen:")));
    // The selection's confirmation stays the content one.
    let lines = confirm_lines(&chosen, &totals);
    assert!(
        !lines.iter().any(|line| line.contains("Umbenennung")),
        "{lines:?}"
    );
    assert!(PreviewTotals::default().nothing());
    assert!(!PreviewTotals {
        names_changed: 1,
        ..PreviewTotals::default()
    }
    .nothing());
}

/// The tree below a temporary root: content and names with „Bericht“, and
/// one file whose new name exists already.
fn tree(root: &Path) {
    std::fs::create_dir_all(root.join("Bericht-Ordner")).unwrap();
    std::fs::write(root.join("Bericht.md"), "Bericht alt\n").unwrap();
    std::fs::write(root.join("Bericht-Ordner/Bericht2.txt"), "kein Treffer\n").unwrap();
    std::fs::write(root.join("Bericht-alt.txt"), "x\n").unwrap();
    std::fs::write(root.join("Report-alt.txt"), "y\n").unwrap();
}

fn run(
    journal: &ReplaceJournal,
    backend: &LocalBackend,
    root: &str,
    job: &ReplaceJob,
    dry_run: bool,
) -> (Vec<ReplaceUpdate>, crate::agent_proto::ReplaceSummary) {
    let updates = Mutex::new(Vec::new());
    let emit = |event: crate::agent_proto::ReplaceEvent| {
        if let Some(mapped) = update(event) {
            updates.lock().unwrap().push(mapped);
        }
        true
    };
    let summary = crate::vfs::content_replace_with(
        journal,
        backend,
        root,
        &request(job, dry_run),
        root,
        &emit,
        &AtomicBool::new(false),
    )
    .unwrap();
    (updates.into_inner().unwrap(), summary)
}

fn renamed(updates: &[ReplaceUpdate]) -> Vec<RenamedEntry> {
    updates
        .iter()
        .filter_map(|update| match update {
            ReplaceUpdate::Renamed(entry) => Some(entry.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn replace_names_task_run_with_names_shows_renames_and_undoes_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Projekte");
    tree(&path);
    let root = path.to_string_lossy().replace('\\', "/");
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [7u8; 32]);
    let backend = LocalBackend::new(&root);
    let job = names_job(&root, JobSelection::All, ALL_PARTS);
    let kept = (
        "Bericht-alt.txt".to_string(),
        ReplaceSkip::NameExists.message(),
    );

    // The dry run counts the renames and renames nothing.
    let (updates, summary) = run(&journal, &backend, &root, &job, true);
    assert_eq!(summary.names_changed, 3, "{updates:?}");
    assert_eq!(renamed(&updates).len(), 3);
    assert!(updates.contains(&ReplaceUpdate::Skipped {
        rel: kept.0.clone(),
        reason: kept.1.clone(),
    }));
    assert!(path.join("Bericht-Ordner/Bericht2.txt").is_file());

    // The run: content first, then the names, into the record.
    let (updates, summary) = run(&journal, &backend, &root, &job, false);
    assert_eq!((summary.replacements, summary.names_changed), (1, 3));
    let mut record = SearchRecord::new_replace(1, &job);
    for update in updates {
        record.apply_replace_update(update);
    }
    record.state = RecordState::Done(ContentSummary::default());
    assert_eq!(
        std::fs::read_to_string(path.join("Report.md")).unwrap(),
        "Report alt\n"
    );
    assert!(path.join("Report-Ordner/Report2.txt").is_file());
    assert!(
        path.join("Bericht-alt.txt").is_file(),
        "nothing is overwritten"
    );
    // The changed file's row follows its new name, so it opens.
    assert_eq!(record.files[0].rel, "Report.md");
    assert_eq!(record.file_slot("Report.md"), Some(0));
    assert!(record.skipped.contains(&kept), "{:?}", record.skipped);
    let header = record.header();
    assert!(
        header.contains("(1 Ersetzung in 1 Datei, 3 Umbenennungen von "),
        "{header}"
    );
    let info = record.replace.as_ref().unwrap();
    let at = |rel: &str| {
        info.renames
            .iter()
            .position(|entry| entry.rel_before == rel)
            .unwrap()
    };
    let (inner, folder) = (at("Bericht-Ordner/Bericht2.txt"), at("Bericht-Ordner"));
    assert!(inner < folder, "deepest first");
    assert!(info.renames[folder].folder && !info.renames[inner].folder);
    assert_eq!(
        info.rename_label(folder, &root).unwrap(),
        format!("Ordner umbenannt: {root}/Bericht-Ordner → Report-Ordner (1 Ersetzung)")
    );
    assert_eq!(
        info.rename_label(inner, &root).unwrap(),
        format!("Datei umbenannt: {root}/Bericht-Ordner/Bericht2.txt → Report2.txt (1 Ersetzung)")
    );
    assert_eq!(
        info.rename_current(inner).as_deref(),
        Some("Report-Ordner/Report2.txt"),
        "where the entry is now"
    );
    let id = summary.undo_id.clone().unwrap();
    let line = history_line(&list_of(&journal).unwrap().runs[0]);
    assert!(
        line.contains("1 Stelle in 1 Datei, 3 Umbenennungen, "),
        "{line}"
    );

    // „Rückgängig“: the names first, then the content; the rows follow.
    let handle: BackendHandle = Arc::new(LocalBackend::new(&root));
    let resolve = |_: &str| -> crate::vfs::VfsResult<BackendHandle> { Ok(handle.clone()) };
    let undone = journal.undo(&id, &resolve).unwrap();
    assert_eq!(undone.renames_undone.len(), 3);
    assert!(undo_text(&id, &undone).contains(" 3 Umbenennungen zurückgenommen,"));
    record.apply_undo(Ok(undone.into()));
    let info = record.replace.as_ref().unwrap();
    assert_eq!((info.renames_undone, &info.undo), (3, &UndoState::Done));
    assert!(
        record
            .header()
            .ends_with(" – rückgängig gemacht (3 Umbenennungen zurückgenommen)"),
        "{}",
        record.header()
    );
    assert_eq!(record.files[0].rel, "Bericht.md");
    assert_eq!(
        std::fs::read_to_string(path.join("Bericht.md")).unwrap(),
        "Bericht alt\n"
    );
    assert!(path.join("Bericht-Ordner/Bericht2.txt").is_file());
    assert!(!path.join("Report-Ordner").exists());
}
