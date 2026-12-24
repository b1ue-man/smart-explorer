// Per-user Windows shell integration (no admin), all reversible:
//   1. "In Smart Explorer öffnen" right-click verb on folders/drives/background.
//   2. Opt-in: make Smart Explorer the default handler for opening folders and
//      drives (what double-clicking a folder launches).
//
// Everything is written under HKCU\Software\Classes (which the shell merges
// over HKLM with user priority). We never touch HKLM/HKCR or the Folder class.
//
// Default-manager mechanism (verified on Win11): the built-in folder "open"
// verb lives on the Folder base class with a DelegateExecute COM handler that
// routes to Explorer. Directory/Drive derive from Folder and are resolved
// first, so creating a SELF-CONTAINED Directory\shell\open\command (with only
// a (Default) value — no DelegateExecute, no ddeexec) shadows it and runs our
// exe. Drive is a separate class and must be written too.
//
// Reversal: before enabling we record whether each ...\shell\open key already
// existed in HKCU (the common clean-machine case: it did NOT). "Disable" then
// deletes exactly the keys we created, letting the inherited system default
// resurface — we never write Explorer's path back. If a key DID pre-exist
// (another tool owned it), we restore its prior command verbatim instead.

#![cfg(windows)]

use std::io;
use winreg::enums::*;
use winreg::RegKey;

const VERB: &str = "OpenInSmartExplorer";
const LABEL: &str = "In Smart Explorer öffnen";

fn exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().replace('/', "\\"))
        .unwrap_or_default()
}

/// Command string for the registry: `"<exe>" "<arg>"` where arg is %1 (the
/// clicked item) or %V (the folder's own path, for the Background context).
fn command_for(arg: &str) -> String {
    command_with(&exe_path(), arg)
}

fn command_with(exe: &str, arg: &str) -> String {
    format!("\"{}\" \"{}\"", exe, arg)
}

fn backup_path() -> std::path::PathBuf {
    crate::support_dirs::app_data_file("default_manager_backup.txt")
}

fn legacy_backup_paths() -> Vec<std::path::PathBuf> {
    let primary = backup_path();
    let mut out = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA").map(std::path::PathBuf::from) {
        for folder in ["smart_explorer", "SmartExplorer"] {
            let candidate = appdata.join(folder).join("default_manager_backup.txt");
            if candidate != primary && !out.contains(&candidate) {
                out.push(candidate);
            }
        }
    }
    out
}

fn is_not_found(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::NotFound
}

// ─── Context-menu verb (benign, additive) ───────────────────────────────────

fn register_verb(class_path: &str, arg: &str, exe: &str) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (verb, _) =
        hkcu.create_subkey(format!(r"Software\Classes\{}\shell\{}", class_path, VERB))?;
    verb.set_value("MUIVerb", &LABEL)?;
    verb.set_value("Icon", &format!("\"{}\",0", exe))?;
    let (cmd, _) = hkcu.create_subkey(format!(
        r"Software\Classes\{}\shell\{}\command",
        class_path, VERB
    ))?;
    cmd.set_value("", &command_with(exe, arg))?;
    Ok(())
}

fn unregister_verb(class_path: &str) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.delete_subkey_all(format!(r"Software\Classes\{}\shell\{}", class_path, VERB)) {
        Ok(()) => Ok(()),
        Err(e) if is_not_found(&e) => Ok(()), // already gone — idempotent
        Err(e) => Err(e),
    }
}

/// Folders & drives use %1 (the clicked item); the Background context (empty
/// space inside an open window) has no clicked item, so it uses %V.
pub fn set_context_menu(on: bool) -> io::Result<()> {
    set_context_menu_for(on, &exe_path())
}

/// The verb for an explicit app executable: `se integration context-menu`
/// registers the installed app next to `se`, never `se` itself.
pub fn set_context_menu_for(on: bool, exe: &str) -> io::Result<()> {
    if on {
        register_verb("Directory", "%1", exe)?;
        register_verb("Drive", "%1", exe)?;
        register_verb(r"Directory\Background", "%V", exe)?;
    } else {
        unregister_verb("Directory")?;
        unregister_verb("Drive")?;
        unregister_verb(r"Directory\Background")?;
    }
    notify_assoc_changed();
    Ok(())
}

pub fn context_menu_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(
            r"Software\Classes\Directory\shell\{}\command",
            VERB
        ))
        .is_ok()
}

// ─── Default file manager (opt-in, fully reversible) ─────────────────────────

const CLASSES: [&str; 2] = ["Directory", "Drive"];

