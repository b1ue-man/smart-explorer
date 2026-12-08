//! `status.overlapping` (plan C4 „Grenzen“): a setup without `project`
//! whose local side lies in a work folder or contains one. Only paths are
//! compared; nothing is read or written.
use super::side_touches;

#[test]
fn project_sync_task_status_overlapping_compares_normalized_work_folders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("p");
    // R1-B-02: the work folder `.` is the whole project folder, so a setup
    // on a subfolder lies in it.
    let whole = vec![".".to_string()];
    assert!(side_touches(&root, &root.join("docs"), &whole, false));
    assert!(side_touches(
        &root,
        &root.join("docs").join("a"),
        &whole,
        false
    ));
    assert!(side_touches(&root, &root, &whole, false));
    // A setup on a folder above the project folder contains every work
    // folder; one beside it touches none.
    assert!(side_touches(&root, dir.path(), &whole, false));
    assert!(!side_touches(&root, &dir.path().join("q"), &whole, false));
    // A named work folder: inside it, or the project folder around it.
    let src = vec!["src".to_string()];
    assert!(side_touches(
        &root,
        &root.join("src").join("bin"),
        &src,
        false
    ));
    assert!(side_touches(&root, &root, &src, false));
    assert!(!side_touches(&root, &root.join("docs"), &src, false));
    let nested = vec!["./native/src/".to_string()];
    assert!(side_touches(&root, &root.join("native"), &nested, false));
    assert!(!side_touches(
        &root,
        &root.join("native").join("target"),
        &nested,
        false
    ));
    // Letter case counts only where the platform folds it.
    let upper = vec!["Src".to_string()];
    assert!(side_touches(&root, &root.join("src"), &upper, true));
    assert!(!side_touches(&root, &root.join("src"), &upper, false));
}
