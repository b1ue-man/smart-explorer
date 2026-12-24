//! Bounded manifest validation for incoming and outgoing bulk tree streams.
use std::collections::BTreeMap;
use std::io;

use super::ValidatedRelativePath;

pub const MAX_TREE_ENTRIES: u64 = 1_000_000;
pub const MAX_TREE_TEXT_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_TREE_DEPTH: usize = 512;

#[derive(Default)]
pub struct TreeManifestValidator {
    pub(super) seen: BTreeMap<String, bool>,
    pub(super) entries: u64,
    pub(super) text_bytes: u64,
}

impl TreeManifestValidator {
    pub fn record(&mut self, relative: &ValidatedRelativePath, is_dir: bool) -> io::Result<()> {
        let path = relative.as_str();
        if relative.depth() > MAX_TREE_DEPTH {
            return Err(invalid("tree manifest exceeds its depth limit"));
        }
        self.entries = self
            .entries
            .checked_add(1)
            .ok_or_else(|| invalid("tree entry count overflow"))?;
        self.text_bytes = self
            .text_bytes
            .checked_add(path.len() as u64)
            .ok_or_else(|| invalid("tree path text budget overflow"))?;
        if self.entries > MAX_TREE_ENTRIES || self.text_bytes > MAX_TREE_TEXT_BYTES {
            return Err(invalid(
                "tree manifest exceeds its bounded collection budget",
            ));
        }
        if self.seen.contains_key(path) {
            return Err(invalid("tree manifest contains a duplicate relative path"));
        }
        for (index, byte) in path.bytes().enumerate() {
            if byte == b'/' && self.seen.get(&path[..index]) == Some(&false) {
                return Err(invalid("tree manifest places an entry below a file"));
            }
        }
        if !is_dir {
            let descendant_prefix = format!("{path}/");
            if self
                .seen
                .range(descendant_prefix.clone()..)
                .next()
                .is_some_and(|(existing, _)| existing.starts_with(&descendant_prefix))
            {
                return Err(invalid(
                    "tree manifest replaces an entry ancestor with a file",
                ));
            }
        }
        self.seen.insert(path.to_string(), is_dir);
        Ok(())
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
