//! Platform-neutral parts of two-sided sync setups: the records (`types`),
//! the view from the other device and the announced status (`invert`), the
//! field rule and edits by key (`edit_rule`, `edit_apply`), displays without
//! credentials or paths (`display`), the announcement (`announce`), the
//! folder-pair rule (`pair`), the request IDs already run (`recent`) and
//! the sides that get a counterpart (`sides`). No I/O and no platform code.
pub mod announce;
pub mod display;
pub mod edit_apply;
pub mod edit_rule;
pub mod invert;
pub mod pair;
pub mod recent;
pub mod sides;
pub mod types;

#[cfg(test)]
#[path = "edit_tests.rs"]
mod edit_tests;
#[cfg(test)]
#[path = "view_tests.rs"]
mod view_tests;
