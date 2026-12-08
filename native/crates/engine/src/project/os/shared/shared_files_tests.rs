use super::*;
use crate::project::core::files::{HeartbeatFile, MemberFile};
use crate::project::core::types::ProjectShared;
use crate::project::os::signed_io::test_keys;
use crate::vfs::LocalBackend;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

fn folder() -> (tempfile::TempDir, String, LocalBackend) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_string_lossy().into_owned();
    let backend = LocalBackend::new(&root);
    (dir, root, backend)
}

#[test]
fn project_signed_files_round_trip_at_their_places() {
    let (dir, root, backend) = folder();
    let (hub, member, _) = test_keys();
    let mut hub_work = WorkFile::default();
    let mut member_work = WorkFile::default();

    let mut shared =
        ProjectShared::new(PROJECT.into(), "Demo".into(), "dev-hub".into(), "PC".into());
    shared.work_folders = vec!["src".into()];
    let seq = hub_work.next_seq(10);
    publish(
        &backend,
        &shared_path(&root),
        &hub,
        PROJECT,
        FileKind::Project,
        "",
        seq,
        10,
        &shared,
    )
    .unwrap();
    // Every device reads `project.json`, the hub itself too.
    let read: Checked<ProjectShared> = read_checked(
        &backend,
        &shared_path(&root),
        &member,
        PROJECT,
        FileKind::Project,
        "dev-hub",
        &member_work,
    );
    assert_eq!(
        read,
        Checked::New {
            seq,
            value: shared.clone()
        }
    );
    let own: Checked<ProjectShared> = read_checked(
        &backend,
        &shared_path(&root),
        &hub,
        PROJECT,
        FileKind::Project,
        "dev-hub",
        &hub_work,
    );
    assert!(matches!(own, Checked::New { .. }));

    let file = MemberFile {
        label: "Laptop".into(),
        se_version: "0.5.221".into(),
    };
    let seq = member_work.next_seq(20);
    publish(
        &backend,
        &member_path(&root),
        &member,
        PROJECT,
        FileKind::Member,
        "dev-hub",
        seq,
        20,
        &file,
    )
    .unwrap();
    let read: Checked<MemberFile> = read_checked(
        &backend,
        &member_path(&root),
        &hub,
        PROJECT,
        FileKind::Member,
        "dev-x",
        &hub_work,
    );
    assert_eq!(read, Checked::New { seq, value: file });

    let beat = HeartbeatFile {
        paused: true,
        hub_goal: String::new(),
    };
    let seq = hub_work.next_seq(30);
    publish(
        &backend,
        &heartbeat_path(&root),
        &hub,
        PROJECT,
        FileKind::Heartbeat,
        "dev-x",
        seq,
        30,
        &beat,
    )
    .unwrap();
    let read: Checked<HeartbeatFile> = read_checked(
        &backend,
        &heartbeat_path(&root),
        &member,
        PROJECT,
        FileKind::Heartbeat,
        "dev-hub",
        &member_work,
    );
    assert_eq!(read.valid(), Some((seq, beat)));

    assert!(dir
        .path()
        .join(".se-project/state/hub/heartbeat.json")
        .is_file());
    assert_eq!(
        state_path(&root, "dev/x"),
        format!("{root}/.se-project/state/dev_x.json")
    );
    assert_eq!(
        reply_path(&root, "dev-x"),
        format!("{root}/.se-project/state/hub/dev-x.json")
    );
    let missing: Checked<HubReplyLike> = read_checked(
        &backend,
        &reply_path(&root, "dev-x"),
        &member,
        PROJECT,
        FileKind::HubReply,
        "dev-hub",
        &member_work,
    );
    assert_eq!(missing, Checked::Missing);
    // No stage file is left behind.
    let names: Vec<String> = std::fs::read_dir(dir.path().join(".se-project"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().all(|name| !name.contains("se-stage")),
        "{names:?}"
    );
}

type HubReplyLike = crate::project::core::files::HubReplyFile;

#[test]
fn project_forged_repeated_and_misplaced_files_are_refused() {
    let (_dir, root, backend) = folder();
    let (hub, member, stranger) = test_keys();
    let mut work = WorkFile::default();
    let state = crate::project::core::files::MemberStateFile::default();
    let path = state_path(&root, "dev-x");

    // Signed with a key that is not the contact's: refused.
    publish(
        &backend,
        &path,
        &stranger,
        PROJECT,
        FileKind::MemberState,
        "dev-hub",
        5,
        5,
        &state,
    )
    .unwrap();
    let read: Checked<crate::project::core::files::MemberStateFile> = read_checked(
        &backend,
        &path,
        &hub,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
        &work,
    );
    assert_eq!(
        read.refusal("state/dev-x.json").unwrap(),
        "ungültige Projektdatei state/dev-x.json: Signatur ungültig"
    );

    // Valid, then marked processed: the same file again is unchanged.
    publish(
        &backend,
        &path,
        &member,
        PROJECT,
        FileKind::MemberState,
        "dev-hub",
        6,
        6,
        &state,
    )
    .unwrap();
    let read: Checked<crate::project::core::files::MemberStateFile> = read_checked(
        &backend,
        &path,
        &hub,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
        &work,
    );
    assert!(matches!(read, Checked::New { seq: 6, .. }));
    work.mark_processed("dev-x", FileKind::MemberState.name(), 6);
    let again: Checked<crate::project::core::files::MemberStateFile> = read_checked(
        &backend,
        &path,
        &hub,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
        &work,
    );
    assert!(matches!(again, Checked::Unchanged { seq: 6, .. }));
    assert_eq!(again.refusal("x"), None, "no message for an unchanged file");

    // An older file put back: smaller sequence number, refused.
    publish(
        &backend,
        &path,
        &member,
        PROJECT,
        FileKind::MemberState,
        "dev-hub",
        4,
        4,
        &state,
    )
    .unwrap();
    let older: Checked<crate::project::core::files::MemberStateFile> = read_checked(
        &backend,
        &path,
        &hub,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
        &work,
    );
    assert!(matches!(older, Checked::Refused(reason) if reason.contains("kleiner")));

    // A validly signed file of another kind at this place: refused.
    let member_file = MemberFile {
        label: "L".into(),
        se_version: String::new(),
    };
    publish(
        &backend,
        &path,
        &member,
        PROJECT,
        FileKind::Member,
        "dev-hub",
        9,
        9,
        &member_file,
    )
    .unwrap();
    let misplaced: Checked<crate::project::core::files::MemberStateFile> = read_checked(
        &backend,
        &path,
        &hub,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
        &work,
    );
    assert!(matches!(misplaced, Checked::Refused(reason) if reason.contains("Dateiart")));

    // The signature binds the kind: rewriting the kind field breaks it.
    let mut file = read_signed(&backend, &path).unwrap().unwrap();
    file.kind = FileKind::MemberState;
    write_signed(&backend, &path, &file).unwrap();
    let rewritten: Checked<crate::project::core::files::MemberStateFile> = read_checked(
        &backend,
        &path,
        &hub,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
        &work,
    );
    assert!(matches!(rewritten, Checked::Refused(_)));

    // A file for another project: refused.
    publish(
        &backend,
        &path,
        &member,
        "ffffffffffffffffffffffffffffffff",
        FileKind::MemberState,
        "dev-hub",
        10,
        10,
        &state,
    )
    .unwrap();
    let foreign: Checked<crate::project::core::files::MemberStateFile> = read_checked(
        &backend,
        &path,
        &hub,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
        &work,
    );
    assert!(matches!(foreign, Checked::Refused(reason) if reason == "anderes Projekt"));
}
