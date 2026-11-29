//! `se masks`: command line, values from stdin, output without values.
use super::{print, read_values, store, MasksArgs, MasksCommand, ScopeAction};
use clap::Parser;
use serde_json::json;

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    args: MasksArgs,
}

fn parse(args: &[&str]) -> MasksCommand {
    let mut all = vec!["se-masks"];
    all.extend_from_slice(args);
    Cli::try_parse_from(all).unwrap().args.command
}

#[test]
fn masks_lock_task_cli_commands_parse() {
    assert!(matches!(
        parse(&["list", "--json"]),
        MasksCommand::List { json: true }
    ));
    match parse(&[
        "add",
        "Kunden",
        "--kind",
        "fuzzy",
        "--tolerance",
        "2/1.5",
        "--label",
        "Name",
    ]) {
        MasksCommand::Add {
            list,
            kind,
            options,
            whole_input,
            json,
        } => {
            assert_eq!(
                (list.as_str(), kind.as_str(), whole_input, json),
                ("Kunden", "fuzzy", false, false)
            );
            assert_eq!(options.label.as_deref(), Some("Name"));
            assert_eq!(options.tolerance.as_deref(), Some("2/1.5"));
        }
        _ => panic!("add"),
    }
    match parse(&[
        "update",
        "1",
        "7",
        "--case-sensitive",
        "true",
        "--value-stdin",
    ]) {
        MasksCommand::Update {
            entry,
            options,
            value_stdin,
            ..
        } => {
            assert_eq!(entry, 7);
            assert_eq!(options.case_sensitive, Some(true));
            assert!(value_stdin);
        }
        _ => panic!("update"),
    }
    assert!(matches!(
        parse(&["scope", "add", "1", "@nas:/p"]),
        MasksCommand::Scope { .. }
    ));
    assert!(matches!(
        parse(&["servers", "allow", "memory"]),
        MasksCommand::Servers { .. }
    ));
    for command in ["lock", "unlock", "enable", "disable", "delete"] {
        let _ = parse(&[command, "Kunden"]);
    }
    assert!(Cli::try_parse_from(["se-masks", "show"]).is_err());
}

#[test]
fn masks_lock_task_cli_values_from_stdin() {
    let mut lines: &[u8] = b"Alpha\r\n\nBeta Gamma\n";
    assert_eq!(
        read_values(&mut lines, false).unwrap(),
        vec!["Alpha", "Beta Gamma"]
    );
    let mut whole: &[u8] = b"a\\d+\nb\n";
    assert_eq!(read_values(&mut whole, true).unwrap(), vec!["a\\d+\nb"]);
    let mut empty: &[u8] = b"\n";
    assert!(read_values(&mut empty, true).unwrap().is_empty());
}

#[test]
fn masks_lock_task_cli_entries_and_tolerances() {
    let options = super::EntryOptions {
        label: Some("Kunde".into()),
        tolerance: None,
        case_sensitive: Some(true),
        whole_word: Some(true),
        random: None,
    };
    let entry = store::new_entry("wörtlich", "Müller".into(), &options).unwrap();
    assert_eq!(entry.kind, crate::masks::EntryKind::Literal);
    assert!(entry.case_sensitive && entry.whole_word);
    assert_eq!(entry.label.as_deref(), Some("Kunde"));
    let fuzzy = store::new_entry(
        "fuzzy",
        "Schweinsbraten".into(),
        &super::EntryOptions::default(),
    )
    .unwrap();
    assert_eq!(fuzzy.tolerance, crate::masks::Tolerance::Medium);
    assert_eq!(
        store::tolerance("2/1,5").unwrap(),
        crate::masks::Tolerance::Custom {
            trim: 2,
            inner_tenths: 15
        }
    );
    assert!(store::tolerance("sehr").is_err());
    assert!(store::new_entry("glob", "x".into(), &options).is_err());
}

#[test]
fn masks_lock_task_cli_text_output_names_no_value() {
    let summary = crate::masks::ListSummary {
        id: crate::masks::ListId(3),
        name: "Kunden".into(),
        enabled: true,
        locked: true,
        scopes: vec!["/work/kunden".into()],
        scope_mode: crate::masks::ScopeMode::Allow,
        scope_patterns: vec![r"\.env$".into()],
        entries: vec![crate::masks::EntrySummary {
            id: crate::masks::EntryId(9),
            kind: crate::masks::EntryKind::Fuzzy,
            label: "Name".into(),
            case_sensitive: false,
            whole_word: false,
            tolerance: crate::masks::Tolerance::High,
        }],
        entry_random: vec![crate::masks::EntryRandom {
            entry: crate::masks::EntryId(9),
            setting: crate::masks::RandomMode::Default,
            random: true,
        }],
        assigned_values: 4,
    };
    let value = json!({"list": summary});
    let text = print::text(&value);
    assert!(
        text.starts_with(
            "3\tKunden\taktiv\tgesperrt\t1 Einträge\tstandard freigegeben\t1 Pfadregeln\t1 Regex-Regeln\n"
        ),
        "{text}"
    );
    assert!(text.contains("  ordner\tsperrt\t/work/kunden\n"), "{text}");
    assert!(text.contains("  regex\tsperrt\t\\.env$\n"), "{text}");
    assert!(text.contains("  9\tfuzzy\tName\ttoleranz high\t"), "{text}");
    // The summary type has no value field at all.
    assert!(value["list"]["entries"][0].get("value").is_none());
    let status = print::text(
        &json!({"lockdown":"on","allowed_mcp_servers":[],"hardening":{"claude":{"state":"current","path":"/etc/x"}}}),
    );
    assert!(status.contains("agenten-sperre\ton\n"), "{status}");
    assert!(status.contains("erlaubte mcp-server\tkeine\n"), "{status}");
    assert!(status.contains("  claude\tcurrent\t/etc/x\n"), "{status}");
}

