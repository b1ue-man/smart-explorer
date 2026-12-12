use super::*;
use crate::bisync::Direction;
use crate::partner::{KeyChange, Rights, RunCauseWire};

fn job() -> SyncJob {
    let mut job = SyncJob::new(
        "Bilder".into(),
        "/pics".into(),
        "share://direct/c/Bilder".into(),
    );
    job.direction = Direction::AtoB;
    job
}

fn ctx() -> EditContext<'static> {
    EditContext {
        other: Side::A,
        rights: Rights::None,
        coordinator: "PC",
        partner: "Handy",
        other_display: "Bilder",
        base_seq: 4,
    }
}

fn edit() -> PartnerAction {
    PartnerAction::Edit {
        base_seq: 4,
        changes: vec![KeyChange {
            key: "name".into(),
            from: "Bilder".into(),
            to: "Fotos".into(),
        }],
    }
}

#[test]
fn partner_task_commands_apply_run_enable_edit_delete() {
    let mut cur = job();
    let ctx = ctx();
    assert!(matches!(
        decide(
            &cur,
            &PartnerAction::Run {
                cause: RunCauseWire::Startup
            },
            &ctx
        ),
        Ok(Effect::Request(RunAction::Run, RunCauseWire::Startup))
    ));
    assert!(matches!(
        decide(&cur, &PartnerAction::Cancel, &ctx),
        Ok(Effect::Request(RunAction::Cancel, _))
    ));
    assert!(
        matches!(decide(&cur,&PartnerAction::SetEnabled {enabled:false},&ctx),
        Ok(Effect::Save(j)) if !j.enabled)
    );
    assert!(matches!(decide(&cur,&edit(),&ctx),Ok(Effect::Save(j)) if j.name == "Fotos"));
    assert!(matches!(
        decide(&cur, &PartnerAction::Delete, &ctx),
        Ok(Effect::Remove)
    ));
    let kind = BlockKind::DeleteLimit {
        deletions: 50,
        limit: 20,
    };
    let confirm = PartnerAction::ConfirmBlock {
        block: serde_json::to_value(&kind).unwrap(),
    };
    assert!(matches!(decide(&cur,&confirm,&ctx),Ok(Effect::Confirm(k)) if k == kind));
    cur.direction = Direction::Both;
    assert!(decide(&cur, &confirm, &ctx).is_err());
    let writable = EditContext {
        rights: Rights::Write,
        ..ctx
    };
    assert!(matches!(decide(&cur,&confirm,&writable),Ok(Effect::Confirm(k)) if k == kind));
}

#[test]
fn partner_task_project_setup_refuses_edit_and_delete() {
    let mut cur = job();
    cur.id = "prj-abc".into();
    cur.project = Some("Beispiel".into());
    let ctx = ctx();
    for action in [edit(), PartnerAction::Delete] {
        assert!(decide(&cur, &action, &ctx)
            .err()
            .unwrap()
            .contains("Projekt Beispiel"));
    }
    assert!(
        matches!(decide(&cur,&PartnerAction::SetEnabled {enabled:false},&ctx),Ok(Effect::Save(j)) if !j.enabled)
    );
    assert!(matches!(
        decide(
            &cur,
            &PartnerAction::Run {
                cause: RunCauseWire::Manual
            },
            &ctx
        ),
        Ok(Effect::Request(RunAction::Run, RunCauseWire::Manual))
    ));
}
