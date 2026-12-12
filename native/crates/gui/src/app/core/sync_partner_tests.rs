use super::sync_partner_editor::EditPolicy;
use super::sync_partners_model::{coordinator, Row};
use super::JobEditor;
use crate::bisync::{ConflictMode, Direction};
use crate::partner::{
    announced_settings, DeviceRef, OtherSide, PartnerAction, PartnerAnnouncement, PartnerCommand,
    PartnerRecord, PartnerResult, PartnerStatus, Relation, Rights, RunCauseWire, Side,
};
use crate::syncjobs::{BlockKind, JobSide, SyncJob};

#[test]
fn partner_task_desktop_partner_rows() {
    let own_place = "/Fotos";
    let other = "Ordner „Archiv“ auf Rechner A";
    let mut job = SyncJob::new(
        "Fotos".into(),
        "/archive/Fotos".into(),
        "/shared/Fotos".into(),
    );
    job.direction = Direction::AtoB;
    job.conflict = ConflictMode::SourceWins;
    let (settings, has_commands) = announced_settings(&job, Side::B, own_place, other);
    let mut record = PartnerRecord {
        coordinator: DeviceRef {
            device_id: "device-a".into(),
            label: "Rechner A".into(),
        },
        job_id: job.id,
        epoch: "epoch".into(),
        seq: 5,
        received_ms: 1000,
        own_physical: None,
        own_digest: None,
        announced: PartnerAnnouncement {
            coordinator_label: "Rechner A".into(),
            relation: Relation::Direct,
            own_side: Side::B,
            own_place: own_place.into(),
            other: OtherSide {
                display: other.into(),
                ..Default::default()
            },
            settings,
            has_commands,
            status: PartnerStatus {
                enabled: true,
                blocked: Some(
                    serde_json::to_value(BlockKind::SideEmpty {
                        side: JobSide::B,
                        previous: 30,
                    })
                    .unwrap(),
                ),
                ..Default::default()
            },
            project: None,
            rights: Rights::Read,
        },
    };
    let pending = PartnerCommand { basis: Default::default(),
        request_id: "request".into(),
        action: PartnerAction::Run {
            cause: RunCauseWire::Manual,
        },
        issued_ms: 1100,
    };
    let result = PartnerResult {
        request_id: "prior".into(),
        ok: false,
        message: "Nicht gestartet".into(),
    };
    let row = Row::from_snapshot(
        record.clone(),
        None,
        false,
        Ok(vec![pending.clone()]),
        vec![result.clone()],
    );
    assert_eq!(coordinator(&row.record), "Rechner A");
    assert_eq!(row.pending.as_ref().unwrap().as_slice(), &[pending]);
    assert_eq!(row.results, vec![result]);
    let view = row.view.as_ref().unwrap();
    assert_eq!(view.direction, Direction::BtoA);
    assert_eq!(view.conflict, ConflictMode::DestWins);
    assert_eq!(view.source, own_place);
    assert_eq!(view.target, other);
    assert_eq!(
        row.block_description().as_deref(),
        Some("Seite A (hier) ist unerwartet leer")
    );
    assert_eq!(row.confirm_denial(), None);
    assert!(row.forget_denial().unwrap().contains("14 Tagen"));
    let hints = row.excluded();
    for (hint, expected) in hints
        .iter()
        .zip(["Protokoll", "Vergleichen", "Versionen", "Konflikte"])
    {
        assert!(hint.starts_with(expected));
        assert!(hint.contains("Rechner A"));
    }

    let policy = EditPolicy {
        record: &row.record,
        original: view,
    };
    let mut draft = JobEditor::from_job(view);
    assert_eq!(policy.action(&mut draft).unwrap_err(), "Keine Änderungen.");
    draft.target = "/still-not-an-endpoint".into();
    let error = policy.action(&mut draft).unwrap_err();
    assert!(error.contains("source") && error.contains("Nur auf Rechner A"));
    draft.target = view.target.clone();
    draft.direction = Direction::Both;
    let error = policy.action(&mut draft).unwrap_err();
    assert!(error.contains("direction") && error.contains("Schreibrecht"));
    draft.direction = Direction::BtoA;
    draft.name = "Fotos aktuell".into();
    let PartnerAction::Edit { base_seq, changes } = policy.action(&mut draft).unwrap() else {
        panic!("expected an edit")
    };
    assert_eq!(base_seq, 5);
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (&*changes[0].key, &*changes[0].from, &*changes[0].to),
        ("name", "Fotos", "Fotos aktuell")
    );

    record.announced.rights = Rights::Write;
    let removable = Row::from_snapshot(record, None, true, Ok(Vec::new()), Vec::new());
    assert_eq!(removable.forget_denial(), None);
    assert!(removable
        .forget_notice()
        .contains("Rechner A legt das Gegenstück bei der nächsten Verbindung wieder an"));
    let policy = EditPolicy {
        record: &removable.record,
        original: removable.view.as_ref().unwrap(),
    };
    draft.name = view.name.clone();
    draft.direction = Direction::AtoB;
    let PartnerAction::Edit { changes, .. } = policy.action(&mut draft).unwrap() else {
        panic!("expected an edit")
    };
    let wire = crate::partner::key_values(&removable.record.announced.settings);
    let mut reversed = crate::partner::invert(view);
    reversed.direction = Direction::BtoA;
    let reversed =
        crate::partner::key_values(&crate::syncjobs::persistence_codec::serialize_kv(&reversed));
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].key, "direction");
    assert_eq!(changes[0].from, wire["direction"]);
    assert_eq!(changes[0].to, reversed["direction"]);
}
