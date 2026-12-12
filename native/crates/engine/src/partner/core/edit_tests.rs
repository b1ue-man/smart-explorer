//! Field rule R-SEC and edits by key (plan C5, D3 P-02, P-29, P-38).
use super::edit_apply::{
    apply_edit, changes_between, edit_changes, key_values, parse_view, EditContext,
};
use super::edit_rule::{may_confirm, required_rights};
use super::types::{KeyChange, Rights, Side};
use crate::bisync::{
    CompareMode, ConflictMode, DeletePolicy, Direction, VersioningScheme, VersionsLocation,
};
use crate::syncjobs::persistence_codec::serialize_kv;
use crate::syncjobs::{SyncJob, Trigger};

/// A setup of the coordinator: its folder as A, the counterpart's Share
/// place as B. The counterpart's other side is A.
fn setup(direction: Direction) -> SyncJob {
    let mut job = SyncJob::new(
        "Projekt".into(),
        "/data/Projekt".into(),
        "share://direct/c1/Docs/Projekt".into(),
    );
    job.id = "job1".into();
    job.direction = direction;
    job
}

fn need(cur: &SyncJob, edit: impl FnOnce(&mut SyncJob)) -> Result<Rights, &'static str> {
    let mut new = cur.clone();
    edit(&mut new);
    required_rights(cur, &new, Side::A).map(|need| need.rights)
}

