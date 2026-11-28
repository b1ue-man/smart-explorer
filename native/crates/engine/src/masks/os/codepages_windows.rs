//! Code pages of the running Windows system for the mask lists (plan E, R1):
//! the ANSI code page (`GetACP`, what programs without Unicode write to
//! files) and the OEM code page (`GetOEMCP`, what console programs write to
//! a pipe). Each becomes a typed table for `core::encodings` through
//! `MultiByteToWideChar` with `MB_ERR_INVALID_CHARS`, so a byte (or a lead
//! and trail byte) decodes exactly as Windows decodes it. Code pages with
//! more than two bytes per character (UTF-8 = 65001, GB18030 = 54936) get no
//! table: UTF-8 is read anyway, GB18030 is never an ANSI or OEM code page.
use windows_sys::Win32::Globalization::{
    GetACP, GetCPInfo, GetOEMCP, MultiByteToWideChar, CPINFO, MB_ERR_INVALID_CHARS,
};

use crate::masks::core::encodings::Codepage;

/// The ANSI and the OEM code page of this system (each once).
pub(crate) fn system_codepages() -> Vec<Codepage> {
    // SAFETY: both functions take no arguments and only read the system
    // locale.
    let ids = unsafe { [GetACP(), GetOEMCP()] };
    let mut out: Vec<Codepage> = Vec::new();
    for id in ids {
        if out.iter().any(|known| known.id == id) {
            continue;
        }
        if let Some(codepage) = table_of(id) {
            out.push(codepage);
        }
    }
    out
}

fn table_of(id: u32) -> Option<Codepage> {
    // SAFETY: CPINFO is plain data; GetCPInfo writes it and returns FALSE for
    // an unknown or unsupported code page.
    let mut info: CPINFO = unsafe { std::mem::zeroed() };
    if unsafe { GetCPInfo(id, &mut info) } == 0 {
        return None;
    }
    let mut single = [None; 256];
    for (byte, slot) in single.iter_mut().enumerate() {
        *slot = decode(id, &[byte as u8]);
    }
    // A code page that rejects MB_ERR_INVALID_CHARS (50220 … 50229, 57002 …
    // 57011, 65000, 42) or is no ASCII superset decodes nothing useful.
    if single[b'A' as usize] != Some('A') {
        return None;
    }
    match info.MaxCharSize {
        1 => Some(Codepage::single(id, single)),
        2 => {
            let mut lead = [false; 256];
            // LeadByte holds up to six ranges, ended by a pair of zeros.
            for range in info.LeadByte.chunks_exact(2) {
                if range[0] == 0 && range[1] == 0 {
                    break;
                }
                for byte in range[0]..=range[1] {
                    lead[byte as usize] = true;
                    single[byte as usize] = None;
                }
            }
            let mut pairs = vec![None; 256 * 256];
            for (first, is_lead) in lead.iter().enumerate() {
                if !is_lead {
                    continue;
                }
                for trail in 1..=255u8 {
                    pairs[first * 256 + trail as usize] = decode(id, &[first as u8, trail]);
                }
            }
            Codepage::double(id, single, lead, pairs)
        }
        _ => None,
    }
}

/// The one character `bytes` stand for in code page `id`, if they are
/// exactly one valid character there.
fn decode(id: u32, bytes: &[u8]) -> Option<char> {
    let mut wide = [0u16; 4];
    // SAFETY: the input pointer and length describe `bytes`, the output
    // pointer and capacity describe `wide`; the call writes at most
    // `wide.len()` units and returns how many (0 on failure).
    let written = unsafe {
        MultiByteToWideChar(
            id,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            bytes.len() as i32,
            wide.as_mut_ptr(),
            wide.len() as i32,
        )
    };
    let written = usize::try_from(written).ok().filter(|n| *n > 0)?;
    let mut chars = char::decode_utf16(wide[..written].iter().copied());
    let first = chars.next()?.ok()?;
    chars.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_encoding_task_windows_system_codepages_decode_like_windows() {
        let codepages = system_codepages();
        // SAFETY: as in `system_codepages`.
        let (ansi, oem) = unsafe { (GetACP(), GetOEMCP()) };
        for id in [ansi, oem] {
            if id == 65001 {
                continue;
            }
            assert!(
                codepages.iter().any(|codepage| codepage.id == id),
                "code page {id} has no table"
            );
        }
        for codepage in &codepages {
            let (c, width) = codepage.decode_at(b"A", 0);
            assert_eq!((c, width), ('A', 1), "code page {}", codepage.id);
        }
        // Windows-1252 through the system matches the built-in table on
        // every defined byte (0x81, 0x8D, 0x8F, 0x90, 0x9D are undefined).
        if let Some(system) = table_of(1252) {
            let builtin = Codepage::windows_1252();
            for byte in 0..=255u8 {
                if [0x81, 0x8D, 0x8F, 0x90, 0x9D].contains(&byte) {
                    continue;
                }
                let bytes = [byte];
                assert_eq!(
                    system.decode_at(&bytes, 0).0,
                    builtin.decode_at(&bytes, 0).0,
                    "byte {byte:#04x}"
                );
            }
        }
    }
}
