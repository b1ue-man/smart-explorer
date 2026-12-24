use std::io;
use std::path::{Path, PathBuf};

#[path = "linux_desktop_entry.rs"]
mod linux_desktop_entry;
use linux_desktop_entry::{
    refresh_enabled_entry, remove_entry, system_disabled, write_drive_entry, write_entry,
};
#[cfg(test)]
use linux_desktop_entry::quote_exec_arg;

const DESKTOP_FILE: &str = "smart-explorer-sync-daemon.desktop";
/// Login entry of the drive restore (DRV-M3, strand S2 C2).
const DRIVES_DESKTOP_FILE: &str = "smart-explorer-drives.desktop";

fn autostart_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".config")
        })
        .join("autostart")
}

fn desktop_file_path() -> PathBuf {
    autostart_dir().join(DESKTOP_FILE)
}

fn daemon_exe_for(exe: PathBuf) -> PathBuf {
    exe
}

fn daemon_exe() -> io::Result<PathBuf> {
    std::env::current_exe().map(daemon_exe_for)
}

pub fn is_enabled() -> bool {
    desktop_file_path().exists()
}

/// The login entry exists, but the desktop environment was told to skip it
/// (`Hidden=true`, `X-GNOME-Autostart-enabled=false`); the settings show it.
pub fn disabled_by_system() -> bool {
    std::fs::read_to_string(desktop_file_path())
        .map(|body| system_disabled(&body))
        .unwrap_or(false)
}

pub fn enable() -> io::Result<()> {
    let exe = daemon_exe()?;
    write_entry(&desktop_file_path(), &exe)
}

fn daemon_command(
    exe: &Path,
    handoff_generation: Option<&str>,
    retiring_generation: Option<&str>,
) -> std::process::Command {
    use std::os::unix::process::CommandExt;

    let mut command = std::process::Command::new(exe);
    command
        .arg("--sync-daemon")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(generation) = handoff_generation {
        command.env(super::DAEMON_HANDOFF_ENV, generation);
    } else {
        command.env_remove(super::DAEMON_HANDOFF_ENV);
    }
    if let Some(generation) = retiring_generation {
        command.env(super::DAEMON_RETIRING_GENERATION_ENV, generation);
    } else {
        command.env_remove(super::DAEMON_RETIRING_GENERATION_ENV);
    }

    // `CommandExt::setsid` is still unstable on the repository's stable Rust
    // toolchain. `setsid(2)` is async-signal-safe, so it is suitable for the
    // narrowly scoped post-fork hook required by `pre_exec`.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    command
}

fn spawn_daemon(
    exe: &Path,
    handoff_generation: Option<&str>,
    retiring_generation: Option<&str>,
) -> io::Result<()> {
    spawn_daemon_reaped(exe, handoff_generation, retiring_generation).map(|_| ())
}

fn spawn_daemon_reaped(
    exe: &Path,
    handoff_generation: Option<&str>,
    retiring_generation: Option<&str>,
) -> io::Result<u32> {
    let mut child = daemon_command(exe, handoff_generation, retiring_generation).spawn()?;
    let pid = child.id();
    let _ = std::thread::Builder::new()
        .name("autostart-daemon-reap".into())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(pid)
}

pub fn disable() -> io::Result<()> {
    remove_entry(&desktop_file_path())
}

/// The login entry of the drive restore exists (DRV-M3).
pub fn drive_restore_registered() -> bool {
    drives_file_path().exists()
}

/// Creates the login entry of the drive restore or brings its program path up
/// to date. An entry the desktop switched off (`Hidden=true`,
/// `X-GNOME-Autostart-enabled=false`) stays as it is.
pub fn register_drive_restore() -> io::Result<()> {
    let exe = daemon_exe()?;
    if !exe.is_file() {
        // An update replaced the running program; the worker of the new
        // program writes the entry at its start.
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the running program was replaced; the drive login entry stays unchanged",
        ));
    }
    write_drive_entry(&drives_file_path(), &exe)
}

pub fn unregister_drive_restore() -> io::Result<()> {
    remove_entry(&drives_file_path())
}

fn drives_file_path() -> PathBuf {
    autostart_dir().join(DRIVES_DESKTOP_FILE)
}

