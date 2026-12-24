//! The counterparts on disk, their outbox, run requests and the place
//! digest (plan C3, C4, C6, C7; D3 P-03, P-05, P-06, P-22, P-23, P-24,
//! P-28).
use super::outbox::{enqueue, pending, pending_values, results, settle, MAX_PENDING, MAX_RESULTS};
use super::places::{local_digest, normal_text_for_tests};
use super::run_requests::{ack_outcome, record_outcome, take_all, take_outcomes, write, RequestOutcome, RunAction, RunRequest};
use super::store::{coordinator_key, Applied, Limits, PartnerStore, Refusal, Update, STALE_AFTER_MS};
use crate::partner::core::pair::{holder, known_pair, place_digest, winner};
use crate::partner::core::recent::{RecentIds, RECENT_IDS};
use crate::partner::core::types::{
    DeviceRef, OtherSide, PartnerAction, PartnerAnnouncement, PartnerResult, PartnerStatus, Relation,
    Rights, RunCauseWire, Side,
};

const EPOCH_1: &str = "0123456789abcdef0123456789abcdef";
const EPOCH_2: &str = "fedcba9876543210fedcba9876543210";

fn device(id: &str) -> DeviceRef {
    DeviceRef {
        device_id: id.into(),
        label: format!("Gerät {id}"),
    }
}

fn announced(settings_len: usize) -> PartnerAnnouncement {
    PartnerAnnouncement {
        coordinator_label: "Laptop".into(),
        relation: Relation::Direct,
        own_side: Side::B,
        own_place: "/Docs/P".into(),
        other: OtherSide {
            display: "Ordner „P“ auf Laptop".into(),
            device_id: Some("dev-a".into()),
            digest: None,
        },
        settings: "x".repeat(settings_len),
        has_commands: false,
        status: PartnerStatus::default(),
        project: None,
        rights: Rights::Read,
    }
}

fn update<'a>(coordinator: &'a DeviceRef, job: &'a str, epoch: &'a str, seq: u64, record: Option<PartnerAnnouncement>) -> Update<'a> {
    Update {
        coordinator,
        job_id: job,
        epoch,
        seq,
        announced: record,
        own_physical: Some("/home/bob/Docs/P".into()),
        own_digest: Some("d".repeat(64)),
        now_ms: 1_000,
    }
}

