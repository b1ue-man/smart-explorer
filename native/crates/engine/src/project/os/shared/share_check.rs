//! Share checks of Project Sync (plan C8): what the Share exports of a
//! project folder lack for the project, and which devices or rooms besides
//! the expected ones can read or write it. Exports and rights are only
//! read; nothing here creates or changes an export or a right.
//!
//! Effective rights follow the Share host (`SessionAuthorization`): a
//! Direct device writes where its grant is accepted, has „Darf schreiben“
//! (`DirectGrant.write`) and sees a read-write export through its folder
//! selection (`ShareExportConfig::visible_to`); the members of a room write
//! where the room allows writing (`members_may_write`) and exports
//! read-write.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;

use super::store::{relative_below, resolve_existing};
use crate::project::os::platform;
use crate::share::{DirectGrant, DirectGrantState, RoomProfile, ShareProfiles, SharedRoot};

/// C8 (B2-04): what further writers can do in a member's project folder.
const MEMBER_WRITERS: &str = "können Dateien im Projektordner, auch in `.git/hooks`, \
    ändern; Projektanfragen können sie nicht fälschen, diese sind signiert";
/// C8 (B3-08): what further writers can do in the hub's project folder.
const HUB_WRITERS: &str = "können Dateien im Projektordner, auch in `.git/hooks`, \
    ändern; Projektdateien können sie nicht fälschen, diese sind signiert";
/// Next step after a writer warning.
const WRITERS_NEXT: &str = "Wer nicht schreiben soll: im Share-Fenster „Darf schreiben“ \
    des Geräts oder des Raums ausschalten oder die Freigabe in der Ordnerauswahl des \
    Geräts abwählen.";
/// C8 (B2-11): what further readers of the hub's project folder see.
const READERS: &str = "sehen den ganzen Projektordner einschließlich `.env`, `.git` und \
    der Ziele und Konfliktlisten unter `.se-project/state/hub/`; Sichtbarkeit über die \
    Ordnerauswahl je Gerät einschränken";
/// The hub has no grant on this device.
const HUB_UNKNOWN: &str = "hat keinen Zugang zu diesem Gerät: im Share-Fenster beim \
    Kontakt des Hauptgeräts „Auch meine Freigaben für dieses Gerät öffnen“ einschalten \
    und seine Rechte mit Schreiben bestätigen";
const HUB_BLOCKED: &str = "ist gesperrt: im Share-Fenster „Wieder erlauben“ wählen";
const HUB_RECONFIRM: &str = "wartet auf neue Bestätigung: im Share-Fenster „Bestätigen“ wählen";
/// A member has no grant on the hub.
const MEMBER_UNKNOWN: &str = "hat keinen Zugang zu diesem Gerät: im Share-Fenster beim \
    Kontakt des Mitglieds „Auch meine Freigaben für dieses Gerät öffnen“ einschalten; \
    Lesen genügt";
/// What a member without access to the hub's export cannot do.
const MEMBER_EFFECT: &str = "Bis dahin liest das Mitglied weder die Projektdateien \
    dieses Geräts noch seine Antworten auf Abgaben und Lösungen.";

/// What `join`, `add_member` and `status` report about the Share exports
/// of a project folder (C8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ShareCheck {
    /// What is missing, each text with the next step (empty = complete).
    pub missing: Vec<String>,
    /// Devices besides the expected one that can write into the folder.
    pub other_writers: Vec<String>,
    /// Hub: devices that see the folder and are not members.
    pub other_readers: Vec<String>,
    /// Warnings to show, each with its consequence.
    pub warnings: Vec<String>,
}

/// Member X: a direct export containing `folder` with `ReadWrite` and the
/// write right for the hub; other writers.
pub fn check_member(folder: &str, hub_device_id: &str) -> Result<ShareCheck, String> {
    let profiles = ShareProfiles::load_checked(None)?;
    Ok(check_member_in(&profiles, folder, hub_device_id))
}