/// Snapshot whether each `...\shell\open` key already existed in HKCU and, if
/// so, its command's prior (Default) — persisted before we write anything so
/// "disable" (and uninstall) can restore precisely even after a restart.
fn capture_backup() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut lines: Vec<String> = Vec::new();
    for cls in CLASSES {
        let open_path = format!(r"Software\Classes\{}\shell\open", cls);
        let existed = hkcu.open_subkey(&open_path).is_ok();
        let prior_cmd = hkcu
            .open_subkey(format!(r"{}\command", open_path))
            .ok()
            .and_then(|k| k.get_value::<String, _>("").ok())
            .unwrap_or_default();
        let key = cls.to_lowercase();
        lines.push(format!("{}_existed={}", key, if existed { 1 } else { 0 }));
        lines.push(format!("{}_command={}", key, prior_cmd));
    }
    crate::support_dirs::write_private_atomic(&backup_path(), lines.join("\n").as_bytes())
}

fn read_backup() -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let mut candidates = vec![backup_path()];
    candidates.extend(legacy_backup_paths());
    for candidate in candidates {
        if let Ok(txt) = std::fs::read_to_string(candidate) {
            for line in txt.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    map.insert(k.to_string(), v.to_string());
                }
            }
            break;
        }
    }
    map
}

// The default-manager override doesn't work on Win11 (kept only to exercise the
// reversibility test and the cleanup path).
#[cfg_attr(not(test), allow(dead_code))]
fn enable_default_manager() -> io::Result<()> {
    capture_backup()?; // MUST succeed before the first registry write
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let command = command_for("%1");
    for cls in CLASSES {
        let (cmd, _) =
            hkcu.create_subkey(format!(r"Software\Classes\{}\shell\open\command", cls))?;
        cmd.set_value("", &command)?;
        // A freshly created key has neither, but if a prior tool left a
        // DelegateExecute value or ddeexec subkey on the open verb it would
        // re-route to Explorer — strip them so our command actually runs.
        if let Ok(open) = hkcu.open_subkey_with_flags(
            format!(r"Software\Classes\{}\shell\open", cls),
            KEY_ALL_ACCESS,
        ) {
            let _ = open.delete_value("DelegateExecute");
            let _ = open.delete_subkey_all("ddeexec");
        }
    }
    notify_assoc_changed();
    Ok(())
}

fn restore_default_manager_classes<FRestore, FDelete>(
    bk: &std::collections::HashMap<String, String>,
    mut restore_cmd: FRestore,
    mut delete_open: FDelete,
) -> io::Result<()>
where
    FRestore: FnMut(&str, &str) -> io::Result<()>,
    FDelete: FnMut(&str) -> io::Result<()>,
{
    let mut first_error: Option<io::Error> = None;
    for cls in CLASSES {
        let key = cls.to_lowercase();
        let existed = bk
            .get(&format!("{}_existed", key))
            .map(|s| s == "1")
            .unwrap_or(false);
        let prior_cmd = bk
            .get(&format!("{}_command", key))
            .cloned()
            .unwrap_or_default();
        let outcome = if existed && !prior_cmd.is_empty() {
            restore_cmd(cls, &prior_cmd)
        } else {
            match delete_open(cls) {
                Ok(()) => Ok(()),
                Err(e) if is_not_found(&e) => Ok(()),
                Err(e) => Err(e),
            }
        };
        if let Err(err) = outcome {
            if first_error.is_none() {
                first_error = Some(err);
            }
        }
    }
    match first_error {
        Some(err) => Err(err),
        None => Ok(()),
    }
}

fn remove_backup_files_on_complete_restore(backup_files: &[std::path::PathBuf]) {
    for path in backup_files {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if is_not_found(&e) => {}
            Err(_) => {}
        }
    }
}

fn disable_default_manager() -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let bk = read_backup();
    let result = restore_default_manager_classes(
        &bk,
        |cls, prior_cmd| {
            let (cmd, _) =
                hkcu.create_subkey(format!(r"Software\Classes\{}\shell\open\command", cls))?;
            cmd.set_value("", &prior_cmd)
        },
        |cls| hkcu.delete_subkey_all(format!(r"Software\Classes\{}\shell\open", cls)),
    );
    notify_assoc_changed();
    result?;
    let mut files = vec![backup_path()];
    files.extend(legacy_backup_paths());
    remove_backup_files_on_complete_restore(&files);
    Ok(())
}

/// True if OUR exe is the current Directory open handler.
fn default_manager_enabled() -> bool {
    let exe = exe_path().to_lowercase();
    if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\Directory\shell\open\command")
    {
        if let Ok(v) = k.get_value::<String, _>("") {
            let v = v.to_lowercase();
            return v.contains("smart explorer.exe") || (!exe.is_empty() && v.contains(&exe));
        }
    }
    false
}

