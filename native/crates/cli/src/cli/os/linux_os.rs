use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;

pub(super) fn local_path(path: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(path.replace('/', std::path::MAIN_SEPARATOR_STR))
}

pub(super) fn same_file(left: &str, right: &str) -> io::Result<bool> {
    // Keep both files open so neither device/inode pair can be recycled between
    // the two metadata reads.
    let left = std::fs::File::open(left)?;
    let right = std::fs::File::open(right)?;
    let left = left.metadata()?;
    let right = right.metadata()?;
    Ok((left.dev(), left.ino()) == (right.dev(), right.ino()))
}

/// Whether the directory `path` is a mount point: `/proc/self/mountinfo`
/// lists it (bind mounts and autofs triggers included), or it lies on
/// another device than its parent (what `rm --preserve-root=all` compares;
/// also the answer where the table cannot be read). A link is no mount
/// point: removing it never touches what it points to.
pub(super) fn is_mount_point(path: &str) -> bool {
    let native = local_path(path);
    let Ok(entry) = std::fs::symlink_metadata(&native) else {
        return false;
    };
    if entry.file_type().is_symlink() || !entry.is_dir() {
        return false;
    }
    let Ok(canonical) = std::fs::canonicalize(&native) else {
        return false;
    };
    let Some(parent) = canonical.parent() else {
        return false;
    };
    let listed = canonical
        .to_str()
        .is_some_and(|text| matches!(crate::vfs::local_mount_boundary(text), Ok(Some(_))));
    let other_device = std::fs::metadata(parent).is_ok_and(|parent| parent.dev() != entry.dev());
    listed || other_device
}

pub(super) fn cmd_delayed_expansion() -> bool {
    false
}

pub(super) fn context_menu_enabled() -> Option<bool> {
    None
}

pub(super) fn set_context_menu(_on: bool, _app: &std::path::Path) -> Result<(), String> {
    Err("the Explorer context-menu entry exists only on Windows".to_string())
}

pub(super) fn validate_connection_protocol(protocol: crate::creds::Protocol) -> Result<(), String> {
    if protocol == crate::creds::Protocol::Share {
        return Err(
            "UNC authentication is only supported on Windows; mount the share with CIFS and use its local mount path"
                .to_string(),
        );
    }
    Ok(())
}

pub(super) fn read_hidden_line(prompt: &str) -> Result<String, String> {
    let fd = libc::STDIN_FILENO;
    let mut saved = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: `saved` is a writable termios buffer that outlives the call.
    if unsafe { libc::tcgetattr(fd, saved.as_mut_ptr()) } != 0 {
        return Err(format!("terminal settings: {}", io::Error::last_os_error()));
    }
    // SAFETY: tcgetattr returned 0, so it initialized `saved`.
    let saved = unsafe { saved.assume_init() };
    let mut hidden = saved;
    hidden.c_lflag &= !libc::ECHO;
    hidden.c_lflag |= libc::ECHONL;
    ctrlc::set_handler(move || {
        // SAFETY: restores the settings read above on the same descriptor.
        unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &saved) };
        std::process::exit(130);
    })
    .map_err(|error| format!("Ctrl+C handler: {error}"))?;
    let mut stderr = io::stderr();
    write!(stderr, "{prompt}")
        .and_then(|()| stderr.flush())
        .map_err(|error| error.to_string())?;
    // SAFETY: `hidden` is the current setting with only the echo flags changed.
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &hidden) } != 0 {
        return Err(format!(
            "hide terminal input: {}",
            io::Error::last_os_error()
        ));
    }
    let mut line = String::new();
    let read = io::stdin().read_line(&mut line);
    // SAFETY: restores the settings read above on the same descriptor.
    let restored = unsafe { libc::tcsetattr(fd, libc::TCSANOW, &saved) };
    if read.map_err(|error| format!("read hidden input: {error}"))? == 0 {
        return Err("the input ended before a line was entered".to_string());
    }
    if restored != 0 {
        return Err(format!(
            "restore terminal input: {}",
            io::Error::last_os_error()
        ));
    }
    while line.ends_with(['\r', '\n']) {
        line.pop();
    }
    Ok(line)
}
