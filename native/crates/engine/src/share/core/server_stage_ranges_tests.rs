//! Project Sync, ranged uploads on the share host (plan C4
//! „Bereichsstufen“, B7-02 (b); review finding R1-B-09): the host's steps
//! of `SegmentedStageOpen`, `StageWriteAt` and `SegmentedStageFinish`
//! without the wire, over the fixture of `fs_guard_gate_task_tests.rs`. A
//! range accepted before `start` writes no further, the finish is refused,
//! the stage goes and the target file stays as it was.
use super::*;
use crate::share::export_config::ExportAccess;
use crate::share::fs::{ShareExportConfig, SharedRoot};
use crate::share::fs_guard_gate_task_tests::{active, frozen, text, Share};

/// The fixture's shared folder as the peer reaches it (`/A`).
fn export(share: &Share) -> FsAccess {
    FsAccess::dynamic(ShareExportConfig {
        roots: vec![SharedRoot::new("A", text(&share.export)).with_access(ExportAccess::ReadWrite)],
        ..Default::default()
    })
}

/// One range of `stage` at `offset` as `StageWriteAt` serves it: the range
/// is accepted, `accepted` runs, then `chunks` arrive and the sender ends
/// its stream.
fn range(
    access: &FsAccess,
    stages: &Arc<RangeStages>,
    stage: &str,
    offset: u64,
    chunks: &[&[u8]],
    accepted: impl FnOnce(),
) -> io::Result<()> {
    let len = chunks.iter().map(|chunk| chunk.len() as u64).sum();
    let (claim, path) = admit_range(access, stages, stage, offset, len)?;
    accepted();
    let (tx, rx) = mpsc::channel(chunks.len() + 1);
    let full = |_| io::Error::other("Bereichsstrom voll");
    for chunk in chunks {
        tx.try_send(Command::Data(chunk.to_vec())).map_err(full)?;
    }
    tx.try_send(Command::Complete).map_err(full)?;
    drop(tx);
    write_range(claim, &path, access.clone(), rx)
}

#[test]
fn project_sync_task_range_stage_accepted_before_start_writes_no_further() {
    let share = Share::new();
    let access = export(&share);
    let stages = RangeStages::new(4, STAGE_STALL, None);
    let request = FsSegmentedOpen {
        path: "/A/proj/src/a.txt".into(),
        size: 6,
    };
    let stage = create_stage(&access, &stages, &request).unwrap();
    // Before `start` a range is written as before.
    let before: [&[u8]; 2] = [b"ne", b"u"];
    range(&access, &stages, &stage, 0, &before, || {}).unwrap();
    // A range accepted before `start`: its next block is refused.
    let after: [&[u8]; 1] = [b"abc"];
    let refused = range(&access, &stages, &stage, 3, &after, || {
        share.set_state(active())
    });
    frozen(refused);
    // The finish is refused, the stage goes, the target file stays.
    frozen(finish_stage(&access, &stages, &stage));
    assert!(!stages.holds(&stage));
    let names: Vec<String> = std::fs::read_dir(share.export.join("proj/src"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["a.txt"]);
    assert_eq!(share.content("proj/src/a.txt"), "alt");
}
