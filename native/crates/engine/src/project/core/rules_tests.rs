use super::*;

const HOST: &[&str] = &[
    ".claude/settings.json",
    ".claude/settings.local.json",
    ".claude.json",
    ".codex/config.toml",
    ".codex/hooks.json",
    ".codex/requirements.toml",
];

fn rules(lines: &[&str]) -> ProjectRules {
    let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    ProjectRules::compile(&lines, HOST).unwrap()
}

#[test]
fn project_rules_keep_sources_named_like_build_output_inside_src() {
    let rules = rules(&[]);
    assert!(!rules.excludes("native/src/bin/se.rs", false));
    assert!(!rules.excludes("native/src/bin", true));
    assert!(rules.excludes("native/target", true));
    assert!(rules.excludes("native/target/debug/se", false));
    assert!(rules.excludes("web/node_modules", true));
    assert!(rules.excludes("pkg/foo.egg-info", true));
    assert!(rules.excludes("a/b/__pycache__/x.pyc", false));
    assert!(rules.excludes(".git", true));
    assert!(!rules.excludes("src/main.rs", false));
    assert!(!rules.excludes("src/targets.rs", false));

    // A work folder's setup decides paths relative to it (Tor 2 R1-B-01):
    // in a work folder inside a folder named `src` nothing is outside `src`.
    let within = |folder: &str, lines: &[&str]| {
        let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
        ProjectRules::compile_in(&lines, HOST, folder).unwrap()
    };
    let src = within("src", &[]);
    assert!(!src.excludes("bin/tool.rs", false));
    assert!(!src.excludes("bin", true));
    assert!(!src.excludes("a/build", true));
    assert!(src.excludes("web/node_modules", true));
    assert!(!within("native/src", &[]).excludes("bin", true));
    let native = within("native", &[]);
    assert!(native.excludes("target", true));
    assert!(!native.excludes("src/bin/se.rs", false));
    // A project rule still beats the built-in re-include.
    assert!(within("src", &["/bin"]).excludes("bin", true));

    // Tor 2 R12-N-02, R13-N-02: the pairs compare paths without letter case
    // on every platform, so a work folder `Src` is that `src`, and the lists
    // decide `Bin` as `bin` and `SRC/tools/Bin` as `src/tools/bin`.
    let folded = |folder: &str| ProjectRules::compile_in(&[], HOST, folder).unwrap();
    assert!(!folded("Src").excludes("tools/bin", true));
    assert!(!folded("native/SRC").excludes("obj", true));
    assert!(folded("src").excludes("node_modules", true));
    let root = folded(".");
    assert!(root.excludes("Bin", true));
    assert!(!root.excludes("SRC/tools/Bin", true));
    assert!(root.excludes("Web/Node_Modules", true));
}

#[test]
fn project_rules_take_dependencies_back_by_rule_and_enter_anchored_keeps() {
    let rules = rules(&[
        "# comment",
        "",
        "*.log",
        "/generated/",
        "!tools/node_modules",
        "!node_modules/pkg",
    ]);
    assert!(rules.excludes("a/b/run.log", false));
    assert!(rules.excludes("generated", true));
    assert!(
        !rules.excludes("src/generated", true),
        "anchored at the work folder"
    );
    assert!(!rules.excludes("tools/node_modules", true), "kept by `!`");
    assert!(!rules.excludes("tools/node_modules/x/index.js", false));
    assert!(rules.excludes("web/node_modules", true));
    assert!(rules.excludes("node_modules", true));
    assert!(
        rules.enters("node_modules"),
        "`!node_modules/pkg` starts below it"
    );
    assert!(!rules.enters("web/node_modules"));
    assert!(!rules.excludes("node_modules/pkg", true));
    assert!(!rules.excludes("node_modules/pkg/index.js", false));
    assert!(rules.excludes("node_modules/other/index.js", false));
}

#[test]
fn project_rules_beat_built_in_rules_and_never_take_back_fixed_paths() {
    let rules = rules(&[
        "src/gen/build/",
        "!.claude/settings.json",
        "!.se-project",
        "!.git",
    ]);
    assert!(
        rules.excludes("src/gen/build", true),
        "project rule beats the built-in re-include"
    );
    assert!(!rules.excludes("src/other/build", true));
    assert!(rules.excludes(".claude/settings.json", false));
    assert!(rules.excludes("sub/.claude/settings.local.json", false));
    assert!(rules.excludes(".se-project/state/x.json", false));
    assert!(
        !rules.excludes(".git/HEAD", false),
        "`!.git` takes the repository in"
    );
}

#[test]
fn project_rules_write_the_setup_lists_in_decision_order() {
    let rules = rules(&["dist2/", "!keepme"]);
    let setup = &rules.setup;
    assert!(setup.ignore.contains(&"**/node_modules".to_string()));
    assert!(
        setup
            .ignore
            .contains(&"**/.claude/settings.json".to_string()),
        "fixed also in ignore"
    );
    assert!(
        setup.ignore.contains(&"**/dist2".to_string()),
        "project excludes for older readers"
    );
    assert!(setup.fixed.contains(&"**/.se-project".to_string()));
    let position = |line: &str| setup.keep.iter().position(|kept| kept == line).unwrap();
    assert!(position("!**/src/**/build") < position("**/dist2"));
    assert!(position("**/dist2") < position("!**/keepme"));
    // The lists compile back to the same decisions.
    let again = ProjectRules::from_setup(setup.clone()).unwrap();
    for (path, dir) in [
        ("x/dist2", true),
        ("keepme", false),
        ("src/bin", true),
        ("bin", true),
    ] {
        assert_eq!(
            again.excludes(path, dir),
            rules.excludes(path, dir),
            "{path}"
        );
    }
}

#[test]
fn project_rules_refuse_too_many_long_or_broken_rules() {
    let many: Vec<String> = (0..=MAX_RULES).map(|i| format!("x{i}")).collect();
    assert!(ProjectRules::compile(&many, HOST).is_err());
    assert!(ProjectRules::compile(&["a".repeat(MAX_RULE_LEN + 1)], HOST).is_err());
    assert!(ProjectRules::compile(&["a\nb".into()], HOST).is_err());
    assert!(ProjectRules::compile(&["[".into()], HOST).is_err());
}
