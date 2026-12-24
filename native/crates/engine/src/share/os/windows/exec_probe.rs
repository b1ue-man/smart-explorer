//! Debug supervisor smoke commands and their output markers.
pub(super) fn platform_test_command() -> &'static str {
    "<nul set /p =SE-EXEC & <nul set /p =SE-ERR 1>&2 & exit /b 7"
}

pub(super) fn output_marker() -> &'static [u8] {
    b"SE-EXEC"
}

pub(super) fn error_marker() -> &'static [u8] {
    b"SE-ERR"
}

pub(super) fn root_exits_first_command() -> &'static str {
    "start \"\" /b cmd /D /S /C \"ping -t 127.0.0.1 >nul\" & exit /b 9"
}
