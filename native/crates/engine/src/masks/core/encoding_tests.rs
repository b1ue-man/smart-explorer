//! Masking in every encoding (plan E, R1): UTF-16LE/BE with BOM and by the
//! NUL pattern, Windows-1252, OEM and ANSI code pages (as tables the OS
//! adapter reports), JSON escapes in both cases, surrogate pairs, double
//! escaping, the byte round trip and unchanged UTF-8.
use std::sync::Arc;

use super::admin;
use super::doc::StoreDoc;
use super::encodings::{Codepage, Encodings};
use super::layout::{Endian, Layout};
use super::mask_set::{MaskSet, MemoryAllocator};
use super::model::{Actor, NewEntry, Tolerance, UnmaskError};

/// A set over `entries` that reads `codepages` besides Windows-1252, with
/// fixed placeholders (random ones off, plan 2026-11-29 D10).
pub(super) fn set_with(entries: Vec<NewEntry>, codepages: Vec<Codepage>) -> Arc<MaskSet> {
    let mut doc = StoreDoc::new();
    doc.random_placeholders = false;
    let list = admin::create_list(&mut doc, "Klienten").unwrap();
    admin::add_entries(&mut doc, Actor::Cli, list, entries).unwrap();
    let allocator = Arc::new(MemoryAllocator::new(doc.clone()));
    let encodings = Arc::new(Encodings::with_system(codepages));
    Arc::new(MaskSet::build_with(&doc, Some(allocator), encodings).unwrap())
}

/// A stand-in for OEM code page 850 (the bytes the tests use).
pub(super) fn cp850() -> Codepage {
    let mut table = [None; 256];
    for (byte, slot) in table.iter_mut().enumerate().take(0x80) {
        *slot = char::from_u32(byte as u32);
    }
    for (byte, c) in [
        (0x81, 'ü'),
        (0x84, 'ä'),
        (0x8E, 'Ä'),
        (0x94, 'ö'),
        (0x99, 'Ö'),
        (0x9A, 'Ü'),
        (0xE1, 'ß'),
    ] {
        table[byte] = Some(c);
    }
    Codepage::single(850, table)
}

/// A stand-in for the double-byte ANSI code page 932 (Shift-JIS) with the
/// pairs of „亜細亜“.
fn cp932() -> Codepage {
    let mut single = [None; 256];
    for (byte, slot) in single.iter_mut().enumerate().take(0x80) {
        *slot = char::from_u32(byte as u32);
    }
    let mut lead = [false; 256];
    lead[0x88] = true;
    lead[0x8D] = true;
    let mut pairs = vec![None; 256 * 256];
    pairs[0x88 * 256 + 0x9F] = Some('亜');
    pairs[0x8D * 256 + 0xD7] = Some('細');
    Codepage::double(932, single, lead, pairs).unwrap()
}

pub(super) fn le(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    Endian::Le.encode(text, &mut out);
    out
}

fn be(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    Endian::Be.encode(text, &mut out);
    out
}

pub(super) fn entries() -> Vec<NewEntry> {
    vec![
        NewEntry::literal("Müller").with_label("Name"),
        NewEntry::regex(r"\b\d{3}-\d{4}\b").with_label("Akte"),
        NewEntry::fuzzy("Schweinsbraten", Tolerance::Medium).with_label("Speise"),
    ]
}

#[test]
fn mask_encoding_task_utf16_with_bom_masks_every_entry_kind_in_utf16() {
    let text = "\u{FEFF}Herr Müller, Akte 123-4567, isst Weinbraten.\r\n";
    let expected = "\u{FEFF}Herr ⟦Name-1⟧, Akte ⟦Akte-1⟧, isst ⟦Speise-1.1⟧.\r\n";
    let encoders: [(fn(&str) -> Vec<u8>, Endian); 2] = [(le, Endian::Le), (be, Endian::Be)];
    for (encode, endian) in encoders {
        let set = set_with(entries(), Vec::new());
        let bytes = encode(text);
        let masked = set.mask_bytes(&bytes);
        assert_eq!(masked, encode(expected), "{endian:?}");
        assert_eq!(set.unmask_bytes(&masked).unwrap(), bytes, "{endian:?}");
        // The placeholders mean the same values in text inputs.
        assert_eq!(
            set.unmask("⟦Name-1⟧ ⟦Speise-1.1⟧ ⟦Akte-1⟧").unwrap(),
            "Müller Weinbraten 123-4567"
        );
    }
}

