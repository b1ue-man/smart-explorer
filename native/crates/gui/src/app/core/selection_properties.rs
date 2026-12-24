//! A temporary, read-only snapshot of the selection. No stat, reconnect,
//! persistent panel preference or separate viewport is involved.
use super::selection_target::Place;
use crate::app::prelude::*;
use crate::app::*;

const UNKNOWN: &str = "nicht gemeldet";
type Fields = [(&'static str, String); 6];

pub(super) fn use_native(place: Place<'_>, support: PropertiesSupport) -> bool {
    matches!(place, Place::Local) && support == PropertiesSupport::NativeProperties
}

fn reported(value: &str) -> String {
    if value.is_empty() {
        UNKNOWN.to_owned()
    } else {
        value.to_owned()
    }
}

fn fields(entry: &FileEntry, place: Place<'_>) -> Fields {
    let location = match place {
        Place::Remote(remote) if !remote.label.is_empty() => {
            format!("{} · {}", remote.label, reported(&entry.path))
        }
        _ => reported(&entry.path),
    };
    let kind = if entry.is_symlink {
        "Verknüpfung"
    } else if entry.is_dir {
        "Ordner"
    } else {
        "Datei"
    };
    let size = if entry.is_dir && entry.size == 0 {
        UNKNOWN.to_owned()
    } else {
        format_bytes(entry.size)
    };
    let modified = if entry.mtime_ms > 0 {
        format_date(entry.mtime_ms)
    } else {
        UNKNOWN.to_owned()
    };
    // FileEntry does not report ACLs. A writable backend is not evidence
    // that this particular entry is writable.
    let rights = if place.read_only() {
        "Schreibgeschützt"
    } else {
        UNKNOWN
    };
    [
        ("Name", reported(&entry.name)),
        ("Ort", location),
        ("Typ", kind.to_owned()),
        ("Größe", size),
        ("Änderungszeit", modified),
        ("Rechte", rights.to_owned()),
    ]
}

#[derive(Clone)]
struct InlineState {
    fields: Arc<Fields>,
    expanded: bool,
    return_focus: Option<egui::Id>,
    buttons: Option<[egui::Id; 2]>,
}

fn state_id() -> egui::Id {
    egui::Id::new("selection.inline_properties")
}

fn state(ctx: &egui::Context) -> Option<InlineState> {
    ctx.data(|data| data.get_temp(state_id()))
}

pub(super) fn open(ctx: &egui::Context, entry: &FileEntry, place: Place<'_>) {
    let return_focus = match state(ctx) {
        Some(previous) => previous.return_focus,
        None => ctx.memory(|memory| memory.focused()),
    };
    let snapshot = InlineState {
        fields: Arc::new(fields(entry, place)),
        expanded: true,
        return_focus,
        buttons: None,
    };
    ctx.data_mut(|data| data.insert_temp(state_id(), snapshot));
    ctx.request_repaint();
}

pub(in crate::app) fn is_open(ctx: &egui::Context) -> bool {
    state(ctx).is_some()
}

pub(in crate::app) fn close(ctx: &egui::Context) {
    let Some(snapshot) = state(ctx) else {
        return;
    };
    ctx.data_mut(|data| data.remove::<InlineState>(state_id()));
    ctx.memory_mut(|memory| {
        if let Some(current) = memory.focused() {
            if !snapshot
                .buttons
                .is_some_and(|buttons| buttons.contains(&current))
            {
                return; // A field or a dialog already took focus.
            }
            memory.surrender_focus(current);
        }
        if let Some(previous) = snapshot.return_focus {
            memory.request_focus(previous);
        }
    });
    ctx.request_repaint();
}

/// Escape is routed by the same keyboard owner as the temporary side area.
/// Keep both buttons outside the scrolling metadata, even on a narrow pane.
pub(in crate::app) fn ui_inline_properties_section(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
) -> bool {
    let Some(mut snapshot) = state(ctx) else {
        return false;
    };
    let opening = snapshot.buttons.is_none();
    let dismiss = ui
        .horizontal_wrapped(|ui| {
            let label = if snapshot.expanded {
                "▾ Eigenschaften"
            } else {
                "▸ Eigenschaften"
            };
            let header = ui.button(label);
            let dismiss = ui.button("Schließen");
            if opening {
                header.request_focus();
            }
            snapshot.buttons = Some([header.id, dismiss.id]);
            if header.clicked() {
                snapshot.expanded = !snapshot.expanded;
            }
            dismiss.clicked()
        })
        .inner;
    if dismiss {
        close(ctx);
        return false;
    }
    if snapshot.expanded {
        let height = ui.available_height().clamp(1.0, 144.0);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(state_id())
            .min_scrolled_height(1.0)
            .max_height(height);
        if opening {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(ui, |ui| {
            for (name, value) in snapshot.fields.iter() {
                ui.add(egui::Label::new(format!("{name}: {value}")).wrap());
            }
        });
    }
    ctx.data_mut(|data| data.insert_temp(state_id(), snapshot));
    true
}

#[cfg(test)]
mod tests {
    use super::super::selection_target::fixtures::{entry, remote};
    use super::*;

    #[test]
    fn g_desk_3_properties_only_native_for_local_windows_and_snapshot_metadata() {
        let session = remote();
        let remote = Place::Remote(&session);
        use PropertiesSupport::{InlineProperties, NativeProperties};
        assert!(use_native(Place::Local, NativeProperties));
        assert!(!use_native(Place::Local, InlineProperties));
        assert!(!use_native(remote, NativeProperties));
        assert!(!use_native(remote, InlineProperties));

        let mut file = entry("two");
        let values = fields(&file, remote);
        assert_eq!(values[0], ("Name", "x".to_owned()));
        assert_eq!(values[1], ("Ort", "Archiv · /tmp/x".to_owned()));
        assert_eq!(values[2], ("Typ", "Datei".to_owned()));
        assert_eq!(values[3], ("Größe", format_bytes(23)));
        assert_eq!(values[4], ("Änderungszeit", "nicht gemeldet".to_owned()));
        assert_eq!(values[5], ("Rechte", "nicht gemeldet".to_owned()));

        file.size = 0;
        file.mtime_ms = 1_700_000_000_000;
        let local = fields(&file, Place::Local);
        assert_eq!(local[1].1, "/tmp/x");
        assert_eq!(local[3].1, format_bytes(0));
        assert_eq!(local[4].1, format_date(file.mtime_ms));
        file.is_dir = true;
        assert_eq!(fields(&file, Place::Local)[3].1, "nicht gemeldet");
    }

    #[test]
    fn g_desk_3_inline_properties_refresh_and_return_focus_on_close() {
        let ctx = egui::Context::default();
        let previous = egui::Id::new("table");
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                assert!(!ui_inline_properties_section(ui, ctx));
                ctx.memory_mut(|memory| memory.request_focus(previous));
                let mut file = entry("one");
                open(ctx, &file, Place::Local);
                assert!(is_open(ctx));
                file.name = "aktualisiert".into();
                open(ctx, &file, Place::Local);
                assert!(ui_inline_properties_section(ui, ctx));
                assert!(state(ctx).is_some_and(|snapshot| {
                    snapshot.expanded && snapshot.fields[0].1 == "aktualisiert"
                }));
                close(ctx);
                assert!(!is_open(ctx));
                assert_eq!(ctx.memory(|memory| memory.focused()), Some(previous));
            });
        });
    }
}
