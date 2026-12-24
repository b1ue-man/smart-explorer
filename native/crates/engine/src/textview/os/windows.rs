//! Positioned reads of a local file on Windows.
use std::fs::File;
use std::io;
use std::os::windows::fs::FileExt;

/// Reads at `offset` (`ReadFile` with an explicit offset).
pub(crate) fn read_at(file: &File, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
    file.seek_read(buf, offset)
}

/// Both names are directly below the same language folder. The confined
/// rename preserves extended path support and never replaces an entry.
pub(crate) fn rename_new(stage: &std::path::Path, target: &std::path::Path) -> io::Result<()> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    let parent = stage.parent().ok_or_else(invalid)?;
    if target.parent() != Some(parent) {
        return Err(invalid());
    }
    let dir = crate::local_access::ConfinedDirectory::open_root(parent)?;
    let from = stage.file_name().ok_or_else(invalid)?;
    let to = target.file_name().ok_or_else(invalid)?;
    dir.rename(from, &dir, to, false)
}
