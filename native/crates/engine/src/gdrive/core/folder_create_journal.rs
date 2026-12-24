//! Pure folder-create journal domain types, generation hashing and record
//! validation (`R2-2-012`); host filesystem persistence lives in
//! `gdrive/os/shared/folder_create_journal_store.rs`.
use super::folder_create_journal_store::{claim, clear, load};
pub(super) use super::folder_create_journal_store::record_dir;
use super::GDriveBackend;
use serde::{Deserialize, Serialize};
use std::io;

const RECORD_VERSION: u32 = 1;
pub(super) const RECORD_ROOT: &str = "pending-folder-creates";
pub(super) const RECORD_FILE: &str = "record.json";
pub(super) const STAGED_RECORD_FILE: &str = "record.tmp";
pub(super) const MAX_RECORD_BYTES: u64 = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct PendingFolderCreate {
    pub(super) account_key: String,
    pub(super) key: String,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) parent_id: String,
}

#[derive(Deserialize, Serialize)]
struct DiskRecord {
    version: u32,
    create: PendingFolderCreate,
}

pub(super) fn account_key(stable_permission_id: &str) -> String {
    use sha2::{Digest, Sha256};

    Sha256::digest(stable_permission_id.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn generation_key(account_key: &str, key: &str) -> String {
    use sha2::{Digest, Sha256};

    let mut digest = Sha256::new();
    digest.update(account_key.as_bytes());
    digest.update([0]);
    digest.update(key.as_bytes());
    digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(super) fn resolved_prefix(generation: &str) -> String {
    format!("{generation}.resolved-")
}

pub(super) fn serialize_disk_record(create: &PendingFolderCreate) -> io::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(&DiskRecord {
        version: RECORD_VERSION,
        create: create.clone(),
    })
    .map_err(io::Error::other)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub(super) fn parse_disk_record(
    text: &str,
    account_key: &str,
    key: &str,
) -> io::Result<PendingFolderCreate> {
    let record: DiskRecord = serde_json::from_str(text).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Drive folder journal record is invalid: {error}"),
        )
    })?;
    if record.version != RECORD_VERSION
        || record.create.account_key != account_key
        || record.create.key != key
        || record.create.id.is_empty()
        || record.create.name.is_empty()
        || record.create.parent_id.is_empty()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Drive folder journal record does not match its account and path",
        ));
    }
    Ok(record.create)
}

impl GDriveBackend {
    pub(super) fn pending_folder_create(
        &self,
        key: &str,
    ) -> io::Result<Option<PendingFolderCreate>> {
        if let Some(create) = self.pending_folder_creates_guard()?.get(key).cloned() {
            return Ok(Some(create));
        }
        let Some(root) = self.pending_folder_dir.as_deref() else {
            return Ok(None);
        };
        let Some(create) = load(root, &self.drive_account_key, key)? else {
            return Ok(None);
        };
        self.pending_folder_creates_guard()?
            .insert(key.to_string(), create.clone());
        Ok(Some(create))
    }

    pub(super) fn reserve_pending_folder_create(
        &self,
        key: &str,
        id: &str,
        name: &str,
        parent_id: &str,
    ) -> io::Result<(PendingFolderCreate, bool)> {
        if let Some(create) = self.pending_folder_create(key)? {
            return Ok((create, false));
        }
        let proposed = PendingFolderCreate {
            account_key: self.drive_account_key.to_string(),
            key: key.to_string(),
            id: id.to_string(),
            name: name.to_string(),
            parent_id: parent_id.to_string(),
        };
        let (create, claimed) = match self.pending_folder_dir.as_deref() {
            Some(root) => claim(root, &proposed)?,
            None => (proposed, true),
        };
        self.pending_folder_creates_guard()?
            .insert(key.to_string(), create.clone());
        Ok((create, claimed))
    }

