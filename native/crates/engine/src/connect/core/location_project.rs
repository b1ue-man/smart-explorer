//! `project://<PROJECT>[/@<DEVICE>]/<path>` as a location (plan
//! `docs/plaene/2026-12-08-project-sync` C2): the merged view of a project
//! over every device's project folder. It opens through
//! `project::open_view` and is never a side of a sync job, mirror or drive
//! (B-18): a project syncs through its own setups.
use super::location::EndpointSpec;

/// Why a general sync refuses a project view as one of its sides.
pub const PROJECT_SIDE_REFUSED: &str = "Eine Projektsicht (project://) ist keine Seite eines Abgleichs, Spiegels oder Laufwerks; ein Projekt gleicht über seine eigenen Setups ab.";

/// Parses a `project://` endpoint: the project as written and the view's
/// path (`/[@<DEVICE>/]<path>`).
pub(super) fn parse(endpoint: &str) -> Result<EndpointSpec, String> {
    let locator = crate::project::parse_locator(endpoint)?;
    Ok(EndpointSpec::Project {
        path: crate::project::view_path(&locator),
        project: locator.project,
    })
}

/// The namespace key of a project view for overlap checks.
pub(super) fn key(project: &str) -> String {
    format!(
        "{}://{}",
        crate::project::PROJECT_SCHEME,
        project.to_lowercase()
    )
}

#[cfg(test)]
mod tests {
    use super::PROJECT_SIDE_REFUSED;
    use crate::connect::validate_sync_endpoints;

    #[test]
    fn project_sync_task_sync_endpoints_refuse_project_views() {
        for view in [
            "project://demo",
            "project://demo/src",
            "PROJECT://demo/@this/src",
            "project://demo/@Laptop/src",
        ] {
            assert_eq!(
                validate_sync_endpoints(view, "/home/anna/x"),
                Err(PROJECT_SIDE_REFUSED.to_string()),
                "{view}"
            );
            assert_eq!(
                validate_sync_endpoints("sftp://u@h:22/x", view),
                Err(PROJECT_SIDE_REFUSED.to_string()),
                "{view}"
            );
            // Never a local path.
            assert_eq!(crate::connect::local_endpoint_path(view), Ok(None));
        }
        // A broken locator stays an error of its own.
        assert!(validate_sync_endpoints("project:///x", "/a").is_err());
        assert!(validate_sync_endpoints("project://demo/../x", "/a").is_err());
        // Other locators keep their answers.
        validate_sync_endpoints("/a", "/b").unwrap();
        validate_sync_endpoints("/a", "share://direct/c/G").unwrap();
    }
}
