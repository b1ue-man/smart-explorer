//! Private Dokany drive. All allocations referenced through the C ABI stay
//! pinned until DokanCloseHandle has drained the dispatchers.
use super::{
    host, io, private, stage, Arc, AtomicBool, Dir, ElevatedSpec, Mutex, Path, PathBuf, Result,
    Runtime, State,
};
use crate::mount::os::windows::{
    DokanFileInfo, DokanOperations, DokanOptions, DokanyCreateError, DokanyFileSystem,
    DokanyRuntime, OPTION_CURRENT_SESSION, OPTION_MOUNT_MANAGER,
};
use crate::share::platform_exec::exec_account_security::{
    current_user_sid, wide, SecurityDescriptor,
};
use crate::share::platform_exec::exec_ghost;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::ERROR_FILE_NOT_FOUND,
    Security::GetSecurityDescriptorLength,
    Storage::FileSystem::{GetLogicalDrives, QueryDosDeviceW},
};

#[path = "callbacks.rs"]
mod callbacks;
#[path = "metadata.rs"]
mod metadata;

pub(in crate::project::os) fn recover(receipt: &Path, _: &Path) -> Result<()> {
    // Dokany owns teardown on process exit. Never detach a reused letter.
    if receipt.try_exists()? {
        return Err(io::Error::other("Ghost: unerwartetes Mount-Protokoll"));
    }
    Ok(())
}

pub(super) fn canonical(path: &Path) -> Result<bool> {
    let held = Dir::open_root(path)?;
    let actual = host::dos(held.file())?;
    let supplied = path.to_string_lossy().replace('/', r"\");
    Ok(crate::mount::windows_ordinal_key(&actual)
        == crate::mount::windows_ordinal_key(supplied.trim_end_matches('\\')))
}

struct Context {
    state: Arc<Mutex<Option<State>>>,
    mounted: OnceLock<char>,
    serial: u32,
    token: String,
    home: Vec<u16>,
    descriptor: Vec<u8>,
    issuer: u32,
}
pub(super) struct Volume {
    fs: DokanyFileSystem,
    profile: super::profile::Keeper,
    context: Box<Context>,
    _options: Box<DokanOptions>,
    _methods: Box<DokanOperations>,
    _drive: Vec<u16>,
}
// SAFETY: options contain pointers only to the owned, stable allocations
// above. After create, only the driver reads them. Context mutation is locked.
unsafe impl Send for Volume {}
unsafe impl Sync for Volume {}

fn descriptor(token: &str) -> Result<Vec<u8>> {
    let owner = current_user_sid()?.text()?;
    let sid = exec_ghost::package(token)?.text()?;
    let sd = SecurityDescriptor::from_sddl(&format!(
        "O:{owner}G:{owner}D:P(A;;FA;;;{owner})(A;;FA;;;{sid})S:(ML;;NW;;;LW)"
    ))?;
    let ptr = sd.attributes(false).lpSecurityDescriptor;
    let size = unsafe { GetSecurityDescriptorLength(ptr) };
    Ok(unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), size as usize) }.to_vec())
}

// Dokany 2.3.1 calls Mounted synchronously before returning a live handle.
// The mount manager can assign a different letter. Its callback result is
// ignored by Dokany, so reject a missing/invalid assignment after create.
unsafe extern "system" fn mounted(point: *const u16, raw: *mut DokanFileInfo) -> i32 {
    callbacks::call(raw, |ctx, _, _| {
        let invalid = || io::Error::other("Ungültiges Ghost-Laufwerk");
        // SAFETY: NUL-terminated mount point supplied for this callback.
        let letter = unsafe { point.as_ref() }.copied().ok_or_else(invalid)?;
        let letter = char::from_u32(u32::from(letter))
            .ok_or_else(invalid)?
            .to_ascii_uppercase();
        if !letter.is_ascii_uppercase()
            || unsafe { *point.add(1) } != b':' as u16
            || !matches!(unsafe { *point.add(2) }, 0 | 92)
            || (unsafe { *point.add(2) } != 0 && unsafe { *point.add(3) } != 0)
        {
            return Err(invalid());
        }
        ctx.mounted.set(letter).map_err(|_| invalid())?;
        Ok(0)
    })
}

// Prevent simultaneous Ghost starts in different projects from requesting
// the same letter. Dokany may replace an existing same-owner Dokany device.
fn reserve(cancel: &AtomicBool) -> Result<std::fs::File> {
    let path = private::app_data_dir()
        .join("ghost-bases")
        .join("mount.lock");
    let file = private::open_private_lock(&path)?;
    let start = Instant::now();
    loop {
        super::super::agent::cancelled(cancel)?;
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::WouldBlock) if start.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e.into()),
        }
    }
}

fn unassigned(letter: u8) -> bool {
    let name = [letter as u16, b':' as u16, 0];
    let mut buffer = [0u16; 260];
    // Fail closed on insufficient buffer, access denied or ambiguous names.
    let len = unsafe { QueryDosDeviceW(name.as_ptr(), buffer.as_mut_ptr(), buffer.len() as u32) };
    len == 0 && io::Error::last_os_error().raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32)
}

