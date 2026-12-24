//! Typed Dokany preflight, volume-creation and wait status/error models.
use std::fmt;

use super::super::dokany_abi::{
    DOKANY_DLL_NAME, DRIVER_INSTALL_ERROR, DRIVE_LETTER_ERROR, ERROR, MOUNT_ERROR,
    MOUNT_POINT_ERROR, START_ERROR, VERSION_ERROR,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DokanyRuntimeInfo {
    pub required_library_api: u32,
    pub library_api: u32,
    pub required_driver_protocol: u32,
    pub driver_protocol: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DokanyPreflightError {
    RuntimeNotInstalled,
    RuntimeArchitectureMismatch,
    RuntimeLoadFailed { win32_error: u32 },
    RuntimeSymbolMissing { symbol: &'static str },
    LibraryApiMismatch { expected: u32, found: u32 },
    DriverUnavailable,
    DriverProtocolMismatch { expected: u32, found: u32 },
    PrivateRuntimeRejected { detail: String },
}

impl fmt::Display for DokanyPreflightError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RuntimeNotInstalled => write!(
                formatter,
                "Dokany 2.3.1 is not installed ({DOKANY_DLL_NAME} is absent from System32)"
            ),
            Self::RuntimeArchitectureMismatch => write!(
                formatter,
                "the installed {DOKANY_DLL_NAME} has the wrong processor architecture"
            ),
            Self::RuntimeLoadFailed { win32_error } => write!(
                formatter,
                "Windows could not load {DOKANY_DLL_NAME} from System32 (error {win32_error})"
            ),
            Self::RuntimeSymbolMissing { symbol } => write!(
                formatter,
                "the installed {DOKANY_DLL_NAME} is missing required API symbol {symbol}"
            ),
            Self::LibraryApiMismatch { expected, found } => write!(
                formatter,
                "Dokany library API mismatch: required {expected}, found {found}"
            ),
            Self::DriverUnavailable => write!(
                formatter,
                "the Dokany driver is not installed, not running, or not reachable"
            ),
            Self::DriverProtocolMismatch { expected, found } => write!(
                formatter,
                "Dokany driver protocol mismatch: required {expected}, found {found}"
            ),
            Self::PrivateRuntimeRejected { detail } => {
                write!(formatter, "private Dokany runtime rejected: {detail}")
            }
        }
    }
}

impl std::error::Error for DokanyPreflightError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DokanyCreateError {
    General,
    InvalidDriveLetter,
    DriverInstall,
    DriverStart,
    Mount,
    InvalidMountPoint,
    Version,
    NullHandle,
    CallbackLibraryLifetime(u32),
    Unknown(i32),
}

impl fmt::Display for DokanyCreateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::General => "Dokany could not create the file system",
            Self::InvalidDriveLetter => "the requested drive letter is invalid or unavailable",
            Self::DriverInstall => "the Dokany driver could not be installed",
            Self::DriverStart => "the Dokany driver could not start the file system",
            Self::Mount => "Windows could not mount the Dokany file system",
            Self::InvalidMountPoint => "the requested Dokany mount point is invalid",
            Self::Version => "the Dokany runtime and driver versions are incompatible",
            Self::NullHandle => "Dokany reported success without returning a file-system handle",
            Self::CallbackLibraryLifetime(code) => {
                return write!(
                    formatter,
                    "Dokany callback code could not be retained safely (Windows error {code})"
                )
            }
            Self::Unknown(code) => {
                return write!(formatter, "Dokany mount failed with code {code}")
            }
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for DokanyCreateError {}

impl DokanyCreateError {
    pub(super) fn from_code(code: i32) -> Self {
        match code {
            ERROR => Self::General,
            DRIVE_LETTER_ERROR => Self::InvalidDriveLetter,
            DRIVER_INSTALL_ERROR => Self::DriverInstall,
            START_ERROR => Self::DriverStart,
            MOUNT_ERROR => Self::Mount,
            MOUNT_POINT_ERROR => Self::InvalidMountPoint,
            VERSION_ERROR => Self::Version,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DokanyWaitOutcome {
    Closed,
    Timeout,
    Failed { win32_error: u32 },
    Unexpected(u32),
}
