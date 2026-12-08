//! `KeepRules` (plan docs/plaene/2026-12-08-project-sync C3, M5, A-01):
//! level rule with `ignore` before `keep`, the deepest decision wins, `!`
//! lines enter excluded folders only when anchored, `fixed` wins over every
//! `!` line, and the patterns a walk next to the data may apply.
use super::KeepRules;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

fn set(patterns: &[&str]) -> GlobSet {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(globset::Glob::new(pattern).unwrap());
    }
    builder.build().unwrap()
}

fn lines(patterns: &[&str]) -> Vec<String> {
    patterns.iter().map(|pattern| pattern.to_string()).collect()
}

fn rules(keep: &[&str], fixed: &[&str]) -> KeepRules {
    KeepRules::compile(&lines(keep), &lines(fixed), false)
        .unwrap()
        .expect("rules")
}

fn regex(glob: &str) -> String {
    GlobBuilder::new(glob).build().unwrap().regex().to_string()
}

#[test]
fn project_sync_task_keep_reincludes_below_an_excluded_folder() {
    let ignore = set(&["**/node_modules"]);
    let rules = rules(&["!node_modules/pkg"], &[]);
    // The excluded folder is entered, as it holds an anchored `!` line.
    assert!(rules.excluded(&ignore, "node_modules", true));
    assert!(rules.enters("node_modules"));
    assert!(!rules.skips(&ignore, "node_modules", true));
    for included in ["node_modules/pkg", "node_modules/pkg/index.js", "src/a.js"] {
        assert!(!rules.skips(&ignore, included, false), "{included}");
    }
    assert!(!rules.skips(&ignore, "node_modules/pkg", true));
    for excluded in ["node_modules/other", "node_modules/a.js", "x/node_modules"] {
        assert!(rules.skips(&ignore, excluded, true), "{excluded}");
    }
    assert!(rules.skips(&ignore, "node_modules/other/b.js", false));
    // An unanchored `!` line does not enter an excluded folder.
    let loose = self::rules(&["!**/pkg"], &[]);
    assert!(!loose.enters("node_modules"));
    assert!(loose.skips(&ignore, "node_modules", true));
}

#[test]
fn project_sync_task_keep_deepest_level_and_line_order_decide() {
    // Built-in exclusions with the built-in `!**/src/**/<name>` lines.
    let ignore = set(&["**/target", "**/bin", "**/build"]);
    let rules = rules(
        &["!**/src/**/bin", "!**/src/**/build", "src/gen/build"],
        &[],
    );
    assert!(!rules.skips(&ignore, "native/src/bin/se.rs", false));
    assert!(!rules.skips(&ignore, "native/src/bin", true));
    assert!(rules.skips(&ignore, "native/target", true));
    assert!(rules.skips(&ignore, "native/bin", true));
    assert!(rules.skips(&ignore, "build", true));
    assert!(!rules.skips(&ignore, "src/main/build/out.txt", false));
    // The project line after the re-include excludes again.
    assert!(rules.skips(&ignore, "src/gen/build", true));
    assert!(rules.excluded(&ignore, "src/gen/build/out.o", false));
}

#[test]
fn project_sync_task_keep_fixed_wins_over_every_include() {
    let ignore = set(&["**/.claude/settings.json", "**/.se-project"]);
    let rules = rules(
        &[
            "!.claude/settings.json",
            "!**/settings.json",
            "!.se-project/x",
        ],
        &["**/.claude/settings.json", "**/.se-project"],
    );
    for path in [".claude/settings.json", "sub/.claude/settings.json"] {
        assert!(rules.skips(&ignore, path, false), "{path}");
    }
    assert!(!rules.skips(&ignore, ".claude/other.json", false));
    assert!(rules.skips(&ignore, ".se-project", true));
    assert!(!rules.enters(".se-project"));
    assert!(rules.skips(&ignore, ".se-project/x", false));
}

#[test]
fn project_sync_task_keep_compile_rejects_bad_lines_and_is_none_when_empty() {
    assert!(KeepRules::compile(&[], &[], false).unwrap().is_none());
    for (keep, fixed) in [
        (vec!["!"], vec![]),
        (vec!["!["], vec![]),
        (vec![" "], vec![]),
        (vec![], vec!["["]),
        (vec![], vec![""]),
    ] {
        let error = KeepRules::compile(&lines(&keep), &lines(&fixed), false).unwrap_err();
        assert!(!error.is_empty(), "{keep:?} {fixed:?}");
    }
    let many = vec!["a".to_string(); 4097];
    assert!(KeepRules::compile(&many, &[], false).is_err());
    let long = vec!["a".repeat(4097)];
    assert!(KeepRules::compile(&[], &long, false).is_err());
}

#[test]
fn project_sync_task_keep_host_patterns_never_cover_an_include() {
    let names = ["node_modules", "target", "build", "bin", "obj", "dist"];
    let ignore: Vec<String> = names
        .iter()
        .map(|name| format!("**/{name}"))
        .chain([
            "**/*.tmp".to_string(),
            "**/.claude/settings.json".to_string(),
        ])
        .collect();
    let regexes: Vec<String> = ignore.iter().map(|glob| regex(glob)).collect();
    let mut keep = vec!["!node_modules/pkg".to_string()];
    keep.extend(["target", "build", "bin", "obj", "dist"].map(|n| format!("!**/src/**/{n}")));
    keep.push("**/*.log".into());
    let fixed = lines(&["**/.claude/settings.json"]);
    let rules = KeepRules::compile(&keep, &fixed, false).unwrap().unwrap();
    let host = rules.host_regexes(&ignore, regexes.clone());
    assert_eq!(
        host,
        vec![
            regex("**/*.tmp"),
            regex("**/.claude/settings.json"),
            regex("**/*.log"),
            regex("**/.claude/settings.json"),
        ]
    );
    for name in names {
        assert!(!host.contains(&regex(&format!("**/{name}"))), "{name}");
    }
    // A `!` line with another wildcard: only the `fixed` lines.
    let wild = KeepRules::compile(&lines(&["!src/*/gen"]), &fixed, false)
        .unwrap()
        .unwrap();
    assert_eq!(
        wild.host_regexes(&ignore, regexes.clone()),
        vec![regex("**/.claude/settings.json")]
    );
    // An exclusion whose wildcard reaches across `/` to an included path.
    let across = KeepRules::compile(&lines(&["!x/z/y/q"]), &[], false)
        .unwrap()
        .unwrap();
    let crossing = lines(&["x*y", "**/*.tmp"]);
    let crossing_regexes = crossing.iter().map(|glob| regex(glob)).collect();
    assert_eq!(
        across.host_regexes(&crossing, crossing_regexes),
        vec![regex("**/*.tmp")]
    );
}
