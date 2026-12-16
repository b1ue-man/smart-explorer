//! Translate launch-time paths, not the global Windows namespace. Descendants
//! inherit the same drive, current directory, job and lowbox token.
use super::{host::relative, io, Dir, ElevatedSpec, Path, Result};
use crate::elevate::ElevatedCommand;
use crate::mount::windows_ordinal_key as key;
use crate::share::platform_exec::exec_ghost;
use std::collections::BTreeMap;
use std::path::PathBuf;

const REQUEST: &str = "SE_GHOST_TOOL_REQUEST";

#[derive(serde::Serialize, serde::Deserialize)]
struct Request {
    parent: u32,
    token: String,
    root: String,
    cwd: String,
    program: String,
    line: String,
    env: BTreeMap<String, String>,
}

fn invalid() -> io::Error {
    io::Error::other("Ghost: ungültiger Windows-Werkzeugstart")
}

// Keep the slash spelling inside source strings and options; a neighbouring
// project like C:\src-copy must not turn into a path under C:\src.
fn mapper(root: &str, work: &str) -> Result<impl Fn(&str) -> String> {
    let source = root
        .split('\\')
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(r"[\\/]");
    let pattern = regex::Regex::new(&format!("(?i){source}")).map_err(io::Error::other)?;
    let forward = work.replace('\\', "/");
    let work = work.to_string();
    Ok(move |text: &str| {
        let mut out = String::new();
        let mut start = 0;
        for m in pattern.find_iter(text) {
            if text[m.end()..]
                .chars()
                .next()
                .is_some_and(|c| !c.is_whitespace() && !r#"\/'";,|)&<>]}"#.contains(c))
            {
                continue;
            }
            out.push_str(&text[start..m.start()]);
            out.push_str(if m.as_str().contains('/') {
                &forward
            } else {
                &work
            });
            start = m.end();
        }
        out.push_str(&text[start..]);
        out
    })
}

// Standard Windows argv escaping: double the backslashes only before a
// closing or literal quote. cmd shell lines are explicitly not argv.
fn quote(s: &str) -> String {
    if !s.is_empty() && !s.contains([' ', '\t', '"']) {
        return s.into();
    }
    let mut out = String::from("\"");
    let mut n = 0;
    for c in s.chars() {
        if c == '\\' {
            n += 1;
            continue;
        }
        out.push_str(&"\\".repeat(if c == '"' { 2 * n + 1 } else { n }));
        out.push(c);
        n = 0;
    }
    out.push_str(&"\\".repeat(n * 2));
    out.push('"');
    out
}

fn text(path: &Path) -> Result<String> {
    path.to_str().map(str::to_owned).ok_or_else(invalid)
}

fn executable(name: &str, roots: &[PathBuf], work: &Path, cwd: &Path) -> Result<String> {
    let mut p = PathBuf::from(name);
    if name.is_empty() || name.contains(['"', '\0']) {
        return Err(invalid());
    }
    if p.extension().is_none() {
        p.set_extension("exe");
    }
    if !p.extension().is_some_and(|s| s.eq_ignore_ascii_case("exe"))
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(invalid());
    }
    if p.components().count() == 1 {
        p = roots
            .iter()
            .map(|d| d.join(&p))
            .find(|x| x.is_file())
            .ok_or_else(|| {
                io::Error::other(format!("Ghost: kein installiertes Werkzeug {name}"))
            })?;
    } else {
        p = cwd.join(p);
    }
    if relative(&p, work).is_none() && !roots.iter().any(|d| relative(&p, d).is_some()) {
        return Err(io::Error::other(
            "Ghost: Programm nur aus Sicht oder Systeminstallation",
        ));
    }
    text(&p)
}

