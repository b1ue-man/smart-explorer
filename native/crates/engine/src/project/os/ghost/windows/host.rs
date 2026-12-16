//! Handle-only facts for the Windows source catalog. No drive-letter lookups
//! for object identity and no path-based reads of workspace links.
use super::Dir;
use std::{
    fs::File,
    io,
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
    process::{ChildStdout, Command},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Storage::FileSystem::*,
    System::{Ioctl::FSCTL_GET_REPARSE_POINT, Pipes::PeekNamedPipe, IO::DeviceIoControl},
};

// The shared overlay uses raw OS errors, not CRT errno values.
pub(super) mod errors {
    use windows_sys::Win32::Foundation::*;
    macro_rules! codes { ($($name:ident=$code:ident),*) => { $(pub const $name:i32=$code as i32;)* }; }
    codes!(
        ENOENT = ERROR_FILE_NOT_FOUND,
        EIO = ERROR_IO_DEVICE,
        ESTALE = ERROR_FILE_INVALID,
        ELOOP = ERROR_CANT_RESOLVE_FILENAME,
        ECANCELED = ERROR_OPERATION_ABORTED,
        EACCES = ERROR_ACCESS_DENIED,
        EBADF = ERROR_INVALID_HANDLE,
        EBUSY = ERROR_BUSY,
        EEXIST = ERROR_ALREADY_EXISTS,
        EFBIG = ERROR_FILE_TOO_LARGE,
        EINVAL = ERROR_INVALID_PARAMETER,
        EISDIR = ERROR_DIRECTORY,
        ENAMETOOLONG = ERROR_FILENAME_EXCED_RANGE,
        ENOMEM = ERROR_NOT_ENOUGH_MEMORY,
        ENOSPC = ERROR_DISK_FULL,
        ENOTDIR = ERROR_DIRECTORY,
        ENOTEMPTY = ERROR_DIR_NOT_EMPTY,
        EOPNOTSUPP = ERROR_NOT_SUPPORTED,
        EOVERFLOW = ERROR_ARITHMETIC_OVERFLOW,
        EROFS = ERROR_WRITE_PROTECT,
        EXDEV = ERROR_NOT_SAME_DEVICE
    );
}

pub(super) fn facts(file: &File) -> io::Result<(u64, u64, i64, i64, i64)> {
    let mut id: FILE_ID_INFO = unsafe { std::mem::zeroed() };
    let mut basic: FILE_BASIC_INFO = unsafe { std::mem::zeroed() };
    // SAFETY: class, size and output type match; file remains open.
    if unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&mut id as *mut FILE_ID_INFO).cast(),
            std::mem::size_of_val(&id) as u32,
        )
    } == 0
        || unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileBasicInfo,
                (&mut basic as *mut FILE_BASIC_INFO).cast(),
                std::mem::size_of_val(&basic) as u32,
            )
        } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let id128 = u128::from_le_bytes(id.FileId.Identifier);
    if id128 == 0 {
        return Err(io::Error::other("Ghost: fehlende Windows-Dateikennung"));
    }
    Ok((
        id.VolumeSerialNumber,
        id128 as u64,
        (id128 >> 64) as i64,
        basic.ChangeTime,
        basic.LastWriteTime,
    ))
}

