//! Private, bounded geometry metadata, separate from all egui widget memory.
use crate::app::dialog_geometry::KEYS;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

#[derive(Default, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct GeometryFile {
    version: u32,
    sizes: BTreeMap<String, [f32; 2]>,
}

struct Store {
    file: GeometryFile,
    attempted: BTreeMap<String, [f32; 2]>,
    writable: bool,
    failed: bool,
}

fn valid(size: [f32; 2]) -> bool {
    size.into_iter()
        .all(|value| value.is_finite() && value > 0.0 && value < 100_000.0)
}

fn decode(text: &str) -> std::io::Result<GeometryFile> {
    let mut file = serde_json::from_str::<GeometryFile>(text).map_err(std::io::Error::other)?;
    if file.version != 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "unknown dialog geometry version",
        ));
    }
    file.sizes
        .retain(|key, size| KEYS.contains(&key.as_str()) && valid(*size));
    Ok(file)
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| {
        let path = crate::support_dirs::app_data_file("dialog_geometry.json");
        let loaded = crate::support_dirs::read_private_text(&path, 64 * 1024);
        let (file, writable) = match loaded {
            Ok(text) => match decode(&text) {
                Ok(file) => (file, true),
                // Preserve unrecognized/corrupt contents, including user files.
                _ => (GeometryFile::default(), false),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                GeometryFile {
                    version: 1,
                    ..GeometryFile::default()
                },
                true,
            ),
            Err(_) => (GeometryFile::default(), false),
        };
        Mutex::new(Store {
            file,
            attempted: BTreeMap::new(),
            writable,
            failed: !writable,
        })
    })
}

pub(in crate::app) fn load(key: &'static str) -> Option<[f32; 2]> {
    store().lock().ok()?.file.sizes.get(key).copied()
}

pub(in crate::app) fn failed() -> bool {
    store().lock().map(|state| state.failed).unwrap_or(true)
}

/// Called after the pointer is released. A failed identical write is not
/// retried every frame; the UI reports the persistence limit explicitly.
pub(in crate::app) fn save(key: &'static str, size: [f32; 2]) {
    if !KEYS.contains(&key) || !valid(size) {
        return;
    }
    let Ok(mut state) = store().lock() else {
        return;
    };
    if !state.writable {
        return;
    }
    let previous = state
        .attempted
        .get(key)
        .or_else(|| state.file.sizes.get(key));
    if previous.is_some_and(|old| (old[0] - size[0]).abs() < 0.5 && (old[1] - size[1]).abs() < 0.5)
    {
        return;
    }
    state.attempted.insert(key.to_owned(), size);
    let result = merge_save(key, size);
    state.failed = result.is_err();
    if let Ok(file) = result {
        state.file = file;
    }
}

/// Serialize read/merge/promotion across GUI processes. Atomic replacement
/// alone cannot preserve a second process's independently changed dialog.
fn merge_save(key: &str, size: [f32; 2]) -> std::io::Result<GeometryFile> {
    let path = crate::support_dirs::app_data_file("dialog_geometry.json");
    let lock = crate::support_dirs::open_private_lock(&crate::support_dirs::app_data_file(
        "dialog_geometry.lock",
    ))?;
    lock.lock()?;
    let mut file = match crate::support_dirs::read_private_text(&path, 64 * 1024) {
        Ok(text) => decode(&text)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => GeometryFile {
            version: 1,
            ..GeometryFile::default()
        },
        Err(error) => return Err(error),
    };
    file.sizes.insert(key.to_owned(), size);
    let bytes = serde_json::to_vec(&file).map_err(std::io::Error::other)?;
    crate::support_dirs::write_private_atomic(&path, &bytes)?;
    Ok(file)
}

#[cfg(test)]
#[test]
fn g_desk_1_d08_geometry_v1_keys_and_version_guard() {
    let keys = [
        "share_window_ui.0", "content_search.dialog", "picker.mask_scope",
        "mount_recovery", "mount_discard", "sync_partner_editor",
        "sync_partner_review", "sync_exit_gate.rdp",
    ];
    let mut old = GeometryFile {
        version: 1,
        sizes: keys.iter().map(|k| (k.to_string(), [760.0, 520.0])).collect(),
    };
    old.sizes.insert("picker.open".into(), [0.0, 320.0]);
    old.sizes.insert("/private/file".into(), [480.0, 320.0]);
    let read = decode(&serde_json::to_string(&old).unwrap()).unwrap();
    assert_eq!(read.sizes.len(), keys.len());
    for key in keys {
        assert_eq!(read.sizes[key], [760.0, 520.0]);
    }
    assert!(!valid([f32::INFINITY, 8.0]));
    old.version = 2;
    assert!(decode(&serde_json::to_string(&old).unwrap()).is_err());
}
