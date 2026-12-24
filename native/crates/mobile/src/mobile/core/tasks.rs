//! Task register (api.md §3): every long-running call is a task with an id,
//! progress, errors and a result. Snapshots are emitted as `task` events at
//! most `EMIT_INTERVAL` apart per task; the terminal snapshot is never held back.
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// At most four progress snapshots per second and task.
pub(crate) const EMIT_INTERVAL: Duration = Duration::from_millis(250);
/// Errors kept per task; further ones are only counted.
const MAX_TASK_ERRORS: usize = 100;
/// Finished tasks kept until `task.clear`; older ones are dropped first.
const MAX_FINISHED_TASKS: usize = 200;
const RATE_SAMPLE: Duration = Duration::from_secs(1);
/// The final text of a failed task that touches a vault (U31 S2): the
/// title and this text reach the notification and the error log, never a
/// cleartext name from inside the vault.
pub(crate) const PRIVATE_FAILED: &str = "Die Aktion im Tresor ist fehlgeschlagen.";
/// An error entry of such a task (path and text withheld).
const PRIVATE_ERROR: &str = "Ein Element im Tresor wurde nicht bearbeitet.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskState {
    Queued,
    Running,
    Done,
    Failed,
    Canceled,
}

impl TaskState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            TaskState::Queued => "queued",
            TaskState::Running => "running",
            TaskState::Done => "done",
            TaskState::Failed => "failed",
            TaskState::Canceled => "canceled",
        }
    }

    pub(crate) fn is_finished(self) -> bool {
        matches!(
            self,
            TaskState::Done | TaskState::Failed | TaskState::Canceled
        )
    }
}

pub(crate) struct TaskRecord {
    pub(crate) id: String,
    pub(crate) kind: String,
    title: String,
    pub(crate) state: TaskState,
    done_bytes: u64,
    total_bytes: u64,
    done_items: u64,
    total_items: u64,
    rate_bps: u64,
    message: Option<String>,
    /// Who limits the transfer (`Limiter::code()` of the engine); "none"
    /// until the engine names a resource.
    limiter: String,
    /// The German text of that verdict (E13), never a file or folder name.
    limiter_text: Option<String>,
    /// Occupied bytes counted so far (storage analysis); absent otherwise.
    allocated_bytes: Option<u64>,
    errors: Vec<(String, String)>,
    errors_total: u64,
    result: Option<Value>,
    started_ms: i64,
    finished_ms: Option<i64>,
    pub(crate) cancel: Arc<AtomicBool>,
    dirty: bool,
    last_emit: Option<Instant>,
    rate_sample: Option<(Instant, u64)>,
    /// Touches a vault: no message, no error path, a fixed failure text.
    private: bool,
}

impl TaskRecord {
    /// U31 S2: from now on the task shows no cleartext name.
    pub(crate) fn set_private(&mut self) {
        self.private = true;
        self.message = None;
        self.limiter_text = None;
        self.dirty = true;
    }

    /// The bottleneck of a running transfer (code and text from the engine);
    /// marks the task dirty only when something changed.
    pub(crate) fn set_limiter(&mut self, code: &str, text: Option<&str>) {
        let text = text.filter(|text| !text.is_empty());
        if self.limiter == code && self.limiter_text.as_deref() == text {
            return;
        }
        self.limiter = code.to_string();
        self.limiter_text = text.map(str::to_string);
        self.dirty = true;
    }

    pub(crate) fn is_private(&self) -> bool {
        self.private
    }

    pub(crate) fn set_running(&mut self) {
        if self.state == TaskState::Queued {
            self.state = TaskState::Running;
            self.dirty = true;
        }
    }

    pub(crate) fn progress(&mut self, counts: (u64, u64, u64, u64), now: Instant) {
        let (done_bytes, total_bytes, done_items, total_items) = counts;
        self.update_rate(done_bytes, now);
        self.done_bytes = done_bytes;
        self.total_bytes = total_bytes;
        self.done_items = done_items;
        self.total_items = total_items;
        self.dirty = true;
    }

    fn update_rate(&mut self, bytes: u64, now: Instant) {
        match self.rate_sample {
            Some((at, sampled)) if bytes >= sampled => {
                let elapsed = now.saturating_duration_since(at);
                if elapsed >= RATE_SAMPLE {
                    let millis = elapsed.as_millis().max(1) as u64;
                    let current = (bytes - sampled).saturating_mul(1000) / millis;
                    self.rate_bps = if self.rate_bps == 0 {
                        current
                    } else {
                        (self.rate_bps.saturating_mul(2)).saturating_add(current) / 3
                    };
                    self.rate_sample = Some((now, bytes));
                }
            }
            _ => self.rate_sample = Some((now, bytes)),
        }
    }