#[test]
fn mask_encoding_task_utf16_without_bom_is_found_by_its_nul_pattern() {
    let set = set_with(entries(), Vec::new());
    let bytes = [
        "UTF-8 Kopf Müller\n".as_bytes(),
        &le("Herr Müller und Schwein Braten\n")[..],
        "Ende Müller".as_bytes(),
    ]
    .concat();
    let expected = [
        "UTF-8 Kopf ⟦Name-1⟧\n".as_bytes(),
        &le("Herr ⟦Name-1⟧ und ⟦Speise-1.1⟧\n")[..],
        "Ende ⟦Name-1⟧".as_bytes(),
    ]
    .concat();
    let masked = set.mask_bytes(&bytes);
    assert_eq!(masked, expected);
    assert_eq!(set.unmask_bytes(&masked).unwrap(), bytes);
    // Big endian without BOM after other bytes reads like little endian
    // shifted by one byte; the alternate reading still masks the value at
    // the end of the run, and nothing of either value stays.
    let set = set_with(entries(), Vec::new());
    let bytes = [&b"> "[..], &be("Müller zahlt Müller")[..], &b" <"[..]].concat();
    let masked = set.mask_bytes(&bytes);
    for leak in [be("Müller"), be("ller"), le("ller")] {
        assert!(memchr::memmem::find(&masked, &leak).is_none(), "{masked:?}");
    }
    assert_eq!(set.unmask_bytes(&masked).unwrap(), bytes);
    // After a BOM big endian is clean.
    let bytes = be("\u{FEFF}Müller zahlt Müller");
    let masked = set.mask_bytes(&bytes);
    assert_eq!(masked, be("\u{FEFF}⟦Name-1⟧ zahlt ⟦Name-1⟧"));
}

#[test]
fn mask_encoding_task_layout_detects_regions_and_their_byte_order() {
    let span = |layout: &Layout| {
        assert_eq!(layout.regions.len(), 1, "{layout:?}");
        let region = layout.regions[0];
        (region.start, region.end, region.endian)
    };
    // Ł and ź (above U+00FF) at the edges and inside stay in the region.
    let bytes = [&b"abc\n"[..], &le("Łódź und Köln")[..], &b"xyz"[..]].concat();
    let layout = Layout::detect(&bytes, None, Endian::Le);
    assert_eq!(span(&layout), (4, 4 + 26, Endian::Le));
    // The bytes fit both byte orders: the preferred one is chosen, the
    // other kept as the alternate.
    let bytes = [&b"--"[..], &be("Straße 5")[..], &b"--"[..]].concat();
    let layout = Layout::detect(&bytes, None, Endian::Le);
    assert_eq!(span(&layout), (1, 17, Endian::Le));
    let alternate = layout.alternates[0];
    assert_eq!(
        (alternate.start, alternate.end, alternate.endian),
        (2, 18, Endian::Be)
    );
    let layout = Layout::detect(&bytes, None, Endian::Be);
    assert_eq!(span(&layout), (2, 18, Endian::Be));
    // A BOM makes the whole buffer one region.
    let layout = Layout::detect(&be("\u{FEFF}日本"), Some(Endian::Be), Endian::Le);
    assert_eq!(span(&layout), (0, 6, Endian::Be));
    // Plain UTF-8, also with a NUL, has no region.
    assert!(Layout::detect("Grüße\0aus Köln".as_bytes(), None, Endian::Le).is_empty());
}

#[test]
fn mask_encoding_task_windows_1252_masks_literal_fuzzy_and_regex() {
    let set = set_with(
        vec![
            NewEntry::literal("Müller").with_label("Name"),
            NewEntry::fuzzy("Müllerstraße", Tolerance::Medium).with_label("Ort"),
            NewEntry::regex(r"Größe \d+").with_label("Mass"),
        ],
        Vec::new(),
    );
    let bytes = b"Herr M\xfcller zahlt 5 \x80 in der M\xfcller-Stra\xdfe, Gr\xf6\xdfe 42.\n";
    let masked = set.mask_bytes(bytes);
    let expected = [
        &b"Herr "[..],
        "⟦Name-1.1⟧".as_bytes(),
        &b" zahlt 5 \x80 in der "[..],
        "⟦Ort-1.1⟧".as_bytes(),
        &b", "[..],
        "⟦Mass-1⟧".as_bytes(),
        &b".\n"[..],
    ]
    .concat();
    assert_eq!(masked, expected);
    assert_eq!(set.unmask_bytes(&masked).unwrap(), bytes);
    // The variant is the Windows-1252 spelling: only bytes can take it.
    assert_eq!(
        set.unmask("⟦Name-1.1⟧"),
        Err(UnmaskError::NotText("⟦Name-1.1⟧".into()))
    );
    assert_eq!(set.unmask("⟦Name-1⟧").unwrap(), "Müller");
}

