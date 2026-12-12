//! Row model for the desktop setup window. Storage reads happen off-thread.
use crate::partner::{self, PartnerCommand, PartnerRecord, PartnerResult};
use crate::syncjobs::{BlockKind, JobSide, SyncJob};
use std::collections::BTreeMap;

pub(super) fn coordinator(record: &PartnerRecord) -> &str {
    if record.coordinator.label.trim().is_empty() {
        &record.coordinator.device_id
    } else {
        &record.coordinator.label
    }
}

pub(super) fn managed_reason(record: &PartnerRecord) -> Option<String> {
    let name = record.announced.project.as_deref();
    if name.is_none() && !record.job_id.starts_with("prj-") {
        return None;
    }
    Some(format!(
        "Setup gehört zu Projekt {} – auf {} über se project ändern.",
        name.unwrap_or("Project Sync"),
        coordinator(record)
    ))
}

pub(super) struct Row {
    pub record: PartnerRecord,
    pub view: Result<SyncJob, String>,
    pub hold: Option<String>,
    pub forget: bool,
    pub pending: Result<Vec<PartnerCommand>, String>,
    pub results: Vec<PartnerResult>,
}

impl Row {
    pub fn from_snapshot(
        record: PartnerRecord,
        hold: Option<String>,
        forget: bool,
        pending: Result<Vec<PartnerCommand>, String>,
        results: Vec<PartnerResult>,
    ) -> Self {
        let view = partner::parse_view(&record.announced.settings, record.announced.own_side);
        Self {
            record,
            view,
            hold,
            forget,
            pending,
            results,
        }
    }

    pub fn excluded(&self) -> [String; 4] {
        let name = coordinator(&self.record);
        [
            format!("Protokoll auf {name} (enthält lokale Pfade)"),
            format!("Vergleichen und Schnellspiegel auf {name} (nutzen dessen Zugänge)"),
            format!("Versionen auf {name} (dort gespeichert und wiederherstellbar)"),
            format!("Konflikte auf {name} lösen (dort sind die Dateinamen und Zugänge verfügbar)"),
        ]
    }

    pub fn confirm_denial(&self) -> Option<String> {
        let record = &self.record;
        let has_known_block = record
            .announced
            .status
            .blocked
            .as_ref()
            .is_some_and(|block| {
                serde_json::from_value::<BlockKind>(block.clone())
                    .is_ok_and(|kind| kind != BlockKind::Other)
            });
        if !has_known_block {
            return Some("Unbekannter Sicherheitsstopp.".into());
        }
        let allowed = self.view.as_ref().is_ok_and(|view| {
            // The inverted view has the local side at A; R-SEC uses the
            // coordinator's original coordinates.
            let side = record.announced.own_side;
            partner::may_confirm(
                &partner::view_from(view, side),
                side.other(),
                record.announced.rights,
            )
        });
        (!allowed).then(|| {
            format!(
                "Sicherheitsstopp nur auf {} bestätigbar.",
                coordinator(record)
            )
        })
    }

    pub fn block_description(&self) -> Option<String> {
        let record = &self.record;
        let block = partner::block_for_display(
            record.announced.status.blocked.as_ref()?,
            record.announced.own_side,
        );
        let side_name = |side| match side {
            JobSide::A => "A (hier)",
            JobSide::B => "B (andere Seite)",
        };
        Some(match serde_json::from_value::<BlockKind>(block) {
            Ok(BlockKind::MassDelete {
                side,
                deletions,
                total,
            }) => format!(
                "{deletions} von {total} Einträgen auf Seite {} würden gelöscht",
                side_name(side)
            ),
            Ok(BlockKind::DeleteLimit { deletions, limit }) => {
                format!("{deletions} Löschungen würden die Grenze von {limit} überschreiten")
            }
            Ok(BlockKind::ReplicaMissing { side }) => {
                format!("Markierung der Seite {} fehlt", side_name(side))
            }
            Ok(BlockKind::SideEmpty { side, .. }) => {
                format!("Seite {} ist unerwartet leer", side_name(side))
            }
            _ => "Unbekannter Sicherheitsstopp".into(),
        })
    }

    pub fn forget_denial(&self) -> Option<&'static str> {
        (!self.forget)
            .then_some("Erst ohne Beziehung zum Koordinator oder nach 14 Tagen ohne Stand möglich.")
    }

    pub fn forget_notice(&self) -> String {
        format!(
            "Hier entfernt; {} legt das Gegenstück bei der nächsten Verbindung wieder an, solange das Setup dort besteht.",
            coordinator(&self.record)
        )
    }
}

pub(super) struct Own {
    pub notes: Vec<String>,
    pub hold: Option<String>,
}

#[derive(Default)]
pub(super) struct Snapshot {
    pub ready: bool,
    pub own: BTreeMap<String, Own>,
    pub rows: Vec<Row>,
    pub errors: Vec<String>,
}
