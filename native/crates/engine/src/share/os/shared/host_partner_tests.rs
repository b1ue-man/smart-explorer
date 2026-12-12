//! P-09/P-10: real export resolution and an isolated on-disk outbox.
use super::*;
use crate::{
    partner::{PartnerAction, PartnerAnnouncement, PartnerResult, Side},
    share::{
        export_config::{DeviceFolders, ShareExportConfig, SharedRoot},
        node_routes::test_fixture::make_identity,
        types::{DirectGrant, RoomMember, RoomPolicy, RoomProfile},
    },
};

struct Fixture {
    dir: tempfile::TempDir,
    store: PartnerStore,
    direct: PartnerSession,
    room: PartnerSession,
    access: FsAccess,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("visible");
    let hidden = dir.path().join("hidden");
    std::fs::create_dir_all(root.join("child")).unwrap();
    std::fs::create_dir(&hidden).unwrap();
    let peer = make_identity("Alice").unwrap();
    let host = make_identity("Bob").unwrap();
    let exports = ShareExportConfig {
        roots: vec![
            SharedRoot::new("Gate", root.to_string_lossy()),
            SharedRoot::new("Private", hidden.to_string_lossy()),
        ],
        device_folders: vec![DeviceFolders {
            device_id: peer.device_id.clone(),
            public_key: peer.public_key.clone(),
            paths: vec![root.to_string_lossy().into_owned()],
            connections: false,
        }],
        ..Default::default()
    };
    let access = FsAccess::dynamic(exports.visible_to(&peer.device_id, &peer.public_key));
    let principal = |kind: &str, relation: &str| {
        PeerPrincipal::new(
            kind,
            relation,
            &peer.device_id,
            &peer.public_key,
            &peer.node_id,
        )
    };
    let auth = Arc::new(Mutex::new(ShareAuthState {
        identity: host.clone(),
        direct_secret: host.direct_secret(),
        default_direct_exports: exports.clone(),
        direct_contacts: Vec::new(),
        direct_grants: vec![DirectGrant {
            device_id: peer.device_id.clone(),
            public_key: peer.public_key.clone(),
            node_id: peer.node_id.clone(),
            device_name: "Direct label".into(),
            fingerprint: peer.fingerprint.clone(),
            state: DirectGrantState::Accepted,
            updated_at: 1,
            exec: Default::default(),
            write: false,
        }],
        rooms: vec![RoomProfile {
            id: "local".into(),
            room_id: "network".into(),
            name: "Team".into(),
            auto_join: true,
            last_seen: None,
            status: Default::default(),
            exports,
            policy: RoomPolicy::legacy(),
            members: vec![RoomMember {
                device_id: peer.device_id.clone(),
                public_key: peer.public_key.clone(),
                node_id: peer.node_id.clone(),
                device_name: "Room label".into(),
                fingerprint: peer.fingerprint.clone(),
                relay_url: String::new(),
                candidates: Vec::new(),
                last_seen: None,
                status: Default::default(),
                blocked: false,
                exec: Default::default(),
                presence: None,
                relation: Default::default(),
            }],
        }],
        direct_requests: Vec::new(),
        direct_request_tombstones: Vec::new(),
        seen_nonces: Default::default(),
        direct_online: true,
        authorization_epoch: 0,
    }));
    let direct =
        PartnerSession::authorized(&principal("direct", &host.direct_lookup_id), &auth).unwrap();
    let room = PartnerSession::authorized(&principal("room", "network"), &auth).unwrap();
    assert!(PartnerSession::authorized(&principal("room", "local"), &auth).is_err());
    let wrong_pin = PeerPrincipal::new(
        "direct",
        &host.direct_lookup_id,
        &peer.device_id,
        &peer.public_key,
        "other-node",
    );
    assert!(PartnerSession::authorized(&wrong_pin, &auth).is_err());
    assert_eq!(room.coordinator.label, "Room label");
    Fixture {
        store: PartnerStore::at(dir.path().join("store")),
        dir,
        direct,
        room,
        access,
    }
}

fn announcement(session: &PartnerSession, job: &str, path: &str) -> FsPartnerUpdate {
    FsPartnerUpdate {
        path: path.into(),
        job_id: job.into(),
        epoch: "e".repeat(32),
        seq: 1,
        record: Some(PartnerAnnouncement {
            coordinator_label: "Not trusted".into(),
            relation: session.relation.clone(),
            own_side: Side::B,
            own_place: path.into(),
            other: Default::default(),
            settings: "enabled=1".into(),
            has_commands: false,
            status: Default::default(),
            project: None,
            rights: Default::default(),
        }),
        results: Vec::new(),
    }
}

