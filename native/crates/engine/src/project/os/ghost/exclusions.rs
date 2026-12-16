//! Git selects the initial inputs. Keep its ignore context with that generation:
//! the mutable view (including its own .gitignore edits) never grants publication.
use super::{
    cancelled, catalog::Fingerprint, directory, git, invalid, parent, read_checked, stale, Attr,
    Class, Dir, Policy, Repo, MAX_DEPTH, R,
};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::Match;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const INFO: &str = ".git/info/exclude";
const MAX_RULE_FILE: u64 = 1024 * 1024;
const MAX_RULE_BYTES: usize = 8 * 1024 * 1024;
const MAX_RULE_FILES: usize = 4096;

// Read control files through the same confined handles and identity checks as
// the source inventory, never by passing a working-tree path to the matcher.
fn read(root: &Dir, path: &str, cancel: &AtomicBool) -> R<Option<String>> {
    let (prefix, name) = parent(path);
    let entry = directory(root, prefix).and_then(|dir| {
        let pin = dir.entry(name.as_ref())?;
        Ok((dir, pin))
    });
    let (dir, pin) = match entry {
        Ok(pair) => pair,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let meta = pin.metadata()?;
    if !meta.is_file() || meta.len() > MAX_RULE_FILE {
        return Err(invalid("Ungültige oder zu große Git-Ausschlussdatei"));
    }
    let file = dir.open_file(name.as_ref(), false, false, false, false)?;
    let bytes = read_checked(file, &Fingerprint::capture(&pin)?, cancel)?;
    String::from_utf8(bytes)
        .ok()
        .filter(|s| !s.contains('\0'))
        .map(Some)
        .ok_or_else(|| invalid("Git-Ausschlussdatei nicht als UTF-8 lesbar"))
}

fn ignore_case(repo: &Repo, cancel: &AtomicBool) -> R<bool> {
    let args = [
        "config",
        "--type=bool",
        "--default=false",
        "--get",
        "core.ignorecase",
    ];
    match repo.run(&args, cancel)?.trim_end() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(invalid("Mehrdeutige Git-Groß-/Kleinschreibung")),
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Snapshot {
    insensitive: bool,
    info: Option<String>,
    files: BTreeMap<String, String>,
}

impl Snapshot {
    pub(super) fn capture(
        root: &Dir,
        repo: &Repo,
        policy: &Policy,
        cancel: &AtomicBool,
    ) -> R<Self> {
        let insensitive = ignore_case(repo, cancel)?;
        let info = read(root, INFO, cancel)?;
        let mut bytes = info.as_ref().map_or(0, String::len);
        let mut files = BTreeMap::new();
        // An ignore file can itself be ignored, even in an otherwise empty
        // subtree. Include it as a control file only, not as a source name.
        let mut args = vec![
            "ls-files",
            "-c",
            "-o",
            "-t",
            "-z",
            "--exclude-standard",
            "--exclude=!.gitignore",
        ];
        args.extend(git::EXCLUDES.iter().copied());
        args.extend(["--", ":(glob)**/.gitignore"]);
        let list = repo.run(&args, cancel)?;
        for record in git::records(&list)? {
            cancelled(cancel)?;
            let (tag, path) = record.split_once(' ').ok_or_else(stale)?;
            let (scope, name) = parent(path);
            if name != ".gitignore" || path.len() > 4096 || path.split('/').count() > MAX_DEPTH {
                return Err(invalid("Ungültiger Git-Ausschlusspfad"));
            }
            if path
                .match_indices('/')
                .any(|(i, _)| policy.classify(&path[..i], true) != Class::Source)
            {
                continue;
            }
            if policy.classify(path, false) != Class::Source {
                return Err(invalid("Git-Ausschlussdatei nicht freigegeben"));
            }
            let Some(text) = read(root, path, cancel)? else {
                // A deleted tracked file has no rules. Never guess rules for
                // a missing skip-worktree file that Git may read from its index.
                if tag == "H" {
                    continue;
                }
                return Err(stale());
            };
            bytes += text.len();
            if bytes > MAX_RULE_BYTES || files.len() >= MAX_RULE_FILES {
                return Err(invalid("Zu viele Git-Ausschlussregeln"));
            }
            if files.insert(scope.to_owned(), text).is_some() {
                return Err(stale());
            }
        }
        Ok(Self {
            insensitive,
            info,
            files,
        })
    }
}

fn compile(text: &str, insensitive: bool) -> R<Gitignore> {
    let error = |_| invalid("Git-Ausschlussregel nicht eindeutig lesbar");
    let mut builder = GitignoreBuilder::new(".");
    builder.case_insensitive(insensitive).map_err(error)?;
    for line in text.trim_start_matches('\u{feff}').lines() {
        builder.add_line(None, line).map_err(error)?;
    }
    builder.build().map_err(error)
}

pub(in super::super) struct Exclusions {
    snapshot: Snapshot,
    info: Gitignore,
    files: BTreeMap<String, Gitignore>,
    // Share the existing RAM index. Only actual catalog entries are exceptions,
    // never their children or a whole subtree containing one tracked file.
    entries: Arc<BTreeMap<String, Attr>>,
}

impl Exclusions {
    pub(super) fn new(snapshot: Snapshot, entries: Arc<BTreeMap<String, Attr>>) -> R<Self> {
        let info = compile(snapshot.info.as_deref().unwrap_or(""), snapshot.insensitive)?;
        let mut files = BTreeMap::new();
        for (scope, text) in &snapshot.files {
            files.insert(scope.clone(), compile(text, snapshot.insensitive)?);
        }
        Ok(Self {
            snapshot,
            info,
            files,
            entries,
        })
    }

    pub(in super::super) fn scratch(&self, path: &str, dir: bool) -> bool {
        if self.entries.contains_key(path) {
            return false;
        }
        // Git cannot re-include a child of an excluded directory. Decide
        // each ancestor first, with the closest applicable file taking priority.
        let mut stack = vec![(0, &self.info)];
        let mut start = 0usize;
        for end in path.match_indices('/').map(|(i, _)| i).chain([path.len()]) {
            if let Some(rules) = self.files.get(&path[..start.saturating_sub(1)]) {
                stack.push((start, rules));
            }
            let is_dir = end != path.len() || dir;
            for &(offset, rules) in stack.iter().rev() {
                match rules.matched(&path[offset..end], is_dir) {
                    Match::Ignore(_) => return true,
                    Match::Whitelist(_) => break,
                    Match::None => {}
                }
            }
            start = end + 1;
        }
        false
    }

    pub(super) fn check(
        &self,
        root: &Dir,
        repo: &Repo,
        mount: &Dir,
        work: &Path,
        paths: &[String],
        cancel: &AtomicBool,
    ) -> R<()> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut scopes = BTreeSet::from([""]);
        for path in paths {
            cancelled(cancel)?;
            scopes.extend(path.match_indices('/').map(|(i, _)| &path[..i]));
        }
        // Check the effective control files by content, not by timestamp.
        // An added/removed rule file is drift too, including in a new directory.
        let drift = || invalid("Git-Ausschlussregeln geändert; neue Ghost-Sicht erforderlich");
        if self.snapshot.insensitive != ignore_case(repo, cancel)?
            || self.snapshot.info != read(root, INFO, cancel)?
        {
            return Err(drift());
        }
        let mut proposed = false;
        for scope in scopes {
            cancelled(cancel)?;
            let path = if scope.is_empty() {
                ".gitignore".to_owned()
            } else {
                format!("{scope}/.gitignore")
            };
            let original = self.snapshot.files.get(scope);
            let live = read(root, &path, cancel)?;
            // A partially published rule is safe to retry only if it is
            // byte-identical to this frozen proposal. Never accept a third
            // rule set or let an unrelated private file relax the live rules.
            if paths.binary_search(&path).is_ok() {
                let pending = read(mount, &path, cancel)?;
                if original != pending.as_ref() {
                    proposed = true;
                    if live == pending {
                        continue;
                    }
                }
            }
            if original != live.as_ref() {
                return Err(drift());
            }
        }
        self.check_names(repo, None, paths, cancel)?;
        if proposed {
            // Validate both the current and resulting tree before any
            // publication, even if a rule sorts before the affected name.
            self.check_names(repo, Some(work), paths, cancel)?;
        }
        Ok(())
    }

    fn check_names(
        &self,
        repo: &Repo,
        work: Option<&Path>,
        paths: &[String],
        cancel: &AtomicBool,
    ) -> R<()> {
        // Let Git catch any dialect differences. Catalog sources may be
        // force-added; a new name cannot gain that exception via a later add.
        for new in [false, true] {
            let mut input = String::new();
            for path in paths {
                if self.entries.contains_key(path) == new {
                    continue;
                }
                // One bounded write (Linux PIPE_BUF), then close stdin and
                // drain all output. No deadlock on verbose, long rule lines.
                if input.len() + path.len() + 1 > 4096 {
                    check_batch(repo, &input, new, work, cancel)?;
                    input.clear();
                }
                input.push_str(path);
                input.push('\0');
            }
            if !input.is_empty() {
                check_batch(repo, &input, new, work, cancel)?;
            }
        }
        Ok(())
    }
}

fn check_batch(
    repo: &Repo,
    input: &str,
    new: bool,
    work: Option<&Path>,
    cancel: &AtomicBool,
) -> R<()> {
    if input.is_empty() || input.len() > 4096 {
        return Err(stale());
    }
    let response = repo.check_ignore(input.as_bytes(), new, work, cancel)?;
    let mut fields = git::records(&response)?;
    for path in git::records(input)? {
        let source = fields.next().ok_or_else(stale)?;
        let line = fields.next().ok_or_else(stale)?;
        let pattern = fields.next().ok_or_else(stale)?;
        if fields.next() != Some(path) {
            return Err(stale());
        }
        // -v -n -z emits three empty fields on a non-match and includes
        // explicit negations. A successful exit alone proves neither.
        let unmatched = source.is_empty() && line.is_empty() && pattern.is_empty();
        let included = !source.is_empty() && !line.is_empty() && pattern.starts_with('!');
        if !unmatched && !included {
            return Err(invalid("Git schließt einen geänderten Ghost-Pfad aus"));
        }
    }
    if fields.next().is_some() {
        return Err(stale());
    }
    Ok(())
}
