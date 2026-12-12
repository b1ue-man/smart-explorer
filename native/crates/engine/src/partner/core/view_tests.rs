//! The counterpart's view, the announcement and the displays (plan C3,
//! D3 P-01, P-04, P-25, P-26, P-37).
use super::announce::{announcement, AnnounceFacts};
use super::display::{announced_settings, display_other, DisplayNames};
use super::edit_apply::key_values;
use super::invert::{announced_status, block_for_display, invert, invert_status};
use super::pair::place_digest;
use super::sides::{counterpart_sides, vault_on_share};
use super::types::{PartnerStatus, Relation, Rights, Side};
use crate::bisync::{ConflictMode, Direction};
use crate::share::PeerOpenTarget;
use crate::syncjobs::persistence_codec::serialize_kv;
use crate::syncjobs::{
    BlockKind, Blocked, FailureKind, JobError, JobKind, JobResult, JobSide, JobState, SyncJob,
};

const CONFLICTS: [ConflictMode; 8] = [
    ConflictMode::FileLevel,
    ConflictMode::NewerWins,
    ConflictMode::OlderWins,
    ConflictMode::LargerWins,
    ConflictMode::SmallerWins,
    ConflictMode::SourceWins,
    ConflictMode::DestWins,
    ConflictMode::KeepBoth,
];

fn names() -> DisplayNames<'static> {
    DisplayNames {
        coordinator: "Laptop",
        share_device: &|target: &PeerOpenTarget| match target {
            PeerOpenTarget::RoomDevice { device_id, .. } if device_id == "d3" => {
                Some("Tablet".into())
            }
            _ => None,
        },
        vault: &|site: &str| (site == "SITE").then(|| "Privat".to_string()),
    }
}

#[test]
fn partner_task_invert_is_an_involution() {
    for direction in [Direction::AtoB, Direction::BtoA, Direction::Both] {
        for conflict in CONFLICTS {
            let mut job = SyncJob::new(
                "P".into(),
                "/data/P".into(),
                "share://direct/c1/Docs/P".into(),
            );
            job.direction = direction;
            job.conflict = conflict;
            job.ignore = vec!["*.tmp".into()];
            let once = invert(&job);
            assert_eq!(serialize_kv(&invert(&once)), serialize_kv(&job));
            assert_eq!(
                (once.source.as_str(), once.target.as_str()),
                (job.target.as_str(), job.source.as_str())
            );
            let expected_direction = match direction {
                Direction::AtoB => Direction::BtoA,
                Direction::BtoA => Direction::AtoB,
                Direction::Both => Direction::Both,
            };
            assert_eq!(once.direction, expected_direction);
            let expected_conflict = match conflict {
                ConflictMode::SourceWins => ConflictMode::DestWins,
                ConflictMode::DestWins => ConflictMode::SourceWins,
                other => other,
            };
            assert_eq!(once.conflict, expected_conflict);
            // Every other key keeps its value.
            let (before, after) = (
                key_values(&serialize_kv(&job)),
                key_values(&serialize_kv(&once)),
            );
            for (key, value) in &before {
                if !["source", "target", "direction", "conflict"].contains(&key.as_str()) {
                    assert_eq!(after.get(key), Some(value), "{key}");
                }
            }
        }
    }
    let mut vault = SyncJob::new(
        "V".into(),
        "vault-store://aa".into(),
        "vault-store://bb".into(),
    );
    vault.kind = JobKind::Vault;
    vault.vault_site_a = "aa".into();
    vault.vault_site_b = "bb".into();
    let once = invert(&vault);
    assert_eq!(
        (once.vault_site_a.as_str(), once.vault_site_b.as_str()),
        ("bb", "aa")
    );
    assert_eq!(serialize_kv(&invert(&once)), serialize_kv(&vault));

    let status = PartnerStatus {
        last_to_own: 3,
        last_to_other: 1,
        last_errors: 2,
        ..PartnerStatus::default()
    };
    let swapped = invert_status(&status);
    assert_eq!(
        (
            swapped.last_to_own,
            swapped.last_to_other,
            swapped.last_errors
        ),
        (1, 3, 2)
    );
    assert_eq!(invert_status(&swapped), status);
}

