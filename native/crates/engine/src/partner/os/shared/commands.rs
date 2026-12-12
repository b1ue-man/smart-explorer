//! Both the editor and the coordinator consult the same field policy.
//! Never apply a command to a job just because a peer knows its id.
use super::rights::{peer, related, rights, Peer};
use crate::partner::{
    apply_edit, counterpart_sides, display_other, enqueue_at, locator, may_confirm, parse_view,
    run_requests, DisplayNames, EditContext, PartnerAction, PartnerCommand, PartnerRecord,
    PartnerStore, RunAction, RunRequest, ShareSide, Side, STALE_AFTER_MS,
};
use crate::project::now_ms;
use crate::share::ShareProfiles;
use crate::syncjobs::{self, BlockKind, SyncJob};

fn has_relation(record: &PartnerRecord) -> Result<bool, String> {
    Ok(related(
        &ShareProfiles::load_checked(None)?,
        &record.coordinator.device_id,
        &record.announced.relation,
    ))
}

pub fn can_forget(record: &PartnerRecord) -> bool {
    now_ms().saturating_sub(record.received_ms) >= STALE_AFTER_MS
        || matches!(has_relation(record), Ok(false))
}

pub fn forget_local(record: &PartnerRecord) -> Result<(), String> {
    PartnerStore::open_default().forget(
        &record.coordinator.device_id,
        &record.job_id,
        now_ms(),
        has_relation(record).unwrap_or(true),
    )
}

fn project_rule(project: Option<&str>, id: &str, action: &PartnerAction) -> Result<(), String> {
    if matches!(action, PartnerAction::Edit { .. } | PartnerAction::Delete)
        && (project.is_some() || id.starts_with("prj-"))
    {
        return Err(format!(
            "Setup gehört zu Projekt {} – am Hauptgerät über se project ändern",
            project.unwrap_or(id)
        ));
    }
    Ok(())
}

pub fn send_action(
    record: &PartnerRecord,
    action: PartnerAction,
) -> Result<PartnerCommand, String> {
    let store = PartnerStore::open_default();
    let id = &record.coordinator.device_id;
    let cur = store
        .get(id, &record.job_id)?
        .ok_or("Dieses Gegenstück gibt es nicht mehr")?;
    let a = &cur.announced;
    if cur.epoch != record.epoch
        || a.own_side != record.announced.own_side
        || a.relation != record.announced.relation
        || a.own_place != record.announced.own_place
        || a.other.device_id != record.announced.other.device_id
    {
        return Err("Gegenstück inzwischen geändert – bitte neu öffnen".into());
    }
    project_rule(a.project.as_deref(), &cur.job_id, &action)?;
    match &action {
        PartnerAction::ConfirmBlock { block } => {
            if Some(block) != a.status.blocked.as_ref() {
                return Err("Die Sperre hat sich inzwischen geändert".into());
            }
            let view = parse_view(&a.settings, a.own_side)?;
            if !may_confirm(&view, Side::B, a.rights) {
                return Err(format!(
                    "Sicherheitsstopp nur auf {} bestätigbar",
                    cur.coordinator.label
                ));
            }
        }
        PartnerAction::Run { .. } => {
            if let Some(reason) = super::link_store::record_hold(&cur) {
                return Err(reason);
            }
        }
        PartnerAction::Edit { base_seq, changes } => {
            if *base_seq > cur.seq || changes.is_empty() {
                return Err("Kein gültiger Änderungsstand".into());
            }
        }
        PartnerAction::Unknown => return Err("Befehl nicht unterstützt".into()),
        _ => {}
    }
    let seq = match &action {
        PartnerAction::Edit { base_seq, .. } => (*base_seq).min(record.seq),
        _ => record.seq,
    };
    enqueue_at(
        &store,
        id,
        &cur.job_id,
        action,
        now_ms(),
        Some((&record.epoch, seq)),
    )
}

pub(super) enum Effect {
    Save(SyncJob),
    Remove,
    Request(RunAction, crate::partner::RunCauseWire),
    Confirm(BlockKind),
}

