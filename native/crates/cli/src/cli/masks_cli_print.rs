//! Text and JSON output of `se masks`. Neither form contains an entry value:
//! the results only carry `ListSummary`/`EntrySummary` (no value field).
use serde_json::Value;

pub(super) fn emit(value: &Value, json: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
        );
    } else {
        print!("{}", text(value));
    }
}

fn flag(value: &Value, yes: &str, no: &str) -> String {
    if value.as_bool() == Some(true) {
        yes
    } else {
        no
    }
    .to_string()
}

fn mode_text(list: &Value) -> &'static str {
    match list["scope_mode"].as_str() {
        Some("deny") => "standard gesperrt",
        _ => "standard freigegeben",
    }
}

fn list_line(list: &Value) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{} Einträge\t{}\t{} Pfadregeln\t{} Regex-Regeln\n",
        list["id"],
        list["name"].as_str().unwrap_or("?"),
        flag(&list["enabled"], "aktiv", "inaktiv"),
        flag(&list["locked"], "gesperrt", "offen"),
        list["entries"].as_array().map_or(0, Vec::len),
        mode_text(list),
        list["scopes"].as_array().map_or(0, Vec::len),
        list["scope_patterns"].as_array().map_or(0, Vec::len),
    )
}

fn entry_line(entry: &Value) -> String {
    let tolerance = &entry["tolerance"];
    let tolerance = match tolerance["level"].as_str() {
        Some("custom") => format!("{}/{}", tolerance["trim"], tolerance["inner_tenths"]),
        Some(level) => level.to_string(),
        None => String::new(),
    };
    format!(
        "  {}\t{}\t{}\ttoleranz {}\t{}\t{}\n",
        entry["id"],
        entry["kind"].as_str().unwrap_or("?"),
        entry["label"].as_str().unwrap_or("?"),
        tolerance,
        flag(&entry["case_sensitive"], "groß/klein", "ohne groß/klein"),
        flag(&entry["whole_word"], "ganzes wort", "auch in wörtern"),
    )
}

/// The random setting of an entry (plan 2026-11-29 D10).
fn random_line(setting: &Value) -> String {
    let chosen = match setting["setting"].as_str() {
        Some("on") => "an",
        Some("off") => "aus",
        _ => "wie allgemein",
    };
    format!(
        "    zufällige platzhalter	{chosen}	{}
",
        flag(&setting["random"], "gilt", "gilt nicht")
    )
}

fn hardening(value: &Value) -> String {
    if let Some(error) = value["error"].as_str() {
        return format!("härtung\tfehler\t{error}\n");
    }
    let mut out = String::new();
    if let Some(state) = value["state"].as_str() {
        out.push_str(&format!("härtung\t{state}"));
        if let Some(reason) = value["reason"].as_str() {
            out.push_str(&format!("\t{reason}"));
        }
        out.push('\n');
    }
    let hosts = if value.get("hosts").is_some() {
        &value["hosts"]
    } else {
        value
    };
    for host in ["claude", "codex"] {
        if let Some(state) = hosts[host]["state"].as_str() {
            out.push_str(&format!(
                "  {host}\t{state}\t{}\n",
                hosts[host]["path"].as_str().unwrap_or("")
            ));
        }
    }
    out
}

/// Human-readable form of one result of `masks_cli::execute`.
pub(super) fn text(value: &Value) -> String {
    let mut out = String::new();
    if let Some(lists) = value["lists"].as_array() {
        if lists.is_empty() {
            out.push_str("keine Maskenlisten\n");
        }
        for list in lists {
            out.push_str(&list_line(list));
        }
    }
    for key in ["list", "created"] {
        if value[key].is_object() {
            let list = &value[key];
            out.push_str(&list_line(list));
            // In mode deny a rule frees, in mode allow it locks.
            let verb = if list["scope_mode"].as_str() == Some("deny") {
                "gibt frei"
            } else {
                "sperrt"
            };
            for scope in list["scopes"].as_array().into_iter().flatten() {
                out.push_str(&format!(
                    "  ordner\t{verb}\t{}\n",
                    scope.as_str().unwrap_or("?")
                ));
            }
            for pattern in list["scope_patterns"].as_array().into_iter().flatten() {
                out.push_str(&format!(
                    "  regex\t{verb}\t{}\n",
                    pattern.as_str().unwrap_or("?")
                ));
            }
            for entry in list["entries"].as_array().into_iter().flatten() {
                out.push_str(&entry_line(entry));
                let random = list["entry_random"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|setting| setting["entry"] == entry["id"]);
                if let Some(setting) = random {
                    out.push_str(&random_line(setting));
                }
            }
        }
    }
    for entry in value["entries"].as_array().into_iter().flatten() {
        out.push_str(&entry_line(entry));
    }
    if value["entry"].is_object() {
        out.push_str(&entry_line(&value["entry"]));
    }
    for (key, label) in [
        ("added_scope", "pfadregel hinzugefügt"),
        ("removed_scope", "pfadregel entfernt"),
        ("added_pattern", "regex-regel hinzugefügt"),
        ("removed_pattern", "regex-regel entfernt"),
        ("removed_entry", "eintrag entfernt"),
        ("deleted", "liste gelöscht"),
    ] {
        if !value[key].is_null() {
            let shown = value[key]
                .as_str()
                .map_or_else(|| value[key].to_string(), str::to_owned);
            out.push_str(&format!("{label}\t{shown}\n"));
        }
    }
    if let Some(on) = value["random_placeholders"].as_bool() {
        out.push_str(&format!(
            "zufällige platzhalter	{}
",
            if on { "an" } else { "aus" }
        ));
    }
    if let Some(lockdown) = value["lockdown"].as_str() {
        out.push_str(&format!("agenten-sperre\t{lockdown}\n"));
    }
    if let Some(servers) = value["allowed_mcp_servers"].as_array() {
        let names: Vec<&str> = servers.iter().filter_map(Value::as_str).collect();
        out.push_str(&format!(
            "erlaubte mcp-server\t{}\n",
            if names.is_empty() {
                "keine".to_string()
            } else {
                names.join(", ")
            }
        ));
    }
    if !value["hardening"].is_null() {
        out.push_str(&hardening(&value["hardening"]));
    }
    out
}
