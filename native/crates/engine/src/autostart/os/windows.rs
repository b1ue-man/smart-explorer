#[path = "windows_launch.rs"]
mod windows_launch;
use windows_launch::{spawn_launch_plan, DaemonLaunchPlan};

const RUN_VALUE: &str = "SmartExplorerSync";
/// Run value of the drive restore (DRV-M3, strand S2 C2).
const DRIVES_RUN_VALUE: &str = "SmartExplorerDrives";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn daemon_exe_for(exe: std::path::PathBuf) -> std::path::PathBuf {
    exe
}

fn daemon_exe() -> std::io::Result<std::path::PathBuf> {
    std::env::current_exe().map(daemon_exe_for)
}

fn logon_exe_for(exe: &std::path::Path) -> Option<std::path::PathBuf> {
    let name = exe.file_name().and_then(|name| name.to_str())?;
    if !name.eq_ignore_ascii_case("se.exe") && !name.eq_ignore_ascii_case("se") {
        return Some(exe.to_path_buf());
    }
    ["smart_explorer.exe", "Smart Explorer.exe"]
        .into_iter()
        .map(|name| exe.with_file_name(name))
        .find(|candidate| candidate.is_file())
}

fn run_command_for(exe: &std::path::Path) -> String {
    format!(
        "\"{}\" --sync-daemon",
        exe.to_string_lossy().replace('/', "\\")
    )
}

fn drive_run_command_for(exe: &std::path::Path) -> String {
    format!(
        "\"{}\" --sync-daemon --drive-restore",
        exe.to_string_lossy().replace('/', "\\")
    )
}

fn write_run_entry(exe: &std::path::Path) -> std::io::Result<()> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let exe = logon_exe_for(exe).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "Windows logon autostart requires the GUI executable beside se.exe",
        )
    })?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run, _) = hkcu.create_subkey(RUN_KEY)?;
    run.set_value(RUN_VALUE, &run_command_for(&exe))
}

fn refresh_enabled_entry(exe: &std::path::Path) -> std::io::Result<()> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
    use winreg::RegKey;
    let Some(exe) = logon_exe_for(exe) else {
        // `se.exe` is a console binary. Keeping a prior GUI Run entry is safer
        // than replacing it with a command that opens a persistent console at
        // logon when no matching GUI executable is available.
        return Ok(());
    };
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ | KEY_SET_VALUE) {
        Ok(run) => run,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    match run.get_value::<String, _>(RUN_VALUE) {
        Ok(value) if !value.is_empty() => run.set_value(RUN_VALUE, &run_command_for(&exe)),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn spawn_daemon(
    exe: &std::path::Path,
    handoff_generation: Option<&str>,
    retiring_generation: Option<&str>,
) -> std::io::Result<()> {
    let plan = DaemonLaunchPlan::build(exe, handoff_generation, retiring_generation)?;
    spawn_launch_plan(&plan)
}

/// Is the daemon registered to start at logon?
pub fn is_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey(RUN_KEY)
        .and_then(|run| run.get_value::<String, _>(RUN_VALUE))
        .map(|v| !v.is_empty())
        .unwrap_or(false)
}

/// The logon entry exists, but Windows was told to skip it (Task Manager or
/// Settings "Autostart", `StartupApproved\Run`); the settings show it.
pub fn disabled_by_system() -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, REG_BINARY};
    let key = winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
    let Ok(value) = key.and_then(|key| key.get_raw_value(RUN_VALUE)) else {
        return false;
    };
    if value.vtype != REG_BINARY || value.bytes.len() < 4 {
        return false;
    }
    let state = u32::from_le_bytes([
        value.bytes[0],
        value.bytes[1],
        value.bytes[2],
        value.bytes[3],
    ]);
    // Known Task Manager disable states only; do not guess newer encodings,
    // or modify Windows' approval metadata when refreshing our Run value.
    matches!(state, 3 | 7)
}

/// Register the daemon to start at every logon.
pub fn enable() -> std::io::Result<()> {
    write_run_entry(&daemon_exe()?)
}

