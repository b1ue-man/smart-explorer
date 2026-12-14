//! `se replace`: Notepad++'s "Replace in Files" below a folder (plan
//! docs/plaene/2026-11-28-ersetzen-masken-shell, part C), with the search
//! options of `se grep` (`grep::SearchOptions`) plus the replacement. The
//! search runs where the files are; every changed file is published whole
//! through the backend of the place, only if unchanged since it was read,
//! after its original went encrypted into the replace journal
//! (`vfs::content_replace`). On a terminal it asks first, as Notepad++ does
//! (folder, filter) and with the number of places and files, default No;
//! without a terminal it needs `--yes` or `--dry-run`. `--history`, `--undo`
//! and `--discard` work on the journal (`replace_history.rs`): the history
//! names each run's size and the journal's total, `--discard` deletes one
//! run. A file whose backup does not fit on the journal's volume beside the
//! reserve stays unchanged and is named as skipped (`journal_full`).
//!
//! Output: per changed file `rel: N` (with `--dry-run` the lines before and
//! after as `rel:line:-text` / `rel:line:+text`), skipped files with their
//! reason and the totals on standard error; `--json` gives one object per
//! line. Exit status: 0 with replacements or renamed names, 1 without (or
//! answered No), 2 on an error, 130 after Ctrl+C; `--undo`: 0 when every
//! file has its original and every renamed entry its old name again, 1 when
//! files or names stayed as they were, 2 on an error.
//!
//! Names (plan docs/plaene/2026-11-29-namen-sperre-mcp, D2): `--names
//! files|folders|both` also replaces in the names of the files and folders
//! the search's filters admit, after the contents (the core writes and reads
//! back the contents first, then renames deepest first and lists each folder
//! again); `--names-only` leaves the contents alone. Each rename prints
//! `rel_before -> rel_after` (with `--dry-run`: the rename that would
//! happen), `--json` one object with `renamed`, `rel_before`, `rel_after`,
//! `folder` and `replacements`; the totals and the summary name
//! `names_changed`.
use super::grep::{clean, SearchOptions};
use super::target;
use crate::agent_proto::{
    ReplaceEvent, ReplaceRequest, ReplaceSelection, ReplaceSummary, ReplaceTargets,
};
use crate::share::OperationOrigin;
use crate::vfs::{BackendHandle, ReplaceJournal};
use serde_json::json;
use std::io::{self, BufRead, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const JOURNAL_ACTIONS: [&str; 3] = ["history", "undo", "discard"];

#[derive(clap::Args)]
pub(super) struct ReplaceArgs {
    #[arg(
        required_unless_present_any = JOURNAL_ACTIONS,
        help = "Folder to replace below: local path, @label:/path, endpoint, share://…, gdrive:///…"
    )]
    pub(in crate::cli) target: Option<String>,
    #[arg(
        required_unless_present_any = JOURNAL_ACTIONS,
        help = "Text to find; with --regex a regular expression, with --extended Notepad++ escapes"
    )]
    pattern: Option<String>,
    #[arg(
        required_unless_present_any = JOURNAL_ACTIONS,
        allow_hyphen_values = true,
        help = "Replacement: literal; with --extended Notepad++ escapes; with --regex Notepad++'s syntax ($1, \\1, $+{name}, \\U…\\E, ?1yes:no)"
    )]
    replacement: Option<String>,
    #[command(flatten)]
    search: SearchOptions,
    #[arg(
        long = "dry-run",
        help = "Show the lines before and after, change nothing"
    )]
    pub(in crate::cli) dry_run: bool,
    #[arg(long, help = "Replace without asking")]
    yes: bool,
    #[arg(
        long,
        value_enum,
        value_name = "WHICH",
        help = "Also replace in the names of files, folders or both, after the contents (default: no names; the target folder keeps its name)"
    )]
    names: Option<NameTargets>,
    #[arg(
        long = "names-only",
        requires = "names",
        help = "Replace only in the names chosen with --names, not in the contents"
    )]
    names_only: bool,
    #[arg(
        long,
        value_name = "ID",
        conflicts_with_all = ["history", "discard"],
        help = "Restore the files of an earlier replacement that are unchanged since"
    )]
    pub(in crate::cli) undo: Option<String>,
    #[arg(
        long,
        conflicts_with = "discard",
        help = "List earlier replacements, newest first, with the size each takes"
    )]
    pub(in crate::cli) history: bool,
    #[arg(
        long,
        value_name = "ID",
        help = "Delete an earlier replacement with its encrypted originals (frees its size)"
    )]
    pub(in crate::cli) discard: Option<String>,
    #[arg(long, help = "One JSON object per line")]
    json: bool,
}

