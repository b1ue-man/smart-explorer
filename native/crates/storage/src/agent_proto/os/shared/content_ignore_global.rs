//! `core.excludesFile` of the machine a search runs on, read as git reads
//! it (git `config.c`, `do_git_config_sequence`; `environment.c`): the
//! system file (`$GIT_CONFIG_SYSTEM`, else `/etc/gitconfig`; none with
//! `$GIT_CONFIG_NOSYSTEM`), then the global files (`$GIT_CONFIG_GLOBAL`
//! alone, else `$XDG_CONFIG_HOME/git/config` or `~/.config/git/config`, then
//! `~/.gitconfig`); the last value wins, `[include] path` is read where it
//! stands. Without a value the file is `$XDG_CONFIG_HOME/git/ignore`, or
//! `~/.config/git/ignore` when that variable is unset or empty. The home
//! folder is `$HOME`; on Windows without it `%HOMEDRIVE%%HOMEPATH%` when
//! that folder exists, else `%USERPROFILE%` (Git for Windows,
//! `compat/mingw.c`). A value starting with `~/` lies in the home folder;
//! `~user/`, `%(prefix)/` and relative values name no file here.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// git's `MAX_INCLUDE_DEPTH`.
const MAX_INCLUDE_DEPTH: usize = 10;
/// Longest config file read (git reads any length; this bounds memory).
const CONFIG_MAX: u64 = 16 * 1024 * 1024;

/// What the lookup reads of the machine: variables, files, folders.
pub(super) struct Machine<'a> {
    pub var: &'a dyn Fn(&str) -> Option<OsString>,
    pub read: &'a dyn Fn(&Path) -> Option<Vec<u8>>,
    pub is_dir: &'a dyn Fn(&Path) -> bool,
    pub windows: bool,
}

impl Machine<'_> {
    /// A variable that is set and not empty.
    fn set(&self, name: &str) -> Option<OsString> {
        (self.var)(name).filter(|value| !value.is_empty())
    }

    fn home(&self) -> Option<PathBuf> {
        if let Some(home) = self.set("HOME") {
            return Some(home.into());
        }
        if !self.windows {
            return None;
        }
        if let (Some(drive), Some(path)) = (self.set("HOMEDRIVE"), self.set("HOMEPATH")) {
            let mut joined = drive;
            joined.push(path);
            let joined = PathBuf::from(joined);
            if (self.is_dir)(&joined) {
                return Some(joined);
            }
        }
        self.set("USERPROFILE").map(PathBuf::from)
    }

    /// `$XDG_CONFIG_HOME/git/<name>`, else `~/.config/git/<name>`.
    fn xdg(&self, name: &str) -> Option<PathBuf> {
        let base = match self.set("XDG_CONFIG_HOME") {
            Some(base) => PathBuf::from(base),
            None => self.home()?.join(".config"),
        };
        Some(base.join("git").join(name))
    }

    /// The config files in git's order.
    fn config_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let no_system = self.set("GIT_CONFIG_NOSYSTEM").is_some_and(|value| {
            !matches!(
                value.to_string_lossy().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            )
        });
        if !no_system {
            match self.set("GIT_CONFIG_SYSTEM") {
                Some(path) => files.push(PathBuf::from(path)),
                None if !self.windows => files.push(PathBuf::from("/etc/gitconfig")),
                None => {}
            }
        }
        if let Some(global) = self.set("GIT_CONFIG_GLOBAL") {
            files.push(PathBuf::from(global));
        } else {
            files.extend(self.xdg("config"));
            files.extend(self.home().map(|home| home.join(".gitconfig")));
        }
        files
    }

    /// A path value (`git_config_pathname`): `~/…` in the home folder,
    /// an absolute path as it is; anything else names no file here.
    fn pathname(&self, value: &str, base: Option<&Path>) -> Option<PathBuf> {
        if value == "~" {
            return self.home();
        }
        if let Some(rest) = value.strip_prefix("~/") {
            return Some(self.home()?.join(rest));
        }
        if value.starts_with('~') || value.starts_with("%(prefix)/") {
            return None;
        }
        // git's `is_absolute_path`: Git for Windows also takes a drive and
        // `/x` (the current drive) as absolute.
        let absolute = if self.windows {
            super::git::is_absolute(value)
        } else {
            value.starts_with('/')
        };
        if absolute {
            return Some(PathBuf::from(value));
        }
        // Only an include path is relative to the file that names it.
        base.map(|base| base.join(value))
    }

    /// Applies the config file `file` to `found` (the last value wins).
    fn apply(&self, file: &Path, depth: usize, found: &mut Option<Option<PathBuf>>) {
        if depth > MAX_INCLUDE_DEPTH {
            return;
        }
        let Some(bytes) = (self.read)(file) else {
            return;
        };
        let text = String::from_utf8_lossy(&bytes);
        for (section, key, value) in parse(&text) {
            match (section.as_str(), key.as_str()) {
                ("core", "excludesfile") => *found = Some(self.pathname(&value, None)),
                ("include", "path") => {
                    if let Some(include) = self.pathname(&value, file.parent()) {
                        self.apply(&include, depth + 1, found);
                    }
                }
                _ => {}
            }
        }
    }

    /// The path of the machine's `core.excludesFile` (it may not exist).
    pub(super) fn excludes_file(&self) -> Option<PathBuf> {
        let mut found = None;
        for file in self.config_files() {
            self.apply(&file, 0, &mut found);
        }
        match found {
            Some(value) => value,
            None => self.xdg("ignore"),
        }
    }
}

