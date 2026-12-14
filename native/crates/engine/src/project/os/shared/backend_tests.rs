//! The project view over local folders that stand in for the devices (plan
//! `docs/plaene/2026-12-08-project-sync` M3).
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use super::super::cache::ReadCache;
use super::{DeviceSource, ProjectViewBackend, Reach};
use crate::project::core::policy::{Change, WriteDecision};
use crate::project::core::types::{ProjectRecord, Role};
use crate::vfs::{Backend, BackendHandle, LocalBackend, Scheme, VfsMeta, VfsResult};

fn record(id: &str, root: &Path) -> ProjectRecord {
    ProjectRecord {
        id: id.into(),
        name: "demo".into(),
        root: root.to_string_lossy().into_owned(),
        role: Role::Hub,
        hub_device_id: "hub-id".into(),
        members: Vec::new(),
        shared: None,
        protection: Default::default(),
    }
}

fn device(id: &str, label: &str, folder: &Path) -> DeviceSource {
    let root = folder.to_string_lossy().into_owned();
    DeviceSource {
        device_id: id.into(),
        label: label.into(),
        reach: Reach::Open(Arc::new(LocalBackend::new(&root)), root),
    }
}

/// Writes `bytes` to `path` with the change time `mtime_s` (seconds).
fn write(path: &Path, bytes: &[u8], mtime_s: u64) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(mtime_s))
        .unwrap();
}

struct Folders {
    _dir: tempfile::TempDir,
    own: PathBuf,
    laptop: PathBuf,
    desktop: PathBuf,
    cache: PathBuf,
}

/// This device and two others: `a.rs` on all three (the desktop's
/// differs), `remote_only.txt` only on the others.
fn three_folders() -> Folders {
    let dir = tempfile::tempdir().unwrap();
    let (own, laptop, desktop) = (
        dir.path().join("own"),
        dir.path().join("laptop"),
        dir.path().join("desktop"),
    );
    write(&own.join("a.rs"), b"same", 1_000);
    write(&own.join("only_here.txt"), b"x", 1_000);
    write(&own.join("src").join("main.rs"), b"fn main() {}", 1_000);
    write(&laptop.join("a.rs"), b"same", 1_001);
    write(&laptop.join("remote_only.txt"), b"remote", 2_000);
    write(&laptop.join("src").join("lib.rs"), b"pub fn f() {}", 1_000);
    write(&desktop.join("a.rs"), b"other!", 1_500);
    write(&desktop.join("remote_only.txt"), b"remote", 2_000);
    Folders {
        cache: dir.path().join("cache"),
        _dir: dir,
        own,
        laptop,
        desktop,
    }
}

/// The view of `folders` with the production time limit; `id` keeps the
/// skip list of each test apart.
fn view(folders: &Folders, id: &str) -> ProjectViewBackend {
    ProjectViewBackend::new(
        record(id, &folders.own),
        None,
        vec![
            device("laptop-id", "Laptop", &folders.laptop),
            device("desktop-id", "Desktop", &folders.desktop),
        ],
        ReadCache::at(folders.cache.clone(), 15),
        Duration::from_secs(3),
    )
}

