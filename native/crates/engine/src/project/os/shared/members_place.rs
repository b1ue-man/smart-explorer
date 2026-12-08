//! Where the folder of another device lies and how its `member.json` is
//! found and checked (plan C1 „Nur Direktkontakte“, B2-12; split from
//! `members_join.rs`).
use super::*;

pub(super) fn no_direct_contact(contact: &str) -> String {
    format!(
        "`{contact}` ist kein angenommener Direktkontakt dieses Geräts. {DIRECT_ONLY} – das Gerät als Direktkontakt verbinden, annehmen und dessen Kontaktkennung angeben."
    )
}

/// Where a folder of another device lies (C1): an export of a direct
/// contact, or a local absolute path (tests, folders this device reaches
/// directly).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    Share { export: String, path: String },
    Local,
}

/// Checks `location` as the folder of the device behind `contact_id`.
pub(super) fn spot(location: &str, contact_id: &str) -> Result<Spot, String> {
    let expected = format!("`{DIRECT_PREFIX}{contact_id}/<freigabe>/<pfad>`");
    if let Some(rest) = location.strip_prefix(DIRECT_PREFIX) {
        let mut parts = rest.splitn(3, '/');
        let contact = parts.next().unwrap_or_default();
        let export = parts.next().unwrap_or_default();
        let path = parts.next().unwrap_or_default().trim_matches('/');
        if contact != contact_id {
            return Err(format!(
                "Der Ort {location} führt über Kontakt `{contact}`, nicht über `{contact_id}` – {expected} angeben."
            ));
        }
        if export.is_empty() {
            return Err(format!(
                "Der Ort {location} nennt keine Freigabe – {expected} angeben."
            ));
        }
        return Ok(Spot::Share {
            export: export.to_owned(),
            path: path.to_owned(),
        });
    }
    if location.starts_with("share://") {
        return Err(format!(
            "Der Ort {location} ist kein Ort eines Direktkontakts. {DIRECT_ONLY} – {expected} angeben."
        ));
    }
    if !location.contains("://") && Path::new(location).is_absolute() {
        return Ok(Spot::Local);
    }
    Err(format!(
        "Der Ort {location} ist kein Share-Ort eines Direktkontakts – {expected} angeben."
    ))
}

/// Reads and checks the member's `member.json` at `location`: project,
/// sender = the contact's device, signature with the contact's key.
/// Returns its label and sequence number.
pub(super) fn read_member_file(
    env: &Env,
    record: &ProjectRecord,
    contact: &ContactKey,
    location: &str,
) -> Result<(String, i64), String> {
    let place = shared_files::member_path(location);
    let (backend, root) = open_location(location).map_err(|error| {
        format!("Ort {location} nicht erreichbar: {error} – Verbindung und Freigabe prüfen.")
    })?;
    let file = shared_files::read_signed_within(backend, &shared_files::member_path(&root), READ_LIMIT)
        .map_err(|error| format!("{place} nicht lesbar: {error} – Verbindung prüfen und erneut aufrufen."))?
        .ok_or_else(|| format!("{place} fehlt – auf dem Mitglied zuerst `project join` aufrufen, dann `add_member` wiederholen."))?;
    if file.sender != contact.device_id {
        return Err(format!(
            "{place} stammt von Gerät {}, Kontakt `{}` ist Gerät {} – abgelehnt; den Projektordner dieses Kontakts angeben.",
            file.sender, contact.contact_id, contact.device_id
        ));
    }
    let checked = shared_files::check::<MemberFile>(
        &*env.keys,
        Some(file),
        &record.id,
        FileKind::Member,
        &contact.device_id,
        &WorkFile::default(),
    );
    match checked {
        Checked::New { seq, value } | Checked::Unchanged { seq, value } => {
            let label = if value.label.trim().is_empty() {
                contact.display_name.clone()
            } else {
                value.label
            };
            Ok((label, seq))
        }
        Checked::Refused(reason) => Err(format!(
            "ungültige Projektdatei {place}: {reason} – abgelehnt."
        )),
        Checked::Missing => Err(format!(
            "{place} fehlt – auf dem Mitglied zuerst `project join` aufrufen."
        )),
    }
}

/// Looks for the project's `member.json` in the export roots of `contact`
/// and one level below them (C1); exactly one find is the member's folder.
pub(super) fn find_member_folder(
    record: &ProjectRecord,
    contact: &ContactKey,
) -> Result<String, String> {
    let base = format!("{DIRECT_PREFIX}{}", contact.contact_id);
    let not_readable = |error: String| {
        format!(
            "Freigaben von Kontakt `{}` nicht lesbar: {error} – Ort des Projektordners angeben.",
            contact.contact_id
        )
    };
    let (backend, root) = open_location(&base).map_err(not_readable)?;
    let exports = backend
        .list_dir(&root)
        .map_err(|error| not_readable(error.to_string()))?;
    let mut found = Vec::new();
    for export in exports
        .iter()
        .filter(|entry| entry.is_dir)
        .take(SEARCH_LIMIT)
    {
        let export_root = shared_files::join(&root, &export.name);
        let export_location = format!("{base}/{}", export.name);
        probe(
            &*backend,
            &export_root,
            &export_location,
            &record.id,
            &mut found,
        );
        let Ok(children) = backend.list_dir(&export_root) else {
            continue;
        };
        for child in children
            .iter()
            .filter(|entry| entry.is_dir && entry.name != PROJECT_DIR)
            .take(SEARCH_LIMIT)
        {
            let folder = shared_files::join(&export_root, &child.name);
            let location = format!("{export_location}/{}", child.name);
            probe(&*backend, &folder, &location, &record.id, &mut found);
        }
    }
    match found.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(format!(
            "Keine `member.json` von Projekt {} in den Freigaben von Kontakt `{}` (Freigabewurzeln und eine Ebene darunter) – Ort des Projektordners angeben.",
            record.name, contact.contact_id
        )),
        many => Err(format!(
            "Mehr als eine `member.json` von Projekt {}: {} – Ort des Projektordners angeben.",
            record.name,
            many.join(", ")
        )),
    }
}

/// Adds `location` when `folder` holds a `member.json` of `project_id`.
fn probe(
    backend: &dyn Backend,
    folder: &str,
    location: &str,
    project_id: &str,
    found: &mut Vec<String>,
) {
    if let Ok(Some(file)) = shared_files::read_signed(backend, &shared_files::member_path(folder)) {
        if file.project_id == project_id {
            found.push(location.to_owned());
        }
    }
}