#[test]
fn partner_task_host_refuses_path_outside_access() {
    let f = fixture();
    for path in ["/Outside", "/Private", "/Gate/../hidden", "Gate/child"] {
        let update = announcement(&f.direct, "job", path);
        assert!(
            apply(&f.store, &f.access, &f.direct, update).is_err(),
            "{path}"
        );
    }
    let mut disguised = announcement(&f.direct, "job", "/Private");
    disguised.path = "/Gate".into();
    assert!(apply(&f.store, &f.access, &f.direct, disguised).is_err());
    let forged = announcement(&f.room, "job", "/Gate");
    assert!(apply(&f.store, &f.access, &f.direct, forged).is_err());
    assert!(!f.store.root().exists());

    let direct = announcement(&f.direct, "job", "/Gate");
    apply(&f.store, &f.access, &f.direct, direct).unwrap();
    let mut other = announcement(&f.room, "job", "/Gate");
    other.seq = 2;
    assert!(apply(&f.store, &f.access, &f.room, other.clone()).is_err());
    other.record = None;
    assert!(apply(&f.store, &f.access, &f.room, other).is_err());
    let loaded = f.store.load();
    assert_eq!(loaded.records.len(), 1);
    assert_eq!(loaded.records[0].coordinator, f.direct.coordinator);
    assert_eq!(
        loaded.records[0].announced.coordinator_label,
        "Direct label"
    );
    assert_eq!(loaded.records[0].seq, 1);
}

#[test]
fn partner_task_host_update_returns_digest_and_queued_commands() {
    let f = fixture();
    let expected = partner::local_digest(
        &f.direct.host.device_id,
        &f.dir.path().join("visible/child"),
    );
    let device = &f.direct.coordinator.device_id;
    let mut foreign = f.direct.clone();
    foreign.coordinator.device_id = "another-device".into();
    for (session, job) in [
        (&foreign, "first"),
        (&f.room, "also-first"),
        (&f.direct, "first"),
        (&f.direct, "second"),
    ] {
        let update = announcement(session, job, "/Gate/child");
        let reply = apply(&f.store, &f.access, session, update).unwrap();
        assert_eq!(reply.digest.as_ref(), Some(&expected));
        assert!(!serde_json::to_string(&reply).unwrap().contains("visible"));
        let id = &session.coordinator.device_id;
        let command = PartnerAction::SetEnabled { enabled: false };
        partner::enqueue(&f.store, id, job, command, 10).unwrap();
    }
    let command = partner::enqueue(&f.store, device, "first", PartnerAction::Cancel, 11).unwrap();
    let mut update = announcement(&f.direct, "first", "/Gate/child");
    let reply = apply(&f.store, &f.access, &f.direct, update.clone()).unwrap();
    assert_eq!(reply.digest, Some(expected));
    assert_eq!(reply.commands.len(), 2);
    assert_eq!(reply.commands[1]["request_id"], command.request_id);
    let record = f.store.get(device, "first").unwrap().unwrap();
    assert!(record.own_physical.unwrap().contains("visible"));

    // Drive the real stream source up to Ready and both command batches.
    // A room job sorts first, and another coordinator has the same job ID.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    runtime.block_on(async {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let producer = events(f.store.clone(), f.direct.clone(), f.access.clone(), tx);
        let receive = async {
            assert_eq!(rx.recv().await, Some(PartnerEvent::Ready));
            for job in ["first", "second"] {
                let expected = partner::pending_values(&f.store, device, job).unwrap();
                assert_eq!(
                    rx.recv().await,
                    Some(PartnerEvent::Commands {
                        job_id: job.into(),
                        commands: expected
                    })
                );
            }
            // A new command becomes visible on the next disk pass; commands
            // already sent on this stream must not be sent a second time.
            let other_process = PartnerStore::at(f.store.root().to_path_buf());
            let next =
                partner::enqueue(&other_process, device, "second", PartnerAction::Cancel, 12)
                    .unwrap();
            assert_eq!(
                rx.recv().await,
                Some(PartnerEvent::Commands {
                    job_id: "second".into(),
                    commands: vec![serde_json::to_value(next).unwrap()],
                })
            );
        };
        tokio::select! {
            result = producer => panic!("watch ended early: {result:?}"),
            result = tokio::time::timeout(Duration::from_secs(10), receive) => result.unwrap(),
        }
    });
    let mut seen = HashSet::new();
    assert_eq!(
        unsent(&f.store, &f.direct, "first", &mut seen)
            .unwrap()
            .len(),
        2
    );
    assert!(unsent(&f.store, &f.direct, "first", &mut seen)
        .unwrap()
        .is_empty());
    assert!(unsent(&f.store, &f.room, "first", &mut HashSet::new())
        .unwrap()
        .is_empty());
    update.results.push(PartnerResult {
        request_id: command.request_id,
        ok: true,
        message: "OK".into(),
    });
    let settled = apply(&f.store, &f.access, &f.direct, update).unwrap();
    assert_eq!(settled.commands.len(), 1);
    assert_eq!(partner::results(&f.store, device, "first").len(), 1);
    let synthetic = announcement(&f.direct, "all", "/");
    assert_eq!(
        apply(&f.store, &f.access, &f.direct, synthetic)
            .unwrap()
            .digest,
        None
    );
}
