//! The stream masker in every encoding (plan E, R1): command output split
//! at any byte gives the same masked stream as masking it whole, in UTF-16
//! after a BOM and in a stream that mixes UTF-8, UTF-16 without BOM and
//! OEM/ANSI sections; nothing of a UTF-16 value shows before it is complete.
use std::sync::Arc;

use super::encoding_tests::{cp850, entries, le, set_with};
use super::mask_set::MaskSet;

fn stream_all(set: &Arc<MaskSet>, bytes: &[u8], chunk: usize) -> Vec<u8> {
    let mut stream = set.stream();
    let mut out = Vec::new();
    for piece in bytes.chunks(chunk) {
        out.extend(stream.push(piece));
    }
    out.extend(stream.flush());
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    memchr::memmem::find(haystack, needle).is_some()
}

#[test]
fn mask_encoding_task_stream_utf16_with_bom_over_chunk_boundaries_equals_whole() {
    let set = set_with(entries(), Vec::new());
    let mut text = String::from("\u{FEFF}");
    for index in 0..700 {
        text.push_str(&format!(
            "Zeile {index}: Herr Müller isst Schweins-\nbraten, Akte 123-{:04} ⟦x\r\n",
            index % 10_000
        ));
    }
    let bytes = le(&text);
    let whole = set.mask_bytes(&bytes);
    assert!(!contains(&whole, &le("Müller")));
    assert!(!contains(&whole, &le("braten")));
    assert_eq!(set.unmask_bytes(&whole).unwrap(), bytes);
    for chunk in [1usize, 3, 7, 4096, 70_000] {
        assert_eq!(stream_all(&set, &bytes, chunk), whole, "chunk {chunk}");
    }
}

#[test]
fn mask_encoding_task_stream_of_mixed_sections_masks_each_in_its_encoding() {
    let set = set_with(entries(), vec![cp850()]);
    let mut bytes = Vec::new();
    for index in 0..1200 {
        bytes.extend_from_slice(format!("UTF-8 {index}: Herr Müller\n").as_bytes());
        bytes.extend(le(&format!(
            "UTF-16 {index}: Herr Müller isst Weinbraten\r\n"
        )));
        bytes.extend_from_slice(format!("OEM {index}: Herr M").as_bytes());
        bytes.extend_from_slice(b"\x81ller\r\nANSI: Herr M\xfcller\r\n");
    }
    let whole = set.mask_bytes(&bytes);
    for leak in [
        "Müller".as_bytes().to_vec(),
        le("Müller"),
        le("Weinbraten"),
        b"M\x81ller".to_vec(),
        b"M\xfcller".to_vec(),
    ] {
        assert!(!contains(&whole, &leak), "{leak:?}");
    }
    assert!(contains(&whole, &le("⟦Name-1⟧ isst ⟦Speise-1.1⟧")));
    assert_eq!(set.unmask_bytes(&whole).unwrap(), bytes);
    for chunk in [1usize, 5, 4096, 70_000] {
        assert_eq!(stream_all(&set, &bytes, chunk), whole, "chunk {chunk}");
    }
}

#[test]
fn mask_encoding_task_stream_never_emits_part_of_a_utf16_value() {
    let set = set_with(entries(), Vec::new());
    let mut stream = set.stream();
    let mut shown = Vec::new();
    for piece in [le("\u{FEFF}Herr Mü"), le("ller"), le(" isst")] {
        shown.extend(stream.push(&piece));
        assert!(!contains(&shown, &le("Mü")), "{shown:?}");
    }
    shown.extend(stream.flush());
    assert_eq!(shown, le("\u{FEFF}Herr ⟦Name-1⟧ isst"));
}
