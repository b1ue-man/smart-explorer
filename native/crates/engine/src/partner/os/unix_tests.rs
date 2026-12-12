//! Real filesystem alias for the place comparison test.
pub(super) fn check_link(dir: &std::path::Path, real: &std::path::Path) {
    use super::places::local_digest;
    let link = dir.join("link");
    std::os::unix::fs::symlink(real, &link).unwrap();
    assert_eq!(local_digest("dev-a", &link), local_digest("dev-a", real));
}
