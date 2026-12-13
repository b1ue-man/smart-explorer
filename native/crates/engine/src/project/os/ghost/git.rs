//! Git is an object reader, not a checkout engine. Only complete local repositories;
//! never let a missing object trigger a fetch, filter, helper, hook or replacement.
use super::{cancelled, catalog::Fingerprint, invalid, stale, Class, Dir, Policy, MAX_FILE, R};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const LIST_LIMIT: usize = 48 * 1024 * 1024;
const NAME_LIMIT: usize = 250_000;
const UNTRACKED_LIMIT: usize = 16_384;

pub(super) fn oid(id: &str) -> bool {
    matches!(id.len(), 40 | 64)
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn command(root: &Dir) -> Command {
    let mut git = Command::new("/usr/bin/git");
    git.current_dir(format!("/proc/self/fd/{}", root.file().as_raw_fd()))
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["--no-pager", "--git-dir=.git", "--work-tree=."]);
    for setting in [
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        "core.untrackedCache=false",
        "core.useReplaceRefs=false",
        "core.deltaBaseCacheLimit=8m",
        "core.packedGitWindowSize=8m",
        "core.packedGitLimit=32m",
        "core.attributesFile=/dev/null",
        "core.excludesFile=/dev/null",
        "submodule.recurse=false",
        "protocol.allow=never",
        "maintenance.auto=false",
        "gc.auto=0",
    ] {
        git.args(["-c", setting]);
    }
    git.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    git
}

struct Pipe {
    child: Child,
    out: BufReader<ChildStdout>,
}

impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Pipe {
    fn spawn(command: &mut Command) -> R<Self> {
        let mut child = command.spawn()?;
        let out = child.stdout.take().ok_or_else(stale)?;
        Ok(Self {
            child,
            out: BufReader::with_capacity(64 * 1024, out),
        })
    }

    // Do not wait indefinitely on a broken repository or a blocked git process.
    fn ready(&mut self, cancel: &AtomicBool) -> R<&[u8]> {
        cancelled(cancel)?;
        if self.out.buffer().is_empty() {
            let start = Instant::now();
            let mut fd = libc::pollfd {
                fd: self.out.get_ref().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            loop {
                // SAFETY: fd describes the live stdout pipe and is writable for one pollfd.
                let rc = unsafe { libc::poll(&mut fd, 1, 100) };
                if rc > 0 {
                    break;
                }
                if rc < 0 {
                    let e = io::Error::last_os_error();
                    if e.kind() != io::ErrorKind::Interrupted {
                        return Err(e);
                    }
                }
                cancelled(cancel)?;
                if start.elapsed() > Duration::from_secs(30) {
                    return Err(io::Error::from_raw_os_error(libc::ETIMEDOUT));
                }
            }
        }
        self.out.fill_buf()
    }

    fn line(&mut self, cancel: &AtomicBool) -> R<String> {
        let mut line = Vec::new();
        loop {
            let buf = self.ready(cancel)?;
            let n = buf.iter().position(|&b| b == b'\n').unwrap_or(buf.len());
            if buf.is_empty() || line.len() + n > 128 {
                return Err(invalid("Ungültige Git-Objektantwort"));
            }
            line.extend_from_slice(&buf[..n]);
            let done = n < buf.len();
            self.out.consume(n + usize::from(done));
            if done {
                return String::from_utf8(line).map_err(|_| stale());
            }
        }
    }
}

fn run(root: &Dir, args: &[&str], cancel: &AtomicBool) -> R<String> {
    cancelled(cancel)?;
    let pipe = Pipe::spawn(command(root).args(args))?;
    let (data, status) = output(pipe, cancel)?;
    if status != Some(0) {
        return Err(io::Error::other(format!(
            "Ghost benötigt ein vollständiges lokales Git-Projekt mit gültigem HEAD (git {})",
            args[0]
        )));
    }
    Ok(data)
}

fn output(mut pipe: Pipe, cancel: &AtomicBool) -> R<(String, Option<i32>)> {
    let mut data = Vec::new();
    loop {
        let buf = pipe.ready(cancel)?;
        let n = buf.len();
        if n == 0 {
            break;
        }
        if data.len() + n > LIST_LIMIT {
            return Err(invalid("Git-Dateiliste zu groß für eine Ghost-Sicht"));
        }
        data.extend_from_slice(buf);
        pipe.out.consume(n);
    }
    let status = pipe.child.wait()?.code();
    let text = String::from_utf8(data).map_err(|_| invalid("Git-Dateiliste ist kein UTF-8"))?;
    Ok((text, status))
}

fn absent(dir: &Dir, name: &str) -> R<bool> {
    match dir.entry(name.as_ref()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(e),
        Ok(_) => Ok(false),
    }
}

fn regular(dir: &Dir, name: &str) -> R<()> {
    if dir.entry(name.as_ref())?.metadata()?.is_file() {
        return Ok(());
    }
    Err(invalid("Ungültige lokale Git-Ablage"))
}

pub(super) struct Repo {
    root: Dir,
    config: Fingerprint,
    pub identity: String,
}

impl Repo {
    pub fn open(root: &Dir, cancel: &AtomicBool) -> R<Self> {
        let dir = root.child(".git".as_ref())?;
        let objects = dir.child("objects".as_ref())?;
        dir.child("refs".as_ref())?;
        regular(&dir, "HEAD")?;
        if !absent(&dir, "index")? {
            regular(&dir, "index")?;
        }
        if !absent(&dir, "info")? {
            let info = dir.child("info".as_ref())?;
            if !absent(&info, "exclude")? {
                regular(&info, "exclude")?;
            }
        }
        if !absent(&dir, "commondir")?
            || !absent(&dir, "config.worktree")?
            || (!absent(&objects, "info")?
                && !absent(&objects.child("info".as_ref())?, "alternates")?)
        {
            return Err(invalid("Verlagerte Git-Ablage nicht unterstützt"));
        }
        if !absent(&objects, "pack")? {
            for item in objects.child("pack".as_ref())?.list()? {
                cancelled(cancel)?;
                if item?.name.as_encoded_bytes().ends_with(b".promisor") {
                    return Err(invalid("Unvollständige Git-Objektablage"));
                }
            }
        }
        for item in dir.list()? {
            cancelled(cancel)?;
            if item?.name.as_encoded_bytes().starts_with(b"sharedindex.") {
                // Reading a split index can refresh its shared file's timestamps.
                return Err(invalid("Geteilter Git-Index nicht unterstützt"));
            }
        }
        let config = Self::config(&dir)?;
        let names = run(
            root,
            &[
                "config",
                "--file=.git/config",
                "--no-includes",
                "--name-only",
                "--list",
                "-z",
            ],
            cancel,
        )?;
        for key in names.split_terminator('\0') {
            let k = key.to_ascii_lowercase();
            if k.starts_with("include.")
                || k.starts_with("includeif.")
                || k == "extensions.partialclone"
                || k == "core.worktree"
                || k == "core.excludesfile"
                || k.ends_with(".promisor")
                || k.ends_with(".partialclonefilter")
            {
                return Err(invalid("Externe oder unvollständige Git-Konfiguration"));
            }
        }
        let repo = Self {
            root: root.clone(),
            config,
            identity: dir.identity()?,
        };
        repo.check()?;
        Ok(repo)
    }

    fn config(dir: &Dir) -> R<Fingerprint> {
        let meta = dir.entry("config".as_ref())?.metadata()?;
        if !meta.is_file() || meta.len() > 1024 * 1024 {
            return Err(invalid("Ungültige lokale Git-Konfiguration"));
        }
        Ok(Fingerprint::from(&meta))
    }

    fn check(&self) -> R<()> {
        let dir = self.root.child(".git".as_ref())?;
        if dir.identity()? != self.identity || Self::config(&dir)? != self.config {
            return Err(stale());
        }
        Ok(())
    }

    pub(super) fn run(&self, args: &[&str], cancel: &AtomicBool) -> R<String> {
        self.check()?;
        run(&self.root, args, cancel)
    }

    pub(super) fn check_ignore(&self, input: &[u8], new: bool, cancel: &AtomicBool) -> R<String> {
        self.check()?;
        cancelled(cancel)?;
        let mut cmd = command(&self.root);
        cmd.args(["check-ignore", "-z", "--stdin", "-v", "--non-matching"]);
        if new {
            cmd.arg("--no-index");
        }
        let mut pipe = Pipe::spawn(cmd.stdin(Stdio::piped()))?;
        pipe.child.stdin.take().ok_or_else(stale)?.write_all(input)?;
        let (data, status) = output(pipe, cancel)?;
        self.check()?;
        match status {
            Some(0 | 1) => Ok(data),
            _ => Err(invalid("Git-Ausschlussprüfung fehlgeschlagen")),
        }
    }

    pub fn batch(&self) -> R<Batch> {
        self.check()?;
        let mut cmd = command(&self.root);
        cmd.args(["cat-file", "--batch"]).stdin(Stdio::piped());
        Ok(Batch(Pipe::spawn(&mut cmd)?))
    }

    pub fn tree(&self, commit: &str, cancel: &AtomicBool) -> R<BTreeMap<String, String>> {
        let lines = self.run(&["ls-tree", "-r", "-z", "--full-tree", commit], cancel)?;
        let mut tree = BTreeMap::new();
        for line in records(&lines)? {
            let (path, id) = parse(line, "blob", commit.len())?;
            if tree.len() >= NAME_LIMIT || tree.insert(path.to_owned(), id.to_owned()).is_some() {
                return Err(invalid("Git-Baum zu groß oder nicht eindeutig"));
            }
        }
        Ok(tree)
    }

    pub fn head(&self, cancel: &AtomicBool) -> R<String> {
        let raw = self.run(&["rev-parse", "--verify", "HEAD^{commit}"], cancel)?;
        let commit = raw.trim_end().to_owned();
        if !oid(&commit) {
            return Err(invalid("Ungültiger Git-Commit"));
        }
        Ok(commit)
    }

    pub fn scan(&self, policy: &Policy, cancel: &AtomicBool) -> R<Names> {
        let commit = self.head(cancel)?;
        let index = self.run(&["ls-files", "-c", "--stage", "-z"], cancel)?;
        let mut paths = BTreeMap::new();
        for line in records(&index)? {
            let (name, _) = parse(line, "0", commit.len())?;
            if paths.len() >= NAME_LIMIT || paths.insert(name.to_owned(), Hint::Indexed).is_some() {
                return Err(invalid("Git-Index zu groß oder nicht eindeutig"));
            }
        }

        // Prune dependency and internal trees *in Git*, before a giant untracked
        // directory can fill a pipe. Policy still decides on every returned name.
        let mut args = vec!["ls-files", "-o", "-z", "--exclude-standard"];
        args.extend(EXCLUDES.iter().copied());
        let mut count = 0;
        for dirs in [false, true] {
            if dirs {
                // Also retain visible empty directories, e.g. a workspace that
                // has only its ignored node_modules installed locally.
                args.push("--directory");
            }
            let other = self.run(&args, cancel)?;
            for name in records(&other)? {
                cancelled(cancel)?;
                if dirs && !name.ends_with('/') {
                    continue;
                }
                let path = name.trim_end_matches('/');
                if policy.classify(path, name.ends_with('/')) != Class::Source {
                    continue;
                }
                if !dirs && name.ends_with('/') {
                    return Err(invalid("Eingebettetes Git-Projekt nicht unterstützt"));
                }
                let hint = if dirs { Hint::Directory } else { Hint::Other };
                paths.entry(path.to_owned()).or_insert(hint);
                count += 1;
                if count > UNTRACKED_LIMIT {
                    return Err(invalid("Zu viele unversionierte Pfade für die Ghost-Sicht"));
                }
            }
        }
        self.check()?;
        Ok(Names {
            commit,
            paths,
            index_hash: Sha256::digest(index.as_bytes()).into(),
        })
    }
}

pub(super) const EXCLUDES: &[&str] = &[
    "--exclude=node_modules/",
    "--exclude=.se-project/",
    "--exclude=.worktrees/",
    "--exclude=.cache/",
    "--exclude=.vite/",
    "--exclude=.vite-temp/",
    "--exclude=.build/",
    "--exclude=.next/",
    "--exclude=.nuxt/",
    "--exclude=.output/",
    "--exclude=.turbo/",
    "--exclude=.svelte-kit/",
    "--exclude=.gradle/",
    "--exclude=.parcel-cache/",
    "--exclude=.pnpm-store/",
    "--exclude=.nx/",
    "--exclude=.angular/cache/",
    "--exclude=.nyc_output/",
    "--exclude=.vercel/",
    "--exclude=.netlify/",
    "--exclude=*.tsbuildinfo",
];

pub(super) fn records(lines: &str) -> R<impl Iterator<Item = &str>> {
    if !lines.is_empty() && !lines.ends_with('\0') {
        return Err(invalid("Unvollständige Git-Dateiliste"));
    }
    Ok(lines.split_terminator('\0'))
}

fn parse<'a>(line: &'a str, kind: &str, width: usize) -> R<(&'a str, &'a str)> {
    let (meta, path) = line.split_once('\t').ok_or_else(stale)?;
    let mut fields = meta.split(' ');
    let mode = fields.next();
    let a = fields.next().ok_or_else(stale)?;
    let b = fields.next().ok_or_else(stale)?;
    let (ty, id) = if kind == "blob" { (a, b) } else { (b, a) };
    if !matches!(mode, Some("100644" | "100755" | "120000"))
        || fields.next().is_some()
        || ty != kind
        || !oid(id)
        || id.len() != width
    {
        return Err(invalid(
            "Git-Submodul, Konflikt oder ungültiger Objektverweis",
        ));
    }
    Ok((path, id))
}

