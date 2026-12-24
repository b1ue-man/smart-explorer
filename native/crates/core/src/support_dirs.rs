use std::path::PathBuf;
use std::sync::OnceLock;

pub fn ensure_private_dir(path: &std::path::Path) -> std::io::Result<()> {
    crate::creds::private_storage::ensure_directory(path)
}

pub fn create_private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    crate::creds::private_storage::create_file(path)
}

pub fn open_private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    crate::creds::private_storage::open_file(path, false)
}

/// An existing private file opened for reading and writing (a crash log
/// that is appended to through this one handle).
pub fn open_private_file_rw(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    crate::creds::private_storage::open_file(path, true)
}

/// Makes the entries of a private directory durable (a renamed or created
/// file in it). Windows has no documented directory flush; there the files'
/// own flush and write-through promotion carry it.
pub fn sync_private_dir(path: &std::path::Path) -> std::io::Result<()> {
    crate::creds::private_storage::sync_directory(path)
}

pub fn open_private_lock(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    crate::creds::private_storage::open_or_create_lock_file(path)
}

pub fn secure_private_file(file: &std::fs::File) -> std::io::Result<()> {
    crate::creds::private_storage::secure(file, false)
}

pub fn read_private_text(path: &std::path::Path, max_bytes: u64) -> std::io::Result<String> {
    use std::io::Read;
    let file = open_private_file(path)?;
    if file.metadata()?.len() > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "private application file exceeds its byte limit",
        ));
    }
    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "private application file exceeds its byte limit",
        ));
    }
    String::from_utf8(bytes).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "private application file is not UTF-8",
        )
    })
}

#[derive(Debug)]
pub(crate) enum AtomicWriteError {
    /// Target file was not replaced; prior state remains intact.
    NotCommitted(std::io::Error),
    /// Target file was atomically replaced, but post-replace directory sync failed.
    CommittedDurabilityUnconfirmed(std::io::Error),
}

impl AtomicWriteError {
    pub(crate) fn into_io_error(self) -> std::io::Error {
        match self {
            Self::NotCommitted(error) | Self::CommittedDurabilityUnconfirmed(error) => error,
        }
    }
}

/// Atomic, private, durable application metadata. An existing unsafe target
/// is rejected before staging; failed promotion preserves its contents.
pub fn write_private_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    write_private_atomic_detailed(path, bytes).map_err(AtomicWriteError::into_io_error)
}

pub(crate) fn write_private_atomic_detailed(
    path: &std::path::Path,
    bytes: &[u8],
) -> Result<(), AtomicWriteError> {
    write_private_atomic_with_sync(path, bytes, crate::creds::private_storage::sync_directory)
}

pub(crate) fn write_private_atomic_with_sync(
    path: &std::path::Path,
    bytes: &[u8],
    sync_dir: impl FnOnce(&std::path::Path) -> std::io::Result<()>,
) -> Result<(), AtomicWriteError> {
    use std::io::Write;
    let parent = path.parent().ok_or_else(|| {
        AtomicWriteError::NotCommitted(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "private file needs a parent",
        ))
    })?;
    ensure_private_dir(parent).map_err(AtomicWriteError::NotCommitted)?;
    match open_private_file(path) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(AtomicWriteError::NotCommitted(error)),
    }
    let mut nonce = [0u8; 16];
    getrandom::getrandom(&mut nonce)
        .map_err(|error| AtomicWriteError::NotCommitted(std::io::Error::other(error.to_string())))?;
    let nonce: String = nonce.iter().map(|byte| format!("{byte:02x}")).collect();
    let stage = parent.join(format!(".se-private-{nonce}.tmp"));
    let promoted = (|| -> std::io::Result<()> {
        let mut file = create_private_file(&stage)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        crate::host::replace_local_file(&stage, path)
    })();
    if let Err(error) = promoted {
        let _ = std::fs::remove_file(&stage);
        return Err(AtomicWriteError::NotCommitted(error));
    }
    sync_dir(parent).map_err(AtomicWriteError::CommittedDurabilityUnconfirmed)
}

/// Directories and device facts an embedding host (the Android app) hands in,
/// because its process has no usable environment for them. The desktop builds
/// never set them and keep deriving everything from the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostConfig {
    /// Parent of the app data directory (`<data_home>/smart_explorer`).
    pub data_home: PathBuf,
    /// Host cache directory; temporary files live in `<cache_dir>/tmp`.
    pub cache_dir: PathBuf,
    /// Default home location (desktop: `$HOME`), e.g. the default Share export.
    pub home_dir: PathBuf,
    /// Device name offered to peers until the user picks another one.
    pub device_name: String,
    /// Opaque value that changes with every device boot.
    pub boot_marker: String,
}

const HOST_TEMP_SUBDIR: &str = "tmp";

static HOST: OnceLock<HostConfig> = OnceLock::new();

/// Installs the host values. Only the first call takes effect; later calls are
/// ignored so every thread keeps seeing one consistent set of directories.
pub fn set_host(config: HostConfig) {
    let _ = HOST.set(config);
}

/// The host values, once `set_host` ran.
pub fn host() -> Option<&'static HostConfig> {
    HOST.get()
}