#[test]
fn partner_task_record_strips_commands_and_credentials() {
    let mut job = SyncJob::new(
        "P".into(),
        "sftp://alice:geheim@nas:22/data/P".into(),
        "share://direct/c1/Docs/P".into(),
    );
    job.run_before = "backup.sh --token=abc".into();
    job.run_cleanup = "cleanup.sh".into();
    let other = display_other(&job.source, &names());
    assert_eq!(other, "sftp://nas/data/P");
    let (settings, has_commands) = announced_settings(&job, Side::B, "/Docs/P", &other);
    assert!(has_commands);
    for secret in [
        "backup.sh",
        "cleanup.sh",
        "abc",
        "geheim",
        "alice",
        "share://direct/c1",
    ] {
        assert!(!settings.contains(secret), "{secret} in {settings}");
    }
    let values = key_values(&settings);
    assert_eq!(
        values.get("source").map(String::as_str),
        Some("sftp://nas/data/P")
    );
    assert_eq!(values.get("target").map(String::as_str), Some("/Docs/P"));
    for key in ["run_before", "run_after", "run_cleanup"] {
        assert_eq!(values.get(key).map(String::as_str), Some(""), "{key}");
    }
    job.run_before.clear();
    job.run_cleanup.clear();
    assert!(!announced_settings(&job, Side::B, "/Docs/P", &other).1);
}

#[test]
fn partner_task_record_display_all_schemes() {
    let names = names();
    for (locator, display) in [
        ("sftp://user:pw@host:22/p?x=1", "sftp://host/p"),
        ("sftp://u@[::1]:22/p", "sftp://[::1]/p"),
        ("ftp://u:pw@ftp.example:21/a/b", "ftp://ftp.example/a/b"),
        ("ftps://u@ftp.example/a#frag", "ftps://ftp.example/a"),
        (
            "webdav://u:pw@dav.example:8080/remote/x",
            "webdav://dav.example/remote/x",
        ),
        (
            "webdavs://dav.example/remote/x?token=1",
            "webdavs://dav.example/remote/x",
        ),
        ("smb://u:pw@server/share/dir", "smb://server/share/dir"),
        (r"\\server\share\home\alice\Docs", r"\\server\share\Docs"),
        (
            r"\\?\UNC\server\share\home\alice\Docs",
            r"\\server\share\Docs",
        ),
        ("gdrive:///Docs/Projekt", "gdrive:///Docs/Projekt"),
        ("@nas:/home/alice/Docs", "@nas:/Docs"),
        ("/home/alice/Dokumente", "Ordner „Dokumente“ auf Laptop"),
        ("/home/alice/Dokumente/", "Ordner „Dokumente“ auf Laptop"),
        (r"C:\Users\alice\Dokumente", "Ordner „Dokumente“ auf Laptop"),
        (
            r"\\?\C:\Users\alice\Dokumente",
            "Ordner „Dokumente“ auf Laptop",
        ),
        ("share://room/r1/d3/Fotos/2024", "Tablet: /Fotos/2024"),
        ("share://direct/c9/Fotos", "Share-Gerät: /Fotos"),
        ("vault://SITE/Belege", "Tresor „Privat“ auf Laptop"),
    ] {
        assert_eq!(display_other(locator, &names), display, "{locator}");
    }
}

fn reported_state() -> JobState {
    JobState {
        last_result: Some(JobResult {
            when: 1_700_000_000,
            a_to_b: 3,
            b_to_a: 1,
            deleted: 2,
            conflicts: 1,
            errors: 1,
            note: "Fehler: /home/alice/Dokumente/x.txt: Zugriff verweigert".into(),
        }),
        last_error: Some(JobError {
            kind: FailureKind::Access,
            message: "Kein Zugriff auf /home/alice/Dokumente".into(),
        }),
        blocked: Some(Blocked {
            kind: BlockKind::MassDelete {
                side: JobSide::B,
                deletions: 5,
                total: 10,
            },
            detail: "5 von 10 Dateien in /home/alice/Dokumente würden gelöscht".into(),
            since: 1_700_000_000,
            confirmed: false,
        }),
        ..JobState::default()
    }
}