pub fn spawn_daemon_now() {
    if let Ok(exe) = daemon_exe() {
        let _ = refresh_enabled_entry(&desktop_file_path(), &exe);
        let _ = spawn_daemon(&exe, None, None);
    }
}

/// Spawn a replacement daemon and report executable-resolution or launch
/// failures. The handoff marker tells the child to wait for the retiring
/// instance instead of treating the singleton as an ordinary duplicate launch.
pub fn spawn_daemon_handoff_checked(
    generation: &str,
    retiring_generation: Option<&str>,
) -> io::Result<()> {
    let exe = daemon_exe()?;
    // A stale/unwritable optional login entry must not prevent an explicit
    // terminal or GUI request from restoring the live worker.
    let _ = refresh_enabled_entry(&desktop_file_path(), &exe);
    spawn_daemon(&exe, Some(generation), retiring_generation)
}

#[cfg(test)]
mod tests {
    #[test]
    fn desktop_entry_bytes_escape_exec_path_for_both_layers() {
        let dir = std::env::temp_dir().join(format!(
            "smart_explorer_autostart_escaping_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let entry = dir.join("daemon.desktop");
        let executable = std::path::Path::new("/tmp/Smart Explorer/a\"b`c$d\\e%f;g#h'i");

        super::write_entry(&entry, executable).unwrap();
        assert_eq!(
            std::fs::read(&entry).unwrap(),
            concat!(
                "[Desktop Entry]\n",
                "Type=Application\n",
                "Name=Smart Explorer Sync Daemon\n",
                "Comment=Start Smart Explorer background sync at login\n",
                "Exec=\"/tmp/Smart Explorer/a\\\\\"b\\\\`c\\\\$d\\\\\\\\e%%f;g#h'i\" --sync-daemon\n",
                "Terminal=false\n",
                "X-GNOME-Autostart-enabled=true\n",
            )
            .as_bytes()
        );

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn control_character_executable_path_is_rejected() {
        use std::os::unix::ffi::OsStringExt;

        let dir = std::env::temp_dir().join(format!(
            "smart_explorer_autostart_control_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let entry = dir.join("daemon.desktop");
        let rejected = [
            (
                "control character",
                std::path::PathBuf::from("/tmp/se\nExec=oops"),
            ),
            (
                "non UTF-8",
                std::path::PathBuf::from(std::ffi::OsString::from_vec(b"/tmp/se-\x80".to_vec())),
            ),
        ];
        for (case, executable) in rejected {
            let error = super::write_entry(&entry, &executable).expect_err(case);
            assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{case}");
            assert!(!entry.exists(), "{case}");
        }

        std::fs::remove_dir_all(dir).ok();
    }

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
        let gui = dir.join("smart_explorer");
        std::fs::write(&gui, b"").unwrap();

        let se = dir.join("se");
        let resolved = super::daemon_exe_for(se.clone());
        assert_eq!(resolved, se);

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn handoff_command_marks_only_replacement_children() {
        let exe = std::path::Path::new("/opt/Smart Explorer/se");
        let handoff = super::daemon_command(
            exe,
            Some("0123456789abcdef0123456789abcdef"),
            Some("fedcba9876543210fedcba9876543210"),
        );
        assert_eq!(handoff.get_program(), exe.as_os_str());
        assert_eq!(
            handoff.get_args().collect::<Vec<_>>(),
            vec![std::ffi::OsStr::new("--sync-daemon")]
        );
        assert_eq!(
            handoff
                .get_envs()
                .find(|(name, _)| *name == std::ffi::OsStr::new(super::super::DAEMON_HANDOFF_ENV))
                .map(|(_, value)| value),
            Some(Some(std::ffi::OsStr::new(
                "0123456789abcdef0123456789abcdef"
            )))
        );
        assert_eq!(
            handoff
                .get_envs()
                .find(|(name, _)| {
                    *name == std::ffi::OsStr::new(super::super::DAEMON_RETIRING_GENERATION_ENV)
                })
                .map(|(_, value)| value),
            Some(Some(std::ffi::OsStr::new(
                "fedcba9876543210fedcba9876543210"
            )))
        );

        let ordinary = super::daemon_command(exe, None, None);
        assert_eq!(
            ordinary
                .get_envs()
                .find(|(name, _)| *name == std::ffi::OsStr::new(super::super::DAEMON_HANDOFF_ENV))
                .map(|(_, value)| value),
            Some(None)
        );
    }

    #[test]
    fn enabled_entry_is_refreshed_to_the_current_executable() {
        let dir = std::env::temp_dir().join(format!(
            "smart_explorer_autostart_missing_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let se = dir.join("se");

        // Case "enabled entry": a stale entry is rewritten to the current executable.
        let entry = dir.join("daemon.desktop");
        std::fs::write(&entry, "Exec=/stale/smart_explorer --sync-daemon\n").unwrap();
        super::refresh_enabled_entry(&entry, &se).unwrap();
        let refreshed = std::fs::read_to_string(&entry).unwrap();
        assert!(
            refreshed.contains(&format!(
                "Exec={} --sync-daemon",
                super::quote_exec_arg(&se.to_string_lossy())
            )),
            "enabled entry is refreshed to the current executable"
        );
        assert!(
            !refreshed.contains("/stale/smart_explorer"),
            "enabled entry drops the stale executable"
        );

        // Case "disabled entry": without an entry (and without its folder) the
        // refresh must not create one.
        let disabled = dir.join("absent").join("daemon.desktop");
        super::refresh_enabled_entry(&disabled, &se).unwrap();
        assert!(!disabled.exists(), "disabled entry is not created");

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn drive_restore_entry_starts_the_restore_and_respects_the_desktop() {
        let dir = std::env::temp_dir().join(format!(
            "smart_explorer_autostart_drives_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let entry = dir.join("drives.desktop");
        let executable = std::path::Path::new("/opt/Smart Explorer/se");

        super::write_drive_entry(&entry, executable).unwrap();
        assert_eq!(
            std::fs::read(&entry).unwrap(),
            concat!(
                "[Desktop Entry]\n",
                "Type=Application\n",
                "Name=Smart Explorer Drives\n",
                "Comment=Mount Smart Explorer drives again at login\n",
                "Exec=\"/opt/Smart Explorer/se\" --sync-daemon --drive-restore\n",
                "Terminal=false\n",
                "X-GNOME-Autostart-enabled=true\n",
            )
            .as_bytes()
        );
        let stale = "[Desktop Entry]\nExec=/stale/se --sync-daemon --drive-restore\nHidden=true\n";
        std::fs::write(&entry, stale).unwrap();
        super::write_drive_entry(&entry, executable).unwrap();
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), stale);
        super::remove_entry(&entry).unwrap();
        super::remove_entry(&entry).unwrap();
        assert!(!entry.exists());

        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn spawn_daemon_reaps_exited_child_and_writes_desktop_entries_atomically() {
        let pid = super::spawn_daemon_reaped(std::path::Path::new("/bin/true"), None, None)
            .expect("spawn /bin/true");
        let stat_path = format!("/proc/{pid}/stat");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            match std::fs::read_to_string(&stat_path) {
                Err(_) => break,
                Ok(stat) if !stat.contains(") Z ") => {
                    if std::time::Instant::now() >= deadline {
                        panic!("spawned child {pid} did not exit in time: {stat}");
                    }
                }
                Ok(stat) => {
                    if std::time::Instant::now() >= deadline {
                        panic!("spawned child {pid} remained a <defunct> zombie: {stat}");
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        let dir = std::env::temp_dir().join(format!(
            "smart_explorer_autostart_atomic_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = std::sync::Arc::new(dir.join("daemon.desktop"));
        let mut handles = Vec::new();
        for idx in 0..4usize {
            let entry = std::sync::Arc::clone(&entry);
            handles.push(std::thread::spawn(move || {
                let exe = std::path::PathBuf::from(format!("/opt/se-{idx}/se"));
                super::write_entry(&entry, &exe).unwrap();
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
        let body = std::fs::read_to_string(&*entry).unwrap();
        assert!(body.starts_with("[Desktop Entry]\n"));
        let leftovers = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|item| item.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(leftovers, 0, "atomic desktop write left temp files behind");
        std::fs::remove_dir_all(dir).ok();
    }
}
