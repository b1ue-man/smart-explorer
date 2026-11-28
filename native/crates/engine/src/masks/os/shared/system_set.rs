//! The masking set with the code pages of this system (plan E, R1): the OS
//! adapter reports them once as typed tables, `core` reads them through
//! [`Encodings`] without discovering the platform itself.
use std::sync::{Arc, OnceLock};

use crate::masks::core::doc::StoreDoc;
use crate::masks::core::encodings::Encodings;
use crate::masks::core::mask_set::{Allocate, MaskSet};
use crate::masks::core::model::MaskError;

static SYSTEM: OnceLock<Arc<Encodings>> = OnceLock::new();

/// Windows-1252 and the code pages of the running system.
pub(crate) fn system_encodings() -> Arc<Encodings> {
    Arc::clone(
        SYSTEM
            .get_or_init(|| Arc::new(Encodings::with_system(super::codepages::system_codepages()))),
    )
}

impl MaskSet {
    /// The set of the enabled lists of `doc`, reading the code pages of
    /// this system.
    pub(crate) fn build(
        doc: &StoreDoc,
        allocator: Option<Arc<dyn Allocate>>,
    ) -> Result<Self, MaskError> {
        Self::build_with(doc, allocator, system_encodings())
    }
}
