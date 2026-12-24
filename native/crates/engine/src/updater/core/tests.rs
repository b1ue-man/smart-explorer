use super::*;

#[test]
fn is_newer_compares_semver() {
    assert!(is_newer("0.5.74", "0.5.73"));
    assert!(is_newer("0.6.0", "0.5.99"));
    assert!(is_newer("1.0.0", "0.9.9"));
    assert!(!is_newer("0.5.73", "0.5.73"));
    assert!(!is_newer("0.5.72", "0.5.73"));
    assert!(!is_newer("0.5.9", "0.5.10"));
}

#[test]
fn github_repo_and_release_tag_parsing() {
    assert_eq!(
        feed::github_repo("https://github.com/b1ue-man/smart-explorer"),
        Some(("b1ue-man".into(), "smart-explorer".into()))
    );
    assert_eq!(
        feed::github_repo("https://raw.githubusercontent.com/o/r/main/release-native/update-feed"),
        Some(("o".into(), "r".into()))
    );
    assert_eq!(feed::github_repo("https://example.com/feed"), None);
    assert_eq!(feed::github_repo("/local/dir"), None);
    assert_eq!(feed::tag_to_version("v0.5.63"), Some("0.5.63".into()));
    assert_eq!(feed::tag_to_version("vX"), None);
    assert_eq!(feed::tag_to_version("main"), None);
    assert_eq!(feed::tag_to_version("release/v0.5.63"), None);
}

#[test]
fn archived_versions_parse_and_sort_numerically() {
    let vd = archive::versions_dir().expect("versions dir");
    std::fs::create_dir_all(&vd).unwrap();
    let mk = ["0.3.6", "0.3.10", "0.4.0"];
    let archive_name = |v: &str| format!("Smart Explorer {}{}", v, os::binary_suffix());
    for v in mk {
        std::fs::write(vd.join(archive_name(v)), b"x").unwrap();
    }
    let vers: Vec<String> = list_archived_versions()
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    let idx = |s: &str| vers.iter().position(|x| x == s);
    assert!(idx("0.4.0").is_some() && idx("0.3.10").is_some() && idx("0.3.6").is_some());
    assert!(idx("0.4.0") < idx("0.3.10"));
    assert!(idx("0.3.10") < idx("0.3.6"));
    for v in mk {
        let _ = std::fs::remove_file(vd.join(archive_name(v)));
    }
}

/// Repository links, `main` and the former raw feed of `main` mean the
/// release feed; another branch keeps its raw folder; explicit release URLs
/// and foreign feeds stay as configured.
#[test]
fn ideal_task_github_sources_become_the_release_feed() {
    let latest = "https://github.com/b1ue-man/smart-explorer/releases/latest/download";
    for source in [
        "https://github.com/b1ue-man/smart-explorer",
        "https://github.com/b1ue-man/smart-explorer.git/",
        "http://github.com/b1ue-man/smart-explorer",
        "https://github.com/b1ue-man/smart-explorer/tree/main",
        "https://raw.githubusercontent.com/b1ue-man/smart-explorer/main/release-native/update-feed",
        "https://raw.githubusercontent.com/b1ue-man/smart-explorer/main/release-native/update-feed/",
        latest,
    ] {
        assert_eq!(feed::normalize_http_feed(source), latest, "{source}");
    }
    assert_eq!(
        feed::normalize_http_feed("https://github.com/o/r/tree/dev"),
        "https://raw.githubusercontent.com/o/r/dev/release-native/update-feed"
    );
    assert_eq!(
        feed::normalize_http_feed(
            "https://raw.githubusercontent.com/o/r/dev/release-native/update-feed"
        ),
        "https://raw.githubusercontent.com/o/r/dev/release-native/update-feed"
    );
    assert_eq!(
        feed::normalize_http_feed("https://github.com/o/r/releases/download/v0.5.190"),
        "https://github.com/o/r/releases/download/v0.5.190"
    );
    assert_eq!(
        feed::normalize_http_feed("https://example.com/feed/"),
        "https://example.com/feed"
    );
    assert_eq!(
        feed::github_repo(latest),
        Some(("b1ue-man".into(), "smart-explorer".into()))
    );
}

