//! Breadcrumb targets keep their absolute root, including `/` and UNC shares.
use std::borrow::Cow;

pub(super) struct Breadcrumb {
    pub(super) label: String,
    pub(super) path: String,
}

#[allow(dead_code)]
pub(super) fn breadcrumbs(path: &str) -> Vec<Breadcrumb> {
    breadcrumbs_for(path, false)
}

pub(super) fn breadcrumbs_for(path: &str, preserve_backslashes: bool) -> Vec<Breadcrumb> {
    let normalized: Cow<'_, str> = if preserve_backslashes {
        Cow::Borrowed(path)
    } else {
        Cow::Owned(path.replace('\\', "/"))
    };
    let mut target = if normalized.starts_with("//") {
        "//".to_string()
    } else if normalized.starts_with('/') {
        "/".to_string()
    } else {
        String::new()
    };
    let mut crumbs = Vec::new();
    if target == "/" {
        crumbs.push(Breadcrumb {
            label: "/".into(),
            path: "/".into(),
        });
    }
    for segment in normalized.split('/').filter(|segment| !segment.is_empty()) {
        target.push_str(segment);
        target.push('/');
        crumbs.push(Breadcrumb {
            label: segment.to_string(),
            path: target.clone(),
        });
    }
    crumbs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_and_unix_breadcrumbs_preserve_literal_backslashes() {
        let crumbs = breadcrumbs_for("/srv/a\\b/c", true);
        let parts: Vec<(&str, &str)> = crumbs
            .iter()
            .map(|c| (c.label.as_str(), c.path.as_str()))
            .collect();
        assert_eq!(
            parts,
            vec![
                ("/", "/"),
                ("srv", "/srv/"),
                ("a\\b", "/srv/a\\b/"),
                ("c", "/srv/a\\b/c/"),
            ]
        );
    }
}
