//! One-shot Linux tool namespace. View::command checks the lease, the
//! original directory and the identity of the live FUSE mount first.
use crate::elevate::{ElevatedCommand, ElevatedSpec};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::{env, fs, io};

const BWRAP: &str = "/usr/bin/bwrap";
/// Starts bwrap with an empty environment (`env -i`), see [`wrap`].
const ENV: &str = "/usr/bin/env";
const SYSTEM: &[&str] = &[
    "/usr",
    "/opt",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/lib32",
    "/libx32",
    "/etc/alternatives",
    "/etc/ld.so.cache",
];
const HOME: &str = "/.se-home";

fn denied(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, format!("Ghost: {reason}"))
}

fn launcher() -> io::Result<()> {
    // SAFETY: these getters have no arguments or preconditions.
    let (uid, euid, gid, egid) = unsafe {
        (
            libc::getuid(),
            libc::geteuid(),
            libc::getgid(),
            libc::getegid(),
        )
    };
    if uid == 0 || gid == 0 || uid != euid || gid != egid {
        return Err(denied("Werkzeugstart nur als normaler Benutzer"));
    }
    // Do not search PATH or accept links, replaceable parents or set-id
    // programs: both run outside the sandbox with se's rights.
    for path in ["/", "/usr", "/usr/bin", ENV, BWRAP] {
        let m = fs::symlink_metadata(path).map_err(|e| {
            io::Error::new(e.kind(), format!("Ghost: {path} für bubblewrap fehlt: {e}"))
        })?;
        let program = path == BWRAP || path == ENV;
        let valid = if program {
            m.is_file() && m.mode() & 0o6000 == 0 && m.mode() & 0o111 != 0
        } else {
            m.is_dir()
        };
        if !valid || m.uid() != 0 || m.mode() & 0o022 != 0 {
            return Err(denied(&format!("kein vertrauenswürdiges {path}")));
        }
        if program {
            no_file_caps(path)?;
        }
    }
    Ok(())
}

/// File capabilities would take effect before bwrap can drop privileges.
fn no_file_caps(program: &str) -> io::Result<()> {
    let path = std::ffi::CString::new(program)?;
    // SAFETY: both names are NUL-terminated; size 0 only queries the length.
    let caps = unsafe {
        libc::getxattr(
            path.as_ptr(),
            c"security.capability".as_ptr(),
            std::ptr::null_mut(),
            0,
        )
    };
    if caps >= 0 {
        return Err(denied(&format!(
            "{program} mit Dateirechten (Capabilities)"
        )));
    }
    let error = io::Error::last_os_error();
    if !matches!(error.raw_os_error(), Some(libc::ENODATA | libc::ENOTSUP)) {
        return Err(error);
    }
    Ok(())
}

fn word(path: &Path) -> io::Result<&str> {
    path.to_str().ok_or_else(|| denied("kein UTF-8-Pfad"))
}

fn clean(path: &Path) -> bool {
    path.is_absolute() && !path.components().any(|c| c == Component::ParentDir)
}

