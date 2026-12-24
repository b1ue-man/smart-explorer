//! Keep the current executable and each renameable ancestor stable through UAC.
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_FLAG_SEQUENTIAL_SCAN, FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

pub(super) struct LockedImage {
    pub path: PathBuf,
    pub hash: String,
    _file: File,
    _parents: Vec<File>,
}

impl LockedImage {
    pub(super) fn current() -> io::Result<Self> {
        let path = std::env::current_exe()?;
        if !path.is_absolute()
            || path.components().any(|component| {
                matches!(
                    component,
                    std::path::Component::CurDir | std::path::Component::ParentDir
                )
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Programm-Pfad ist nicht absolut und normalisiert",
            ));
        }
        let mut parents = Vec::new();
        let mut chain: Vec<_> = path
            .parent()
            .ok_or_else(|| io::Error::other("Programm ohne Elternpfad"))?
            .ancestors()
            .collect();
        chain.reverse();
        for parent in chain {
            if parent.parent().is_none() {
                continue;
            }
            let directory = OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
                .open(parent)?;
            let metadata = directory.metadata()?;
            let class = super::directory::classify_open_file(&directory)?;
            if !metadata.is_dir()
                || class.special
                || (class.link_like && super::volume_mount::mounted_volume(&directory).is_none())
            {
                return Err(io::Error::other(
                    "Programm-Pfad durchquert eine Verzeichnisverknüpfung",
                ));
            }
            parents.push(directory);
        }
        let probe = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN)
            .open(&path)?;
        let metadata = probe.metadata()?;
        let class = super::directory::classify_open_file(&probe)?;
        if !metadata.is_file() || class.link_like || class.special {
            return Err(io::Error::other(
                "Programm ist keine direkte reguläre Datei",
            ));
        }
        // Data reparse points (CompactOS/WOF, NTFS Deduplication, cloud files)
        // are regular files, not redirects: open a normal read handle so the
        // filter driver serves the image stream, verify identical object ID,
        // and keep both handles pinned without write/delete sharing.
        let mut file = if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            let data_file = OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .custom_flags(FILE_FLAG_SEQUENTIAL_SCAN)
                .open(&path)?;
            if !data_file.metadata()?.is_file()
                || !super::directory_handle::identity::same_object(&probe, &data_file)?
            {
                return Err(io::Error::other(
                    "Programm ist keine direkte reguläre Datei",
                ));
            }
            parents.push(probe);
            data_file
        } else {
            probe
        };
        let mut hash = Sha256::new();
        let mut buffer = [0; 64 * 1024];
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        Ok(Self {
            path,
            hash: format!("{:x}", hash.finalize()),
            _file: file,
            _parents: parents,
        })
    }
}