/// The files of one update come from the tagged release whose version was
/// read, never from a release published meanwhile.
#[test]
fn ideal_task_release_feed_pins_the_files_to_the_read_version() {
    assert_eq!(
        feed::pin_release_feed("https://github.com/o/r/releases/latest/download", "0.5.191"),
        "https://github.com/o/r/releases/download/v0.5.191"
    );
    assert_eq!(
        feed::pin_release_feed("https://example.com/feed", "0.5.191"),
        "https://example.com/feed"
    );
    assert_eq!(
        crate::updater::pinned_feed("https://github.com/o/r", "0.5.191"),
        "https://github.com/o/r/releases/download/v0.5.191"
    );
    assert_eq!(
        crate::updater::pinned_feed("/local/feed", "0.5.191"),
        "/local/feed"
    );
    let pinned = feed::classify_feed("https://github.com/o/r").pinned("0.5.191");
    assert!(
        matches!(&pinned, feed::Feed::Http(base) if base == "https://github.com/o/r/releases/download/v0.5.191"),
        "{}",
        pinned.display()
    );
}

#[test]
fn classify_distinguishes_transports() {
    assert!(matches!(
        feed::classify_feed("https://example.com/f"),
        feed::Feed::Http(_)
    ));
    assert!(matches!(
        feed::classify_feed("http://host/f"),
        feed::Feed::Http(_)
    ));
    assert!(matches!(
        feed::classify_feed(r"C:\Users\x\feed"),
        feed::Feed::Local(_)
    ));
    assert!(matches!(
        feed::classify_feed(r"\\server\share"),
        feed::Feed::Local(_)
    ));
}

#[test]
fn staged_payload_path_binds_sha256_in_name() {
    let hash = "a".repeat(64);
    let path = file_ops::staged_payload_path("update_download", "1.2.3", &hash);

    assert_eq!(
        core::staged_sha256_from_path(&path).as_deref(),
        Some(hash.as_str())
    );
}

#[test]
fn rollback_swap_makes_non_executable_staged_file_executable_and_cleans_leftovers() {
    let dir = tempfile::tempdir().expect("tempdir");
    let staged = dir.path().join("archived_0600");
    let target = dir.path().join(format!("smart_explorer{}", os::binary_suffix()));
    std::fs::write(&staged, b"rolled-back-binary").unwrap();
    std::fs::write(&target, b"running-binary").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let sha = file_ops::sha256_file(&staged).unwrap();

    // Mismatched hash leaves target untouched and removes pending copy.
    assert!(
        file_ops::replace_file_with_staged(&staged, &target, "Programmdatei", Some(&"0".repeat(64)))
            .is_err()
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"running-binary");
    // Re-create staged because verify_sha256 removes the mismatched pending copy only,
    // keeping staged intact.
    assert!(staged.exists());

    file_ops::replace_file_with_staged(&staged, &target, "Programmdatei", Some(&sha)).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"rolled-back-binary");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "replaced binary must be executable (0o755)");
    }

    // Leftover cleanup: rollback_download_ in appdata and .update-old.* in install dir.
    let appdata = dir.path().join("appdata");
    std::fs::create_dir_all(&appdata).unwrap();
    let keep_update = appdata.join(format!("update_download_1.2.3_1_1.sha256-{sha}"));
    let drop_rollback = appdata.join(format!("rollback_download_1.2.2_1_2.sha256-{sha}"));
    let keep_note = appdata.join("update_source.txt");
    for p in [&keep_update, &drop_rollback, &keep_note] {
        std::fs::write(p, b"x").unwrap();
    }
    staging::cleanup_abandoned_staging_in(&appdata, std::slice::from_ref(&keep_update));
    assert!(keep_update.exists());
    assert!(keep_note.exists());
    assert!(!drop_rollback.exists(), "abandoned rollback_download_ must be cleaned");

    let install_dir = dir.path().join("install");
    std::fs::create_dir_all(&install_dir).unwrap();
    let exe_name = format!("smart_explorer{}", os::binary_suffix());
    let exe = install_dir.join(&exe_name);
    std::fs::write(&exe, b"current").unwrap();
    let dead_pid = 4_294_967_294u32;
    let own_pid = std::process::id();
    let stale_old = install_dir.join(format!("{exe_name}.update-old.{dead_pid}.10"));
    let stale_pending = install_dir.join(format!("{exe_name}.update-pending.{dead_pid}.11"));
    let legacy_old = install_dir.join(format!("smart_explorer_old{}", os::binary_suffix()));
    let active_own = install_dir.join(format!("{exe_name}.update-old.{own_pid}.12"));
    for p in [&stale_old, &stale_pending, &legacy_old, &active_own] {
        std::fs::write(p, b"leftover").unwrap();
    }
    assert!(!archive::cleanup_old_binaries_in(&install_dir, &exe));
    assert!(exe.exists());
    assert!(active_own.exists(), "current PID's swap file must not be deleted");
    assert!(!stale_old.exists());
    assert!(!stale_pending.exists());
    assert!(!legacy_old.exists());
}