/// `se masks scope add|remove … [--regex]` and `se masks mode <list>
/// allow|deny` (plan 2026-11-29 D3); the JSON of a list names mode and rules,
/// the text names whether a rule locks or frees.
#[test]
fn masks_scope_task_cli_scope_and_mode_commands_parse() {
    match parse(&[
        "scope",
        "add",
        "Kunden",
        r"^/srv/.*/akten$",
        "--regex",
        "--json",
    ]) {
        MasksCommand::Scope {
            action:
                ScopeAction::Add {
                    list,
                    target,
                    regex,
                    json,
                },
        } => {
            assert_eq!(
                (list.as_str(), target.as_str()),
                ("Kunden", r"^/srv/.*/akten$")
            );
            assert!(regex && json);
        }
        other => panic!("scope add: {other:?}"),
    }
    match parse(&["scope", "add", "1", "@nas:/p"]) {
        MasksCommand::Scope {
            action: ScopeAction::Add { regex, .. },
        } => assert!(!regex),
        other => panic!("scope add: {other:?}"),
    }
    match parse(&["scope", "remove", "1", "x$", "--regex"]) {
        MasksCommand::Scope {
            action: ScopeAction::Remove { target, regex, .. },
        } => assert!(regex && target == "x$"),
        other => panic!("scope remove: {other:?}"),
    }
    for mode in ["allow", "deny"] {
        match parse(&["mode", "Kunden", mode, "--json"]) {
            MasksCommand::Mode {
                list,
                mode: parsed,
                json,
            } => {
                assert_eq!(
                    (list.as_str(), parsed.as_str(), json),
                    ("Kunden", mode, true)
                );
                assert!(crate::masks::ScopeMode::parse(&parsed).is_some());
            }
            other => panic!("mode: {other:?}"),
        }
    }
    assert!(Cli::try_parse_from(["se-masks", "mode", "Kunden", "egal"]).is_err());
    assert!(Cli::try_parse_from(["se-masks", "mode", "Kunden"]).is_err());
    let summary = crate::masks::ListSummary {
        id: crate::masks::ListId(4),
        name: "Alles".into(),
        enabled: true,
        locked: false,
        scopes: vec!["/work/frei".into()],
        scope_mode: crate::masks::ScopeMode::Deny,
        scope_patterns: vec![],
        entries: vec![],
        entry_random: vec![],
        assigned_values: 0,
    };
    let value = json!({"list": summary});
    assert_eq!(value["list"]["scope_mode"], "deny");
    assert_eq!(value["list"]["scope_patterns"], json!([]));
    let text = print::text(&value);
    assert!(text.contains("\tstandard gesperrt\t"), "{text}");
    assert!(text.contains("  ordner\tgibt frei\t/work/frei\n"), "{text}");
}

/// `se masks add|update … --random on|off|default` and `se masks random
/// on|off|show` (plan 2026-11-29 D10); `show` names each entry's setting.
#[test]
fn masks_placeholder_task_cli_random_settings_parse_and_show() {
    match parse(&["random", "off", "--json"]) {
        MasksCommand::Random { state, json } => assert!(state == "off" && json),
        other => panic!("random: {other:?}"),
    }
    assert!(Cli::try_parse_from(["se-masks", "random", "vielleicht"]).is_err());
    match parse(&["update", "Kunden", "9", "--random", "default"]) {
        MasksCommand::Update { options, .. } => {
            let update = super::update_of(&options, None).unwrap();
            assert_eq!(update.random, Some(crate::masks::RandomMode::Default));
        }
        other => panic!("update: {other:?}"),
    }
    let options = super::EntryOptions {
        random: Some("aus".into()),
        ..Default::default()
    };
    let entry = store::new_entry("literal", "Müller".into(), &options).unwrap();
    assert_eq!(entry.random, crate::masks::RandomMode::Off);
    let wrong = super::EntryOptions {
        random: Some("bald".into()),
        ..Default::default()
    };
    assert!(store::new_entry("literal", "x".into(), &wrong).is_err());
    let summary = crate::masks::ListSummary {
        id: crate::masks::ListId(5),
        name: "Kunden".into(),
        enabled: true,
        locked: false,
        scopes: vec![],
        scope_mode: crate::masks::ScopeMode::Allow,
        scope_patterns: vec![],
        entries: vec![crate::masks::EntrySummary {
            id: crate::masks::EntryId(9),
            kind: crate::masks::EntryKind::Literal,
            label: "Name".into(),
            case_sensitive: false,
            whole_word: false,
            tolerance: crate::masks::Tolerance::Off,
        }],
        entry_random: vec![crate::masks::EntryRandom {
            entry: crate::masks::EntryId(9),
            setting: crate::masks::RandomMode::Off,
            random: false,
        }],
        assigned_values: 0,
    };
    let text = print::text(&json!({"list": summary, "random_placeholders": true}));
    assert!(
        text.contains("    zufällige platzhalter\taus\tgilt nicht\n"),
        "{text}"
    );
    assert!(text.contains("zufällige platzhalter\tan\n"), "{text}");
}
