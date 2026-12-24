use super::types::WatchId;
use std::io;

pub(super) fn validate_anchor(anchor: &crate::local_access::DirectoryHandle) -> io::Result<()> {
    if anchor.watch_path().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "directory pin has no safe watch capability",
        ));
    }
    Ok(())
}

pub(super) fn try_add_anchor(
    _id: WatchId,
    _anchor: Option<crate::local_access::DirectoryHandle>,
) -> Option<io::Result<()>> {
    None
}

pub(super) fn remove_anchor(_id: WatchId) {}