#[test]
fn mask_encoding_task_oem_and_ansi_codepages_of_the_system_are_read() {
    let set = set_with(
        vec![
            NewEntry::literal("Müller").with_label("Name"),
            NewEntry::literal("亜細亜").with_label("Firma"),
        ],
        vec![cp850(), cp932()],
    );
    assert_eq!(set.codepage_ids(), vec![1252, 850, 932]);
    let bytes =
        b" Verzeichnis von C:\\Benutzer\\M\x81ller\r\nFirma \x88\x9f\x8d\xd7\x88\x9f GmbH\r\n";
    let masked = set.mask_bytes(bytes);
    let expected = [
        &b" Verzeichnis von C:\\Benutzer\\"[..],
        "⟦Name-1.1⟧".as_bytes(),
        &b"\r\nFirma "[..],
        "⟦Firma-1.1⟧".as_bytes(),
        &b" GmbH\r\n"[..],
    ]
    .concat();
    assert_eq!(masked, expected);
    assert_eq!(set.unmask_bytes(&masked).unwrap(), bytes);
    // Without the code page the OEM spelling is not read as „Müller“.
    let plain = set_with(
        vec![NewEntry::literal("Müller").with_label("Name")],
        Vec::new(),
    );
    assert_eq!(plain.mask_bytes(b"M\x81ller"), b"M\x81ller");
}

#[test]
fn mask_encoding_task_json_unicode_escapes_in_both_cases_are_masked() {
    let set = set_with(
        vec![
            NewEntry::literal("Müller").with_label("Name"),
            NewEntry::literal("O'Brien & <Co>").with_label("Firma"),
            NewEntry::literal("Team 🚀 Nord").with_label("Team"),
        ],
        Vec::new(),
    );
    let samples = [
        // Python json.dumps with ensure_ascii, System.Text.Json (upper case).
        r#"{"name": "M\u00fcller", "n2": "M\u00FCller"}"#,
        // PowerShell ConvertTo-Json escapes < > & '.
        r#"{"firma":"O\u0027Brien \u0026 \u003cCo\u003e"}"#,
        // Surrogate pairs, lower and upper case.
        r#"["Team \ud83d\ude80 Nord", "Team \uD83D\uDE80 Nord"]"#,
        // JSON inside JSON: escaped twice.
        r#"{"out":"{\"name\":\"M\\u00fcller\",\"t\":\"Team \\ud83d\\ude80 Nord\"}"}"#,
    ];
    for sample in samples {
        let masked = set.mask(sample);
        let text = masked.as_str();
        for leak in ["M\\u00", "Brien", "\\u003cCo", "Nord", "ller"] {
            assert!(!text.contains(leak), "{sample}: {text}");
        }
        assert!(text.contains("⟦"), "{sample}: {text}");
        assert_eq!(set.unmask(text).unwrap(), sample);
        let bytes = set.mask_bytes(sample.as_bytes());
        assert_eq!(bytes, text.as_bytes(), "{sample}");
        assert_eq!(set.unmask_bytes(&bytes).unwrap(), sample.as_bytes());
    }
    // In UTF-16 the escaped form gets a UTF-16 placeholder; its text is the
    // spelling of the first sample, so it keeps that variant.
    let bytes = le("\u{FEFF}{\"name\":\"M\\u00fcller\"}");
    let masked = set.mask_bytes(&bytes);
    assert_eq!(masked, le("\u{FEFF}{\"name\":\"⟦Name-1.1⟧\"}"));
    assert_eq!(set.unmask_bytes(&masked).unwrap(), bytes);
}

#[test]
fn mask_encoding_task_fuzzy_entries_stay_fuzzy_over_json_line_endings() {
    let set = set_with(
        vec![
            NewEntry::fuzzy("Schweinsbraten", Tolerance::Medium).with_label("Speise"),
            NewEntry::fuzzy(
                "Schweinsbraten",
                Tolerance::Custom {
                    trim: 3,
                    inner_tenths: 0,
                },
            )
            .with_label("Karte"),
        ],
        Vec::new(),
    );
    let json = r#"{"menu":"Schweins-\nbraten, Schwein\r\nBraten, Weinsbraten"}"#;
    let masked = set.mask(json);
    let text = masked.as_str();
    assert!(!text.to_lowercase().contains("braten"), "{text}");
    // A JSON line ending is no line of the output: no line ending inside.
    assert_eq!(text.lines().count(), 1, "{text}");
    assert_eq!(set.unmask(text).unwrap(), json);
    let bytes = set.mask_bytes(json.as_bytes());
    assert_eq!(set.unmask_bytes(&bytes).unwrap(), json.as_bytes());
}

