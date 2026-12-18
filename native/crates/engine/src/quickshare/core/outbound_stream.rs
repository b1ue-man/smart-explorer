//! Outbound plan types, `IntroductionFrame` builder, and two-frame `LAST_CHUNK`
//! file streaming for Quick Share.

use std::path::PathBuf;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::sync::watch;

use super::frame_io::EncryptedChannel;
use super::proto_offline::OfflineFrame;
use super::proto_payload::{
    PayloadChunk, PayloadHeader, PayloadTransferFrame, CHUNK_FLAG_LAST_CHUNK, PACKET_TYPE_DATA,
    PAYLOAD_TYPE_FILE,
};
use super::proto_sharing::{FileMetadata, IntroductionFrame, SharingFrame, TextMetadata};
use super::types::{
    QsTextKind, FILE_CHUNK_SIZE, MAX_BYTES_PAYLOAD_LEN, OFFER_TIMEOUT_SECS,
    TRANSFER_IDLE_TIMEOUT_SECS,
};

#[derive(Clone, Debug)]
pub enum OutboundSource {
    Path(PathBuf),
    Memory(Vec<u8>),
}

#[derive(Clone, Debug)]
pub struct OutboundFileItem {
    pub source: OutboundSource,
    pub name: String,
    pub parent_folder: Option<String>,
    pub size: u64,
    pub file_type: i32,
    pub mime_type: String,
}

#[derive(Clone, Debug)]
pub enum OutboundPlan {
    Files(Vec<OutboundFileItem>),
    Text {
        text: String,
        title: Option<String>,
        kind: QsTextKind,
    },
}

