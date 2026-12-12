//! Closing other programs: asking their windows to close, and ending them by force (closing a
//! store's launcher after playing, stopping scripts that ran too long).
//!
//! One of the few modules with `unsafe` code (see docs/DECISIONS.md): plain Win32 calls.

#![cfg_attr(windows, allow(unsafe_code))]

/// Asks the top-level windows of these processes to close (`WM_CLOSE`); on Linux sends SIGTERM.
pub fn close_windows(pids: &[u32]) {
    if pids.is_empty() {
        return;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
        };

        unsafe extern "system" fn each(window: HWND, data: LPARAM) -> i32 {
            // SAFETY: `data` is the address of the slice passed to `EnumWindows` below, which
            // outlives the enumeration.
            let pids = unsafe { &*(data as *const Vec<u32>) };
            let mut pid = 0u32;
            // SAFETY: a valid window handle from the enumeration and a local out parameter.
            unsafe { GetWindowThreadProcessId(window, &mut pid) };
            if pids.contains(&pid) {
                // SAFETY: posting a message to a window handle is always allowed.
                unsafe { PostMessageW(window, WM_CLOSE, 0 as WPARAM, 0) };
            }
            1
        }

        let pids = pids.to_vec();
        // SAFETY: the callback only reads `pids`, which lives until `EnumWindows` returns.
        unsafe { EnumWindows(Some(each), &pids as *const Vec<u32> as LPARAM) };
    }
    #[cfg(not(windows))]
    signal(pids, "-TERM");
}

/// Ends these processes right away. Each comes with the executable file name it had when it was
/// seen: on Windows it is opened once, its name checked and it is ended through that handle, so
/// a process that got a reused id is left alone (review finding L8).
pub fn terminate(processes: &[(u32, String)]) {
    #[cfg(windows)]
    for (pid, expected) in processes {
        match super::ProcessRef::open_to_end(*pid) {
            Some((name, process)) if name.eq_ignore_ascii_case(expected) => {
                if !process.terminate() {
                    tracing::debug!(pid, name, "could not end a process");
                }
            }
            Some((name, _)) => {
                tracing::info!(
                    pid,
                    name,
                    expected,
                    "not ending a process: its id was reused"
                );
            }
            None => tracing::debug!(pid, "could not open a process to end it"),
        }
    }
    #[cfg(not(windows))]
    signal(
        &processes.iter().map(|(pid, _)| *pid).collect::<Vec<_>>(),
        "-KILL",
    );
}

#[cfg(not(windows))]
fn signal(pids: &[u32], which: &str) {
    if pids.is_empty() {
        return;
    }
    let result = std::process::Command::new("kill")
        .arg(which)
        .args(pids.iter().map(u32::to_string))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if let Err(err) = result {
        tracing::debug!(%err, "could not signal processes");
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn ends_only_the_process_it_was_told_about() {
        let mut child = std::process::Command::new("ping.exe")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        // Another name under that id (as if the id was reused): left running.
        terminate(&[(pid, "steam.exe".into())]);
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(child.try_wait().unwrap().is_none(), "still running");
        terminate(&[(pid, "PING.EXE".into())]);
        let status = child.wait().unwrap();
        assert_eq!(status.code(), Some(1));
    }
}
