//! Clap CLI definitions and pure argument validators for `se quickshare` (alias `qs`).

use std::path::Path;

use clap::{Args, Subcommand, ValueEnum};
use clap_complete::engine::ArgValueCandidates;

use crate::daemon::QsSettingPatch;
use crate::quickshare::{validate_safe_http_url, QsSendPayload, QsVisibility};

const MAX_TEMPORARY_MINUTES: u64 = 1_440;
const MIN_CONFIGURED_PORT: u16 = 1_024;

#[derive(Args)]
#[command(
    about = "Quick Share (LAN + BLE): Dateien, Ordner, Text und Links mit Android und Desktop teilen"
)]
pub(super) struct QuickshareArgs {
    #[command(subcommand)]
    pub(super) command: QuickshareCmd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(super) enum VisibilityMode {
    Off,
    Everyone,
    Temporary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(super) enum BleToggle {
    On,
    Off,
}

#[derive(Subcommand)]
pub(super) enum QuickshareCmd {
    #[command(about = "Quick-Share-Status anzeigen (startet keinen Hintergrunddienst)")]
    Status {
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Empfangs-Sichtbarkeit umschalten (off, everyone, temporary)")]
    Visibility {
        #[arg(value_enum, help = "Sichtbarkeitsmodus")]
        mode: VisibilityMode,
        #[arg(
            long,
            default_value_t = 10,
            help = "Dauer in Minuten bei Modus `temporary` (1..=1440)"
        )]
        minutes: u64,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Sichtbare Quick-Share-Geräte im lokalen Netzwerk suchen")]
    Devices {
        #[arg(long, default_value_t = 5, help = "Suchdauer in Sekunden (1..=120)")]
        timeout: u64,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Dateien, Ordner, Text oder Link per Quick Share senden")]
    Send {
        #[arg(
            help = "Zielgerät (`endpoint_id` oder eindeutiger Gerätename)",
            add = ArgValueCandidates::new(crate::cli::completions::quickshare_peer_candidates)
        )]
        target: String,
        #[arg(
            help = "Lokale Dateien oder Ordner (wechselseitig exklusiv mit --text/--url)",
            conflicts_with_all = ["text", "url"]
        )]
        paths: Vec<String>,
        #[arg(long, help = "Klartext senden", conflicts_with_all = ["paths", "url"])]
        text: Option<String>,
        #[arg(
            long,
            help = "http://- oder https://-Link senden",
            conflicts_with_all = ["paths", "text"]
        )]
        url: Option<String>,
        #[arg(long, help = "Optionaler Titel für --text oder --url")]
        title: Option<String>,
        #[arg(
            long,
            default_value_t = 60,
            help = "Zeitlimit in Sekunden für die Annahme durch das Zielgerät (5..=300)"
        )]
        timeout: u64,
        #[arg(long, help = "Sofort nach dem Start mit transfer_id zurückkehren")]
        no_wait: bool,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Offene eingehende Quick-Share-Angebote mit 4-stelliger PIN auflisten")]
    Offers {
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Eingehendes Quick-Share-Angebot annehmen")]
    Accept {
        #[arg(
            help = "Angebots-ID aus `se quickshare offers`",
            add = ArgValueCandidates::new(crate::cli::completions::quickshare_offer_candidates)
        )]
        offer_id: String,
        #[arg(long, help = "Optionaler lokaler Zielordner für diese Übertragung")]
        dir: Option<String>,
        #[arg(long, help = "Bis zum Abschluss der Übertragung warten")]
        wait: bool,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Eingehendes Quick-Share-Angebot ablehnen")]
    Reject {
        #[arg(
            help = "Angebots-ID aus `se quickshare offers`",
            add = ArgValueCandidates::new(crate::cli::completions::quickshare_offer_candidates)
        )]
        offer_id: String,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Laufende ein- oder ausgehende Übertragung abbrechen")]
    Cancel {
        #[arg(
            help = "Übertragungs-ID aus `se quickshare transfers`",
            add = ArgValueCandidates::new(crate::cli::completions::quickshare_transfer_candidates)
        )]
        transfer_id: String,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Aktive Übertragungen (oder mit --all den Verlauf) anzeigen")]
    Transfers {
        #[arg(long, help = "Auch abgeschlossene Übertragungen aus dem Verlauf anzeigen")]
        all: bool,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
    #[command(about = "Quick-Share-Konfiguration (quickshare.json) anzeigen oder ändern")]
    Config {
        #[arg(long, help = "Anzeigename dieses Geräts (leer setzt Standard zurück)")]
        device_name: Option<String>,
        #[arg(long, help = "Standard-Download-Ordner (leer setzt Standard zurück)")]
        download_dir: Option<String>,
        #[arg(long, help = "Fester TCP-Port (`1024..=65535`) oder `auto`")]
        port: Option<String>,
        #[arg(long, value_enum, help = "BLE Fast Initiation ein- oder ausschalten")]
        ble: Option<BleToggle>,
        #[arg(long, help = "Maschinenlesbares JSON ausgeben")]
        json: bool,
    },
}

