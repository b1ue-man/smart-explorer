use super::*;
use crate::share::connection_rights::FolderChoice;
use crate::share::{
    DirectGrant, ExecGrant, ExportAccess, RoomMemberAdmission, RoomPolicy, RoomProfile,
    ShareExportConfig, ShareStatus,
};

#[test]
fn partner_task_widen_needs_writable_export() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("work");
    std::fs::create_dir(&path).unwrap();
    let place = path.to_str().unwrap();
    let partner = Peer {
        device: DeviceRef {
            device_id: "g".into(),
            label: "G".into(),
        },
        key: "pk-g".into(),
        relation: Relation::Direct,
    };
    let mut p = ShareProfiles::default();
    let root = |path: &Path, access| {
        SharedRoot::new("Export", path.to_string_lossy().into_owned()).with_access(access)
    };
    let access = |p: &ShareProfiles| rights(p, &partner, place);
    p.direct_grants.push(DirectGrant {
        device_id: "g".into(),
        device_name: "G".into(),
        public_key: "pk-g".into(),
        fingerprint: "fp".into(),
        node_id: "node".into(),
        state: DirectGrantState::Accepted,
        updated_at: 1,
        exec: ExecGrant::default(),
        write: true,
    });
    let child = root(&path.join("sub"), ExportAccess::ReadWrite);
    p.default_direct_exports.roots = vec![child];
    assert_eq!(access(&p), Rights::None);
    p.default_direct_exports
        .roots
        .push(root(dir.path(), ExportAccess::ReadOnly));
    assert_eq!(access(&p), Rights::Read);
    p.default_direct_exports.roots = vec![root(&path, ExportAccess::ReadWrite)];
    p.direct_grants[0].write = false;
    assert_eq!(access(&p), Rights::Read);
    p.direct_grants[0].write = true;
    assert_eq!(access(&p), Rights::Write);
    for other in [
        "sftp://host/data",
        "share://direct/third/a",
        "@work:/a",
        "//server/share",
    ] {
        assert_eq!(rights(&p, &partner, other), Rights::None);
    }
    p.direct_grants[0].state = DirectGrantState::Reconfirm;
    assert_eq!(access(&p), Rights::None);
    p.direct_grants[0].state = DirectGrantState::Accepted;
    p.default_direct_exports
        .set_device_folders("g", "pk-g", &FolderChoice::None)
        .unwrap();
    assert_eq!(access(&p), Rights::None);
    let mut policy = RoomPolicy::new_room();
    policy.members_may_write = true;
    p.rooms.push(RoomProfile {
        id: "local".into(),
        room_id: "room".into(),
        name: "Room".into(),
        auto_join: true,
        last_seen: None,
        status: ShareStatus::default(),
        members: vec![],
        policy,
        exports: ShareExportConfig {
            roots: vec![root(dir.path(), ExportAccess::ReadWrite)],
            ..Default::default()
        },
    });
    assert_eq!(access(&p), Rights::None);
    p.rooms[0].members.push(
        serde_json::from_value(serde_json::json!({
            "device_id":"g","device_name":"G","fingerprint":"fp","public_key":"pk-g",
            "node_id":"n","candidates":[],"last_seen":null
        }))
        .unwrap(),
    );
    assert_eq!(access(&p), Rights::Write);
    p.rooms[0].auto_join = false;
    assert_eq!(access(&p), Rights::None);
    p.rooms[0].auto_join = true;
    p.rooms[0].members[0].blocked = true;
    assert_eq!(access(&p), Rights::None);
    p.rooms[0].members[0].blocked = false;
    p.rooms[0].members[0].relation.admission = RoomMemberAdmission::Pending;
    assert_eq!(access(&p), Rights::None);
}
