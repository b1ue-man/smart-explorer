use std::fs::OpenOptions;
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DESKTOP_TMP_ID: AtomicU64 = AtomicU64::new(1);

pub(super) fn quote_exec_arg(arg: &str) -> String {
    let mut quoted = String::with_capacity(arg.len() + 2);
    quoted.push('"');
    for character in arg.chars() {
        match character {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(character);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

pub(super) fn quote_exec_path(exe: &Path) -> io::Result<String> {
    let executable = exe.to_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "autostart executable path is not valid UTF-8",
        )
    })?;
    if executable.chars().any(char::is_control) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "autostart executable path contains a control character",
        ));
    }
    Ok(quote_exec_arg(executable))
}

pub(super) fn system_disabled(body: &str) -> bool {
    let mut desktop = true; // tolerate historical entries without a header
    let mut hidden = false;
    let mut gnome = false;
    for line in body.lines().map(str::trim) {
        if line.starts_with('[') {
            desktop = line == "[Desktop Entry]";
            continue;
        }
        if !desktop || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "Hidden" => hidden = value.trim().eq_ignore_ascii_case("true"),
                "X-GNOME-Autostart-enabled" => gnome = value.trim().eq_ignore_ascii_case("false"),
                _ => {}
            }
        }
    }
    hidden || gnome
}

fn write_desktop_file_atomic(path: &Path, contents: &str) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "desktop entry path has no parent directory",
        )
    })?;
    std::fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("autostart.desktop");
    let existing_permissions = std::fs::metadata(path).ok().map(|meta| meta.permissions());
    let pid = std::process::id();
    let (mut temp_file, temp_path) = loop {
        let seq = NEXT_DESKTOP_TMP_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".{file_name}.se-{pid}-{seq}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o644)
            .open(&candidate)
        {
            Ok(file) => break (file, candidate),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let write_result = (|| -> io::Result<()> {
        if let Some(permissions) = existing_permissions {
            let _ = temp_file.set_permissions(permissions);
        }
        temp_file.write_all(contents.as_bytes())?;
        temp_file.sync_all()?;
        drop(temp_file);
        std::fs::rename(&temp_path, path)
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    write_result
}

pub(super) fn write_entry(path: &Path, exe: &Path) -> io::Result<()> {
    let exec = format!("{} --sync-daemon", quote_exec_path(exe)?);
    let contents = format!(
        "[Desktop Entry]\nType=Application\nName=Smart Explorer Sync Daemon\nComment=Start Smart Explorer background sync at login\nExec={exec}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    );
    write_desktop_file_atomic(path, &contents)
}

pub(super) fn refresh_enabled_entry(path: &Path, exe: &Path) -> io::Result<()> {
    if path.exists()
        && !std::fs::read_to_string(path)
            .map(|body| system_disabled(&body))
            .unwrap_or(true)
    {
        write_entry(path, exe)?;
    }
    Ok(())
}

pub(super) fn remove_entry(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn drive_entry_contents(exe: &Path) -> io::Result<String> {
    let exec = format!("{} --sync-daemon --drive-restore", quote_exec_path(exe)?);
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Smart Explorer Drives\nComment=Mount Smart Explorer drives again at login\nExec={exec}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    ))
}

pub(super) fn write_drive_entry(path: &Path, exe: &Path) -> io::Result<()> {
    let contents = drive_entry_contents(exe)?;
    if let Ok(body) = std::fs::read_to_string(path) {
        if body == contents || system_disabled(&body) {
            return Ok(());
        }
    }
    write_desktop_file_atomic(path, &contents)
}
