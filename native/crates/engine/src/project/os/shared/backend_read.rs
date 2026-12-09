//! Reading through the project view (plan `docs/plaene/2026-12-08-project-sync`
//! C2, T2, T5): the merged listing over this device and every device that
//! answers, `stat` and reading of one file.
//!
//! - A folder lists one entry per name (`project::merge`); each entry names
//!   the devices that hold it (`devices`, `this` = this device) and whether
//!   their versions differ (`differs`).
//! - Every query of another device runs on its own thread and waits at most
//!   the view's limit (3 s); a device that does not answer is skipped for
//!   30 s in this process and named in `unreachable`, as is a device this
//!   device cannot reach („nicht verbunden: <Grund>“).
//! - A file this device has is read from the own folder. A file only other
//!   devices have is read through the read cache (`ReadCache`, the project's
//!   `cache_minutes`): the shown version, else the one `@<device>` names.
use std::collections::HashMap;
use std::io;
use std::sync::{mpsc, Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use super::backend::{join, Place, ProjectViewBackend};
use super::cache::ReadStream;
use crate::project::core::merge::{merge, THIS};
use crate::project::core::types::PROJECT_DIR;
use crate::vfs::{Backend, VfsMeta};

/// Longest wait for one device query (C2 „Erreichbarkeit“).
pub const QUERY_LIMIT: Duration = Duration::from_secs(3);
/// How long a device that did not answer is skipped.
pub const SKIP_FOR: Duration = Duration::from_secs(30);

/// One name of a merged listing.
#[derive(Clone, Debug)]
pub struct ViewEntry {
    /// The shown version: this device's, else the newest.
    pub meta: VfsMeta,
    /// The devices that hold the name, as named after `@` (`this` first).
    pub devices: Vec<String>,
    /// At least two devices hold different versions (size, MD5, or times
    /// more than 2 s apart; a file against a folder).
    pub differs: bool,
}

/// A device that gave no listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceIssue {
    pub device: String,
    pub reason: String,
}

/// A merged listing with the devices that gave none.
#[derive(Clone, Debug, Default)]
pub struct ViewListing {
    pub entries: Vec<ViewEntry>,
    pub unreachable: Vec<DeviceIssue>,
}

impl ViewListing {
    /// The entry named `name`.
    pub fn entry(&self, name: &str) -> Option<&ViewEntry> {
        self.entries.iter().find(|entry| entry.meta.name == name)
    }
}

/// How one device answered one query.
enum Answer<T> {
    Found(T),
    /// The path is not there (`NotFound`).
    Missing,
    /// No answer: not connected, an error, too late or skipped.
    Down(String),
}

impl ProjectViewBackend {
    /// The merged listing of the view folder `dir`.
    pub fn list_merged(&self, dir: &str) -> io::Result<ViewListing> {
        match self.place(dir)? {
            Place::Own(rel) => {
                let entries = self.own.list_dir(&self.own_path(&rel))?;
                Ok(ViewListing {
                    entries: entries
                        .into_iter()
                        .map(|meta| ViewEntry {
                            meta,
                            devices: vec![self.name_of(THIS)],
                            differs: false,
                        })
                        .collect(),
                    unreachable: Vec::new(),
                })
            }
            Place::Other(source, rel) => {
                let entries =
                    self.ask_one(source, &rel, dir, |backend, path| backend.list_dir(path))?;
                Ok(ViewListing {
                    entries: entries
                        .into_iter()
                        .map(|meta| ViewEntry {
                            meta,
                            devices: vec![self.name_of(source)],
                            differs: false,
                        })
                        .collect(),
                    unreachable: Vec::new(),
                })
            }
            Place::Merged(rel) => self.merged(&rel, dir),
        }
    }

