//! Platform-free part of the mask lists: model, folding, matching,
//! placeholders, masking set, stream masker, store document and its sealing,
//! and the readings of other encodings (UTF-16, code pages, JSON escapes).
pub(crate) mod admin;
pub(crate) mod admin_rules;
pub(crate) mod doc;
pub(crate) mod encodings;
pub(crate) mod fold;
pub(crate) mod fuzzy;
pub(crate) mod label_search;
pub(crate) mod layout;
pub(crate) mod lexicon;
pub(crate) mod lock_rules;
pub(crate) mod mask_set;
pub(crate) mod matcher;
pub(crate) mod model;
pub(crate) mod placeholder;
pub(crate) mod random;
pub(crate) mod random_mode;
mod render;
pub(crate) mod rights;
pub(crate) mod scan;
pub(crate) mod scope;
pub(crate) mod stream;
pub(crate) mod tables;
pub(crate) mod views;
pub(crate) mod widen;

#[cfg(test)]
mod admin_tests;
#[cfg(test)]
mod encoding_stream_tests;
#[cfg(test)]
mod encoding_tests;
#[cfg(test)]
mod fuzzy_tests;
#[cfg(test)]
mod label_search_tests;
#[cfg(test)]
mod lock_rules_tests;
#[cfg(test)]
mod mask_set_tests;
#[cfg(test)]
mod random_tests;
#[cfg(test)]
mod scope_rights_tests;
#[cfg(test)]
mod stream_tests;
