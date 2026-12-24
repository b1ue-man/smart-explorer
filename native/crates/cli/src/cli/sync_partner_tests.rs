use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::bisync::Direction;
use crate::partner::{
    DeviceRef, OtherSide, PartnerAction, PartnerAnnouncement, PartnerCommand, PartnerRecord,
    PartnerResult, PartnerStatus, Relation, Rights, RunAction, RunCauseWire, Side,
};
use crate::syncjobs::{persistence_codec::serialize_kv, BrokenJob, JobLoadReport, SyncJob};

use super::{
    output,
    partners::{self, Selected},
    requests,
    tests::parse,
    Command,
};

fn counterpart() -> PartnerRecord {
    let mut setup = SyncJob::new(
        "Archive".into(),
        "Ordner „Dokumente“ auf NAS".into(),
        "/Docs/archive".into(),
    );
    setup.id = "abcd1234".into();
    setup.direction = Direction::AtoB;
    PartnerRecord {
        coordinator: DeviceRef { device_id: "nas-id".into(), label: "NAS".into() },
        job_id: setup.id.clone(),
        epoch: "0123456789abcdef0123456789abcdef".into(),
        seq: 4,
        received_ms: 12_345,
        own_physical: Some("/local/archive".into()),
        own_digest: None,
        announced: PartnerAnnouncement {
            coordinator_label: "NAS".into(),
            relation: Relation::Direct,
            own_side: Side::B,
            own_place: setup.target.clone(),
            other: OtherSide { display: setup.source.clone(), ..OtherSide::default() },
            settings: serialize_kv(&setup),
            has_commands: false,
            status: PartnerStatus {
                enabled: true,
                blocked: Some(json!({"type": "side_empty", "side": "a", "previous": 51})),
                last_when: 11_222,
                last_to_own: 3,
                last_to_other: 2,
                ..PartnerStatus::default()
            },
            project: None,
            rights: Rights::Write,
        },
    }
}

