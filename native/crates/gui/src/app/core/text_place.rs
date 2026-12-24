//! Where files are read and replaced by the desktop text tools: this computer,
//! or the backend of a remote tab (`design-synthese-astra.md` §3.7 row 019).
use std::sync::Arc;

#[derive(Clone)]
pub(in crate::app) struct TextPlace {
    pub(in crate::app) backend: Option<crate::vfs::BackendHandle>,
    pub(in crate::app) label: String,
    /// `proto://user@host:port` of the connection (`RemoteState::endpoint_prefix`).
    pub(in crate::app) endpoint: Option<String>,
}

impl Default for TextPlace {
    fn default() -> Self {
        Self::local()
    }
}

impl TextPlace {
    pub(in crate::app) fn local() -> Self {
        Self {
            backend: None,
            label: "Dieser Computer".to_string(),
            endpoint: None,
        }
    }

    pub(in crate::app) fn remote(backend: crate::vfs::BackendHandle, label: String) -> Self {
        Self {
            backend: Some(backend),
            label,
            endpoint: None,
        }
    }

    pub(in crate::app) fn same(&self, other: &TextPlace) -> bool {
        match (&self.backend, &other.backend) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// `root` in the se target grammar, as the replacement journal records
    /// it: a local path, `proto://user@host:port/path` of an endpoint, else
    /// `@label:/path`.
    pub(in crate::app) fn location(&self, root: &str) -> String {
        match (&self.backend, &self.endpoint) {
            (None, _) => root.to_string(),
            (Some(_), Some(endpoint)) if root.starts_with('/') => format!("{endpoint}{root}"),
            (Some(_), Some(endpoint)) => format!("{endpoint}/{root}"),
            (Some(_), None) => format!("@{}:{root}", self.label),
        }
    }

    /// The backend a search of `root` runs on (local: one over that folder).
    pub(in crate::app) fn backend_for(&self, root: &str) -> crate::vfs::BackendHandle {
        self.backend
            .clone()
            .unwrap_or_else(|| Arc::new(crate::vfs::LocalBackend::new(root)))
    }
}
