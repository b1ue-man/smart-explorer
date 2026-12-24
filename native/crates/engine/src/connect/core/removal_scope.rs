//! What a removed connection leaves behind outside the Share profile, as pure
//! values: the location-key scope of the removed endpoint (favourites,
//! per-folder preferences, sync-job endpoints), the mounts that target it, and
//! the cleanup report. Location keys are the desktop `favorites.txt` /
//! `dir_sort.tsv` keys (`location_key`).
use std::collections::HashMap;

use crate::creds::SavedConnection;

/// Which persisted locations belong to the removed connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedEndpointScope {
    /// Location-key prefixes (`share://direct/<id>`, `sftp://u@h:22`, ...).
    pub prefixes: Vec<String>,
    pub mounts: MountScope,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MountScope {
    DirectContact(String),
    Room(String),
    SavedRemote(String),
    None,
}

impl RemovedEndpointScope {
    pub fn for_direct_contact(contact_id: &str) -> Self {
        Self {
            prefixes: vec![format!("share://direct/{contact_id}")],
            mounts: MountScope::DirectContact(contact_id.to_string()),
        }
    }

    /// Room endpoints are keyed by the profile id in the GUI and by the wire
    /// room id on the CLI; both spellings are cleaned.
    pub fn for_room(room_profile_id: &str, room_id: &str) -> Self {
        let mut prefixes = vec![format!("share://room/{room_profile_id}")];
        if room_id != room_profile_id && !room_id.is_empty() {
            prefixes.push(format!("share://room/{room_id}"));
        }
        Self {
            prefixes,
            mounts: MountScope::Room(room_id.to_string()),
        }
    }

    pub fn for_saved_connection(connection: &SavedConnection) -> Self {
        let prefixes = if connection.protocol.is_url() {
            vec![format!(
                "{}://{}@{}:{}",
                connection.protocol.as_str(),
                connection.user,
                connection.host,
                connection.port
            )]
        } else {
            // UNC shares are browsed under their bare path; favourites store
            // it forward-slashed.
            let root = connection.root.replace('\\', "/");
            let root = root.trim_end_matches('/').to_string();
            if root.is_empty() {
                Vec::new()
            } else {
                vec![root]
            }
        };
        Self {
            prefixes,
            mounts: MountScope::SavedRemote(connection.account()),
        }
    }

    /// A location key belongs to the scope when it is the prefix itself or a
    /// path below it (`prefix/...`), or when both sides parse as URL protocols
    /// with identical scheme, user, host (case-insensitive / IPv6-normalized),
    /// effective port (including implicit default ports) and overlapping path.
    /// Room prefixes match every device of the room the same way.
    pub fn matches_key(&self, key: &str) -> bool {
        let raw = key.trim_end_matches('/');
        let parsed_key = super::endpoint::parse_remote_url(key);
        self.prefixes.iter().any(|prefix| {
            let p = prefix.trim_end_matches('/');
            if raw == p || raw.starts_with(&format!("{p}/")) {
                return true;
            }
            if p.starts_with("//") {
                let normalized = key.replace('\\', "/");
                let norm = normalized.trim_end_matches('/');
                if norm == p || norm.starts_with(&format!("{p}/")) {
                    return true;
                }
            }
            let (
                Some((p_proto, p_user, p_host, p_port, p_path)),
                Some((k_proto, k_user, k_host, k_port, k_path)),
            ) = (super::endpoint::parse_remote_url(p), parsed_key.as_ref())
            else {
                return false;
            };
            p_proto == *k_proto
                && p_user == *k_user
                && super::location::hosts_equal(&p_host, k_host)
                && p_port == *k_port
                && crate::vfs::location_paths::paths_overlap_one_way(
                    p_path.trim_end_matches('/'),
                    k_path,
                )
        })
    }

    pub(super) fn matches_unclaimed_key(
        &self,
        key: &str,
        remaining: &[SavedConnection],
    ) -> bool {
        self.matches_key(key)
            && !(matches!(self.mounts, MountScope::SavedRemote(_))
                && covered_by_remaining_connection(key, remaining))
    }

    pub(super) fn matches_mount(&self, source: &crate::mount::MountSource) -> bool {
        use crate::mount::{MountSource, PeerMountTarget};
        match (&self.mounts, source) {
            (
                MountScope::DirectContact(contact_id),
                MountSource::Peer {
                    target:
                        PeerMountTarget::Direct {
                            contact_id: mounted,
                        },
                    ..
                },
            ) => contact_id == mounted,
            (
                MountScope::Room(room_id),
                MountSource::Peer {
                    target:
                        PeerMountTarget::RoomDevice {
                            room_id: mounted, ..
                        },
                    ..
                },
            ) => room_id == mounted,
            (
                MountScope::SavedRemote(account),
                MountSource::SavedRemote {
                    account: mounted, ..
                },
            ) => account == mounted,
            _ => false,
        }
    }
}