fn decide(cur: &SyncJob, action: &PartnerAction, ctx: &EditContext<'_>) -> Result<Effect, String> {
    use crate::partner::RunCauseWire;
    project_rule(cur.project.as_deref(), &cur.id, action)?;
    Ok(match action {
        PartnerAction::Run { cause } => Effect::Request(RunAction::Run, *cause),
        PartnerAction::Cancel => Effect::Request(RunAction::Cancel, RunCauseWire::Manual),
        PartnerAction::Edit { changes, .. } => {
            if changes.is_empty() || changes.len() > 64 {
                return Err("Keine oder zu viele Änderungen".into());
            }
            // Check before looking up values: a guessed command, path or secret
            // must not be testable through the stale-value response.
            for change in changes {
                if matches!(
                    change.key.as_str(),
                    "id" | "source"
                        | "target"
                        | "source_json"
                        | "target_json"
                        | "run_before"
                        | "run_after"
                        | "run_cleanup"
                        | "kind"
                        | "project"
                        | "vault_site_a"
                        | "vault_site_b"
                ) {
                    return Err(format!(
                        "{}: nur auf {} änderbar",
                        change.key, ctx.coordinator
                    ));
                }
            }
            Effect::Save(apply_edit(cur, changes, ctx)?)
        }
        PartnerAction::SetEnabled { enabled } => {
            let mut next = cur.clone();
            next.enabled = *enabled;
            Effect::Save(next)
        }
        PartnerAction::Delete => Effect::Remove,
        PartnerAction::ConfirmBlock { block } => {
            if !may_confirm(cur, ctx.other, ctx.rights) {
                return Err(format!(
                    "Sicherheitsstopp nur auf {} bestätigbar",
                    ctx.coordinator
                ));
            }
            let kind = serde_json::from_value::<BlockKind>(block.clone())
                .map_err(|_| "Unbekannter Sicherheitsstopp")?;
            if serde_json::to_value(&kind).ok().as_ref() != Some(block) {
                return Err("Sicherheitsstopp nicht unterstützt".into());
            }
            Effect::Confirm(kind)
        }
        PartnerAction::Unknown => return Err("Befehl nicht unterstützt".into()),
    })
}

pub(super) fn names<'a>(
    coordinator: &'a str,
    lookup: &'a dyn Fn(&crate::share::PeerOpenTarget) -> Option<String>,
) -> DisplayNames<'a> {
    DisplayNames {
        coordinator,
        share_device: lookup,
        vault: &|_| None,
    }
}

/// None means the worker will send the final result through the request inbox.
pub(super) fn apply(
    coordinator: &str,
    expected: &Peer,
    side: &ShareSide,
    job_id: &str,
    endpoints: &str,
    command: &PartnerCommand,
) -> Result<Option<String>, String> {
    let report = syncjobs::load_report().map_err(|_| "Setup nicht lesbar")?;
    let cur = report
        .jobs
        .into_iter()
        .find(|job| job.id == job_id)
        .ok_or("Setup nicht mehr vorhanden")?;
    let profiles = ShareProfiles::load_checked(None).map_err(|_| "Freigabe nicht prüfbar")?;
    let current = peer(&profiles, &side.target).ok_or("Beziehung nicht mehr aktiv")?;
    if current.device.device_id != expected.device.device_id
        || current.key != expected.key
        || current.relation != expected.relation
        || super::link_store::endpoints(&cur) != endpoints
        || !counterpart_sides(&cur).contains(side)
    {
        return Err("Dieses Gerät gehört nicht mehr zu diesem Setup".into());
    }
    let other = side.side.other();
    let place = locator(&cur, other);
    let lookup = |target: &_| peer(&profiles, target).map(|p| p.device.label);
    let ctx = EditContext {
        coordinator,
        partner: &current.device.label,
        other,
        rights: rights(&profiles, &current, place),
        other_display: &display_other(place, &names(coordinator, &lookup)),
        base_seq: match &command.action {
            PartnerAction::Edit { base_seq, .. } => *base_seq,
            _ => 0,
        },
    };
    let effect = decide(&cur, &command.action, &ctx)?;
    // Apply the same active-run restriction as local CLI edits/removals.
    // Pausing and cancelling must remain possible during an active run.
    if matches!(command.action, PartnerAction::Edit { .. } | PartnerAction::Delete)
        && syncjobs::load_job_state(&cur.id)
            .map_err(|_| "Laufstatus nicht lesbar")?
            .running_now(now_ms() / 1000)
            .is_some()
    {
        return Err("Setup läuft gerade – zuerst abwarten oder abbrechen".into());
    }
    let message = match effect {
        Effect::Save(next) => {
            syncjobs::save_counterpart_setup(&cur, &next)
                .map_err(|_| "Setup inzwischen geändert oder nicht speicherbar")?;
            "Setup gespeichert"
        }
        Effect::Remove => {
            syncjobs::remove_counterpart_setup(&cur)
                .map_err(|_| "Setup geändert oder nicht entfernbar")?;
            "Setup entfernt"
        }
        Effect::Request(action, cause) => {
            run_requests::write(
                &run_requests::default_dir(),
                &RunRequest {
                    binding: super::rights::binding(&cur, &current),
                    job_id: cur.id,
                    action,
                    cause,
                    from: current.device.device_id,
                    request_id: command.request_id.clone(),
                    at_ms: now_ms(),
                },
            )
            .map_err(|_| "Laufanforderung nicht gespeichert")?;
            return Ok(None);
        }
        Effect::Confirm(kind) => {
            syncjobs::confirm_block(&cur.id, &kind)
                .map_err(|_| "Sperre geändert oder nicht bestätigbar")?;
            "Sicherheitsstopp bestätigt"
        }
    };
    Ok(Some(message.into()))
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