#[test]
fn partner_task_edit_rule() {
    let both = setup(Direction::Both);
    // Group „gesperrt“: refused with the field name, whatever the right.
    let locked: [(&str, Box<dyn Fn(&mut SyncJob)>); 10] = [
        ("source", Box::new(|j| j.source = "/data/Anders".into())),
        (
            "target",
            Box::new(|j| j.target = "share://direct/c1/Docs/Anders".into()),
        ),
        ("run_before", Box::new(|j| j.run_before = "rm -rf /".into())),
        ("run_after", Box::new(|j| j.run_after = "x".into())),
        ("run_cleanup", Box::new(|j| j.run_cleanup = "x".into())),
        (
            "versions_location",
            Box::new(|j| j.versions_location = VersionsLocation::AppData),
        ),
        ("cross_mounts", Box::new(|j| j.cross_mounts = true)),
        (
            "connect_match",
            Box::new(|j| j.connect_match = "USB".into()),
        ),
        ("keep", Box::new(|j| j.keep = vec!["a/**".into()])),
        ("fixed", Box::new(|j| j.fixed = vec!["b/**".into()])),
    ];
    for (field, edit) in &locked {
        assert_eq!(need(&both, |j| edit(j)), Err(*field), "{field}");
    }
    // Group „frei“: no right.
    assert_eq!(need(&both, |j| j.name = "Neu".into()), Ok(Rights::None));
    assert_eq!(
        need(&both, |j| j.trigger = Trigger::RealTime),
        Ok(Rights::None)
    );
    assert_eq!(need(&both, |j| j.interval_min = 5), Ok(Rights::None));
    assert_eq!(need(&both, |j| j.bwlimit_kbps = 100), Ok(Rights::None));

    // Direction into O needs `write`, out of O newly needs `read`.
    let to_partner = setup(Direction::AtoB);
    assert_eq!(
        need(&to_partner, |j| j.direction = Direction::Both),
        Ok(Rights::Write)
    );
    assert_eq!(
        need(&to_partner, |j| j.direction = Direction::BtoA),
        Ok(Rights::Write)
    );
    let to_coordinator = setup(Direction::BtoA);
    assert_eq!(
        need(&to_coordinator, |j| j.direction = Direction::AtoB),
        Ok(Rights::Read)
    );
    assert_eq!(
        need(&both, |j| j.direction = Direction::AtoB),
        Ok(Rights::None)
    );

    // Moving files away from O needs `write`.
    assert_eq!(
        need(&to_partner, |j| j.move_files = true),
        Ok(Rights::Write)
    );
    assert_eq!(
        need(&to_coordinator, |j| j.move_files = true),
        Ok(Rights::None)
    );

    // Group „Schutz von O“ while the run writes O (Both).
    let unsafe_edits: [(&str, Box<dyn Fn(&mut SyncJob)>); 13] = [
        (
            "conflict",
            Box::new(|j| j.conflict = ConflictMode::NewerWins),
        ),
        (
            "delete_policy",
            Box::new(|j| j.delete_policy = DeletePolicy::Mirror),
        ),
        (
            "versioning_scheme",
            Box::new(|j| j.versioning_scheme = VersioningScheme::Count),
        ),
        ("retain_days", Box::new(|j| j.retain_days = 10)),
        ("retain_count", Box::new(|j| j.retain_count = 3)),
        ("use_recycle_bin", Box::new(|j| j.use_recycle_bin = false)),
        ("max_delete", Box::new(|j| j.max_delete = 0)),
        ("max_delete_pct", Box::new(|j| j.max_delete_pct = 80)),
        ("max_delete_min", Box::new(|j| j.max_delete_min = 100)),
        ("atomic_copy", Box::new(|j| j.atomic_copy = false)),
        ("verify", Box::new(|j| j.verify = false)),
        ("compare", Box::new(|j| j.compare = CompareMode::SizeOnly)),
        ("modify_window_sec", Box::new(|j| j.modify_window_sec = 2)),
    ];
    let mut guarded = both.clone();
    guarded.use_recycle_bin = true;
    guarded.verify = true;
    guarded.max_delete = 10;
    for (field, edit) in &unsafe_edits {
        let mut new = guarded.clone();
        edit(&mut new);
        let need = required_rights(&guarded, &new, Side::A).unwrap();
        assert_eq!(
            (need.rights, need.field),
            (Rights::Write, Some(*field)),
            "{field}"
        );
        // The same change while the run only writes the counterpart's side.
        let mut away = guarded.clone();
        away.direction = Direction::AtoB;
        let mut new_away = away.clone();
        edit(&mut new_away);
        assert_eq!(
            required_rights(&away, &new_away, Side::A).unwrap().rights,
            Rights::None,
            "{field}"
        );
    }
    let safe_edits: [Box<dyn Fn(&mut SyncJob)>; 7] = [
        Box::new(|j| j.conflict = ConflictMode::KeepBoth),
        Box::new(|j| j.delete_policy = DeletePolicy::NoDelete),
        Box::new(|j| j.retain_days = 0),
        Box::new(|j| j.retain_days = 60),
        Box::new(|j| j.max_delete = 5),
        Box::new(|j| j.max_delete_pct = 10),
        Box::new(|j| j.max_delete_min = 5),
    ];
    for edit in &safe_edits {
        let mut new = guarded.clone();
        edit(&mut new);
        assert_eq!(
            required_rights(&guarded, &new, Side::A).unwrap().rights,
            Rights::None
        );
    }
    let mut keep_both = guarded.clone();
    keep_both.conflict = ConflictMode::KeepBoth;
    assert_eq!(
        need(&keep_both, |j| j.conflict = ConflictMode::FileLevel),
        Ok(Rights::None)
    );

    // Group „Auswahl“: widening needs `read` while O is read only, any
    // change needs `write` while O is written.
    let mut reads_o = setup(Direction::AtoB);
    reads_o.ignore = vec!["*.tmp".into(), "build/**".into()];
    assert_eq!(
        need(&reads_o, |j| j.ignore.retain(|p| p != "*.tmp")),
        Ok(Rights::Read)
    );
    assert_eq!(
        need(&reads_o, |j| j.ignore.push("*.log".into())),
        Ok(Rights::None)
    );
    assert_eq!(
        need(&reads_o, |j| j.filter_max_size_kb = 10),
        Ok(Rights::None)
    );
    let mut limited = reads_o.clone();
    limited.filter_max_size_kb = 10;
    limited.include_hidden = false;
    assert_eq!(
        need(&limited, |j| j.filter_max_size_kb = 0),
        Ok(Rights::Read)
    );
    assert_eq!(
        need(&limited, |j| j.include_hidden = true),
        Ok(Rights::Read)
    );
    let mut writes_o = both.clone();
    writes_o.ignore = vec!["*.tmp".into()];
    assert_eq!(
        need(&writes_o, |j| j.ignore.push("*.log".into())),
        Ok(Rights::Write)
    );
    assert_eq!(need(&writes_o, |j| j.ignore.clear()), Ok(Rights::Write));
    assert_eq!(
        need(&writes_o, |j| j.filter_min_age_days = 3),
        Ok(Rights::Write)
    );
    // B→A writes O (the coordinator's folder): every selection change
    // needs `write` there as well.
    assert_eq!(
        need(&setup(Direction::BtoA), |j| j.ignore.push("x".into())),
        Ok(Rights::Write)
    );

    // Confirming a stop (C5): free when the held deletions hit only the
    // counterpart's side, otherwise only with `write`.
    assert!(may_confirm(&to_partner, Side::A, Rights::None));
    assert!(!may_confirm(&both, Side::A, Rights::Read));
    assert!(may_confirm(&both, Side::A, Rights::Write));
    let mut moving = to_partner.clone();
    moving.move_files = true;
    assert!(!may_confirm(&moving, Side::A, Rights::Read));
}

