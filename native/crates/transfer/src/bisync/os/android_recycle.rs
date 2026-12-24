use std::io;
use std::path::Path;

pub(super) fn recycle_local(path: &str) -> io::Result<()> {
    crate::apptrash::move_to_trash(Path::new(path))
        .map(|_| ())
        .map_err(|error| io::Error::new(error.kind(), format!("recycle failed: {error}")))
}
