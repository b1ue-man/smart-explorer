//! Secure, delay-loaded Dokany with a byte-verified private batching capability.

use std::{
    collections::HashMap,
    ffi::c_void,
    path::Path,
    ptr::{null_mut, NonNull},
    sync::{Arc, Mutex, OnceLock},
};

use windows_sys::Win32::Foundation::{GetLastError, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT};

use crate::mount::{validate_dokany_version_domains, DokanyVersionCompatibilityError};

use super::dokany_abi::{
    DokanFileInfo, DokanHandle, DokanOperations, DokanOptions, NtStatus,
    DOKANY_DRIVER_PROTOCOL_VERSION, DOKANY_LIBRARY_API_VERSION, OPTION_ALLOW_IPC_BATCHING, SUCCESS,
};
use super::{private_payload::PrivatePayload, runtime_loader::LoadedModule};

#[path = "runtime_errors.rs"]
mod runtime_errors;
pub use runtime_errors::{
    DokanyCreateError, DokanyPreflightError, DokanyRuntimeInfo, DokanyWaitOutcome,
};

type InitFn = unsafe extern "system" fn();
type ShutdownFn = unsafe extern "system" fn();
type VersionFn = unsafe extern "system" fn() -> u32;
type CreateFileSystemFn =
    unsafe extern "system" fn(*mut DokanOptions, *mut DokanOperations, *mut DokanHandle) -> i32;
type IsFileSystemRunningFn = unsafe extern "system" fn(DokanHandle) -> i32;
type WaitForFileSystemClosedFn = unsafe extern "system" fn(DokanHandle, u32) -> u32;
type CloseHandleFn = unsafe extern "system" fn(DokanHandle);
type ResetTimeoutFn = unsafe extern "system" fn(u32, *mut DokanFileInfo) -> i32;
type IsNameInExpressionFn = unsafe extern "system" fn(*const u16, *const u16, i32) -> i32;
type NtStatusFromWin32Fn = unsafe extern "system" fn(u32) -> NtStatus;
type BatchContinuationCountFn = unsafe extern "system" fn(DokanHandle) -> u64;
type NotifyEntryFn = unsafe extern "system" fn(DokanHandle, *const u16, i32) -> i32;
type NotifyUpdateFn = unsafe extern "system" fn(DokanHandle, *const u16) -> i32;

#[derive(Clone)]
pub struct DokanyRuntime {
    inner: Arc<RuntimeInner>,
}

impl DokanyRuntime {
    /// Inspects the System32 `dokan2.dll` symbols, library API 231 and driver
    /// protocol `0x190` without calling `DokanInit` or `DokanShutdown`
    /// (`R2-2-003`), so concurrent status or install checks never mutate
    /// process-wide Dokany global state.
    pub fn inspect_system32() -> Result<DokanyRuntimeInfo, DokanyPreflightError> {
        let module = LoadedModule::system32()?;
        let api = Api::resolve(&module)?;
        Self::validate_info(&api)
    }

    /// Loads only the System32 copy, validates library API 231 and driver
    /// protocol `0x190`, then initializes Dokany under a process-wide
    /// reference-counted lock. No DLL access occurs before this explicit call.
    pub fn preflight() -> Result<Self, DokanyPreflightError> {
        Self::initialize(LoadedModule::system32()?, false)
    }

    /// Selection owns fallback. The task suite can require this path without
    /// silently succeeding against the official, non-batched runtime instead.
    pub(super) fn preflight_private(cache_root: &Path) -> Result<Self, DokanyPreflightError> {
        let payload = PrivatePayload::stage(cache_root)
            .map_err(|error| DokanyPreflightError::PrivateRuntimeRejected { detail: error.to_string() })?
            .ok_or_else(|| DokanyPreflightError::PrivateRuntimeRejected {
                detail: "this build has no embedded private runtime".into(),
            })?;
        Self::initialize(LoadedModule::private(payload)?, true)
    }