#[test]
fn partner_task_store_keys_records_by_coordinator() {
    let dir = tempfile::tempdir().unwrap();
    let store = PartnerStore::at(dir.path().to_path_buf());
    let (a, b) = (device("dev-a"), device("dev-b"));
    assert_eq!(store.apply(update(&a, "job1", EPOCH_1, 1, Some(announced(10)))), Ok(Applied::Stored));
    // The record lies under the key of the principal's device ID.
    let key = coordinator_key("dev-a");
    assert_eq!(key.len(), 16);
    assert!(dir.path().join(&key).join("job1.json").is_file());
    // Another coordinator with the same job ID writes its own record.
    assert_eq!(store.apply(update(&b, "job1", EPOCH_2, 9, Some(announced(20)))), Ok(Applied::Stored));
    let from_a = store.get("dev-a", "job1").unwrap().unwrap();
    assert_eq!((from_a.seq, from_a.announced.settings.len()), (1, 10));
    assert_eq!(store.load_for("dev-a").records.len(), 1);
    assert_eq!(store.load().records.len(), 2);
    assert_eq!(from_a.own_physical.as_deref(), Some("/home/bob/Docs/P"));
    // An older or repeated state of the same epoch changes nothing.
    assert_eq!(store.apply(update(&a, "job1", EPOCH_1, 1, Some(announced(30)))), Ok(Applied::Ignored));
    assert_eq!(store.apply(update(&a, "job1", EPOCH_1, 2, Some(announced(30)))), Ok(Applied::Stored));
    // Invalid names never form a path.
    for (job, epoch) in [("../x", EPOCH_1), ("a/b", EPOCH_1), ("", EPOCH_1), ("job1", "zz")] {
        assert!(matches!(store.apply(update(&a, job, epoch, 5, Some(announced(1)))), Err(Refusal::Invalid(_))), "{job}");
    }
    // Limits per coordinator: record size, count, bytes.
    let small = PartnerStore::at(dir.path().join("small")).with_limits(Limits {
        record_bytes: 3_000,
        per_coordinator: 2,
        bytes_per_coordinator: 3_900,
        records: 100,
        bytes: 1_000_000,
    });
    assert_eq!(small.apply(update(&a, "big", EPOCH_1, 1, Some(announced(3_000)))), Err(Refusal::RecordTooLarge));
    assert_eq!(small.apply(update(&a, "j1", EPOCH_1, 1, Some(announced(900)))), Ok(Applied::Stored));
    assert_eq!(small.apply(update(&a, "j2", EPOCH_1, 1, Some(announced(900)))), Ok(Applied::Stored));
    assert_eq!(small.apply(update(&a, "j3", EPOCH_1, 1, Some(announced(10)))), Err(Refusal::CoordinatorRecords));
    // Replacing a record does not count it twice.
    assert_eq!(small.apply(update(&a, "j2", EPOCH_1, 2, Some(announced(1_000)))), Ok(Applied::Stored));
    assert_eq!(small.apply(update(&a, "j2", EPOCH_1, 3, Some(announced(1_900)))), Err(Refusal::CoordinatorBytes));
    let text = Refusal::CoordinatorRecords.text("Handy");
    assert_eq!(text, "Gegenstück abgelehnt: Handy hat die Grenze für Gegenstücke erreicht (512 Gegenstücke je Gerät)");
    assert_eq!(PartnerStore::at(dir.path().to_path_buf()).limits(), Limits {
        record_bytes: 2 * 1024 * 1024,
        per_coordinator: 512,
        bytes_per_coordinator: 64 * 1024 * 1024,
        records: 2048,
        bytes: 256 * 1024 * 1024,
    });
    // `None` removes record, outbox and results.
    enqueue(&store, "dev-a", "job1", PartnerAction::Delete, 5).unwrap();
    let id = pending(&store, "dev-a", "job1").unwrap()[0].request_id.clone();
    settle(&store, "dev-a", "job1", &[PartnerResult { request_id: id, ok: true, message: String::new() }]).unwrap();
    enqueue(&store, "dev-a", "job1", PartnerAction::Cancel, 6).unwrap();
    assert_eq!(store.apply(update(&a, "job1", EPOCH_1, 3, None)), Ok(Applied::Removed));
    assert!(store.get("dev-a", "job1").unwrap().is_none());
    assert!(pending(&store, "dev-a", "job1").unwrap().is_empty());
    assert!(results(&store, "dev-a", "job1").is_empty());
    assert!(store.get("dev-b", "job1").unwrap().is_some(), "the other coordinator's record stays");
}

#[test]
fn partner_task_store_accepts_new_coordinator_epoch() {
    let dir = tempfile::tempdir().unwrap();
    let store = PartnerStore::at(dir.path().to_path_buf());
    let a = device("dev-a");
    assert_eq!(store.apply(update(&a, "job1", EPOCH_1, 50, Some(announced(5)))), Ok(Applied::Stored));
    assert_eq!(store.apply(update(&a, "job1", EPOCH_1, 49, Some(announced(6)))), Ok(Applied::Ignored));
    // A reinstalled coordinator starts with a new epoch and a small number.
    assert_eq!(store.apply(update(&a, "job1", EPOCH_2, 1, Some(announced(7)))), Ok(Applied::Stored));
    let stored = store.get("dev-a", "job1").unwrap().unwrap();
    assert_eq!((stored.epoch.as_str(), stored.seq, stored.announced.settings.len()), (EPOCH_2, 1, 7));
    assert_eq!(store.apply(update(&a, "job1", EPOCH_2, 1, None)), Ok(Applied::Ignored));
    assert_eq!(store.apply(update(&a, "job1", EPOCH_1, 0, None)), Ok(Applied::Removed));
}

