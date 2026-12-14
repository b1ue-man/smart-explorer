//! The production presentation ledger accepts only a sent current identity.
use super::*;

#[test]
fn batches_task_b6_presentation_requires_sent_current_gop() {
    let cases: [(&str, fn()); 2] = [
        (
            "batches_task_b6_presentation_requires_sent_current_gop",
            batches_task_b6_presentation_requires_sent_current_gop_case,
        ),
        (
            "batches_task_b6_presentation_invalidation_requires_new_reference",
            batches_task_b6_presentation_invalidation_requires_new_reference,
        ),
    ];
    for (case, check) in cases {
        std::panic::catch_unwind(check).unwrap_or_else(|_| panic!("{case}"));
    }
}

fn batches_task_b6_presentation_requires_sent_current_gop_case() {
    let mut reference = ReferencePresentation::new();
    assert!(!reference.presented(7, 1));
    reference.sent(7, 1, false);
    assert!(!reference.presented(7, 1));
    reference.sent(7, 1, true);
    assert!(!reference.ready);
    assert!(!reference.presented(8, 1));
    assert!(!reference.presented(7, 2));
    assert!(!reference.ready);
    assert!(reference.presented(7, 1));
    assert!(reference.ready);

    // A new group of the same reference keeps input bound (review
    // 2026-11-19, E1); only its own receipts count from now on.
    reference.restart_group();
    assert!(reference.ready);
    assert_eq!(reference.floor, 1);
    assert!(!reference.presented(7, 1));
    reference.sent(8, 2, true);
    assert!(reference.ready);
    assert!(!reference.presented(7, 1));
    assert!(reference.presented(8, 2));
}

fn batches_task_b6_presentation_invalidation_requires_new_reference() {
    let mut reference = ReferencePresentation::new();
    reference.sent(7, 10, true);
    assert!(reference.presented(7, 10));
    reference.invalidate(11);
    assert!(!reference.ready);
    assert_eq!(reference.floor, 11);
    assert!(!reference.presented(7, 10));
    reference.sent(8, 10, true);
    assert!(!reference.presented(8, 10));
    reference.sent(9, 11, false);
    assert!(!reference.presented(9, 11));
    reference.sent(9, 11, true);
    assert!(!reference.ready);
    assert!(reference.presented(9, 11));
    assert!(reference.ready);
}

#[test]
fn batches_task_b6_presentation_history_evicts_old_receipts() {
    let mut reference = ReferencePresentation::new();
    reference.sent(3, 1, true);
    for frame in 2..=PRESENTATION_HISTORY as u64 + 1 {
        reference.sent(3, frame, false);
    }
    assert_eq!(reference.sent.len(), PRESENTATION_HISTORY);
    assert!(!reference.presented(3, 1));
    assert!(!reference.ready);
    assert!(reference.presented(3, PRESENTATION_HISTORY as u64 + 1));
    reference.invalidate(PRESENTATION_HISTORY as u64 + 2);
    assert!(reference.sent.is_empty());
    assert!(!reference.ready);
    assert!(!reference.presented(3, PRESENTATION_HISTORY as u64 + 1));
}

#[test]
fn batches_task_b6_pre_unlock_group_restart_accepts_same_reference_receipt() {
    let mut reference = ReferencePresentation::new();
    // Key frame of GOP 1 sent while input is still waiting for the first picture.
    reference.sent(1, 1, true);
    assert!(!reference.ready);
    // Carrier switch or direct-UDP loss starts a new group of the SAME reference.
    reference.restart_group();
    reference.sent(2, 2, true);
    assert!(!reference.ready);
    // In-flight presentation receipt for GOP 1 still unlocks this reference.
    assert!(reference.presented(1, 1));
    assert!(reference.ready);
    // Once unlocked, restart_group preserves the existing E1 rejection of old GOPs.
    reference.restart_group();
    assert!(!reference.presented(1, 1));
    assert!(!reference.presented(2, 2));
    // A real reference invalidation clears unlock candidates so old receipts cannot unlock.
    reference.invalidate(3);
    reference.sent(3, 3, true);
    reference.invalidate(4);
    assert!(!reference.presented(3, 3));
    assert!(!reference.ready);
}