/// The names `--names` replaces in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(super) enum NameTargets {
    Files,
    Folders,
    Both,
}

impl ReplaceArgs {
    /// What the run changes: the contents unless `--names-only`, the names
    /// `--names` chose.
    fn targets(&self) -> ReplaceTargets {
        let names = self.names;
        ReplaceTargets {
            content: !self.names_only,
            file_names: matches!(names, Some(NameTargets::Files | NameTargets::Both)),
            folder_names: matches!(names, Some(NameTargets::Folders | NameTargets::Both)),
        }
    }
}

/// Where the command writes and reads, and the journal it uses.
struct Io<'a> {
    out: &'a mut dyn Write,
    err: &'a mut dyn Write,
    input: &'a mut dyn BufRead,
    /// Standard input and error are a terminal: the command asks first.
    terminal: bool,
    /// `None` = the user's journal.
    journal: Option<&'a ReplaceJournal>,
}

pub(super) fn run(args: ReplaceArgs) -> Result<i32, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    let interrupted = cancel.clone();
    // Ctrl+C ends the run between two files; written files stay written.
    let _ = ctrlc::set_handler(move || interrupted.store(true, Ordering::SeqCst));
    let terminal = io::stdin().is_terminal() && io::stderr().is_terminal();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut err = io::stderr();
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        input: &mut input,
        terminal,
        journal: None,
    };
    let code = run_with(&args, &mut io, &cancel);
    let _ = out.flush();
    Ok(code)
}

fn run_with(args: &ReplaceArgs, io: &mut Io<'_>, cancel: &Arc<AtomicBool>) -> i32 {
    let result = if args.history {
        history::history(args, io)
    } else if let Some(id) = &args.discard {
        history::discard(args, id, io)
    } else if let Some(id) = &args.undo {
        history::undo(args, id, io)
    } else {
        replace(args, io, cancel)
    };
    result.unwrap_or_else(|error| {
        let _ = writeln!(io.err, "se replace: {error}");
        2
    })
}

fn with_journal<T>(
    io: &Io<'_>,
    act: impl FnOnce(&ReplaceJournal) -> io::Result<T>,
) -> Result<T, String> {
    let result = match io.journal {
        Some(journal) => act(journal),
        None => ReplaceJournal::open_default().and_then(|journal| act(&journal)),
    };
    result.map_err(|error| error.to_string())
}

