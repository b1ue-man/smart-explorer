//! The merged listing of a project folder (plan C2, T2): one entry per name
//! over every reachable device (user: „Immer alle verbundenen Stände abfragt.
//! aber dann eben auch Gleisdateien nicht doppelbringt … wenn sie gleich
//! sind“). Equal files appear once; files that differ appear once with the
//! devices that hold them and the mark that they differ. This device's
//! version is the one shown when it has one, else the newest.
use crate::vfs::VfsMeta;

/// Index of this device among the listed sources.
pub const THIS: usize = 0;
/// Times within this distance count as equal (FAT and some servers store
/// two-second steps; `bisync::compare` decides the sync itself).
pub const MTIME_TOLERANCE_MS: i64 = 2_000;

/// One name of the merged listing.
#[derive(Clone, Debug)]
pub struct MergedEntry {
    /// The shown version.
    pub meta: VfsMeta,
    /// Source index of the shown version.
    pub shown: usize,
    /// Every source that has this name, in source order.
    pub on: Vec<usize>,
    /// At least two sources hold different files (or a file and a folder).
    pub differs: bool,
}

/// Whether two entries are the same file or both folders.
pub fn same(left: &VfsMeta, right: &VfsMeta) -> bool {
    if left.is_dir || right.is_dir {
        return left.is_dir == right.is_dir;
    }
    if let (Some(a), Some(b)) = (&left.content_md5, &right.content_md5) {
        return a.eq_ignore_ascii_case(b);
    }
    left.size == right.size && (left.mtime_ms - right.mtime_ms).abs() <= MTIME_TOLERANCE_MS
}

/// Merges the listings of the sources (`(source index, entries)`); the
/// result is sorted by name. A source listed twice counts once.
pub fn merge(sources: Vec<(usize, Vec<VfsMeta>)>) -> Vec<MergedEntry> {
    let mut by_name: std::collections::BTreeMap<String, Vec<(usize, VfsMeta)>> =
        std::collections::BTreeMap::new();
    for (source, entries) in sources {
        for meta in entries {
            let versions = by_name.entry(meta.name.clone()).or_default();
            if !versions.iter().any(|(seen, _)| *seen == source) {
                versions.push((source, meta));
            }
        }
    }
    by_name
        .into_values()
        .filter_map(|mut versions| {
            versions.sort_by_key(|(source, _)| *source);
            let on: Vec<usize> = versions.iter().map(|(source, _)| *source).collect();
            let differs = versions
                .windows(2)
                .any(|pair| !same(&pair[0].1, &pair[1].1))
                || (versions.len() > 2
                    && versions.iter().any(|(_, meta)| !same(meta, &versions[0].1)));
            let shown_at = versions
                .iter()
                .position(|(source, _)| *source == THIS)
                .or_else(|| {
                    versions
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, (_, meta))| (meta.is_dir, meta.mtime_ms))
                        .map(|(index, _)| index)
                })?;
            let (shown, meta) = versions.swap_remove(shown_at);
            Some(MergedEntry {
                meta,
                shown,
                on,
                differs,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, size: u64, mtime_ms: i64) -> VfsMeta {
        VfsMeta {
            name: name.into(),
            size,
            mtime_ms,
            ..VfsMeta::default()
        }
    }

    fn dir(name: &str) -> VfsMeta {
        VfsMeta {
            name: name.into(),
            is_dir: true,
            ..VfsMeta::default()
        }
    }

    #[test]
    fn project_merge_shows_equal_files_once_and_marks_differences() {
        let merged = merge(vec![
            (
                THIS,
                vec![file("a.rs", 10, 5_000), dir("src"), file("only_here", 1, 1)],
            ),
            (
                1,
                vec![file("a.rs", 10, 6_000), dir("src"), file("b.rs", 3, 9_000)],
            ),
            (2, vec![file("a.rs", 11, 7_000), file("b.rs", 3, 8_000)]),
        ]);
        let names: Vec<&str> = merged
            .iter()
            .map(|entry| entry.meta.name.as_str())
            .collect();
        assert_eq!(names, ["a.rs", "b.rs", "only_here", "src"]);
        let a = &merged[0];
        assert_eq!(a.shown, THIS);
        assert_eq!(a.on, [THIS, 1, 2]);
        assert!(a.differs, "device 2 holds 11 bytes");
        let b = &merged[1];
        assert_eq!(b.shown, 1, "newest of the remote versions");
        assert!(!b.differs, "equal size, one second apart");
        assert!(!merged[3].differs);
        assert_eq!(merged[3].on, [THIS, 1]);
    }

    #[test]
    fn project_merge_counts_a_file_against_a_folder_as_different() {
        let merged = merge(vec![(THIS, vec![dir("x")]), (1, vec![file("x", 1, 1)])]);
        assert_eq!(merged.len(), 1);
        assert!(merged[0].differs);
        assert!(merged[0].meta.is_dir);
    }
}
