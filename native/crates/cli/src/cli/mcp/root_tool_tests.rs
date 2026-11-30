//! The route `root set` reports for a Share peer.
use super::peer_route;
use crate::share::{PeerOpenTarget, ShareRouteSnapshot};
use serde_json::json;

fn connection(id: &str, protocol: &str) -> serde_json::Value {
    json!({
        "connectionId": id,
        "protocol": protocol,
        "generation": 1,
        "revision": 1,
        "pauseEpoch": 0,
        "state": "direct",
        "label": "Direkt",
        "pathClass": "direct",
        "applicationAllowed": true,
        "reason": "",
        "remoteGuarantee": "",
    })
}

#[test]
fn mcp_root_task_route_names_each_protocol_and_counts_equal_connections() {
    let snapshot: ShareRouteSnapshot = serde_json::from_value(json!({
        "peers": [{
            "deviceId": "d1",
            "publicKey": "k1",
            "contactId": "c1",
            "connections": [
                connection("a", "smart-explorer/share-exec/3"),
                connection("b", "smart-explorer/share-screen/1"),
                connection("c", "smart-explorer/share-exec/3"),
                connection("d", "smart-explorer/share-fs/3"),
            ],
            "measurements": [],
        }],
    }))
    .expect("route snapshot");
    let peer = PeerOpenTarget::Direct {
        contact_id: "c1".into(),
    };
    let entry = |protocol: &str, count: usize| {
        json!({
            "protocol": protocol,
            "label": "Direkt",
            "state": "direct",
            "path": "direct",
            "connections": count,
        })
    };
    assert_eq!(
        peer_route(&peer, Some(&snapshot)),
        json!([
            entry("smart-explorer/share-exec/3", 2),
            entry("smart-explorer/share-screen/1", 1),
            entry("smart-explorer/share-fs/3", 1),
        ])
    );
    let other = PeerOpenTarget::Direct {
        contact_id: "c2".into(),
    };
    assert_eq!(peer_route(&other, Some(&snapshot)), json!([]));
    assert_eq!(peer_route(&peer, None), serde_json::Value::Null);
}
