use super::*;
use crate::partner::{Relation, Rights};
use crate::syncjobs::JobState;

#[test]
fn partner_task_link_announces_changes_and_tombstones() {
    let mut links = Links::default();
    let peer = Peer {
        device: DeviceRef {
            device_id: "b".into(),
            label: "Tablet".into(),
        },
        key: "pk-b".into(),
        relation: Relation::Direct,
    };
    let mut job = SyncJob::new(
        "Docs".into(),
        "/home/doc".into(),
        "share://direct/main/Docs".into(),
    );
    let side = counterpart_sides(&job).remove(0);
    reconcile(&mut links, Some(&job), &[(side.clone(), peer.clone())]);
    let facts = AnnounceFacts {
        coordinator_label: "Laptop",
        other_display: "Docs".into(),
        other_device_id: Some("a".into()),
        other_digest: None,
        state: &JobState::default(),
        running: false,
        rights: Rights::None,
    };
    let epoch = "a".repeat(32);
    let mut record = announcement(&job, &side, &facts);
    let mut seq = 0;
    for n in 0..4 {
        match n {
            1 => {
                job.name = "Neu".into();
                record = announcement(&job, &side, &facts);
            }
            2 => record.status.running = true,
            3 => record.rights = Rights::Read,
            _ => {}
        }
        let (update, checksum) =
            take_update(&job.id, &epoch, &mut links, 0, Some(record.clone()), true)
                .unwrap()
                .unwrap();
        assert_eq!(update.record, Some(record.clone()));
        assert!(update.seq > seq);
        seq = update.seq;
        links.routes[0].sent = checksum;
        links.routes[0].last_ms = now_ms();
        assert!(
            take_update(&job.id, &epoch, &mut links, 0, Some(record.clone()), true)
                .unwrap()
                .is_none()
        );
    }
    // A command written offline for the old pair cannot address its successor.
    assert!(links.routes[0].first_seq <= seq);
    job.source = "/home/other".into();
    reconcile(&mut links, Some(&job), &[(side.clone(), peer.clone())]);
    assert_eq!(links.routes[0].first_seq, 0);
    let next = announcement(&job, &side, &facts);
    take_update(&job.id, &epoch, &mut links, 0, Some(next), true)
        .unwrap()
        .unwrap();
    assert!(links.routes[0].first_seq > seq);
    // A removed setup must still have a destination until the peer acknowledges it.
    reconcile(&mut links, None, &[]);
    assert!(links.routes[0].removed);
    let (gone, _) = take_update(&job.id, &epoch, &mut links, 0, None, true)
        .unwrap()
        .unwrap();
    assert!(gone.seq > seq);
    assert_eq!(gone.path, "/Docs");
    assert!(gone.record.is_none());
}

/// Drive the real on-disk coordinator, not just its pure decision table.
#[test]
#[ignore = "isolated profile for stored room, job and inbox; Suite partner-setups-task"]
fn partner_task_room_command_roundtrip_preserves_state_and_rejects_replay() {
    use crate::partner::{PartnerAction, PartnerCommand, RunCauseWire};
    use crate::share::{RoomPolicy, RoomProfile, ShareStatus};
    let root = std::path::PathBuf::from(std::env::var_os("SE_PARTNER_PROFILE").unwrap());
    assert!(root.is_absolute() && crate::support_dirs::sync_data_dir().starts_with(&root));
    let mut profiles = ShareProfiles::load_checked(None).unwrap();
    profiles.rooms.push(RoomProfile {
        id: "local-alias".into(),
        room_id: "room-id".into(),
        name: "Team".into(),
        auto_join: true,
        last_seen: None,
        status: ShareStatus::default(),
        members: vec![serde_json::from_value(serde_json::json!({
            "device_id":"tablet","device_name":"Tablet","fingerprint":"fp","public_key":"pk-t",
            "node_id":"n","candidates":[],"last_seen":null
        }))
        .unwrap()],
        policy: RoomPolicy::new_room(),
        exports: Default::default(),
    });
    profiles.save().unwrap();
    let profiles = ShareProfiles::load_checked(None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let job = SyncJob::new(
        "Team".into(),
        dir.path().to_str().unwrap().into(),
        "share://room/local-alias/tablet/Export".into(),
    );
    syncjobs::upsert(&job).unwrap();
    let owner = DeviceRef {
        device_id: "pc".into(),
        label: "PC".into(),
    };
    let side = counterpart_sides(&job).remove(0);
    let p = peer(&profiles, &side.target).unwrap();
    let mut l = Links {
        coordinator: owner.clone(),
        ..Default::default()
    };
    reconcile(&mut l, Some(&job), &[(side.clone(), p.clone())]);
    let announced = describe(&job, &side, &p, &profiles, &l).unwrap();
    assert_eq!(
        announced.relation,
        Relation::Room {
            room_id: "room-id".into()
        }
    );
    let epoch = epoch().unwrap();
    let (update, _) = take_update(&job.id, &epoch, &mut l, 0, Some(announced), false)
        .unwrap()
        .unwrap();
    let key = channel(&l.routes[0]);
    l.save(&job.id).unwrap();
    let submit = |seq: u64, n: u64, action: PartnerAction| {
        let c = PartnerCommand {
            request_id: format!("{n:016x}"),
            issued_ms: 10,
            basis: (epoch.clone(), seq),
            action,
        };
        let value = serde_json::to_value(c).unwrap();
        accept(&owner, &key, &job.id, &epoch, vec![value], true).unwrap();
    };
    let run = PartnerAction::Run {
        cause: RunCauseWire::Manual,
    };
    submit(update.seq, 1, run.clone());
    submit(update.seq, 1, run);
    let requests = run_requests::take_all(&run_requests::default_dir());
    assert_eq!(requests.len(), 1);
    let request = requests[0].as_ref().unwrap();
    assert!(crate::partner::is_current_peer(
        &job,
        "tablet",
        &request.binding
    ));
    let mut moved = job.clone();
    moved.target.push_str("/another");
    assert!(!crate::partner::is_current_peer(
        &moved,
        "tablet",
        &request.binding
    ));
    submit(update.seq, 2, PartnerAction::SetEnabled { enabled: false });
    let current = || {
        syncjobs::load_report()
            .unwrap()
            .jobs
            .into_iter()
            .find(|j| j.id == job.id)
    };
    let disabled = current().unwrap();
    assert!(!disabled.enabled);
    assert!(syncjobs::save_counterpart_setup(&job, &job).is_err());
    assert!(syncjobs::remove_counterpart_setup(&job).is_err());
    submit(update.seq - 1, 3, PartnerAction::Delete);
    assert!(!current().unwrap().enabled);
    let l = Links::load(&job.id).unwrap();
    assert_eq!(
        l.routes[0].results.iter().map(|r| r.ok).collect::<Vec<_>>(),
        [true, false]
    );
    syncjobs::update_job_state(&job.id, |s| s.consecutive_failures = 3).unwrap();
    submit(update.seq, 4, PartnerAction::Delete);
    assert!(current().is_none());
    assert_eq!(
        syncjobs::load_job_state(&job.id)
            .unwrap()
            .consecutive_failures,
        3
    );
}