    fn merged(&self, rel: &str, dir: &str) -> io::Result<ViewListing> {
        let own = match self.own.list_dir(&self.own_path(rel)) {
            Ok(entries) => Some(entries),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        let mut found = own.is_some();
        let mut sources: Vec<(usize, Vec<VfsMeta>)> =
            own.map(|own| vec![(THIS, own)]).unwrap_or_default();
        let mut unreachable = Vec::new();
        for (source, answer) in self.ask_all(rel, |backend, path| backend.list_dir(path)) {
            match answer {
                Answer::Found(mut entries) => {
                    if rel.is_empty() {
                        // Each device's own project data, never merged.
                        entries.retain(|meta| meta.name != PROJECT_DIR);
                    }
                    found = true;
                    sources.push((source, entries));
                }
                Answer::Missing => {}
                Answer::Down(reason) => unreachable.push(DeviceIssue {
                    device: self.name_of(source),
                    reason,
                }),
            }
        }
        if !found {
            return Err(missing(dir, &unreachable));
        }
        let entries = merge(sources)
            .into_iter()
            .map(|merged| ViewEntry {
                devices: self.names_of(&merged.on),
                differs: merged.differs,
                meta: merged.meta,
            })
            .collect();
        Ok(ViewListing {
            entries,
            unreachable,
        })
    }

    pub(super) fn stat_view(&self, path: &str) -> io::Result<VfsMeta> {
        match self.place(path)? {
            Place::Own(rel) => self.own.stat(&self.own_path(&rel)),
            Place::Other(source, rel) => {
                self.ask_one(source, &rel, path, |backend, path| backend.stat(path))
            }
            Place::Merged(rel) => match self.own.stat(&self.own_path(&rel)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound && !rel.is_empty() => {
                    self.remote_stat(&rel, path).map(|(_, meta)| meta)
                }
                other => other,
            },
        }
    }

    pub(super) fn read_view(&self, path: &str) -> io::Result<ReadStream> {
        match self.place(path)? {
            Place::Own(rel) => self.own.open_read(&self.own_path(&rel)),
            Place::Other(source, rel) => {
                let meta = self.ask_one(source, &rel, path, |backend, path| backend.stat(path))?;
                self.read_remote(source, &rel, &meta)
            }
            Place::Merged(rel) => {
                let own = self.own_path(&rel);
                match self.own.stat(&own) {
                    Ok(_) => self.own.open_read(&own),
                    Err(error) if error.kind() == io::ErrorKind::NotFound && !rel.is_empty() => {
                        let (source, meta) = self.remote_stat(&rel, path)?;
                        self.read_remote(source, &rel, &meta)
                    }
                    Err(error) => Err(error),
                }
            }
        }
    }

    fn names_of(&self, sources: &[usize]) -> Vec<String> {
        sources.iter().map(|source| self.name_of(*source)).collect()
    }

    /// The shown version of `rel` among the other devices: a folder before
    /// a file, else the newest (as `merge` shows it).
    fn remote_stat(&self, rel: &str, path: &str) -> io::Result<(usize, VfsMeta)> {
        let mut best: Option<(usize, VfsMeta)> = None;
        let mut unreachable = Vec::new();
        for (source, answer) in self.ask_all(rel, |backend, path| backend.stat(path)) {
            match answer {
                Answer::Found(meta) => {
                    let newer = best.as_ref().is_none_or(|(_, shown)| {
                        (meta.is_dir, meta.mtime_ms) > (shown.is_dir, shown.mtime_ms)
                    });
                    if newer {
                        best = Some((source, meta));
                    }
                }
                Answer::Missing => {}
                Answer::Down(reason) => unreachable.push(DeviceIssue {
                    device: self.name_of(source),
                    reason,
                }),
            }
        }
        best.ok_or_else(|| missing(path, &unreachable))
    }

    /// Reads the file `rel` of another device through the read cache.
    fn read_remote(&self, source: usize, rel: &str, meta: &VfsMeta) -> io::Result<ReadStream> {
        if meta.is_dir {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{rel} ist ein Ordner"),
            ));
        }
        let device = self.device(source);
        let (backend, root) = device
            .open()
            .map_err(|reason| down(&device.name, &reason))?;
        let remote = join(&root, rel);
        self.cache
            .read(&device.id, rel, meta, || backend.open_read(&remote))
    }

    /// One query of one other device; a missing path is `NotFound`, no
    /// answer an error naming the device.
    fn ask_one<T, F>(&self, source: usize, rel: &str, shown: &str, query: F) -> io::Result<T>
    where
        T: Send + 'static,
        F: Fn(&dyn Backend, &str) -> io::Result<T> + Send + Sync + 'static,
    {
        let name = self.name_of(source);
        match self.ask(rel, &[source], query).pop() {
            Some((_, Answer::Found(value))) => Ok(value),
            Some((_, Answer::Down(reason))) => Err(down(&name, &reason)),
            Some((_, Answer::Missing)) | None => Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{shown}: auf Gerät `{name}` nicht vorhanden"),
            )),
        }
    }

    fn ask_all<T, F>(&self, rel: &str, query: F) -> Vec<(usize, Answer<T>)>
    where
        T: Send + 'static,
        F: Fn(&dyn Backend, &str) -> io::Result<T> + Send + Sync + 'static,
    {
        let sources: Vec<usize> = (1..=self.devices.len()).collect();
        self.ask(rel, &sources, query)
    }

    /// Runs `query` on the path `rel` of each device in `sources` at once and
    /// waits at most the view's limit for all of them.
    fn ask<T, F>(&self, rel: &str, sources: &[usize], query: F) -> Vec<(usize, Answer<T>)>
    where
        T: Send + 'static,
        F: Fn(&dyn Backend, &str) -> io::Result<T> + Send + Sync + 'static,
    {
        let query = Arc::new(query);
        let (sender, receiver) = mpsc::channel();
        let mut answers: Vec<(usize, Option<Answer<T>>)> = Vec::new();
        let mut waiting = 0usize;
        for &source in sources {
            let device = self.device(source).clone();
            let key = skip_key(&self.record.id, &device.id);
            if let Some(reason) = device.unconnected() {
                answers.push((source, Some(Answer::Down(reason.to_string()))));
                continue;
            }
            if skipped(&key) {
                answers.push((source, Some(Answer::Down(skip_text()))));
                continue;
            }
            let (sender, query, rel) = (sender.clone(), query.clone(), rel.to_string());
            let spawned = std::thread::Builder::new()
                .name("se-project-view".into())
                .spawn(move || {
                    let answer = match device.open() {
                        Err(reason) => Answer::Down(reason),
                        Ok((backend, root)) => match (*query)(&*backend, &join(&root, &rel)) {
                            Ok(value) => Answer::Found(value),
                            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                                Answer::Missing
                            }
                            Err(error) => Answer::Down(error.to_string()),
                        },
                    };
                    let _ = sender.send((source, answer));
                });
            match spawned {
                Ok(_) => {
                    answers.push((source, None));
                    waiting += 1;
                }
                Err(error) => answers.push((source, Some(Answer::Down(error.to_string())))),
            }
        }
        drop(sender);
        let deadline = Instant::now() + self.limit;
        while waiting > 0 {
            let left = deadline.saturating_duration_since(Instant::now());
            let Ok((source, answer)) = receiver.recv_timeout(left) else {
                break;
            };
            if let Some(slot) = answers
                .iter_mut()
                .find(|(asked, slot)| *asked == source && slot.is_none())
            {
                slot.1 = Some(answer);
                waiting -= 1;
            }
        }
        answers
            .into_iter()
            .map(|(source, answer)| {
                let answer = answer.unwrap_or_else(|| {
                    remember_late(&skip_key(&self.record.id, &self.device(source).id));
                    Answer::Down(late_text(self.limit))
                });
                (source, answer)
            })
            .collect()
    }
}

