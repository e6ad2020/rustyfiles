//! Process liveness, PID-reuse, same-user SID, and installed-executable identity checks
//! for external Dock widgets (`<addons_root>/dock-widgets/<id>.json`).
//!
//! WHY: widget JSON files are untrusted local state. A widget must disappear promptly
//! when its process exits or crashes, a recycled PID must never impersonate a dead widget,
//! and another local process must never spoof an installed add-on's widget or button label.

use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::Security::TOKEN_QUERY;
use windows::Win32::Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, GetFileInformationByHandle};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::PWSTR;

/// Exit code reported by `GetExitCodeProcess` while a process is still running.
const STILL_ACTIVE: u32 = 259;
/// 100-nanosecond ticks between the Windows FILETIME epoch (1601-01-01) and Unix epoch (1970-01-01).
const WINDOWS_TO_UNIX_EPOCH_100NS: u64 = 116_444_736_000_000_000;
/// Allowed rounding/jitter tolerance when comparing recorded vs. OS process creation times.
pub const START_TIME_TOLERANCE_MS: i64 = 500;

/// Converts a Windows `FILETIME` pair into Unix milliseconds.
/// Returns `None` for timestamps earlier than the Unix epoch or overflowing `i64`.
pub fn filetime_to_unix_ms(low: u32, high: u32) -> Option<i64> {
    let ticks_100ns = (u64::from(high) << 32) | u64::from(low);
    let since_unix_100ns = ticks_100ns.checked_sub(WINDOWS_TO_UNIX_EPOCH_100NS)?;
    i64::try_from(since_unix_100ns / 10_000).ok()
}

/// Checks whether an OS process start time matches the widget payload's recorded start time.
pub fn start_time_matches(expected_ms: i64, actual_ms: i64) -> bool {
    expected_ms > 0 && actual_ms > 0 && expected_ms.abs_diff(actual_ms) <= START_TIME_TOLERANCE_MS as u64
}

/// Case-insensitive comparison for canonicalized Windows paths.
pub(crate) fn same_canonical_path(a: &Path, b: &Path) -> bool {
    if a.as_os_str().is_empty() || b.as_os_str().is_empty() {
        return false;
    }
    a.as_os_str().to_string_lossy().to_lowercase() == b.as_os_str().to_string_lossy().to_lowercase()
}

/// Returns `(volume_serial, file_index_high, file_index_low)` for a regular file,
/// following symlinks/junctions so aliases resolve to the underlying target.
fn file_identity(path: &Path) -> Option<(u32, u32, u32)> {
    // Metadata-only open (`access_mode(0)`) with full sharing works on running executables.
    let f = std::fs::OpenOptions::new().access_mode(0).share_mode(7).open(path).ok()?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: `f` owns a valid open file handle for the duration of the call.
    unsafe { GetFileInformationByHandle(HANDLE(f.as_raw_handle()), &mut info) }.ok()?;
    if (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0) != 0 {
        return None;
    }
    Some((info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow))
}

/// Checks that `actual_exe` and `expected_exe` resolve to the exact same file on disk
/// (matching both canonicalized path and volume/file index so symlinks, junctions,
/// 8.3 short paths, and `..` segments cannot spoof it).
fn same_file_on_disk(actual_exe: &Path, expected_exe: &Path) -> bool {
    let Ok(canon_actual) = std::fs::canonicalize(actual_exe) else { return false };
    let Ok(canon_expected) = std::fs::canonicalize(expected_exe) else { return false };
    if !canon_actual.is_file() || !canon_expected.is_file() {
        return false;
    }
    if !same_canonical_path(&canon_actual, &canon_expected) {
        return false;
    }
    matches!((file_identity(&canon_actual), file_identity(&canon_expected)), (Some(a), Some(b)) if a == b)
}

/// Start time (Unix ms) of the current process, for self-checks and tests.
pub fn current_process_start_ms() -> Option<i64> {
    let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    // SAFETY: GetCurrentProcess returns a pseudo-handle that must not be closed.
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user).ok()?;
    }
    filetime_to_unix_ms(created.dwLowDateTime, created.dwHighDateTime)
}