fn ctx(rights: Rights) -> EditContext<'static> {
    EditContext {
        other: Side::A,
        rights,
        coordinator: "Laptop",
        partner: "Handy",
        other_display: "Ordner „Projekt“ auf Laptop",
        base_seq: 7,
    }
}

#[test]
fn partner_task_edit_applies_only_named_keys_and_detects_stale_base() {
    let cur = setup(Direction::AtoB);
    let base = serialize_kv(&cur);
    let change = |key: &str, from: &str, to: &str| KeyChange {
        key: key.into(),
        from: from.into(),
        to: to.into(),
    };

    let edited = apply_edit(
        &cur,
        &[
            change("name", "Projekt", "Neu"),
            change("interval_min", "0", "15"),
        ],
        &ctx(Rights::None),
    )
    .unwrap();
    assert_eq!(edited.name, "Neu");
    assert_eq!(edited.interval_min, 15);
    // Every other key keeps its value, the sides included.
    let mut expected = cur.clone();
    expected.name = "Neu".into();
    expected.interval_min = 15;
    assert_eq!(serialize_kv(&edited), serialize_kv(&expected));

    // A value changed on the coordinator meanwhile.
    let error = apply_edit(&cur, &[change("name", "Alt", "Neu")], &ctx(Rights::None)).unwrap_err();
    assert!(
        error.contains("name wurde inzwischen auf Laptop geändert (Stand 7)"),
        "{error}"
    );
    // A key the coordinator does not know.
    let error = apply_edit(&cur, &[change("zukunft", "", "1")], &ctx(Rights::Write)).unwrap_err();
    assert_eq!(error, "zukunft kennt Laptop nicht");
    // An invalid value names its field.
    let error = apply_edit(
        &cur,
        &[change("retain_days", "30", "viele")],
        &ctx(Rights::Write),
    )
    .unwrap_err();
    assert!(error.contains("retain_days"), "{error}");
    let error = apply_edit(
        &cur,
        &[change("name", "Projekt", "a\nsource=/etc")],
        &ctx(Rights::Write),
    )
    .unwrap_err();
    assert_eq!(error, "name: ungültiger Wert");
    // A missing right names field, device and other side.
    let error = apply_edit(
        &cur,
        &[change("direction", "a2b", "both")],
        &ctx(Rights::Read),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "direction: braucht Schreibrecht von Handy auf Ordner „Projekt“ auf Laptop"
    );
    let error = apply_edit(&cur, &[change("run_after", "", "x")], &ctx(Rights::Write)).unwrap_err();
    assert_eq!(error, "run_after: nur auf Laptop änderbar");
    // All or nothing: one refused key refuses the whole edit.
    assert!(apply_edit(
        &cur,
        &[
            change("name", "Projekt", "Neu"),
            change("source", "/data/Projekt", "/etc")
        ],
        &ctx(Rights::Write)
    )
    .is_err());

    // An older counterpart writes no line for a newer key: no change, so it
    // never resets that field. A key the coordinator did not announce is
    // no change either.
    let older: String = base
        .lines()
        .filter(|line| !line.starts_with("rt_poll_secs="))
        .map(|line| format!("{line}\n"))
        .collect();
    assert!(changes_between(&base, &older).is_empty());
    let newer = format!("{base}zukunft=1\n");
    assert!(changes_between(&base, &newer).is_empty());

    // The counterpart's round trip: its view (own side A), edited, gives
    // exactly the changed key in the coordinator's view.
    let settings = super::display::announced_settings(
        &cur,
        Side::B,
        "/Docs/Projekt",
        "Ordner „Projekt“ auf Laptop",
    )
    .0;
    let mut view = parse_view(&settings, Side::B).unwrap();
    assert_eq!(
        view.direction,
        Direction::BtoA,
        "the counterpart receives: B→A in its view"
    );
    assert_eq!(view.source, "/Docs/Projekt");
    view.retain_days = 90;
    let changes = edit_changes(&settings, Side::B, &view);
    assert_eq!(changes, vec![change("retain_days", "30", "90")]);
    assert_eq!(
        apply_edit(&cur, &changes, &ctx(Rights::None))
            .unwrap()
            .retain_days,
        90
    );
}