fn missing(path: &str, unreachable: &[DeviceIssue]) -> io::Error {
    let mut text = format!("{path}: auf keinem erreichbaren Gerät des Projekts vorhanden");
    if !unreachable.is_empty() {
        let names: Vec<String> = unreachable
            .iter()
            .map(|issue| format!("{} ({})", issue.device, issue.reason))
            .collect();
        text.push_str(&format!("; ohne Antwort: {}", names.join(", ")));
    }
    io::Error::new(io::ErrorKind::NotFound, text)
}

fn down(device: &str, reason: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        format!("Gerät `{device}`: {reason}"),
    )
}

fn late_text(limit: Duration) -> String {
    if limit.as_millis().is_multiple_of(1000) {
        format!("antwortet nicht innerhalb von {} s", limit.as_secs())
    } else {
        format!("antwortet nicht innerhalb von {} ms", limit.as_millis())
    }
}

fn skip_text() -> String {
    format!(
        "antwortete zuletzt nicht und wird bis zu {} s lang übersprungen",
        SKIP_FOR.as_secs()
    )
}

/// Devices that did not answer, until when they are skipped (per process).
fn skip_list() -> &'static Mutex<HashMap<String, Instant>> {
    static SKIP: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    SKIP.get_or_init(Default::default)
}

fn skip_key(project_id: &str, device_id: &str) -> String {
    format!("{project_id}\0{device_id}")
}

fn skipped(key: &str) -> bool {
    let mut list = skip_list().lock().unwrap_or_else(PoisonError::into_inner);
    match list.get(key) {
        Some(until) if *until > Instant::now() => true,
        Some(_) => {
            list.remove(key);
            false
        }
        None => false,
    }
}

fn remember_late(key: &str) {
    skip_list()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key.to_string(), Instant::now() + SKIP_FOR);
}