#[test]
fn mask_encoding_task_multi_line_utf16_hits_keep_the_line_count() {
    let set = set_with(
        vec![NewEntry::regex(r"Musterweg \d+\r?\n\d{5} \w+").with_label("Adresse")],
        Vec::new(),
    );
    let text = "\u{FEFF}Zeile 1\nMusterweg 5\r\n12345 Stadt\nZeile 4\n";
    let masked = set.mask_bytes(&le(text));
    assert_eq!(masked, le("\u{FEFF}Zeile 1\n⟦Adresse-1\r\n⟧\nZeile 4\n"));
    assert_eq!(set.unmask_bytes(&masked).unwrap(), le(text));
}

#[test]
fn mask_encoding_task_utf16_brackets_of_the_original_are_restored() {
    let set = set_with(entries(), Vec::new());
    let text = "\u{FEFF}a ⟦Name-1⟧ b ⟦⟦ c ⟦ Müller ⟦";
    let bytes = le(text);
    let masked = set.mask_bytes(&bytes);
    assert_eq!(masked, le("\u{FEFF}a ⟦⟦Name-1⟧ b ⟦⟦⟦⟦ c ⟦⟦ ⟦Name-1⟧ ⟦⟦"));
    assert_eq!(set.unmask_bytes(&masked).unwrap(), bytes);
    // A placeholder the agent writes in UTF-16 is restored in UTF-16; an
    // unknown one is refused.
    let input = le("Brief an ⟦Name-1⟧");
    assert_eq!(set.unmask_bytes(&input).unwrap(), le("Brief an Müller"));
    assert_eq!(
        set.unmask_bytes(&le("⟦Name-9⟧")),
        Err(UnmaskError::Unknown("⟦Name-9⟧".into()))
    );
}

#[test]
fn mask_encoding_task_round_trip_restores_the_found_bytes_exactly() {
    let set = set_with(entries(), vec![cp850()]);
    let samples: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"M\xfcller M\x81ller M\xc3\xbcller".to_vec(),
        le("\u{FEFF}Müller ⟦ 123-4567 Weinsbraten"),
        be("\u{FEFF}Müller ⟦⟦ Schwein Braten"),
        [
            &b"x"[..],
            &le("Müller und Müller")[..],
            "⟦ Müller".as_bytes(),
        ]
        .concat(),
        br#"{"a":"M\u00fcller","b":"M\\u00FCller\n"}"#.to_vec(),
        b"\xe6'\x27\xe6\x00\xff\xfeM\x00".to_vec(),
        "Müller'找到了⟦".as_bytes().to_vec(),
    ];
    for sample in samples {
        let masked = set.mask_bytes(&sample);
        assert_eq!(set.unmask_bytes(&masked).unwrap(), sample, "{sample:?}");
        for leak in [
            b"M\xfcller".to_vec(),
            b"M\x81ller".to_vec(),
            "Müller".as_bytes().to_vec(),
            le("Müller"),
            be("Müller"),
        ] {
            assert!(
                memchr::memmem::find(&masked, &leak).is_none(),
                "{sample:?} -> {masked:?}"
            );
        }
    }
}

#[test]
fn mask_encoding_task_utf8_without_hits_stays_byte_identical() {
    let set = set_with(entries(), vec![cp850(), cp932()]);
    let long = "x".repeat(200_000);
    let samples: [&[u8]; 7] = [
        "Grüße aus Köln – „Zitat“ … €".as_bytes(),
        "Zitat: '找到了' und 日本語".as_bytes(),
        r#"{"pfad":"C:\\new\\temp","t":"\u00e4\u00F6"}"#.as_bytes(),
        "Nul\0im Text\0".as_bytes(),
        "Caf\u{e6}'s Haus".as_bytes(),
        b"",
        long.as_bytes(),
    ];
    for sample in samples {
        assert_eq!(
            set.mask_bytes(sample),
            sample,
            "{:?}",
            String::from_utf8_lossy(sample)
        );
    }
    // A byte buffer of another encoding without hits stays unchanged too.
    for sample in [
        b"Caf\xe6's Haus".to_vec(),
        b"Gr\xfc\xdfe".to_vec(),
        le("\u{FEFF}Grüße"),
    ] {
        assert_eq!(set.mask_bytes(&sample), sample);
    }
    // Without an active list nothing changes at all.
    let empty = MaskSet::empty();
    assert_eq!(empty.mask_bytes(&le("Müller")), le("Müller"));
}
