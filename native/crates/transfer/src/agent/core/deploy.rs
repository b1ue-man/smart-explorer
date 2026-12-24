use super::backend::AgentBackend;
use super::transport::AgentReconnect;
use crate::agent_proto;
use crate::vfs::{Backend, BackendHandle};
use std::io::{self, Read, Write};
use std::sync::{Arc, OnceLock};

/// A bundled agent binary for one server target. The integrity hash is computed
/// from `bytes` at deploy time.
pub struct AgentArtifact {
    pub bytes: &'static [u8],
}

/// Select the bundled agent for a server's `uname -sm`. The bundles of
/// `native/agent-bin` are embedded deflated (`native/build.rs`); the one a
/// server needs is inflated on its first deploy and kept for the process.
pub fn artifact_for(uname_sm: &str) -> Option<AgentArtifact> {
    static X86_64: OnceLock<Vec<u8>> = OnceLock::new();
    static AARCH64: OnceLock<Vec<u8>> = OnceLock::new();
    let mut it = uname_sm.split_whitespace();
    let os = it.next().unwrap_or("");
    let arch = it.next().unwrap_or("");
    let bytes: &'static [u8] = match (os, arch) {
        ("Linux", "x86_64") => X86_64.get_or_init(|| {
            inflate(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/se-agent-x86_64-linux-musl.deflate"
            )))
        }),
        ("Linux", "aarch64") | ("Linux", "arm64") => AARCH64.get_or_init(|| {
            inflate(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/se-agent-aarch64-linux-musl.deflate"
            )))
        }),
        _ => return None,
    };
    Some(AgentArtifact { bytes })
}

/// The bundle of a deflated embedding; `native/build.rs` proved its round
/// trip before embedding it.
fn inflate(packed: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    flate2::read::DeflateDecoder::new(packed)
        .read_to_end(&mut bytes)
        .expect("native/build.rs proved the embedded agent bundle inflates");
    bytes
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

fn sha256_reader(mut reader: Box<dyn Read + Send>) -> io::Result<String> {
    use sha2::{Digest, Sha256};

    let mut digest = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn remote_sha256(inner: &dyn Backend, path: &str) -> io::Result<String> {
    sha256_reader(inner.open_read(path)?)
}

pub(super) fn require_remote_sha256(
    inner: &dyn Backend,
    path: &str,
    expected: &str,
) -> io::Result<()> {
    let actual = remote_sha256(inner, path)?;
    if actual.eq_ignore_ascii_case(expected) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Agent-Binary: SHA-256 stimmt nicht ({path})"),
        ))
    }
}

fn upload_suffix() -> io::Result<String> {
    let mut bytes = [0u8; 12];
    getrandom::getrandom(&mut bytes)?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub(super) fn agent_cache_path(dir: &str, expected_sha256: &str) -> String {
    format!(
        "{dir}/se-agent-p{}-{expected_sha256}",
        agent_proto::PROTO_VERSION
    )
}

fn open_verified_agent(
    sftp: &crate::sftp::SftpBackend,
    inner: &dyn Backend,
    remote: &str,
    expected: &str,
    command: &str,
) -> io::Result<(Box<dyn Read + Send>, Box<dyn Write + Send>)> {
    require_remote_sha256(inner, remote, expected)?;
    sftp.open_exec_streams(command)
}

/// Single-quote a string for safe interpolation into a remote `sh -c` command.
pub(super) fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r#"'\''"#))
}

/// Deploy + launch the agent over an existing SFTP backend's SSH connection.
pub fn deploy_over_sftp(
    sftp: &crate::sftp::SftpBackend,
    inner: BackendHandle,
) -> io::Result<AgentBackend> {
    let uname = sftp.exec_capture("uname -sm")?;
    let art = artifact_for(&uname)
        .ok_or_else(|| io::Error::other(format!("kein Agent-Binary gebündelt für '{uname}'")))?;

    let home = sftp.exec_capture("printf %s \"$HOME\"")?;
    let home = if home.is_empty() {
        ".".to_string()
    } else {
        home
    };
    let dir = format!("{}/.cache/smart-explorer", home.trim_end_matches('/'));
    let expected = sha256_hex(art.bytes);
    let remote = agent_cache_path(&dir, &expected);

    inner.mkdir_all(&dir)?;
    let installed = if inner.try_exists(&remote)? {
        remote_sha256(&*inner, &remote)?.eq_ignore_ascii_case(&expected)
    } else {
        false
    };
    if !installed {
        let tmp = format!("{}.tmp-{}", remote, upload_suffix()?);
        let upload = (|| -> io::Result<()> {
            {
                let mut writer = inner.open_write_new(&tmp)?;
                writer.write_all(art.bytes)?;
                writer.flush()?;
            }
            require_remote_sha256(&*inner, &tmp, &expected)?;
            sftp.exec_capture(&format!(
                "mv -f {tmp} {remote} && chmod 700 {remote}",
                tmp = sh_quote(&tmp),
                remote = sh_quote(&remote),
            ))?;
            require_remote_sha256(&*inner, &remote, &expected)
        })();
        if let Err(error) = upload {
            let _ = inner.remove_file(&tmp);
            return Err(error);
        }
    } else {
        sftp.exec_capture(&format!("chmod 700 {}", sh_quote(&remote)))?;
    }

    let serve_command = format!(
        "{} --serve-root {}",
        sh_quote(&remote),
        sh_quote(&sftp.root_display())
    );
    let reconnect_sftp = sftp.clone();
    let reconnect_inner = inner.clone();
    let reconnect_remote = remote.clone();
    let reconnect_expected = expected.clone();
    let reconnect_command = serve_command.clone();
    let reconnect: AgentReconnect = Arc::new(move || {
        open_verified_agent(
            &reconnect_sftp,
            &*reconnect_inner,
            &reconnect_remote,
            &reconnect_expected,
            &reconnect_command,
        )
    });
    let (r, w) = open_verified_agent(sftp, &*inner, &remote, &expected, &serve_command)?;
    AgentBackend::from_root_confined_streams_with_reconnect(
        r,
        w,
        inner,
        reconnect,
        sftp.root_display(),
    )
}

pub(super) fn remove_agent_cache_dir(backend: &dyn Backend, cache_dir: &str) -> io::Result<()> {
    let entries = match backend.list_dir(cache_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for entry in entries {
        if entry.is_dir || !entry.name.starts_with("se-agent-") {
            continue;
        }
        let child = format!("{}/{}", cache_dir.trim_end_matches('/'), entry.name);
        match backend.remove_file(&child) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    match backend.remove_dir(cache_dir) {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// Remove a deployed agent from a server. Missing cache folders return `Ok(())`
/// while real permission or transport errors are propagated.
pub fn remove_from_sftp(sftp: &crate::sftp::SftpBackend) -> io::Result<()> {
    match sftp.exec_capture("printf %s \"$HOME\"") {
        Ok(home) => {
            let base = if home.is_empty() {
                "."
            } else {
                home.trim_end_matches('/')
            };
            remove_agent_cache_dir(sftp, &format!("{base}/.cache/smart-explorer"))
        }
        Err(exec_error) => remove_agent_cache_dir(sftp, ".cache/smart-explorer").or(Err(exec_error)),
    }
}