pub use super::cleanup_report::CleanupReport;

/// A re-openable, connection-namespaced key for a location: a bare path
/// locally, or `proto://user@host:port/path` on a remote (`endpoint_prefix` of
/// the open connection) — so favourites and per-folder prefs bind to the
/// connection (the "link id"), not just a path.
pub fn location_key(endpoint_prefix: Option<&str>, path: &str) -> String {
    let p = path.replace('\\', "/").trim_end_matches('/').to_string();
    match endpoint_prefix {
        Some(prefix) => format!("{}{}", prefix, p),
        None => p,
    }
}

/// True when at least one still-saved connection covers `key` within its own
/// configured start root (`conn.root`), so removing a sibling connection on the
/// same authority does not delete favourites / folder preferences or report
/// sync setups and vaults of the remaining connection.
pub(super) fn covered_by_remaining_connection(
    key: &str,
    remaining: &[SavedConnection],
) -> bool {
    if remaining.is_empty() {
        return false;
    }
    if let Some((connection, path)) = super::location::saved_location(remaining, key) {
        let root = super::endpoint::norm_root(&connection.root);
        if crate::vfs::location_paths::paths_overlap_one_way(root.trim_end_matches('/'), &path) {
            return true;
        }
    }
    let normalized_key = key.replace('\\', "/");
    remaining
        .iter()
        .filter(|connection| !connection.protocol.is_url())
        .any(|connection| {
            let root = connection.root.replace('\\', "/");
            let root = root.trim_end_matches('/');
            !root.is_empty()
                && crate::vfs::location_paths::paths_overlap_one_way(root, &normalized_key)
        })
}

/// Pure half of the favourites cleanup: `(kept lines, removed count)`.
#[cfg(test)]
pub(super) fn filter_favorites(text: &str, scope: &RemovedEndpointScope) -> (Vec<String>, usize) {
    filter_favorites_remaining(text, scope, &[])
}

pub(super) fn filter_favorites_remaining(
    text: &str,
    scope: &RemovedEndpointScope,
    remaining: &[SavedConnection],
) -> (Vec<String>, usize) {
    let mut kept = Vec::new();
    let mut removed = 0;
    for line in text.lines().filter(|line| !line.is_empty()) {
        if scope.matches_unclaimed_key(line, remaining) {
            removed += 1;
        } else {
            kept.push(line.to_string());
        }
    }
    (kept, removed)
}

#[cfg(test)]
pub(super) fn filter_dir_sort(
    map: &mut HashMap<String, bool>,
    scope: &RemovedEndpointScope,
) -> usize {
    filter_dir_sort_remaining(map, scope, &[])
}

pub(super) fn filter_dir_sort_remaining(
    map: &mut HashMap<String, bool>,
    scope: &RemovedEndpointScope,
    remaining: &[SavedConnection],
) -> usize {
    let before = map.len();
    map.retain(|key, _| !scope.matches_unclaimed_key(key, remaining));
    before - map.len()
}

