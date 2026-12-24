//! Local, message-framed IPC with bounded memory and peer-aware deadlines.
use crate::local_access::protocol::MAX_FRAME;
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs::File,
    io,
    mem::{offset_of, size_of, size_of_val},
    os::windows::io::{AsRawHandle, FromRawHandle},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_DATA, ERROR_NO_TOKEN,
        ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, GENERIC_ALL, GENERIC_READ, GENERIC_WRITE,
        HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
    },
    Security::{
        AddAccessAllowedAceEx, CreateWellKnownSid, EqualSid, GetLengthSid, GetTokenInformation,
        InitializeAcl, InitializeSecurityDescriptor, SetSecurityDescriptorControl,
        SetSecurityDescriptorDacl, SetSecurityDescriptorOwner, TokenUser,
        WinBuiltinAdministratorsSid, WinLocalSystemSid, ACCESS_ALLOWED_ACE, ACL, PSID,
        SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR, SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER,
    },
    Storage::FileSystem::{
        CreateFileW, ReadFile, WriteFile, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING,
        PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    },
    System::{
        Pipes::*,
        Threading::{
            GetCurrentProcess, GetCurrentThread, OpenProcessToken, OpenThreadToken,
            WaitForSingleObject,
        },
    },
};

const ACL_REVISION: u32 = 2;
const SECURITY_DESCRIPTOR_REVISION: u32 = 1;

pub(super) struct Pipe(File);

struct Token(HANDLE);
impl Drop for Token {
    fn drop(&mut self) {
        // SAFETY: owns one opened token handle.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Protected DACL for the single-instance elevation pipe: grants access only
/// to the calling `TokenUser`, `BUILTIN\Administrators` (supporting standard
/// users who enter separate local administrator credentials in UAC) and
/// `NT AUTHORITY\SYSTEM`, denying `Everyone`/`Anonymous` pipe-squatting DoS.
struct PipeSecurity {
    descriptor: SECURITY_DESCRIPTOR,
    _acl: Vec<u64>,
    _user: Vec<u64>,
}

impl PipeSecurity {
    fn new() -> io::Result<Self> {
        let token = effective_token()?;
        let user = query_token_user(&token)?;
        // SAFETY: query_token_user returned a valid, 8-byte-aligned TOKEN_USER.
        let user_sid = unsafe { (*(user.as_ptr().cast::<TOKEN_USER>())).User.Sid };
        let make_sid = |kind| -> io::Result<[u64; 16]> {
            let mut buffer = [0u64; 16];
            let mut bytes = size_of_val(&buffer) as u32;
            if unsafe {
                CreateWellKnownSid(kind, null_mut(), buffer.as_mut_ptr().cast(), &mut bytes)
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(buffer)
        };
        let admins = make_sid(WinBuiltinAdministratorsSid)?;
        let system = make_sid(WinLocalSystemSid)?;
        let admins_sid: PSID = admins.as_ptr() as PSID;
        let system_sid: PSID = system.as_ptr() as PSID;
        let mut sids = vec![user_sid];
        if unsafe { EqualSid(user_sid, admins_sid) } == 0 {
            sids.push(admins_sid);
        }
        if unsafe { EqualSid(user_sid, system_sid) } == 0
            && unsafe { EqualSid(admins_sid, system_sid) } == 0
        {
            sids.push(system_sid);
        }
        let acl_bytes: usize = size_of::<ACL>()
            + sids
                .iter()
                .map(|&sid| {
                    offset_of!(ACCESS_ALLOWED_ACE, SidStart) + unsafe { GetLengthSid(sid) } as usize
                })
                .sum::<usize>();
        let mut acl = vec![0u64; acl_bytes.div_ceil(size_of::<u64>())];
        let acl_ptr = acl.as_mut_ptr().cast::<ACL>();
        let mut descriptor: SECURITY_DESCRIPTOR = unsafe { std::mem::zeroed() };
        let sd_ptr = (&mut descriptor as *mut SECURITY_DESCRIPTOR).cast();
        // SAFETY: acl and user buffers stay live and unresized; AddAccessAllowedAceEx
        // copies each SID into `acl` before local stack SID buffers go out of scope.
        unsafe {
            win(InitializeAcl(acl_ptr, acl_bytes as u32, ACL_REVISION))?;
            for sid in sids {
                win(AddAccessAllowedAceEx(
                    acl_ptr,
                    ACL_REVISION,
                    0,
                    GENERIC_ALL,
                    sid,
                ))?;
            }
            win(InitializeSecurityDescriptor(
                sd_ptr,
                SECURITY_DESCRIPTOR_REVISION,
            ))?;
            win(SetSecurityDescriptorOwner(sd_ptr, user_sid, 0))?;
            win(SetSecurityDescriptorDacl(sd_ptr, 1, acl_ptr, 0))?;
            win(SetSecurityDescriptorControl(
                sd_ptr,
                SE_DACL_PROTECTED,
                SE_DACL_PROTECTED,
            ))?;
        }
        Ok(Self {
            descriptor,
            _acl: acl,
            _user: user,
        })
    }

    fn attributes(&mut self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: (&mut self.descriptor as *mut SECURITY_DESCRIPTOR).cast(),
            bInheritHandle: 0,
        }
    }
}

fn effective_token() -> io::Result<Token> {
    let mut handle = null_mut();
    if unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut handle) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_NO_TOKEN as i32) {
            return Err(error);
        }
        win(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) })?;
    }
    Ok(Token(handle))
}

