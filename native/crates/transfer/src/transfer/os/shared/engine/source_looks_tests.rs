//! A selection of many single files is looked at together, and answers the
//! same as looking at each entry alone.
use super::super::job_store::snapshot;
use super::super::test_backend::{fwd, job, run, write, Fake};
use super::super::Side;
use super::{listed_files, snapshots, LIST_FROM};
use crate::transfer::{folder_conflicts, Endpoint};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const PICTURES: usize = 40;

/// `PICTURES` files and the folder `Album` in `card`.
fn card(card: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = (0..PICTURES)
        .map(|index| card.join(format!("IMG_{index:03}.JPG")))
        .collect();
    for (index, entry) in entries.iter().enumerate() {
        write(entry, format!("picture {index}").as_bytes());
    }
    write(&card.join("Album/cover.jpg"), b"cover");
    entries.push(card.join("Album"));
    entries
}

#[test]
fn many_selected_files_cost_one_listing_before_the_folder_decision() {
    let root = tempfile::tempdir().expect("temp dir");
    let entries = card(&root.path().join("card"));
    let dest = root.path().join("dest");
    std::fs::create_dir_all(dest.join("Album")).expect("taken folder");
    let paths: Vec<&Path> = entries.iter().map(PathBuf::as_path).collect();
    let (fake, handle) = Fake::new("many-files").handle();
    let transfer = job(Endpoint::Remote(handle), Endpoint::Local, &dest, &paths);
    let stop = AtomicBool::new(false);
    let folders = folder_conflicts(&transfer, &stop).expect("preview");
    assert_eq!(folders.len(), 1, "only the folder is decided");
    assert_eq!(folders[0].relative, "Album");
    assert!(folders[0].existing);
    assert_eq!(fake.counters.lists.load(Ordering::SeqCst), 1);
    assert_eq!(
        fake.counters.stats.load(Ordering::SeqCst),
        1,
        "the folder alone is asked for, none of the {PICTURES} files"
    );
}

#[test]
fn looking_at_many_entries_answers_like_looking_at_each() {
    let root = tempfile::tempdir().expect("temp dir");
    let folder = root.path().join("card");
    let mut entries = card(&folder);
    entries.insert(3, folder.join("missing.jpg"));
    let texts: Vec<String> = entries.iter().map(|entry| fwd(entry)).collect();
    let paths: Vec<&str> = texts.iter().map(String::as_str).collect();
    let cancel = AtomicBool::new(false);
    let (_fake, handle) = Fake::new("looks").handle();
    for side in [Side::Local, Side::Remote(&*handle)] {
        let together = snapshots(side, &paths, &cancel).expect("looked at");
        let alone: Vec<_> = paths.iter().map(|path| snapshot(side, path)).collect();
        assert_eq!(together, alone, "same evidence in the same order");
        assert!(!together[3].verified, "a missing entry proves nothing");
        let files = listed_files(side, &paths, &cancel);
        assert_eq!(files.len(), PICTURES);
        assert!(!files.contains(&texts[3]) && !files.contains(texts.last().unwrap()));
        assert!(
            listed_files(side, &paths[..LIST_FROM - 1], &cancel).is_empty(),
            "a small selection never lists its folder"
        );
    }
    cancel.store(true, Ordering::SeqCst);
    let error = snapshots(Side::Local, &paths, &cancel).expect_err("canceled");
    assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
}

#[test]
fn many_selected_files_and_a_folder_keep_their_planned_names() {
    let root = tempfile::tempdir().expect("temp dir");
    let entries = card(&root.path().join("card"));
    let paths: Vec<&Path> = entries.iter().map(PathBuf::as_path).collect();
    for remote in [false, true] {
        let dest = root.path().join(format!("dest-{remote}"));
        write(&dest.join("IMG_007.JPG"), b"taken");
        let target = if remote {
            Endpoint::Remote(Fake::new("many-names").handle().1)
        } else {
            Endpoint::Local
        };
        let finished = run(job(Endpoint::Local, target, &dest, &paths));
        assert!(finished.issues.is_empty(), "{:?}", finished.issues);
        assert_eq!(finished.progress.files_done as usize, PICTURES + 1);
        let read = |name: &str| std::fs::read(dest.join(name)).expect(name);
        assert_eq!(read("IMG_007.JPG"), b"taken");
        assert_eq!(read("IMG_007 (2).JPG"), b"picture 7");
        assert_eq!(read("IMG_039.JPG"), b"picture 39");
        assert_eq!(read("Album/cover.jpg"), b"cover");
        let rel = |source: &Path| {
            let source = fwd(source);
            let root = finished.roots.iter().find(|root| root.source == source);
            root.expect("a resolved root").rel.clone()
        };
        assert_eq!(rel(&entries[7]), "IMG_007 (2).JPG");
        assert_eq!(rel(&entries[8]), "IMG_008.JPG");
    }
}
