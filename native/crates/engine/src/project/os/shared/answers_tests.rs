use std::sync::Arc;

use super::*;
use crate::project::core::files::{HubAnswer, Request, RequestKind};
use crate::project::os::signed_io::test_keys;
use crate::vfs::LocalBackend;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn project_two_writers_of_the_reply_file_keep_both_parts() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("hub").to_string_lossy().into_owned();
    std::fs::create_dir_all(&root).unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let (hub, member, _) = test_keys();
    let hub = Arc::new(hub);
    let backend = Arc::new(LocalBackend::new(&root));

    let writers: Vec<_> = (0..2)
        .map(|writer| {
            let (store, hub, backend, root) =
                (store.clone(), hub.clone(), backend.clone(), root.clone());
            std::thread::spawn(move || {
                let place = HubPlace {
                    backend: backend.as_ref(),
                    root: &root,
                    project_id: PROJECT,
                };
                update_reply(&store, &place, hub.as_ref(), "dev-x", 100, |reply| {
                    if writer == 0 {
                        reply.answer = Some(HubAnswer {
                            order_seq: 7,
                            confirmed: true,
                            cause: String::new(),
                        });
                    } else {
                        reply.result = Some(RequestResult {
                            request_id: "r1".into(),
                            kind: "submit".into(),
                            ok: true,
                            text: "übertragen".into(),
                            at_ms: 100,
                            waiting: false,
                        });
                        reply.last_request_id = "r1".into();
                    }
                })
                .unwrap();
            })
        })
        .collect();
    for writer in writers {
        writer.join().unwrap();
    }

    // The member reads the published file: both parts are in it.
    let mut work = WorkFile {
        requests: vec![
            Request {
                id: "r1".into(),
                kind: RequestKind::Submit,
            },
            Request {
                id: "r2".into(),
                kind: RequestKind::Submit,
            },
        ],
        ..WorkFile::default()
    };
    let read = read_reply(backend.as_ref(), &root, &member, PROJECT, "dev-hub", &work);
    let Checked::New { seq, value } = read else {
        panic!("{read:?}");
    };
    assert!(value.answer.as_ref().is_some_and(|answer| answer.confirmed));
    assert_eq!(value.result.as_ref().unwrap().request_id, "r1");

    let applied = apply_reply(&mut work, "dev-hub", seq, &value);
    assert!(applied.acknowledged);
    assert_eq!(applied.result.as_ref().unwrap().text, "übertragen");
    assert_eq!(work.requests.len(), 1, "r2 stays open");
    assert_eq!(work.hub_answer, value.answer);
    // The same reply again is unchanged and adds no second result.
    let again = read_reply(backend.as_ref(), &root, &member, PROJECT, "dev-hub", &work);
    let Checked::Unchanged { seq, value } = again else {
        panic!("{again:?}");
    };
    let applied = apply_reply(&mut work, "dev-hub", seq, &value);
    assert_eq!(applied.result, None);
    assert_eq!(work.results.len(), 1);
}

#[test]
fn project_hub_publishes_project_and_heartbeat_for_everyone() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("hub").to_string_lossy().into_owned();
    std::fs::create_dir_all(&root).unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let (hub, member, _) = test_keys();
    let backend = LocalBackend::new(&root);
    let place = HubPlace {
        backend: &backend,
        root: &root,
        project_id: PROJECT,
    };
    let shared = ProjectShared::new(PROJECT.into(), "Demo".into(), "dev-hub".into(), "PC".into());
    publish_project(&store, &place, &hub, 10, &shared).unwrap();
    publish_heartbeat(&store, &place, &hub, 11, &HeartbeatFile::default()).unwrap();
    let other = ProjectShared::new(
        "ffffffffffffffffffffffffffffffff".into(),
        "X".into(),
        "dev-hub".into(),
        "PC".into(),
    );
    assert!(publish_project(&store, &place, &hub, 12, &other).is_err());

    let work = WorkFile::default();
    let read: Checked<ProjectShared> = shared_files::read_checked(
        &backend,
        &shared_files::shared_path(&root),
        &member,
        PROJECT,
        FileKind::Project,
        "dev-hub",
        &work,
    );
    let (project_seq, value) = read.valid().unwrap();
    assert_eq!(value, shared);
    let beat: Checked<HeartbeatFile> = shared_files::read_checked(
        &backend,
        &shared_files::heartbeat_path(&root),
        &member,
        PROJECT,
        FileKind::Heartbeat,
        "dev-hub",
        &work,
    );
    let (beat_seq, _) = beat.valid().unwrap();
    assert!(beat_seq > project_seq, "one sequence per device");
}
