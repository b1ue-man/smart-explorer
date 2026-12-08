//! The other devices of a project in `status` and their connection (plan
//! C1 „Orte der anderen Mitglieder“, B3-14; D „Mitglieder mit
//! Erreichbarkeit bzw. „nicht verbunden: <Grund>““). Only local facts
//! decide, without a query over Share (N7-03 Nr. 2):
//!
//! - how this device reaches the device: the location in its project record
//!   (`share://direct/<contact>/…` through an accepted direct contact with
//!   exactly that device), else this device's own accepted direct contact
//!   with it; the same reasons as the view (`view::device_sources`);
//! - the share check of this device's own folder (C8) for the pair it
//!   serves: on a member the hub's access to this folder, on the hub the
//!   export the members read the shared files through. A gap there stops
//!   the pair, so the device shows as „nicht verbunden: <Lücke>“.
//!
//! Whether this device sees the other device's export is only known by
//! asking that device; the view and the hub's tick do that.
use super::service::DeviceStatus;
use super::share_check::ShareCheck;
use super::share_keys::ContactKey;
use super::view::NO_CONTACT;
use crate::project::core::locator::is_project_locator;
use crate::project::core::types::ProjectRecord;
use crate::project::core::work::WorkFile;

/// The connection of a device this device reaches.
pub const CONNECTED: &str = "verbunden";
/// Start of a Direct Share location: `share://direct/<contact>/…`.
const DIRECT: &str = "share://direct/";

/// Every device of `record` except `own_id`, the hub first. `shares` is
/// the share check of this device's folder, `None` when it could not be
/// made.
pub fn devices(
    record: &ProjectRecord,
    own_id: &str,
    contacts: &[ContactKey],
    work: &WorkFile,
    shares: Option<&ShareCheck>,
) -> Vec<DeviceStatus> {
    let Some(shared) = &record.shared else {
        return Vec::new();
    };
    let mut ids: Vec<(String, String, bool)> =
        vec![(shared.hub_device_id.clone(), shared.hub_label.clone(), true)];
    ids.extend(
        shared
            .members
            .iter()
            .map(|member| (member.device_id.clone(), member.label.clone(), false)),
    );
    ids.into_iter()
        .filter(|(id, _, _)| id != own_id)
        .map(|(device_id, label, hub)| DeviceStatus {
            connection: connection(record, &device_id, contacts, shares),
            seen: work
                .members
                .iter()
                .find(|seen| seen.device_id == device_id)
                .cloned(),
            answer: work
                .replies
                .get(&device_id)
                .and_then(|reply| reply.answer.clone()),
            device_id,
            label,
            hub,
        })
        .collect()
}

/// `verbunden` or „nicht verbunden: <Grund>“ for the device `device_id`
/// (not this device).
pub fn connection(
    record: &ProjectRecord,
    device_id: &str,
    contacts: &[ContactKey],
    shares: Option<&ShareCheck>,
) -> String {
    if let Err(reason) = reach(record, device_id, contacts) {
        return reason;
    }
    // On the hub every member reads the hub's folder; on a member only the
    // hub works with this device's folder.
    let served = record.is_hub() || device_id == record.hub_device_id;
    match shares {
        Some(check) if served && !check.missing.is_empty() => {
            format!("nicht verbunden: {}", check.missing.join(" "))
        }
        _ => CONNECTED.to_owned(),
    }
}

/// How this device reaches `device_id`; `Err` is the text for `status`.
fn reach(record: &ProjectRecord, device_id: &str, contacts: &[ContactKey]) -> Result<(), String> {
    if let Some(member) = record.members.iter().find(|m| m.device_id == device_id) {
        return location_reach(&member.location, device_id, contacts);
    }
    if device_id == record.hub_device_id {
        return Err("nicht verbunden: dieses Gerät kennt keinen Ort des Hauptgeräts".into());
    }
    if contacts
        .iter()
        .any(|contact| contact.device_id == device_id)
    {
        Ok(())
    } else {
        Err(NO_CONTACT.into())
    }
}

/// A stored location of `device_id`: a Direct location needs an accepted
/// direct contact with exactly that device; other locations (local
/// folders) stand as stored.
fn location_reach(location: &str, device_id: &str, contacts: &[ContactKey]) -> Result<(), String> {
    if is_project_locator(location) {
        return Err("nicht verbunden: der Ort ist selbst eine Projektsicht".into());
    }
    let Some(rest) = location.strip_prefix(DIRECT) else {
        return Ok(());
    };
    let contact_id = rest.split('/').next().unwrap_or_default();
    match contacts
        .iter()
        .find(|contact| contact.contact_id == contact_id)
    {
        None => Err(NO_CONTACT.into()),
        Some(contact) if contact.device_id != device_id => Err(format!(
            "nicht verbunden: der gespeicherte Ort führt über den Kontakt „{}“ eines anderen Geräts",
            contact.display_name
        )),
        Some(_) => Ok(()),
    }
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;