    fn validate_info(api: &Api) -> Result<DokanyRuntimeInfo, DokanyPreflightError> {
        let library_api = unsafe { (api.version)() };
        let driver_protocol = unsafe { (api.driver_protocol_version)() };
        validate_dokany_version_domains(library_api, driver_protocol).map_err(
            |error| match error {
                DokanyVersionCompatibilityError::LibraryApiMismatch { expected, found } => {
                    DokanyPreflightError::LibraryApiMismatch { expected, found }
                }
                DokanyVersionCompatibilityError::DriverUnavailable => {
                    DokanyPreflightError::DriverUnavailable
                }
                DokanyVersionCompatibilityError::DriverProtocolMismatch { expected, found } => {
                    DokanyPreflightError::DriverProtocolMismatch { expected, found }
                }
            },
        )?;
        Ok(DokanyRuntimeInfo {
            required_library_api: DOKANY_LIBRARY_API_VERSION,
            library_api,
            required_driver_protocol: DOKANY_DRIVER_PROTOCOL_VERSION,
            driver_protocol,
        })
    }

    fn initialize(module: LoadedModule, private: bool) -> Result<Self, DokanyPreflightError> {
        let api = Api::resolve(&module)?;
        let batch_counter = if private {
            let raw = module.symbol(b"SmartExplorerBatchContinuationCountV1\0",
                "SmartExplorerBatchContinuationCountV1")?;
            Some(unsafe { std::mem::transmute::<
                unsafe extern "system" fn() -> isize, BatchContinuationCountFn
            >(raw) })
        } else {
            None
        };
        let info = Self::validate_info(&api)?;
        {
            let mut counts = dokan_init_counts()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if acquire_init_slot(&mut counts, module.base_key()) {
                unsafe { (api.init)() };
            }
        }
        Ok(Self {
            inner: Arc::new(RuntimeInner {
                _module: module,
                api,
                batch_counter,
                info,
            }),
        })
    }

    pub fn info(&self) -> DokanyRuntimeInfo {
        self.inner.info
    }

    pub(super) fn is_private(&self) -> bool {
        self.inner.batch_counter.is_some()
    }

    pub(super) fn loaded_path(&self) -> std::io::Result<std::path::PathBuf> {
        self.inner._module.path()
    }

    /// `options` must be non-null, aligned and exclusively writable for this
    /// call. It, `operations`, their referenced strings, and `global_context`
    /// must remain valid until the returned filesystem has been closed.
    pub unsafe fn create_file_system_raw(
        &self,
        options: *mut DokanOptions,
        operations: *mut DokanOperations,
    ) -> Result<DokanyFileSystem, DokanyCreateError> {
        if !self.is_private() {
            self.inner._module.retain_official_callbacks_until_exit()
                .map_err(DokanyCreateError::CallbackLibraryLifetime)?;
        }
        // Apply on every attempt, not only when initially allocating options:
        // Dokany may change its caller-owned flags while selecting workers.
        unsafe { (*options).prepare_for_create() };
        // Only byte-verified private runtime ownership grants batching. The
        // official path retains the guard on every reused/create attempt.
        if self.is_private() && unsafe { (*options).single_thread == 0 } {
            unsafe { (*options).options |= OPTION_ALLOW_IPC_BATCHING };
        }
        let mut handle: DokanHandle = null_mut();
        let status =
            unsafe { (self.inner.api.create_file_system)(options, operations, &mut handle) };
        if status != SUCCESS {
            return Err(DokanyCreateError::from_code(status));
        }
        let handle = NonNull::new(handle).ok_or(DokanyCreateError::NullHandle)?;
        Ok(DokanyFileSystem {
            runtime: Arc::clone(&self.inner),
            handle: Some(handle),
        })
    }

