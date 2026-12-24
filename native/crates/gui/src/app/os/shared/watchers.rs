use super::*;
use crate::folder_index::FolderIndex;

pub(in crate::app) fn apply_batched_changes_to_index(
    folder_index: &mut FolderIndex,
    additions: &[String],
    remove_subtrees: &[String],
    rename_subtrees: &[(String, String)],
) -> bool {
    if additions.is_empty() && remove_subtrees.is_empty() && rename_subtrees.is_empty() {
        return false;
    }

    let mut dirty = false;

    if !remove_subtrees.is_empty() || !rename_subtrees.is_empty() {
        let remove_prefixes: Vec<String> =
            remove_subtrees.iter().map(|p| format!("{}/", p)).collect();
        let rename_prefixes: Vec<(String, String)> = rename_subtrees
            .iter()
            .map(|(old, new)| (format!("{}/", old), format!("{}/", new)))
            .collect();
        let remove_exact: std::collections::HashSet<&str> =
            remove_subtrees.iter().map(|s| s.as_str()).collect();

        let mut removes_to_apply: Vec<String> = Vec::new();
        let mut renames_to_apply: Vec<(String, String)> = Vec::new();

        for p in folder_index.iter() {
            if remove_exact.contains(p.as_str())
                || remove_prefixes
                    .iter()
                    .any(|pref| p.starts_with(pref.as_str()))
            {
                removes_to_apply.push(p.clone());
                continue;
            }
            let mut renamed: Option<String> = None;
            for (old, new) in rename_subtrees {
                if p == old {
                    renamed = Some(new.clone());
                    break;
                }
            }
            if renamed.is_none() {
                for (old_pref, new_pref) in &rename_prefixes {
                    if p.starts_with(old_pref.as_str()) {
                        renamed = Some(format!("{}{}", new_pref, &p[old_pref.len()..]));
                        break;
                    }
                }
            }
            if let Some(r) = renamed {
                renames_to_apply.push((p.clone(), r));
            }
        }

        for r in &removes_to_apply {
            if folder_index.remove(r) {
                dirty = true;
            }
        }
        for (old, new) in &renames_to_apply {
            folder_index.remove(old);
            dirty = true;
            if !crate::folder_index::path_has_skipped_segment(new) {
                folder_index.insert(new.clone());
            }
        }
    }

    for p in additions {
        if folder_index.insert(p.clone()) {
            dirty = true;
        }
    }
    dirty
}

impl App {
    /// One-pass batched mutation. Collects only the affected paths instead of
    /// cloning the whole index on every remove/rename burst.
    #[allow(dead_code)]
    pub(in crate::app) fn apply_batched_changes(
        &mut self,
        additions: &[String],
        remove_subtrees: &[String],
        rename_subtrees: &[(String, String)],
    ) -> bool {
        apply_batched_changes_to_index(
            &mut self.folder_index,
            additions,
            remove_subtrees,
            rename_subtrees,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder_index::FolderIndex;

    fn has_path(index: &FolderIndex, expected: &str) -> bool {
        index.iter().any(|path| path == expected)
    }

    #[test]
    fn apply_batched_changes_mutates_additions_removals_and_subtree_renames_portably() {
        let mut index = FolderIndex::default();
        assert!(apply_batched_changes_to_index(
            &mut index,
            &[
                "/work/alpha".into(),
                "/work/alpha/sub".into(),
                "/work/trash".into(),
                "/work/trash/child".into(),
            ],
            &[],
            &[],
        ));
        assert!(apply_batched_changes_to_index(
            &mut index,
            &["/work/gamma".into()],
            &["/work/trash".into()],
            &[("/work/alpha".into(), "/work/beta".into())],
        ));
        assert!(has_path(&index, "/work/beta"));
        assert!(has_path(&index, "/work/beta/sub"));
        assert!(has_path(&index, "/work/gamma"));
        assert!(!has_path(&index, "/work/alpha"));
        assert!(!has_path(&index, "/work/trash"));
        assert!(!has_path(&index, "/work/trash/child"));
    }
}
