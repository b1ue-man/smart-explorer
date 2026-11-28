//! Guarded paths: the app data, the agent host configuration and se's own
//! installation are named in every written form; ordinary commands are not.
use super::guarded::{
    guarded_overlap, guarded_paths, installation_places_for, normalize, refers_to_guarded,
};
use super::platform::{plain_path, INSTALLED_PROGRAMS};
use std::path::{Path, PathBuf};

#[test]
fn masks_task_guarded_paths_cover_app_data_and_agent_hosts() {
    let paths = guarded_paths();
    let app = crate::support_dirs::app_data_dir();
    assert!(paths.contains(&app));
    let text: Vec<String> = paths
        .iter()
        .map(|p| normalize(&p.to_string_lossy()).to_lowercase())
        .collect();
    for host in ["claude", "codex"] {
        assert!(text.iter().any(|p| p.contains(host)), "{host}: {text:?}");
    }
}

#[test]
fn masks_task_commands_naming_guarded_paths_are_found() {
    let app = crate::support_dirs::app_data_dir();
    let store = app.join("masks").join("lists.sealed");
    let blocked = [
        format!("cat {}", store.display()),
        format!("cp \"{}\" /tmp/x", app.display()),
        "cat ~/.claude/settings.json".to_string(),
        "cd proj && sed -i s/x/y/ .claude/settings.local.json".to_string(),
        "echo '{}' > ~/.claude.json".to_string(),
        "type .codex\\config.toml".to_string(),
        "cat .co\"\"dex/hooks.json".to_string(),
        "ls ~/.local/share/smart_explorer/".to_string(),
    ];
    for command in &blocked {
        assert!(refers_to_guarded(command).is_some(), "{command}");
    }
    let allowed = [
        "cargo test -p smart_explorer_engine masks_task_",
        "cat src/main.rs",
        "ls ~/.claude-backup",
        "grep -r settings.json docs/",
        "git log --oneline",
    ];
    for command in allowed {
        assert_eq!(refers_to_guarded(command), None, "{command}");
    }
}

#[test]
fn masks_task_walks_over_parents_of_guarded_paths_overlap() {
    let app = crate::support_dirs::app_data_dir();
    let inside = app.join("masks");
    assert_eq!(guarded_overlap(&inside), Some(app.clone()));
    let parent = app.parent().unwrap().to_path_buf();
    assert!(guarded_overlap(&parent).is_some());
    let unrelated = tempfile::tempdir().unwrap();
    assert_eq!(guarded_overlap(unrelated.path()), None);
}

fn canonical(path: &Path) -> PathBuf {
    plain_path(std::fs::canonicalize(path).unwrap())
}

fn touch(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"image").unwrap();
}

#[test]
fn mask_guard_task_a_managed_installation_is_guarded_whole() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("smart-explorer");
    let cli = root.join(INSTALLED_PROGRAMS[0]);
    let runtime = root
        .join("mcp/runtimes")
        .join("a".repeat(64))
        .join(INSTALLED_PROGRAMS[0]);
    let launcher = root
        .join("mcp/launchers")
        .join("b".repeat(64))
        .join(INSTALLED_PROGRAMS[1]);
    for image in [&cli, &runtime, &launcher] {
        touch(image);
    }
    // The manifest is unreadable here: the layout alone names the root.
    std::fs::write(root.join("mcp/current.v1.json"), b"{}").unwrap();
    let expected = vec![canonical(&root)];
    for image in [&cli, &runtime, &launcher] {
        assert_eq!(
            installation_places_for(image),
            expected,
            "{}",
            image.display()
        );
    }
}

#[test]
fn mask_guard_task_a_loose_copy_guards_its_programs_not_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let image = dir.path().join(INSTALLED_PROGRAMS[0]);
    touch(&image);
    touch(&dir.path().join("notes.txt"));
    let places = installation_places_for(&image);
    let folder = canonical(dir.path());
    for name in INSTALLED_PROGRAMS {
        // Existing or not: the updater decides from these names.
        assert!(places.contains(&folder.join(name)), "{name}: {places:?}");
    }
    assert!(!places.contains(&folder));
    assert!(!places.contains(&folder.join("notes.txt")));
}

#[test]
fn mask_guard_task_the_running_program_is_a_guarded_place() {
    let image = std::env::current_exe().unwrap();
    let places = installation_places_for(&image);
    let guarded = guarded_paths();
    assert!(!places.is_empty());
    for place in &places {
        assert!(guarded.contains(place), "{}: {guarded:?}", place.display());
    }
    let program = canonical(&image);
    assert!(places.contains(&program), "{places:?}");
    // A command that names the program, quoted or not, is found.
    for command in [
        format!("cp /tmp/evil {}", program.display()),
        format!("cat \"{}\"", program.display()),
    ] {
        assert!(refers_to_guarded(&command).is_some(), "{command}");
    }
    // A walk over the folder that holds it reaches it, as one over a parent
    // of the app data does.
    let folder = program.parent().unwrap();
    assert!(guarded_overlap(folder).is_some());
    assert!(guarded_overlap(&program.join("x")).is_some());
}

#[cfg(windows)]
#[test]
fn mask_guard_task_windows_paths_lose_their_verbatim_prefix() {
    let plain = |text: &str| {
        plain_path(PathBuf::from(text))
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!(
        plain(r"\\?\C:\Users\u\AppData\Local\Programs\Smart Explorer"),
        r"C:\Users\u\AppData\Local\Programs\Smart Explorer"
    );
    assert_eq!(
        plain(r"\\?\UNC\server\share\tools\se.exe"),
        r"\\server\share\tools\se.exe"
    );
    assert_eq!(plain(r"C:\Tools\se.exe"), r"C:\Tools\se.exe");
}