    pub(super) fn clear_pending_folder_create(
        &self,
        expected: &PendingFolderCreate,
    ) -> io::Result<()> {
        if let Some(root) = self.pending_folder_dir.as_deref() {
            clear(root, expected)?;
        }
        let mut pending = self.pending_folder_creates_guard()?;
        if pending
            .get(&expected.key)
            .is_some_and(|current| current == expected)
        {
            pending.remove(&expected.key);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::folder_create_journal_store::{active_dir, claim, clear, load, unique_tombstone};
    use super::*;

    fn create(id: &str) -> PendingFolderCreate {
        PendingFolderCreate {
            account_key: account_key("stable-permission-id"),
            key: "folder".to_string(),
            id: id.to_string(),
            name: "folder".to_string(),
            parent_id: "root".to_string(),
        }
    }

    #[test]
    fn crash_after_clear_rename_is_discovered_before_any_new_claim() {
        let storage = tempfile::tempdir().unwrap();
        let original = create("reserved-id");
        assert_eq!(
            claim(storage.path(), &original).unwrap(),
            (original.clone(), true)
        );

        // Model a process dying immediately after the atomic clear rename and
        // before it can validate/delete the moved generation.
        let generation = generation_key(&original.account_key, &original.key);
        let active = active_dir(storage.path(), &generation);
        let tombstone = unique_tombstone(storage.path(), &generation).unwrap();
        std::fs::rename(active, &tombstone).unwrap();

        assert_eq!(
            load(storage.path(), &original.account_key, &original.key).unwrap(),
            Some(original.clone())
        );
        let replacement = create("must-not-be-claimed");
        assert_eq!(
            claim(storage.path(), &replacement).unwrap(),
            (original.clone(), false)
        );
        assert!(!active_dir(storage.path(), &generation).exists());

        clear(storage.path(), &original).unwrap();
        assert_eq!(
            load(storage.path(), &original.account_key, &original.key).unwrap(),
            None
        );
    }

    #[test]
    fn clear_fails_closed_without_traversing_an_unexpected_child() {
        let storage = tempfile::tempdir().unwrap();
        let original = create("reserved-id");
        claim(storage.path(), &original).unwrap();
        let generation = generation_key(&original.account_key, &original.key);
        let unexpected = active_dir(storage.path(), &generation).join("unexpected");
        std::fs::create_dir(&unexpected).unwrap();
        let sentinel = unexpected.join("sentinel");
        std::fs::write(&sentinel, b"keep").unwrap();

        let error = clear(storage.path(), &original).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        let resolved = std::fs::read_dir(storage.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .contains(".resolved-")
            })
            .unwrap();
        assert_eq!(
            std::fs::read(resolved.join("unexpected/sentinel")).unwrap(),
            b"keep"
        );
    }

    #[test]
    fn stale_clear_cannot_delete_a_newer_generation() {
        let storage = tempfile::tempdir().unwrap();
        let old = create("old-id");
        claim(storage.path(), &old).unwrap();
        clear(storage.path(), &old).unwrap();

        let new = create("new-id");
        assert_eq!(claim(storage.path(), &new).unwrap(), (new.clone(), true));
        let error = clear(storage.path(), &old).unwrap_err();
        assert!(error.to_string().contains("different"));
        assert_eq!(
            load(storage.path(), &new.account_key, &new.key).unwrap(),
            Some(new)
        );
    }

    #[test]
    fn claim_creates_private_journal_directories_and_record_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("journal");
        let original = create("private-id");
        assert_eq!(claim(&root, &original).unwrap(), (original.clone(), true));
        let generation = generation_key(&original.account_key, &original.key);
        let active = active_dir(&root, &generation);
        let record = active.join(RECORD_FILE);
        assert!(record.is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let root_mode = std::fs::metadata(&root).unwrap().permissions().mode() & 0o777;
            let dir_mode = std::fs::metadata(&active).unwrap().permissions().mode() & 0o777;
            let file_mode = std::fs::metadata(&record).unwrap().permissions().mode() & 0o777;
            assert_eq!(root_mode, 0o700);
            assert_eq!(dir_mode, 0o700);
            assert_eq!(file_mode, 0o600);
        }
    }
}
