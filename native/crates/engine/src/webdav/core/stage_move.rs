//! One MOVE request carries the verified stage time and, when available,
//! its strong ETag. Readback never turns MOVE into an atomic replacement.
//! The PROPFIND that confirms the retained time after the MOVE is skipped
//! only when the MOVE answer itself proves it (`X-OC-Mtime: accepted` of
//! ownCloud and Nextcloud); any other server keeps the confirmation.
use super::core_impl::WebdavBackend;
use crate::vfs::{Backend, VfsResult};
use std::io;

const MAX_STAGE_TIMES: usize = 4096;

/// The server took the `X-OC-Mtime` this request sent (ownCloud, Nextcloud).
fn accepts_mtime(response: &ureq::Response) -> bool {
    response
        .header("X-OC-Mtime")
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("accepted"))
}

impl WebdavBackend {
    /// Remembers the time the `MOVE` asserts, from the answer the caller just
    /// read about the stage (`observed_mtime_ms`, `etag`): no request here.
    pub(super) fn remember_stage_time(
        &self,
        path: &str,
        ms: i64,
        observed_mtime_ms: i64,
        etag: Option<String>,
    ) -> VfsResult<()> {
        if observed_mtime_ms.div_euclid(1_000) != ms.div_euclid(1_000) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "WebDAV stage time changed before confirmation",
            ));
        }
        let etag = etag.filter(|tag| !tag.starts_with("W/"));
        let rounded = ms.div_euclid(1_000).checked_mul(1_000).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "WebDAV source time is out of range",
            )
        })?;
        let mut times = self
            .stage_times
            .lock()
            .map_err(|_| io::Error::other("WebDAV stage-time lock poisoned"))?;
        if times.len() >= MAX_STAGE_TIMES && !times.contains_key(path) {
            if let Some(evict) = times.keys().next().cloned() {
                times.remove(&evict);
            }
        }
        times.insert(path.to_string(), (rounded, etag));
        Ok(())
    }

    pub(super) fn move_stage_time(&self, src: &str, dst: &str, replace: bool) -> VfsResult<()> {
        let expected = self
            .stage_times
            .lock()
            .map_err(|_| io::Error::other("WebDAV stage-time lock poisoned"))?
            .get(src)
            .cloned();
        let mut request = self
            .write_agent
            .request("MOVE", &self.url_for(src))
            .set("Destination", &self.url_for(dst))
            .set("Overwrite", if replace { "T" } else { "F" });
        if let Some((ms, etag)) = &expected {
            request = request.set("X-OC-Mtime", &ms.div_euclid(1_000).to_string());
            if let Some(etag) = etag {
                request = request.set("If-Match", etag);
            }
        }
        let response = self.mutation(request, "MOVE")?;
        // Once MOVE succeeded, `src` no longer exists at the stage path; always
        // release its stage-time entry before post-move verification (`R2-2-016`).
        if let Ok(mut times) = self.stage_times.lock() {
            times.remove(src);
        }
        if let Some((ms, _)) = expected {
            if !accepts_mtime(&response) {
                let actual = self.stat(dst)?;
                if actual.mtime_ms.div_euclid(1_000) != ms.div_euclid(1_000) {
                    return Err(io::Error::new(io::ErrorKind::Unsupported, format!(
                        "WebDAV MOVE published {dst} but did not retain the confirmed stage time; source was {src}")));
                }
            }
        }
        Ok(())
    }
}
