//! Lifecycle actions on the existing project tool. The dispatch gate has
//! granted exclusive access, including the job-registry check.
use super::agent_route::Binding;
use super::args::Args;
use super::mask_layer_guard::{guard_path, Reach};
use super::project_guard::{MergeAuthority, ProjectGuard};
use super::response;
use super::session::Session;
use crate::project::{
    agent::{self, View},
    ProjectStore,
};
use rmcp::model::CallToolResult;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::AtomicBool;

const NOTE:&str = "Eigene lokale Arbeitskopie. MCP-Dateiziele und Shell-cwd zeigen dorthin. Nur relative Shell-Pfade oder work_path verwenden, auch mit externen Werkzeugen. Keine Sandbox: absolute Pfade in Befehlen zeigen weiterhin direkt aufs System. Keine Git- oder Projektmetadaten. Vor view_merge alle Schreiber anhalten, view_status prüfen. view_close trennt, view_resume mit view_id verbindet wieder.";

#[cfg(windows)]
const GHOST: &str = "Windows-Ghost: privates Dokany-Laufwerk. In der SE-Shell (AppContainer) relativ oder mit work_path arbeiten. Keine globale Umleitung. work_path gilt nur bis zur Trennung. Danach view_ghost mit view_id, erst view_merge ändert das Original.";
#[cfg(not(windows))]
const GHOST:&str="Linux-Ghost-Sicht: MCP und SE-Shell sehen denselben Stand. In der SE-Shell gilt der normale absolute Projektpfad auch für Kinder. Außerhalb dieser Shell keine Umleitung! work_path gilt nur während dieser Öffnung. Nach view_close über view_ghost mit view_id fortsetzen. Änderungen erst durch view_merge, kein Git-Index. Nach Verbindungsverlust keine weiteren Projektzugriffe vor Wiederaufnahme.";

fn info(view: &View) -> Value {
    json!({"project":view.project().id,"view_id":view.id(),"work_path":view.path(),
           "omitted":view.omitted().take(50).collect::<Vec<_>>(),
           "omitted_count":view.omitted().count(),"note":if view.is_ghost(){GHOST}else{NOTE},"view_mode":if view.is_ghost(){"ghost"}else{"snapshot"}})
}

fn error(e: std::io::Error) -> String {
    format!("Agentensicht: {e}")
}

pub(super) fn run(
    session: &Session,
    args: &Args<'_>,
    guard: &ProjectGuard,
    cancel: &AtomicBool,
) -> Result<CallToolResult, String> {
    let action = args.string("action")?;
    let project = args.string("project")?;
    let slot = &session.targets.view;
    let active = slot.get();
    // Closing is possible even if the original project was removed.
    if action == "view_close" {
        let binding = active.ok_or("Keine Agentensicht geöffnet")?;
        let view = &binding.view;
        if (project != view.project().id && project != view.project().name)
            || args.string("view_id")? != view.id()
        {
            return Err("view_close: Projekt und view_id der geöffneten Sicht angeben".into());
        }
        let id = view.id().to_owned();
        drop(binding);
        slot.disconnect()?;
        return Ok(response::ok(json!({"closed":id,"retained":true})));
    }
    let store = ProjectStore::open_default();
    let record = store.find(&project)?;
    let root = Path::new(&record.root);
    let set = session.masks.set()?;
    guard_path(&set, &record.root, root, Reach::LookTree)?;
    if action == "view_list" {
        return Ok(response::ok(
            json!({"views":agent::list(&record).map_err(error)?,
            "active":active.as_ref().map(|b|b.view.id())}),
        ));
    }
    if matches!(
        action.as_str(),
        "view_open" | "view_ghost" | "view_resume" | "view_discard"
    ) {
        if active.is_some() {
            return Err("Zuerst view_close für die geöffnete Sicht".into());
        }
        if args.value("view_mode").is_some() {
            return Err(
                "Die Aktion wählt die Sicht: view_open für Kopie, view_ghost für Ghost".into(),
            );
        }
        if action == "view_discard" {
            if !args.flag("confirm_discard")? {
                return Err("Löscht die Sicht einschließlich nicht übernommener Dateien. Nur mit confirm_discard: true".into());
            }
            let id = args.string("view_id")?;
            agent::discard(&record, &id, cancel).map_err(error)?;
            return Ok(response::ok(json!({"discarded":id})));
        }
        // Account-, ID- and root-binding pre-check (plan R2-A): refuse opening
        // or resuming a view for a conflicting or foreign-account protected root.
        guard.check_view_open(&record.id, root)?;
        let view = if action == "view_ghost" && args.value("view_id").is_none() {
            View::create_ghost(record, cancel).map_err(error)?
        } else if action == "view_open" {
            View::create(record, cancel).map_err(error)?
        } else {
            View::resume(&record, &args.string("view_id")?).map_err(error)?
        };
        if (action == "view_ghost") != view.is_ghost() {
            return Err("Sichtart passt nicht: view_ghost für Ghost, view_resume für Kopie".into());
        }
        let mut value = info(&view);
        value["merged"] = json!(view.merged().map_err(error)?);
        slot.set(Some(Binding::new(view)?));
        return Ok(response::ok(value));
    }
    if !matches!(action.as_str(), "view_status" | "view_merge") {
        return Err(format!("Unbekannte Aktion: {action}"));
    }
    let binding = active.ok_or("Zuerst view_open oder view_resume")?;
    let view = &binding.view;
    let publish = action == "view_merge";
    if view.project().id != record.id || (publish && args.string("view_id")? != view.id()) {
        return Err("Projekt oder view_id stimmt nicht mit der Sitzung überein".into());
    }
    let detail = args.opt_string("path")?;
    let skip = args.opt_u64("offset")?.unwrap_or_default();
    if publish && (detail.is_some() || skip > 0) {
        return Err("view_merge gilt für alle Änderungen; path/offset nur bei view_status".into());
    }
    let choices = match args.value("resolutions") {
        None => Vec::new(),
        Some(value) => {
            serde_json::from_value(value.clone()).map_err(|e| format!("resolutions: {e}"))?
        }
    };
    let auth = publish.then(|| MergeAuthority {
        project_id: view.project().id.clone(),
        project_root: Path::new(&view.project().root).to_path_buf(),
        view_id: view.id().to_owned(),
        is_ghost: view.is_ghost(),
        original_identity: view.original_identity().to_owned(),
        view_generation: slot.generation_u64(),
        binding: binding.clone(),
    });
    let authorize = |path: &Path| {
        let Some(auth) = auth.as_ref() else {
            return Err("view_status besitzt keine Schreibberechtigung".into());
        };
        guard_path(&set, &path.to_string_lossy(), path, Reach::Entry)?;
        guard.check_local_for_merge(path, auth, slot.generation_u64())
    };
    let report = view
        .reconcile(choices, detail.as_deref(), publish, authorize, cancel)
        .map_err(error)?;
    let mut value = report.page(detail.as_deref(), skip);
    value["view_id"] = json!(view.id());
    value["work_path"] = json!(view.path());
    Ok(response::ok(value))
}
