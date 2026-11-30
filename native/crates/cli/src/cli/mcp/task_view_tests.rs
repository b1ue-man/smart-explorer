//! User 2026-11-30: a `shell` or `exec` run continues in the background as
//! an MCP task; `tasks/get` reports it running, then gives the call's answer.
use super::{get_in, job_of, task_id};
use crate::cli::mcp::jobs::{JobEnd, JobKind, JobRegistry, JobStatus};
use crate::masks::MaskSet;
use rmcp::model::TaskStatus;
use serde_json::json;

#[test]
fn mcp_task_background_run_is_a_task_until_its_answer() {
    let folder = tempfile::tempdir().unwrap();
    let jobs = JobRegistry::new(folder.path());
    let job = jobs
        .create(
            JobKind::Shell,
            "sleep 5 && echo done".into(),
            &["stdout", "stderr"],
        )
        .unwrap();
    let tag = "4242-18f";
    let id = task_id(tag, &job);
    assert_eq!(id, format!("4242-18f.{}", job.id));
    assert!(id.len() <= 128 && id.chars().all(|c| c.is_ascii_graphic()));
    let masks = MaskSet::empty();
    let running = get_in(&jobs, tag, &masks, &id).unwrap();
    assert_eq!(running.task.task.status, TaskStatus::Working);
    assert_eq!(running.task.task.task_id, id);
    assert_eq!(running.task.task.poll_interval_ms, Some(2_000));
    assert_eq!(running.task.task.ttl_ms, None);
    assert!(running.task.task.status_message.is_some());
    job.append("stdout", b"done\n").unwrap();
    job.finish(JobEnd {
        status: JobStatus::Completed,
        result: json!({"exit_code": 0}),
        error: None,
    });
    let done = get_in(&jobs, tag, &masks, &id).unwrap();
    assert_eq!(done.task.task.status, TaskStatus::Completed);
    let wire = serde_json::to_value(&done).unwrap();
    let result = &wire["result"];
    assert_eq!(result["isError"], false, "{wire}");
    assert_eq!(result["structuredContent"]["exit_code"], 0, "{wire}");
    assert_eq!(result["structuredContent"]["status"], "completed", "{wire}");
    assert!(
        result["structuredContent"].to_string().contains("done"),
        "{wire}"
    );
    // The private mark of a masked answer never leaves the server.
    assert!(result.get("_meta").is_none(), "{wire}");
    // Another server's task id or an unknown job is no task of this one.
    for other in [
        format!("1-1.{}", job.id),
        format!("{tag}.j999"),
        job.id.clone(),
    ] {
        assert!(job_of(&jobs, tag, &other).is_err(), "{other}");
    }
}