fn read_text(view: &dyn Backend, path: &str) -> String {
    let mut text = String::new();
    view.open_read(path)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// The names of a listing, sorted (one device's folder lists in its own
/// order).
fn names(entries: Vec<VfsMeta>) -> Vec<String> {
    let mut names: Vec<String> = entries.into_iter().map(|meta| meta.name).collect();
    names.sort();
    names
}

#[test]
fn project_sync_task_view_lists_the_union_of_three_folders() {
    let folders = three_folders();
    let view = view(&folders, "c301");
    let listing = view.list_merged("/").unwrap();
    let shown: Vec<&str> = listing
        .entries
        .iter()
        .map(|entry| entry.meta.name.as_str())
        .collect();
    assert_eq!(shown, ["a.rs", "only_here.txt", "remote_only.txt", "src"]);
    let a = listing.entry("a.rs").unwrap();
    assert_eq!(a.devices, ["this", "Laptop", "Desktop"]);
    assert!(a.differs, "the desktop holds another size");
    assert_eq!(a.meta.size, 4, "this device's version is shown");
    let remote = listing.entry("remote_only.txt").unwrap();
    assert_eq!(remote.devices, ["Laptop", "Desktop"]);
    assert!(!remote.differs, "same size and time");
    assert_eq!(listing.entry("only_here.txt").unwrap().devices, ["this"]);
    assert!(listing.unreachable.is_empty());
    // A folder below merges as well; the plain listing has the same names.
    assert_eq!(names(view.list_dir("/src").unwrap()), ["lib.rs", "main.rs"]);
    assert_eq!(view.stat("/remote_only.txt").unwrap().size, 6);
    assert_eq!(
        view.stat("/nowhere").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert_eq!(view.scheme(), Scheme::Project);
    assert!(!view.is_local());
}

#[test]
fn project_sync_task_view_reads_a_remote_only_file_through_the_cache() {
    let folders = three_folders();
    let view = view(&folders, "c302");
    assert_eq!(read_text(&view, "/remote_only.txt"), "remote");
    // While the source reports the same size and time, the cached copy
    // serves the next read.
    write(&folders.laptop.join("remote_only.txt"), b"REMOTE", 2_000);
    write(&folders.desktop.join("remote_only.txt"), b"REMOTE", 2_000);
    assert_eq!(read_text(&view, "/remote_only.txt"), "remote");
    // A file this device has comes from its own folder, never the cache.
    assert_eq!(read_text(&view, "/a.rs"), "same");
    let described = std::fs::read_dir(&folders.cache)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".meta.json"))
        .count();
    assert_eq!(described, 1);
}

