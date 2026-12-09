//! The signature rule of `resolve` (C5-11, A-55) on the text
//! [`signature_text`] records: a content hash formed by only one of the two
//! runs is no change; another hash, size or time, a file there now and
//! missing then (or the reverse) and a malformed text are (Tor 2 RS1-N-03).
use super::*;
use crate::vfs::Sig;

#[test]
fn project_sync_task_signature_rule_ignores_only_a_one_sided_hash() {
    let sig = |size, mtime_ms, hash| Sig {
        size,
        mtime_ms,
        hash,
    };
    let recorded = |sig: Sig| signature_text(Some(&sig));
    let hashed = sig(21, 1_700_000_000_123, 0xabc);
    let plain = sig(21, 1_700_000_000_123, 0);
    // The same text, and a hash in only one of the two runs.
    assert!(signature_unchanged(Some(&hashed), &recorded(hashed)));
    assert!(signature_unchanged(Some(&hashed), &recorded(plain)));
    assert!(signature_unchanged(Some(&plain), &recorded(hashed)));
    assert!(signature_unchanged(None, "-"));
    // Two different hashes, another size or another time.
    let other_hash = sig(21, 1_700_000_000_123, 0xabd);
    assert!(!signature_unchanged(Some(&hashed), &recorded(other_hash)));
    assert!(!signature_unchanged(
        Some(&plain),
        &recorded(sig(22, 1_700_000_000_123, 0))
    ));
    assert!(!signature_unchanged(
        Some(&plain),
        &recorded(sig(21, 1_700_000_000_124, 0))
    ));
    // A file there now and missing then, or the reverse.
    assert!(!signature_unchanged(Some(&plain), "-"));
    assert!(!signature_unchanged(None, &recorded(plain)));
    // A time before 1970 reads back; a malformed text is a change.
    assert!(signature_unchanged(
        Some(&sig(3, -5_000, 7)),
        &recorded(sig(3, -5_000, 0))
    ));
    for text in [
        "",
        "21",
        "21:1",
        "21:x:0",
        "21:1:zz",
        // Size and time as `plain`: only the unreadable part differs.
        "21:1700000000123:zz",
        "x:1700000000123:0",
    ] {
        assert!(!signature_unchanged(Some(&plain), text), "{text}");
    }
}
