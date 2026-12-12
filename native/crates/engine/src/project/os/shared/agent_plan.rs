//! Detect conflicts before publishing anything. A decision is valid for one
//! view, path and exact pair of versions, including absence and mode.
use super::tree::{self, Stamp};
use super::{apply, cancelled, check_record, checked, platform, run_lock, Dir, View};
use crate::project::core::agent_merge::combine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Take {
    Agent,
    Project,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub path: String,
    pub token: String,
    pub take: Take,
}

#[derive(Serialize)]
pub struct Report {
    pub merged: bool,
    pub conflicts: usize,
    changes: Vec<Change>,
}

#[derive(Serialize)]
struct Change {
    path: String,
    action: &'static str,
    base: Option<Stamp>,
    agent: Option<Stamp>,
    project: Option<Stamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    texts: Option<serde_json::Value>,
}

pub(super) struct Write {
    pub path: String,
    pub mine: Option<Stamp>,
    pub before: Option<Stamp>,
    pub after: Option<Stamp>,
    pub combined: Option<String>,
}

struct Inputs {
    base: Dir,
    mine: Dir,
    live: Dir,
}

fn read(root: &Dir, path: &str, stamp: Option<&Stamp>) -> io::Result<Option<String>> {
    match stamp {
        Some(s) => tree::text(root, path, s),
        None => Ok(None),
    }
}

impl Inputs {
    fn combine(
        &self,
        path: &str,
        base: Option<&Stamp>,
        mine: Option<&Stamp>,
        live: Option<&Stamp>,
    ) -> io::Result<Option<(String, Stamp)>> {
        let (Some(b), Some(m), Some(l)) = (base, mine, live) else {
            return Ok(None);
        };
        let exec = if b.exec == m.exec {
            l.exec
        } else if b.exec == l.exec || m.exec == l.exec {
            m.exec
        } else {
            return Ok(None);
        };
        let (Some(b), Some(m), Some(l)) = (
            tree::text(&self.base, path, b)?,
            tree::text(&self.mine, path, m)?,
            tree::text(&self.live, path, l)?,
        ) else {
            return Ok(None);
        };
        Ok(combine(&b, &m, &l).map(|data| {
            let hash = Stamp::bytes(data.as_bytes(), exec);
            (data, hash)
        }))
    }
}

impl View {
    pub fn merged(&self) -> io::Result<bool> {
        self.home.join("merged").try_exists()
    }

