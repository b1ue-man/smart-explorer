use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::archive::{archive_binary, archived_sha256, pinned_version, restore_pin, set_pin};
use super::core::{normalize_version, staged_sha256_from_path};
use super::feed::PayloadSpec;
use super::file_ops::{replace_file_with_staged, verify_sha256};

#[path = "linux_access.rs"]
mod access;
pub use access::can_update_installation;

#[cfg(target_os = "android")]
pub(super) const AUTO_UPDATE_SUPPORTED: bool = false;
#[cfg(not(target_os = "android"))]
pub(super) const AUTO_UPDATE_SUPPORTED: bool = true;

const INSTALLED_APP: &str = "smart_explorer";
const INSTALLED_UPDATER: &str = "smart_explorer_updater";
const INSTALLED_CLI: &str = "se";

pub(super) fn create_startup_ack(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

pub(super) fn sync_startup_ack_parent(path: &Path) -> std::io::Result<()> {
    std::fs::File::open(path.parent().unwrap_or_else(|| Path::new(".")))?.sync_all()
}

pub(super) fn publish_startup_ack(pending: &Path, final_path: &Path) -> std::io::Result<()> {
    std::fs::hard_link(pending, final_path)?;
    if let Err(error) = sync_startup_ack_parent(final_path) {
        let _ = std::fs::remove_file(final_path);
        let _ = std::fs::remove_file(pending);
        return Err(error);
    }
    let _ = std::fs::remove_file(pending);
    let _ = sync_startup_ack_parent(final_path);
    Ok(())
}

pub(super) fn binary_suffix() -> &'static str {
    ""
}

pub(super) fn is_archived_binary(path: &Path) -> bool {
    path.is_file()
        && !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".sha256") || name.contains(".update-"))
}

pub(super) fn archived_name_without_binary_suffix(path: &Path) -> Option<&str> {
    path.file_name().and_then(|s| s.to_str())
}

pub(super) fn app_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["smart_explorer", "Smart Explorer"],
        http_names: &["smart_explorer", "Smart%20Explorer"],
        hash_name: "smart_explorer.sha256",
    }
}

pub(super) fn updater_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["smart_explorer_updater", "Smart Explorer Updater"],
        http_names: &["smart_explorer_updater", "Smart%20Explorer%20Updater"],
        hash_name: "smart_explorer_updater.sha256",
    }
}

pub(super) fn launcher_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["se-mcp-launcher"],
        http_names: &["se-mcp-launcher"],
        hash_name: "se-mcp-launcher.sha256",
    }
}

pub(super) fn cli_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["se"],
        http_names: &["se"],
        hash_name: "se.sha256",
    }
}

/// The "rename dance" that swaps `new_exe` into the running binary's path.
/// Returns the path the caller should relaunch with `--updated`.
fn swap_in(new_exe: &Path, expected_sha256: &str) -> Result<PathBuf, String> {
    let cur_exe = std::env::current_exe().map_err(|e| format!("Eigener Pfad unbekannt: {}", e))?;
    replace_file_with_staged(new_exe, &cur_exe, "Programmdatei", Some(expected_sha256))?;
    Ok(cur_exe)
}

pub(super) fn installed_updater_path() -> Result<PathBuf, String> {
    let cur = std::env::current_exe().map_err(|e| format!("Eigener Pfad unbekannt: {}", e))?;
    let dir = cur
        .parent()
        .ok_or_else(|| format!("Installationsordner unbekannt: {}", cur.display()))?;
    Ok(dir.join(INSTALLED_UPDATER))
}

pub fn installed_cli_path() -> Result<PathBuf, String> {
    let cur = std::env::current_exe().map_err(|e| format!("Eigener Pfad unbekannt: {}", e))?;
    let dir = cur
        .parent()
        .ok_or_else(|| format!("Installationsordner unbekannt: {}", cur.display()))?;
    Ok(dir.join(INSTALLED_CLI))
}

/// App names that mark a desktop installation beside `se`.
pub(super) fn installed_app_names() -> &'static [&'static str] {
    &[INSTALLED_APP]
}

pub(super) fn installed_updater_name() -> &'static str {
    INSTALLED_UPDATER
}

/// The running `se` as the installed file: links such as `~/.local/bin/se`
/// are resolved, because the link itself must stay in place.
pub(super) fn running_cli_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("own path unknown: {e}"))?;
    std::fs::canonicalize(&exe).map_err(|error| format!("resolve {}: {error}", exe.display()))
}

/// The helper restarts the app with `--updated` and waits for its first frame.
pub(super) fn desktop_session() -> Result<(), String> {
    let display = std::env::var_os("DISPLAY");
    let wayland = std::env::var_os("WAYLAND_DISPLAY");
    if graphical_session(display.as_deref(), wayland.as_deref()) {
        Ok(())
    } else {
        Err(NO_GRAPHICAL_SESSION.to_string())
    }
}

const NO_GRAPHICAL_SESSION: &str = concat!(
    "no graphical session (DISPLAY and WAYLAND_DISPLAY are unset): the desktop updater ",
    "restarts Smart Explorer after replacing it, so run se update inside the desktop ",
    "session or use the terminal-only installation (install-linux.sh --cli-only)"
);

