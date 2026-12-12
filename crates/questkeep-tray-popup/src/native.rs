//! Owners of the popup's Win32 and COM resources (`docs/CONVENTIONS.md`, rule 12): COM per
//! thread ([`Com`]), loaded system libraries ([`Library`]), the Windows build number, and
//! [`no_unwind`], which keeps a panic from unwinding out of a callback Windows calls.

#![allow(unsafe_code)]

use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

use windows::Wdk::System::SystemServices::RtlGetVersion;
use windows::Win32::Foundation::{FARPROC, FreeLibrary, HMODULE};
use windows::Win32::System::Com::{COINIT, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::core::{PCSTR, PCWSTR};

/// COM initialized on the current thread until dropped. Not `Send`: it must be dropped on the thread that created it.
pub struct Com {
    /// Whether this guard's `CoInitializeEx` succeeded and needs its `CoUninitialize`.
    owned: bool,
    _thread: PhantomData<*const ()>,
}

impl Com {
    /// Initializes COM for this thread. A thread that already runs COM in another apartment
    /// keeps it (the guard then undoes nothing).
    pub fn multithreaded() -> Self {
        Self::init(COINIT_MULTITHREADED)
    }

    /// Initializes COM for this thread in the apartment `mode` says.
    #[expect(
        clippy::disallowed_methods,
        reason = "the guard that balances CoInitializeEx"
    )]
    fn init(mode: COINIT) -> Self {
        // SAFETY: no reserved pointer; the matching CoUninitialize runs in `drop` on this
        // thread (the guard is not `Send`).
        let result = unsafe { CoInitializeEx(None, mode) };
        // S_OK and S_FALSE (already initialized) both need a CoUninitialize; an error does not.
        if let Err(err) = result.ok() {
            tracing::debug!(%err, "tray popup: COM is already set up differently on this thread");
        }
        Self {
            owned: result.is_ok(),
            _thread: PhantomData,
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: balances this guard's successful CoInitializeEx, on the same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// A system DLL loaded from `System32` only (never from the working or app folder), freed on
/// drop.
pub struct Library(HMODULE);

// SAFETY: a module handle is a process-wide value; loading, looking up and freeing work from any
// thread.
unsafe impl Send for Library {}
// SAFETY: as above; `proc` only reads the module.
unsafe impl Sync for Library {}

impl Library {
    /// Loads `name` (a DLL file name) from the system folder.
    #[expect(
        clippy::disallowed_methods,
        reason = "the guard that owns loaded libraries"
    )]
    pub fn system(name: PCWSTR) -> Option<Self> {
        // SAFETY: `name` is a valid, NUL-terminated wide string; the flag restricts the search
        // to System32. The handle is freed in `drop`.
        let module = unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
        Some(Self(module))
    }

    /// The export with `ordinal`, if there is one. Calling it needs its real signature.
    pub fn ordinal(&self, ordinal: u16) -> FARPROC {
        // MAKEINTRESOURCEA: an ordinal is passed as a pointer value below 0x10000.
        let name = PCSTR(usize::from(ordinal) as *const u8);
        // SAFETY: the module is loaded while `self` lives; an ordinal "name" is never
        // dereferenced.
        unsafe { GetProcAddress(self.0, name) }
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: the handle came from LoadLibraryExW in `system` and is freed once.
        let _ = unsafe { FreeLibrary(self.0) };
    }
}

/// The Windows build number (e.g. 22631), read once; 0 when it cannot be read. From
/// `RtlGetVersion`, which unlike `GetVersionEx` does not depend on the app's manifest.
pub fn windows_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        // SAFETY: an owned, correctly sized struct; the call only fills it in.
        let status = unsafe { RtlGetVersion(&mut info) };
        if status.is_ok() {
            info.dwBuildNumber
        } else {
            0
        }
    })
}

/// Runs `f`, the body of a callback Windows calls (a window procedure, an enumeration
/// callback). A panic unwinding into Windows aborts the whole app, so it is caught here: logged
/// with `what`, and `fallback` is returned instead.
pub fn no_unwind<T>(what: &str, fallback: impl FnOnce() -> T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(panic) => {
            let message = panic
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("unknown panic");
            tracing::error!(what, message, "a native callback panicked");
            fallback()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;

    #[test]
    fn com_is_balanced_per_thread() {
        std::thread::spawn(|| {
            let first = Com::multithreaded();
            assert!(first.owned);
            // A second guard on the same thread (S_FALSE) is balanced too.
            let second = Com::multithreaded();
            assert!(second.owned);
            drop(second);
            drop(first);
            // Everything was undone: the thread can enter the other apartment now.
            let sta = enter_single_threaded();
            assert_eq!(sta, windows::core::HRESULT(0), "COM was left initialized");
            // SAFETY: balances the successful call above.
            unsafe { CoUninitialize() };
        })
        .join()
        .unwrap();
    }

    #[expect(clippy::disallowed_methods, reason = "checks the guard's effect")]
    fn enter_single_threaded() -> windows::core::HRESULT {
        use windows::Win32::System::Com::COINIT_APARTMENTTHREADED;
        // SAFETY: plain initialization; the caller balances it.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
    }

    #[test]
    fn libraries_come_from_system32_and_expose_ordinals() {
        let uxtheme = Library::system(w!("uxtheme.dll")).unwrap();
        // 135 is SetPreferredAppMode on Windows 10 1903 and later (CI runs newer systems).
        assert!(uxtheme.ordinal(135).is_some());
        assert!(uxtheme.ordinal(65_000).is_none());
        assert!(Library::system(w!("questkeep-no-such.dll")).is_none());
    }

    #[test]
    fn the_build_number_is_read() {
        assert!(windows_build() >= 10_240, "Windows 10 or later");
    }

    #[test]
    fn panics_become_the_fallback() {
        assert_eq!(no_unwind("test", || 0, || 7), 7);
        assert_eq!(no_unwind("test", || 0, || panic!("boom")), 0);
        let text = String::from("formatted");
        assert_eq!(no_unwind("test", || 1, || panic!("{text}")), 1);
    }
}
