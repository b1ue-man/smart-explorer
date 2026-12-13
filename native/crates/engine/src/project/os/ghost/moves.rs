use super::Runtime;
use std::collections::{BTreeMap, BTreeSet};

impl Runtime {
    pub(in crate::project::os) fn moves(
        &self,
    ) -> std::io::Result<BTreeMap<String, BTreeSet<String>>> {
        self.with(|s| Ok(s.moves()))
    }
}