fn overlaps(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

fn working_dir(work: &Path, root: &Path, cwd: Option<&str>) -> io::Result<PathBuf> {
    if overlaps(work, root) {
        return Err(denied("Projekt und Sicht überlappen sich"));
    }
    for path in [work, root] {
        if !clean(path)
            || path == Path::new("/tmp")
            || ["/dev", "/proc", HOME].iter().any(|p| path.starts_with(p))
            || path.canonicalize()? != path
        {
            return Err(denied("ungeeigneter Einhängepunkt"));
        }
    }
    let cwd = cwd.map(Path::new).unwrap_or(work);
    let rel = cwd
        .strip_prefix(work)
        .map_err(|_| denied("Arbeitsordner außerhalb der Sicht"))?;
    if !clean(cwd) || cwd.canonicalize()? != cwd || !cwd.metadata()?.is_dir() {
        return Err(denied("kein direkter Arbeitsordner der Sicht"));
    }
    // Newly created subdirectories may not exist at all on the host side.
    Ok(if rel.as_os_str().is_empty() {
        root.to_owned()
    } else {
        root.join(rel)
    })
}

fn add<const N: usize>(args: &mut Vec<String>, words: [&str; N]) {
    args.extend(words.map(str::to_owned));
}

/// Never let a tool mount reveal a second route to the original tree,
/// application data or another view. Only accept the usual merged-/usr
/// aliases, not an arbitrary redirect of an allowlisted directory.
fn readonly(args: &mut Vec<String>, path: &Path, private: &[&Path]) -> io::Result<()> {
    let source = path.canonicalize()?;
    if !clean(path)
        || ["/proc", "/dev", HOME].iter().any(|p| path.starts_with(p))
        || path
            .iter()
            .any(|p| p == ".git" || p == ".se-project" || p == ".worktrees")
        || private
            .iter()
            .any(|p| overlaps(p, path) || overlaps(p, &source))
    {
        return Err(denied("Werkzeugpfad überlappt geschützten Speicher"));
    }
    let dest = word(path)?;
    let file = dest == "/etc/ld.so.cache" || path.ends_with("settings.toml");
    let meta = source.metadata()?;
    if (file && !meta.is_file()) || (!file && !meta.is_dir()) {
        return Err(denied("unerwarteter Typ eines Werkzeugpfads"));
    }
    if source == path {
        add(args, ["--ro-bind", dest, dest]);
    } else if SYSTEM.contains(&dest) && source.starts_with("/usr") {
        add(args, ["--symlink", word(&source)?, dest]);
    } else {
        return Err(denied("umgeleiteter Werkzeugpfad"));
    }
    Ok(())
}

/// The service may have a private HOME even when the runner's rustup
/// proxies are on PATH. Only infer the conventional installation layout;
/// never bind arbitrary PATH entries or the enclosing host home.
fn rust_tools(args: &mut Vec<String>, search: &[PathBuf], private: &[&Path]) -> io::Result<()> {
    let mut homes = Vec::new();
    if let Some(home) = env::var_os("HOME") {
        homes.push(PathBuf::from(home));
    }
    let cargo = env::var_os("CARGO_HOME").map(PathBuf::from);
    let rustup = env::var_os("RUSTUP_HOME").map(PathBuf::from);
    for dir in [cargo.as_deref(), rustup.as_deref()].into_iter().flatten() {
        if let Some(home) = dir.parent() {
            homes.push(home.to_owned());
        }
    }
    homes.extend(
        search
            .iter()
            .filter(|p| p.ends_with(".cargo/bin"))
            .filter_map(|p| p.parent()?.parent().map(Path::to_owned)),
    );
    homes.retain(|p| clean(p));
    let bin = cargo
        .into_iter()
        .chain(homes.iter().map(|p| p.join(".cargo")))
        .map(|p| p.join("bin"))
        .find(|p| clean(p) && p.join("cargo").is_file());
    if let Some(bin) = bin {
        readonly(args, &bin, private)?;
        add(args, ["--symlink", word(&bin)?, "/.se-home/.cargo/bin"]);
    }
    let rustup = rustup
        .into_iter()
        .chain(homes.iter().map(|p| p.join(".rustup")))
        .find(|p| clean(p) && p.join("toolchains").is_dir());
    if let Some(dir) = rustup {
        let tools = dir.join("toolchains");
        readonly(args, &tools, private)?;
        add(
            args,
            ["--symlink", word(&tools)?, "/.se-home/.rustup/toolchains"],
        );
        let settings = dir.join("settings.toml");
        if settings.try_exists()? {
            readonly(args, &settings, private)?;
            add(
                args,
                [
                    "--symlink",
                    word(&settings)?,
                    "/.se-home/.rustup/settings.toml",
                ],
            );
        }
    }
    Ok(())
}

fn tools(args: &mut Vec<String>, root: &Path, work: &Path) -> io::Result<String> {
    let app = crate::support_dirs::app_data_dir().canonicalize()?;
    let views = app.with_file_name("smart_explorer-views");
    let private = [root, work, &app, &views];
    for path in SYSTEM.iter().map(Path::new) {
        if path.try_exists()? {
            readonly(args, path, &private)?;
        }
    }
    let search: Vec<_> = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|p| clean(p))
        .collect();
    rust_tools(args, &search, &private)?;
    // Preserve the order of e.g. setup-node's /opt/hostedtoolcache bins.
    let mut path = String::from("/.se-home/.cargo/bin");
    for dir in search {
        if dir.starts_with("/usr") || dir.starts_with("/opt") {
            path.push(':');
            path.push_str(word(&dir)?);
        }
    }
    path.push_str(":/usr/local/bin:/usr/bin:/bin:/usr/local/sbin:/usr/sbin:/sbin");
    Ok(path)
}

