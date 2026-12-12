use super::*;
use serde::Deserialize;
use serde_json::{json, Value};

#[test]
fn partner_task_share_side_realtime_is_push() {
    let host = FsHostFeatures::host();
    assert_eq!(signal_mode(host), Some(ChangeSignalMode::Push));
    let old = serde_json::from_value(json!({"export_access_v1": true})).unwrap();
    assert_eq!(signal_mode(old), None);
}

#[test]
fn partner_task_watch_poll_wire_compatibility() {
    let path = "/Docs";
    let old_wire = json!({"op": "watch_export", "path": path});
    let req = watch_request(path.into(), Duration::ZERO);
    assert_eq!(req.poll_secs, None);
    assert_eq!(wire(req), old_wire);
    let FsRequest::WatchExport(legacy) = serde_json::from_value(old_wire).unwrap() else {
        panic!("legacy WatchExport did not decode");
    };
    assert_eq!(legacy, watch_request(path.into(), Duration::ZERO));

    let req = watch_request(path.into(), Duration::from_secs(41));
    assert_eq!(req.poll_secs, Some(41));
    let new_wire = wire(req.clone());
    assert_eq!(new_wire, json!({"op": "watch_export", "path": path, "poll_secs": 41}));
    let FsRequest::WatchExport(decoded) = serde_json::from_value(new_wire.clone()).unwrap() else {
        panic!("polling WatchExport did not decode");
    };
    assert_eq!(decoded, req);

    #[derive(Deserialize)]
    #[serde(tag = "op", rename_all = "snake_case")]
    enum OldRequest {
        WatchExport { path: String },
    }
    let OldRequest::WatchExport { path: decoded_path } = serde_json::from_value(new_wire).unwrap();
    assert_eq!(decoded_path, path);
}

fn wire(request: FsWatch) -> Value {
    serde_json::to_value(FsRequest::WatchExport(request)).unwrap()
}