fn replace(args: &ReplaceArgs, io: &mut Io<'_>, cancel: &Arc<AtomicBool>) -> Result<i32, String> {
    let (Some(spec), Some(pattern), Some(replacement)) =
        (&args.target, &args.pattern, &args.replacement)
    else {
        return Err("Ziel, Suchtext und Ersatztext fehlen".to_string());
    };
    let query = args.search.query(pattern);
    crate::agent_proto::prepare_content_search(&query)
        .map_err(|error| format!("ungültige Suche: {error}"))?;
    let target = target::resolve(spec, OperationOrigin::User)?;
    let location = location_of(spec, &target);
    let mut request = ReplaceRequest {
        query,
        replacement: replacement.clone(),
        selection: ReplaceSelection::All,
        dry_run: true,
        targets: args.targets(),
    };
    let place = (target.backend.clone(), target.path.clone(), location);
    if !args.dry_run && !args.yes {
        if !io.terminal {
            return Err("ohne Terminal braucht der Befehl --yes oder --dry-run".to_string());
        }
        let counts = execute(&place, &request, io.journal, cancel, &mut |_| {})
            .map_err(|error| error.to_string())?;
        if cancel.load(Ordering::SeqCst) {
            let _ = writeln!(io.err, "se replace: abgebrochen, nichts geändert");
            return Ok(130);
        }
        if counts.replacements == 0 && counts.names_changed == 0 {
            let _ = writeln!(
                io.err,
                "{}",
                totals(pattern, replacement, &counts, &request)
            );
            return Ok(1);
        }
        let _ = write!(
            io.err,
            "Sollen wirklich alle Vorkommen ersetzt werden in:\n  {spec}\nFür Dateityp: {}\n{}. Ersetzen? [j/N] ",
            args.search.filter_text(),
            question_counts(&counts, request.targets)
        );
        let _ = io.err.flush();
        let mut answer = String::new();
        let _ = io.input.read_line(&mut answer);
        if !matches!(
            answer.trim().to_lowercase().as_str(),
            "j" | "ja" | "y" | "yes"
        ) {
            let _ = writeln!(io.err, "se replace: nichts geändert");
            return Ok(1);
        }
    }
    request.dry_run = args.dry_run;
    let (json_output, out, err) = (args.json, &mut *io.out, &mut *io.err);
    let summary = execute(&place, &request, io.journal, cancel, &mut |event| {
        print_event(&event, json_output, out, err)
    })
    .map_err(|error| error.to_string())?;
    if args.json {
        let value = json!({
            "summary": true, "files_searched": summary.files_searched,
            "files_changed": summary.files_changed, "replacements": summary.replacements,
            "skipped": summary.skipped, "names_changed": summary.names_changed,
            "dry_run": args.dry_run,
            "canceled": summary.canceled, "undo_id": summary.undo_id,
        });
        let _ = writeln!(io.out, "{value}");
    }
    let _ = writeln!(
        io.err,
        "{}",
        totals(pattern, replacement, &summary, &request)
    );
    if let Some(id) = &summary.undo_id {
        let _ = writeln!(io.err, "Rückgängig: se replace --undo {id}");
    }
    Ok(
        match (
            summary.canceled,
            summary.replacements,
            summary.names_changed,
        ) {
            (true, _, _) => 130,
            (false, 0, 0) => 1,
            _ => 0,
        },
    )
}

/// The place in the journal: the target as written, a relative local path
/// made absolute (undo may run in another folder).
fn location_of(spec: &str, target: &target::Target) -> String {
    let path = std::path::Path::new(spec);
    let local = target.backend.is_local() && !spec.contains("://") && !spec.starts_with('@');
    if local && path.is_relative() {
        if let Ok(absolute) = std::path::absolute(path) {
            return absolute.to_string_lossy().into_owned();
        }
    }
    spec.to_string()
}

/// Runs the replacement on its own thread; its events go to `on_event` here.
fn execute(
    (backend, root, location): &(BackendHandle, String, String),
    request: &ReplaceRequest,
    journal: Option<&ReplaceJournal>,
    cancel: &AtomicBool,
    on_event: &mut dyn FnMut(ReplaceEvent),
) -> io::Result<ReplaceSummary> {
    let (sender, events) = crossbeam_channel::bounded::<ReplaceEvent>(1024);
    std::thread::scope(|scope| {
        let worker = scope.spawn(move || {
            let emit = |event| sender.send(event).is_ok();
            match journal {
                Some(journal) => crate::vfs::content_replace_with(
                    journal, &**backend, root, request, location, &emit, cancel,
                ),
                None => {
                    crate::vfs::content_replace(&**backend, root, request, location, &emit, cancel)
                }
            }
        });
        for event in events.iter() {
            on_event(event);
        }
        worker
            .join()
            .map_err(|_| io::Error::other("das Ersetzen ist abgestürzt"))?
    })
}

