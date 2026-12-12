//! Host-facing parts of two-sided sync setups: the counterparts on this
//! device (`store`), their commands and results (`outbox`), run and cancel
//! requests to the service (`run_requests`) and the normal form of a local
//! place (`places`). No platform branches: the path rules come from
//! `project` (`resolve_existing`, `fold_case`).
#[path = "shared/outbox.rs"]
pub mod outbox;
#[path = "shared/places.rs"]
pub mod places;
#[path = "shared/run_requests.rs"]
pub mod run_requests;
#[path = "shared/store.rs"]
pub mod store;

#[cfg(test)]
#[path = "shared/store_tests.rs"]
mod store_tests;

#[cfg(all(test, unix))]
mod unix_tests;
