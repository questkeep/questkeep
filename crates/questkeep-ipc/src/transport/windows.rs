//! Named pipes. The first instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`, which fails
//! when any process already has the name: claiming and checking are one step. The listener always
//! keeps one instance waiting, so the name never lapses while the app runs; the OS frees it when the
//! process ends, a crash included.

#![allow(unsafe_code)]

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
};
use windows_sys::Win32::System::IO::CancelIoEx;
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId,
    PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::ClaimError;
use crate::Endpoint;

pub(crate) type Stream = File;

const BUFFER_SIZE: u32 = 64 * 1024;
/// How long a client waits while every pipe instance is busy (the app makes a new one right
/// after each connection).
const BUSY_WAIT: Duration = Duration::from_secs(5);

pub(crate) struct Listener {
    name: Vec<u16>,
    security: SecurityDescriptor,
    /// The instance the next client connects to.
    waiting: OwnedHandle,
}

// SAFETY: the security descriptor is only read (by CreateNamedPipeW) and freed once, on drop.
unsafe impl Send for Listener {}

impl Listener {
    pub(crate) fn claim(endpoint: &Endpoint) -> Result<Self, ClaimError> {
        let name = wide(endpoint.pipe_name());
        let security = SecurityDescriptor::current_user_only().map_err(ClaimError::Io)?;
        let waiting = create_instance(&name, &security, true).map_err(|err| {
            if err.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) {
                ClaimError::InUse
            } else {
                ClaimError::Io(err)
            }
        })?;
        Ok(Self {
            name,
            security,
            waiting,
        })
    }

    pub(crate) fn accept(&mut self) -> io::Result<File> {
        // SAFETY: `waiting` is a valid pipe handle owned by self; no OVERLAPPED (blocking call).
        let connected = unsafe {
            ConnectNamedPipe(self.waiting.as_raw_handle() as HANDLE, std::ptr::null_mut())
        };
        if connected == 0 {
            // SAFETY: no arguments.
            let error = unsafe { GetLastError() };
            // A client that connected between creating the instance and this call is fine.
            if error != ERROR_PIPE_CONNECTED {
                return Err(io::Error::from_raw_os_error(error as i32));
            }
        }
        // The next instance before handing this one out: the name stays claimed throughout.
        let next = create_instance(&self.name, &self.security, false)?;
        let client = std::mem::replace(&mut self.waiting, next);
        Ok(File::from(client))
    }
}

fn create_instance(
    name: &[u16],
    security: &SecurityDescriptor,
    first: bool,
) -> io::Result<OwnedHandle> {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: security.0,
        bInheritHandle: 0,
    };
    let open_mode = PIPE_ACCESS_DUPLEX
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    // SAFETY: `name` is NUL-terminated UTF-16; `attributes` and its descriptor outlive the call.
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            open_mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER_SIZE,
            BUFFER_SIZE,
            0,
            &attributes,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a fresh, valid handle that nothing else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle as _) })
}

pub(crate) fn connect(endpoint: &Endpoint) -> io::Result<File> {
    let started = Instant::now();
    loop {
        match OpenOptions::new()
            .read(true)
            .write(true)
            // The server may identify the client, never act as it (review finding M4).
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(endpoint.pipe_name())
        {
            Ok(file) => {
                check_server_user(&file)?;
                return Ok(file);
            }
            Err(err)
                if err.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                    && started.elapsed() < BUSY_WAIT =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(err) => return Err(err),
        }
    }
}

/// Refuses a pipe whose server process runs as another user (review finding M4): pipe names are
/// global, so another account could create this library's pipe first and answer in its place.
/// A server whose user can't be read counts as foreign.
fn check_server_user(pipe: &File) -> io::Result<()> {
    let foreign = |detail: &str| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "the pipe of this library is served by a program that does not run as you \
                 ({detail}), so qk does not talk to it"
            ),
        )
    };
    let mut pid = 0u32;
    // SAFETY: a valid client pipe handle owned by `pipe`; `pid` is an out pointer.
    if unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle() as HANDLE, &mut pid) } == 0 {
        return Err(foreign("its process is unknown"));
    }
    // SAFETY: no pointers; the result is checked before use.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return Err(foreign("its process can't be opened"));
    }
    // SAFETY: a fresh, valid process handle that nothing else owns.
    let process = unsafe { OwnedHandle::from_raw_handle(process as _) };
    let server = process_user_sid(process.as_raw_handle() as HANDLE)
        .map_err(|_| foreign("its user can't be read"))?;
    let own = current_user_sid()?;
    if server == own {
        Ok(())
    } else {
        Err(foreign("it runs as another user"))
    }
}