pub(super) fn job_references_scope_remaining(
    job: &crate::syncjobs::SyncJob,
    scope: &RemovedEndpointScope,
    remaining: &[SavedConnection],
) -> bool {
    scope.matches_unclaimed_key(&job.source, remaining)
        || scope.matches_unclaimed_key(&job.target, remaining)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::{AuthKind, Protocol};

    #[test]
    fn lan_cleanup_task_direct_scope_matches_only_its_own_paths() {
        let sftp = SavedConnection {
            protocol: Protocol::Sftp,
            host: "example.com".into(),
            port: 2222,
            user: "alice".into(),
            auth: AuthKind::Password,
            root: "/srv".into(),
            label: "prod".into(),
            use_agent: false,
        };
        let unc = SavedConnection {
            protocol: Protocol::Share,
            host: String::new(),
            port: 0,
            user: "bob".into(),
            auth: AuthKind::Password,
            root: r"\\server\share".into(),
            label: "NAS".into(),
            use_agent: false,
        };
        let cases = [
            (
                "direct contact",
                RemovedEndpointScope::for_direct_contact("abc"),
                vec![
                    "share://direct/abc",
                    "share://direct/abc/",
                    "share://direct/abc/Docs/Sub",
                ],
                vec![
                    "share://direct/abcd/Docs",
                    "share://room/abc/Docs",
                    "/home/user/abc",
                ],
            ),
            (
                "saved URL",
                RemovedEndpointScope::for_saved_connection(&sftp),
                vec!["sftp://alice@example.com:2222/srv/data"],
                vec!["sftp://alice@example.com:22/srv"],
            ),
            (
                "UNC root",
                RemovedEndpointScope::for_saved_connection(&unc),
                vec!["//server/share/photos"],
                vec!["//server/share2"],
            ),
        ];
        for (case, scope, matching, other) in &cases {
            for key in matching {
                assert!(scope.matches_key(key), "{case}: {key}");
            }
            for key in other {
                assert!(!scope.matches_key(key), "{case}: {key}");
            }
        }
        assert_eq!(
            RemovedEndpointScope::for_saved_connection(&sftp).prefixes,
            ["sftp://alice@example.com:2222"],
            "saved URL prefix"
        );
        assert_eq!(
            RemovedEndpointScope::for_saved_connection(&unc).prefixes,
            ["//server/share"],
            "UNC root prefix"
        );
    }

    #[test]
    fn lan_cleanup_task_favourites_and_prefs_filter_by_scope() {
        let scope = RemovedEndpointScope::for_room("profile-1", "room-9");
        let text = "share://room/profile-1/dev-a/Docs\n/local/path\nshare://room/room-9/dev-b\n\n";
        let (kept, removed) = filter_favorites(text, &scope);
        assert_eq!(removed, 2);
        assert_eq!(kept, ["/local/path"]);
        let mut map = HashMap::from([
            ("share://room/profile-1/dev-a/Docs".to_string(), true),
            ("/local/path".to_string(), false),
        ]);
        assert_eq!(filter_dir_sort(&mut map, &scope), 1);
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn lan_cleanup_task_report_suffix_lists_only_what_happened() {
        let mut report = CleanupReport::default();
        assert_eq!(report.summary_suffix(), "");
        report.favorites_removed = 2;
        report.orphaned_sync_jobs = vec!["Backup".into()];
        let suffix = report.summary_suffix();
        assert!(suffix.contains("favorites removed=2"));
        assert!(suffix.contains("orphaned sync jobs kept: Backup"));
    }

    #[test]
    fn canonical_url_matching_and_sibling_connection_root_preservation() {
        let deleted = SavedConnection {
            protocol: Protocol::Sftp,
            host: "NAS.Example.COM".into(),
            port: 22,
            user: "alice".into(),
            auth: AuthKind::Password,
            root: "/srv/alt".into(),
            label: "alt".into(),
            use_agent: false,
        };
        let remaining_prod = SavedConnection {
            protocol: Protocol::Sftp,
            host: "nas.example.com".into(),
            port: 22,
            user: "alice".into(),
            auth: AuthKind::Password,
            root: "/srv/produktiv".into(),
            label: "prod".into(),
            use_agent: false,
        };
        let ipv6_conn = SavedConnection {
            protocol: Protocol::Sftp,
            host: "::1".into(),
            port: 22,
            user: "alice".into(),
            auth: AuthKind::Password,
            root: "/srv".into(),
            label: "v6".into(),
            use_agent: false,
        };

        let scope = RemovedEndpointScope::for_saved_connection(&deleted);
        // Canonical spellings: omitted default port :22 and different host case match.
        assert!(scope.matches_key("sftp://alice@nas.example.com/srv/alt/backup"));
        assert!(scope.matches_key("SFTP://alice@NAS.EXAMPLE.COM:22/srv/alt"));
        assert!(!scope.matches_key("sftp://bob@nas.example.com/srv/alt"));
        assert!(!scope.matches_key("sftp://alice@nas.example.com:2222/srv/alt"));

        let ipv6_scope = RemovedEndpointScope::for_saved_connection(&ipv6_conn);
        assert!(ipv6_scope.matches_key("sftp://alice@[::1]/srv/docs"));
        assert!(ipv6_scope.matches_key("sftp://alice@[::1]:22/srv/docs"));

        // Sibling connection on /srv/produktiv preserves its own favourites and dir_sort
        // while /srv/alt entries of the deleted connection are removed.
        let fav_text = "\
sftp://alice@nas.example.com:22/srv/produktiv/projekt
sftp://alice@nas.example.com/srv/produktiv
sftp://alice@nas.example.com/srv/alt/archiv
/home/alice/Lokal
";
        let (kept, removed) =
            filter_favorites_remaining(fav_text, &scope, std::slice::from_ref(&remaining_prod));
        assert_eq!(removed, 1);
        assert_eq!(
            kept,
            [
                "sftp://alice@nas.example.com:22/srv/produktiv/projekt",
                "sftp://alice@nas.example.com/srv/produktiv",
                "/home/alice/Lokal",
            ]
        );

        let mut dir_sort = HashMap::from([
            (
                "sftp://alice@nas.example.com:22/srv/produktiv/projekt".to_string(),
                true,
            ),
            (
                "sftp://alice@nas.example.com/srv/alt/archiv".to_string(),
                false,
            ),
        ]);
        assert_eq!(
            filter_dir_sort_remaining(
                &mut dir_sort,
                &scope,
                std::slice::from_ref(&remaining_prod)
            ),
            1
        );
        assert!(dir_sort.contains_key("sftp://alice@nas.example.com:22/srv/produktiv/projekt"));
        assert!(!dir_sort.contains_key("sftp://alice@nas.example.com/srv/alt/archiv"));
    }
}