#[test]
fn project_sync_task_view_reads_one_devices_version() {
    let folders = three_folders();
    write(&folders.own.join("@types").join("x.d.ts"), b"types", 1_000);
    let view = view(&folders, "c303");
    assert_eq!(read_text(&view, "/@Desktop/a.rs"), "other!");
    // Any letter case of a label, and the device ID.
    assert_eq!(read_text(&view, "/@laptop/a.rs"), "same");
    assert_eq!(read_text(&view, "/@desktop-id/a.rs"), "other!");
    assert_eq!(read_text(&view, "/@this/a.rs"), "same");
    assert_eq!(
        view.stat("/@this/remote_only.txt").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    assert_eq!(
        names(view.list_dir("/@Laptop").unwrap()),
        ["a.rs", "remote_only.txt", "src"]
    );
    assert_eq!(
        view.stat("/@Nobody/a.rs").unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    // A real top folder whose name starts with `@`, through `@this` (B-18).
    assert_eq!(read_text(&view, "/@this/@types/x.d.ts"), "types");
}

#[test]
fn project_sync_task_view_reports_a_blocking_device_as_unreachable() {
    let folders = three_folders();
    let (release, wait) = mpsc::channel::<()>();
    let blocking: BackendHandle = Arc::new(Blocking {
        release: Mutex::new(wait),
    });
    let view = ProjectViewBackend::new(
        record("c304", &folders.own),
        None,
        vec![
            device("laptop-id", "Laptop", &folders.laptop),
            DeviceSource {
                device_id: "stuck-id".into(),
                label: "Stuck".into(),
                reach: Reach::Open(blocking, "/".into()),
            },
        ],
        ReadCache::at(folders.cache.clone(), 15),
        Duration::from_millis(500),
    );
    let started = Instant::now();
    let listing = view.list_merged("/").unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(listing.unreachable.len(), 1);
    assert_eq!(listing.unreachable[0].device, "Stuck");
    assert!(
        listing.unreachable[0].reason.contains("500 ms"),
        "{}",
        listing.unreachable[0].reason
    );
    // The laptop answered in time.
    assert!(listing.entry("remote_only.txt").is_some());
    // The device is skipped for a while: the next listing does not wait.
    let started = Instant::now();
    let again = view.list_merged("/").unwrap();
    assert!(started.elapsed() < Duration::from_millis(500));
    assert!(again.unreachable[0].reason.contains("übersprungen"));
    drop(release);
}

fn allow(_: &ProjectRecord, _: &str, _: Change) -> Result<WriteDecision, String> {
    Ok(WriteDecision {
        allowed: true,
        hint: Some("Hinweis: Auftrag starten".into()),
    })
}

fn refuse(_: &ProjectRecord, rel: &str, _: Change) -> Result<WriteDecision, String> {
    Ok(WriteDecision {
        allowed: false,
        hint: Some(format!("{rel} ist gesperrt")),
    })
}

#[test]
fn project_sync_task_view_writes_only_in_the_own_folder() {
    let folders = three_folders();
    let view = view(&folders, "c305").with_write_check(allow);
    let mut writer = view.open_write("/notes.md").unwrap();
    writer.write_all(b"neu").unwrap();
    writer.flush().unwrap();
    drop(writer);
    assert_eq!(std::fs::read(folders.own.join("notes.md")).unwrap(), b"neu");
    assert!(!folders.laptop.join("notes.md").exists());
    view.mkdir_all("/docs").unwrap();
    view.rename("/notes.md", "/docs/notes.md").unwrap();
    assert!(folders.own.join("docs").join("notes.md").is_file());
    view.remove_file("/docs/notes.md").unwrap();
    assert!(!folders.own.join("docs").join("notes.md").exists());
    // Another device's version is only readable.
    let refused = view.open_write("/@Laptop/x.txt").err().unwrap();
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
    assert!(view.remove_file("/@Laptop/remote_only.txt").is_err());
    assert!(folders.laptop.join("remote_only.txt").is_file());
    // The project's write rules decide; a refusal names its reason.
    let refusing = self::view(&folders, "c306").with_write_check(refuse);
    let refused = refusing.open_write("/notes.md").err().unwrap();
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
    let text = refused.to_string();
    assert!(text.contains("notes.md ist gesperrt"), "{text}");
    // The local path of a view path: own folder, never another device's.
    let own_main = view.local_path_of("/src/main.rs").unwrap();
    assert_eq!(
        Path::new(&own_main),
        folders.own.join("src").join("main.rs")
    );
    assert!(view.local_path_of("/@this/a.rs").is_some());
    assert!(view.local_path_of("/@Laptop/a.rs").is_none());
}

#[test]
fn project_sync_task_view_refuses_parent_steps_with_backslash() {
    let folders = three_folders();
    // The file `..\` would reach next to the own folder under Windows.
    let outside = folders.own.parent().unwrap().join("outside.txt");
    write(&outside, b"geheim", 1_000);
    let view = view(&folders, "c307").with_write_check(allow);
    for path in [
        "/..\\outside.txt",
        "/src\\..\\..\\outside.txt",
        "/src/..\\..\\outside.txt",
        "/@this/..\\outside.txt",
        "/@Laptop/..\\outside.txt",
        "/src/../../outside.txt",
    ] {
        let refused = |error: io::Error| error.kind() == io::ErrorKind::InvalidInput;
        assert!(refused(view.stat(path).unwrap_err()), "stat {path}");
        assert!(refused(view.open_read(path).err().unwrap()), "read {path}");
        assert!(refused(view.list_dir(path).unwrap_err()), "list {path}");
        assert!(
            refused(view.open_write(path).err().unwrap()),
            "write {path}"
        );
        assert!(view.local_path_of(path).is_none(), "local {path}");
    }
    assert_eq!(std::fs::read(&outside).unwrap(), b"geheim");
    // A `\` without `..` and a name holding `..` stay literal.
    assert_eq!(super::clean("a\\b.txt").unwrap(), "a\\b.txt");
    assert_eq!(super::clean("./src//x..y/").unwrap(), "src/x..y");
}

/// A device that never answers until the test ends.
struct Blocking {
    release: Mutex<mpsc::Receiver<()>>,
}

impl Blocking {
    fn wait<T>(&self) -> VfsResult<T> {
        let release = self.release.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = release.recv_timeout(Duration::from_secs(30));
        Err(io::Error::new(io::ErrorKind::TimedOut, "blocked"))
    }
}

impl Backend for Blocking {
    fn scheme(&self) -> Scheme {
        Scheme::Peer
    }

    fn root_display(&self) -> String {
        "/".into()
    }

    fn list_dir(&self, _path: &str) -> VfsResult<Vec<VfsMeta>> {
        self.wait()
    }

    fn stat(&self, _path: &str) -> VfsResult<VfsMeta> {
        self.wait()
    }

    fn open_read(&self, _path: &str) -> VfsResult<Box<dyn Read + Send>> {
        self.wait()
    }

    fn open_write(&self, _path: &str) -> VfsResult<Box<dyn Write + Send>> {
        self.wait()
    }

    fn rename(&self, _src: &str, _dst: &str) -> VfsResult<()> {
        self.wait()
    }

    fn remove_file(&self, _path: &str) -> VfsResult<()> {
        self.wait()
    }

    fn remove_dir(&self, _path: &str) -> VfsResult<()> {
        self.wait()
    }

    fn mkdir_all(&self, _path: &str) -> VfsResult<()> {
        self.wait()
    }
}
