//! Project Sync, the host cases B7-02 (b) and (d) over the wire (plan C4
//! „Schutz im Share-Host“, „Bereichsstufen“; Tor 2 R12-N-05 on A-50): a
//! client on a loopback peer (`CopyPastePeerFixture`) writes the ranges of
//! an upload stage into a work folder of the host and asks the host's
//! capabilities, before and while the project is frozen. The host answers
//! on its own threads, which the thread hook of `fs_guard_gate_task_tests.rs`
//! does not reach: its gate reads the project list of the process
//! (`<AD>/projects`). Each test registers its project there and therefore
//! runs only in the suite, alone in its process.
use std::io;

use super::framing::{decode_resp, recv_resp_wire, send_ctrl, send_tagged, TAG_DATA};
use super::fs_guard_gate_task_tests::{active, frozen, save, set};
use super::io_deadline;
use super::wire::{Ctrl, FsRequest, FsResponse, FsSegmentedFinish, FsSegmentedOpen, FsStageWrite};
use super::CopyPastePeerFixture;
use crate::project::ProjectStore;

/// The project `Gamma` in `<export A>/proj` (work folder `src` with `a.txt`
/// = „alt“) in the project list of the process; removed again on drop.
struct Registered {
    store: ProjectStore,
    id: String,
}

impl Registered {
    fn new(fixture: &CopyPastePeerFixture) -> Self {
        let root = fixture.root_a.join("proj");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/a.txt"), b"alt").unwrap();
        let mut bytes = [0u8; 16];
        getrandom::getrandom(&mut bytes).unwrap();
        let id: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let store = ProjectStore::open_default();
        save(&store, &id, "Gamma", &root, &["src"]);
        Self { store, id }
    }

    /// `start` on another device: the work folder is frozen.
    fn freeze(&self) {
        set(&self.store, &self.id, active());
    }
}

impl Drop for Registered {
    fn drop(&mut self) {
        let _ = self.store.remove(&self.id);
    }
}

fn ctrl(req: FsRequest) -> Ctrl {
    Ctrl::Fs { req, lease: None }
}

/// One request on a stream of its own, answered once.
fn call(fixture: &CopyPastePeerFixture, req: FsRequest) -> io::Result<FsResponse> {
    let peer = &fixture.peer;
    let endpoint = peer.current_endpoint()?;
    let mut opened = peer.node.open_stream(&endpoint, &peer.identity)?;
    let reply = peer.node.block_on(io_deadline::run("test request", async {
        send_ctrl(&mut opened.send, &ctrl(req)).await?;
        recv_resp_wire(&mut opened.recv).await
    }))?;
    decode_resp(reply)
}

fn open_stage(fixture: &CopyPastePeerFixture, path: &str, size: u64) -> io::Result<String> {
    let request = FsRequest::SegmentedStageOpen(FsSegmentedOpen {
        path: path.to_string(),
        size,
    });
    match call(fixture, request)? {
        FsResponse::SegmentedStageReady { stage } => Ok(stage),
        other => Err(io::Error::other(format!("unexpected reply {other:?}"))),
    }
}

/// One range of `stage` at `offset` on a stream of its own: the host
/// accepts it, `accepted` runs, then `data` arrives in one frame and the
/// stream ends; the host's answer.
fn range(
    fixture: &CopyPastePeerFixture,
    stage: &str,
    offset: u64,
    data: &[u8],
    accepted: impl FnOnce(),
) -> io::Result<FsResponse> {
    let peer = &fixture.peer;
    let endpoint = peer.current_endpoint()?;
    let mut opened = peer.node.open_stream(&endpoint, &peer.identity)?;
    let request = ctrl(FsRequest::StageWriteAt(FsStageWrite {
        stage: stage.to_string(),
        offset,
        len: data.len() as u64,
        lz4: false,
    }));
    let ready = peer
        .node
        .block_on(io_deadline::run("test range open", async {
            send_ctrl(&mut opened.send, &request).await?;
            recv_resp_wire(&mut opened.recv).await
        }))?;
    match decode_resp(ready)? {
        FsResponse::Ready => {}
        other => return Err(io::Error::other(format!("unexpected reply {other:?}"))),
    }
    accepted();
    peer.node
        .block_on(io_deadline::run("test range data", async {
            send_tagged(&mut opened.send, TAG_DATA, data).await?;
            opened.send.finish().map_err(io::Error::other)?;
            recv_resp_wire(&mut opened.recv).await
        }))
        .and_then(decode_resp)
}

fn finish(fixture: &CopyPastePeerFixture, stage: &str) -> io::Result<FsResponse> {
    let request = FsRequest::SegmentedStageFinish(FsSegmentedFinish {
        stage: stage.to_string(),
    });
    call(fixture, request)
}

/// B7-02 (b) over the wire: a range the host accepted before `start`
/// writes no further, the finish is refused, the stage goes and the target
/// file stays as it was.
#[test]
#[ignore = "registers a project in the process's project list (`<AD>/projects`), which the host's gate reads; Suite project-sync-task"]
fn project_sync_task_wire_range_stage_accepted_before_start_writes_no_further() {
    let fixture = CopyPastePeerFixture::for_transfer_engine_task().unwrap();
    let project = Registered::new(&fixture);
    let stage = open_stage(&fixture, "/A/proj/src/a.txt", 6).unwrap();
    // Before `start` a range is written as before.
    range(&fixture, &stage, 0, b"neu", || {}).unwrap();
    // A range accepted before `start`: its data is refused.
    frozen(range(&fixture, &stage, 3, b"abc", || project.freeze()));
    // The finish is refused, the stage goes, the target file stays.
    frozen(finish(&fixture, &stage));
    let folder = fixture.root_a.join("proj/src");
    let names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["a.txt"]);
    assert_eq!(
        std::fs::read_to_string(folder.join("a.txt")).unwrap(),
        "alt"
    );
}

/// B7-02 (d) over the wire: the capability queries of a client answer the
/// same before and while the project is frozen; the host refuses only the
/// writes.
#[test]
#[ignore = "registers a project in the process's project list (`<AD>/projects`), which the host's gate reads; Suite project-sync-task"]
fn project_sync_task_wire_capabilities_unchanged_while_frozen() {
    let fixture = CopyPastePeerFixture::for_transfer_engine_task().unwrap();
    let project = Registered::new(&fixture);
    let backend = &fixture.backend;
    let folder = "/A/proj/src";
    let capabilities = || {
        (
            backend.staged_write_capabilities(folder),
            backend.probe_staged_write_capabilities(folder).unwrap(),
            backend.mount_path_capabilities(folder).unwrap(),
        )
    };
    let before = capabilities();
    project.freeze();
    frozen(backend.remove_file("/A/proj/src/a.txt"));
    assert_eq!(capabilities(), before);
    let file = fixture.root_a.join("proj/src/a.txt");
    assert_eq!(std::fs::read_to_string(file).unwrap(), "alt");
}
