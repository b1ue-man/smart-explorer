//! Platform-neutral parts of Project Sync (plan
//! `docs/plaene/2026-12-08-project-sync`): the records (`types`, `work`,
//! `files`), signed project files (`signed`), the write decision
//! (`policy`), the merged listing (`merge`), the locator (`locator`) and the
//! sync rules with the built-in excludes (`rules`). No I/O of their own and
//! no platform code.
pub(crate) mod agent_merge;
pub mod files;
pub mod locator;
pub mod merge;
pub mod policy;
pub mod protect;
#[cfg(test)]
mod protect_tests;
pub mod rules;
pub mod shell_scan;
#[cfg(test)]
mod shell_scan_tests;
pub mod signed;
pub mod types;
pub mod work;
