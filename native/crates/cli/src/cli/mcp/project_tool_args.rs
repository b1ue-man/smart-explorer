//! The arguments of the MCP tool `project` (plan
//! docs/plaene/2026-12-08-project-sync C7): one `action` and its fields.
//! Every action except `list`, `create`, `join` and `cleanup` names its
//! project in `project` (name or ID; C6 „Zuordnung zum Projekt“: the stop
//! hook reads it from the tool input).
use crate::cli::mcp::args::Args;
use crate::project::{Keep, MAX_CACHE_MINUTES, MIN_CACHE_MINUTES};
use serde_json::{json, Value};

/// The actions in the order of the tool's schema.
pub(super) const ACTIONS: &[&str] = &[
    "list",
    "status",
    "create",
    "join",
    "add_member",
    "remove_member",
    "leave",
    "folders",
    "rules",
    "cache",
    "cleanup",
    "start",
    "submit",
    "resolve",
    "wait",
    "view_open",
    "view_ghost",
    "view_list",
    "view_resume",
    "view_status",
    "view_merge",
    "view_close",
    "view_discard",
];

/// The actions that need no `project`.
const WITHOUT_PROJECT: &[&str] = &["list", "create", "join", "cleanup"];

/// What one call of `project` asks for.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::cli::mcp) enum Action {
    List,
    Status {
        project: String,
    },
    Create {
        name: String,
        folder: String,
        work_folders: Vec<String>,
    },
    Join {
        hub: String,
        hub_folder: String,
        folder: String,
    },
    AddMember {
        project: String,
        contact: String,
        member_folder: Option<String>,
    },
    RemoveMember {
        project: String,
        device: String,
    },
    Leave {
        project: String,
    },
    Folders {
        project: String,
        work_folders: Vec<String>,
    },
    Rules {
        project: String,
        rules: Vec<String>,
    },
    Cache {
        project: String,
        minutes: u32,
    },
    Cleanup,
    Start {
        project: String,
        goal: String,
        reason: String,
    },
    Submit {
        project: String,
    },
    Resolve {
        project: String,
        path: String,
        keep: Keep,
        device: Option<String>,
    },
    Wait {
        project: String,
        question: String,
    },
}

/// The input schema's properties.
pub(super) fn properties() -> Value {
    let text = |description: &str| json!({"type": "string", "description": description});
    let list = |description: &str| json!({"type": "array", "items": {"type": "string"}, "description": description});
    json!({
        "action": {"type": "string", "enum": ACTIONS, "description": "Was getan wird; die Beschreibung des Werkzeugs nennt die Felder jeder Aktion."},
        "project": text("Name oder ID des Projekts; Pflicht außer bei list, create, join und cleanup."),
        "name": text("create: Name des neuen Projekts."),
        "folder": text("create: Projektordner auf diesem Gerät (absoluter lokaler Pfad, fehlt er, wird er angelegt); join: der Ordner dieses Geräts für das Projekt."),
        "work_folders": list("create, folders: aktive Arbeitsordner relativ zum Projektordner (`.` = ganzer Ordner)."),
        "rules": list("rules: Sync-Regeln im gitignore-Format (`!muster` nimmt Ausgeschlossenes wieder auf)."),
        "minutes": {"type": "integer", "minimum": MIN_CACHE_MINUTES, "maximum": MAX_CACHE_MINUTES, "description": "cache: Lebensdauer einer geholten Datei eines anderen Geräts im Lesecache, in Minuten."},
        "hub": text("join: direkter Kontakt des Hauptgeräts (Name oder ID)."),
        "hub_folder": text("join: Projektordner des Hauptgeräts als `share://direct/<Kontakt>/<Freigabe>/<Pfad>`."),
        "contact": text("add_member: direkter Kontakt des neuen Mitglieds (Name oder ID)."),
        "member_folder": text("add_member: Projektordner des Mitglieds als Share-Ort; ohne ihn aus den Freigaben des Kontakts."),
        "device": text("remove_member: das Gerät (ID oder Name); resolve: das andere Gerät des Konflikts (nur auf dem Hauptgerät)."),
        "goal": text("start: Ziel des Arbeitsauftrags."),
        "reason": text("start: Grund des Arbeitsauftrags."),
        "path": text("resolve: Pfad der Datei im Konflikt, relativ zum Projektordner."),
        "keep": {"type": "string", "enum": ["this", "other", "both"], "description": "resolve: this = Fassung dieses Geräts, other = Fassung des anderen Geräts, both = beide behalten."},
        "view_id": text("view_ghost: ohne ID neu, mit ID fortsetzen. Kennung aus view_ghost oder view_open, Pflicht für view_resume, view_merge, view_close und view_discard."),
        "offset": {"type":"integer","minimum":0,"description":"view_status: nächste Seite ab next_offset; path zeigt die Fassungen einer Datei."},
        "confirm_discard": {"type":"boolean","description":"view_discard: getrennte Arbeitskopie auch mit nicht übernommenen Änderungen löschen."},
        "resolutions": {"type":"array","description":"view_merge (bei Ghost auch Vorschau über view_status mit path/offset): je Konflikt nach manueller Wahl path, aktueller token aus view_status und take: agent (auch nach manueller Bearbeitung) oder project (Projekt behalten).",
            "items":{"type":"object","required":["path","token","take"],"additionalProperties":false,
            "properties":{"path":{"type":"string"},"token":{"type":"string"},"take":{"type":"string","enum":["agent","project"]}}}},
        "question": text("wait: die Frage an den Nutzer.")
    })
}

