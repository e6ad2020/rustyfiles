//! Process liveness, PID-reuse, same-user SID, and allowed-root executable checks
//! for external Dock widgets (`<addons_root>/dock-widgets/<id>.json`).
//!
//! WHY: widget JSON files are untrusted local state. A widget must disappear promptly
//! when its process exits or crashes, a recycled PID must never impersonate a dead widget,
//! and a local dev click-action must only launch a live same-user binary sitting strictly
//! inside an allowlisted directory.

use std::path::{Component, Path, PathBuf};

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::Security::TOKEN_QUERY;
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

/// True when `exe` sits strictly below at least one directory in `allowed_roots`.
/// Uses component-wise comparison so sibling prefixes (`C:\addons-evil\a.exe` vs `C:\addons`)
/// and parent-traversal components (`..`) are rejected.
pub fn path_within_allowed_roots(exe: &Path, allowed_roots: &[PathBuf]) -> bool {
    let Some(exe_parts) = path_components(exe) else { return false };
    allowed_roots.iter().any(|root| {
        let Some(root_parts) = path_components(root) else { return false };
        if root_parts.is_empty() || exe_parts.len() <= root_parts.len() {
            return false;
        }
        root_parts.iter().zip(exe_parts.iter()).all(|(r, e)| r.eq_ignore_ascii_case(e))
    })
}

fn path_components(path: &Path) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for c in path.components() {
        match c {
            Component::ParentDir => return None,
            Component::CurDir => continue,
            other => out.push(other.as_os_str().to_string_lossy().to_string()),
        }
    }
    Some(out)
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

/// Opens `pid` once and verifies it is still running, matches `expected_start_ms`,
/// and belongs to the signed-in user's SID (avoiding handle-reopen TOCTOU races).
/// Returns `Some(image_path)` when verified; `None` if exited, mismatched, or inaccessible.
fn inspect_live_same_user_process(pid: u32, expected_start_ms: i64, want_image: bool) -> Option<Option<PathBuf>> {
    if pid == 0 || expected_start_ms <= 0 {
        return None;
    }
    let my_sid = crate::dock::startuser::current_sid()?;
    // SAFETY: handle is always closed before returning on every path.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = (|| {
            let mut code = 0u32;
            if GetExitCodeProcess(handle, &mut code).is_err() || code != STILL_ACTIVE {
                return None;
            }
            let (mut created, mut exited, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user).ok()?;
            let actual_start_ms = filetime_to_unix_ms(created.dwLowDateTime, created.dwHighDateTime)?;
            if !start_time_matches(expected_start_ms, actual_start_ms) {
                return None;
            }
            let mut token = HANDLE::default();
            OpenProcessToken(handle, TOKEN_QUERY, &mut token).ok()?;
            let their_sid = crate::dock::startuser::sid_of_token(token);
            let _ = CloseHandle(token);
            if !their_sid.is_some_and(|s| s.eq_ignore_ascii_case(&my_sid)) {
                return None;
            }
            if !want_image {
                return Some(None);
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).ok()?;
            Some(Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]))))
        })();
        let _ = CloseHandle(handle);
        result
    }
}

/// Returns true only when `pid` is still active, started at `expected_start_ms` (±500 ms),
/// and runs under the current user's SID. Call off the UI thread.
pub fn process_alive_same_user(pid: u32, expected_start_ms: i64) -> bool {
    inspect_live_same_user_process(pid, expected_start_ms, false).is_some()
}

/// Local dev fallback for resolving a widget action's executable from its live PID.
/// Returns the canonicalized path only when the process passes [`process_alive_same_user`],
/// the image is a real file, and it resides strictly inside one of `allowed_roots`.
pub fn dev_exe_of_pid(pid: u32, expected_start_ms: i64, allowed_roots: &[PathBuf]) -> Option<PathBuf> {
    if allowed_roots.is_empty() {
        return None;
    }
    let raw_exe = inspect_live_same_user_process(pid, expected_start_ms, true)??;
    let canon_exe = std::fs::canonicalize(&raw_exe).ok()?;
    if !canon_exe.is_file() {
        return None;
    }
    let canon_roots: Vec<PathBuf> = allowed_roots.iter().filter_map(|r| std::fs::canonicalize(r).ok()).collect();
    path_within_allowed_roots(&canon_exe, &canon_roots).then_some(canon_exe)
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
    fn validates_executable_strictly_inside_allowed_roots() {
        let roots = vec![PathBuf::from(r"C:\Users\me\AppData\Local\rustyfiles-addons")];
        assert!(path_within_allowed_roots(Path::new(r"C:\Users\me\AppData\Local\rustyfiles-addons\prayer\0.1.0\prayer.exe"), &roots));
        assert!(path_within_allowed_roots(Path::new(r"c:\users\me\appdata\local\rustyfiles-addons\prayer.exe"), &roots));

        // Reject root itself, sibling prefix spoofing, and parent traversal.
        assert!(!path_within_allowed_roots(Path::new(r"C:\Users\me\AppData\Local\rustyfiles-addons"), &roots));
        assert!(!path_within_allowed_roots(Path::new(r"C:\Users\me\AppData\Local\rustyfiles-addons-evil\prayer.exe"), &roots));
        assert!(!path_within_allowed_roots(Path::new(r"C:\Users\me\AppData\Local\rustyfiles-addons\..\evil.exe"), &roots));
        assert!(!path_within_allowed_roots(Path::new(r"C:\Windows\System32\cmd.exe"), &roots));
    }
}
