//! Random placeholders (plan docs/plaene/2026-11-29-namen-sperre-mcp D10):
//! fresh per hit and per output, restored from the session's memory only,
//! refused after their lifetime and after the memory bound dropped them,
//! and never an entry of the store's tables.
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::admin;
use super::doc::StoreDoc;
use super::mask_set::{MaskSet, MemoryAllocator};
use super::model::{Actor, NewEntry, RandomMode, UnmaskError};
use super::random::{RandomBook, LIFETIME, MAX_VALUE_BYTES};

/// A set with random placeholders for `Mustermann` (the general default)
/// and fixed ones for `Geheim`, over `book`.
fn random_set(book: Arc<RandomBook>) -> Arc<MaskSet> {
    let mut doc = StoreDoc::new();
    let list = admin::create_list(&mut doc, "Kunden").unwrap();
    admin::add_entries(
        &mut doc,
        Actor::Cli,
        list,
        vec![
            NewEntry::literal("Mustermann").with_label("Name"),
            NewEntry::literal("Geheim")
                .with_label("Akte")
                .with_random(RandomMode::Off),
        ],
    )
    .unwrap();
    let allocator = Arc::new(MemoryAllocator::new(doc.clone()));
    Arc::new(
        MaskSet::build(&doc, Some(allocator))
            .unwrap()
            .with_book(book),
    )
}

/// The random placeholders `⟦#xxxxxxxx⟧` of `text`.
fn tokens(text: &str) -> Vec<String> {
    text.match_indices("⟦#")
        .map(|(at, _)| {
            let end = at + text[at..].find('⟧').unwrap() + '⟧'.len_utf8();
            text[at..end].to_string()
        })
        .collect()
}

#[test]
fn masks_placeholder_task_every_hit_and_every_read_gets_a_new_placeholder() {
    let set = random_set(Arc::default());
    let content = "Kunde Mustermann\nKunde Mustermann\n";
    let first = set.mask(content).into_string();
    let second = set.mask(content).into_string();
    let mut all = tokens(&first);
    all.extend(tokens(&second));
    assert_eq!(all.len(), 4, "{first} {second}");
    assert_eq!(all.iter().collect::<HashSet<_>>().len(), 4, "{all:?}");
    assert!(!first.contains("Name") && !first.contains("Mustermann"));
    // Each placeholder of the session stands for its value.
    assert_eq!(set.unmask(&first).unwrap(), content);
    assert_eq!(
        set.unmask(&format!("{} neu", all[3])).unwrap(),
        "Mustermann neu"
    );
    // Only the fixed entry ever assigns a placeholder in the tables.
    assert_eq!(set.assigned_len(), 0);
    assert_eq!(
        set.mask("Geheim Mustermann").as_str().split(' ').next(),
        Some("⟦Akte-1⟧")
    );
    assert_eq!(set.assigned_len(), 1);
    // Another session (another book) holds none of them.
    let other = random_set(Arc::default());
    assert_eq!(
        other.unmask(&all[0]),
        Err(UnmaskError::Random(all[0].clone()))
    );
}

#[test]
fn masks_placeholder_task_random_placeholders_expire_and_yield_to_the_bound() {
    assert_eq!(MAX_VALUE_BYTES, 64 * 1024 * 1024);
    assert_eq!(LIFETIME, Duration::from_secs(3600));
    let start = Instant::now();
    let book = RandomBook::with_limits(10, Duration::from_secs(60));
    let a = book.issue_at(b"abcd".to_vec(), start);
    let b = book.issue_at(b"efgh".to_vec(), start + Duration::from_secs(10));
    assert_ne!(a, b);
    assert_eq!(book.value_of_at(&a, start).as_deref(), Some(&b"abcd"[..]));
    // The bound (10 bytes) drops the oldest first.
    let c = book.issue_at(b"ijkl".to_vec(), start + Duration::from_secs(20));
    assert_eq!(book.value_of_at(&a, start + Duration::from_secs(20)), None);
    assert!(book
        .value_of_at(&b, start + Duration::from_secs(20))
        .is_some());
    assert_eq!(book.len(), 2);
    // A placeholder expires its lifetime after it was shown.
    assert!(book
        .value_of_at(&b, start + Duration::from_secs(69))
        .is_some());
    assert_eq!(book.value_of_at(&b, start + Duration::from_secs(70)), None);
    assert!(book
        .value_of_at(&c, start + Duration::from_secs(79))
        .is_some());
    assert_eq!(book.value_of_at(&c, start + Duration::from_secs(80)), None);
    assert_eq!(book.len(), 0);
    // A value larger than the whole bound is shown but not kept.
    let huge = book.issue_at(vec![b'x'; 11], start + Duration::from_secs(90));
    assert_eq!(
        book.value_of_at(&huge, start + Duration::from_secs(90)),
        None
    );
    // Tokens never repeat within a session.
    let many: HashSet<String> = (0..10_000)
        .map(|_| book.issue_at(Vec::new(), start + Duration::from_secs(90)))
        .collect();
    assert_eq!(many.len(), 10_000);
    assert!(many.iter().all(|token| token.len() == 8
        && token
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())));
}
