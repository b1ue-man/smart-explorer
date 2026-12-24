use std::path::PathBuf;

pub(super) fn push_system_known_hosts(files: &mut Vec<PathBuf>) {
    if let Some(program_data) = std::env::var_os("PROGRAMDATA") {
        files.push(
            PathBuf::from(program_data)
                .join("ssh")
                .join("ssh_known_hosts"),
        );
    }
}
