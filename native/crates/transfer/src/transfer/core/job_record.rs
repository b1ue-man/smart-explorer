//! Reopen contract without credentials or live backend handles.
use super::folder_conflict::FolderConflictPolicy;
use super::job::{Endpoint, JobItems, Layout, TransferJob};
use crate::types::{Conflict, CopyMode, FilterDef, TextMode};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredEndpoint {
    pub local: bool,
    pub namespace: String,
    pub state: String,
}

impl StoredEndpoint {
    pub fn of(endpoint: &Endpoint) -> Self {
        match endpoint {
            Endpoint::Local => Self {
                local: true,
                namespace: "local".into(),
                state: "local".into(),
            },
            Endpoint::Remote(backend) => Self {
                local: false,
                namespace: backend.namespace_identity(),
                state: backend.state_identity(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredFilter {
    pub base: String,
    pub text: String,
    pub text_mode: u8,
    pub extensions: Vec<String>,
    pub size: [Option<u64>; 2],
    pub mtime: [Option<i64>; 2],
    pub btime: [Option<i64>; 2],
    pub depth: [Option<u32>; 2],
    pub include_files: bool,
    pub include_dirs: bool,
    pub include_hidden: bool,
    pub include_system: bool,
    pub problem_names_only: bool,
}

impl StoredFilter {
    pub fn of((filter, base): &(FilterDef, String)) -> Self {
        Self {
            base: base.clone(),
            text: filter.text.clone(),
            text_mode: match filter.text_mode {
                TextMode::Substring => 0,
                TextMode::Regex => 1,
                TextMode::Glob => 2,
            },
            extensions: filter.extensions.clone(),
            size: [filter.size.min, filter.size.max],
            mtime: [filter.mtime.min, filter.mtime.max],
            btime: [filter.btime.min, filter.btime.max],
            depth: [filter.depth.min, filter.depth.max],
            include_files: filter.include_files,
            include_dirs: filter.include_dirs,
            include_hidden: filter.include_hidden,
            include_system: filter.include_system,
            problem_names_only: filter.problem_names_only,
        }
    }

    pub fn restore(&self) -> Result<(FilterDef, String), String> {
        Ok((
            FilterDef {
                text: self.text.clone(),
                text_mode: match self.text_mode {
                    0 => TextMode::Substring,
                    1 => TextMode::Regex,
                    2 => TextMode::Glob,
                    _ => return Err("Gespeicherter Filtermodus ist unbekannt".into()),
                },
                extensions: self.extensions.clone(),
                size: crate::types::Range {
                    min: self.size[0],
                    max: self.size[1],
                },
                mtime: crate::types::Range {
                    min: self.mtime[0],
                    max: self.mtime[1],
                },
                btime: crate::types::Range {
                    min: self.btime[0],
                    max: self.btime[1],
                },
                depth: crate::types::Range {
                    min: self.depth[0],
                    max: self.depth[1],
                },
                include_files: self.include_files,
                include_dirs: self.include_dirs,
                include_hidden: self.include_hidden,
                include_system: self.include_system,
                problem_names_only: self.problem_names_only,
            },
            self.base.clone(),
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceGuard {
    pub path: String,
    pub directory: bool,
    pub link: bool,
    pub id: Option<String>,
    pub object: Option<String>,
    pub size: u64,
    pub mtime_ms: i64,
    pub verified: bool,
}

impl SourceGuard {
    /// A selected entry that could not be looked at: evidence of nothing.
    pub fn unverified(path: &str) -> Self {
        Self {
            path: path.to_string(),
            directory: false,
            link: false,
            id: None,
            object: None,
            size: 0,
            mtime_ms: 0,
            verified: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRecord {
    pub version: u32,
    pub id: String,
    pub source: StoredEndpoint,
    pub target: StoredEndpoint,
    pub target_dir: String,
    pub target_object: Option<String>,
    pub vault_locations: Vec<String>,
    pub items: JobItems,
    pub layout: Layout,
    pub filter: Option<StoredFilter>,
    /// 0 rename, 1 overwrite, 2 skip. The file rule "neuere ersetzen ältere"
    /// is stored as 0 with `file_update`, so a version that predates it
    /// reopens such a job as "keep both" and never replaces anything. A job
    /// whose folders merge under the rule (`folders.merge_update`) stores 0
    /// too and keeps the real choice of the top level in `file_choice`: a
    /// version that predates the rule does not read `merge_update`, and with
    /// the real 1 ("overwrite") or 2 ("skip") in `file_policy` it would
    /// overwrite or skip every file of the merged folders, newer targets
    /// included.
    pub file_policy: u8,
    /// `Conflict::Update`; false for every record written before the rule.
    #[serde(default)]
    pub file_update: bool,
    /// With `folders.merge_update` only: the job's own file policy (0 keep
    /// both, 1 overwrite, 2 skip, 3 newer replaces older; `file_rule`).
    /// Absent in every record written before the rule and in every record
    /// without `merge_update`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_choice: Option<u8>,
    pub folders: FolderConflictPolicy,
    pub moving: bool,
    pub guards: Vec<SourceGuard>,
    pub complete: bool,
    pub mutation_started: bool,
    /// False only for records written before per-file publication receipts.
    #[serde(default)]
    pub file_journal: bool,
}

/// The three stored fields of a job's file policy: `file_policy`,
/// `file_update` and `file_choice` (see `JobRecord`). Every record written by
/// this version goes through here, so an older version always reads
/// "keep both" from a job that uses the rule anywhere.
pub fn file_rule(conflict: Conflict, merge_update: bool) -> (u8, bool, Option<u8>) {
    if merge_update {
        let choice = match conflict {
            Conflict::Rename => 0,
            Conflict::Overwrite => 1,
            Conflict::Skip => 2,
            Conflict::Update => 3,
        };
        return (0, false, Some(choice));
    }
    match conflict {
        Conflict::Rename => (0, false, None),
        Conflict::Overwrite => (1, false, None),
        Conflict::Skip => (2, false, None),
        Conflict::Update => (0, true, None),
    }
}

impl JobRecord {
    /// The file policy the record stores (the inverse of `file_rule`).
    fn stored_conflict(&self) -> Result<Conflict, String> {
        let unknown = || "Gespeicherte Dateikonfliktregel ist unbekannt".to_string();
        if let Some(choice) = self.file_choice {
            if self.file_policy != 0 || self.file_update || !self.folders.merge_update {
                return Err(unknown());
            }
            return match choice {
                0 => Ok(Conflict::Rename),
                1 => Ok(Conflict::Overwrite),
                2 => Ok(Conflict::Skip),
                3 => Ok(Conflict::Update),
                _ => Err(unknown()),
            };
        }
        match (self.file_policy, self.file_update) {
            (0, true) => Ok(Conflict::Update),
            (0, false) => Ok(Conflict::Rename),
            (1, false) => Ok(Conflict::Overwrite),
            (2, false) => Ok(Conflict::Skip),
            _ => Err(unknown()),
        }
    }

    pub fn bind(&self, source: Endpoint, target: Endpoint) -> Result<TransferJob, String> {
        if self.version != 1
            || StoredEndpoint::of(&source) != self.source
            || StoredEndpoint::of(&target) != self.target
        {
            return Err(
                "Geöffnete Quellen-/Zielverbindung entspricht nicht dem gespeicherten Auftrag"
                    .into(),
            );
        }
        if self.complete {
            return Err("Dieser Übertragungsauftrag ist bereits abgeschlossen".into());
        }
        let job = TransferJob {
            id: self.id.clone(),
            recoverable: true,
            recovery: crate::transfer::RecoveryMode::Resume,
            source,
            target,
            target_dir: self.target_dir.clone(),
            items: self.items.clone(),
            layout: self.layout,
            filter: self
                .filter
                .as_ref()
                .map(StoredFilter::restore)
                .transpose()?,
            conflict: self.stored_conflict()?,
            folders: self.folders.clone(),
            mode: if self.moving {
                CopyMode::Move
            } else {
                CopyMode::Copy
            },
            source_label: format!("Wiederaufnahme {}", self.id),
            target_label: self.target_dir.clone(),
            resume: None,
        };
        job.validate()?;
        Ok(job)
    }
}
