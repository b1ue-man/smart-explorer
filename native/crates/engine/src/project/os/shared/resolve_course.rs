//! The hub's course of one resolution after the fresh run (plan C5
//! „Lösen“, „Signaturregel“, „Unterbrochenes both“; split from
//! `resolve.rs`).
use super::*;

/// One resolution after the fresh run (C5 „Lösen“ from „Konflikt des Pfads
/// im frischen Lauf vorhanden“ on).
pub(super) struct Course<'a> {
    pub(super) env: &'a Env,
    pub(super) record: &'a ProjectRecord,
    /// The conflict as recorded before the fresh run (the hub's view).
    pub(super) stored: &'a ConflictRecord,
    /// Its path relative to the project folder.
    pub(super) shown: &'a str,
    pub(super) report: &'a ProjectRunReport,
    pub(super) sides: &'a Sides<'a>,
    pub(super) key: &'a StateKey,
    pub(super) keep: Keep,
    /// `this`/`both` of the hub, `other` of a member: side A wins or keeps
    /// the name.
    pub(super) keep_a: bool,
    pub(super) cancel: &'a AtomicBool,
}

impl Course<'_> {
    pub(super) fn execute(&self) -> Result<String, String> {
        let (s, shown) = (self.sides, self.shown);
        let rel = self.stored.path.as_str();
        let pending =
            crate::bisync::pending_merge_for_key(s.a, s.root_a, s.b, s.root_b, self.key, rel)
                .map_err(|error| format!("{shown}: gespeicherte Zusammenführung: {error}"))?;
        if let Some(pending) = pending {
            return self.finish_pending(&pending);
        }
        let engine = &self.report.engine_conflicts;
        let Some(fresh) = engine.iter().find(|conflict| same_path(&conflict.rel, rel)) else {
            return Ok(format!(
                "{shown}: kein Konflikt mehr – der frische Lauf hat beide Seiten abgeglichen"
            ));
        };
        let text = if self.keep == Keep::Both {
            match resolve_both::keep_both(s, fresh, self.key, self.keep_a, self.cancel) {
                Ok(text) => text,
                Err(text) => {
                    let marked = resolve_both::interrupted_record(s, self.key, self.stored);
                    let note = marked
                        .map(|marked| self.settle(Some(marked)))
                        .unwrap_or_default();
                    return Err(format!("{shown}: {text}{note}"));
                }
            }
        } else {
            self.check_loser(fresh)?;
            crate::bisync::resolve_recorded(
                s.a,
                s.root_a,
                s.b,
                s.root_b,
                fresh,
                self.keep_a,
                None,
                self.key,
                self.cancel,
                |_| {},
            )
            .map_err(|error| format!("{shown}: Lösen fehlgeschlagen: {error}"))?;
            format!(
                "gelöst – die Fassung von {} gilt; die überschriebene Fassung sichert die Versionierung des Setups",
                self.side_label(self.keep_a)
            )
        };
        Ok(format!("{shown}: {text}{}", self.settle(None)))
    }

    /// Signature rule (C5): only the losing side is checked; its fresh
    /// signature must equal the recorded one (`own_signature` = side A,
    /// `other_signature` = side B in the hub's view), a hash only one of the
    /// two runs formed aside ([`pair_gate::signature_unchanged`]).
    fn check_loser(&self, fresh: &Conflict) -> Result<(), String> {
        let (now, then) = if self.keep_a {
            (fresh.b.as_ref(), &self.stored.other_signature)
        } else {
            (fresh.a.as_ref(), &self.stored.own_signature)
        };
        if pair_gate::signature_unchanged(now, then) {
            return Ok(());
        }
        Err(format!(
            "{}: die Fassung von {} wurde seit der Abgabe geändert – der Konflikt ist aufgefrischt: Datei neu lesen, dann erneut `project resolve`",
            self.shown,
            self.side_label(!self.keep_a)
        ))
    }

    /// C5 „Unterbrochenes both“: every resolve on the path finishes the
    /// stored merge first; another requested choice is refused after it.
    fn finish_pending(&self, pending: &PendingMerge) -> Result<String, String> {
        let shown = self.shown;
        let choice = pair_gate::choice_text(&pending.choice);
        let done = resolve_both::finish_pending(self.sides, self.key, pending, self.cancel)
            .map_err(|error| {
                format!(
                    "{shown}: unterbrochene Zusammenführung ({choice}) nicht abgeschlossen: {error} – `resolve` erneut aufrufen"
                )
            })?;
        let note = self.settle(None);
        let same = self.keep == Keep::Both
            && pending.choice
                == RecordedMergeChoice::KeepBoth {
                    keep_a: self.keep_a,
                };
        if same {
            return Ok(format!(
                "{shown}: unterbrochene Zusammenführung ({choice}) {done}{note}"
            ));
        }
        Err(format!(
            "{shown}: unterbrochene Zusammenführung ({choice}) wird zuerst abgeschlossen – {done}; danach kann neu gelöst werden{note}"
        ))
    }

    /// Step 7 (C5) with the cleaned list instead of a second run: the
    /// pair's conflicts of the fresh run without the resolved path, plus
    /// `extra`. Returns a note when the list could not be saved.
    fn settle(&self, extra: Option<ConflictRecord>) -> String {
        let stored = self.stored;
        let mut remaining: Vec<ConflictRecord> = self
            .report
            .conflicts
            .iter()
            .filter(|conflict| !same_path(&conflict.path, &stored.path))
            .cloned()
            .collect();
        remaining.extend(extra);
        let (device, folder) = (&stored.device_id, &stored.folder);
        match pair_gate::record_conflicts(self.env, self.record, device, folder, &remaining) {
            Ok(()) => String::new(),
            Err(error) => format!("; Konfliktliste nicht gespeichert: {error}"),
        }
    }

    /// Display name of side A (the hub) or side B (the member).
    fn side_label(&self, hub: bool) -> String {
        let shared = self.record.shared.as_ref();
        let label = if hub {
            shared
                .map(|shared| shared.hub_label.clone())
                .unwrap_or_default()
        } else {
            self.stored.device_label.clone()
        };
        match (label.is_empty(), hub) {
            (false, _) => label,
            (true, true) => "Hauptgerät".into(),
            (true, false) => self.stored.device_id.clone(),
        }
    }
}