pub(super) fn wrap(work: &Path, root: &Path, spec: ElevatedSpec) -> io::Result<ElevatedSpec> {
    let ElevatedCommand::Argv {
        program,
        args: user_args,
    } = spec.command
    else {
        return Err(denied("nur direkte Programmargumente zulässig"));
    };
    if program.is_empty() || program.contains('\0') || user_args.iter().any(|s| s.contains('\0')) {
        return Err(denied("ungültige Programmargumente"));
    }
    launcher()?;
    let cwd = working_dir(work, root, spec.cwd.as_deref())?;
    // `env -i`: bwrap, and with it its init (PID 1 in the sandbox, whose
    // /proc/1/environ every sandboxed process can read), starts without
    // se's environment.
    let mut args = vec!["-i".to_owned(), BWRAP.to_owned()];
    // No --as-pid-1: bwrap's own init is PID 1 and ends the namespace, with
    // every child, background and re-parented process, when the tool exits
    // and when bwrap dies (cancel, se's end). Only the init keeps the
    // --die-with-parent SIGKILL: the tool's exec changes the AppArmor domain
    // (Ubuntu's bwrap-userns-restrict), which resets the parent-death signal,
    // and a tool as PID 1 ignores TERM. docs/refs/bubblewrap-pid1.md
    add(
        &mut args,
        [
            "--unshare-user",
            "--disable-userns",
            "--unshare-pid",
            "--unshare-ipc",
            "--unshare-net",
            "--unshare-uts",
            "--unshare-cgroup",
            "--cap-drop",
            "ALL",
            "--new-session",
            "--die-with-parent",
            "--clearenv",
        ],
    );
    add(&mut args, ["--proc", "/proc", "--dev", "/dev"]);
    add(&mut args, ["--tmpfs", "/tmp"]);
    add(&mut args, ["--perms", "0700", "--tmpfs", HOME]);
    let path = tools(&mut args, root, work)?;
    // Both names use the live mount. Set up /tmp BEFORE these bindings:
    // either or both names can be below /tmp. Remount only the empty root.
    add(&mut args, ["--bind", word(work)?, word(root)?]);
    add(&mut args, ["--bind", word(work)?, word(work)?]);
    add(&mut args, ["--remount-ro", "/", "--chdir", word(&cwd)?]);
    for (name, value) in [
        ("PATH", path.as_str()),
        ("HOME", HOME),
        ("TMPDIR", "/tmp"),
        ("LANG", "C.UTF-8"),
        ("CARGO_HOME", "/.se-home/.cargo"),
        ("RUSTUP_HOME", "/.se-home/.rustup"),
        ("RUSTUP_AUTO_INSTALL", "0"),
    ] {
        add(&mut args, ["--setenv", name, value]);
    }
    if let Ok(channel) = env::var("RUSTUP_TOOLCHAIN") {
        if !channel.is_empty() && !channel.contains('/') {
            add(&mut args, ["--setenv", "RUSTUP_TOOLCHAIN", &channel]);
        }
    }
    args.push("--".into());
    // bwrap applies --setenv while parsing its own options. Even PATH and
    // loader variables supplied by the caller must take effect only after
    // the pivot, privilege drop and exec of an absolute in-sandbox program.
    if !spec.env.is_empty() {
        if program.contains('=') {
            return Err(denied("Programmname mit '=' wäre eine env-Zuweisung"));
        }
        add(&mut args, ["/usr/bin/env", "--"]);
        for (name, value) in spec.env {
            if name.is_empty() || name.contains(['=', '\0']) || value.contains('\0') {
                return Err(denied("ungültige Umgebungsvariable"));
            }
            args.push(format!("{name}={value}"));
        }
    }
    args.push(program);
    args.extend(user_args);
    Ok(ElevatedSpec {
        command: ElevatedCommand::Argv {
            program: ENV.into(),
            args,
        },
        cwd: Some("/".into()),
        env: Default::default(),
    })
}
