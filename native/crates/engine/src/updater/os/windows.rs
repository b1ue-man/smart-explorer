use std::path::{Path, PathBuf};

use super::archive::{archive_binary, archived_sha256, pinned_version, restore_pin, set_pin};
use super::core::{normalize_version, staged_sha256_from_path};
use super::feed::PayloadSpec;
use super::file_ops::{replace_file_with_staged, verify_sha256};

pub(super) const AUTO_UPDATE_SUPPORTED: bool = true;

/// Whether the running Windows account may modify `root` and its managed update
/// directories (`mcp/`, `versions/` if present), without mutating anything.
pub fn can_update_installation(root: &Path) -> bool {
    dir_writable_by_account(root)
        && sub_writable_if_present(&root.join("mcp"))
        && sub_writable_if_present(&root.join("versions"))
}

fn sub_writable_if_present(dir: &Path) -> bool {
    match std::fs::symlink_metadata(dir) {
        Ok(_) => dir_writable_by_account(dir),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

fn dir_writable_by_account(dir: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ADD_FILE, FILE_ADD_SUBDIRECTORY, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_EXISTING,
    };

    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return false;
    };
    if !meta.is_dir() || (meta.file_attributes() & 0x400 != 0) {
        return false;
    }
    let wide = dir
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_ADD_FILE | FILE_ADD_SUBDIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return false;
    }
    unsafe {
        CloseHandle(handle);
    }
    true
}

const INSTALLED_UPDATER_EXE: &str = "Smart Explorer Updater.exe";
const INSTALLED_CLI_EXE: &str = "se.exe";

/// Free bytes for this user in `folder`, the bound of a download without
/// announced length (`download_bound.rs`).
pub(super) fn available_space(folder: &Path) -> Option<u64> {
    crate::host::platform::available_space_for_path(folder)
}

pub(super) fn create_startup_ack(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

pub(super) fn publish_startup_ack(pending: &Path, final_path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
    let pending = pending
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let final_path = final_path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    if unsafe {
        MoveFileExW(
            pending.as_ptr(),
            final_path.as_ptr(),
            MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(super) fn binary_suffix() -> &'static str {
    ".exe"
}

pub(super) fn is_archived_binary(path: &Path) -> bool {
    path.extension().and_then(|x| x.to_str()) == Some("exe")
}

pub(super) fn archived_name_without_binary_suffix(path: &Path) -> Option<&str> {
    path.file_stem().and_then(|s| s.to_str())
}

pub(super) fn app_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["smart_explorer.exe", "Smart Explorer.exe"],
        http_names: &["smart_explorer.exe", "Smart%20Explorer.exe"],
        hash_name: "smart_explorer.exe.sha256",
    }
}

pub(super) fn updater_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["smart_explorer_updater.exe", "Smart Explorer Updater.exe"],
        http_names: &[
            "smart_explorer_updater.exe",
            "Smart%20Explorer%20Updater.exe",
        ],
        hash_name: "smart_explorer_updater.exe.sha256",
    }
}

pub(super) fn launcher_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["se-mcp-launcher.exe"],
        http_names: &["se-mcp-launcher.exe"],
        hash_name: "se-mcp-launcher.exe.sha256",
    }
}

pub(super) fn cli_payload_spec() -> PayloadSpec {
    PayloadSpec {
        local_names: &["se.exe"],
        http_names: &["se.exe"],
        hash_name: "se.exe.sha256",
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
    Ok(dir.join(INSTALLED_UPDATER_EXE))
}

pub fn installed_cli_path() -> Result<PathBuf, String> {
    let cur = std::env::current_exe().map_err(|e| format!("Eigener Pfad unbekannt: {}", e))?;
    let dir = cur
        .parent()
        .ok_or_else(|| format!("Installationsordner unbekannt: {}", cur.display()))?;
    Ok(dir.join(INSTALLED_CLI_EXE))
}

/// App names that mark a desktop installation beside `se.exe`.
pub(super) fn installed_app_names() -> &'static [&'static str] {
    &["Smart Explorer.exe", "smart_explorer.exe"]
}

