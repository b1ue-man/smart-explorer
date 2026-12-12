//! No two setups for one folder pair (plan C6, V6): the place digest each
//! device forms for its own places, the unordered pair key and the winner
//! both devices compute alike (P-06).
use sha2::{Digest, Sha256};

/// SHA-256 of `<owner device ID>\n<normal form>` in 64 hex characters; the
/// normal form is the owner's (`partner::places::normal_form`).
pub fn place_digest(device_id: &str, normal_form: &str) -> String {
    Sha256::digest(format!("{device_id}\n{normal_form}").as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The unordered pair of two place digests.
pub fn pair_key(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_string(), b.to_string())
    } else {
        (b.to_string(), a.to_string())
    }
}

/// Of two setups with the same pair key, the one that runs: the smaller
/// (coordinator device ID, job ID) in byte order.
pub fn winner<'a>(x: (&'a str, &'a str), y: (&'a str, &'a str)) -> (&'a str, &'a str) {
    if (x.0.as_bytes(), x.1.as_bytes()) <= (y.0.as_bytes(), y.1.as_bytes()) {
        x
    } else {
        y
    }
}
