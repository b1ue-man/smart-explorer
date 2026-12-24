use std::path::PathBuf;

pub(super) fn push_system_known_hosts(files: &mut Vec<PathBuf>) {
    files.push(PathBuf::from("/etc/ssh/ssh_known_hosts"));
}