    pub unsafe fn reset_timeout(
        &self,
        timeout_ms: u32,
        file_info: *mut DokanFileInfo,
    ) -> bool {
        unsafe { (self.inner.api.reset_timeout)(timeout_ms, file_info) != 0 }
    }

    pub unsafe fn is_name_in_expression(
        &self,
        expression: *const u16,
        name: *const u16,
        ignore_case: bool,
    ) -> bool {
        unsafe {
            (self.inner.api.is_name_in_expression)(expression, name, i32::from(ignore_case)) != 0
        }
    }

    pub fn nt_status_from_win32(&self, error: u32) -> NtStatus {
        unsafe { (self.inner.api.nt_status_from_win32)(error) }
    }
}

pub struct DokanyFileSystem {
    runtime: Arc<RuntimeInner>,
    handle: Option<NonNull<c_void>>,
}

impl DokanyFileSystem {
    pub(super) fn batch_continuation_count(&self) -> Option<u64> {
        let handle = self.handle?;
        self.runtime.batch_counter.map(|query| unsafe { query(handle.as_ptr()) })
    }

    pub(super) fn notify_create(&self, path: &[u16], directory: bool) -> bool {
        self.notify_entry(path, directory, self.runtime.api.notify_create)
    }

    pub(super) fn notify_delete(&self, path: &[u16], directory: bool) -> bool {
        self.notify_entry(path, directory, self.runtime.api.notify_delete)
    }

    fn notify_entry(&self, path: &[u16], directory: bool, notify: NotifyEntryFn) -> bool {
        self.handle.is_some_and(|handle| path.last() == Some(&0) && unsafe {
            notify(handle.as_ptr(), path.as_ptr(), i32::from(directory)) != 0
        })
    }

    pub(super) fn notify_update(&self, path: &[u16]) -> bool {
        self.handle.is_some_and(|handle| path.last() == Some(&0) && unsafe {
            (self.runtime.api.notify_update)(handle.as_ptr(), path.as_ptr()) != 0
        })
    }

    pub fn is_running(&self) -> bool {
        self.handle
            .map(|handle| unsafe {
                (self.runtime.api.is_file_system_running)(handle.as_ptr()) != 0
            })
            .unwrap_or(false)
    }

    pub fn wait(&self, timeout_ms: u32) -> DokanyWaitOutcome {
        let Some(handle) = self.handle else {
            return DokanyWaitOutcome::Closed;
        };
        match unsafe { (self.runtime.api.wait_for_file_system_closed)(handle.as_ptr(), timeout_ms) }
        {
            WAIT_OBJECT_0 => DokanyWaitOutcome::Closed,
            WAIT_TIMEOUT => DokanyWaitOutcome::Timeout,
            WAIT_FAILED => DokanyWaitOutcome::Failed {
                win32_error: unsafe { GetLastError() },
            },
            result => DokanyWaitOutcome::Unexpected(result),
        }
    }

    pub fn close(mut self) {
        self.close_inner();
    }

    fn close_inner(&mut self) {
        if let Some(handle) = self.handle.take() {
            unsafe { (self.runtime.api.close_handle)(handle.as_ptr()) };
        }
    }
}

impl Drop for DokanyFileSystem {
    fn drop(&mut self) {
        self.close_inner();
    }
}

// Dokany instance calls are thread-safe; the opaque handle is owned and closed
// exactly once by this type.
unsafe impl Send for DokanyFileSystem {}
unsafe impl Sync for DokanyFileSystem {}

struct RuntimeInner {
    _module: LoadedModule,
    api: Api,
    info: DokanyRuntimeInfo,
    batch_counter: Option<BatchContinuationCountFn>,
}

fn dokan_init_counts() -> &'static Mutex<HashMap<usize, usize>> {
    static COUNTS: OnceLock<Mutex<HashMap<usize, usize>>> = OnceLock::new();
    COUNTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn acquire_init_slot(counts: &mut HashMap<usize, usize>, key: usize) -> bool {
    let slot = counts.entry(key).or_insert(0);
    let first = *slot == 0;
    *slot = slot.saturating_add(1);
    first
}