#[test]
fn strict_version_normalization_and_bounded_metadata_reads_reject_traversal_and_oversized_inputs() {
    assert_eq!(core::normalize_version("0.5.231").unwrap(), "0.5.231");
    assert_eq!(core::normalize_version(" v0.5.231\n").unwrap(), "0.5.231");
    for bad in [
        "",
        "v",
        "vv0.5.231",
        "0.5",
        "0.5.231.1",
        "0.5.231-rc1",
        "../../evil/repo/releases/download/v1.0.0",
        "0.5.231/../../other",
        "0.5.231?foo=bar",
        "0.5.231#frag",
        "0.5.231\\evil",
        "123456789012.123456789012.123456789012",
    ] {
        assert!(core::normalize_version(bad).is_err(), "must reject {bad:?}");
    }

    assert_eq!(
        feed::pin_release_feed("https://github.com/o/r/releases/latest/download", "v0.5.191"),
        "https://github.com/o/r/releases/download/v0.5.191"
    );
    assert_eq!(
        feed::pin_release_feed(
            "https://github.com/o/r/releases/latest/download",
            "../../evil/repo"
        ),
        "https://github.com/o/r/releases/latest/download"
    );
    assert!(!feed_trust::is_official_release_feed(&feed::Feed::Http(
        "https://github.com/b1ue-man/smart-explorer/releases/download/v../../evil/repo".into()
    )));
    assert!(!feed_trust::is_official_release_feed(&feed::Feed::Http(
        "https://github.com/b1ue-man/smart-explorer/releases/download/vv0.5.231".into()
    )));
    assert!(feed_trust::is_official_release_feed(&feed::Feed::Http(
        "https://github.com/b1ue-man/smart-explorer/releases/download/v0.5.231".into()
    )));

    let feed_dir = tempfile::tempdir().expect("feed tempdir");
    let oversized = format!("0.5.231\n{}", "x".repeat(65 * 1024));
    std::fs::write(feed_dir.path().join("version.txt"), oversized.as_bytes()).unwrap();
    let local_feed = feed_dir.path().to_string_lossy().into_owned();
    assert!(read_feed_version(&local_feed).is_err());

    std::fs::write(
        feed_dir.path().join("version.txt"),
        b"../../evil/repo/releases/download/v1.0.0\n",
    )
    .unwrap();
    assert!(read_feed_version(&local_feed).is_err());

    std::fs::write(feed_dir.path().join("version.txt"), b"v0.5.231\n").unwrap();
    assert_eq!(read_feed_version(&local_feed).unwrap(), "0.5.231");

    let oversized_hash = format!("{}  se\n{}", "a".repeat(64), "y".repeat(65 * 1024));
    std::fs::write(feed_dir.path().join("se.sha256"), oversized_hash.as_bytes()).unwrap();
    assert!(read_feed_sha256(&local_feed, "se").is_err());
}

#[test]
fn pin_roundtrip() {
    let had = pinned_version();
    archive::set_pin("0.3.6").unwrap();
    assert!(is_auto_update_paused());
    assert_eq!(pinned_version().as_deref(), Some("0.3.6"));
    resume_auto_update().unwrap();
    assert!(!is_auto_update_paused());
    if let Some(v) = had {
        archive::set_pin(&v).unwrap();
    }
}
