use super::types::WatchId;
use std::io;

pub(super) fn validate_anchor(_anchor: &crate::local_access::DirectoryHandle) -> io::Result<()> {
    Ok(())
}

pub(super) fn try_add_anchor(
    id: WatchId,
    anchor: Option<crate::local_access::DirectoryHandle>,
) -> Option<io::Result<()>> {
    anchor.map(|anchor| super::handle_watch::add(id, anchor))
}

pub(super) fn remove_anchor(id: WatchId) {
    super::handle_watch::remove(id);
}