fn graphical_session(display: Option<&OsStr>, wayland: Option<&OsStr>) -> bool {
    [display, wayland]
        .into_iter()
        .any(|value| value.is_some_and(|value| !value.is_empty()))
}

/// Whether an update process that left a lock or leftovers still runs.
/// Unreaped zombies (`Z`/`X`) still have `/proc/<pid>`, so inspect `/proc/<pid>/stat`.
pub(super) fn process_alive(pid: u32) -> bool {
    let stat_path = format!("/proc/{pid}/stat");
    match std::fs::read_to_string(&stat_path) {
        Ok(raw) => stat_indicates_alive(&raw),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => Path::new("/proc").join(pid.to_string()).exists(),
    }
}

fn stat_indicates_alive(raw: &str) -> bool {
    let Some(close) = raw.rfind(')') else {
        return true;
    };
    let Some(state) = raw[close + 1..]
        .split_whitespace()
        .next()
        .and_then(|value| value.chars().next())
    else {
        return true;
    };
    !matches!(state, 'Z' | 'X')
}

/// A download is created without execute bits, but the staged helper is
/// started directly and staged binaries become installed executables.
pub(super) fn mark_staged_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(|error| {
        format!(
            "Update-Datei {} ausfuehrbar machen: {error}",
            path.display()
        )
    })
}

pub(super) fn prepare_replacement_executable(
    pending: &Path,
    target: &Path,
    label: &str,
) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let base_mode = std::fs::metadata(target)
        .ok()
        .map(|meta| meta.permissions().mode() & 0o777)
        .unwrap_or(0o755);
    let exec_mode = if base_mode & 0o100 != 0 {
        base_mode
    } else {
        base_mode | 0o755
    };
    std::fs::set_permissions(pending, std::fs::Permissions::from_mode(exec_mode))
        .map_err(|error| format!("{label} ausfuehrbar machen ({}): {error}", pending.display()))?;
    verify_installed_executable(pending, label)
}

pub(super) fn verify_installed_executable(path: &Path, label: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(path)
        .map_err(|error| format!("{label} Rechte pruefen ({}): {error}", path.display()))?
        .permissions()
        .mode();
    if mode & 0o111 == 0 {
        return Err(format!(
            "{label} ist nicht ausfuehrbar ({}: Modus {:o})",
            path.display(),
            mode & 0o777
        ));
    }
    Ok(())
}

pub(super) fn can_reap_update_orphan(pid: u32) -> bool {
    pid != std::process::id() && !process_alive(pid)
}