fn release_init_slot(counts: &mut HashMap<usize, usize>, key: usize) -> bool {
    let Some(slot) = counts.get_mut(&key) else {
        return false;
    };
    *slot = slot.saturating_sub(1);
    if *slot == 0 {
        counts.remove(&key);
        true
    } else {
        false
    }
}

impl Drop for RuntimeInner {
    fn drop(&mut self) {
        let mut counts = dokan_init_counts()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if release_init_slot(&mut counts, self._module.base_key()) {
            unsafe { (self.api.shutdown)() };
        }
    }
}

// Function pointers and the loaded module are process-global Windows objects;
// Dokany documents the API and callbacks as multi-threaded.
unsafe impl Send for RuntimeInner {}
unsafe impl Sync for RuntimeInner {}

struct Api {
    init: InitFn,
    shutdown: ShutdownFn,
    version: VersionFn,
    driver_protocol_version: VersionFn,
    create_file_system: CreateFileSystemFn,
    is_file_system_running: IsFileSystemRunningFn,
    wait_for_file_system_closed: WaitForFileSystemClosedFn,
    close_handle: CloseHandleFn,
    reset_timeout: ResetTimeoutFn,
    is_name_in_expression: IsNameInExpressionFn,
    nt_status_from_win32: NtStatusFromWin32Fn,
    notify_create: NotifyEntryFn,
    notify_delete: NotifyEntryFn,
    notify_update: NotifyUpdateFn,
}

impl Api {
    fn resolve(module: &LoadedModule) -> Result<Self, DokanyPreflightError> {
        macro_rules! symbol {
            ($name:literal, $kind:ty) => {{
                let raw = module.symbol(concat!($name, "\0").as_bytes(), $name)?;
                unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(raw) }
            }};
        }

        Ok(Self {
            init: symbol!("DokanInit", InitFn),
            shutdown: symbol!("DokanShutdown", ShutdownFn),
            version: symbol!("DokanVersion", VersionFn),
            driver_protocol_version: symbol!("DokanDriverVersion", VersionFn),
            create_file_system: symbol!("DokanCreateFileSystem", CreateFileSystemFn),
            is_file_system_running: symbol!("DokanIsFileSystemRunning", IsFileSystemRunningFn),
            wait_for_file_system_closed: symbol!(
                "DokanWaitForFileSystemClosed",
                WaitForFileSystemClosedFn
            ),
            close_handle: symbol!("DokanCloseHandle", CloseHandleFn),
            reset_timeout: symbol!("DokanResetTimeout", ResetTimeoutFn),
            is_name_in_expression: symbol!("DokanIsNameInExpression", IsNameInExpressionFn),
            nt_status_from_win32: symbol!("DokanNtStatusFromWin32", NtStatusFromWin32Fn),
            notify_create: symbol!("DokanNotifyCreate", NotifyEntryFn),
            notify_delete: symbol!("DokanNotifyDelete", NotifyEntryFn),
            notify_update: symbol!("DokanNotifyUpdate", NotifyUpdateFn),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{acquire_init_slot, release_init_slot};
    use std::collections::HashMap;

    #[test]
    fn dokan_init_refcount_initializes_only_first_and_shuts_down_only_last() {
        let mut counts = HashMap::new();
        assert!(acquire_init_slot(&mut counts, 0x1000));
        assert!(!acquire_init_slot(&mut counts, 0x1000));
        assert!(acquire_init_slot(&mut counts, 0x2000));
        assert!(!release_init_slot(&mut counts, 0x1000));
        assert!(release_init_slot(&mut counts, 0x1000));
        assert!(!release_init_slot(&mut counts, 0x1000));
        assert!(release_init_slot(&mut counts, 0x2000));
        assert!(counts.is_empty());
    }
}
