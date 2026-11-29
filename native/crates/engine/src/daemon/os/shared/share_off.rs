//! The answer when the Share service does not run because no Share server is
//! set or automatic connecting is off. It names the way back, which the
//! command line lacked until 2026-11-29: after `se share worker stop` an agent
//! found only `se share worker refresh`, which keeps a disconnected service
//! off.
pub const SHARE_OFF: &str = "Share ist getrennt: kein Share-Server eingerichtet (`se share configure --server <Adresse>`) oder automatisches Verbinden aus („Trennen“ in der App, `se share worker stop`); `se share worker start` oder „Verbinden“ verbindet wieder";

/// [`SHARE_OFF`] for the English command line.
pub const SHARE_OFF_EN: &str = "Share is disconnected: no Share server is set (`se share configure --server <address>`) or automatic connecting is off (\"Trennen\" in the app, `se share worker stop`); `se share worker start` or \"Verbinden\" connects again";
