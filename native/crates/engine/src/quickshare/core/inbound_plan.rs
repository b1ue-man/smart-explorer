//! Inbound plan validation, strict `IntroductionFrame` metadata binding,
//! and per-payload file/text/Wi-Fi processing for Quick Share.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;
use tokio::sync::oneshot;

use super::proto_payload::{PayloadChunk, PayloadHeader};
use super::proto_sharing::{
    IntroductionFrame, RESP_REJECT, RESP_UNSUPPORTED_ATTACHMENT_TYPE,
};
use super::quarantine::{sanitize_leaf_name, sanitize_parent_folder, validate_safe_http_url};
use super::types::{
    now_unix_secs, truncate_utf8_bytes, QsDeviceType, QsOfferFile, QsOfferSummary, QsReceivedText,
    QsReceivedWifi, QsTextKind, QsWifiSecurity, MAX_BYTES_PAYLOAD_LEN, MAX_FILES_PER_TRANSFER,
    MAX_INLINE_TEXT_PREVIEW, OFFER_TIMEOUT_SECS, TRANSFER_IDLE_TIMEOUT_SECS,
};

pub trait InboundFileSink: Send {
    fn write_chunk(&mut self, offset: u64, data: &[u8]) -> Result<(), String>;
    fn finish(self: Box<Self>) -> Result<PathBuf, String>;
}

pub trait InboundStorage: Send {
    fn set_download_dir(&mut self, dir: PathBuf);
    fn available_space(&self) -> Option<u64>;
    fn open_file_sink(
        &self,
        transfer_id: &str,
        payload_id: i64,
        sub_segments: &[String],
        sanitized_name: &str,
        declared_size: u64,
    ) -> Result<Box<dyn InboundFileSink>, String>;
    fn save_text_file(
        &self,
        transfer_id: &str,
        payload_id: i64,
        title: Option<&str>,
        text: &str,
    ) -> Result<PathBuf, String>;
}

#[derive(Clone, Debug)]
pub enum InboundDecision {
    Accept { download_dir_override: Option<PathBuf> },
    Reject,
    Cancel,
}

pub trait InboundCallbacks: Send {
    /// Items are committed individually, even if a later item fails.
    fn on_file_saved(&mut self, _path: &std::path::Path) {}
    fn on_text_received(&mut self, _text: &QsReceivedText) {}
    fn on_wifi_received(&mut self, _wifi: &QsReceivedWifi) {}
    fn on_offer(&mut self, offer: QsOfferSummary) -> oneshot::Receiver<InboundDecision>;
    fn on_progress(&mut self, transferred_bytes: u64, total_bytes: u64);
}

#[derive(Clone, Debug)]
pub struct InboundConfig {
    pub transfer_id: String,
    pub os_type_offline: i32,
    pub os_type_sharing: i32,
    pub offer_timeout: Duration,
    pub idle_timeout: Duration,
}

impl InboundConfig {
    pub fn new(transfer_id: String, os_type_offline: i32, os_type_sharing: i32) -> Self {
        Self {
            transfer_id,
            os_type_offline,
            os_type_sharing,
            offer_timeout: Duration::from_secs(OFFER_TIMEOUT_SECS),
            idle_timeout: Duration::from_secs(TRANSFER_IDLE_TIMEOUT_SECS),
        }
    }
}

#[derive(Clone, Debug)]
pub enum InboundOutcome {
    Completed {
        sender_name: String,
        pin_code: String,
        saved_paths: Vec<PathBuf>,
        received_texts: Vec<QsReceivedText>,
        received_wifi: Vec<QsReceivedWifi>,
        total_bytes: u64,
    },
    Rejected {
        sender_name: String,
        pin_code: String,
    },
    Cancelled {
        sender_name: String,
        pin_code: String,
        reason: String,
    },
    TimedOut {
        sender_name: String,
        pin_code: String,
    },
}

pub(super) struct PlannedFile {
    pub sanitized_name: String,
    pub sub_segments: Vec<String>,
    pub declared_size: u64,
    pub sink: Option<Box<dyn InboundFileSink>>,
    pub completed: bool,
}

pub(super) struct PlannedText {
    pub title: Option<String>,
    pub kind: QsTextKind,
    pub declared_size: u64,
    pub completed: bool,
}

pub(super) struct PlannedWifi {
    pub ssid: String,
    pub security: QsWifiSecurity,
    pub completed: bool,
}

pub(super) struct ValidatedPlan {
    pub summary: QsOfferSummary,
    pub files: HashMap<i64, PlannedFile>,
    pub texts: HashMap<i64, PlannedText>,
    pub wifi: HashMap<i64, PlannedWifi>,
    pub total_bytes: u64,
}

