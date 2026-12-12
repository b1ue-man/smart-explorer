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

/// The pair key of a setup whose two place digests are known; `None` when
/// one is missing (no hold then, C6 „Kein Digest“).
pub fn known_pair(a: Option<&str>, b: Option<&str>) -> Option<(String, String)> {
    Some(pair_key(a?, b?))
}

/// The setup that holds the setup `own` (coordinator device ID, job ID)
/// with pair `own_pair` at rest: among `others` with the same pair the
/// winner, when it is not `own` (C6). Every device that knows both setups
/// computes the same answer (P-06).
pub fn holder<'a>(
    own: (&'a str, &'a str),
    own_pair: Option<&(String, String)>,
    others: impl IntoIterator<Item = ((&'a str, &'a str), Option<&'a (String, String)>)>,
) -> Option<(&'a str, &'a str)> {
    let own_pair = own_pair?;
    let best = others
        .into_iter()
        .filter(|(key, pair)| *key != own && *pair == Some(own_pair))
        .map(|(key, _)| key)
        .fold(own, winner);
    (best != own).then_some(best)
}