/// What the member's tick last found per project ID in this process.
static TICK_SEEN: Mutex<BTreeMap<String, Vec<String>>> = Mutex::new(BTreeMap::new());

/// C9: the member's tick repeats [`check_member`] in its 60 s step. The
/// result becomes a note for the service log only when it differs from the
/// last pass of this process (one line per change, not per pass).
pub fn tick_note(
    project_id: &str,
    project_name: &str,
    check: Result<ShareCheck, String>,
) -> Option<String> {
    let mut seen = TICK_SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    changed_note(&mut seen, project_id, project_name, check)
}

/// [`tick_note`] against the results `seen` of earlier passes: the gaps
/// and warnings of `check` when they changed; „wieder vollständig“ when
/// they went; nothing for a first pass without findings.
pub fn changed_note(
    seen: &mut BTreeMap<String, Vec<String>>,
    project_id: &str,
    project_name: &str,
    check: Result<ShareCheck, String>,
) -> Option<String> {
    let lines: Vec<String> = match check {
        Ok(check) => check.missing.into_iter().chain(check.warnings).collect(),
        Err(error) => vec![format!("Freigaben nicht prüfbar: {error}")],
    };
    let before = seen.insert(project_id.to_owned(), lines.clone());
    if before.as_ref() == Some(&lines) {
        return None;
    }
    if lines.is_empty() {
        if before.is_none() {
            return None;
        }
        return Some(format!(
            "Projekt {project_name}: Freigaben wieder vollständig."
        ));
    }
    Some(format!(
        "Projekt {project_name}: Freigaben – {}",
        lines.join(" ")
    ))
}

/// Hub: a direct export containing `folder`; readers that are not members;
/// other writers.
pub fn check_hub(folder: &str, member_device_ids: &[String]) -> Result<ShareCheck, String> {
    let profiles = ShareProfiles::load_checked(None)?;
    Ok(check_hub_in(&profiles, folder, member_device_ids))
}

/// Member X (C8): a Direct export containing `folder` with `ReadWrite` that
/// the hub `hub_device_id` (`DirectContact.remote_device_id`) may use with
/// an accepted grant, sight of the export and „Darf schreiben“; every other
/// device or room that can write into the folder, with a warning.
pub fn check_member_in(profiles: &ShareProfiles, folder: &str, hub_device_id: &str) -> ShareCheck {
    let place = ProjectFolder::new(folder);
    let roots = &profiles.default_direct_exports.roots;
    let containing = place.containing(roots);
    let writable: Vec<&SharedRoot> = containing
        .iter()
        .copied()
        .filter(|root| root.access.allows_write())
        .collect();
    let mut check = ShareCheck::default();
    if containing.is_empty() {
        check.missing.push(format!(
            "Keine Direkt-Freigabe enthält den Projektordner {folder}: Freigabe mit Lesen und \
             Schreiben für den Projektordner anlegen (Share-Fenster)."
        ));
    } else if writable.is_empty() {
        check.missing.push(format!(
            "Direkt-Freigaben mit dem Projektordner nur zum Lesen: {}. Den Zugriff einer davon \
             im Share-Fenster auf Lesen und Schreiben stellen oder eine Freigabe mit Lesen und \
             Schreiben für den Projektordner anlegen.",
            labels(&containing)
        ));
    } else {
        check.missing = hub_gaps(profiles, hub_device_id, &writable);
    }
    check.other_writers = writers(profiles, &place, Some(hub_device_id));
    if !check.other_writers.is_empty() {
        check.warnings.push(format!(
            "Weitere Schreiber im Projektordner: {}. Sie {MEMBER_WRITERS}. {WRITERS_NEXT}",
            check.other_writers.join(", ")
        ));
    }
    check
}

