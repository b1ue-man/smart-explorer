//! The project locator (plan C2): `project://<PROJECT>/<path>` is the
//! merged view of every device's project folder; `project://<PROJECT>/@<DEVICE>/<path>`
//! is one device's folder alone (to read a version that differs). `<PROJECT>`
//! is the project's name or ID; `<DEVICE>` is `this`, a member's label or
//! device ID. The path is literal, `/`-separated, like every se locator.

/// Scheme of the project view.
pub const PROJECT_SCHEME: &str = "project";
/// Device segment marker.
pub const DEVICE_MARK: char = '@';
/// Device name of this device in `@<DEVICE>`.
pub const THIS_DEVICE: &str = "this";

/// A parsed project locator.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectLocator {
    /// Project name or ID as written.
    pub project: String,
    /// `Some` for `@<DEVICE>`.
    pub device: Option<String>,
    /// Path below the project folder, without leading `/`.
    pub path: String,
}

impl ProjectLocator {
    /// The locator text (`project://<project>[/@<device>]/<path>`).
    pub fn to_text(&self) -> String {
        let mut text = format!("{PROJECT_SCHEME}://{}", self.project);
        if let Some(device) = &self.device {
            text.push('/');
            text.push(DEVICE_MARK);
            text.push_str(device);
        }
        if !self.path.is_empty() {
            text.push('/');
            text.push_str(&self.path);
        }
        text
    }
}

/// The path of `locator` in the view: `/[@<DEVICE>/]<path>`.
pub fn view_path(locator: &ProjectLocator) -> String {
    let mut path = String::from("/");
    if let Some(device) = &locator.device {
        path.push(DEVICE_MARK);
        path.push_str(device);
        if !locator.path.is_empty() {
            path.push('/');
        }
    }
    path.push_str(&locator.path);
    path
}

/// Whether `path` holds a `..` part between `/` or `\` (R1-B-05): a Windows
/// path API climbs at `..\` as well, so the view refuses both forms on
/// every OS. Only this check splits at `\`; a path stays `/`-separated and
/// a `\` in a Linux file name stays literal.
pub fn climbs(path: &str) -> bool {
    path.split(['/', '\\']).any(|part| part == "..")
}

/// Whether `locator` uses the project scheme (any letter case, as
/// `connect::EndpointSpec` compares schemes).
pub fn is_project_locator(locator: &str) -> bool {
    rest_of(locator).is_some()
}

fn rest_of(locator: &str) -> Option<&str> {
    let (scheme, rest) = locator.split_once("://")?;
    scheme.eq_ignore_ascii_case(PROJECT_SCHEME).then_some(rest)
}

/// Parses `project://<PROJECT>[/@<DEVICE>]/<path>`.
pub fn parse(locator: &str) -> Result<ProjectLocator, String> {
    let rest = rest_of(locator).ok_or_else(|| format!("{locator} is no project:// locator"))?;
    let (project, path) = match rest.split_once('/') {
        Some((project, path)) => (project, path),
        None => (rest, ""),
    };
    if project.is_empty() {
        return Err("a project:// locator names a project: project://<name>/<path>".into());
    }
    let path = path.trim_start_matches('/');
    let (device, path) = match path.strip_prefix(DEVICE_MARK) {
        Some(after) => {
            let (device, below) = after.split_once('/').unwrap_or((after, ""));
            if device.is_empty() {
                return Err("`@` in a project:// locator is followed by a device: @this, a device name or ID".into());
            }
            (Some(device.to_string()), below.trim_start_matches('/'))
        }
        None => (None, path),
    };
    let path = path.trim_end_matches('/');
    if climbs(path) {
        return Err("a project:// path never climbs above the project folder (`..`)".into());
    }
    Ok(ProjectLocator {
        project: project.to_string(),
        device,
        path: path.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_locator_parses_view_and_device_forms() {
        let view = parse("project://demo/src/main.rs").unwrap();
        assert_eq!(view.project, "demo");
        assert_eq!(view.device, None);
        assert_eq!(view.path, "src/main.rs");
        let device = parse("PROJECT://demo/@Laptop/src").unwrap();
        assert_eq!(device.device.as_deref(), Some("Laptop"));
        assert_eq!(device.path, "src");
        assert_eq!(parse("project://demo").unwrap().path, "");
        assert_eq!(parse("project://demo/@this").unwrap().path, "");
        assert!(parse("project:///x").is_err());
        assert!(parse("project://demo/@/x").is_err());
        assert!(parse("project://demo/a/../../x").is_err());
        // R1-B-05: `..` between `\` is refused as well; a `\` alone and a
        // name holding `..` stay literal.
        assert!(parse("project://demo/..\\x").is_err());
        assert!(parse("project://demo/@this/src\\..\\..\\x").is_err());
        assert!(parse("project://demo/src/..\\x").is_err());
        assert_eq!(parse("project://demo/a\\b.txt").unwrap().path, "a\\b.txt");
        assert_eq!(parse("project://demo/x..y").unwrap().path, "x..y");
        assert!(!is_project_locator("share://direct/x"));
        assert_eq!(device.to_text(), "project://demo/@Laptop/src");
        // The path in the view (R1-N-03: pure, in `core`).
        assert_eq!(view_path(&view), "/src/main.rs");
        assert_eq!(view_path(&device), "/@Laptop/src");
        assert_eq!(view_path(&parse("project://demo/@this").unwrap()), "/@this");
        assert_eq!(view_path(&parse("project://demo").unwrap()), "/");
    }
}
