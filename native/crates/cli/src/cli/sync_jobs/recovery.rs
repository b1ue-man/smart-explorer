//! Normal, locally coordinated setups only. Never accept a backup path
//! from the caller: select from a fresh inventory under the pair lock.
use super::{compare, job_candidates, now_secs, partners, refuse_while_running, requests};
use crate::bisync::{
    self,
    versions::{self as archive, VersionEntry, VersionSide},
    PairLock, PairSide,
};
use crate::syncjobs::SyncJob;
use crate::vfs::BackendHandle;
use clap::Args;
use clap_complete::ArgValueCandidates;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::atomic::AtomicBool;

#[derive(Args)]
pub(super) struct OwnOutput {
    #[arg(value_name = "JOB", add = ArgValueCandidates::new(job_candidates))]
    pub(super) job: String,
    #[arg(long)]
    pub(super) json: bool,
}

#[derive(Args)]
pub(super) struct Restore {
    #[command(flatten)]
    own: OwnOutput,
    /// Exact id printed by sync versions.
    version_id: String,
    /// Required for legacy entries without a recorded side. a=source, b=target.
    #[arg(long, value_parser = ["a","b"])]
    side: Option<String>,
}

#[derive(Args)]
pub(super) struct Resolve {
    #[command(flatten)]
    own: OwnOutput,
    /// Exact relative path from sync compare.
    relative: String,
    /// Keep a=source or b=target, including that side's deletion.
    #[arg(long, value_parser = ["a","b"])]
    keep: String,
    /// Duplicate id on the selected side from sync compare --json.
    #[arg(long)]
    variant_id: Option<String>,
}

struct Pair {
    job: SyncJob,
    a: BackendHandle,
    b: BackendHandle,
    root_a: String,
    root_b: String,
    pair_id: String,
    lock_id: String,
}

impl Pair {
    fn open(selector: &str, write: bool) -> Result<Self, String> {
        let job = partners::find(selector)?.own_for("Wiederherstellung und Konfliktlösung")?;
        if job.is_vault() || job.id.starts_with("prj-") {
            return Err(
                "select a normal sync setup; vault and project jobs have their own recovery flow"
                    .into(),
            );
        }
        job.validate()
            .map_err(|e| format!("invalid setup {}: {e}", job.id))?;
        if write {
            refuse_while_running(&job)?;
            if let Some(reason) = crate::partner::held_reason(&job) {
                return Err(reason);
            }
        }
        let (a, root_a) = crate::connect::resolve_endpoint(&job.source)?;
        let (b, root_b) = crate::connect::resolve_endpoint(&job.target)?;
        let a = crate::vfs::sync_backend(a);
        let b = crate::vfs::sync_backend(b);
        let pair_id = bisync::pair_id_for(&*a, &root_a, &*b, &root_b);
        let lock_id = bisync::pair_lock_id(&*a, &root_a, &*b, &root_b);
        Ok(Self {
            job,
            a,
            b,
            root_a,
            root_b,
            pair_id,
            lock_id,
        })
    }

    fn side(&self, side: PairSide) -> VersionSide<'_> {
        match side {
            PairSide::A => VersionSide {
                side,
                backend: &*self.a,
                root: &self.root_a,
            },
            PairSide::B => VersionSide {
                side,
                backend: &*self.b,
                root: &self.root_b,
            },
        }
    }

    fn entries(&self) -> Result<Vec<VersionEntry>, String> {
        archive::list_versions(
            &self.pair_id,
            &[self.side(PairSide::A), self.side(PairSide::B)],
            &AtomicBool::new(false),
        )
        .map_err(|e| format!("list versions: {e}"))
    }
}

// Stable across list reorderings; include store, pair and exact backend path
// without exposing the private storage path as a restore argument.
fn version_id(pair_id: &str, entry: &VersionEntry) -> String {
    let identity = json!([
        pair_id,
        entry.side.map(PairSide::as_str),
        entry.rel,
        entry.run_id,
        entry.preserved_ms,
        entry.size,
        entry.mtime_ms,
        entry.stored_path,
        entry.job_id,
        format!("{:?}", entry.store)
    ]);
    format!("{:x}", Sha256::digest(identity.to_string().as_bytes()))
}

pub(super) fn versions(args: OwnOutput) -> Result<i32, String> {
    let pair = Pair::open(&args.job, false)?;
    let _read = PairLock::acquire_for_reading(&pair.lock_id).map_err(|e| e.to_string())?;
    let entries = pair.entries()?;
    let mut rows: Vec<Value> = Vec::new();
    for entry in &entries {
        let id = version_id(&pair.pair_id, entry);
        let side = entry.side.map(PairSide::as_str);
        if args.json {
            rows.push(
                json!({"version_id":id, "relative":entry.rel, "run_id":entry.run_id,
                "side":side, "size":entry.size, "mtime_ms":entry.mtime_ms,
                "preserved_ms":entry.preserved_ms, "job_id":entry.job_id,
                "store":format!("{:?}",entry.store),
                "reason":entry.reason.map(|r| format!("{r:?}"))}),
            );
        } else {
            println!(
                "{id}\t{}\t{}\t{}\t{}",
                side.unwrap_or("-"),
                entry.preserved_ms,
                entry.size,
                entry.rel
            );
        }
    }
    if args.json {
        return requests::emit(json!({"job_id":pair.job.id,"versions":rows}));
    }
    Ok(0)
}

