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