/// Remove the autostart entry. A running Share session worker may remain alive,
/// but the daemon observes this setting and cancels scheduled sync work.
pub fn disable() -> std::io::Result<()> {
    delete_run_value(RUN_VALUE)
}

fn delete_run_value(name: &str) -> std::io::Result<()> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_ALL_ACCESS) {
        Ok(run) => match run.delete_value(name) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// The Run value of the drive restore exists (DRV-M3).
pub fn drive_restore_registered() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|run| run.get_value::<String, _>(DRIVES_RUN_VALUE))
        .map(|value| !value.is_empty())
        .unwrap_or(false)
}

/// Creates the Run value of the drive restore or brings its program path up
/// to date. Windows keeps its own switch apart (`StartupApproved\Run`), so a
/// value switched off in the Task Manager stays off.
pub fn register_drive_restore() -> std::io::Result<()> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let exe = logon_exe_for(&daemon_exe()?).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "Windows logon autostart requires the GUI executable beside se.exe",
        )
    })?;
    if !exe.is_file() {
        // An update renamed the running program; the worker of the new
        // program writes the value at its start.
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "the running program was replaced; the drive Run value stays unchanged",
        ));
    }
    let command = drive_run_command_for(&exe);
    let (run, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if run
        .get_value::<String, _>(DRIVES_RUN_VALUE)
        .is_ok_and(|current| current == command)
    {
        return Ok(());
    }
    run.set_value(DRIVES_RUN_VALUE, &command)
}

pub fn unregister_drive_restore() -> std::io::Result<()> {
    delete_run_value(DRIVES_RUN_VALUE)
}

/// Spawn the background daemon now (detached) so the user doesn't have to log
/// out and back in. The single-instance mutex makes a duplicate launch a no-op.
pub fn spawn_daemon_now() {
    if let Ok(exe) = daemon_exe() {
        let _ = refresh_enabled_entry(&exe);
        let _ = spawn_daemon(&exe, None, None);
    }
}

/// Spawn a replacement daemon and report executable-resolution or launch
/// failures. The handoff marker tells the child to wait for the retiring
/// instance instead of treating the singleton as an ordinary duplicate launch.
pub fn spawn_daemon_handoff_checked(
    generation: &str,
    retiring_generation: Option<&str>,
) -> std::io::Result<()> {
    let exe = daemon_exe()?;
    // A stale/unwritable optional login entry must not prevent an explicit
    // terminal or GUI request from restoring the live worker.
    let _ = refresh_enabled_entry(&exe);
    spawn_daemon(&exe, Some(generation), retiring_generation)
}

#[cfg(test)]
mod tests {
    use std::os::windows::io::AsRawHandle;