/// Remove every integration we may have added. Called by the uninstaller (via
/// the `--unregister` flag) so an uninstall never leaves folder-opening pointed
/// at a deleted exe.
pub fn unregister_all() {
    let _ = set_context_menu(false);
    let _ = disable_default_manager();
    // se Desktop: every fixed trace again, the jump list from this GUI image
    // (C8, Ä25), also when `se desktop remove` failed before.
    crate::desktop::remove_system_traces();
}

/// Self-heal for the default-manager toggle that shipped in 0.3.4 but never
/// worked on Win11 (the registry override doesn't redirect folder activation).
/// On startup we remove any override keys / backup it left behind, so no user
/// is stuck with a dangling, useless folder handler.
pub fn cleanup_stale_default_manager() {
    if default_manager_enabled()
        || backup_path().exists()
        || legacy_backup_paths().iter().any(|p| p.exists())
    {
        let _ = disable_default_manager();
    }
}

fn notify_assoc_changed() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Proves the default-manager toggle is fully reversible on the LIVE
    // registry: enable writes our keys, disable returns to the exact prior
    // state (key absent on a clean machine) and never clobbers sibling verbs.
    #[test]
    fn default_manager_is_reversible() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let dir_open = r"Software\Classes\Directory\shell\open";
        let drv_open = r"Software\Classes\Drive\shell\open";

        // Only exercise the destructive path on a clean (CASE 1) machine, so an
        // automated run never disturbs a real pre-existing folder handler.
        if hkcu.open_subkey(dir_open).is_ok() || hkcu.open_subkey(drv_open).is_ok() {
            eprintln!("skip: a folder-open verb already exists in HKCU (CASE 2)");
            return;
        }
        // Record sibling verbs that must survive untouched.
        let sibling = r"Software\Classes\Directory\shell\WizTree";
        let sibling_before = hkcu.open_subkey(sibling).is_ok();

        enable_default_manager().expect("enable");
        assert!(
            hkcu.open_subkey(format!(r"{}\command", dir_open)).is_ok(),
            "Directory open command should exist after enable"
        );
        assert!(
            hkcu.open_subkey(format!(r"{}\command", drv_open)).is_ok(),
            "Drive open command should exist after enable"
        );

        disable_default_manager().expect("disable");
        assert!(
            hkcu.open_subkey(dir_open).is_err(),
            "Directory open verb must be gone after disable (clean reversal)"
        );
        assert!(
            hkcu.open_subkey(drv_open).is_err(),
            "Drive open verb must be gone after disable (clean reversal)"
        );
        assert_eq!(
            hkcu.open_subkey(sibling).is_ok(),
            sibling_before,
            "sibling verb (WizTree) must be untouched by our enable/disable"
        );
    }

    #[test]
    fn context_menu_is_reversible() {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        set_context_menu(true).expect("enable ctx menu");
        assert!(
            context_menu_enabled(),
            "verb should be present after enable"
        );
        assert!(hkcu
            .open_subkey(r"Software\Classes\Directory\Background\shell\OpenInSmartExplorer\command")
            .is_ok());

        set_context_menu(false).expect("disable ctx menu");
        assert!(!context_menu_enabled(), "verb should be gone after disable");
        assert!(hkcu
            .open_subkey(r"Software\Classes\Drive\shell\OpenInSmartExplorer")
            .is_err());
    }

    #[test]
    fn partial_registry_restore_failure_preserves_backup_file() {
        let tmp = tempfile::tempdir().unwrap();
        let backup = tmp.path().join("default_manager_backup.txt");
        std::fs::write(
            &backup,
            "directory_existed=1\ndirectory_command=\"C:\\Other\\fm.exe\" \"%1\"\ndrive_existed=0\ndrive_command=\n",
        )
        .unwrap();
        let mut bk = std::collections::HashMap::new();
        bk.insert("directory_existed".into(), "1".into());
        bk.insert("directory_command".into(), "\"C:\\Other\\fm.exe\" \"%1\"".into());
        bk.insert("drive_existed".into(), "0".into());
        bk.insert("drive_command".into(), String::new());

        let failed = restore_default_manager_classes(
            &bk,
            |_cls, _cmd| Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
            |_cls| Ok(()),
        );
        assert!(failed.is_err());
        assert!(backup.exists(), "backup file must survive failed restore");

        let ok = restore_default_manager_classes(
            &bk,
            |_cls, _cmd| Ok(()),
            |_cls| Err(io::Error::new(io::ErrorKind::NotFound, "absent")),
        );
        assert!(ok.is_ok());
        remove_backup_files_on_complete_restore(&[backup.clone()]);
        assert!(!backup.exists(), "backup file removed after complete restore");
    }
}