#[test]
fn partner_task_wire_carries_no_physical_path() {
    let mut job = SyncJob::new(
        "Dokumente".into(),
        "/home/alice/Dokumente".into(),
        "share://direct/c1/Docs/Dokumente".into(),
    );
    job.id = "job1".into();
    job.run_after = "/home/alice/bin/hook.sh".into();
    let sides = counterpart_sides(&job);
    assert_eq!(sides.len(), 1);
    assert_eq!(
        (sides[0].side, sides[0].place.as_str()),
        (Side::B, "/Docs/Dokumente")
    );
    assert_eq!(sides[0].relation(), Relation::Direct);
    let state = reported_state();
    let facts = AnnounceFacts {
        coordinator_label: "Laptop",
        other_display: display_other(&job.source, &names()),
        other_device_id: Some("dev-laptop".into()),
        other_digest: Some(place_digest("dev-laptop", "/home/alice/Dokumente")),
        state: &state,
        running: false,
        rights: Rights::Read,
    };
    let announced = announcement(&job, &sides[0], &facts);
    let wire = serde_json::to_string(&announced).unwrap();
    for leak in [
        "/home/alice",
        "alice",
        "hook.sh",
        "verweigert",
        "Kein Zugriff",
        "würden gelöscht",
        "share://",
    ] {
        assert!(!wire.contains(leak), "{leak} in {wire}");
    }
    assert!(wire.contains("Dokumente"));
    let status = &announced.status;
    assert_eq!(status.last_failure.as_deref(), Some("access"));
    assert_eq!(
        (status.last_to_own, status.last_to_other),
        (3, 1),
        "a_to_b copies into the counterpart's side B"
    );
    assert_eq!(
        (
            status.last_errors,
            status.last_conflicts,
            status.last_deleted
        ),
        (1, 1, 2)
    );
    assert_eq!(
        status.blocked,
        Some(
            serde_json::json!({ "type": "mass_delete", "side": "b", "deletions": 5, "total": 10 })
        )
    );
    assert!(announced.has_commands);
    // The record round-trips through its wire form.
    let back: super::types::PartnerAnnouncement = serde_json::from_str(&wire).unwrap();
    assert_eq!(back, announced);
    // A confirmed stop is not announced again.
    let mut confirmed = state.clone();
    if let Some(blocked) = confirmed.blocked.as_mut() {
        blocked.confirmed = true;
    }
    assert_eq!(
        announced_status(&job, &confirmed, false, Side::B).blocked,
        None
    );
}

#[test]
fn partner_task_block_side_inverted_for_display_and_confirmed_unchanged() {
    let job = SyncJob::new(
        "D".into(),
        "/data/D".into(),
        "share://direct/c1/Docs/D".into(),
    );
    let status = announced_status(&job, &reported_state(), false, Side::B);
    let kind = status.blocked.clone().unwrap();
    // The counterpart (own side B) sees its own side as A.
    let shown = block_for_display(&kind, Side::B);
    assert_eq!(shown["side"], "a");
    assert_eq!(block_for_display(&kind, Side::A)["side"], "b");
    assert_eq!(
        block_for_display(&shown, Side::B),
        kind,
        "inverting twice gives the coordinator's form"
    );
    // A stop without a side is shown unchanged.
    let limit = serde_json::json!({ "type": "delete_limit", "deletions": 9, "limit": 5 });
    assert_eq!(block_for_display(&limit, Side::B), limit);
    // The confirmation carries the coordinator's form, which reads back as
    // exactly the stored stop.
    let confirmed: BlockKind = serde_json::from_value(kind).unwrap();
    assert_eq!(
        confirmed,
        BlockKind::MassDelete {
            side: JobSide::B,
            deletions: 5,
            total: 10
        }
    );
}

#[test]
fn partner_task_vault_syncs_get_no_counterpart() {
    let mut vault = SyncJob::new(
        "V".into(),
        "vault-store://aa".into(),
        "vault-store://bb".into(),
    );
    vault.kind = JobKind::Vault;
    vault.vault_site_a = "aa".into();
    vault.vault_site_b = "bb".into();
    assert!(counterpart_sides(&vault).is_empty());
    let on_share = |site: &str| match site {
        "bb" => Some("share://direct/c1/Tresor".to_string()),
        _ => Some("/data/tresor".to_string()),
    };
    assert!(vault_on_share(&vault, &on_share));
    assert!(!vault_on_share(&vault, &|_: &str| Some(
        "/data/tresor".to_string()
    )));
    // A general setup has no `vault://` side: the endpoint check refuses it.
    assert!(crate::connect::validate_sync_endpoints(
        "vault://SITE/Belege",
        "share://direct/c1/Docs"
    )
    .is_err());
    let general = SyncJob::new(
        "G".into(),
        "share://room/r1/d3/Fotos".into(),
        "share://direct/c1/Fotos".into(),
    );
    let sides = counterpart_sides(&general);
    assert_eq!(sides.len(), 2);
    assert_eq!(
        sides[0].relation(),
        Relation::Room {
            room_id: "r1".into()
        }
    );
    assert!(!vault_on_share(&general, &on_share));
}
