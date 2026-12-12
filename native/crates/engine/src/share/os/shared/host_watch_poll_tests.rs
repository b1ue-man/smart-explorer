use super::*;
use crate::share::fs::{ShareExportConfig, SharedRoot};
use std::fs;

#[test]
fn partner_task_host_without_watch_polls_locally_and_pushes() -> io::Result<()> {
    let no_watch = End::from(io::Error::from(io::ErrorKind::Unsupported));
    assert_eq!(fallback_interval(None, &no_watch), None);
    assert_eq!(fallback_interval(Some(0), &no_watch), None);
    for (requested, actual) in [(1, 30), (45, 45)] {
        assert_eq!(
            fallback_interval(Some(requested), &no_watch),
            Some(Duration::from_secs(actual))
        );
    }
    assert!(matches!(
        no_watch.event(),
        FsWatchEvent::Unavailable { unsupported: true, .. }
    ));
    for kind in [
        io::ErrorKind::PermissionDenied,
        io::ErrorKind::Interrupted,
        io::ErrorKind::NotFound,
    ] {
        assert_eq!(
            fallback_interval(Some(45), &End::from(io::Error::from(kind))),
            None
        );
    }
    let exhausted = Reservation::metadata(u64::MAX).err().expect("unaffordable reservation");
    assert!(matches!(
        poll_end(exhausted).event(),
        FsWatchEvent::Unavailable { unsupported: true, .. }
    ));
    let remote = End {
        reason: "Keine Änderungsereignisse; Abfrage aktiv: Unsupported".into(),
        kind: EndKind::Remote,
    };
    assert_eq!(fallback_interval(Some(31), &remote), Some(Duration::from_secs(31)));
    assert_eq!(fallback_interval(None, &remote), None);

    // Exercise the real authorized host walk and watch events without a
    // platform-dependent native-watch failure or a 30-second timer.
    let temp = tempfile::tempdir()?;
    let directory = temp.path();
    fs::create_dir(directory.join("one"))?;
    fs::write(directory.join("one/file"), b"before")?;
    let access = FsAccess::dynamic(ShareExportConfig {
        roots: vec![SharedRoot::new("Docs", directory.to_string_lossy().replace('\\', "/"))],
        ..Default::default()
    });
    let principal = PeerPrincipal::new(
        "direct",
        "watch-poll",
        "device",
        "watch-poll-key",
        "watch-poll-node",
    );
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build()?;
    let scan = || runtime.block_on(round("/Docs", access.clone(), Progress::default(), principal.clone()));
    let mut state = State {
        known: None,
        generation: 3,
    };
    assert_eq!(
        state.advance(scan()?)?,
        Some(FsWatchEvent::Ready { generation: 3, complete: true })
    );
    assert_eq!(state.advance(scan()?)?, None);
    // Different size is observable regardless of the volume's mtime resolution.
    fs::write(directory.join("one/file"), b"after: a different size")?;
    let Some(FsWatchEvent::Changed { generation: 4, paths }) = state.advance(scan()?)? else {
        panic!("the polled file must produce a change event");
    };
    assert!(paths.iter().any(|path| path == "one"));
    for n in 0..=MAX_NOTICE_PATHS {
        fs::create_dir(directory.join(format!("many-{n}")))?;
    }
    assert_eq!(
        state.advance(scan()?)?,
        Some(FsWatchEvent::Overflow { generation: 5 })
    );
    Ok(())
}
