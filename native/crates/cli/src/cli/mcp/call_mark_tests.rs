//! D22: without MCP tasks, the hook of a Claude Code call waits for the job
//! the call left running and reports its end once.
use super::{attach, valid_id, wait_in, withdraw};
use crate::cli::mcp::jobs::{JobEnd, JobKind, JobRegistry, JobStatus};
use serde_json::json;
use std::time::Duration;

fn completed(code: i64) -> JobEnd {
    JobEnd {
        status: JobStatus::Completed,
        result: json!({"exit_code": code}),
        error: None,
    }
}

#[test]
fn mcp_task_job_hook_reports_the_end_of_a_job_its_call_left_running() {
    let sessions = tempfile::tempdir().unwrap();
    let session = sessions.path().join("4242-18f");
    std::fs::create_dir_all(&session).unwrap();
    let jobs = JobRegistry::new(&session);

    // The hook blocks while the job runs and wakes with its end.
    let running = jobs
        .create(JobKind::Shell, "sleep".into(), &["stdout", "stderr"])
        .unwrap();
    attach(&session, "toolu_01Running", &running);
    let root = sessions.path().to_path_buf();
    let waiter = std::thread::spawn(move || wait_in(&root, "toolu_01Running"));
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !waiter.is_finished(),
        "the hook returned before the job ended"
    );
    running.finish(completed(3));
    let notice = waiter.join().unwrap().expect("a notice for the ended job");
    assert!(
        notice.contains(&format!(
            "shell job {} ended: completed, exit code 3",
            running.id
        )),
        "{notice}"
    );
    assert!(notice.contains("job_status"), "{notice}");
    // Read once: the marks are gone.
    assert_eq!(wait_in(sessions.path(), "toolu_01Running"), None);

    // A job that ended before its mark existed reports at once.
    let quick = jobs.create(JobKind::Exec, "x".into(), &["stdout"]).unwrap();
    quick.finish(completed(0));
    attach(&session, "toolu_01Quick", &quick);
    let notice = wait_in(sessions.path(), "toolu_01Quick").unwrap();
    assert!(notice.contains("exec job"), "{notice}");

    // The call's own answer carried the end: silent, also when the job ended
    // while the call waited for it or before the call was marked.
    let answered = jobs
        .create(JobKind::Shell, "w".into(), &["stdout"])
        .unwrap();
    attach(&session, "toolu_01Answered", &answered);
    answered.finish(completed(0));
    withdraw(&answered);
    assert_eq!(wait_in(sessions.path(), "toolu_01Answered"), None);
    let early = jobs.create(JobKind::Exec, "v".into(), &["stdout"]).unwrap();
    early.finish(completed(0));
    attach(&session, "toolu_01Early", &early);
    withdraw(&early);
    assert_eq!(wait_in(sessions.path(), "toolu_01Early"), None);
    let calls = session.join("calls");
    assert!(
        !calls.join("toolu_01Answered.end").exists() && !calls.join("toolu_01Early.lock").exists(),
        "withdrawn marks leave no files"
    );

    // An end the model already read (answer, job_status, job_cancel) stays
    // silent, also for a hook that already waits.
    let read = jobs
        .create(JobKind::Shell, "y".into(), &["stdout"])
        .unwrap();
    attach(&session, "toolu_01Read", &read);
    let root = sessions.path().to_path_buf();
    let waiter = std::thread::spawn(move || wait_in(&root, "toolu_01Read"));
    std::thread::sleep(Duration::from_millis(300));
    withdraw(&read);
    assert_eq!(waiter.join().unwrap(), None);
    read.finish(completed(0));
    assert_eq!(wait_in(sessions.path(), "toolu_01Read"), None);

    // The server ended without the job's end: the result is lost.
    let ended_session = sessions.path().join("4243-190");
    std::fs::create_dir_all(&ended_session).unwrap();
    let other = JobRegistry::new(&ended_session);
    let lost = other
        .create(JobKind::Shell, "z".into(), &["stdout"])
        .unwrap();
    let lost_id = lost.id.clone();
    attach(&ended_session, "toolu_01Lost", &lost);
    drop(lost);
    drop(other);
    let notice = wait_in(sessions.path(), "toolu_01Lost").unwrap();
    assert!(
        notice.contains(&format!("job {lost_id} ended before")),
        "{notice}"
    );

    // Unknown calls and ids that cannot name a file stay silent.
    assert_eq!(wait_in(sessions.path(), "toolu_01Unknown"), None);
    assert!(!valid_id("../x") && !valid_id("a.b") && !valid_id(""));
    assert!(valid_id("toolu_01AbC-9"));
}