/// An actual host/OS home fact; migration must never invent a temporary home.
pub fn home_dir() -> Option<PathBuf> {
    if let Some(host) = host() {
        return Some(host.home_dir.clone());
    }
    #[cfg(windows)]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(windows))]
    let home = std::env::var_os("HOME");
    home.filter(|path| !path.is_empty()).map(PathBuf::from)
}

/// Root for temporary files: `<cache_dir>/tmp` (created on demand) once the
/// host values are set, otherwise the process temp directory.
pub fn temp_dir() -> PathBuf {
    let dir = temp_dir_for(host());
    if host().is_some() {
        let _ = ensure_private_dir(&dir);
    }
    dir
}

fn temp_dir_for(host: Option<&HostConfig>) -> PathBuf {
    match host {
        Some(host) => host.cache_dir.join(HOST_TEMP_SUBDIR),
        None => std::env::temp_dir(),
    }
}

pub(crate) fn data_home_path() -> PathBuf {
    data_home()
}

fn data_home() -> PathBuf {
    data_home_for(host())
}

fn data_home_for(host: Option<&HostConfig>) -> PathBuf {
    match host {
        Some(host) => host.data_home.clone(),
        None => platform_data_home(),
    }
}

fn platform_data_home() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(dir);
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(".local").join("share");
        }
        std::env::temp_dir()
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    {
        std::env::temp_dir()
    }
}

pub fn app_data_dir() -> PathBuf {
    let dir = data_home().join("smart_explorer");
    let _ = ensure_private_dir(&dir);
    dir
}

pub fn app_data_file(name: &str) -> PathBuf {
    app_data_dir().join(name)
}

pub fn sync_data_dir() -> PathBuf {
    let dir = app_data_dir().join("sync");
    let _ = ensure_private_dir(&dir);
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_host() -> HostConfig {
        HostConfig {
            data_home: PathBuf::from("/data/user/0/app/files"),
            cache_dir: PathBuf::from("/data/user/0/app/cache"),
            home_dir: PathBuf::from("/storage/emulated/0"),
            device_name: "Telefon".into(),
            boot_marker: "17".into(),
        }
    }

    #[test]
    fn android_task_host_values_redirect_data_and_temp_roots() {
        // Rows: host values redirect the data and temp roots; without host
        // values the desktop roots stay unchanged.
        let cases = [
            (
                "host values",
                Some(sample_host()),
                PathBuf::from("/data/user/0/app/files"),
                PathBuf::from("/data/user/0/app/cache/tmp"),
            ),
            (
                "without host values",
                None,
                platform_data_home(),
                std::env::temp_dir(),
            ),
        ];
        for (case, host, data_root, temp_root) in cases {
            assert_eq!(data_home_for(host.as_ref()), data_root, "{case}");
            assert_eq!(temp_dir_for(host.as_ref()), temp_root, "{case}");
        }
    }

    #[test]
    fn private_atomic_write_and_lock_sharing_preserve_consistency() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("connections.txt");

        // Post-promote directory sync failure reports CommittedDurabilityUnconfirmed
        // while keeping the newly promoted payload and leaving no stage files behind.
        let err = write_private_atomic_with_sync(&target, b"v1", |_| {
            Err(std::io::Error::other("simulated dir fsync error"))
        })
        .unwrap_err();
        assert!(matches!(
            err,
            AtomicWriteError::CommittedDurabilityUnconfirmed(_)
        ));
        assert_eq!(read_private_text(&target, 1024).unwrap(), "v1");
        let stages = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with(".se-private-"))
            .count();
        assert_eq!(stages, 0);

        // Pre-promote refusal (target is a directory) reports NotCommitted.
        let dir_target = dir.path().join("a_dir");
        ensure_private_dir(&dir_target).unwrap();
        let err = write_private_atomic_detailed(&dir_target, b"bad").unwrap_err();
        assert!(matches!(err, AtomicWriteError::NotCommitted(_)));

        // R1-1-SEC-004: two concurrent lock handles open without sharing violation.
        let lock_path = dir.path().join("store.lock");
        let lock_a = open_private_lock(&lock_path).unwrap();
        let lock_b = open_private_lock(&lock_path).unwrap();
        lock_a.lock().unwrap();
        assert!(lock_b.try_lock().is_err());
        lock_a.unlock().unwrap();
        lock_b.lock().unwrap();
        lock_b.unlock().unwrap();

        // R1-1-SEC-004: open_private_file_rw coexists with read_private_text,
        // and an open reader coexists with write_private_atomic replacement.
        let log_path = dir.path().join("crash.log");
        drop(create_private_file(&log_path).unwrap());
        let mut rw = open_private_file_rw(&log_path).unwrap();
        rw.write_all(b"line1\n").unwrap();
        rw.flush().unwrap();
        assert_eq!(read_private_text(&log_path, 1024).unwrap(), "line1\n");
        drop(rw);

        let reader = open_private_file(&target).unwrap();
        write_private_atomic(&target, b"v2").unwrap();
        drop(reader);
        assert_eq!(read_private_text(&target, 1024).unwrap(), "v2");
    }
}