/// Ends a read waiting on a server connection, from another thread: the read fails at once.
/// It cancels the pending read rather than disconnecting the pipe: on a synchronous handle a
/// disconnect would wait behind that very read. A read that starts after the cancel is not
/// affected, so callers repeat it until the reading side has given up.
pub(crate) struct Closer(File);

impl Closer {
    pub(crate) fn new(stream: &File) -> io::Result<Self> {
        stream.try_clone().map(Self)
    }

    pub(crate) fn close(&self) {
        // SAFETY: a valid pipe handle owned by self; a null OVERLAPPED cancels every operation
        // on the handle, synchronous ones included.
        unsafe { CancelIoEx(self.0.as_raw_handle() as HANDLE, std::ptr::null()) };
    }
}

/// A security descriptor that lets only the current user (and SYSTEM) open the pipe. The default
/// one would let every local account read from it.
struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl SecurityDescriptor {
    fn current_user_only() -> io::Result<Self> {
        let sid = current_user_sid()?;
        // P: protected (no inherited entries); GA: generic all; SY: LocalSystem.
        let sddl = wide(&format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})"));
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: `sddl` is NUL-terminated; the out pointer is valid; the size is optional.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(descriptor))
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        // SAFETY: allocated by ConvertStringSecurityDescriptorToSecurityDescriptorW with LocalAlloc.
        unsafe { LocalFree(self.0) };
    }
}

/// The current user's SID as text (`S-1-5-21-...`).
fn current_user_sid() -> io::Result<String> {
    // SAFETY: no arguments; the pseudo handle of the current process needs no closing.
    process_user_sid(unsafe { GetCurrentProcess() })
}

/// The SID of the user `process` runs as, as text.
fn process_user_sid(process: HANDLE) -> io::Result<String> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: a valid process handle (or the current process's pseudo handle); `token` is an
    // out pointer.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a fresh token handle owned here.
    let token = unsafe { OwnedHandle::from_raw_handle(token as _) };
    let mut needed = 0u32;
    // SAFETY: a size query (null buffer, length 0) fills only `needed`.
    unsafe {
        GetTokenInformation(
            token.as_raw_handle() as HANDLE,
            TokenUser,
            std::ptr::null_mut(),
            0,
            &mut needed,
        )
    };
    // u64 elements keep the buffer aligned for TOKEN_USER.
    let mut buffer = vec![0u64; (needed as usize).div_ceil(8).max(1)];
    // SAFETY: the buffer holds `needed` bytes.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle() as HANDLE,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            needed,
            &mut needed,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: GetTokenInformation wrote a TOKEN_USER at the start of the aligned buffer.
    let user = unsafe { &*(buffer.as_ptr().cast::<TOKEN_USER>()) };
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: the SID points into `buffer`, which is alive; `text` is an out pointer.
    if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `text` is a NUL-terminated UTF-16 string allocated by the call; reading stops at
    // the NUL, inside it.
    let len = (0..)
        .take_while(|&i| unsafe { *text.wrapping_add(i) } != 0)
        .count();
    // SAFETY: the `len` characters before the NUL, counted above.
    let sid = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len) });
    // SAFETY: allocated with LocalAlloc by ConvertSidToStringSidW.
    unsafe { LocalFree(text.cast()) };
    Ok(sid)
}

fn wide(text: &str) -> Vec<u16> {
    std::ffi::OsStr::new(text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_of_this_user_is_accepted() {
        let dir = std::env::temp_dir().join(format!("qk-ipc-user-{}", std::process::id()));
        let endpoint = Endpoint::for_data_root(&dir);
        let mut listener = Listener::claim(&endpoint).unwrap();
        let server = std::thread::spawn(move || listener.accept().map(|_| ()));
        let client = connect(&endpoint).unwrap();
        server.join().unwrap().unwrap();
        // This process is the server here: its own user.
        check_server_user(&client).unwrap();
    }

    #[test]
    fn a_pipe_without_a_server_process_is_refused() {
        // A plain file has no pipe server: treated like a foreign one.
        let file = tempfile::tempfile().unwrap();
        let err = check_server_user(&file).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert!(err.to_string().contains("does not run as you"), "{err}");
    }
}