/// Hub (C8): a Direct export containing `folder` (`ReadOnly` suffices);
/// what each member (`member_device_ids`) lacks to read it, with a warning
/// each (Tor 2 R1-N-06, A-22); every device or room that sees the folder
/// and is not a member; every device or room that can write into it (no
/// writer is expected); each group with a warning.
pub fn check_hub_in(
    profiles: &ShareProfiles,
    folder: &str,
    member_device_ids: &[String],
) -> ShareCheck {
    let place = ProjectFolder::new(folder);
    let roots = &profiles.default_direct_exports.roots;
    let mut check = ShareCheck::default();
    let containing = place.containing(roots);
    if containing.is_empty() {
        check.missing.push(format!(
            "Keine Direkt-Freigabe enthält den Projektordner {folder}: Freigabe für den \
             Projektordner anlegen, Lesen genügt (Share-Fenster)."
        ));
    } else {
        for member in member_device_ids {
            check
                .warnings
                .extend(member_gaps(profiles, member, &containing));
        }
    }
    check.other_readers = readers(profiles, &place, member_device_ids);
    if !check.other_readers.is_empty() {
        check.warnings.push(format!(
            "Weitere Leser des Projektordners: {}. Sie {READERS}.",
            check.other_readers.join(", ")
        ));
    }
    check.other_writers = writers(profiles, &place, None);
    if !check.other_writers.is_empty() {
        check.warnings.push(format!(
            "Schreiber im Projektordner des Hauptgeräts: {}. Sie {HUB_WRITERS}. {WRITERS_NEXT}",
            check.other_writers.join(", ")
        ));
    }
    check
}

/// The Direct export that contains `folder` and the folder's path in it
/// (`/`-separated, empty for the export root itself): a read-write export
/// before a read-only one, then the innermost. `None` when no Direct export
/// contains the folder.
pub fn export_of(profiles: &ShareProfiles, folder: &str) -> Option<(String, String)> {
    let place = ProjectFolder::new(folder);
    profiles
        .default_direct_exports
        .roots
        .iter()
        .filter_map(|root| place.below(root).map(|inner| (root, inner)))
        .min_by_key(|(root, inner)| (!root.access.allows_write(), depth(inner)))
        .map(|(root, inner)| (root.label.clone(), inner))
}

/// What the hub lacks to write through one of the read-write exports
/// `writable` that contain the folder: an accepted grant, sight of such an
/// export and „Darf schreiben“; each text with the next step.
fn hub_gaps(profiles: &ShareProfiles, hub: &str, writable: &[&SharedRoot]) -> Vec<String> {
    let Some(grant) = grant_of(profiles, hub) else {
        return vec![format!("Das Hauptgerät {hub} {HUB_UNKNOWN}.")];
    };
    let name = device_label(profiles, grant);
    let mut gaps = Vec::new();
    let state = match grant.state {
        DirectGrantState::Accepted => None,
        DirectGrantState::Ignored => Some(HUB_BLOCKED),
        DirectGrantState::Reconfirm => Some(HUB_RECONFIRM),
    };
    if let Some(state) = state {
        gaps.push(format!("Das Hauptgerät {name} {state}."));
    }
    if !sees_any(profiles, grant, writable) {
        gaps.push(format!(
            "Das Hauptgerät {name} sieht die Freigabe {} nicht: sie in seiner Ordnerauswahl im \
             Share-Fenster auswählen.",
            labels(writable)
        ));
    }
    if !grant.write {
        gaps.push(format!(
            "Das Hauptgerät {name} darf nicht schreiben: im Share-Fenster „Darf schreiben“ \
             einschalten oder `se share grants write {hub} --write` ausführen."
        ));
    }
    gaps
}

