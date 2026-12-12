//! Serialize the final compare-and-replace with ordinary writers including
//! mark_run. No network operation takes place while the guard is held.
use super::*;

pub(in crate::syncjobs) fn setup_guard() -> io::Result<std::fs::File> {
    let dir = ensure_jobs_dir()?;
    let guard = crate::support_dirs::open_private_lock(&dir.join(".setup-mutation.lock"))?;
    guard.lock()?;
    Ok(guard)
}

fn checked_path(dir: &Path, expected: &SyncJob) -> io::Result<PathBuf> {
    if expected.id.is_empty() || expected.id != san_id(&expected.id) || expected.is_vault() {
        return Err(invalid_data("Ungültiges Setup"));
    }
    let path = job_file(dir, &expected.id);
    let stored = load_general_job_file(&path)?;
    if serialize_kv(&stored) != serialize_kv(expected) {
        return Err(invalid_data("Setup inzwischen geändert"));
    }
    Ok(path)
}

pub fn save_counterpart_setup(expected: &SyncJob, next: &SyncJob) -> io::Result<()> {
    let _guard = setup_guard()?;
    let dir = jobs_dir();
    checked_path(&dir, expected)?;
    if next.id != expected.id
        || next.project != expected.project
        || next.is_vault()
        || next.source != expected.source
        || next.target != expected.target
        || serialize_kv(next).len() as u64 > MAX_JOB_FILE_BYTES
    {
        return Err(invalid_data("Ungültige Änderung"));
    }
    if expected.project.is_some() || expected.id.starts_with("prj-") {
        let mut allowed = expected.clone();
        allowed.enabled = next.enabled;
        if serialize_kv(&allowed) != serialize_kv(next) {
            return Err(invalid_data("Projekt-Setup ist gebunden"));
        }
    }
    save_in(&dir, next)
}

/// Remove only the configuration; never the recovery state, baseline,
/// versions, or a vault of the same name.
pub fn remove_counterpart_setup(expected: &SyncJob) -> io::Result<()> {
    let _guard = setup_guard()?;
    if expected.project.is_some() || expected.id.starts_with("prj-") {
        return Err(invalid_data("Kein frei verwaltetes Setup"));
    }
    std::fs::remove_file(checked_path(&jobs_dir(), expected)?)
}