/// Returns true only when `pid` is still active, started at `expected_start_ms` (±500 ms),
/// runs under the current user's SID, and its process image refers to the exact same file
/// on disk as `expected_exe`. All process checks run against the same opened handle to
/// avoid handle-reopen TOCTOU races. Call off the UI thread.
pub fn process_matches_exe(pid: u32, expected_start_ms: i64, expected_exe: &Path) -> bool {
    if pid == 0 || expected_start_ms <= 0 || expected_exe.as_os_str().is_empty() {
        return false;
    }
    let Some(my_sid) = crate::dock::startuser::current_sid() else { return false };
    // SAFETY: handle is always closed before returning on every path.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let matched = (|| {
            let mut code = 0u32;
            if GetExitCodeProcess(handle, &mut code).is_err() || code != STILL_ACTIVE {
                return false;
            }
            let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user).is_err() {
                return false;
            }
            let Some(actual_start_ms) = filetime_to_unix_ms(created.dwLowDateTime, created.dwHighDateTime) else {
                return false;
            };
            if !start_time_matches(expected_start_ms, actual_start_ms) {
                return false;
            }
            let mut token = HANDLE::default();
            if OpenProcessToken(handle, TOKEN_QUERY, &mut token).is_err() {
                return false;
            }
            let their_sid = crate::dock::startuser::sid_of_token(token);
            let _ = CloseHandle(token);
            if !their_sid.is_some_and(|s| s.eq_ignore_ascii_case(&my_sid)) {
                return false;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_err() {
                return false;
            }
            let actual_exe = PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]));
            same_file_on_disk(&actual_exe, expected_exe)
        })();
        let _ = CloseHandle(handle);
        matched
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_filetime_to_unix_ms() {
        let epoch_low = WINDOWS_TO_UNIX_EPOCH_100NS as u32;
        let epoch_high = (WINDOWS_TO_UNIX_EPOCH_100NS >> 32) as u32;
        assert_eq!(filetime_to_unix_ms(epoch_low, epoch_high), Some(0));

        // 2026-12-24T00:00:00Z = 1_798_070_400_000 ms (exact round-trip check).
        let target_ms: u64 = 1_798_070_400_000;
        let ticks = WINDOWS_TO_UNIX_EPOCH_100NS + target_ms * 10_000;
        assert_eq!(filetime_to_unix_ms(ticks as u32, (ticks >> 32) as u32), Some(target_ms as i64));

        // Pre-1970 FILETIME returns None instead of underflowing.
        assert_eq!(filetime_to_unix_ms(0, 0), None);
        assert_eq!(filetime_to_unix_ms(epoch_low.wrapping_sub(1), epoch_high), None);
    }

    #[test]
    fn matches_start_time_within_tolerance_only() {
        assert!(start_time_matches(1_000_000, 1_000_000));
        assert!(start_time_matches(1_000_000, 1_000_500));
        assert!(start_time_matches(1_000_000, 999_500));
        assert!(!start_time_matches(1_000_000, 1_000_501));
        assert!(!start_time_matches(1_000_000, 999_499));
        assert!(!start_time_matches(0, 0));
    }

    #[test]
    fn compares_canonical_paths_case_insensitively() {
        let a = Path::new(r"\\?\C:\Users\Me\AppData\Local\rustyfiles-addons\prayer\0.1.0\prayer.exe");
        let b = Path::new(r"\\?\c:\users\me\appdata\local\rustyfiles-addons\prayer\0.1.0\PRAYER.EXE");
        let c = Path::new(r"\\?\C:\Users\Me\AppData\Local\rustyfiles-addons\other\0.1.0\prayer.exe");
        assert!(same_canonical_path(a, b));
        assert!(!same_canonical_path(a, c));
        assert!(!same_canonical_path(Path::new(""), Path::new("")));
    }

    #[test]
    fn verifies_current_process_against_own_exe_and_rejects_mismatch() {
        let pid = std::process::id();
        let start = current_process_start_ms().expect("current process start time");
        let self_exe = std::env::current_exe().expect("current exe");
        assert!(process_matches_exe(pid, start, &self_exe));

        let other_file = std::env::temp_dir().join(format!("rf-widget-proc-other-{pid}.tmp"));
        std::fs::write(&other_file, b"not-the-exe").unwrap();
        assert!(!process_matches_exe(pid, start, &other_file));
        let _ = std::fs::remove_file(&other_file);

        assert!(!process_matches_exe(pid, start + 5_000, &self_exe));
        assert!(!process_matches_exe(0, start, &self_exe));
    }
}
