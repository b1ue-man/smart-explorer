//! Platform-neutral unit tests for project protection modes, matching,
//! canonical duplicate checks, and target-bound confirmation digests (plan M6,
//! Tor 2 T2-05, T2-11, T2-14, T2-15, T2-18).
use crate::project::core::protect::{
    binding_fingerprint, change_auth_fingerprint, change_auth_fingerprint_pair, glob_could_overlap,
    is_weakening_or_rebinding, lexical_overlaps, lexical_within, validate_doc,
    validate_owner_account, validate_protected_path, AccessReach, ProtectedProjectEntry,
    ProtectedProjectsDoc, PROTECTED_SCHEMA,
};
use crate::project::core::types::{ProjectProtection, ProjectRecord, Role};

const ID_1: &str = "0123456789abcdef0123456789abc001";
const ID_2: &str = "0123456789abcdef0123456789abc002";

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

    // Canonical kebab-case labels round-trip through parse (Tor 2 T2-15).
    for (mode, label) in [
        (ProjectProtection::Off, "off"),
        (ProjectProtection::SeOnly, "se-only"),
        (ProjectProtection::GhostOnly, "ghost-only"),
        (ProjectProtection::Strict, "strict"),
    ] {
        assert_eq!(mode.label(), label);
        assert_eq!(ProjectProtection::parse(mode.label()).unwrap(), mode);
    }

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
        "id": ID_1,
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

    // validate_doc rejects wrong schema, duplicate roots (case-folded on Windows),
    // AND canonical/cross-form duplicates (Tor 2 T2-11).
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

    let mut alias_a = entry("/work/link", ProjectProtection::GhostOnly, None, None);
    alias_a.canonical_root = Some("/work/real".into());
    let mut alias_b = entry("/work/other-link", ProjectProtection::Strict, None, None);
    alias_b.canonical_root = Some("/work/real".into());
    let dup_canon = ProtectedProjectsDoc {
        schema: PROTECTED_SCHEMA,
        projects: vec![alias_a, alias_b],
    };
    assert!(validate_doc(&dup_canon, false).is_err());

    let mut cross_a = entry("/work/alias", ProjectProtection::GhostOnly, None, None);
    cross_a.canonical_root = Some("/work/target".into());
    let cross_b = entry("/work/target", ProjectProtection::Strict, None, None);
    let dup_cross = ProtectedProjectsDoc {
        schema: PROTECTED_SCHEMA,
        projects: vec![cross_a, cross_b],
    };
    assert!(validate_doc(&dup_cross, false).is_err());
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

    // On Unix (`fold_case == false`), literal backslash is part of a filename, NOT a separator (Tor 2 T2-14).
    assert!(!lexical_within(r"/arbeit/P\sub", "/arbeit/P", false));
    assert!(lexical_within(r"/arbeit/P\sub/x", r"/arbeit/P\sub", false));
    assert!(lexical_within(r"C:\Arbeit\P\sub", r"C:/Arbeit/P", true));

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
        Some(ID_1),
        Some("uid:1000"),
    );
    let target_a = entry(
        "/work/P",
        ProjectProtection::SeOnly,
        Some(ID_1),
        Some("uid:1000"),
    );
    let target_rebind = entry(
        "/work/P",
        ProjectProtection::Strict,
        Some(ID_2),
        Some("uid:1000"),
    );
    let stronger = entry(
        "/work/P",
        ProjectProtection::Strict,
        Some(ID_1),
        Some("uid:1000"),
    );
    let se_old = entry(
        "/work/P",
        ProjectProtection::SeOnly,
        Some(ID_1),
        Some("uid:1000"),
    );
    let unbound = entry("/work/P", ProjectProtection::Strict, None, None);

    // Strengthening same binding does not weaken.
    assert!(!is_weakening_or_rebinding(
        Some(&se_old),
        Some(&stronger),
        false
    ));
    assert!(!is_weakening_or_rebinding(None, Some(&old), false));

    // Downgrade, removal, same-mode rebinding, AND `None -> Some` binding
    // (pure-blocking -> view-granting) ALL count as weakening/rebinding (Tor 2 T2-05)!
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
    assert!(is_weakening_or_rebinding(Some(&unbound), Some(&old), false));

    // Target-bound confirmation digest (plan R2-F & Tor 2 T2-05):
    let old_fp = binding_fingerprint(Some(&old));
    let digest_a = change_auth_fingerprint("upsert", Some(&old), Some(&target_a));
    let digest_b = change_auth_fingerprint("remove", Some(&old), None);
    let digest_rebind = change_auth_fingerprint("upsert", Some(&old), Some(&target_rebind));
    let digest_pair = change_auth_fingerprint_pair(
        "local_protect",
        Some(&old),
        Some(&target_a),
        "upsert",
        Some(&old),
        Some(&target_a),
    );
    assert_ne!(digest_a, old_fp);
    assert_ne!(digest_b, old_fp);
    assert_ne!(digest_a, digest_b);
    assert_ne!(digest_a, digest_rebind);
    assert_ne!(digest_pair, digest_a);
    assert_eq!(digest_a.len(), 16);
    assert_eq!(digest_pair.len(), 16);
}