impl ValidatedPlan {
    pub fn remaining_count(&self) -> usize {
        self.files.values().filter(|f| !f.completed).count()
            + self.texts.values().filter(|t| !t.completed).count()
            + self.wifi.values().filter(|w| !w.completed).count()
    }
}

pub(super) struct IntroValidationError {
    pub response_status: Option<i32>,
    pub message: String,
}

pub(super) fn validate_introduction(
    transfer_id: &str,
    sender_name: &str,
    sender_device_type: QsDeviceType,
    pin_code: &str,
    offer_timeout: Duration,
    intro: IntroductionFrame,
) -> Result<ValidatedPlan, IntroValidationError> {
    let supported_count = intro.file_metadata.len()
        + intro.text_metadata.len()
        + intro.wifi_credentials_metadata.len();
    if supported_count == 0 {
        return Err(IntroValidationError {
            response_status: Some(RESP_UNSUPPORTED_ATTACHMENT_TYPE),
            message: if intro.unsupported_app_count > 0 || intro.unsupported_stream_count > 0 {
                "Nur nicht unterstützte Anhangtypen (App/Stream) angeboten".into()
            } else {
                "Leeres Quick-Share-Angebot ohne Anhänge abgelehnt".into()
            },
        });
    }
    if intro.file_metadata.len() > MAX_FILES_PER_TRANSFER {
        return Err(IntroValidationError {
            response_status: Some(RESP_REJECT),
            message: format!(
                "Zu viele Dateien im Angebot ({} > {MAX_FILES_PER_TRANSFER})",
                intro.file_metadata.len()
            ),
        });
    }

    let mut seen_ids = HashSet::new();
    let mut files = HashMap::new();
    let mut offer_files = Vec::with_capacity(intro.file_metadata.len());
    let mut total_bytes: u64 = 0;

    for fm in intro.file_metadata {
        if fm.size < 0 {
            return Err(IntroValidationError {
                response_status: Some(RESP_REJECT),
                message: "Negative Dateigröße in IntroductionFrame abgelehnt".into(),
            });
        }
        if !seen_ids.insert(fm.payload_id) {
            return Err(IntroValidationError {
                response_status: Some(RESP_REJECT),
                message: format!("Doppelte payload_id {} in IntroductionFrame", fm.payload_id),
            });
        }
        let size = fm.size as u64;
        total_bytes = total_bytes.checked_add(size).ok_or_else(|| IntroValidationError {
            response_status: Some(RESP_REJECT),
            message: "Gesamtgröße in IntroductionFrame überläuft u64".into(),
        })?;
        let sanitized_name = sanitize_leaf_name(&fm.name);
        let sub_segments = match fm.parent_folder.as_deref() {
            Some(pf) => sanitize_parent_folder(pf).map_err(|e| IntroValidationError {
                response_status: Some(RESP_REJECT),
                message: e,
            })?,
            None => Vec::new(),
        };
        let parent_display = (!sub_segments.is_empty()).then(|| sub_segments.join("/"));
        offer_files.push(QsOfferFile {
            name: sanitized_name.clone(),
            parent_folder: parent_display,
            size,
            mime_type: fm.mime_type,
            file_type: fm.file_type.clamp(0, 255) as u8,
        });
        files.insert(
            fm.payload_id,
            PlannedFile {
                sanitized_name,
                sub_segments,
                declared_size: size,
                sink: None,
                completed: false,
            },
        );
    }

    let mut texts = HashMap::new();
    let mut first_text_title = None;
    let mut first_text_kind = None;
    for tm in intro.text_metadata {
        if tm.size < 0 || (tm.size as u64) > (MAX_BYTES_PAYLOAD_LEN as u64) {
            return Err(IntroValidationError {
                response_status: Some(RESP_REJECT),
                message: "Ungültige Textgröße in IntroductionFrame abgelehnt".into(),
            });
        }
        if !seen_ids.insert(tm.payload_id) {
            return Err(IntroValidationError {
                response_status: Some(RESP_REJECT),
                message: format!("Doppelte payload_id {} in IntroductionFrame", tm.payload_id),
            });
        }
        let size = tm.size as u64;
        total_bytes = total_bytes.checked_add(size).ok_or_else(|| IntroValidationError {
            response_status: Some(RESP_REJECT),
            message: "Gesamtgröße in IntroductionFrame überläuft u64".into(),
        })?;
        let kind = QsTextKind::from_proto(tm.text_type);
        let title = (!tm.text_title.trim().is_empty()).then_some(tm.text_title);
        if first_text_kind.is_none() {
            first_text_kind = Some(kind);
            first_text_title = title.clone();
        }
        texts.insert(
            tm.payload_id,
            PlannedText {
                title,
                kind,
                declared_size: size,
                completed: false,
            },
        );
    }

    let mut wifi = HashMap::new();
    let mut first_wifi_ssid = None;
    let mut first_wifi_sec = None;
    for wm in intro.wifi_credentials_metadata {
        if !seen_ids.insert(wm.payload_id) {
            return Err(IntroValidationError {
                response_status: Some(RESP_REJECT),
                message: format!("Doppelte payload_id {} in IntroductionFrame", wm.payload_id),
            });
        }
        let sec = QsWifiSecurity::from_proto(wm.security_type);
        if first_wifi_ssid.is_none() {
            first_wifi_ssid = Some(wm.ssid.clone());
            first_wifi_sec = Some(sec);
        }
        wifi.insert(
            wm.payload_id,
            PlannedWifi {
                ssid: wm.ssid,
                security: sec,
                completed: false,
            },
        );
    }

    let now = now_unix_secs();
    let summary = QsOfferSummary {
        offer_id: transfer_id.to_string(),
        sender_name: sender_name.to_string(),
        sender_device_type,
        pin_code: pin_code.to_string(),
        received_at_unix: now,
        expires_at_unix: now.saturating_add(offer_timeout.as_secs()),
        total_bytes,
        files: offer_files,
        text_title: first_text_title,
        text_kind: first_text_kind,
        wifi_ssid: first_wifi_ssid,
        wifi_security: first_wifi_sec,
    };

    Ok(ValidatedPlan {
        summary,
        files,
        texts,
        wifi,
        total_bytes,
    })
}

