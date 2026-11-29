//! Lock and release rules (plan D3): mode `Allow` and `Deny` with path and
//! regex rules, `locks` and `locks_within`, Windows spelling and case.
use std::path::Path;

use super::lock_rules::{validate_scope_pattern, LockRules, ScopeMode, StateRules};

fn list(mode: ScopeMode, paths: &[&str], patterns: &[&str]) -> StateRules {
    StateRules {
        mode,
        paths: paths.iter().map(|p| p.to_string()).collect(),
        patterns: patterns.iter().map(|p| p.to_string()).collect(),
    }
}

fn rules(lists: Vec<StateRules>, fold: bool) -> LockRules {
    LockRules::compile(&lists, fold).unwrap()
}

fn locks(rules: &LockRules, path: &str) -> bool {
    rules.locks(Path::new(path))
}

fn within(rules: &LockRules, path: &str) -> bool {
    rules.locks_within(Path::new(path))
}

#[test]
fn masks_scope_task_allow_mode_locks_path_rules_and_their_subtrees() {
    let rules = rules(vec![list(ScopeMode::Allow, &["/srv/akten"], &[])], false);
    for (path, locked) in [
        ("/srv/akten", true),
        ("/srv/akten/", true),
        ("/srv/akten/2026/brief.txt", true),
        ("/srv/./akten/x", true),
        ("/srv/tmp/../akten/x", true),
        ("/srv", false),
        ("/srv/aktenkopie", false),
        ("/srv/other", false),
        ("/home/user", false),
    ] {
        assert_eq!(locks(&rules, path), locked, "{path}");
    }
    // Reading /srv recursively reaches /srv/akten; /home does not.
    assert!(within(&rules, "/srv"));
    assert!(within(&rules, "/"));
    assert!(within(&rules, "/srv/akten/sub"));
    assert!(!within(&rules, "/srv/other"));
    assert!(!within(&rules, "/srv/aktenkopie"));
    assert!(!within(&rules, "/home"));
}

#[test]
fn masks_scope_task_deny_mode_frees_only_rule_subtrees() {
    let rules = rules(vec![list(ScopeMode::Deny, &["/work/frei"], &[])], false);
    for (path, locked) in [
        ("/work/frei", false),
        ("/work/frei/a/b.txt", false),
        ("/work", true),
        ("/work/freiheit", true),
        ("/etc/passwd", true),
        ("/", true),
    ] {
        assert_eq!(locks(&rules, path), locked, "{path}");
    }
    // A free folder of a Deny list is free with its whole subtree.
    assert!(!within(&rules, "/work/frei"));
    assert!(!within(&rules, "/work/frei/a"));
    assert!(within(&rules, "/work"));
    // Without any rule a Deny list locks everything.
    let empty = self::rules(vec![list(ScopeMode::Deny, &[], &[])], false);
    assert!(locks(&empty, "/tmp/x"));
    // Two lists: a path is locked when either list locks it.
    let both = self::rules(
        vec![
            list(ScopeMode::Deny, &["/work"], &[]),
            list(ScopeMode::Allow, &["/work/geheim"], &[]),
        ],
        false,
    );
    assert!(!locks(&both, "/work/offen.txt"));
    assert!(locks(&both, "/work/geheim/a"));
    assert!(within(&both, "/work"));
    assert!(locks(&both, "/home"));
}

#[test]
fn masks_scope_task_regex_rules_match_every_folder_on_the_way() {
    // Anchored on a folder: the folder and everything below it.
    let allow = rules(
        vec![list(ScopeMode::Allow, &[], &[r"^/srv/[^/]+/kunden$"])],
        false,
    );
    assert!(locks(&allow, "/srv/a/kunden"));
    assert!(locks(&allow, "/srv/a/kunden/x/y.pdf"));
    assert!(!locks(&allow, "/srv/a/kundenliste"));
    assert!(!locks(&allow, "/srv/a"));
    // Mode Allow with a regex: a regex might meet something below.
    assert!(within(&allow, "/srv/a"));
    assert!(within(&allow, "/home"));
    // A searching regex meets any part.
    let anywhere = rules(vec![list(ScopeMode::Allow, &[], &[r"\.env$"])], false);
    assert!(locks(&anywhere, "/p/app/.env"));
    assert!(!locks(&anywhere, "/p/app/.envrc"));
    // Mode Deny with a regex: free where it meets a folder on the way.
    let deny = rules(
        vec![list(ScopeMode::Deny, &[], &[r"^/projekte/[^/]+$"])],
        false,
    );
    assert!(!locks(&deny, "/projekte/se"));
    assert!(!locks(&deny, "/projekte/se/src/main.rs"));
    assert!(locks(&deny, "/projekte"));
    assert!(locks(&deny, "/home/user/.ssh/id_ed25519"));
    assert!(!within(&deny, "/projekte/se"));
    assert!(within(&deny, "/projekte"));
    // Case counts on hosts whose paths keep case.
    assert!(!locks(&allow, "/SRV/a/KUNDEN"));
}

#[test]
fn masks_scope_task_windows_spelling_and_case() {
    let rules = rules(
        vec![
            list(
                ScopeMode::Allow,
                &[r"C:\Akten\Kunden", r"\\nas\share\Geheim"],
                &[],
            ),
            list(
                ScopeMode::Allow,
                &[],
                &[r"^c:/users/[^/]+/documents/privat"],
            ),
        ],
        true,
    );
    for (path, locked) in [
        (r"C:\Akten\Kunden", true),
        (r"c:\akten\kunden\brief.docx", true),
        ("C:/AKTEN/KUNDEN/x", true),
        (r"\\?\C:\Akten\Kunden\x", true),
        (r"\\nas\share\geheim\a.txt", true),
        (r"\\?\UNC\NAS\Share\Geheim", true),
        (r"C:\Users\Ann\Documents\Privat\tagebuch.txt", true),
        (r"C:\Users\Ann\Documents\Öffentlich", false),
        (r"C:\Akten\KundenAlt", false),
        (r"D:\Akten\Kunden", false),
    ] {
        assert_eq!(locks(&rules, path), locked, "{path}");
    }
    let paths_only = self::rules(
        vec![list(ScopeMode::Allow, &[r"C:\Akten\Kunden"], &[])],
        true,
    );
    assert!(paths_only.locks_within(Path::new(r"c:\AKTEN")));
    assert!(!paths_only.locks_within(Path::new(r"C:\Users")));
    // Without folding (Linux) the same spelling keeps case.
    let linux = self::rules(vec![list(ScopeMode::Allow, &["/srv/Akten"], &[])], false);
    assert!(!locks(&linux, "/srv/akten"));
}

#[test]
fn masks_scope_task_regex_validation_names_the_error_in_german() {
    assert_eq!(validate_scope_pattern(r"^/srv/.*").unwrap(), r"^/srv/.*");
    let error = validate_scope_pattern("(offen").unwrap_err().to_string();
    assert!(
        error.contains("Syntaxfehler im regulären Ausdruck"),
        "{error}"
    );
    assert!(validate_scope_pattern("  ").is_err());
    assert_eq!(ScopeMode::parse("gesperrt"), Some(ScopeMode::Deny));
    assert_eq!(ScopeMode::parse("allow"), Some(ScopeMode::Allow));
    assert_eq!(ScopeMode::parse("egal"), None);
}