pub(super) fn parse_port_arg(raw: &str) -> Result<QsSettingPatch<u16>, String> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("auto") || trimmed.is_empty() {
        return Ok(QsSettingPatch::Clear);
    }
    let port: u16 = trimmed.parse().map_err(|_| {
        format!("Ungültiger --port `{raw}`; erlaubt sind {MIN_CONFIGURED_PORT}..=65535 oder `auto`")
    })?;
    if port < MIN_CONFIGURED_PORT {
        return Err(format!(
            "Port {port} liegt unter {MIN_CONFIGURED_PORT}; erlaubt sind {MIN_CONFIGURED_PORT}..=65535 oder `auto`"
        ));
    }
    Ok(QsSettingPatch::Set(port))
}

pub(super) fn validate_visibility_args(
    mode: VisibilityMode,
    minutes: u64,
    now_unix: u64,
) -> Result<QsVisibility, String> {
    match mode {
        VisibilityMode::Off => Ok(QsVisibility::Off),
        VisibilityMode::Everyone => Ok(QsVisibility::Everyone),
        VisibilityMode::Temporary => {
            if !(1..=MAX_TEMPORARY_MINUTES).contains(&minutes) {
                return Err(format!(
                    "--minutes muss zwischen 1 und {MAX_TEMPORARY_MINUTES} liegen (erhalten: {minutes})"
                ));
            }
            Ok(QsVisibility::Temporary {
                until_unix: now_unix.saturating_add(minutes.saturating_mul(60)),
            })
        }
    }
}

/// Lexically resolves a relative CLI path against `cwd` WITHOUT calling
/// `std::fs::canonicalize`, so a leaf symlink or Windows junction is preserved
/// and still rejected by the daemon's `metadata_is_link_like` guard (`U2`).
pub(super) fn resolve_cli_local_path_in(raw: &str, cwd: &Path) -> Result<String, String> {
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err("Lokaler Pfad darf weder leer sein noch NUL-Zeichen enthalten".into());
    }
    let path = Path::new(raw);
    let resolved = if path.is_relative() {
        cwd.join(path)
    } else {
        path.to_path_buf()
    };
    resolved
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| format!("Pfad `{raw}` ist kein gültiges UTF-8"))
}

pub(super) fn resolve_cli_local_path(raw: &str) -> Result<String, String> {
    let cwd = std::env::current_dir()
        .map_err(|e| format!("Aktuelles Arbeitsverzeichnis ermitteln: {e}"))?;
    resolve_cli_local_path_in(raw, &cwd)
}

pub(super) fn build_send_payload_in(
    paths: Vec<String>,
    text: Option<String>,
    url: Option<String>,
    title: Option<String>,
    cwd: &Path,
) -> Result<QsSendPayload, String> {
    match (paths.is_empty(), text, url) {
        (false, None, None) => {
            let mut resolved = Vec::with_capacity(paths.len());
            for raw in paths {
                resolved.push(resolve_cli_local_path_in(&raw, cwd)?);
            }
            Ok(QsSendPayload::Files { paths: resolved })
        }
        (true, Some(body), None) => {
            if body.trim().is_empty() {
                return Err("--text darf nicht leer sein".into());
            }
            Ok(QsSendPayload::Text { text: body, title })
        }
        (true, None, Some(raw_url)) => {
            let safe = validate_safe_http_url(&raw_url).ok_or_else(|| {
                "Ungültige --url: nur sichere http://- oder https://-URLs sind zulässig"
                    .to_string()
            })?;
            Ok(QsSendPayload::Url { url: safe, title })
        }
        (true, None, None) => {
            Err("Bitte mindestens einen <PATH> oder --text oder --url angeben".into())
        }
        _ => Err("<PATH>, --text und --url schließen sich gegenseitig aus".into()),
    }
}

pub(super) fn build_send_payload(
    paths: Vec<String>,
    text: Option<String>,
    url: Option<String>,
    title: Option<String>,
) -> Result<QsSendPayload, String> {
    let cwd = std::env::current_dir()
        .map_err(|e| format!("Aktuelles Arbeitsverzeichnis ermitteln: {e}"))?;
    build_send_payload_in(paths, text, url, title, &cwd)
}