pub(super) fn process_file_chunk<ST: InboundStorage>(
    transfer_id: &str,
    storage: &ST,
    plan: &mut ValidatedPlan,
    header: &PayloadHeader,
    chunk: &PayloadChunk,
    saved_paths: &mut Vec<PathBuf>,
) -> Result<u64, String> {
    // Strictly ignore `header.file_name`/`header.parent_folder`; bind ONLY to IntroductionFrame.
    let pf = plan
        .files
        .get_mut(&header.id)
        .ok_or_else(|| format!("Unangekündigte Datei-payload_id {} abgelehnt", header.id))?;
    if pf.completed {
        return Err(format!("Datei-payload_id {} wurde bereits abgeschlossen", header.id));
    }
    if header.total_size < 0 || (header.total_size as u64) != pf.declared_size {
        return Err(format!(
            "Dateigröße im PayloadHeader ({}) weicht von IntroductionFrame ({}) ab",
            header.total_size, pf.declared_size
        ));
    }
    if chunk.offset < 0 {
        return Err("Negatives Datei-Chunk-Offset abgelehnt".into());
    }
    if pf.sink.is_none() {
        pf.sink = Some(storage.open_file_sink(
            transfer_id,
            header.id,
            &pf.sub_segments,
            &pf.sanitized_name,
            pf.declared_size,
        )?);
    }
    let sink = pf
        .sink
        .as_mut()
        .ok_or_else(|| "Interner Staging-Fehler".to_string())?;
    sink.write_chunk(chunk.offset as u64, &chunk.body)?;
    let delta = chunk.body.len() as u64;
    if chunk.is_last() {
        let finished = pf
            .sink
            .take()
            .ok_or_else(|| "Interner Staging-Fehler".to_string())?;
        let final_path = finished.finish()?;
        pf.completed = true;
        saved_paths.push(final_path);
    }
    Ok(delta)
}

pub(super) fn finalize_text_payload<ST: InboundStorage>(
    transfer_id: &str,
    payload_id: i64,
    ptxt: &PlannedText,
    data: &[u8],
    storage: &ST,
) -> Result<QsReceivedText, String> {
    if ptxt.declared_size > 0 && (data.len() as u64) != ptxt.declared_size {
        return Err(format!(
            "Textlänge ({}) weicht von IntroductionFrame ({}) ab",
            data.len(),
            ptxt.declared_size
        ));
    }
    let text = std::str::from_utf8(data)
        .map_err(|_| "Empfangener Text-Payload ist kein gültiges UTF-8".to_string())?;
    let (preview_slice, truncated) = truncate_utf8_bytes(text, MAX_INLINE_TEXT_PREVIEW);
    let saved_path = if truncated {
        let path = storage.save_text_file(transfer_id, payload_id, ptxt.title.as_deref(), text)?;
        Some(path.to_string_lossy().into_owned())
    } else {
        None
    };
    let safe_open_url = if ptxt.kind == QsTextKind::Url {
        validate_safe_http_url(text)
    } else {
        None
    };
    Ok(QsReceivedText {
        title: ptxt.title.clone(),
        kind: ptxt.kind,
        preview: preview_slice.to_string(),
        truncated,
        saved_path,
        safe_open_url,
    })
}
