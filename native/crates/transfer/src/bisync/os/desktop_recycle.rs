use std::io;

pub(super) fn recycle_local(path: &str) -> io::Result<()> {
    trash::delete(path).map_err(|error| io::Error::other(format!("recycle failed: {error}")))
}