    pub(crate) fn set_allocated(&mut self, bytes: u64) {
        if self.allocated_bytes != Some(bytes) {
            self.allocated_bytes = Some(bytes);
            self.dirty = true;
        }
    }

    pub(crate) fn set_message(&mut self, text: &str) {
        if self.private {
            return;
        }
        self.message = (!text.is_empty()).then(|| text.to_string());
        self.dirty = true;
    }

    pub(crate) fn push_error(&mut self, path: &str, message: &str) {
        self.errors_total = self.errors_total.saturating_add(1);
        if self.errors.len() < MAX_TASK_ERRORS {
            if self.private {
                self.errors.push((String::new(), PRIVATE_ERROR.to_string()));
            } else {
                self.errors.push((path.to_string(), message.to_string()));
            }
        }
        self.dirty = true;
    }

    /// Enters a terminal state; later calls are ignored.
    pub(crate) fn finish(
        &mut self,
        state: TaskState,
        message: Option<String>,
        result: Option<Value>,
        now_ms: i64,
    ) {
        if self.state.is_finished() || !state.is_finished() {
            return;
        }
        self.state = state;
        if self.private {
            self.message = match state {
                TaskState::Failed => Some(PRIVATE_FAILED.to_string()),
                TaskState::Canceled => Some("Abgebrochen".to_string()),
                _ => None,
            };
        } else if message.is_some() {
            self.message = message;
        }
        self.result = result;
        self.finished_ms = Some(now_ms);
        self.rate_bps = 0;
        self.dirty = true;
    }

    pub(crate) fn snapshot(&self) -> Value {
        let mut errors: Vec<Value> = self
            .errors
            .iter()
            .map(|(path, message)| json!({ "path": path, "message": message }))
            .collect();
        let hidden = self.errors_total.saturating_sub(self.errors.len() as u64);
        if hidden > 0 {
            errors.push(json!({ "path": "", "message": format!("… und {hidden} weitere Fehler") }));
        }
        let mut snapshot = json!({
            "id": self.id,
            "kind": self.kind,
            "title": self.title,
            "state": self.state.as_str(),
            "doneBytes": self.done_bytes,
            "totalBytes": self.total_bytes,
            "doneItems": self.done_items,
            "totalItems": self.total_items,
            "rateBps": self.rate_bps,
            "message": self.message,
            "limiter": self.limiter,
            "limiterText": self.limiter_text,
            "errors": errors,
            "result": self.result,
            "startedMs": self.started_ms,
            "finishedMs": self.finished_ms,
        });
        if let (Some(bytes), Some(map)) = (self.allocated_bytes, snapshot.as_object_mut()) {
            map.insert("allocatedBytes".into(), json!(bytes));
        }
        snapshot
    }
}

/// All tasks of this process run, oldest first.
pub(crate) struct TaskTable {
    records: Vec<TaskRecord>,
    prefix: String,
    next: u64,
    urgent_seq: u64,
}

impl TaskTable {
    /// `run_tag` keeps ids unique across process restarts.
    pub(crate) fn new(run_tag: i64) -> Self {
        Self {
            records: Vec::new(),
            prefix: format!("t{:x}", run_tag.max(0)),
            next: 0,
            urgent_seq: 0,
        }
    }

    pub(crate) fn create(
        &mut self,
        kind: &str,
        title: String,
        cancel: Arc<AtomicBool>,
        now_ms: i64,
    ) -> String {
        self.next = self.next.saturating_add(1);
        self.urgent_seq = self.urgent_seq.saturating_add(1);
        let id = format!("{}-{}", self.prefix, self.next);
        self.records.push(TaskRecord {
            id: id.clone(),
            kind: kind.to_string(),
            title,
            state: TaskState::Queued,
            done_bytes: 0,
            total_bytes: 0,
            done_items: 0,
            total_items: 0,
            rate_bps: 0,
            message: None,
            limiter: "none".to_string(),
            limiter_text: None,
            allocated_bytes: None,
            errors: Vec::new(),
            errors_total: 0,
            result: None,
            started_ms: now_ms,
            finished_ms: None,
            cancel,
            dirty: true,
            last_emit: None,
            rate_sample: None,
            private: false,
        });
        self.trim_finished();
        id
    }

    pub(crate) fn get(&self, id: &str) -> Option<&TaskRecord> {
        self.records.iter().find(|record| record.id == id)
    }

    pub(crate) fn get_mut(&mut self, id: &str) -> Option<&mut TaskRecord> {
        self.records.iter_mut().find(|record| record.id == id)
    }

    pub(crate) fn snapshots(&self) -> Vec<Value> {
        self.records.iter().map(TaskRecord::snapshot).collect()
    }

