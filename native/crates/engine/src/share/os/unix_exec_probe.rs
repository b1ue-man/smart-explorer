//! Debug supervisor smoke commands and their output markers.
pub(super) fn platform_test_command() -> &'static str {
    "printf 'SE-EXEC\\000'; printf 'SE-ERR\\000' >&2; exit 7"
}

pub(super) fn output_marker() -> &'static [u8] {
    b"SE-EXEC\0"
}

pub(super) fn error_marker() -> &'static [u8] {
    b"SE-ERR\0"
}

pub(super) fn root_exits_first_command() -> &'static str {
    "setsid sh -c 'trap \"\" TERM; while :; do sleep 1; done' & exit 9"
}