fn query_token_user(token: &Token) -> io::Result<Vec<u64>> {
    let mut needed = 0u32;
    let first = unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut needed) };
    if first != 0
        || io::Error::last_os_error().raw_os_error() != Some(ERROR_INSUFFICIENT_BUFFER as i32)
    {
        return Err(io::Error::last_os_error());
    }
    if (needed as usize) < size_of::<TOKEN_USER>() || needed > 64 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid token user size",
        ));
    }
    let mut buffer = vec![0u64; (needed as usize).div_ceil(size_of::<u64>())];
    win(unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    })?;
    Ok(buffer)
}

fn win(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

impl Pipe {
    pub(super) fn server(name: &str) -> io::Result<Self> {
        let mut security = PipeSecurity::new()?;
        let attributes = security.attributes();
        let handle = unsafe {
            CreateNamedPipeW(
                wide(name).as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_MESSAGE
                    | PIPE_READMODE_MESSAGE
                    | PIPE_NOWAIT
                    | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                MAX_FRAME as u32,
                MAX_FRAME as u32,
                0,
                &attributes,
            )
        };
        Self::from_created(handle)
    }

    pub(super) fn client(name: &str) -> io::Result<Self> {
        let handle = unsafe {
            CreateFileW(
                wide(name).as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                null_mut(),
            )
        };
        let pipe = Self::from_created(handle)?;
        let mode = PIPE_READMODE_MESSAGE | PIPE_NOWAIT;
        if unsafe { SetNamedPipeHandleState(pipe.raw(), &mode, null(), null()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(pipe)
    }

    fn from_created(handle: HANDLE) -> io::Result<Self> {
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // This constructor takes ownership of a newly created OS handle.
        Ok(Self(unsafe { File::from_raw_handle(handle) }))
    }

    pub(super) fn raw(&self) -> HANDLE {
        self.0.as_raw_handle()
    }

    pub(super) fn accept(&self, peer: HANDLE) -> io::Result<()> {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            if unsafe { ConnectNamedPipe(self.raw(), null_mut()) } != 0 {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            match error.raw_os_error().map(|code| code as u32) {
                Some(ERROR_PIPE_CONNECTED) => return Ok(()),
                Some(ERROR_PIPE_LISTENING) => pause(peer, end)?,
                _ => return Err(error),
            }
        }
    }

    pub(super) fn peer_id(&self, server: bool) -> io::Result<u32> {
        let mut pid = 0;
        let ok = unsafe {
            if server {
                GetNamedPipeClientProcessId(self.raw(), &mut pid)
            } else {
                GetNamedPipeServerProcessId(self.raw(), &mut pid)
            }
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(pid)
    }

    pub(super) fn send(&self, value: &impl Serialize, peer: HANDLE) -> io::Result<()> {
        let data = serde_json::to_vec(value).map_err(io::Error::other)?;
        if data.len() > MAX_FRAME {
            return Err(io::Error::other("Lesehelfer-Nachricht zu groß"));
        }
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let mut written = 0;
            if unsafe {
                WriteFile(
                    self.raw(),
                    data.as_ptr(),
                    data.len() as u32,
                    &mut written,
                    null_mut(),
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            if written as usize == data.len() {
                return Ok(());
            }
            if written != 0 {
                return Err(io::Error::other("Unvollständige Lesehelfer-Nachricht"));
            }
            pause(peer, end)?;
        }
    }

    pub(super) fn receive<T: DeserializeOwned>(
        &self,
        peer: HANDLE,
        timeout: Duration,
    ) -> io::Result<T> {
        let mut data = vec![0; MAX_FRAME];
        let end = Instant::now() + timeout;
        loop {
            let mut count = 0;
            if unsafe {
                ReadFile(
                    self.raw(),
                    data.as_mut_ptr(),
                    data.len() as u32,
                    &mut count,
                    null_mut(),
                )
            } != 0
            {
                if count == 0 {
                    return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
                }
                return serde_json::from_slice(&data[..count as usize])
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error));
            }
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_NO_DATA as i32) {
                return Err(error);
            }
            pause(peer, end)?;
        }
    }
}

fn pause(peer: HANDLE, deadline: Instant) -> io::Result<()> {
    if unsafe { WaitForSingleObject(peer, 0) } != WAIT_TIMEOUT {
        return Err(io::Error::from(io::ErrorKind::BrokenPipe));
    }
    if Instant::now() >= deadline {
        return Err(io::Error::from(io::ErrorKind::TimedOut));
    }
    std::thread::sleep(Duration::from_millis(10));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_access::protocol::PIPE_PREFIX;
    use windows_sys::Win32::Security::{
        GetAce, GetSecurityDescriptorControl, GetSecurityDescriptorDacl, WinWorldSid,
        DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    };

    #[test]
    fn pipe_server_applies_protected_owner_admin_system_dacl() {
        // LockedImage::current() also exercises R1-1-SEC-003 on the test binary.
        let _image = super::super::image_lock::LockedImage::current().unwrap();

        let mut random = [0u8; 16];
        getrandom::getrandom(&mut random).unwrap();
        let nonce: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let pipe_name = format!("{PIPE_PREFIX}test-{nonce}");
        let server = Pipe::server(&pipe_name).unwrap();

        let mut raw_sd = super::super::directory_handle::create::private_security::descriptor(
            &server.0,
            DACL_SECURITY_INFORMATION | OWNER_SECURITY_INFORMATION,
        )
        .unwrap();
        let sd_ptr = raw_sd.as_mut_ptr().cast();
        let mut present = 0;
        let mut acl: *mut ACL = null_mut();
        let mut defaulted = 0;
        let mut control = 0;
        let mut revision = 0;
        unsafe {
            win(GetSecurityDescriptorDacl(
                sd_ptr,
                &mut present,
                &mut acl,
                &mut defaulted,
            ))
            .unwrap();
            win(GetSecurityDescriptorControl(
                sd_ptr,
                &mut control,
                &mut revision,
            ))
            .unwrap();
            assert_ne!(present, 0);
            assert!(!acl.is_null());
            assert_ne!(control & SE_DACL_PROTECTED, 0);
            let count = u32::from((*acl).AceCount);
            assert!((2..=3).contains(&count), "unexpected ACE count: {count}");

            let mut world = [0u64; 16];
            let mut world_bytes = size_of_val(&world) as u32;
            win(CreateWellKnownSid(
                WinWorldSid,
                null_mut(),
                world.as_mut_ptr().cast(),
                &mut world_bytes,
            ))
            .unwrap();
            for idx in 0..count {
                let mut ace_ptr = null_mut();
                win(GetAce(acl, idx, &mut ace_ptr)).unwrap();
                let ace = ace_ptr.cast::<ACCESS_ALLOWED_ACE>();
                assert_eq!((*ace).Header.AceType, 0);
                let sid: PSID = std::ptr::addr_of_mut!((*ace).SidStart).cast();
                assert_eq!(
                    EqualSid(sid, world.as_ptr() as PSID),
                    0,
                    "Everyone must never be granted pipe access"
                );
            }
        }

        let client = Pipe::client(&pipe_name).unwrap();
        let self_process = unsafe { GetCurrentProcess() };
        server.accept(self_process).unwrap();
        client.send(&0xC0DE_1234u32, self_process).unwrap();
        let echoed: u32 = server
            .receive(self_process, Duration::from_secs(5))
            .unwrap();
        assert_eq!(echoed, 0xC0DE_1234u32);
    }
}