    /// Removes finished tasks whose terminal snapshot was already delivered;
    /// with `ids`, only those of them (other pages may still show the rest).
    pub(crate) fn clear_finished(&mut self, ids: Option<&[String]>) {
        self.records.retain(|record| {
            !record.state.is_finished()
                || record.dirty
                || ids.is_some_and(|ids| !ids.contains(&record.id))
        });
    }

    /// Requests cancellation; false when the id is unknown.
    pub(crate) fn cancel(&self, id: &str) -> bool {
        match self.get(id) {
            Some(record) => {
                record.cancel.store(true, Ordering::Release);
                true
            }
            None => false,
        }
    }

    pub(crate) fn cancel_all(&self, kind: Option<&str>) {
        for record in &self.records {
            if !record.state.is_finished() && kind.is_none_or(|kind| record.kind == kind) {
                record.cancel.store(true, Ordering::Release);
            }
        }
    }

    /// Snapshots that are due now and the time the next pending one is due.
    pub(crate) fn take_due(&mut self, now: Instant, max: usize) -> (Vec<Value>, Option<Instant>) {
        let mut due = Vec::new();
        let mut next: Option<Instant> = None;
        for record in self.records.iter_mut().filter(|record| record.dirty) {
            let ready_at = match record.last_emit {
                Some(last) if !record.state.is_finished() => last + EMIT_INTERVAL,
                _ => now,
            };
            if ready_at <= now && due.len() < max {
                due.push(json!({ "type": "task", "task": record.snapshot() }));
                record.dirty = false;
                record.last_emit = Some(now);
            } else {
                let at = ready_at.max(now);
                next = Some(next.map_or(at, |current| current.min(at)));
            }
        }
        (due, next)
    }

    /// Earliest instant at which a dirty task becomes deliverable, plus the
    /// count of immediately deliverable terminal/unemitted tasks.
    pub(crate) fn wake_summary(&self, now: Instant) -> (u64, usize, Option<Instant>) {
        let mut immediate = 0usize;
        let mut next: Option<Instant> = None;
        for record in self.records.iter().filter(|record| record.dirty) {
            let ready_at = match record.last_emit {
                Some(last) if !record.state.is_finished() => (last + EMIT_INTERVAL).max(now),
                _ => {
                    immediate += 1;
                    now
                }
            };
            next = Some(next.map_or(ready_at, |current| current.min(ready_at)));
        }
        (self.urgent_seq, immediate, next)
    }

    fn trim_finished(&mut self) {
        let finished = self
            .records
            .iter()
            .filter(|record| record.state.is_finished())
            .count();
        let mut excess = finished.saturating_sub(MAX_FINISHED_TASKS);
        if excess == 0 {
            return;
        }
        self.records.retain(|record| {
            if excess > 0 && record.state.is_finished() && !record.dirty {
                excess -= 1;
                false
            } else {
                true
            }
        });
    }
}

#[cfg(test)]
mod private_tests {
    use super::*;

    /// U31 S2: a task that touches a vault names no file in its message,
    /// its error entries or its failure text.
    #[test]
    fn vault_task_android_private_task_shows_no_names() {
        let mut table = TaskTable::new(1);
        let id = table.create(
            "transfer",
            "Kopieren → Tresor Privat".into(),
            Arc::default(),
            0,
        );
        let record = table.get_mut(&id).unwrap();
        record.set_message("Geheim.txt");
        record.set_private();
        record.set_message("Bericht 2026.pdf");
        record.push_error(
            "/Ordner/Bericht 2026.pdf",
            "Bericht 2026.pdf: Zugriff verweigert",
        );
        record.finish(
            TaskState::Failed,
            Some("Bericht 2026.pdf existiert".into()),
            None,
            5,
        );
        let text = record.snapshot().to_string();
        assert!(
            !text.contains("Bericht") && !text.contains("Geheim"),
            "{text}"
        );
        assert_eq!(record.snapshot()["message"], PRIVATE_FAILED);
        assert_eq!(record.snapshot()["errors"][0]["message"], PRIVATE_ERROR);
        assert_eq!(record.snapshot()["title"], "Kopieren → Tresor Privat");
        // Other tasks keep their texts.
        let other = table.create("transfer", "Kopieren".into(), Arc::default(), 0);
        let record = table.get_mut(&other).unwrap();
        record.set_message("Urlaub.jpg");
        assert_eq!(record.snapshot()["message"], "Urlaub.jpg");
    }

    /// The storage analysis task carries its occupied bytes; other tasks
    /// keep their snapshot without the key.
    #[test]
    fn belegt_task_analysis_task_reports_allocated_bytes() {
        let mut table = TaskTable::new(1);
        let id = table.create("analyze", "Analyse".into(), Arc::default(), 0);
        let record = table.get_mut(&id).expect("task");
        assert!(record.snapshot().get("allocatedBytes").is_none());
        record.set_allocated(4096);
        assert_eq!(record.snapshot()["allocatedBytes"], 4096);
    }
}