#[test]
fn partner_task_edit_repeated_key_ignore() {
    let mut cur = setup(Direction::AtoB);
    cur.ignore = vec!["*.tmp".into(), "build/**".into(), "*.log".into()];
    let base = serialize_kv(&cur);
    let mut edited = cur.clone();
    edited.ignore.retain(|pattern| pattern != "build/**");
    let changes = changes_between(&base, &serialize_kv(&edited));
    assert_eq!(
        changes,
        vec![KeyChange {
            key: "ignore".into(),
            from: "*.tmp\nbuild/**\n*.log".into(),
            to: "*.tmp\n*.log".into()
        }]
    );
    // Removing a pattern lets more files of O through: `read` while O is
    // only read; the coordinator writes exactly the new lines.
    assert!(apply_edit(&cur, &changes, &ctx(Rights::None)).is_err());
    let applied = apply_edit(&cur, &changes, &ctx(Rights::Read)).unwrap();
    assert_eq!(
        applied.ignore,
        vec!["*.tmp".to_string(), "*.log".to_string()]
    );
    let text = serialize_kv(&applied);
    assert_eq!(
        key_values(&text).get("ignore").map(String::as_str),
        Some("*.tmp\n*.log")
    );
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("ignore="))
            .count(),
        2
    );
    // Emptying the list is a change to "" and writes no line.
    edited.ignore.clear();
    let changes = changes_between(&base, &serialize_kv(&edited));
    assert_eq!(changes[0].to, "");
    assert!(apply_edit(&cur, &changes, &ctx(Rights::Read))
        .unwrap()
        .ignore
        .is_empty());
    // Adding a pattern narrows: no right.
    let mut narrowed = cur.clone();
    narrowed.ignore.push("dist/**".into());
    let changes = changes_between(&base, &serialize_kv(&narrowed));
    assert_eq!(
        apply_edit(&cur, &changes, &ctx(Rights::None))
            .unwrap()
            .ignore
            .len(),
        4
    );
}
