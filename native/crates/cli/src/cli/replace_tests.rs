//! `se replace` on a local folder: its arguments, exit codes, the question
//! on a terminal and the journal's history, undo and discard.
use super::{run_with, Io, ReplaceArgs};
use crate::agent_proto::TextMode;
use crate::vfs::ReplaceJournal;
use clap::Parser;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn parse(args: &[&str]) -> Result<ReplaceArgs, String> {
    let argv = ["se", "replace"].iter().chain(args).copied();
    match super::super::Cli::try_parse_from(argv).map_err(|error| error.to_string())? {
        super::super::Cli {
            command: super::super::Command::Replace(args),
        } => Ok(args),
        _ => Err("not replace".into()),
    }
}

/// The arguments, the exit status, the question on a terminal (default
/// No), `--yes`, the journal's history, undo and discard.
#[test]
fn replace_task_cli_arguments_exit_codes_question_and_journal() {
    let args = parse(&["/srv", "(a)", "-$1-", "--regex", "--gitignore", "--dry-run"]).unwrap();
    let query = args.search.query(args.pattern.as_deref().unwrap());
    assert_eq!(
        (query.mode, query.respect_ignore_files),
        (TextMode::Regex, true)
    );
    assert_eq!(args.replacement.as_deref(), Some("-$1-"));
    assert!(args.dry_run && !args.yes && parse(&["/srv", "a", ""]).is_ok());
    assert!(parse(&["--history"]).unwrap().history);
    assert!(parse(&["/srv", "a"]).is_err() && parse(&["--undo", "x", "--history"]).is_err());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.txt");
    std::fs::write(&file, "Hallo Welt\n").unwrap();
    let root = dir.path().to_string_lossy().into_owned();
    let journal = ReplaceJournal::open_at(dir.path().join(".journal"), [3u8; 32]);
    let call = |args: &[&str], terminal: bool, answer: &str| {
        let args = parse(args).unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut input = answer.as_bytes();
        let mut io = Io {
            out: &mut out,
            err: &mut err,
            input: &mut input,
            terminal,
            journal: Some(&journal),
        };
        let code = run_with(&args, &mut io, &Arc::new(AtomicBool::new(false)));
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    };
    let (code, _, err) = call(&[&root, "Welt", "Erde"], false, "");
    assert_eq!(code, 2);
    assert!(err.contains("--yes oder --dry-run"), "{err}");
    let (code, out, _) = call(&[&root, "Welt", "Erde", "--dry-run"], false, "");
    assert_eq!(
        (code, out.as_str()),
        (0, "a.txt:1:-Hallo Welt\na.txt:1:+Hallo Erde\na.txt: 1\n")
    );
    let (code, _, err) = call(&[&root, "Welt", "Erde"], true, "\n");
    assert_eq!(code, 1);
    assert!(
        err.contains("1 Stelle in 1 Datei. Ersetzen? [j/N]") && err.contains("*.*"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "Hallo Welt\n");
    let (code, out, err) = call(&[&root, "Welt", "Erde"], true, "j\n");
    assert_eq!((code, out.as_str()), (0, "a.txt: 1\n"), "{err}");
    assert!(err.contains("Rückgängig: se replace --undo "), "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "Hallo Erde\n");
    assert_eq!(call(&[&root, "Welt", "Erde", "--yes"], false, "").0, 1);
    assert_eq!(call(&[&root, "(", "x", "--regex", "--yes"], false, "").0, 2);
    let (code, out, _) = call(&["--history", "--json"], false, "");
    assert_eq!(code, 0);
    let run: serde_json::Value = serde_json::from_str(out.lines().next().unwrap()).unwrap();
    assert_eq!(
        (run["files_changed"].as_u64(), run["state"].as_str()),
        (Some(1), Some("applied"))
    );
    let id = run["id"].as_str().unwrap().to_string();
    let (code, out, err) = call(&["--undo", &id], false, "");
    assert_eq!(
        (code, out.as_str()),
        (0, "a.txt: wiederhergestellt\n"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "Hallo Welt\n");
    assert_eq!(call(&["--discard", &id], false, "").0, 0);
    assert_eq!(call(&["--history"], false, "").1, "");
    assert_eq!(call(&["--undo", &id], false, "").0, 2);
}

fn call(journal: &ReplaceJournal, args: &[&str]) -> (i32, String, String) {
    let args = parse(args).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut input: &[u8] = b"";
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        input: &mut input,
        terminal: false,
        journal: Some(journal),
    };
    let code = run_with(&args, &mut io, &Arc::new(AtomicBool::new(false)));
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// `--history` names each run's size (text: last column, `--json`:
/// `bytes`) and the journal's total (text: standard error, `--json`: a
/// closing summary line); `--discard` deletes one run and names the bytes
/// it freed.
#[test]
fn replace_rest_task_cli_history_names_sizes_and_discards_one_run() {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("tree");
    std::fs::create_dir_all(&tree).unwrap();
    std::fs::write(tree.join("a.txt"), "Hallo Welt\n").unwrap();
    let root = tree.to_string_lossy().into_owned();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [4u8; 32]);
    assert_eq!(call(&journal, &[&root, "Welt", "Erde", "--yes"]).0, 0);
    assert_eq!(call(&journal, &[&root, "Erde", "Mond", "--yes"]).0, 0);
    let (code, out, _) = call(&journal, &["--history", "--json"]);
    assert_eq!(code, 0);
    let lines: Vec<serde_json::Value> = out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 3, "{out}");
    let bytes: Vec<u64> = lines[..2]
        .iter()
        .map(|run| run["bytes"].as_u64().unwrap())
        .collect();
    assert!(bytes.iter().all(|bytes| *bytes > 0), "{out}");
    assert_eq!(lines[2]["summary"], true);
    assert_eq!(lines[2]["runs"], 2);
    assert_eq!(
        lines[2]["total_bytes"].as_u64(),
        Some(bytes.iter().sum::<u64>())
    );
    assert_eq!(journal.total_bytes(), bytes.iter().sum::<u64>());
    let (code, out, err) = call(&journal, &["--history"]);
    assert_eq!((code, out.lines().count()), (0, 2));
    let size = crate::agent_proto::ReplaceSkip::size_text(bytes[0]);
    assert!(
        out.lines().next().unwrap().ends_with(&format!("\t{size}")),
        "{out}"
    );
    assert!(err.starts_with("Ersetzungsjournal: 2 Läufe, "), "{err}");
    assert!(err.trim_end().ends_with(" insgesamt"), "{err}");
    let id = lines[0]["id"].as_str().unwrap().to_string();
    let (code, out, err) = call(&journal, &["--discard", &id, "--json"]);
    assert_eq!(code, 0, "{err}");
    let freed: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(
        (freed["discarded"].as_str(), freed["bytes"].as_u64()),
        (Some(id.as_str()), Some(bytes[0]))
    );
    assert!(err.contains("freigegeben"), "{err}");
    let (_, out, _) = call(&journal, &["--history", "--json"]);
    assert_eq!(out.lines().count(), 2, "{out}");
    assert_eq!(call(&journal, &["--discard", &id]).0, 2);
}

/// `--names files|folders|both` chooses the names, `--names-only` turns the
/// contents off and needs `--names`; without them only the contents.
#[test]
fn replace_names_task_cli_parses_names_and_names_only() {
    let targets = |args: &[&str]| parse(args).map(|args| args.targets());
    let plain = targets(&["/srv", "a", "b"]).unwrap();
    assert!(plain.content && !plain.names());
    let both = targets(&["/srv", "a", "b", "--names", "both"]).unwrap();
    assert!(both.content && both.file_names && both.folder_names);
    let files = targets(&["/srv", "a", "b", "--names", "files", "--names-only"]).unwrap();
    assert!(!files.content && files.file_names && !files.folder_names);
    let folders = targets(&["/srv", "a", "b", "--names", "folders"]).unwrap();
    assert!(!folders.file_names && folders.folder_names);
    assert!(parse(&["/srv", "a", "b", "--names-only"]).is_err());
    assert!(parse(&["/srv", "a", "b", "--names", "all"]).is_err());
}

/// Names on a local folder: the question names the renames; a dry run prints
/// `rel_before -> rel_after` after the contents and renames nothing; a
/// names-only run renames the folder, exits 0 without replaced places,
/// gives `renamed` objects and `names_changed` with `--json`; the history
/// counts the renames and `--undo` turns them back.
#[test]
fn replace_names_task_cli_output_question_history_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let tree = dir.path().join("tree");
    std::fs::create_dir_all(tree.join("alt-ordner")).unwrap();
    let file = tree.join("alt-ordner").join("alt.txt");
    std::fs::write(&file, "alt\n").unwrap();
    let root = tree.to_string_lossy().into_owned();
    let journal = ReplaceJournal::open_at(dir.path().join("journal"), [5u8; 32]);

    let args = parse(&[&root, "alt", "neu", "--names", "files"]).unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut input: &[u8] = b"\n";
    let mut io = Io {
        out: &mut out,
        err: &mut err,
        input: &mut input,
        terminal: true,
        journal: Some(&journal),
    };
    assert_eq!(
        run_with(&args, &mut io, &Arc::new(AtomicBool::new(false))),
        1
    );
    let err = String::from_utf8(err).unwrap();
    assert!(
        err.contains("1 Stelle in 1 Datei, außerdem 1 Dateiname umbenennen. Ersetzen? [j/N]"),
        "{err}"
    );

    let (code, out, err) = call(
        &journal,
        &[&root, "alt", "neu", "--names", "both", "--dry-run"],
    );
    assert_eq!(code, 0, "{err}");
    let content = out.find("alt-ordner/alt.txt: 1").expect("the content line");
    let file_rename = out
        .find("alt-ordner/alt.txt -> alt-ordner/neu.txt\n")
        .expect("the file rename");
    let folder_rename = out
        .find("alt-ordner -> neu-ordner\n")
        .expect("the folder rename");
    assert!(
        content < file_rename && file_rename < folder_rename,
        "{out}"
    );
    assert!(
        err.contains("2 Datei- und Ordnernamen umzubenennen"),
        "{err}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "alt\n");

    let (code, out, err) = call(
        &journal,
        &[
            &root,
            "alt",
            "neu",
            "--names",
            "folders",
            "--names-only",
            "--yes",
            "--json",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let lines: Vec<serde_json::Value> = out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert_eq!(
        (
            lines[0]["renamed"].as_bool(),
            lines[0]["rel_before"].as_str(),
            lines[0]["rel_after"].as_str(),
            lines[0]["folder"].as_bool(),
            lines[0]["replacements"].as_u64()
        ),
        (
            Some(true),
            Some("alt-ordner"),
            Some("neu-ordner"),
            Some(true),
            Some(1)
        )
    );
    assert_eq!(
        (
            lines[1]["names_changed"].as_u64(),
            lines[1]["replacements"].as_u64()
        ),
        (Some(1), Some(0))
    );
    assert!(err.contains("1 Ordnername umbenannt"), "{err}");
    let moved = tree.join("neu-ordner").join("alt.txt");
    assert_eq!(std::fs::read_to_string(&moved).unwrap(), "alt\n");

    let (_, out, _) = call(&journal, &["--history", "--json"]);
    let run: serde_json::Value = serde_json::from_str(out.lines().next().unwrap()).unwrap();
    assert_eq!(run["names_changed"].as_u64(), Some(1), "{out}");
    let (_, out, _) = call(&journal, &["--history"]);
    assert!(out.contains("1 Name umbenannt"), "{out}");
    let id = run["id"].as_str().unwrap().to_string();
    let (code, out, err) = call(&journal, &["--undo", &id]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out, "neu-ordner -> alt-ordner: zurückbenannt\n");
    assert!(err.contains("1 Name zurückbenannt"), "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "alt\n");
}