#[test]
fn partner_task_cli_partner_commands() {
    const SELECTOR: &str = "@nas-id/abcd1234";
    let record = counterpart();

    assert!(matches!(parse(&["partners", "--json"]).unwrap(), Command::Partners { json: true }));
    assert!(matches!(parse(&["show", SELECTOR, "--json"]).unwrap(), Command::Show(args)
        if args.job.job == SELECTOR && args.json));
    assert!(matches!(parse(&["run", SELECTOR]).unwrap(), Command::Run(args) if args.job == SELECTOR));
    assert_eq!(requests::run_action(RunAction::Run), PartnerAction::Run { cause: RunCauseWire::Manual });
    assert!(matches!(parse(&["cancel", SELECTOR]).unwrap(), Command::Cancel(args) if args.job == SELECTOR));
    assert_eq!(requests::run_action(RunAction::Cancel), PartnerAction::Cancel);
    assert!(matches!(parse(&["confirm", SELECTOR]).unwrap(), Command::Confirm(args) if args.job == SELECTOR));
    assert_eq!(
        requests::confirm_action(&record).unwrap(),
        PartnerAction::ConfirmBlock { block: json!({"type": "side_empty", "side": "a", "previous": 51}) },
    );
    assert!(matches!(parse(&["enable", SELECTOR]).unwrap(), Command::Enable(args) if args.job == SELECTOR));
    assert!(matches!(parse(&["disable", SELECTOR]).unwrap(), Command::Disable(args) if args.job == SELECTOR));
    assert!(matches!(parse(&["remove", SELECTOR]).unwrap(), Command::Remove { job, local: false }
        if job.job == SELECTOR));
    assert!(matches!(parse(&["remove", SELECTOR, "--local"]).unwrap(), Command::Remove { job, local: true }
        if job.job == SELECTOR));
    let Command::Edit(edit) = parse(&["edit", SELECTOR, "--direction", "a2b", "--json"]).unwrap() else {
        panic!("expected edit");
    };
    assert!(edit.json);
    let Some(PartnerAction::Edit { base_seq, changes }) = requests::edit_action(&record, edit.options).unwrap() else {
        panic!("expected partner edit");
    };
    assert_eq!(base_seq, 4);
    assert_eq!(changes.len(), 1);
    assert_eq!((&*changes[0].key, &*changes[0].from, &*changes[0].to), ("direction", "a2b", "b2a"));

    let Command::Edit(edit) = parse(&["edit", SELECTOR, "--direction", "a2b"]).unwrap() else {
        panic!("expected edit");
    };
    let mut readonly = record.clone();
    readonly.announced.rights = Rights::Read;
    assert!(requests::edit_action(&readonly, edit.options).unwrap_err().contains("Schreibrecht"));
    let Command::Edit(edit) = parse(&["edit", SELECTOR, "--source", "not-a-locator"]).unwrap() else {
        panic!("expected edit");
    };
    assert!(requests::edit_action(&record, edit.options).unwrap_err().contains("source: nur auf NAS"));

    let load = || vec![record.clone()];
    let own = SyncJob::new("Archive".into(), "/a".into(), "/b".into());
    assert!(matches!(partners::resolve(&[own.clone()], "Archive", || panic!("local match must not load partners")),
        Ok(Selected::Own(job)) if job.id == own.id));
    let named_like_selector = SyncJob::new(SELECTOR.into(), "/a".into(), "/b".into());
    assert!(matches!(partners::resolve(&[named_like_selector], SELECTOR, || panic!("local match wins")),
        Ok(Selected::Own(_))));
    for arg in ["abcd", "Archive"] {
        let Command::Remove { job, .. } = parse(&["remove", arg]).unwrap() else {
            panic!("expected remove");
        };
        assert!(partners::resolve(&[], &job.job, || panic!("not a counterpart selector"))
            .err().unwrap().contains("not found"));
    }
    assert!(partners::resolve(&[], "@NAS/abcd", load).err().unwrap().contains("not found"));
    for arg in [SELECTOR, "@NAS/abcd1234"] {
        assert!(matches!(partners::resolve(&[own.clone()], arg, load),
            Ok(Selected::Partner(found)) if found == record));
    }
    let mut same_label = record.clone();
    same_label.coordinator.device_id = "other-id".into();
    assert!(partners::resolve(&[], "@NAS/abcd1234", || vec![record.clone(), same_label])
        .err().unwrap().contains("ambiguous"));
    for feature in ["Protokoll", "Vergleichen"] {
        assert_eq!(Selected::Partner(record.clone()).own_for(feature).unwrap_err(),
            format!("{feature} auf NAS"));
    }

    let pending = [PartnerCommand { basis: Default::default(), request_id: "0123456789abcdef".into(), action: PartnerAction::Cancel, issued_ms: 12_346 }];
    let results = [PartnerResult { request_id: "fedcba9876543210".into(), ok: false, message: "pausiert".into() }];
    let row = partners::row_value(&record, &pending, &results, Some("Ruht: Testgrund".into()), true).unwrap();
    assert_eq!(row["selector"], SELECTOR);
    assert_eq!(row["settings"]["direction"], "b2a");
    assert_eq!(row["settings"]["source"], "/local/archive");
    assert_eq!(row["settings"]["target"], "Ordner „Dokumente“ auf NAS");
    assert!(row["settings"].get("log_verbose").is_none());
    assert_eq!(row["status"]["blocked"]["side"], "b");
    assert_eq!(row["status"]["last_to_own"], 3);
    assert_eq!(row["pending"][0]["action"]["kind"], "cancel");
    assert_eq!(row["results"][0]["message"], "pausiert");
    let text = partners::summary_lines(&row).join("\n");
    for expected in [SELECTOR, "geführt von NAS", "b2a", "Ruht: Testgrund", "Offen: cancel",
        "abgelehnt", "Protokoll auf NAS", "Konflikte auf NAS lösen"] {
        assert!(text.contains(expected), "{expected}: {text}");
    }

    assert_eq!(partners::hint_line(false, || panic!("nonterminal must not count counterparts")), None);
    assert_eq!(partners::hint_line(true, || 0), None);
    assert_eq!(partners::hint_line(true, || 1).as_deref(), Some("1 Setups von anderen Geräten: se sync partners"));
    let report = JobLoadReport {
        jobs: vec![own],
        broken: vec![BrokenJob { id: "broken".into(), path: "broken.conf".into(), error: "bad setting".into() }],
    };
    let states = BTreeMap::new();
    // The pre-counterpart list assembled this exact JSON array, in this order.
    let mut legacy: Vec<Value> = report.jobs.iter().map(|job| output::job_value(job, None, 0)).collect();
    legacy.extend(report.broken.iter().map(output::broken_value));
    assert_eq!(output::list_json(&report, &states, 0).unwrap().as_bytes(),
        serde_json::to_string_pretty(&Value::Array(legacy)).unwrap().as_bytes());
}

#[test]
fn m8_sync_actions_accept_json_and_notes_stay_local() {
    for name in ["run", "cancel", "confirm", "remove", "enable", "disable"] {
        assert!(parse(&[name, "@nas-id/abcd1234", "--json"]).is_ok());
    }
    let job = SyncJob::new("Docs".into(), "/a".into(), "/b".into());
    let own = output::job_value(&job, None, 0);
    for key in ["held_reason", "own_notes"] {
        assert!(own.get(key).is_some());
        assert!(output::partner_settings(&job).get(key).is_none());
        assert!(!output::show_lines(&own)
            .iter()
            .any(|line| line.starts_with(key)));
    }
    assert_eq!(partners::selector(&counterpart()), "@nas-id/abcd1234");
}

#[test]
fn m8_sync_completion_keeps_own_ids_and_disambiguates_partner_labels() {
    let nas = counterpart();
    let mut second = counterpart();
    second.coordinator.device_id = "second-id".into();
    let own = vec![clap_complete::CompletionCandidate::new("abcd1234")];
    let entries = partners::with_partners(own, &[nas, second]);
    assert_eq!(entries.len(), 3);
    assert_eq!(entries[0].get_value(), "abcd1234");
    assert_eq!(entries[1].get_value(), "@nas-id/abcd1234");
    assert_eq!(entries[2].get_value(), "@second-id/abcd1234");
}