    /// The caller supplies a ProjectGuard/mask check for each original path.
    /// No approval can turn an excluded path into a publication target.
    pub fn reconcile(
        &self,
        decisions: Vec<Decision>,
        detail: Option<&str>,
        publish: bool,
        authorize: impl Fn(&Path) -> Result<(), String>,
        cancel: &AtomicBool,
    ) -> io::Result<Report> {
        if self.merged()? {
            return Ok(Report {
                merged: true,
                conflicts: 0,
                changes: Vec::new(),
            });
        }
        let record = self.project();
        let _lock = run_lock::lock_wait(&record.id, super::PROJECT_WAIT, cancel)?;
        check_record(record)?;
        let root = Path::new(&record.root);
        let inputs = Inputs {
            base: Dir::open_root(&self.home.join("base"))?,
            mine: checked(self.path(), &self.index.working)?,
            live: checked(root, &self.index.original)?,
        };
        let mut choices = BTreeMap::new();
        for choice in decisions {
            if !publish || choices.insert(choice.path.clone(), choice).is_some() {
                return Err(io::Error::other(
                    "Entscheidungen nur einmal pro Datei bei view_merge",
                ));
            }
        }
        let base = &self.index.base;
        let mine = tree::scan(record, &inputs.mine, None, cancel)?;
        if let Some(first) = mine.omitted.first() {
            return Err(io::Error::other(format!(
                "Link oder Sonderdatei in der Sicht: {first} – vor Übergabe entfernen"
            )));
        }
        let paths: BTreeSet<_> = base.files.keys().chain(mine.files.keys()).collect();
        let mut writes = Vec::new();
        let mut report = Report {
            merged: false,
            conflicts: 0,
            changes: Vec::new(),
        };
        let mut memory = 0usize;
        let mut names = BTreeSet::new();
        for path in paths {
            cancelled(cancel)?;
            if platform::fold_case() && !names.insert(path.to_lowercase()) {
                return Err(io::Error::other(format!(
                    "Mehrdeutige Schreibweise: {path}"
                )));
            }
            let b = base.files.get(path);
            let m = mine.files.get(path);
            if b == m {
                continue;
            }
            // An empty directory, a filtered replacement or another type of
            // object at a former file name is not an instruction to unlink it.
            if m.is_none() {
                tree::require_absent(&inputs.mine, path)?;
            }
            if base
                .omitted
                .iter()
                .any(|o| crate::project::within(path, o, platform::fold_case()))
            {
                return Err(io::Error::other(format!(
                    "{path}: bei Aufnahme ausgelassen"
                )));
            }
            let current = tree::current(&inputs.live, path)
                .map_err(|e| io::Error::other(format!("Projektpfad {path}: {e}")))?;
            let l = current.as_ref();
            let mut token = None;
            let mut combined = None;
            let mut after = m.cloned();
            let action = if apply::completed(self, path, m, l)? || m == l {
                "already_applied"
            } else if b == l {
                if m.is_none() {
                    "delete"
                } else if b.is_none() {
                    "create"
                } else {
                    "update"
                }
            } else if let Some((data, stamp)) = inputs.combine(path, b, m, l)? {
                memory += data.len();
                if memory > 64 * 1024 * 1024 {
                    return Err(io::Error::other("Zu viele gleichzeitige Textkonflikte"));
                }
                combined = Some(data);
                after = Some(stamp);
                "combine"
            } else {
                let key = serde_json::to_vec(&(self.id(), path, b, m, l))?;
                let expected = format!("{:x}", Sha256::digest(key));
                match choices.remove(path) {
                    Some(choice) if choice.token == expected => match choice.take {
                        Take::Project => "keep_project",
                        Take::Agent => "take_agent",
                    },
                    Some(_) => {
                        return Err(io::Error::other(format!(
                            "{path}: Entscheidung veraltet; view_status erneut lesen"
                        )))
                    }
                    None => {
                        report.conflicts += 1;
                        token = Some(expected);
                        "conflict"
                    }
                }
            };
            let texts = if detail == Some(path.as_str()) {
                Some(serde_json::json!({
                    "base":read(&inputs.base,path,b)?,
                    "agent":read(&inputs.mine,path,m)?,
                    "project":read(&inputs.live,path,l)?,
                    "combined":combined
                }))
            } else {
                None
            };
            if publish && !matches!(action, "already_applied" | "conflict" | "keep_project") {
                writes.push(Write {
                    path: path.clone(),
                    mine: m.cloned(),
                    before: l.cloned(),
                    after,
                    combined,
                });
            }
            report.changes.push(Change {
                path: path.clone(),
                action,
                base: b.cloned(),
                agent: m.cloned(),
                project: current,
                token,
                texts,
            });
        }
        if !choices.is_empty() {
            return Err(io::Error::other(
                "Entscheidung passt zu keinem offenen Konflikt",
            ));
        }
        if !publish || report.conflicts != 0 {
            return Ok(report);
        }
        for w in &writes {
            cancelled(cancel)?;
            authorize(&root.join(&w.path)).map_err(io::Error::other)?;
        }
        // A rename is create + delete. Never remove the old name before
        // all new contents have arrived.
        writes.sort_by_key(|w| w.after.is_none());
        for w in &writes {
            cancelled(cancel)?;
            check_record(record)?;
            self.verify_work()?;
            checked(root, &self.index.original)?;
            authorize(&root.join(&w.path)).map_err(io::Error::other)?;
            apply::publish(self, &inputs.mine, &inputs.live, w, cancel).map_err(|e| {
                io::Error::other(format!(
                    "{}: {e}; view_status vor erneutem Merge prüfen",
                    w.path
                ))
            })?;
        }
        cancelled(cancel)?;
        if tree::scan(record, &inputs.mine, None, cancel)? != mine {
            return Err(io::Error::other(
                "Arbeitskopie während der Übergabe geändert; view_status prüfen",
            ));
        }
        super::private::write_private_atomic(&self.home.join("merged"), b"1")?;
        report.merged = true;
        Ok(report)
    }
}

impl Report {
    pub fn page(&self, detail: Option<&str>, offset: u64) -> serde_json::Value {
        let offset = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(self.changes.len());
        let end = (offset + 24).min(self.changes.len());
        let changes = match detail {
            Some(path) => self
                .changes
                .iter()
                .filter(|c| c.path == path)
                .collect::<Vec<_>>(),
            None => self.changes[offset..end].iter().collect(),
        };
        serde_json::json!({"merged":self.merged,"conflicts":self.conflicts,"changes":changes,
             "total":self.changes.len(),"next_offset":(detail.is_none() && end<self.changes.len()).then_some(end)})
    }
}