/// The call's action; a missing or invalid field fails before anything runs.
pub(super) fn parse(args: &Args<'_>) -> Result<Action, String> {
    let action = args.string("action")?;
    let action = action.as_str();
    if !ACTIONS.contains(&action) {
        return Err(format!(
            "unbekannte Aktion `{action}`; möglich: {}",
            ACTIONS.join(", ")
        ));
    }
    if WITHOUT_PROJECT.contains(&action) {
        return without_project(action, args);
    }
    let project = project(args, action)?;
    Ok(match action {
        "status" => Action::Status { project },
        "add_member" => Action::AddMember {
            project,
            contact: args.string("contact")?,
            member_folder: optional(args, "member_folder")?,
        },
        "remove_member" => Action::RemoveMember {
            project,
            device: args.string("device")?,
        },
        "leave" => Action::Leave { project },
        "folders" => Action::Folders {
            project,
            work_folders: required_list(args, "work_folders")?,
        },
        "rules" => Action::Rules {
            project,
            rules: required_list(args, "rules")?,
        },
        "cache" => Action::Cache {
            project,
            minutes: minutes(args)?,
        },
        "start" => Action::Start {
            project,
            goal: args.string("goal")?,
            reason: args.string("reason")?,
        },
        "submit" => Action::Submit { project },
        "resolve" => Action::Resolve {
            project,
            path: args.string("path")?,
            keep: Keep::parse(&args.string("keep")?)?,
            device: optional(args, "device")?,
        },
        "wait" => Action::Wait {
            project,
            question: args.string("question")?,
        },
        other => return Err(format!("unbekannte Aktion `{other}`")),
    })
}

fn without_project(action: &str, args: &Args<'_>) -> Result<Action, String> {
    Ok(match action {
        "create" => Action::Create {
            name: args.string("name")?,
            folder: args.string("folder")?,
            work_folders: args.opt_strings("work_folders")?.unwrap_or_default(),
        },
        "join" => Action::Join {
            hub: args.string("hub")?,
            hub_folder: args.string("hub_folder")?,
            folder: args.string("folder")?,
        },
        "cleanup" => Action::Cleanup,
        _ => Action::List,
    })
}

/// The project named in `project` (C6: the stop hook reads it there).
fn project(args: &Args<'_>, action: &str) -> Result<String, String> {
    match args.opt_string("project")? {
        Some(project) if !project.trim().is_empty() => Ok(project.trim().to_string()),
        _ => Err(format!(
            "`project` fehlt: `{action}` braucht Name oder ID des Projekts (ohne `project` kommen nur `list`, `create`, `join` und `cleanup` aus)."
        )),
    }
}

fn optional(args: &Args<'_>, key: &str) -> Result<Option<String>, String> {
    Ok(args
        .opt_string(key)?
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty()))
}

fn required_list(args: &Args<'_>, key: &str) -> Result<Vec<String>, String> {
    args.opt_strings(key)?
        .ok_or_else(|| format!("missing required argument `{key}`"))
}

fn minutes(args: &Args<'_>) -> Result<u32, String> {
    let minutes = args
        .opt_u64("minutes")?
        .ok_or_else(|| "missing required argument `minutes`".to_string())?;
    u32::try_from(minutes).map_err(|_| format!("`minutes` {minutes} ist zu groß"))
}
