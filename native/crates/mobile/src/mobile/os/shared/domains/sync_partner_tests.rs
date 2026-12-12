use super::*;
use crate::partner::{DeviceRef, OtherSide, PartnerAnnouncement, PartnerStatus, Relation};

#[test]
fn partner_task_bridge_partner_json() {
    let mut job = SyncJob::new("Fotos".into(), "/private/original".into(), "share://unused".into());
    job.id = "task".into();
    job.direction = Direction::AtoB;
    job.run_before = "private command".into();
    let (settings, has_commands) =
        partner::announced_settings(&job, Side::B, "/Export/Fotos", "Anderer Ort");
    let block = json!({"type":"mass_delete","side":"b","deletions":9,"total":10});
    let record = PartnerRecord {
        coordinator: DeviceRef { device_id: "peer".into(), label: "PC".into() },
        job_id: job.id,
        epoch: "00000000000000000000000000000000".into(),
        seq: 5,
        received_ms: 999,
        own_physical: Some("/storage/Fotos".into()),
        own_digest: None,
        announced: PartnerAnnouncement {
            coordinator_label: "PC".into(),
            relation: Relation::Direct,
            own_side: Side::B,
            own_place: "/Export/Fotos".into(),
            other: OtherSide { display: "Anderer Ort".into(), ..Default::default() },
            settings,
            has_commands,
            status: PartnerStatus {
                enabled: true,
                running: true,
                blocked: Some(block.clone()),
                last_when: 2,
                last_to_own: 7,
                last_to_other: 3,
                last_errors: 1,
                last_conflicts: 2,
                ..Default::default()
            },
            project: None,
            rights: Rights::None,
        },
    };

    let mut row = row_json(&record, &Some("Ruht: anderes Setup".into()), true, true);
    attach_outbox(&mut row, Ok(vec![partner::PartnerCommand { basis: Default::default(),
        request_id: "0000000000000001".into(),
        action: PartnerAction::Cancel,
        issued_ms: 10,
    }]), &[partner::PartnerResult {
        request_id: "0000000000000002".into(),
        ok: false,
        message: "abgelehnt".into(),
    }]);
    assert_eq!(row["job"]["direction"], Direction::BtoA.as_str());
    assert_eq!(row["coordinator"], "PC");
    assert_eq!(row["pending"][0]["action"]["kind"], "cancel");
    assert_eq!(row["results"][0]["ok"], false);
    assert_eq!(row["job"]["source"], "/storage/Fotos");
    assert_eq!(row["job"]["target"], "Anderer Ort");
    assert_eq!(row["job"]["runBefore"], "");
    assert!(!row.to_string().contains("private"));
    assert_eq!(row["last"]["toOwn"], 7);
    assert_eq!(row["last"]["toOther"], 3);
    assert_eq!(row["last"]["timeMs"], 2000);
    assert_eq!(row["last"]["errors"], 1);
    assert_eq!(row["last"]["conflicts"], 2);
    assert_eq!(row["canForget"], true);
    assert_eq!(row["running"], true);
    assert_eq!(row["hold"], "Ruht: anderes Setup");
    assert_eq!(row["displayBlock"]["side"], "a");
    assert_eq!(row["block"]["side"], "b");
    assert!(row["confirmReason"].is_null());
    let rules = &row["editRules"][Direction::BtoA.as_str()];
    assert!(rules["locked"]["source"].as_str().unwrap().contains("PC"));
    assert!(rules["denied"]["direction"][Direction::Both.as_str()].as_str().unwrap().contains("Schreibrecht"));

    for (name, action) in [
        ("run", PartnerAction::Run { cause: partner::RunCauseWire::Manual }),
        ("cancel", PartnerAction::Cancel),
        ("enable", PartnerAction::SetEnabled { enabled: true }),
        ("disable", PartnerAction::SetEnabled { enabled: false }),
        ("delete", PartnerAction::Delete),
    ] {
        assert_eq!(parse_action(&json!({"action":name})).unwrap(), action);
    }
    assert_eq!(
        parse_action(&json!({"action":"confirmBlock", "kind":block})).unwrap(),
        PartnerAction::ConfirmBlock { block },
    );

    let changes = draft_changes(&record, json!({"name":"Neue Fotos"}).as_object().unwrap()).unwrap();
    assert_eq!(changes, [KeyChange { key: "name".into(), from: "Fotos".into(), to: "Neue Fotos".into() }]);
    let command = parse_action(&json!({"action":"edit", "baseSeq":5, "changes":changes})).unwrap();
    assert_eq!(command, PartnerAction::Edit { base_seq: 5, changes: changes.clone() });
    checked_edit(&record, &changes).unwrap();
    assert!(draft_changes(&record, json!({"source":"/other"}).as_object().unwrap()).is_err());
    let direction = draft_changes(&record, json!({"direction":"both"}).as_object().unwrap()).unwrap();
    assert_eq!(direction[0].from, Direction::AtoB.as_str());
    assert!(checked_edit(&record, &direction).unwrap_err().message.contains("Schreibrecht"));

    for args in [
        json!({}),
        json!({"action":"local"}),
        json!({"action":"confirmBlock"}),
        json!({"action":"confirmBlock","kind":{"type":"future_block"}}),
        json!({"action":"edit","baseSeq":-1,"changes":[]}),
        json!({"action":"edit","baseSeq":1,"changes":[]}),
        json!({"action":"edit","baseSeq":1,"changes":[{"key":"name"}]}),
    ] {
        assert_eq!(parse_action(&args).unwrap_err().kind, "invalid", "{args}");
    }
}
