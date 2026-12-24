use super::*;
use std::sync::Arc;

#[test]
fn sync_conflict_task_mobile_exposes_variants_and_disables_ambiguous_merge() {
    use crate::bisync::{DuplicateConflict, FileVariant};
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().to_string_lossy().replace('\\', "/");
    let variant = |id: &str, content: &[u8]| FileVariant {
        id: Some(id.into()), content_size: content.len() as u64,
        content_md5: format!("{:x}", md5::compute(content)),
        signature: Sig { size: content.len() as u64, mtime_ms: 123, hash: 1 },
    };
    let a = variant("a", b"A");
    let b = variant("b1", b"B");
    let context = PairContext {
        a: Arc::new(crate::vfs::LocalBackend::new(&root)), root_a: root.clone(),
        b: Arc::new(crate::vfs::LocalBackend::new(&root)), root_b: root.clone(), pair: root.clone(),
    };
    store_run(&root, context, vec![Conflict { rel: "Notebook/.obsidian/appearance.json".into(),
        a: Some(a.signature), b: Some(b.signature),
        duplicates: Some(DuplicateConflict { a: vec![a], b: vec![b, variant("b2", b"C")] }),
    }]);
    let result = conflicts(&json!({"id": root})).unwrap();
    let item = &result["items"][0];
    assert_eq!(item["a"]["needsVariantChoice"], false);
    assert_eq!(item["b"]["needsVariantChoice"], true);
    assert_eq!(item["b"]["variants"][1]["id"], "b2");
    assert_eq!(item["b"]["variants"][1]["checksum"], format!("{:x}", md5::compute(b"C")));
    assert_eq!(item["b"]["variants"][1]["size"], 1);
    assert_eq!(item["text"], false);
    forget(&root);
    assert_eq!(side(None, None, true)["exists"], false);
}

#[test]
fn review_r2_4_004_sync_conflicts_drop_backend_handles_and_purge_vault_or_endpoint() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path().to_string_lossy().replace('\\', "/");
    let backend_a: BackendHandle = Arc::new(crate::vfs::LocalBackend::new(&root));
    let backend_b: BackendHandle = Arc::new(crate::vfs::LocalBackend::new(&root));
    let job_id = format!("job-r2-4-004-{root}");
    let sig = Sig { size: 4, mtime_ms: 100, hash: 7 };

    store_run(
        &job_id,
        PairContext {
            a: backend_a.clone(),
            root_a: root.clone(),
            b: backend_b.clone(),
            root_b: root.clone(),
            pair: format!("pair-{job_id}"),
        },
        vec![Conflict {
            rel: "doc.txt".into(),
            a: Some(sig),
            b: None,
            duplicates: None,
        }],
    );
    assert_eq!(
        Arc::strong_count(&backend_a),
        1,
        "CONFLICTS must not retain live BackendHandle A"
    );
    assert_eq!(
        Arc::strong_count(&backend_b),
        1,
        "CONFLICTS must not retain live BackendHandle B"
    );
    assert_eq!(conflicts(&json!({ "id": job_id })).unwrap()["available"], true);

    // An empty follow-up run removes the job's stale conflict context completely.
    store_run(
        &job_id,
        PairContext {
            a: backend_a.clone(),
            root_a: root.clone(),
            b: backend_b.clone(),
            root_b: root.clone(),
            pair: format!("pair-{job_id}"),
        },
        Vec::new(),
    );
    assert_eq!(conflicts(&json!({ "id": job_id })).unwrap()["available"], false);

    // Vault lock and endpoint removal purge only matching conflict entries.
    let site = "fedcba9876543210fedcba9876543210";
    let vault_job_id = format!("vault-{job_id}");
    let mut vault_job = SyncJob::new(
        "Tresor-Sync".into(),
        format!("vault://{site}/A"),
        root.clone(),
    );
    vault_job.id = vault_job_id.clone();
    vault_job.vault_site_a = site.into();
    let pair = PairContext {
        a: backend_a.clone(),
        root_a: "/A".into(),
        b: backend_b.clone(),
        root_b: root.clone(),
        pair: format!("pair-{vault_job_id}"),
    };
    store_recorded_run_for_job(
        &vault_job,
        &pair,
        vec![Conflict { rel: "secret.txt".into(), a: Some(sig), b: None, duplicates: None }],
        None,
    );
    let remote_job_id = format!("sftp-{job_id}");
    let mut remote_job = SyncJob::new(
        "SFTP-Sync".into(),
        "sftp://u@nas.local:22/work".into(),
        root.clone(),
    );
    remote_job.id = remote_job_id.clone();
    store_recorded_run_for_job(
        &remote_job,
        &pair,
        vec![Conflict { rel: "remote.txt".into(), a: Some(sig), b: None, duplicates: None }],
        None,
    );
    assert_eq!(conflicts(&json!({ "id": vault_job_id })).unwrap()["available"], true);
    assert_eq!(conflicts(&json!({ "id": remote_job_id })).unwrap()["available"], true);

    forget_vault_site(site);
    assert_eq!(conflicts(&json!({ "id": vault_job_id })).unwrap()["available"], false);
    assert_eq!(conflicts(&json!({ "id": remote_job_id })).unwrap()["available"], true);

    forget_matching(&|loc| loc.starts_with("sftp://u@nas.local:22"));
    assert_eq!(conflicts(&json!({ "id": remote_job_id })).unwrap()["available"], false);
}