impl OutboundPlan {
    pub fn total_bytes(&self) -> u64 {
        match self {
            Self::Files(items) => items.iter().fold(0u64, |acc, i| acc.saturating_add(i.size)),
            Self::Text { text, .. } => text.len() as u64,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OutboundConfig {
    pub local_endpoint_id: String,
    pub local_device_name: String,
    pub os_type_offline: i32,
    pub os_type_sharing: i32,
    pub accept_timeout: Duration,
    pub idle_timeout: Duration,
}

impl OutboundConfig {
    pub fn new(
        local_endpoint_id: String,
        local_device_name: String,
        os_type_offline: i32,
        os_type_sharing: i32,
    ) -> Self {
        Self {
            local_endpoint_id,
            local_device_name,
            os_type_offline,
            os_type_sharing,
            accept_timeout: Duration::from_secs(OFFER_TIMEOUT_SECS),
            idle_timeout: Duration::from_secs(TRANSFER_IDLE_TIMEOUT_SECS),
        }
    }
}

pub trait OutboundCallbacks: Send {
    fn on_pin_ready(&mut self, pin_code: &str);
    fn on_progress(&mut self, transferred_bytes: u64, total_bytes: u64);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutboundOutcome {
    Completed { pin_code: String, total_bytes: u64 },
    Rejected { pin_code: String },
    TimedOut { pin_code: String },
    Cancelled { pin_code: String, reason: String },
}

pub(super) enum StreamResult {
    Done,
    Cancelled,
}

pub(super) fn validate_outbound_plan(plan: &OutboundPlan) -> Result<(), String> {
    match plan {
        OutboundPlan::Files(items) => {
            if items.is_empty() {
                return Err("Keine Dateien zum Senden ausgewählt".into());
            }
            for item in items {
                if item.size > i64::MAX as u64 {
                    return Err(format!("Datei `{}` überschreitet i64::MAX", item.name));
                }
            }
            Ok(())
        }
        OutboundPlan::Text { text, .. } => {
            if text.is_empty() {
                return Err("Zu sendender Text darf nicht leer sein".into());
            }
            if text.len() > MAX_BYTES_PAYLOAD_LEN {
                return Err(format!(
                    "Text überschreitet Quick-Share-Limit ({} > {MAX_BYTES_PAYLOAD_LEN} Bytes)",
                    text.len()
                ));
            }
            Ok(())
        }
    }
}

pub(super) fn build_introduction<S: AsyncRead + AsyncWrite + Unpin>(
    chan: &mut EncryptedChannel<S>,
    plan: &OutboundPlan,
) -> (IntroductionFrame, Vec<i64>) {
    let mut ids = Vec::new();
    let mut intro = IntroductionFrame::default();
    match plan {
        OutboundPlan::Files(items) => {
            for (idx, item) in items.iter().enumerate() {
                let pid = chan.alloc_payload_id();
                ids.push(pid);
                intro.file_metadata.push(FileMetadata {
                    name: item.name.clone(),
                    file_type: item.file_type,
                    payload_id: pid,
                    size: item.size as i64,
                    mime_type: item.mime_type.clone(),
                    id: (idx as i64) + 1,
                    parent_folder: item.parent_folder.clone(),
                });
            }
        }
        OutboundPlan::Text { text, title, kind } => {
            let pid = chan.alloc_payload_id();
            ids.push(pid);
            let default_title = match kind {
                QsTextKind::Url => text.chars().take(64).collect::<String>(),
                _ => "Text".into(),
            };
            intro.text_metadata.push(TextMetadata {
                text_title: title.clone().unwrap_or(default_title),
                text_type: kind.to_proto(),
                payload_id: pid,
                size: text.len() as i64,
                id: 1,
                is_sensitive_text: false,
            });
        }
    }
    (intro, ids)
}

pub(super) async fn stream_file_payload<S, CB>(
    chan: &mut EncryptedChannel<S>,
    payload_id: i64,
    item: &OutboundFileItem,
    transferred: &mut u64,
    total_bytes: u64,
    callbacks: &mut CB,
    cancel_rx: &watch::Receiver<bool>,
) -> Result<StreamResult, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
    CB: OutboundCallbacks,
{
    let header = PayloadHeader {
        id: payload_id,
        payload_type: PAYLOAD_TYPE_FILE,
        total_size: item.size as i64,
        is_sensitive: false,
        file_name: Some(item.name.clone()),
        parent_folder: item.parent_folder.clone(),
    };
    if item.size == 0 {
        chan.send_offline(&OfflineFrame::PayloadTransfer(PayloadTransferFrame {
            packet_type: PACKET_TYPE_DATA,
            payload_header: Some(header),
            payload_chunk: Some(PayloadChunk {
                flags: CHUNK_FLAG_LAST_CHUNK,
                offset: 0,
                body: Vec::new(),
            }),
            control_message: None,
        }))
        .await?;
        return Ok(StreamResult::Done);
    }

    let mut sent_for_file: u64 = 0;
    match &item.source {
        OutboundSource::Memory(bytes) => {
            if bytes.len() as u64 != item.size {
                let _ = chan.send_payload_canceled(payload_id, 0).await;
                let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                return Err(format!("Quelldatei `{}` veränderte ihre Größe", item.name));
            }
            for chunk in bytes.chunks(FILE_CHUNK_SIZE) {
                if *cancel_rx.borrow() {
                    let _ = chan.send_payload_canceled(payload_id, sent_for_file as i64).await;
                    let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                    return Ok(StreamResult::Cancelled);
                }
                send_data_chunk(chan, &header, sent_for_file, chunk).await?;
                sent_for_file += chunk.len() as u64;
                *transferred = transferred.saturating_add(chunk.len() as u64);
                callbacks.on_progress(*transferred, total_bytes);
            }
        }
        OutboundSource::Path(path) => {
            let mut file = tokio::fs::File::open(path)
                .await
                .map_err(|e| format!("Quelldatei `{}` öffnen: {e}", path.display()))?;
            let mut buf = vec![0u8; FILE_CHUNK_SIZE];
            while sent_for_file < item.size {
                if *cancel_rx.borrow() {
                    let _ = chan.send_payload_canceled(payload_id, sent_for_file as i64).await;
                    let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                    return Ok(StreamResult::Cancelled);
                }
                let want = (item.size - sent_for_file).min(FILE_CHUNK_SIZE as u64) as usize;
                let n = file
                    .read(&mut buf[..want])
                    .await
                    .map_err(|e| format!("Quelldatei `{}` lesen: {e}", path.display()))?;
                if n == 0 {
                    let _ = chan
                        .send_payload_canceled(payload_id, sent_for_file as i64)
                        .await;
                    let _ = chan.send_sharing(&SharingFrame::Cancel).await;
                    return Err(format!(
                        "Quelldatei `{}` ist während des Sendens geschrumpft ({sent_for_file} < {} Bytes)",
                        item.name, item.size
                    ));
                }
                send_data_chunk(chan, &header, sent_for_file, &buf[..n]).await?;
                sent_for_file += n as u64;
                *transferred = transferred.saturating_add(n as u64);
                callbacks.on_progress(*transferred, total_bytes);
            }
        }
    }

    // Two-frame LAST_CHUNK contract (B1): dedicated empty final frame with offset == total_size.
    chan.send_offline(&OfflineFrame::PayloadTransfer(PayloadTransferFrame {
        packet_type: PACKET_TYPE_DATA,
        payload_header: Some(header),
        payload_chunk: Some(PayloadChunk {
            flags: CHUNK_FLAG_LAST_CHUNK,
            offset: item.size as i64,
            body: Vec::new(),
        }),
        control_message: None,
    }))
    .await?;
    Ok(StreamResult::Done)
}

async fn send_data_chunk<S: AsyncRead + AsyncWrite + Unpin>(
    chan: &mut EncryptedChannel<S>,
    header: &PayloadHeader,
    offset: u64,
    data: &[u8],
) -> Result<(), String> {
    chan.send_offline(&OfflineFrame::PayloadTransfer(PayloadTransferFrame {
        packet_type: PACKET_TYPE_DATA,
        payload_header: Some(header.clone()),
        payload_chunk: Some(PayloadChunk {
            flags: 0,
            offset: offset as i64,
            body: data.to_vec(),
        }),
        control_message: None,
    }))
    .await
}