    #[test]
    fn se_uses_its_own_executable_even_with_a_gui_sibling() {
        let dir = std::env::temp_dir().join(format!(
            "smart_explorer_autostart_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let gui = dir.join("smart_explorer.exe");
        std::fs::write(&gui, b"").unwrap();

        let se = dir.join("se.exe");
        let resolved = super::daemon_exe_for(se.clone());
        assert_eq!(resolved, se);

        std::fs::remove_dir_all(dir).ok();
    }

    fn decode_env_map(block: &[u16]) -> std::collections::HashMap<String, String> {
        let mut map = std::collections::HashMap::new();
        for entry in block.split(|&u| u == 0) {
            if entry.is_empty() {
                break;
            }
            let text = String::from_utf16_lossy(entry);
            let split_at = if let Some(rest) = text.strip_prefix('=') {
                rest.find('=').map(|idx| idx + 1)
            } else {
                text.find('=')
            };
            if let Some(pos) = split_at {
                map.insert(text[..pos].to_string(), text[pos + 1..].to_string());
            }
        }
        map
    }

    #[test]
    fn handoff_command_marks_only_replacement_children() {
        let exe = std::path::Path::new(r"C:\Program Files\Smart Explorer\se.exe");
        let handoff = super::DaemonLaunchPlan::build(
            exe,
            Some("0123456789abcdef0123456789abcdef"),
            Some("fedcba9876543210fedcba9876543210"),
        )
        .unwrap();
        assert!(!handoff.inherit_handles);
        assert_eq!(
            String::from_utf16_lossy(&handoff.application[..handoff.application.len() - 1]),
            r"C:\Program Files\Smart Explorer\se.exe"
        );
        assert_eq!(
            String::from_utf16_lossy(&handoff.command_line[..handoff.command_line.len() - 1]),
            r#""C:\Program Files\Smart Explorer\se.exe" --sync-daemon"#
        );
        let handoff_env = decode_env_map(&handoff.environment);
        assert_eq!(
            handoff_env
                .get(super::super::DAEMON_HANDOFF_ENV)
                .map(String::as_str),
            Some("0123456789abcdef0123456789abcdef")
        );
        assert_eq!(
            handoff_env
                .get(super::super::DAEMON_RETIRING_GENERATION_ENV)
                .map(String::as_str),
            Some("fedcba9876543210fedcba9876543210")
        );

        let ordinary = super::DaemonLaunchPlan::build(exe, None, None).unwrap();
        assert!(!ordinary.inherit_handles);
        let ordinary_env = decode_env_map(&ordinary.environment);
        assert!(!ordinary_env.contains_key(super::super::DAEMON_HANDOFF_ENV));
        assert!(!ordinary_env.contains_key(super::super::DAEMON_RETIRING_GENERATION_ENV));
    }

    #[test]
    fn daemon_spawn_guard_clears_handle_inheritance() {
        use windows_sys::Win32::Foundation::{
            GetHandleInformation, SetHandleInformation, HANDLE_FLAG_INHERIT,
        };

        let file = tempfile::tempfile().unwrap();
        let handle = file.as_raw_handle();
        assert_ne!(
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) },
            0
        );

        let comspec = std::env::var_os("ComSpec")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows\System32\cmd.exe"));
        let plan =
            super::DaemonLaunchPlan::build_with_args(&comspec, &["/c", "exit", "0"], None, None)
                .unwrap();
        assert!(
            !plan.inherit_handles,
            "daemon launch must use bInheritHandles = FALSE"
        );
        super::spawn_launch_plan(&plan).unwrap();

        let mut flags = 0;
        assert_ne!(unsafe { GetHandleInformation(handle, &mut flags) }, 0);
        assert_eq!(
            flags & HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
            "parent handle table must not be mutated during daemon launch"
        );
        let _ = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }

    #[test]
    fn logon_entry_uses_gui_sibling_instead_of_console_se() {
        let dir = std::env::temp_dir().join(format!(
            "smart_explorer_logon_exe_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let gui = dir.join("smart_explorer.exe");
        std::fs::write(&gui, b"").unwrap();

        for (case, exe, expected) in [
            (
                "console se next to a GUI sibling",
                dir.join("se.exe"),
                Some(gui),
            ),
            (
                "standalone console se",
                std::path::PathBuf::from(r"C:\Tools\se.exe"),
                None,
            ),
        ] {
            assert_eq!(super::logon_exe_for(&exe), expected, "{case}");
        }

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn drive_run_entry_starts_the_restore_with_the_gui_executable() {
        let cases = [
            (
                "run entry quotes the GUI executable",
                super::run_command_for(std::path::Path::new(
                    r"C:\Program Files\Smart Explorer\smart_explorer.exe",
                )),
                r#""C:\Program Files\Smart Explorer\smart_explorer.exe" --sync-daemon"#,
            ),
            (
                "drive restore starts with the GUI executable",
                super::drive_run_command_for(std::path::Path::new(
                    r"C:\Program Files\Smart Explorer\Smart Explorer.exe",
                )),
                r#""C:\Program Files\Smart Explorer\Smart Explorer.exe" --sync-daemon --drive-restore"#,
            ),
        ];
        for (case, command, expected) in cases {
            assert_eq!(command, expected, "{case}");
        }
    }
}
