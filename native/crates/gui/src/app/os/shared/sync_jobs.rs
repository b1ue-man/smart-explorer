use super::sync_partners_model::{coordinator, Own, Row, Snapshot};
use super::*;
use crate::partner::{self, PartnerStore};
use crate::syncjobs::SyncJob;
use eframe::egui;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

impl App {
    /// Fresh configuration, shared JobState/RunSettings and cancellable worker.
    pub(in crate::app) fn run_job(&mut self, id: &str) {
        self.start_unheld_desktop_run(id, None);
    }

    pub(in crate::app) fn start_unheld_desktop_run(
        &mut self,
        id: &str,
        confirmation: Option<super::sync_run_state::JobConfirmation>,
    ) {
        // Refresh the hold on the click, not just from the row's cached view.
        if let Some(reason) = self
            .sync_jobs
            .iter()
            .find(|job| job.id == id)
            .and_then(crate::partner::held_reason)
        {
            self.error_msg = Some(reason);
            return;
        }
        self.start_saved_desktop_run(id, confirmation);
    }

    /// The existing update entrypoint remains; saved runs own their preparation.
    pub(in crate::app) fn drain_job_connect(&mut self) {}
}

fn load_partner_snapshot(jobs: &[SyncJob]) -> Snapshot {
    let store = PartnerStore::open_default();
    let loaded = store.load();
    let mut rows: Vec<_> = loaded
        .records
        .into_iter()
        .map(|record| {
            let device = &record.coordinator.device_id;
            let id = &record.job_id;
            let pending = partner::pending(&store, device, id).map_err(|error| error.to_string());
            let results = partner::results(&store, device, id);
            let hold = partner::record_hold(&record);
            let forget = partner::can_forget(&record);
            Row::from_snapshot(record, hold, forget, pending, results)
        })
        .collect();
    rows.sort_by(|a, b| {
        (
            coordinator(&a.record),
            &a.record.coordinator.device_id,
            &a.record.job_id,
        )
            .cmp(&(
                coordinator(&b.record),
                &b.record.coordinator.device_id,
                &b.record.job_id,
            ))
    });
    Snapshot {
        ready: true,
        own: jobs
            .iter()
            .map(|job| {
                (
                    job.id.clone(),
                    Own {
                        notes: partner::own_notes(job),
                        hold: partner::held_reason(job),
                    },
                )
            })
            .collect(),
        rows,
        errors: loaded
            .broken
            .into_iter()
            .map(|(path, error)| format!("{path}: {error}"))
            .collect(),
    }
}

const REFRESH: Duration = Duration::from_secs(2);

struct Cache {
    data: Arc<Snapshot>,
    next: Instant,
    busy: bool,
}

fn cache(ctx: &egui::Context) -> Arc<Mutex<Cache>> {
    let key = egui::Id::new("desktop-sync-partners");
    ctx.data_mut(|data| {
        if let Some(cache) = data.get_temp::<Arc<Mutex<Cache>>>(key) {
            cache
        } else {
            let cache = Arc::new(Mutex::new(Cache {
                data: Arc::new(Snapshot::default()),
                next: Instant::now(),
                busy: false,
            }));
            data.insert_temp(key, cache.clone());
            cache
        }
    })
}

pub(super) fn refresh_partners(ctx: &egui::Context) {
    cache(ctx).lock().unwrap_or_else(|e| e.into_inner()).next = Instant::now();
    ctx.request_repaint();
}

pub(super) fn partner_snapshot(ctx: &egui::Context, jobs: &[SyncJob]) -> Arc<Snapshot> {
    let shared = cache(ctx);
    let mut cache = shared.lock().unwrap_or_else(|e| e.into_inner());
    if !cache.busy && Instant::now() >= cache.next {
        cache.busy = true;
        cache.next = Instant::now() + REFRESH;
        let worker = shared.clone();
        let jobs = jobs.to_vec();
        let repaint = ctx.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("desktop-sync-partners".into())
            .spawn(move || {
                let data = Arc::new(load_partner_snapshot(&jobs));
                let mut cache = worker.lock().unwrap_or_else(|e| e.into_inner());
                cache.data = data;
                cache.next = Instant::now() + REFRESH;
                cache.busy = false;
                drop(cache);
                repaint.request_repaint();
            })
        {
            cache.busy = false;
            cache.data = Arc::new(Snapshot {
                ready: true,
                errors: vec![error.to_string()],
                ..Snapshot::default()
            });
        }
    }
    ctx.request_repaint_after(REFRESH);
    cache.data.clone()
}
