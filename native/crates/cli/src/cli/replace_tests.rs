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
