//! Host defaults and Share-server file lookup extracted from `ipc_host.rs`.

use std::io::Read;

const MAX_SHARE_SERVER_BYTES: u64 = 16 * 1024;

/// The stored Share server address of this program (empty without one).
/// Also read by login provisioning for the gateway relays (E14).
pub(crate) fn load_share_server() -> Result<String, String> {
    let path = crate::support_dirs::app_data_file("share_server.txt");
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.file_type().is_file() {
        return Err("Share server configuration is not a regular file".into());
    }
    if metadata.len() > MAX_SHARE_SERVER_BYTES {
        return Err("Share server configuration exceeds its 16 KiB limit".into());
    }
    if let Some(canonical) = crate::daemon::live::refresh_share_server_file(&path)
        .map_err(|error| error.to_string())?
    {
        return Ok(canonical);
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    std::fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_SHARE_SERVER_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_SHARE_SERVER_BYTES {
        return Err("Share server configuration exceeds its 16 KiB limit".into());
    }
    String::from_utf8(bytes)
        .map(|server| server.trim().to_string())
        .map_err(|_| "Share server configuration is not valid UTF-8".into())
}

/// Host values (set only by an embedding host such as Android) come first.
pub(in crate::daemon) fn default_device_name() -> String {
    if let Some(name) = crate::support_dirs::host()
        .map(|host| host.device_name.trim())
        .filter(|name| !name.is_empty())
    {
        return name.to_string();
    }
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Mein Geraet".to_string())
}

pub(in crate::daemon) fn default_home() -> String {
    crate::support_dirs::host()
        .map(|host| host.home_dir.clone())
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(std::path::PathBuf::from)
        })
        .unwrap_or_else(crate::support_dirs::temp_dir)
        .to_string_lossy()
        .replace('\\', "/")
}
