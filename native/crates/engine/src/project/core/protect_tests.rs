//! Platform-neutral unit tests for project protection modes, matching,
//! weakening authorization, and registry mutations (plan M6).
use crate::project::core::protect::{
    binding_fingerprint, change_auth_fingerprint, glob_could_overlap, is_weakening_or_rebinding,
    lexical_overlaps, lexical_within, validate_doc, validate_owner_account,
    validate_protected_path, AccessReach, ProtectedProjectEntry, ProtectedProjectsDoc,
    PROTECTED_SCHEMA,
};
use crate::project::core::types::{ProjectProtection, ProjectRecord, Role};
use crate::project::os::protect_registry::{apply_doc_mutation, RegistryAction, WeakeningAuth};

fn entry(
    root: &str,
    mode: ProjectProtection,
    id: Option<&str>,
    owner: Option<&str>,
) -> ProtectedProjectEntry {
    ProtectedProjectEntry {
        root: root.into(),
        canonical_root: Some(root.into()),
        mode,
        name: Some("Demo".into()),
        project_id: id.map(str::to_string),
        owner_account: owner.map(str::to_string),
    }
}

#[test]
fn project_protect_task_modes_ordering_parsing_and_record_defaults() {
    assert!(ProjectProtection::Off < ProjectProtection::SeOnly);
    assert!(ProjectProtection::SeOnly < ProjectProtection::GhostOnly);
    assert!(ProjectProtection::GhostOnly < ProjectProtection::Strict);
    assert!(!ProjectProtection::Off.is_active());
    assert!(ProjectProtection::SeOnly.is_active());
    assert!(!ProjectProtection::SeOnly.requires_view());
    assert!(ProjectProtection::GhostOnly.requires_view());
    assert!(ProjectProtection::Strict.blocks_host_read());
    assert!(!ProjectProtection::GhostOnly.blocks_host_read());

    for (raw, expected) in [
        ("off", ProjectProtection::Off),
        ("se-only", ProjectProtection::SeOnly),
        ("se_only", ProjectProtection::SeOnly),
        ("ghost-only", ProjectProtection::GhostOnly),
        ("ghost_only", ProjectProtection::GhostOnly),
        ("strict", ProjectProtection::Strict),
    ] {
        assert_eq!(ProjectProtection::parse(raw).unwrap(), expected);
    }
    assert!(ProjectProtection::parse("unknown").is_err());

    // Deserializing a legacy ProjectRecord JSON without `protection` defaults to Off.
    let legacy = serde_json::json!({
        "id": "p1",
        "name": "Legacy",
        "role": "hub",
        "root": "/work/legacy",
        "hub_device_id": "dev-1",
        "members": [],
        "shared": null,
        "work": { "state": "idle" }
    });
    let mut rec: ProjectRecord = serde_json::from_value(legacy).unwrap();
    assert_eq!(rec.protection, ProjectProtection::Off);
    let mut other = rec.clone();
    assert!(rec.structural_eq(&other));
    other.protection = ProjectProtection::GhostOnly;
    assert!(rec.structural_eq(&other));
    rec.root = "/work/other".into();
    assert!(!rec.structural_eq(&other));

    // Owner account & path validators.
    assert!(validate_owner_account("uid:1000").is_ok());
    assert!(validate_owner_account("sid:S-1-5-21-100-200-1001").is_ok());
    assert!(validate_owner_account("root").is_err());
    assert!(validate_owner_account("uid:abc").is_err());
    assert!(validate_owner_account("sid:S-2-1").is_err());
    assert!(validate_protected_path("/work/demo").is_ok());
    assert!(validate_protected_path(r"C:\Work\Demo").is_ok());
    assert!(validate_protected_path("relative/path").is_err());
    assert!(validate_protected_path("/work/../escape").is_err());

    // validate_doc rejects wrong schema and duplicate roots (case-folded on Windows).
    let bad_schema = ProtectedProjectsDoc {
        schema: PROTECTED_SCHEMA + 1,
        projects: vec![],
    };
    assert!(validate_doc(&bad_schema, false).is_err());
    let dup = ProtectedProjectsDoc {
        schema: PROTECTED_SCHEMA,
        projects: vec![
            entry(r"C:\Work\Demo", ProjectProtection::GhostOnly, None, None),
            entry(r"c:\work\demo\", ProjectProtection::Strict, None, None),
        ],
    };
    assert!(validate_doc(&dup, true).is_err());
    let _ = Role::Hub;
}

#[test]
fn project_protect_task_lexical_overlap_reach_and_glob_matching() {
    assert!(lexical_within("/arbeit/P/src/a.rs", "/arbeit/P", false));
    assert!(!lexical_within("/arbeit/P2/src/a.rs", "/arbeit/P", false));
    assert!(lexical_within(
        r"c:\arbeit\p\src\a.rs",
        r"C:\Arbeit\P",
        true
    ));

    // Parent directory access: Entry does not hit child project, Tree DOES!
    assert!(!lexical_overlaps(
        "/arbeit",
        "/arbeit/P",
        AccessReach::Entry,
        false
    ));
    assert!(lexical_overlaps(
        "/arbeit",
        "/arbeit/P",
        AccessReach::Tree,
        false
    ));
    assert!(!lexical_overlaps(
        "/arbeit/N",
        "/arbeit/P",
        AccessReach::Tree,
        false
    ));
    assert!(lexical_overlaps(
        "/arbeit/P",
        "/arbeit/P",
        AccessReach::Entry,
        false
    ));

    // Glob overlap: `Creative*/src/a` hits `/work/CreativeToolsHub`, `/tmp/*.log` does not.
    assert!(glob_could_overlap(
        "/work/Creative*/src/a",
        "/work/CreativeToolsHub",
        AccessReach::Entry,
        false
    ));
    assert!(!glob_could_overlap(
        "/tmp/*.log",
        "/work/CreativeToolsHub",
        AccessReach::Entry,
        false
    ));
    assert!(!glob_could_overlap(
        "/work/Other*/a",
        "/work/CreativeToolsHub",
        AccessReach::Entry,
        false
    ));
    assert!(glob_could_overlap(
        "/work/*",
        "/work/CreativeToolsHub",
        AccessReach::Tree,
        false
    ));
}

#[test]
fn project_protect_task_weakening_and_target_bound_confirm_digest() {
    let old = entry(
        "/work/P",
        ProjectProtection::Strict,
        Some("proj-1"),
        Some("uid:1000"),
    );
    let target_a = entry(
        "/work/P",
        ProjectProtection::SeOnly,
        Some("proj-1"),
        Some("uid:1000"),
    );
    let target_rebind = entry(
        "/work/P",
        ProjectProtection::Strict,
        Some("proj-2"),
        Some("uid:1000"),
    );
    let stronger = entry(
        "/work/P",
        ProjectProtection::Strict,
        Some("proj-1"),
        Some("uid:1000"),
    );
    let se_old = entry(
        "/work/P",
        ProjectProtection::SeOnly,
        Some("proj-1"),
        Some("uid:1000"),
    );

    // Strengthening same binding does not weaken.
    assert!(!is_weakening_or_rebinding(
        Some(&se_old),
        Some(&stronger),
        false
    ));
    assert!(!is_weakening_or_rebinding(None, Some(&old), false));

    // Downgrade, removal, AND same-mode rebinding ALL count as weakening/rebinding!
    assert!(is_weakening_or_rebinding(
        Some(&old),
        Some(&target_a),
        false
    ));
    assert!(is_weakening_or_rebinding(Some(&old), None, false));
    assert!(is_weakening_or_rebinding(
        Some(&old),
        Some(&target_rebind),
        false
    ));

    // Target-bound confirmation digest (plan R2-F):
    // digest for Ziel A (`upsert -> se-only`) MUST NOT equal Ziel B (`remove -> None`)
    // OR bare old-binding fingerprint!
    let old_fp = binding_fingerprint(Some(&old));
    let digest_a = change_auth_fingerprint("upsert", Some(&old), Some(&target_a));
    let digest_b = change_auth_fingerprint("remove", Some(&old), None);
    let digest_rebind = change_auth_fingerprint("upsert", Some(&old), Some(&target_rebind));
    assert_ne!(digest_a, old_fp);
    assert_ne!(digest_b, old_fp);
    assert_ne!(digest_a, digest_b);
    assert_ne!(digest_a, digest_rebind);
    assert_eq!(digest_a.len(), 16);
}

#[test]
fn project_protect_task_apply_doc_mutation_lock_old_check_and_no_loss() {
    let mut doc = ProtectedProjectsDoc::default();
    let e1 = entry(
        "/work/P1",
        ProjectProtection::GhostOnly,
        Some("p1"),
        Some("uid:1000"),
    );
    let e2 = entry(
        "/work/P2",
        ProjectProtection::Strict,
        Some("p2"),
        Some("uid:1000"),
    );

    // Independent roots both persist cleanly without losing each other.
    apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(e1.clone()),
        &WeakeningAuth::default(),
        false,
    )
    .unwrap();
    apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(e2.clone()),
        &WeakeningAuth::default(),
        false,
    )
    .unwrap();
    assert_eq!(doc.projects.len(), 2);

    // Bare old-binding fingerprint rejected for weakening headless!
    let old_fp = binding_fingerprint(Some(&e2));
    let target_a = entry(
        "/work/P2",
        ProjectProtection::SeOnly,
        Some("p2"),
        Some("uid:1000"),
    );
    let bare_old_err = apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(target_a.clone()),
        &WeakeningAuth {
            expected_old_binding: Some(old_fp.clone()),
            confirm_change: Some(old_fp.clone()),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap_err();
    assert!(bare_old_err.contains("--confirm-change"), "{bare_old_err}");

    // Digest authorized for Ziel A (`upsert -> se-only`) MUST BE REJECTED for Ziel B (`remove`)!
    let digest_a = change_auth_fingerprint("upsert", Some(&e2), Some(&target_a));
    let wrong_target_err = apply_doc_mutation(
        &mut doc,
        &RegistryAction::Remove {
            root: "/work/P2".into(),
        },
        &WeakeningAuth {
            expected_old_binding: Some(old_fp.clone()),
            confirm_change: Some(digest_a.clone()),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap_err();
    assert!(
        wrong_target_err.contains("Zielzustand") || wrong_target_err.contains("--confirm-change"),
        "{wrong_target_err}"
    );

    // Same-mode rebinding with stale `expected_old_binding` MUST fail!
    let e2_rebound = entry(
        "/work/P2",
        ProjectProtection::Strict,
        Some("p2-other"),
        Some("uid:1000"),
    );
    let rebind_digest = change_auth_fingerprint("upsert", Some(&e2), Some(&e2_rebound));
    apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(e2_rebound.clone()),
        &WeakeningAuth {
            expected_old_binding: Some(old_fp.clone()),
            confirm_change: Some(rebind_digest),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap();
    // Concurrent caller still holding original `old_fp` is now rejected!
    let stale_err = apply_doc_mutation(
        &mut doc,
        &RegistryAction::Upsert(target_a),
        &WeakeningAuth {
            expected_old_binding: Some(old_fp),
            confirm_change: Some(digest_a),
            interactive_confirmed: false,
        },
        false,
    )
    .unwrap_err();
    assert!(stale_err.contains("zwischenzeitlich"), "{stale_err}");
    assert_eq!(doc.projects.len(), 2);
}