#[test]
fn partner_task_store_global_cap() {
    let dir = tempfile::tempdir().unwrap();
    let store = PartnerStore::at(dir.path().to_path_buf()).with_limits(Limits {
        record_bytes: 10_000,
        per_coordinator: 10,
        bytes_per_coordinator: 100_000,
        records: 3,
        bytes: 5_000,
    });
    let devices: Vec<DeviceRef> = ["d1", "d2", "d3", "d4"].iter().map(|id| device(id)).collect();
    for coordinator in &devices[..3] {
        assert_eq!(store.apply(update(coordinator, "job", EPOCH_1, 1, Some(announced(100)))), Ok(Applied::Stored));
    }
    let refused = store.apply(update(&devices[3], "job", EPOCH_1, 1, Some(announced(100))));
    assert_eq!(refused, Err(Refusal::TotalRecords));
    assert!(refused.unwrap_err().text("Handy").contains("(2048 Gegenstücke)"));
    assert!(store.get("d4", "job").unwrap().is_none(), "nothing written");
    let bytes = PartnerStore::at(dir.path().join("bytes")).with_limits(Limits {
        record_bytes: 10_000,
        per_coordinator: 10,
        bytes_per_coordinator: 100_000,
        records: 100,
        bytes: 2_500,
    });
    assert_eq!(bytes.apply(update(&devices[0], "job", EPOCH_1, 1, Some(announced(1_000)))), Ok(Applied::Stored));
    assert_eq!(bytes.apply(update(&devices[1], "job", EPOCH_1, 1, Some(announced(1_000)))), Err(Refusal::TotalBytes));
    assert!(Refusal::TotalBytes.text("Handy").contains("(256 MiB)"));
}

#[test]
fn partner_task_outbox_delivers_at_least_once_and_coordinator_dedups() {
    let dir = tempfile::tempdir().unwrap();
    let store = PartnerStore::at(dir.path().to_path_buf());
    let a = device("dev-a");
    assert!(enqueue(&store, "dev-a", "job1", PartnerAction::Cancel, 1).is_err(), "no counterpart, no command");
    store.apply(update(&a, "job1", EPOCH_1, 1, Some(announced(5)))).unwrap();
    let run = enqueue(&store, "dev-a", "job1", PartnerAction::Run { cause: RunCauseWire::Manual }, 10).unwrap();
    assert_eq!(run.basis, (EPOCH_1.into(), 1));
    let stale = super::outbox::enqueue_at(&store, "dev-a", "job1", PartnerAction::Delete, 11, Some(("old", 1)));
    assert!(stale.is_err());
    // The command stays until its result comes back.
    for _ in 0..2 {
        let values = pending_values(&store, "dev-a", "job1").unwrap();
        assert_eq!(values.len(), 1);
        assert_eq!(values[0]["request_id"], run.request_id.as_str());
        assert_eq!(values[0]["action"]["kind"], "run");
    }
    // Delivered twice, run once at the coordinator.
    let mut ran = RecentIds::default();
    assert!(ran.insert(&run.request_id));
    assert!(!ran.insert(&run.request_id));
    for index in 0..(RECENT_IDS + 5) {
        ran.insert(&format!("{index:016x}"));
    }
    assert_eq!(ran.len(), RECENT_IDS);
    assert!(!ran.contains(&run.request_id), "only the last 64 are kept");
    let result = PartnerResult { request_id: run.request_id.clone(), ok: true, message: "Lauf angefordert".into() };
    settle(&store, "dev-a", "job1", &[result.clone(), result.clone()]).unwrap();
    assert!(pending(&store, "dev-a", "job1").unwrap().is_empty());
    assert_eq!(results(&store, "dev-a", "job1"), vec![result]);
    // At most 32 open commands; the 33rd is refused with the coordinator.
    for index in 0..MAX_PENDING {
        enqueue(&store, "dev-a", "job1", PartnerAction::SetEnabled { enabled: index % 2 == 0 }, 100 + index as i64).unwrap();
    }
    let error = enqueue(&store, "dev-a", "job1", PartnerAction::Cancel, 999).unwrap_err();
    assert_eq!(error, "zu viele offene Befehle für Gerät dev-a");
    let open = pending(&store, "dev-a", "job1").unwrap();
    assert_eq!(open.len(), MAX_PENDING);
    assert!(open.windows(2).all(|pair| pair[0].issued_ms <= pair[1].issued_ms), "oldest first");
    // The last 32 results stay.
    let answers: Vec<PartnerResult> = open
        .iter()
        .map(|command| PartnerResult { request_id: command.request_id.clone(), ok: false, message: "x".into() })
        .collect();
    settle(&store, "dev-a", "job1", &answers).unwrap();
    let kept = results(&store, "dev-a", "job1");
    assert_eq!(kept.len(), MAX_RESULTS);
    assert_eq!(kept.last().map(|result| &result.request_id), answers.last().map(|result| &result.request_id));
    // A result with an invalid request ID touches no file.
    settle(&store, "dev-a", "job1", &[PartnerResult { request_id: "../../x".into(), ok: true, message: String::new() }]).unwrap();
    assert_eq!(results(&store, "dev-a", "job1").len(), MAX_RESULTS);
}