pub(super) fn mount(
    state: Arc<Mutex<Option<State>>>,
    home: &Path,
    cancel: &AtomicBool,
    update_lease: crate::mcp_launcher::GhostViewLease,
) -> Result<Runtime> {
    let driver = DokanyRuntime::preflight().map_err(|e| {
        io::Error::other(format!(
            "Ghost: Dokany 2.3.1 erforderlich (se drive install-runtime): {e}"
        ))
    })?;
    let token = super::super::store::new_project_id().map_err(io::Error::other)?;
    let serial = u32::from_str_radix(&token[..8], 16).map_err(io::Error::other)? | 1;
    let token = format!("se.ghost.{token}");
    let context = Box::new(Context {
        state: state.clone(),
        mounted: OnceLock::new(),
        serial,
        descriptor: descriptor(&token).map_err(stage("Laufwerksrechte"))?,
        token,
        home: wide(home),
        issuer: std::process::id(),
    });
    let mut options = Box::<DokanOptions>::default();
    options.global_context = (&*context as *const Context) as usize as u64;
    options.timeout = 60000;
    options.allocation_unit_size = 4096;
    options.sector_size = 512;
    if context.descriptor.len() > options.volume_security_descriptor.len() {
        return Err(io::Error::other("Ghost: ACL zu groß"));
    }
    options.volume_security_descriptor_length = context.descriptor.len() as u32;
    for (out, &b) in options
        .volume_security_descriptor
        .iter_mut()
        .zip(&context.descriptor)
    {
        *out = b as i8
    }
    let mut methods = Box::new(callbacks::operations());
    methods.mounted = Some(mounted);
    let reservation = reserve(cancel).map_err(stage("Laufwerksreservierung"))?;
    let mut letters = (b'D'..=b'Z').rev();
    let (fs, drive) = loop {
        let used = unsafe { GetLogicalDrives() };
        if used == 0 {
            return Err(io::Error::last_os_error());
        }
        let letter = letters
            .find(|c| used & (1u32 << (*c - b'A')) == 0 && unassigned(*c))
            .ok_or_else(|| io::Error::other("Kein freier Ghost-Laufwerksbuchstabe"))?
            as char;
        let drive = wide(format!("{letter}:\\"));
        options.mount_point = drive.as_ptr();
        // DirectoryHandle::open_root canonicalizes the pinned path. A DOS
        // symbolic link alone provides no mount-manager volume mapping.
        options.options = OPTION_CURRENT_SESSION | OPTION_MOUNT_MANAGER;
        match unsafe { driver.create_file_system_raw(&mut *options, &mut *methods) } {
            Ok(fs) => break (fs, drive),
            Err(DokanyCreateError::InvalidDriveLetter) => continue,
            Err(e) => return Err(io::Error::other(e)),
        }
    };
    let session = Volume {
        fs,
        profile: Default::default(),
        context,
        _options: options,
        _methods: methods,
        _drive: drive,
    };
    let letter = session
        .context
        .mounted
        .get()
        .ok_or_else(|| io::Error::other("Ghost: Dokany bestätigte kein Laufwerk"))?;
    let path = PathBuf::from(format!("{letter}:\\{}", session.context.token));
    let mounted = session.pin(&path)?;
    let identity = mounted.identity().map_err(stage("Verzeichniskennung"))?;
    // Qualify a second open before publishing the lease. Do not retain our
    // own root or drive handles when the dispatcher is idle: during forced
    // process exit their CLEANUP can precede Dokany's keepalive close.
    drop(session.backend(&path, &identity)?);
    drop(mounted);
    drop(reservation);
    Ok(Runtime {
        path,
        identity,
        state,
        session: Some(session),
        update_lease: Some(update_lease),
    })
}

impl Volume {
    fn pin(&self, path: &Path) -> Result<Dir> {
        if !self.fs.is_running() {
            return Err(io::Error::other("Ghost: Laufwerk getrennt"));
        }
        let mounted = Dir::open_root(path).map_err(stage("Laufwerkswurzel öffnen"))?;
        let (device, id, high, _, _) =
            host::facts(mounted.file()).map_err(stage("Laufwerkskennung"))?;
        let serial = self.context.serial;
        if device != u64::from(serial) || id != metadata::root_index(serial) || high != 0 {
            return Err(io::Error::other(
                "Ghost: falsches Laufwerk oder Wurzelverzeichnis",
            ));
        }
        Ok(mounted)
    }

    pub(super) fn backend(&self, path: &Path, identity: &str) -> Result<crate::vfs::BackendHandle> {
        // Check the *same* pin that will serve the operation. Neither the
        // drive letter nor a successful earlier path check is authority.
        let mounted = self.pin(path)?;
        if mounted.identity().map_err(stage("Verzeichniskennung"))? != identity {
            return Err(io::Error::other("Ghost: Laufwerk gewechselt"));
        }
        let backend = crate::vfs::ConfinedLocalBackend::from_confined(
            mounted,
            &path.to_string_lossy().replace('\\', "/"),
        )
        .map_err(stage("Lokales Dateisystem"))?
        .ok_or_else(|| io::Error::other("Ghost: kein lokales Volume"))?;
        if !self.fs.is_running() {
            return Err(io::Error::other("Ghost: Laufwerk getrennt"));
        }
        Ok(Arc::new(backend))
    }

    pub(super) fn finish(self) -> Result<()> {
        let Self { profile, .. } = self;
        profile.finish()
    }

    pub(super) fn command(
        &self,
        work: &Path,
        root: &Path,
        spec: ElevatedSpec,
    ) -> Result<ElevatedSpec> {
        let held = self.pin(work)?;
        {
            let state = self
                .context
                .state
                .lock()
                .map_err(|_| io::Error::other("Ghost: Volume-Fehler"))?;
            if !state.as_ref().is_some_and(State::private_cache) {
                return Err(io::Error::other("Ghost: .cache ist nicht privat"));
            }
        }
        let request = super::launch::wrap(work, held, root, spec, &self.context.token)?;
        self.profile.ensure(&self.context.token)?;
        Ok(request)
    }
}