/// The entries of a git config file as `(section, key, value)`: section and
/// key lower case, a subsection as `section.subsection` (`[core "x"]` is
/// not `core`), quotes and escapes resolved, comments (`#`, `;`) left out,
/// a trailing `\` continuing the line; a key without `=` is `true`.
pub(super) fn parse(text: &str) -> Vec<(String, String, String)> {
    let mut entries = Vec::new();
    let mut section = String::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start().trim_start_matches('\u{feff}');
        if trimmed.starts_with('[') {
            section = header(trimmed).unwrap_or_default();
            continue;
        }
        let Some(start) = trimmed.chars().next() else {
            continue;
        };
        if !start.is_ascii_alphabetic() {
            continue;
        }
        let end = trimmed
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or(trimmed.len());
        let key = trimmed[..end].to_ascii_lowercase();
        let rest = trimmed[end..].trim_start();
        let value = match rest.strip_prefix('=') {
            Some(raw) => value(raw, &mut lines),
            None => "true".to_string(),
        };
        entries.push((section.clone(), key, value));
    }
    entries
}

/// `[section]`, `[section "sub"]` or the old `[section.sub]`.
fn header(line: &str) -> Option<String> {
    let inner = &line[1..line.find(']')?];
    match inner.split_once('"') {
        Some((name, sub)) => {
            let sub = sub
                .strip_suffix('"')?
                .replace("\\\"", "\"")
                .replace("\\\\", "\\");
            Some(format!("{}.{sub}", name.trim().to_ascii_lowercase()))
        }
        None => Some(inner.trim().to_ascii_lowercase()),
    }
}

/// The value after `=`: whitespace outside quotes trimmed at both ends,
/// quotes removed, `\n \t \b \" \\` resolved, a comment ends it.
fn value<'a>(raw: &str, lines: &mut impl Iterator<Item = &'a str>) -> String {
    let mut out = String::new();
    let mut quoted = false;
    // Length of `out` up to its last character that must stay (quoted or
    // not whitespace): trailing unquoted whitespace is cut.
    let mut keep = 0;
    let mut current = raw.to_string();
    loop {
        let mut chars = current.chars();
        let mut continued = false;
        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    quoted = !quoted;
                    keep = out.len();
                }
                '\\' => match chars.next() {
                    None => continued = true,
                    Some(next) => {
                        out.push(match next {
                            'n' => '\n',
                            't' => '\t',
                            'b' => '\u{8}',
                            other => other,
                        });
                        keep = out.len();
                    }
                },
                '#' | ';' if !quoted => break,
                c if c.is_whitespace() && !quoted => {
                    if !out.is_empty() {
                        out.push(c);
                    }
                }
                c => {
                    out.push(c);
                    keep = out.len();
                }
            }
        }
        if !continued {
            break;
        }
        match lines.next() {
            Some(next) => current = next.to_string(),
            None => break,
        }
    }
    out.truncate(keep);
    out
}

/// The machine's `core.excludesFile` path, from the process's environment.
pub(super) fn machine_excludes_file() -> Option<PathBuf> {
    let read = |path: &Path| -> Option<Vec<u8>> {
        use std::io::Read;
        let metadata = std::fs::metadata(path).ok()?;
        if !metadata.is_file() || metadata.len() > CONFIG_MAX {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .take(CONFIG_MAX)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    };
    let machine = Machine {
        var: &|name| std::env::var_os(name),
        read: &read,
        is_dir: &|path| path.is_dir(),
        windows: cfg!(windows),
    };
    machine.excludes_file()
}