#[test]
fn partner_task_outbox_cross_process_atomic() {
    let dir = tempfile::tempdir().unwrap();
    let store = PartnerStore::at(dir.path().to_path_buf());
    store.apply(update(&device("dev-a"), "job1", EPOCH_1, 1, Some(announced(5)))).unwrap();
    let command = enqueue(&store, "dev-a", "job1", PartnerAction::Delete, 1).unwrap();
    let outbox = store.outbox_dir("dev-a", "job1");
    // One file per command, named by its request ID.
    let names: Vec<String> = std::fs::read_dir(&outbox)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec![format!("{}.json", command.request_id)]);
    // A staging file of another process's atomic write and a foreign name
    // are never read.
    std::fs::write(outbox.join(".se-private-0011223344556677.tmp"), b"{\"request_id\":").unwrap();
    std::fs::write(outbox.join("notes.txt"), b"x").unwrap();
    std::fs::write(outbox.join("00000000000000ff.json"), b"{broken").unwrap();
    let open = pending(&store, "dev-a", "job1").unwrap();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].request_id, command.request_id);
    // A command another process wrote is seen by the next read.
    let other = PartnerStore::at(dir.path().to_path_buf());
    enqueue(&other, "dev-a", "job1", PartnerAction::Cancel, 2).unwrap();
    assert_eq!(pending(&store, "dev-a", "job1").unwrap().len(), 2);

    // Run requests: one file per request, taken oldest first, removed even
    // when broken; staging files stay untouched.
    let requests = dir.path().join("run-requests");
    let request = |id: &str, at_ms: i64, action: RunAction| RunRequest {
        job_id: "job1".into(),
        action,
        cause: RunCauseWire::Manual,
        from: "local".into(),
        binding: String::new(),
        request_id: id.into(),
        at_ms,
    };
    write(&requests, &request("00000000000000b2", 20, RunAction::Cancel)).unwrap();
    write(&requests, &request("00000000000000a1", 10, RunAction::Run)).unwrap();
    assert!(write(&requests, &RunRequest { job_id: "../x".into(), ..request("00000000000000c3", 1, RunAction::Run) }).is_err());
    std::fs::write(requests.join("job1.00000000000000d4.req"), b"nonsense").unwrap();
    std::fs::write(requests.join(".se-private-aa.tmp"), b"{").unwrap();
    let taken = take_all(&requests);
    assert_eq!(taken.len(), 3);
    assert!(taken[0].is_err(), "the broken file is reported first and removed");
    assert_eq!(taken[1].as_ref().unwrap().action, RunAction::Run);
    assert_eq!(taken[2].as_ref().unwrap().action, RunAction::Cancel);
    assert!(take_all(&requests).is_empty());
    assert!(requests.join(".se-private-aa.tmp").exists());
    for from in ["local", "remote-a", "remote-b"] {
        let mut same_id = request("00000000000000a1", 10, RunAction::Run);
        same_id.from = from.into();
        write(&requests, &same_id).unwrap();
    }
    assert_eq!(take_all(&requests).into_iter().collect::<Result<Vec<_>, _>>().unwrap().len(), 3);
    let outcome = RequestOutcome {
        job_id: "job1".into(),
        from: "dev-b".into(),
        result: PartnerResult { request_id: "00000000000000a1".into(), ok: false, message: "pausiert".into() },
    };
    record_outcome(&requests, &outcome).unwrap();
    assert_eq!(take_outcomes(&requests), vec![outcome.clone()]);
    // A coordinator failing between read and route persistence must retry.
    assert_eq!(take_outcomes(&requests), vec![outcome.clone()]);
    let mut newer = outcome.clone();
    newer.result.message.push('!');
    record_outcome(&requests, &newer).unwrap();
    ack_outcome(&requests, &outcome).unwrap();
    assert_eq!(take_outcomes(&requests), vec![newer.clone()]);
    ack_outcome(&requests, &newer).unwrap();
    assert!(take_outcomes(&requests).is_empty());
}