/// The recorded conflict of `path` (relative to the project folder): of the
/// member for a member's request; of `device` (ID or name) when given; the
/// only one otherwise (C5: `device` is required when the path is in
/// conflict in more than one pair).
pub(super) fn find_conflict(
    conflicts: &[ConflictRecord],
    path: &str,
    device: Option<&str>,
    requester: Requester<'_>,
) -> Result<ConflictRecord, String> {
    let found: Vec<&ConflictRecord> = conflicts
        .iter()
        .filter(|conflict| same_path(&conflict.project_path(), path))
        .filter(|conflict| match (requester, device) {
            (Requester::Member(id), _) => conflict.device_id == id,
            (Requester::Hub, Some(device)) => {
                conflict.device_id == device
                    || conflict.device_label.to_lowercase() == device.to_lowercase()
            }
            (Requester::Hub, None) => true,
        })
        .collect();
    match found.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(format!(
            "{path}: kein offener Konflikt{} – `project status` zeigt die offenen Konflikte",
            device
                .map(|device| format!(" mit {device}"))
                .unwrap_or_default()
        )),
        many => {
            let labels: Vec<&str> = many.iter().map(|c| c.device_label.as_str()).collect();
            Err(format!(
                "{path} steht mit mehreren Geräten im Konflikt ({}) – `device` angeben",
                labels.join(", ")
            ))
        }
    }
}

/// The stored managed setup of the conflict's pair.
pub(super) fn managed_job(
    record: &ProjectRecord,
    stored: &ConflictRecord,
) -> Result<SyncJob, String> {
    let id = super::super::jobs::managed_id(&record.id, &stored.folder, &stored.device_id);
    super::super::jobs::stored(&record.id)?
        .into_iter()
        .find(|job| job.id == id)
        .ok_or_else(|| {
            format!(
                "Das Setup für {} im Arbeitsordner {} gibt es nicht mehr – Gerät oder Arbeitsordner gehört nicht mehr zum Projekt",
                stored.device_label, stored.folder
            )
        })
}

/// Seconds since the Unix epoch (the unit of run marks).
pub(super) fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// `path` as a path relative to the project folder with `/`.
pub(super) fn clean_path(path: &str) -> Result<String, String> {
    match policy::normalize(path.trim()) {
        Some(clean) if !clean.is_empty() => Ok(clean),
        _ => Err(format!(
            "`{path}` ist kein Pfad im Projektordner (relativ, zum Beispiel `src/main.rs`)."
        )),
    }
}

/// Two relative paths compared the way the platform compares names.
fn same_path(left: &str, right: &str) -> bool {
    let fold = super::super::platform::fold_case();
    let key = |text: &str| {
        let text = policy::normalize(text).unwrap_or_default();
        if fold {
            text.to_lowercase()
        } else {
            text
        }
    };
    key(left) == key(right)
}