pub(super) fn installed_updater_name() -> &'static str {
    INSTALLED_UPDATER_EXE
}

/// Kept as started: canonical `\\?\` paths must not reach the helper.
pub(super) fn running_cli_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("own path unknown: {e}"))
}

pub(super) fn mark_staged_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

pub(super) fn prepare_replacement_executable(
    _pending: &Path,
    _target: &Path,
    _label: &str,
) -> Result<(), String> {
    Ok(())
}

pub(super) fn verify_installed_executable(path: &Path, label: &str) -> Result<(), String> {
    let meta = std::fs::metadata(path)
        .map_err(|error| format!("{label} pruefen ({}): {error}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{label} ist keine Datei ({})", path.display()));
    }
    Ok(())
}

pub(super) fn can_reap_update_orphan(pid: u32) -> bool {
    pid != std::process::id()
}

/// Windows needs no display variable; the helper starts the app in the
/// signed-in session.
pub(super) fn desktop_session() -> Result<(), String> {
    Ok(())
}

/// Windows keeps a running image's file in use, so `se.exe` is replaced only
/// by the helper after it exits, and that helper needs the app beside it.
pub(super) fn cli_self_replacement() -> Result<(), String> {
    Err(NO_CLI_SELF_REPLACEMENT.to_string())
}

const NO_CLI_SELF_REPLACEMENT: &str = concat!(
    "se.exe cannot replace itself on Windows, and without Smart Explorer.exe next to it ",
    "there is no updater helper; update with the Smart Explorer installer"
);

/// Never consulted: the terminal-only swap stops at `cli_self_replacement`
/// before it takes a lock or looks for leftovers.
pub(super) fn process_alive(_pid: u32) -> bool {
    true
}

/// Starts `se update --background` for an automatic update: no window, no
/// console, outside the starter's job, so the stop of the process that asked
/// (the daemon) does not end it.
pub(super) fn spawn_background(cli: &Path, args: &[&str]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    let start = |breakaway: bool| {
        std::process::Command::new(cli)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(crate::host::detached_no_window_flags(breakaway))
            .spawn()
    };
    start(true)
        .or_else(|_| start(false))
        .map(|_| ())
        .map_err(|error| format!("se update --background starten: {error}"))
}

pub(super) fn spawn_update_helper(
    helper: &Path,
    helper_sha256: &str,
    args: &[String],
    from_terminal: bool,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    verify_sha256(helper, helper_sha256)?;
    let mut command = std::process::Command::new(helper);
    command
        .args(args)
        .creation_flags(crate::host::detached_no_window_flags(true));
    if from_terminal {
        detach_standard_handles(&mut command);
    }
    match command.spawn() {
        Ok(_) => Ok(()),
        Err(_) => {
            verify_sha256(helper, helper_sha256)?;
            let mut retry = std::process::Command::new(helper);
            retry
                .args(args)
                .creation_flags(crate::host::detached_no_window_flags(false));
            if from_terminal {
                detach_standard_handles(&mut retry);
            }
            match retry.spawn() {
                Ok(_) => Ok(()),
                Err(error)
                    if matches!(error.raw_os_error(), Some(5) | Some(740) | Some(1314))
                        || error.kind() == std::io::ErrorKind::PermissionDenied =>
                {
                    Err(format!(
                        "Updater-Helfer benoetigt Administratorrechte; bitte den Installer verwenden: {error}"
                    ))
                }
                Err(error) => Err(format!("Updater-Helfer starten: {error}")),
            }
        }
    }
}

/// A terminal caller's standard handles (a console, a pipe to `jq`) must not
/// stay open in the helper and the app it restarts.
fn detach_standard_handles(command: &mut std::process::Command) {
    use std::process::Stdio;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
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
    // The peer firewall rules of this folder, without a prompt here; the
    // restarted programs ask for elevation at their start when needed.
    if let Some(dir) = cur_exe.parent() {
        let _ = crate::share::ensure_peer_firewall_for_installation(dir, false);
    }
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
