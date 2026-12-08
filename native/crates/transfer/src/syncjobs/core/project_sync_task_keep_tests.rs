//! The Project Sync fields of a setup (plan docs/plaene/2026-12-08-project-sync
//! C3, M5): `project`, `keep` and `fixed` are checked like `ignore`, and the
//! patterns a walk next to the data applies never cover a `!` line.
use super::compile_with_host;
use crate::syncjobs::SyncJob;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

fn job() -> SyncJob {
    SyncJob::new("job".into(), "/source".into(), "/target".into())
}

fn lines(patterns: &[&str]) -> Vec<String> {
    patterns.iter().map(|pattern| pattern.to_string()).collect()
}

fn regex(glob: &str) -> String {
    globset::Glob::new(glob).unwrap().regex().to_string()
}

#[test]
fn project_sync_task_setup_checks_project_id_and_rule_lines() {
    let mut valid = job();
    valid.project = Some(PROJECT.into());
    valid.keep = lines(&["!node_modules/pkg", "src/gen/build"]);
    valid.fixed = lines(&["**/.claude/settings.json"]);
    valid.validate().unwrap();
    for id in [
        "0123456789ABCDEF0123456789ABCDEF",
        "0123456789abcdef0123456789abcde",
        "0123456789abcdef0123456789abcdeg",
        "../../0123456789abcdef0123456789",
        "",
    ] {
        let mut bad = valid.clone();
        bad.project = Some(id.into());
        assert!(bad.validate().unwrap_err().contains("project"), "{id:?}");
    }
    for (keep, fixed) in [
        (vec!["!"], vec![]),
        (vec!["!["], vec![]),
        (vec![], vec!["{"]),
    ] {
        let mut bad = valid.clone();
        bad.keep = lines(&keep);
        bad.fixed = lines(&fixed);
        assert!(bad.validate().is_err(), "{keep:?} {fixed:?}");
        assert!(bad.checked_ignore().is_err(), "{keep:?} {fixed:?}");
    }
    let mut many = valid.clone();
    many.keep = vec!["a".into(); 4097];
    assert!(many.validate().is_err());
}

#[test]
fn project_sync_task_host_patterns_leave_reincluded_names_to_this_device() {
    // Without `keep` and `fixed` the job's patterns are those of before.
    let mut plain = job();
    plain.ignore = lines(&["**/node_modules", "**/*.tmp"]);
    let before = compile_with_host(&plain.ignore, false).unwrap();
    let now = plain.checked_ignore().unwrap();
    assert_eq!(now.host, before.host);
    assert!(now.keep.is_none());
    assert!(now.host.contains(&regex("**/node_modules")));

    let names = ["target", "build", "bin", "obj", "dist"];
    let mut managed = plain.clone();
    managed
        .ignore
        .extend(names.iter().map(|name| format!("**/{name}")));
    managed.ignore.push("**/.claude/settings.json".into());
    managed.keep = vec!["!node_modules/pkg".into()];
    managed
        .keep
        .extend(names.iter().map(|name| format!("!**/src/**/{name}")));
    managed.fixed = lines(&["**/.claude/settings.json"]);
    let ignore = managed.checked_ignore_for(true).unwrap();
    assert!(ignore.keep.is_some());
    let folded = |glob: &str| {
        globset::GlobBuilder::new(glob)
            .case_insensitive(true)
            .build()
            .unwrap()
            .regex()
            .to_string()
    };
    for name in ["node_modules"].into_iter().chain(names) {
        assert!(
            !ignore.host.contains(&folded(&format!("**/{name}"))),
            "{name}"
        );
    }
    assert!(ignore.host.contains(&folded("**/*.tmp")));
    assert!(ignore.host.contains(&folded("**/.claude/settings.json")));
    // The walk filter carries the rules.
    let filter = ignore.walk_filter(true, (1, 2, 3, 4));
    assert!(filter.keep.is_some());
    assert_eq!(
        (
            filter.min_size,
            filter.max_size,
            filter.after_mtime_ms,
            filter.before_mtime_ms
        ),
        (1, 2, 3, 4)
    );
}
