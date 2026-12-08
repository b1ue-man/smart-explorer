//! Tor 2 R1-B-08: a device paired again keeps its device ID with a new key;
//! a file it signed with the new key counts although an older contact with
//! the same device ID comes first. Pure keys and files; nothing is written.
use super::*;

const PROJECT: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn project_sync_task_signature_of_any_contact_of_the_sender_counts() {
    let (hub, member, stranger) = test_keys();
    let payload = serde_json::json!({"seq": 3});
    let file = seal(
        &member,
        PROJECT,
        FileKind::MemberState,
        "dev-hub",
        3,
        10,
        &payload,
    )
    .unwrap();
    // The hub knows `dev-x` twice: an outdated key first, the current second.
    let paired_again = StaticKeys::new(
        "dev-hub",
        iroh::SecretKey::from_bytes(&[1; 32]),
        vec![
            ("dev-x".into(), stranger.public().to_owned()),
            ("dev-x".into(), member.public().to_owned()),
        ],
    );
    let read: serde_json::Value = open(
        &paired_again,
        &file,
        PROJECT,
        FileKind::MemberState,
        "dev-x",
    )
    .unwrap();
    assert_eq!(read, payload);
    // Only the outdated key: refused; the usual single contact: accepted.
    let outdated = StaticKeys::new(
        "dev-hub",
        iroh::SecretKey::from_bytes(&[1; 32]),
        vec![("dev-x".into(), stranger.public().to_owned())],
    );
    let refused =
        open::<serde_json::Value>(&outdated, &file, PROJECT, FileKind::MemberState, "dev-x");
    assert_eq!(refused.unwrap_err(), "Signatur ungültig");
    let accepted = open::<serde_json::Value>(&hub, &file, PROJECT, FileKind::MemberState, "dev-x");
    assert_eq!(accepted.unwrap(), payload);
}
