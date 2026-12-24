use super::{JobControl, JobEnd, JobKind, JobRegistry, JobStatus};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct Flag(AtomicBool);

impl JobControl for Flag {
    fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    fn progress(&self) -> Value {
        json!({"done": 1})
    }
}

#[test]
fn mcp_task_jobs_keep_output_and_apply_early_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let registry = JobRegistry::new(dir.path());
    let job = registry
        .create(JobKind::Exec, "exec test".into(), &["stdout", "stderr"])
        .unwrap();
    assert_eq!(job.id, "j1");
    job.append("stdout", b"out").unwrap();
    assert_eq!(job.summary_value()["stdout_bytes"], 3);
    // A cancel before the worker installed its control reaches it later.
    job.cancel();
    let flag = Arc::new(Flag(AtomicBool::new(false)));
    job.set_control(flag.clone());
    assert!(flag.0.load(Ordering::SeqCst));
    assert_eq!(job.summary_value()["progress"]["done"], 1);
    job.finish(JobEnd {
        status: JobStatus::Cancelled,
        result: json!({"exit_code": 130}),
        error: None,
    });
    let value = job.summary_value();
    assert_eq!(value["status"], "cancelled");
    assert_eq!(value["exit_code"], 130);
    assert!(registry.get("j1").is_some());
    assert!(registry.get("x1").is_none());
    assert!(registry.cancel_running().is_empty());
}

#[test]
fn m8_failed_start_releases_job_and_late_cancel_is_inert() {
    let dir = tempfile::tempdir().unwrap();
    let jobs = JobRegistry::new(dir.path());
    let job = jobs.create(JobKind::Exec, "ssh".into(), &[]).unwrap();
    let flag = Arc::new(Flag(AtomicBool::new(false)));
    job.set_control(flag.clone());
    job.start_failed("stdin".into());
    assert!(flag.0.swap(false, Ordering::SeqCst));
    assert_eq!(job.end().unwrap().status, JobStatus::Failed);
    assert!(job.operation.lock().unwrap().is_none());
    assert!(jobs.cancel_running().is_empty());
    job.cancel();
    job.set_control(flag.clone());
    assert!(!flag.0.load(Ordering::SeqCst));
}