/// What the member `member` lacks on the hub to read through one of the
/// exports `containing` that contain the project folder: an accepted grant
/// and sight of such an export; each text with the next step and the
/// consequence.
fn member_gaps(profiles: &ShareProfiles, member: &str, containing: &[&SharedRoot]) -> Vec<String> {
    let Some(grant) = grant_of(profiles, member) else {
        return vec![format!(
            "Mitglied {member} {MEMBER_UNKNOWN}. {MEMBER_EFFECT}"
        )];
    };
    let name = device_label(profiles, grant);
    let mut gaps = Vec::new();
    let state = match grant.state {
        DirectGrantState::Accepted => None,
        DirectGrantState::Ignored => Some(HUB_BLOCKED),
        DirectGrantState::Reconfirm => Some(HUB_RECONFIRM),
    };
    if let Some(state) = state {
        gaps.push(format!("Mitglied {name} {state}. {MEMBER_EFFECT}"));
    }
    if !sees_any(profiles, grant, containing) {
        gaps.push(format!(
            "Mitglied {name} sieht die Freigabe {} nicht: sie in seiner Ordnerauswahl im \
             Share-Fenster auswählen. {MEMBER_EFFECT}",
            labels(containing)
        ));
    }
    gaps
}

/// The grant of the Direct device `device`: an accepted one first, else the
/// first stored one.
fn grant_of<'a>(profiles: &'a ShareProfiles, device: &str) -> Option<&'a DirectGrant> {
    let grants = || {
        profiles
            .direct_grants
            .iter()
            .filter(move |grant| grant.device_id == device)
    };
    grants()
        .find(|grant| grant.state == DirectGrantState::Accepted)
        .or_else(|| grants().next())
}

/// Devices and rooms besides `hub` (the one expected writer on a member;
/// `None` on the hub) that can write into the folder through an export
/// that contains it or lies inside it.
fn writers(profiles: &ShareProfiles, place: &ProjectFolder, hub: Option<&str>) -> Vec<String> {
    let writable = writable_in(&profiles.default_direct_exports.roots, place);
    let mut found = Vec::new();
    for grant in accepted(profiles) {
        let expected = hub == Some(grant.device_id.as_str());
        if grant.write && !expected && sees_any(profiles, grant, &writable) {
            add(&mut found, device_label(profiles, grant));
        }
    }
    for room in &profiles.rooms {
        let reaches = !writable_in(&room.exports.roots, place).is_empty();
        if room.policy.members_may_write && reaches {
            add(&mut found, room_label(room));
        }
    }
    found
}

/// Devices and rooms that see an export containing the folder and are not
/// members.
fn readers(profiles: &ShareProfiles, place: &ProjectFolder, members: &[String]) -> Vec<String> {
    let containing = place.containing(&profiles.default_direct_exports.roots);
    let mut found = Vec::new();
    for grant in accepted(profiles) {
        if !members.contains(&grant.device_id) && sees_any(profiles, grant, &containing) {
            add(&mut found, device_label(profiles, grant));
        }
    }
    for room in &profiles.rooms {
        if !place.containing(&room.exports.roots).is_empty() {
            add(&mut found, room_label(room));
        }
    }
    found
}

/// The read-write exports among `roots` whose writes reach the folder.
fn writable_in<'a>(roots: &'a [SharedRoot], place: &ProjectFolder) -> Vec<&'a SharedRoot> {
    roots
        .iter()
        .filter(|root| root.access.allows_write() && place.touched_by(root))
        .collect()
}

/// The Direct grants that open sessions now; blocked and suspended grants
/// do not (`DirectGrant::authorizes_session`).
fn accepted(profiles: &ShareProfiles) -> impl Iterator<Item = &DirectGrant> {
    profiles
        .direct_grants
        .iter()
        .filter(|grant| grant.state == DirectGrantState::Accepted)
}

/// Whether the Direct device of `grant` sees one of `roots` through its
/// folder selection (`ShareExportConfig::visible_to`).
fn sees_any(profiles: &ShareProfiles, grant: &DirectGrant, roots: &[&SharedRoot]) -> bool {
    let exports = &profiles.default_direct_exports;
    let visible = exports.visible_to(&grant.device_id, &grant.public_key);
    roots.iter().any(|root| visible.roots.contains(*root))
}