fn restore_side(saved: Option<PairSide>, requested: Option<&str>) -> Result<PairSide, String> {
    match (saved, requested.and_then(PairSide::parse)) {
        (None, None) => Err("legacy version: give --side a or --side b".into()),
        (Some(a), Some(b)) if a != b => Err("version belongs to the opposite side".into()),
        (Some(side), _) | (_, Some(side)) => Ok(side),
    }
}

pub(super) fn restore(args: Restore) -> Result<i32, String> {
    let pair = Pair::open(&args.own.job, true)?;
    let lock = PairLock::acquire(&pair.lock_id).map_err(|e| e.to_string())?;
    let entries = pair.entries()?;
    let mut matches = entries
        .iter()
        .filter(|e| version_id(&pair.pair_id, e) == args.version_id);
    let entry = matches
        .next()
        .ok_or("version not found; refresh with se sync versions")?;
    if matches.next().is_some() {
        return Err("ambiguous version id".into());
    }
    let side = restore_side(entry.side, args.side.as_deref())?;
    archive::restore_version(
        &lock,
        &pair.pair_id,
        entry,
        &pair.side(side),
        &AtomicBool::new(false),
    )
    .map_err(|e| format!("restore {}: {e}", entry.rel))?;
    if args.own.json {
        return requests::emit(json!({"job_id":pair.job.id, "restored":args.version_id,
            "side":side.as_str(),"relative":entry.rel}));
    }
    println!("Restored\t{}\t{}", side.as_str(), entry.rel);
    Ok(0)
}

pub(super) fn resolve(args: Resolve) -> Result<i32, String> {
    let pair = Pair::open(&args.own.job, true)?;
    let preview = compare::preview(
        &pair.job,
        now_secs(),
        &*pair.a,
        &pair.root_a,
        &*pair.b,
        &pair.root_b,
    )?;
    if let Some(block) = &preview.blocked {
        return Err(format!("blocked: {}", block.message()));
    }
    let state = preview
        .state
        .as_ref()
        .ok_or("comparison has no recorded state")?;
    let mut matches = preview.conflicts.iter().filter(|c| c.rel == args.relative);
    let conflict = matches
        .next()
        .ok_or("not a current conflict; refresh with se sync compare")?;
    if matches.next().is_some() {
        return Err("ambiguous conflict path".into());
    }
    let keep_a = args.keep == "a";
    if let Some(id) = &args.variant_id {
        if !conflict
            .duplicates
            .as_ref()
            .is_some_and(|d| d.variants(keep_a).iter().any(|v| v.id.as_ref() == Some(id)))
        {
            return Err("not a current variant on the selected side".into());
        }
    }
    bisync::resolve_recorded(
        &*pair.a,
        &pair.root_a,
        &*pair.b,
        &pair.root_b,
        conflict,
        keep_a,
        args.variant_id.as_deref(),
        state,
        &AtomicBool::new(false),
        |_| {},
    )
    .map_err(|e| format!("resolve {}: {e}", args.relative))?;
    if args.own.json {
        return requests::emit(json!({"job_id":pair.job.id, "resolved":args.relative,
            "kept":args.keep, "variant_id":args.variant_id}));
    }
    println!("Resolved\t{}\t{}", args.keep, args.relative);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::super::tests::parse;
    use super::*;

    #[test]
    fn m8_sync_recovery_selects_exact_ids_sides_and_variants() {
        assert!(parse(&["versions", "Docs", "--json"]).is_ok());
        assert!(parse(&["restore", "Docs", "v1", "--side", "b", "--json"]).is_ok());
        assert!(parse(&[
            "resolve",
            "Docs",
            "folder/x ",
            "--keep",
            "a",
            "--variant-id",
            "id"
        ])
        .is_ok());
        assert!(parse(&["resolve", "Docs", "x"]).is_err());
        assert!(parse(&["resolve", "Docs", "x", "--keep", "c"]).is_err());
        assert!(restore_side(None, None).is_err());
        assert!(restore_side(Some(PairSide::A), Some("b")).is_err());
        assert_eq!(restore_side(None, Some("b")).unwrap(), PairSide::B);
        let mut entry = VersionEntry {
            side: None,
            rel: "literal ".into(),
            run_id: "r1".into(),
            preserved_ms: 1,
            reason: None,
            size: 2,
            mtime_ms: 3,
            store: archive::VersionStore::AppData,
            stored_path: "/v1".into(),
            job_id: None,
        };
        let id = version_id("p", &entry);
        assert_ne!(id, version_id("q", &entry));
        entry.side = Some(PairSide::A);
        assert_ne!(id, version_id("p", &entry));
    }
}