#[test]
fn partner_task_forget_local_when_stale() {
    let dir = tempfile::tempdir().unwrap();
    let store = PartnerStore::at(dir.path().to_path_buf());
    let a = device("dev-a");
    store.apply(update(&a, "job1", EPOCH_1, 1, Some(announced(5)))).unwrap();
    let error = store.forget("dev-a", "job1", 1_000 + STALE_AFTER_MS - 1, true).unwrap_err();
    assert!(error.contains("pflegt dieses Gegenstück noch"), "{error}");
    assert!(store.get("dev-a", "job1").unwrap().is_some());
    store.forget("dev-a", "job1", 1_000 + STALE_AFTER_MS, true).unwrap();
    assert!(store.get("dev-a", "job1").unwrap().is_none());
    // The next state of the coordinator creates it again.
    store.apply(update(&a, "job1", EPOCH_1, 2, Some(announced(5)))).unwrap();
    store.forget("dev-a", "job1", 1_001, false).unwrap();
    store.apply(update(&a, "job1", EPOCH_1, 3, Some(announced(5)))).unwrap();
    assert!(store.get("dev-a", "job1").unwrap().is_some());
    assert!(store.forget("dev-a", "nothing", 1, false).is_err());
}

#[test]
fn partner_task_duplicate_pair_same_winner_on_both_devices() {
    // Spellings of one place give one normal form.
    for fold in [true, false] {
        let base = normal_text_for_tests("/data/Projekt", fold);
        assert_eq!(normal_text_for_tests("/data/Projekt/", fold), base);
        assert_eq!(normal_text_for_tests(r"\data\Projekt", fold), base);
    }
    assert_eq!(normal_text_for_tests(r"\\?\C:\Data\Projekt\", true), "c:/data/projekt");
    assert_eq!(normal_text_for_tests(r"C:\DATA\projekt", true), "c:/data/projekt");
    assert_ne!(normal_text_for_tests("/data/Projekt", false), normal_text_for_tests("/data/projekt", false));
    assert_eq!(normal_text_for_tests(r"\\?\UNC\nas\share\P", false), "//nas/share/P");
    assert_eq!(normal_text_for_tests("/", false), "/");
    assert_eq!(normal_text_for_tests(r"C:\", true), "c:/");
    // Canonicalization uses the actual filesystem (resolve_existing).
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("real");
    std::fs::create_dir_all(real.join("x")).unwrap();
    #[cfg(unix)]
    super::unix_tests::check_link(dir.path(), &real);
    assert_eq!(local_digest("dev-a", &real), local_digest("dev-a", &real.join("x").join("..")));
    assert_ne!(local_digest("dev-a", &real), local_digest("dev-b", &real), "the owner is part of the digest");

    // Same pair → one winner, whatever the order and whoever computes.
    let (p, q) = (place_digest("dev-a", "/data/p"), place_digest("dev-b", "/docs/q"));
    let pair = known_pair(Some(&p), Some(&q)).unwrap();
    assert_eq!(known_pair(Some(&q), Some(&p)).unwrap(), pair);
    let own = ("dev-a", "job-a");
    let other = ("dev-b", "job-b");
    assert_eq!(winner(own, other), winner(other, own));
    // On device a: its own setup rests only if the other one wins.
    let on_a = holder(own, Some(&pair), [(other, Some(&pair))]);
    let on_b = holder(other, Some(&pair), [(own, Some(&pair))]);
    assert_eq!(on_a, None, "dev-a < dev-b: the setup of dev-a runs");
    assert_eq!(on_b, Some(own), "the setup of dev-b rests on dev-b");
    // Different places → no rest; a missing digest → no rest.
    let elsewhere = known_pair(Some(&p), Some(&place_digest("dev-b", "/docs/r"))).unwrap();
    assert_eq!(holder(other, Some(&pair), [(own, Some(&elsewhere))]), None);
    assert_eq!(known_pair(Some(&p), None), None);
    assert_eq!(holder(other, None, [(own, Some(&pair))]), None);
    assert_eq!(holder(other, Some(&pair), [(own, None)]), None);
}
