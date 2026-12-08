//! „Projekt öffnen“ and „Ordner öffnen“ of the window „Projekte“ (Project
//! Sync, plan C2 and C7 „Desktop“): a new Explorer tab on the merged view
//! `project://<ID>/` of every device, or on this device's project folder.
//! The view opens on a worker thread through the shared endpoint resolver,
//! like a Google Drive or vault location, and becomes a remote session of
//! its own tab once it answers. The local folder keeps its own tab with
//! preview, rename and recycle bin (C2: the view only on request).
use super::prelude::*;
use super::projects_ui::spawn_worker;
use super::*;
use crate::connect::{ConnectResult, Connected, RemoteState};
use crossbeam_channel::TryRecvError;

const OPENING: &str = "Projektsicht wird geöffnet …";
const NO_ANSWER: &str = "Das Öffnen der Projektsicht endete ohne Antwort.";
const NO_SESSION: &str = "Die Projektsicht lieferte keine Sitzung.";

impl App {
    /// Opens the merged view of `project` (its ID) off the UI thread; `name`
    /// labels the tab. One view at a time.
    pub(in crate::app) fn open_project_view(
        &mut self,
        ctx: &egui::Context,
        project: String,
        name: &str,
    ) {
        if self.projects.view.is_some() {
            return;
        }
        let name = name.to_owned();
        match spawn_worker(ctx, "project-view", move || view_result(&project, &name)) {
            Ok(rx) => {
                self.projects.view = Some(rx);
                self.notice = Some((OPENING.to_owned(), Instant::now()));
            }
            Err(error) => {
                self.error_msg = Some(format!("Projekt öffnen: nicht gestartet: {error}"));
            }
        }
    }

    /// Like „Neuer Tab“: a fresh local tab on this device's project folder.
    pub(in crate::app) fn open_project_folder(&mut self, folder: &str) {
        self.tabs.push(TabState::default());
        let index = self.tabs.len() - 1;
        self.switch_tab(index);
        let folder = folder.replace('/', std::path::MAIN_SEPARATOR_STR);
        self.start_scan_navigated(PathBuf::from(folder), false);
    }

    /// Every frame: an opened view becomes a new tab, as `drain_connect`
    /// takes a connection over; a failure shows its text and opens no tab.
    pub(in crate::app) fn take_project_view(&mut self) {
        let result = match self.projects.view.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => result,
            Some(Err(TryRecvError::Empty)) | None => return,
            Some(Err(TryRecvError::Disconnected)) => ConnectResult::Err(NO_ANSWER.to_owned()),
        };
        self.projects.view = None;
        let connected = match result {
            ConnectResult::Ok(connected) => connected,
            ConnectResult::Err(error) => {
                self.error_msg = Some(format!("Projekt öffnen: {error}"));
                return;
            }
        };
        let Some(mut remote) = connected.remote else {
            self.error_msg = Some(format!("Projekt öffnen: {NO_SESSION}"));
            return;
        };
        // As `drain_connect`: a remote backend browses through the cache.
        remote.backend = cache_remote(remote.backend);
        self.tabs.push(TabState::default());
        let index = self.tabs.len() - 1;
        self.switch_tab(index);
        self.remote = Some(remote);
        let target = connected.target.replace('/', std::path::MAIN_SEPARATOR_STR);
        self.start_scan_navigated(PathBuf::from(target), false);
        self.notice = Some((format!("✓ {}", connected.label), Instant::now()));
    }
}

/// Resolves `project://<ID>/` on the worker thread; the engine's text when
/// the project is unknown or its view does not open.
fn view_result(project: &str, name: &str) -> ConnectResult {
    let locator = format!("{}/", view_prefix(project));
    match crate::connect::resolve_endpoint(&locator) {
        Ok((backend, root)) => ConnectResult::Ok(view_session(project, name, backend, root)),
        Err(error) => ConnectResult::Err(error),
    }
}

/// `project://<ID>`: the prefix of every path in the view's tab, so the tab
/// shows, keys and reopens its places as `project://<ID>/…`.
fn view_prefix(project: &str) -> String {
    format!("{}://{project}", crate::project::PROJECT_SCHEME)
}

/// The view as the remote session of a tab at its root `root`.
fn view_session(
    project: &str,
    name: &str,
    backend: crate::vfs::BackendHandle,
    root: String,
) -> Connected {
    let label = format!("Projekt {name}");
    Connected {
        remote: Some(RemoteState {
            backend,
            label: label.clone(),
            agent_version: None,
            zip_return: None,
            sftp: None,
            account: None,
            endpoint_prefix: Some(view_prefix(project)),
        }),
        net: None,
        target: root,
        label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// „Projekt öffnen“ (plan C2, C7): the tab's session is the view at
    /// `project://<ID>`, so its paths read and reopen as `project://<ID>/…`.
    #[test]
    fn project_sync_task_desktop_open_view_session_at_project_location() {
        let backend: crate::vfs::BackendHandle = Arc::new(crate::vfs::LocalBackend::new("/"));
        let connected = view_session("p-1234", "Demo", backend, "/".to_owned());
        assert_eq!(connected.target, "/");
        assert_eq!(connected.label, "Projekt Demo");
        let remote = connected.remote.expect("a view session");
        assert_eq!(remote.label, "Projekt Demo");
        let prefix = remote.endpoint_prefix.as_deref();
        assert_eq!(prefix, Some("project://p-1234"));
        assert_eq!(
            crate::connect::location_key(prefix, "/"),
            "project://p-1234"
        );
        let key = crate::connect::location_key(prefix, "/src/main.rs");
        assert_eq!(key, "project://p-1234/src/main.rs");
        // The resolver reads the tab's place back as the same project and path.
        let locator = crate::project::parse_locator(&key).expect("a project locator");
        assert_eq!(locator.project, "p-1234");
        assert_eq!(locator.device, None);
        assert_eq!(locator.path, "src/main.rs");
        assert_eq!(crate::project::view_path(&locator), "/src/main.rs");
    }
}