/// A Direct device: the saved contact's name, else the name the device
/// reported, with its device id.
fn device_label(profiles: &ShareProfiles, grant: &DirectGrant) -> String {
    let id = grant.device_id.as_str();
    let contact = profiles
        .direct_contacts
        .iter()
        .find(|contact| contact.remote_device_id.as_deref() == Some(id));
    let name = contact
        .map(|contact| contact.display_name.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| grant.device_name.trim());
    if name.is_empty() || name == id {
        id.to_owned()
    } else {
        format!("{name} ({id})")
    }
}

/// A room, which stands for all its members.
fn room_label(room: &RoomProfile) -> String {
    let name = if room.name.trim().is_empty() {
        room.room_id.as_str()
    } else {
        room.name.trim()
    };
    format!("Raum „{name}“ (alle Raummitglieder)")
}

/// `„label“ (path)` of each export, comma-separated.
fn labels(roots: &[&SharedRoot]) -> String {
    let named: Vec<String> = roots
        .iter()
        .map(|root| format!("„{}“ ({})", root.label, root.path))
        .collect();
    named.join(", ")
}

fn add(list: &mut Vec<String>, entry: String) {
    if !list.contains(&entry) {
        list.push(entry);
    }
}

fn depth(inner: &str) -> usize {
    inner.split('/').filter(|part| !part.is_empty()).count()
}

/// The project folder as the platform compares paths: links and `..`
/// resolved (`resolve_existing`), names compared without letter case where
/// the platform ignores it (`platform::fold_case`).
struct ProjectFolder {
    resolved: PathBuf,
}

impl ProjectFolder {
    fn new(folder: &str) -> Self {
        Self {
            resolved: resolve_existing(Path::new(folder)),
        }
    }

    /// The folder's path below the export `root` (empty for the root
    /// itself); `None` when the root does not contain the folder.
    fn below(&self, root: &SharedRoot) -> Option<String> {
        within(&resolve_existing(Path::new(&root.path)), &self.resolved)
    }

    /// The exports among `roots` that contain the folder.
    fn containing<'a>(&self, roots: &'a [SharedRoot]) -> Vec<&'a SharedRoot> {
        roots
            .iter()
            .filter(|root| self.below(root).is_some())
            .collect()
    }

    /// Whether a write in `root` can change files of the folder: the root
    /// contains the folder or lies inside it (for example `.git/hooks`).
    fn touched_by(&self, root: &SharedRoot) -> bool {
        let root = resolve_existing(Path::new(&root.path));
        within(&root, &self.resolved).is_some() || within(&self.resolved, &root).is_some()
    }
}

/// `path` relative to `root` (`/`-separated, empty when both are the same
/// folder) when it lies in it, compared component by component the way the
/// platform compares names. The rest comes from `relative_below`; where its
/// normalisation refuses a name, the plain rest is used, so a folder that
/// lies in an export never counts as outside it.
fn within(root: &Path, path: &Path) -> Option<String> {
    let (root_key, path_key) = (name_key(root), name_key(path));
    if root_key.is_empty() || !path_key.starts_with(&root_key) {
        return None;
    }
    if path_key.len() == root_key.len() {
        return Some(String::new());
    }
    let rest = relative_below(root, path);
    Some(rest.unwrap_or_else(|| plain_rest(path, root_key.len())))
}

/// The components of `path` as the platform compares them (B7-03).
fn name_key(path: &Path) -> Vec<String> {
    let fold = platform::fold_case();
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .map(|name| if fold { name.to_lowercase() } else { name })
        .collect()
}

/// The components of `path` after the first `skip`, joined with `/`.
fn plain_rest(path: &Path, skip: usize) -> String {
    let parts: Vec<String> = path
        .components()
        .skip(skip)
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.join("/")
}

#[cfg(test)]
#[path = "share_check_tests.rs"]
mod tests;
