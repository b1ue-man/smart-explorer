//! `JobEditor::build_sync_job` (draft validation) lives with the draft in
//! `crate::syncjobs::editor`.

use super::JobEditor;
use crate::syncjobs::SyncJob;

/// A counterpart's two strings are displays (C3/A-01), not local or remote
/// endpoints. Run the existing settings validation against two disjoint
/// placeholders, restore the displays, and only ever build a key-diff.
pub(super) fn partner_draft(draft: &mut JobEditor, original: &SyncJob) -> Result<SyncJob, String> {
    if draft.name.trim().is_empty() {
        return Err("Name darf nicht leer sein.".into());
    }
    let mut base = original.clone();
    base.source = "/partner-editor-a".into();
    base.target = "/partner-editor-b".into();
    let source = std::mem::replace(&mut draft.source, base.source.clone());
    let target = std::mem::replace(&mut draft.target, base.target.clone());
    let result = draft.build_sync_job(Some(&base));
    draft.source = source;
    draft.target = target;
    result.map(|mut job| {
        job.source.clone_from(&draft.source);
        job.target.clone_from(&draft.target);
        job
    })
}
