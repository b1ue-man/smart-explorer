//! Validated GET / Range-GET requests for WebDAV (`R2-2-007`):
//! follows at most 5 redirects, refuses HTTPS-to-HTTP downgrades, embedded
//! credentials, non-HTTP(S) schemes, and non-local-to-loopback/link-local SSRF
//! targets, and sends `Authorization` only to the initial configured origin.
use super::{request_err, WebdavBackend};
use std::io;
use std::net::IpAddr;

const MAX_GET_REDIRECTS: usize = 5;

impl WebdavBackend {
    pub(super) fn get(&self, path: &str) -> io::Result<ureq::Response> {
        self.get_range(path, 0, None)
    }

    /// GET of `len` bytes from byte `offset` (a `Range` request unless it
    /// is the whole file): `bytes=a-b` with the last byte included, `bytes=a-`
    /// without a length.
    pub(super) fn get_range(
        &self,
        path: &str,
        offset: u64,
        len: Option<u64>,
    ) -> io::Result<ureq::Response> {
        let range = match len {
            Some(len) if len > 0 => {
                Some(format!("bytes={offset}-{}", offset.saturating_add(len - 1)))
            }
            _ if offset > 0 => Some(format!("bytes={offset}-")),
            _ => None,
        };
        let initial_url = self.url_for(path);
        for attempt in 0..2 {
            match self.call_get_following_redirects(&initial_url, range.as_deref()) {
                Ok(response) => return Ok(response),
                Err(GetCallError::Transport(error)) if attempt == 0 => {
                    let _ = error;
                    continue;
                }
                Err(GetCallError::Transport(error)) => return Err(request_err(error)),
                Err(GetCallError::Io(error)) => return Err(error),
            }
        }
        Err(io::Error::other("WebDAV GET retry exhausted"))
    }

    fn call_get_following_redirects(
        &self,
        initial_url: &str,
        range: Option<&str>,
    ) -> Result<ureq::Response, GetCallError> {
        let initial_parsed = self
            .agent
            .get(initial_url)
            .request_url()
            .map_err(GetCallError::Transport)?;
        let initial = initial_parsed.as_url();
        let mut current_url = initial_url.to_string();
        let mut same_origin = true;

        for hop in 0..=MAX_GET_REDIRECTS {
            let mut request = self.agent.get(&current_url);
            if let Some(range) = range {
                request = request.set("Range", range);
            }
            if same_origin {
                request = self.auth_req(request);
            }
            let response = match request.call() {
                Ok(response) => response,
                Err(error @ ureq::Error::Transport(_)) if hop == 0 => {
                    return Err(GetCallError::Transport(error));
                }
                Err(error) => return Err(GetCallError::Io(request_err(error))),
            };
            let status = response.status();
            if !(300..400).contains(&status) {
                return Ok(response);
            }
            if !matches!(status, 301 | 302 | 303 | 307 | 308) {
                return Err(GetCallError::Io(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("WebDAV GET returned unsupported redirect status {status}"),
                )));
            }
            if hop == MAX_GET_REDIRECTS {
                return Err(GetCallError::Io(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "WebDAV GET exceeded redirect limit",
                )));
            }
            let Some(location) = response.header("Location") else {
                return Err(GetCallError::Io(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("WebDAV GET redirect ({status}) missing Location header"),
                )));
            };
            let (next_url, next_same_origin) =
                validate_get_redirect_urls(&self.agent, initial.as_str(), &current_url, location)
                    .map_err(GetCallError::Io)?;
            drop(response);
            current_url = next_url;
            same_origin = next_same_origin;
        }
        Err(GetCallError::Io(io::Error::new(
            io::ErrorKind::InvalidData,
            "WebDAV GET exceeded redirect limit",
        )))
    }
}

enum GetCallError {
    Transport(ureq::Error),
    Io(io::Error),
}

pub(in crate::webdav) fn validate_get_redirect_urls(
    agent: &ureq::Agent,
    initial_url: &str,
    current_url: &str,
    location: &str,
) -> io::Result<(String, bool)> {
    let initial_req = agent
        .get(initial_url)
        .request_url()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
    let current_req = agent
        .get(current_url)
        .request_url()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
    let initial = initial_req.as_url();
    let current = current_req.as_url();
    let target = current.join(location).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("WebDAV GET invalid redirect Location: {error}"),
        )
    })?;
    if !matches!(target.scheme(), "http" | "https") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("WebDAV GET refused redirect scheme {}", target.scheme()),
        ));
    }
    if current.scheme() == "https" && target.scheme() != "https" {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "WebDAV GET refused HTTPS-to-HTTP redirect downgrade",
        ));
    }
    if !target.username().is_empty() || target.password().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "WebDAV GET refused redirect with embedded credentials",
        ));
    }
    if !is_local_or_metadata_host(initial.host_str())
        && is_local_or_metadata_host(target.host_str())
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "WebDAV GET refused redirect to loopback or link-local host",
        ));
    }
    let same_origin = target.origin() == initial.origin();
    Ok((target.as_str().to_string(), same_origin))
}

fn is_local_or_metadata_host(host: Option<&str>) -> bool {
    let Some(raw) = host else {
        return false;
    };
    let stripped = raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(raw);
    if stripped.eq_ignore_ascii_case("localhost")
        || stripped.to_ascii_lowercase().ends_with(".localhost")
    {
        return true;
    }
    if let Ok(ip) = stripped.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => v4.is_loopback() || v4.is_unspecified() || v4.is_link_local(),
            IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6.segments()[0] & 0xffc0) == 0xfe80
                    || v6
                        .to_ipv4_mapped()
                        .is_some_and(|v4| v4.is_loopback() || v4.is_unspecified() || v4.is_link_local())
            }
        };
    }
    false
}