fn print_event(event: &ReplaceEvent, json: bool, out: &mut dyn Write, err: &mut dyn Write) {
    let value = match event {
        ReplaceEvent::Progress { .. } => return,
        ReplaceEvent::Renamed {
            rel_before,
            rel_after,
            ..
        } if !json => {
            let _ = writeln!(out, "{} -> {}", clean(rel_before), clean(rel_after));
            return;
        }
        ReplaceEvent::Renamed {
            rel_before,
            rel_after,
            folder,
            replacements,
        } => {
            json!({
                "renamed": true, "rel_before": rel_before, "rel_after": rel_after,
                "folder": folder, "replacements": replacements,
            })
        }
        ReplaceEvent::Skipped { rel, reason } if !json => {
            let _ = writeln!(err, "se replace: {}: {reason}", clean(rel));
            return;
        }
        ReplaceEvent::Skipped { rel, reason } => {
            json!({ "rel": rel, "skipped": reason.key(), "reason": reason.message() })
        }
        ReplaceEvent::File {
            rel, replacements, ..
        } if !json => {
            let _ = writeln!(out, "{}: {replacements}", clean(rel));
            return;
        }
        ReplaceEvent::File {
            rel,
            replacements,
            size_before: old,
            size_after: new,
        } => {
            json!({ "rel": rel, "replacements": replacements, "size_before": old, "size_after": new })
        }
        ReplaceEvent::Preview {
            rel,
            line,
            before,
            after,
            truncated: cut,
        } if json => {
            json!({ "rel": rel, "line": line, "before": before, "after": after, "truncated": cut })
        }
        ReplaceEvent::Preview {
            rel,
            line,
            before,
            after,
            ..
        } => {
            let (rel, before, after) = (clean(rel), clean(before), clean(after));
            let _ = writeln!(out, "{rel}:{line}:-{before}\n{rel}:{line}:+{after}");
            return;
        }
    };
    let _ = writeln!(out, "{value}");
}

/// The counts of the question before a run: the places and files of the
/// contents, the entries whose names would be renamed.
fn question_counts(counts: &ReplaceSummary, targets: ReplaceTargets) -> String {
    let mut parts = Vec::new();
    if targets.content {
        parts.push(format!(
            "{} in {}",
            counted(counts.replacements, "Stelle", "Stellen"),
            counted(counts.files_changed, "Datei", "Dateien")
        ));
    }
    if targets.names() {
        let (one, many) = which_names(targets);
        let names = counted(counts.names_changed, one, many);
        parts.push(if targets.content {
            format!("außerdem {names} umbenennen")
        } else {
            format!("{names} umbenennen")
        });
    }
    parts.join(", ")
}

/// The names a run renames, as one name and as several.
fn which_names(targets: ReplaceTargets) -> (&'static str, &'static str) {
    match (targets.file_names, targets.folder_names) {
        (true, true) => ("Datei- oder Ordnername", "Datei- und Ordnernamen"),
        (true, false) => ("Dateiname", "Dateinamen"),
        _ => ("Ordnername", "Ordnernamen"),
    }
}

/// Notepad++'s totals, worded as the other surfaces word them, with the
/// renamed names when the run replaces in names.
fn totals(
    pattern: &str,
    replacement: &str,
    summary: &ReplaceSummary,
    request: &ReplaceRequest,
) -> String {
    let (dry_run, targets) = (request.dry_run, request.targets);
    let mut parts = Vec::new();
    let mut notes = Vec::new();
    if targets.content {
        parts.push(format!(
            "{} in {} {}",
            counted(summary.replacements, "Stelle", "Stellen"),
            counted(summary.files_changed, "Datei", "Dateien"),
            if dry_run { "zu ersetzen" } else { "ersetzt" }
        ));
        notes.push(format!("{} durchsucht", summary.files_searched));
    }
    if targets.names() {
        let (one, many) = which_names(targets);
        parts.push(format!(
            "{} {}",
            counted(summary.names_changed, one, many),
            if dry_run { "umzubenennen" } else { "umbenannt" }
        ));
    }
    if summary.skipped > 0 {
        notes.push(format!("{} übersprungen", summary.skipped));
    }
    if summary.canceled {
        notes.push("abgebrochen".to_string());
    }
    let mut line = format!(
        "Ersetzen „{}“ → „{}“: {}",
        clean(pattern),
        clean(replacement),
        parts.join(", ")
    );
    if !notes.is_empty() {
        line.push_str(&format!(" ({})", notes.join("; ")));
    }
    line
}

/// `1 Stelle`, `2 Stellen`.
fn counted(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

#[path = "replace_history.rs"]
mod history;

#[cfg(test)]
#[path = "replace_tests.rs"]
mod tests;