pub(super) fn wrap(
    work: &Path,
    root: &Path,
    spec: ElevatedSpec,
    token: &str,
) -> Result<ElevatedSpec> {
    let root = text(root)?.replace('/', r"\");
    let path = text(work)?;
    let map = mapper(&root, &path)?;
    let cwd = map(spec.cwd.as_deref().unwrap_or(&path)).replace('/', r"\");
    let cwd = Path::new(&cwd);
    let rel = relative(cwd, work).ok_or_else(invalid)?;
    let held = Dir::open_root(work)?;
    let mut here = held.clone();
    for part in rel.components() {
        let std::path::Component::Normal(name) = part else {
            return Err(invalid());
        };
        here = here.child(name)?;
    }
    let sys = std::env::var("SystemRoot").map_err(|_| invalid())?;
    let pf = std::env::var("ProgramFiles").map_err(|_| invalid())?;
    let system = Path::new(&sys).join("System32");
    let programs = Path::new(&pf);
    if !system.is_absolute() || !programs.is_absolute() {
        return Err(invalid());
    }
    let roots = [
        system.clone(),
        system.join(r"WindowsPowerShell\v1.0"),
        programs.join(r"PowerShell\7"),
        programs.join(r"Git\cmd"),
        programs.join(r"Git\usr\bin"),
        programs.join(r"nodejs"),
        programs.join("dotnet"),
    ];
    let cmd = text(&system.join("cmd.exe"))?;
    let (program, line) = match spec.command {
        ElevatedCommand::Argv { program, args } => {
            let program = executable(&map(&program), &roots, work, cwd)?;
            let mut line = quote(&program);
            for arg in args {
                line.push(' ');
                line.push_str(&quote(&map(&arg)));
            }
            (program, line)
        }
        ElevatedCommand::CmdLine(line) => (
            cmd.clone(),
            format!("{} /D /S /C \"{}\"", quote(&cmd), map(&line)),
        ),
    };
    if line.contains('\0') {
        return Err(invalid());
    }
    let cache = match held.child(".cache".as_ref()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => held.create_dir(".cache".as_ref())?,
        other => other?,
    };
    let id = super::super::store::new_project_id().map_err(io::Error::other)?;
    cache.create_dir(id.as_ref())?;
    let home = format!(r"{path}\.cache\{id}");
    let mut env = BTreeMap::new();
    for k in [
        "TEMP",
        "TMP",
        "HOME",
        "APPDATA",
        "LOCALAPPDATA",
        "USERPROFILE",
    ] {
        env.insert(k.into(), home.clone());
    }
    env.insert(
        "PATH".into(),
        std::env::join_paths(&roots)
            .map_err(io::Error::other)?
            .into_string()
            .map_err(|_| invalid())?,
    );
    env.insert("SYSTEMROOT".into(), sys.clone());
    env.insert("WINDIR".into(), sys);
    env.insert("COMSPEC".into(), cmd);
    env.insert("PROGRAMFILES".into(), pf);
    env.insert("PATHEXT".into(), ".COM;.EXE;.BAT;.CMD".into());
    for (name, value) in spec.env {
        env.insert(key(&name), map(&value));
    }
    let request = Request {
        parent: std::process::id(),
        token: token.into(),
        root,
        cwd: text(cwd)?,
        program,
        line,
        env,
    };
    let helper = std::env::current_exe()?;
    Ok(ElevatedSpec {
        command: ElevatedCommand::Argv {
            program: text(&helper)?,
            args: vec!["--project-ghost-tool".into()],
        },
        cwd: Some(text(&system)?),
        env: BTreeMap::from([(REQUEST.into(), serde_json::to_string(&request)?)]),
    })
}

/// Internal mode of se.exe. No command, caller variable or current directory
/// is passed to a non-sandboxed shell, even on a failed launch.
pub fn run_ghost_tool() -> Result<i32> {
    let req: Request = serde_json::from_str(&std::env::var(REQUEST).map_err(|_| invalid())?)?;
    if !req
        .token
        .strip_prefix("se.ghost.")
        .is_some_and(crate::project::is_project_id)
        || [&req.root, &req.cwd, &req.program, &req.line]
            .iter()
            .any(|s| s.contains('\0'))
        || ![&req.cwd, &req.program, &req.root]
            .iter()
            .all(|s| Path::new(s).is_absolute())
    {
        return Err(invalid());
    }
    let mut block = Vec::new();
    for (k, v) in req.env {
        if k.is_empty() || k.contains(['=', '\0']) || v.contains('\0') {
            return Err(invalid());
        }
        block.extend(format!("{k}={v}\0").encode_utf16());
    }
    if block.is_empty() {
        return Err(invalid());
    }
    block.push(0);
    exec_ghost::run(
        req.parent,
        &req.token,
        &req.root,
        &req.cwd,
        &req.program,
        &req.line,
        &block,
    )
}
