//! Share counterpart wire, feature gate and forward compatibility
//! (P-07, P-27, P-39).
use super::{
    framing, partner_commands, peer_partner,
    wire::{
        Ctrl, FsHostFeatures, FsPartnerUpdate, FsPartnerWatch, FsRequest, FsResponse,
        PartnerEvent, PartnerPayload, PartnerReply,
    },
};
use crate::partner::{
    PartnerAction, PartnerAnnouncement, PartnerCommand, PartnerResult, Relation, Side,
};
use serde_json::{json, Value};

fn update() -> FsPartnerUpdate {
    FsPartnerUpdate {
        path: "/Dokumente".into(),
        job_id: "job".into(),
        epoch: "a".repeat(32),
        seq: 2,
        record: Some(PartnerAnnouncement {
            coordinator_label: "Laptop".into(),
            relation: Relation::Room { room_id: "abc".into() },
            own_side: Side::B,
            own_place: "/Dokumente".into(),
            other: Default::default(),
            settings: "enabled=1".into(),
            has_commands: false,
            status: Default::default(),
            project: None,
            rights: Default::default(),
        }),
        results: vec![PartnerResult {
            request_id: "a".repeat(16),
            ok: true,
            message: String::new(),
        }],
    }
}

fn roundtrip(request: FsRequest) -> Value {
    assert!(!request.mutates_filesystem());
    let frame = Ctrl::Fs { req: request, lease: None };
    let expected = serde_json::to_value(&frame).unwrap();
    let mut newer = expected.clone();
    newer["req"]["later"] = json!(42);
    let raw = serde_json::to_vec(&newer).unwrap();
    assert!(raw.len() < framing::MAX_REQUEST_CTRL_FRAME);
    let decoded: Ctrl = serde_json::from_slice(&raw).unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), expected);
    expected["req"].clone()
}

#[test]
fn partner_task_wire_roundtrip_and_feature() {
    let old: FsHostFeatures = serde_json::from_value(json!({"watch_v1":true})).unwrap();
    assert!(!old.partner_setup_v1);
    assert!(serde_json::to_value(old).unwrap().get("partner_setup_v1").is_none());
    assert_eq!(
        peer_partner::require_support(old, "Alt").unwrap_err().to_string(),
        "Gegenstück nicht möglich: Alt hat eine Version ohne Gegenstücke"
    );
    let host = FsHostFeatures::host();
    assert!(host.partner_setup_v1 && host.names().contains(&"partner_setup_v1"));
    peer_partner::require_support(host, "Neu").unwrap();

    let (inline, extra) = peer_partner::payload(update()).unwrap();
    assert!(extra.is_none());
    let mut packet = roundtrip(FsRequest::PartnerUpdate(inline));
    assert_eq!(packet["op"], "partner_update");
    assert_eq!(packet["record"]["relation"]["room_id"], "abc");
    packet.as_object_mut().unwrap().remove("results");
    assert!(serde_json::from_value::<FsRequest>(packet.clone()).is_ok());
    packet.as_object_mut().unwrap().remove("record");
    assert!(serde_json::from_value::<FsRequest>(packet.clone()).is_err());
    packet["record"] = Value::Null;
    assert!(matches!(
        serde_json::from_value::<FsRequest>(packet).unwrap(),
        FsRequest::PartnerUpdate(PartnerPayload::Inline(data)) if data.record.is_none()
    ));
    let mut large = update();
    large.record.as_mut().unwrap().settings = "x".repeat(framing::MAX_REQUEST_CTRL_FRAME);
    let (header, bytes) = peer_partner::payload(large.clone()).unwrap();
    let header = roundtrip(FsRequest::PartnerUpdate(header));
    let body = bytes.unwrap();
    assert_eq!(header["update_bytes"], body.len());
    assert_eq!(serde_json::from_slice::<FsPartnerUpdate>(&body).unwrap(), large);
    assert_eq!(
        roundtrip(FsRequest::PartnerWatch(FsPartnerWatch {}))["op"],
        "partner_watch"
    );
    for reply in [
        FsResponse::PartnerUpdate(PartnerReply {
            held: false,
            digest: Some("d".repeat(64)),
            commands: vec![json!({"later":true})],
            refused: None,
        }),
        FsResponse::Partner { event: PartnerEvent::Ready },
        FsResponse::Partner { event: PartnerEvent::Alive },
        FsResponse::Partner { event: PartnerEvent::Commands {
            job_id: "job".into(), commands: vec![json!({"later":true})],
        }},
    ] {
        let expected = serde_json::to_value(reply).unwrap();
        let mut newer = expected.clone();
        newer["future"] = json!({});
        let decoded: FsResponse = serde_json::from_value(newer).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), expected);
    }
    let empty: FsResponse = serde_json::from_value(json!({"r":"partner_update"})).unwrap();
    assert!(matches!(empty, FsResponse::PartnerUpdate(reply) if reply == PartnerReply::default()));
}

#[test]
fn partner_task_wire_unknown_action_is_answered() {
    let future = json!({"request_id":"0123456789abcdef","action":{"kind":"later","mode":7}});
    let parsed: PartnerCommand = serde_json::from_value(future.clone()).unwrap();
    assert_eq!(parsed.action, PartnerAction::Unknown);
    let refused = partner_commands(vec![future], "Laptop").next().unwrap().unwrap_err();
    assert_eq!(refused.request_id, "0123456789abcdef");
    assert!(!refused.ok && refused.message.contains("nicht unterstützt"));
    let event: FsResponse = serde_json::from_value(json!({
        "r":"partner", "event":{"kind":"future_notice","extra":42}
    })).unwrap();
    assert!(peer_partner::notice(event).unwrap().is_none());
}

#[test]
fn partner_task_wire_unknown_nested_value_is_answered() {
    let response: FsResponse = serde_json::from_value(json!({
        "r":"partner_update", "commands":[
            {"request_id":"0000000000000001", "action":{"kind":"run","cause":"spaeter"}},
            {"request_id":"0000000000000002", "action":{"kind":"set_enabled","enabled":true}}
        ]
    })).unwrap();
    let FsResponse::PartnerUpdate(reply) = response else { panic!("missing reply") };
    let mut commands = partner_commands(reply.commands, "Laptop");
    let refused = commands.next().unwrap().unwrap_err();
    assert!(!refused.ok && refused.message.contains("nicht unterstützt"));
    assert_eq!(refused.request_id, "0000000000000001");
    let accepted = commands.next().unwrap().unwrap();
    assert_eq!(accepted.request_id, "0000000000000002");
    assert_eq!(accepted.action, PartnerAction::SetEnabled { enabled: true });
    assert!(commands.next().is_none());
}