/// Free bytes for an unprivileged writer in `folder` (`statvfs`), the bound
/// of a download without announced length (`download_bound.rs`).
pub(super) fn available_space(folder: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is NUL-terminated and `stat` is a valid out pointer.
    if unsafe { libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: statvfs returned 0, so it filled `stat`.
    let stat = unsafe { stat.assume_init() };
    let blocks: u64 = stat.f_bavail.try_into().ok()?;
    let size: u64 = stat.f_frsize.try_into().ok()?;
    Some(blocks.saturating_mul(size))
}

/// A running Linux executable is replaced by renaming a new file over its
/// path; the running process keeps its old image.
pub(super) fn cli_self_replacement() -> Result<(), String> {
    Ok(())
}

/// Starts `se update --background` for an automatic update, detached from
/// the starter's pipes and session like the helper (`detach_from_terminal`).
/// Reaps the child on a lightweight thread so long-lived daemons never leave
/// `<defunct>` zombies behind (which would otherwise block the updater helper).
pub(super) fn spawn_background(cli: &Path, args: &[&str]) -> Result<(), String> {
    let mut command = std::process::Command::new(cli);
    command.args(args);
    detach_from_terminal(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("se update --background starten: {error}"))?;
    let _ = std::thread::Builder::new()
        .name("auto-update-reap".into())
        .spawn(move || {
            let _ = child.wait();
        });
    Ok(())
}

pub(super) fn spawn_update_helper(
    helper: &Path,
    helper_sha256: &str,
    args: &[String],
    from_terminal: bool,
) -> Result<(), String> {
    verify_sha256(helper, helper_sha256)?;
    let mut command = std::process::Command::new(helper);
    command.args(args);
    if from_terminal {
        detach_from_terminal(&mut command);
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Updater-Helfer starten: {error}"))
}

/// The helper and the app it restarts outlive `se update`: they must not
/// hold its pipes (`se update --json | jq` would wait for the app) or its
/// terminal, and a closed terminal must not hang them up.
fn detach_from_terminal(command: &mut std::process::Command) {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;

    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: setsid(2) is async-signal-safe, as a pre_exec hook requires.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
}

/// Revert to an archived binary.
pub fn revert_to(archived: &Path, version: &str) -> Result<PathBuf, String> {
    let version = normalize_version(version)?;
    if !archived.exists() {
        return Err("Archivierte Version nicht gefunden".into());
    }
    let archived_hash = rollback_sha256(archived)?;
    archive_binary(env!("CARGO_PKG_VERSION"))?;
    let previous_pin = pinned_version();
    set_pin(&version).map_err(|error| format!("Rollback-Pin speichern: {error}"))?;
    let cur_exe = match swap_in(archived, &archived_hash) {
        Ok(path) => path,
        Err(primary) => {
            return Err(match restore_pin(previous_pin.as_deref()) {
                Ok(()) => primary,
                Err(restore) => format!(
                    "{primary}; vorheriger Update-Pin konnte nicht wiederhergestellt werden: {restore}"
                ),
            });
        }
    };
    Ok(cur_exe)
}

fn rollback_sha256(path: &Path) -> Result<String, String> {
    if let Some(hash) = staged_sha256_from_path(path) {
        verify_sha256(path, &hash)?;
        Ok(hash)
    } else {
        archived_sha256(path)
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    fn mode(path: &std::path::Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn cli_task_staged_payload_is_executable_and_install_keeps_the_mode() {
        let dir = tempfile::tempdir().unwrap();
        let staged = dir.path().join("staged");
        std::fs::write(&staged, b"new se").unwrap();
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o644)).unwrap();
        super::mark_staged_executable(&staged).unwrap();
        assert_eq!(mode(&staged), 0o755);

        let target = dir.path().join("se");
        std::fs::write(&target, b"old se").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o700)).unwrap();
        let sha256 = super::super::file_ops::sha256_file(&staged).unwrap();
        let lock = super::super::cli_swap::UpdateLock::acquire(&target).unwrap();
        let install = super::super::cli_swap::install_cli_in_place;
        let replaced = install(&staged, &sha256, &target, lock).unwrap();
        replaced.commit().unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new se");
        assert_eq!(mode(&target), 0o700);
    }

    #[test]
    fn cli_task_orphans_of_ended_updates_are_removed_and_stale_locks_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("se");
        std::fs::write(&target, b"se").unwrap();
        // PID 4294967294 cannot run on Linux (pid_max is at most 2^22).
        let dead = "4294967294";
        let own = std::process::id().to_string();
        for name in [
            format!("se.update-old.{dead}.1"),
            format!("se.update-pending.{dead}.2"),
            format!("se.update-old.{own}.3"),
            "se.notes".to_string(),
        ] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        super::super::cli_swap::remove_orphans(&target);
        let mut names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let own_backup = format!("se.update-old.{own}.3");
        assert_eq!(names, ["se", "se.notes", own_backup.as_str()]);

        std::fs::write(dir.path().join("se.update-lock"), dead).unwrap();
        let lock = super::super::cli_swap::UpdateLock::acquire(&target).unwrap();
        let owner = std::fs::read_to_string(dir.path().join("se.update-lock")).unwrap();
        assert_eq!(owner, own);
        drop(lock);
        assert!(!dir.path().join("se.update-lock").exists());
    }

    #[test]
    fn cli_task_desktop_update_needs_a_graphical_session() {
        use std::ffi::OsStr;
        assert!(super::graphical_session(Some(OsStr::new(":0")), None));
        assert!(super::graphical_session(
            None,
            Some(OsStr::new("wayland-0"))
        ));
        assert!(!super::graphical_session(None, None));
        assert!(!super::graphical_session(Some(OsStr::new("")), None));
    }

    #[test]
    fn cli_task_process_alive_treats_zombie_as_exited() {
        assert!(super::stat_indicates_alive("123 (se) S 1 123 123 0 -1"));
        assert!(super::stat_indicates_alive(
            "123 (se (test)) R 1 123 123 0 -1"
        ));
        assert!(!super::stat_indicates_alive("123 (se) Z 1 123 123 0 -1"));
        assert!(!super::stat_indicates_alive(
            "123 (se (test)) X 1 123 123 0 -1"
        ));

        let mut child = std::process::Command::new("sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let pid = child.id();
        let stat_path = format!("/proc/{pid}/stat");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            if std::fs::read_to_string(&stat_path)
                .ok()
                .is_some_and(|raw| !super::stat_indicates_alive(&raw))
            {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "child never became a zombie"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(
            !super::process_alive(pid),
            "unreaped zombie must not count as alive"
        );
        assert!(child.wait().unwrap().success());
    }

    #[test]
    fn cli_task_spawn_background_reaps_exited_child() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("child.pid");
        let pid_path = pid_file.to_string_lossy().into_owned();
        super::spawn_background(
            std::path::Path::new("sh"),
            &["-c", "echo $$ > \"$1\"", "_", &pid_path],
        )
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let pid: u32 = loop {
            if let Ok(raw) = std::fs::read_to_string(&pid_file) {
                if let Ok(pid) = raw.trim().parse::<u32>() {
                    break pid;
                }
            }
            assert!(
                std::time::Instant::now() < deadline,
                "background child never wrote its PID"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let proc_dir = std::path::Path::new("/proc").join(pid.to_string());
        let reap_deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while proc_dir.exists() {
            assert!(
                std::time::Instant::now() < reap_deadline,
                "spawn_background left child {pid} unreaped"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