#[derive(PartialEq, Eq)]
pub(super) struct Names {
    pub commit: String,
    pub paths: BTreeMap<String, Hint>,
    index_hash: [u8; 32],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Hint {
    Indexed,
    Other,
    Directory,
}

pub(super) struct Batch(Pipe);

impl Batch {
    pub fn blob(&mut self, id: &str, cancel: &AtomicBool) -> R<Vec<u8>> {
        if !oid(id) {
            return Err(stale());
        }
        let pipe = &mut self.0;
        cancelled(cancel)?;
        writeln!(pipe.child.stdin.as_mut().ok_or_else(stale)?, "{id}")?;
        let line = pipe.line(cancel)?;
        let len = line
            .strip_prefix(&format!("{id} blob "))
            .and_then(|n| n.parse::<u64>().ok())
            .filter(|&n| n <= MAX_FILE)
            .ok_or_else(|| invalid("Git-Blob fehlt, ist beschädigt oder zu groß"))?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(len as usize)
            .map_err(io::Error::other)?;
        while bytes.len() < len as usize {
            let buf = pipe.ready(cancel)?;
            let n = buf.len().min(len as usize - bytes.len());
            if n == 0 {
                return Err(stale());
            }
            bytes.extend_from_slice(&buf[..n]);
            pipe.out.consume(n);
        }
        if !pipe.line(cancel)?.is_empty() {
            return Err(stale());
        }
        let header = format!("blob {len}\0");
        let actual = if id.len() == 40 {
            let digest = Sha1::new()
                .chain_update(header.as_bytes())
                .chain_update(&bytes);
            format!("{:x}", digest.finalize())
        } else {
            let digest = Sha256::new()
                .chain_update(header.as_bytes())
                .chain_update(&bytes);
            format!("{:x}", digest.finalize())
        };
        if actual != id {
            return Err(invalid("Git-Objekt stimmt nicht mit seiner ID überein"));
        }
        Ok(bytes)
    }
}