pub(super) fn local(dir: &Dir) -> io::Result<()> {
    let mut name = [0u16; 32];
    let mut flags = 0;
    let null = std::ptr::null_mut();
    if unsafe {
        GetVolumeInformationByHandleW(
            dir.file().as_raw_handle(),
            std::ptr::null_mut(),
            0,
            null,
            null,
            &mut flags,
            name.as_mut_ptr(),
            name.len() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let fs =
        String::from_utf16_lossy(&name[..name.iter().position(|v| *v == 0).unwrap_or(name.len())]);
    if !matches!(fs.as_str(), "NTFS" | "ReFS")
        || crate::vfs::ConfinedLocalBackend::from_confined(dir.clone(), "")?.is_none()
    {
        return Err(io::Error::other(
            "Ghost benötigt ein lokales NTFS- oder ReFS-Projekt",
        ));
    }
    Ok(())
}

pub(super) fn dos(file: &File) -> io::Result<String> {
    let mut buf = vec![0u16; 32768];
    let len = unsafe {
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            FILE_NAME_NORMALIZED,
        )
    } as usize;
    if len == 0 || len >= buf.len() {
        return Err(io::Error::last_os_error());
    }
    let text = String::from_utf16(&buf[..len]).map_err(io::Error::other)?;
    text.strip_prefix(r"\\?\")
        .filter(|s| s.as_bytes().get(1) == Some(&b':'))
        .map(String::from)
        .ok_or_else(|| io::Error::other("Ghost: kein lokaler Laufwerkspfad"))
}

// Compare components without losing the original spelling of the suffix.
pub(super) fn relative(path: &Path, base: &Path) -> Option<PathBuf> {
    use crate::mount::windows_ordinal_key as key;
    let mut parts = path.components();
    for segment in base.components() {
        let actual = parts.next()?;
        if key(segment.as_os_str().to_str()?) != key(actual.as_os_str().to_str()?) {
            return None;
        }
    }
    Some(parts.as_path().to_path_buf())
}

pub(super) fn check_git(dir: &Dir, cwd: &Path) -> io::Result<()> {
    if Dir::open_root(cwd)?.identity()? != dir.identity()? {
        return Err(io::Error::other("Ghost: Git-Wurzel ausgetauscht"));
    }
    Ok(())
}

pub(super) fn git(dir: &Dir) -> io::Result<Command> {
    let cwd = PathBuf::from(dos(dir.file())?);
    check_git(dir, &cwd)?;
    let base = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("ProgramFiles fehlt"))?;
    // Keep cat-file as our direct child: cmd\git.exe is a wrapper, so
    // killing it would not reliably stop the reader holding the pipe.
    // Git for Windows moved the x64 binary to ucrt64 in the 2.56 line.
    let current = base.join(r"Git\ucrt64\bin");
    let bin = if current.join("git.exe").try_exists()? {
        current
    } else {
        base.join(r"Git\mingw64\bin")
    };
    let exe = bin.join("git.exe");
    let full = exe.canonicalize().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("Ghost benötigt Git for Windows unter Program Files: {e}"),
        )
    })?;
    let installed = PathBuf::from(format!(r"\\?\{}", exe.display()));
    if relative(&full, &cwd.canonicalize()?).is_some()
        || !relative(&full, &installed).is_some_and(|p| p.as_os_str().is_empty())
    {
        return Err(io::Error::other("Ghost: ungeeignete Git-Installation"));
    }
    let sys = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("SystemRoot fehlt"))?;
    let mut cmd = Command::new(exe);
    cmd.current_dir(cwd)
        .env_clear()
        .env("SystemRoot", &sys)
        .env(
            "PATH",
            std::env::join_paths([bin, sys.join("System32")]).map_err(io::Error::other)?,
        );
    crate::host::hide_console(&mut cmd);
    Ok(cmd)
}

pub(super) fn wait(pipe: &ChildStdout, cancel: &AtomicBool) -> io::Result<()> {
    let start = Instant::now();
    loop {
        let mut ready = 0;
        let null = std::ptr::null_mut();
        if unsafe {
            PeekNamedPipe(
                pipe.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                null,
                &mut ready,
                null,
            )
        } == 0
        {
            let e = io::Error::last_os_error();
            return if e.kind() == io::ErrorKind::BrokenPipe {
                Ok(())
            } else {
                Err(e)
            };
        }
        if ready != 0 {
            return Ok(());
        }
        if cancel.load(Ordering::Acquire) {
            return Err(io::Error::from_raw_os_error(errors::ECANCELED));
        }
        if start.elapsed() > Duration::from_secs(30) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

// Read the substitute name from the held reparse point. Absolute npm
// junctions become relative *virtual* names, never host instructions.
pub(in crate::project::os::ghost) fn link_text(
    file: &File,
    path: &str,
) -> io::Result<Option<String>> {
    let mut data = [0u8; 16384];
    let mut count = 0;
    if unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_GET_REPARSE_POINT,
            std::ptr::null(),
            0,
            data.as_mut_ptr().cast(),
            data.len() as u32,
            &mut count,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let data = &data[..count as usize];
    if data.len() < 16 {
        return Ok(None);
    }
    let word = |i: usize| u16::from_le_bytes([data[i], data[i + 1]]) as usize;
    let (base, is_relative) = match word(0) | (word(2) << 16) {
        0xa0000003 => (16, false),
        0xa000000c if data.len() >= 20 => (20, data[16] & 1 != 0),
        _ => return Ok(None),
    };
    let start = base + word(8);
    let Some(raw) = data.get(start..start + word(10)) else {
        return Ok(None);
    };
    if raw.len() % 2 != 0 {
        return Ok(None);
    }
    let units: Vec<_> = raw
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    let Ok(target) = String::from_utf16(&units) else {
        return Ok(None);
    };
    let rel = if is_relative {
        target
    } else {
        let Some(target) = target.strip_prefix(r"\??\") else {
            return Ok(None);
        };
        let name = dos(file)?;
        let mut root = Path::new(&name);
        for _ in path.split('/') {
            let Some(parent) = root.parent() else {
                return Ok(None);
            };
            root = parent;
        }
        let Some(tail) = relative(Path::new(target), root) else {
            return Ok(None);
        };
        format!(
            "{}{}",
            "../".repeat(path.matches('/').count()),
            tail.display()
        )
    };
    let rel = rel.replace('\\', "/");
    Ok((!rel.starts_with('/') && !rel.contains([':', '\0'])).then_some(rel))
}
