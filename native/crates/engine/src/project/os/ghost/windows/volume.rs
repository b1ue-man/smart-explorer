//! Private Dokany drive. All allocations referenced through the C ABI stay
//! pinned until DokanCloseHandle has drained the dispatchers.
use super::{host, io, Arc, Dir, ElevatedSpec, Mutex, Path, PathBuf, Result, Runtime, State};
use crate::mount::os::windows::{
    DokanOperations, DokanOptions, DokanyCreateError, DokanyFileSystem, DokanyRuntime,
    OPTION_CURRENT_SESSION,
};
use crate::share::platform_exec::exec_account_security::{
    current_user_sid, wide, SecurityDescriptor,
};
use crate::share::platform_exec::exec_ghost;
use windows_sys::Win32::{
    Security::GetSecurityDescriptorLength, Storage::FileSystem::GetLogicalDrives,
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
    serial: u32,
    token: String,
    home: Vec<u16>,
    descriptor: Vec<u8>,
    issuer: u32,
}
pub(super) struct Volume {
    fs: DokanyFileSystem,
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

pub(super) fn mount(state: Arc<Mutex<Option<State>>>, home: &Path) -> Result<Runtime> {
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
        serial,
        descriptor: descriptor(&token)?,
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
    let mut letters = (b'D'..=b'Z').rev();
    let (fs, drive, letter) = loop {
        let used = unsafe { GetLogicalDrives() };
        if used == 0 {
            return Err(io::Error::last_os_error());
        }
        let letter = letters
            .find(|c| used & (1u32 << (*c - b'A')) == 0)
            .ok_or_else(|| io::Error::other("Kein freier Ghost-Laufwerksbuchstabe"))?
            as char;
        let drive = wide(format!("{letter}:\\"));
        options.mount_point = drive.as_ptr();
        options.options = OPTION_CURRENT_SESSION;
        match unsafe { driver.create_file_system_raw(&mut *options, &mut *methods) } {
            Ok(fs) => break (fs, drive, letter),
            Err(DokanyCreateError::InvalidDriveLetter) => continue,
            Err(e) => return Err(io::Error::other(e)),
        }
    };
    let path = PathBuf::from(format!("{letter}:\\{}", context.token));
    let session = Volume {
        fs,
        context,
        _options: options,
        _methods: methods,
        _drive: drive,
    };
    let mounted = Dir::open_root(&path)?;
    let identity = mounted.identity()?;
    let backend = crate::vfs::ConfinedLocalBackend::from_confined(
        mounted,
        &path.to_string_lossy().replace('\\', "/"),
    )?
    .ok_or_else(|| io::Error::other("Ghost: kein lokales Volume"))?;
    if !session.fs.is_running() || Dir::open_root(&path)?.identity()? != identity {
        return Err(io::Error::other("Ghost: Laufwerk gewechselt"));
    }
    Ok(Runtime {
        path,
        identity,
        state,
        session: Some(session),
        backend: Some(Arc::new(backend)),
    })
}

impl Volume {
    pub(super) fn command(
        &self,
        work: &Path,
        root: &Path,
        spec: ElevatedSpec,
    ) -> Result<ElevatedSpec> {
        if !self.fs.is_running() {
            return Err(io::Error::other("Ghost: Laufwerk getrennt"));
        }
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
        super::launch::wrap(work, root, spec, &self.context.token)
    }
}
