//! Watches `<addons_root>/dock-widgets/*.json` for declarative external Dock widgets.
//!
//! WHY: add-ons stay out-of-process (`docs/addons.md`) and write one small atomic JSON file
//! per widget beside `look.json`. When `Settings::dock_external_widgets` is off (the default),
//! nothing starts here: no folder is created, no watcher thread runs, and no timer ticks.
//! While on, `rf_win::watch::watch_dir_changes` coalesces Windows `ReadDirectoryChangesW`
//! bursts (`Create`, `Modify`, `Rename`, `Remove`) and this module ignores `*.tmp` and any
//! non-`.json` churn before waking GPUI or scanning disk.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::StreamExt;
use gpui::*;
use rf_core::dock_widget::{self, MAX_PAYLOAD_BYTES, ValidatedWidget};

/// Subdirectory beside `look.json` (`<addons_root>/dock-widgets`).
pub(crate) const WIDGETS_SUBDIR: &str = "dock-widgets";
const WATCH_DEBOUNCE: Duration = Duration::from_millis(250);
const SWEEP_EVERY: Duration = Duration::from_secs(5);
const READ_RETRY_DELAY: Duration = Duration::from_millis(15);

/// Active external widgets validated from disk and confirmed alive.
/// Observers (`RightIsland`) are notified only when `widgets` actually changes.
pub(super) struct DockWidgets {
    pub widgets: Vec<ValidatedWidget>,
    _feed: Task<()>,
    _sweep: Task<()>,
}

impl Global for DockWidgets {}

/// Current Unix timestamp in whole seconds (0 if the system clock is before 1970).
pub(super) fn now_unix_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Current Unix timestamp in milliseconds (0 if the system clock is before 1970).
pub(super) fn now_unix_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Where external widget files live: `<addons_root>/dock-widgets`.
pub(super) fn widgets_dir() -> Option<PathBuf> {
    crate::addons::root().map(|r| r.join(WIDGETS_SUBDIR))
}

/// Snapshot of the currently active validated widgets (empty when the feature is off).
pub(super) fn list(cx: &App) -> Vec<ValidatedWidget> {
    cx.try_global::<DockWidgets>().map(|s| s.widgets.clone()).unwrap_or_default()
}

/// Extracts the validated widget ID stem when `name` is strictly `<id>.json`.
/// Explicitly rejects `*.tmp` and any non-`.json` filename.
pub(crate) fn widget_id_from_name(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    if bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".tmp") {
        return None;
    }
    if bytes.len() <= 5 || !bytes[bytes.len() - 5..].eq_ignore_ascii_case(b".json") {
        return None;
    }
    // Safe: the last 5 bytes were just matched as ASCII `.json`, so `len - 5` is a char boundary.
    let stem = &name[..name.len() - 5];
    dock_widget::valid_id(stem).then_some(stem)
}

/// True only for direct `<id>.json` widget files (never `*.tmp` or other extensions).
pub(crate) fn is_widget_json_name(name: &str) -> bool {
    widget_id_from_name(name).is_some()
}

/// Whether a debounced `rf_win::watch::Changes` burst touches at least one widget JSON file
/// or requested a full rescan. Pure bursts of `*.tmp` or unrelated files are skipped without
/// touching disk or waking GPUI.
pub(crate) fn should_process_changes(changes: &rf_win::watch::Changes) -> bool {
    changes.rescan || changes.names.iter().any(|n| is_widget_json_name(n))
}

/// Reads at most `limit` bytes, retrying briefly on transient Windows sharing/lock violations
/// that can occur right as an add-on atomically renames `*.tmp` over `*.json`.
fn read_bounded_retry(path: &Path, limit: usize) -> Option<Vec<u8>> {
    for attempt in 0..3 {
        match std::fs::File::open(path) {
            Ok(file) => {
                let mut buf = Vec::with_capacity(limit.min(4096));
                match file.take(limit as u64).read_to_end(&mut buf) {
                    Ok(_) => return Some(buf),
                    Err(e) if attempt < 2 && is_transient_share_error(&e) => {
                        std::thread::sleep(READ_RETRY_DELAY);
                    }
                    Err(_) => return None,
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) if attempt < 2 && is_transient_share_error(&e) => {
                std::thread::sleep(READ_RETRY_DELAY);
            }
            Err(_) => return None,
        }
    }
    None
}

fn is_transient_share_error(e: &std::io::Error) -> bool {
    matches!(e.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock)
        || matches!(e.raw_os_error(), Some(32 | 33))
}

/// Scans `dir` for regular non-symlink `<id>.json` widget files, requires `<id>` to resolve to an
/// installed add-on via `resolve_exe`, validates each against schema v1 and TTL, verifies the
/// owning process matches that exact executable via `verify_proc`, sorts deterministically,
/// and caps at `dock_widget::MAX_WIDGETS`. Never call on the UI thread.
pub(crate) fn scan_widgets_dir(
    dir: &Path,
    now_unix: i64,
    resolve_exe: impl Fn(&str) -> Option<PathBuf>,
    verify_proc: impl Fn(u32, i64, &Path) -> bool,
) -> Vec<ValidatedWidget> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        // DirEntry::file_type never follows symlinks: skip directories and reparse/symlink entries.
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else { continue };
        let Some(stem) = widget_id_from_name(name_str) else { continue };
        let Some(expected_exe) = resolve_exe(stem) else {
            log::debug!("dock: skipping widget {name_str}: add-on {stem} is not installed");
            continue;
        };
        let path = entry.path();
        let Some(bytes) = read_bounded_retry(&path, MAX_PAYLOAD_BYTES + 1) else { continue };
        let widget = match dock_widget::validate_widget(stem, &bytes, now_unix) {
            Ok(w) => w,
            Err(e) => {
                log::debug!("dock: skipping widget {name_str}: {e}");
                continue;
            }
        };
        if !verify_proc(widget.pid, widget.pid_start_unix_ms, &expected_exe) {
            log::debug!("dock: widget {stem} pid {} does not match installed add-on {}", widget.pid, expected_exe.display());
            continue;
        }
        out.push(widget);
    }
    dock_widget::sort_and_cap_widgets(&mut out);
    out
}

pub(super) fn start(cx: &mut App) {
    if cx.has_global::<DockWidgets>() {
        return;
    }
    let Some(dir) = widgets_dir() else { return };
    let (tx, mut pokes) = futures::channel::mpsc::unbounded::<()>();

    // Periodic TTL/PID sweeper: wakes every 5s but stays completely idle when no widgets exist.
    let sweep_tx = tx.clone();
    let sweep = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(SWEEP_EVERY).await;
            let has_any = cx.update(|cx| cx.try_global::<DockWidgets>().is_some_and(|s| !s.widgets.is_empty()));
            if has_any && sweep_tx.unbounded_send(()).is_err() {
                return;
            }
        }
    });

    let feed = cx.spawn(async move |cx| {
        let mut _watch: Option<rf_win::watch::DirWatch> = None;
        let watch_dir = dir.clone();
        let poke = tx.clone();
        let watch_res = cx
            .background_executor()
            .spawn(async move {
                if let Err(e) = std::fs::create_dir_all(&watch_dir) {
                    log::warn!("dock: could not create dock-widgets dir {}: {e}", watch_dir.display());
                    return None;
                }
                match rf_win::watch::watch_dir_changes(&watch_dir, WATCH_DEBOUNCE, move |changes| {
                    if should_process_changes(&changes) {
                        let _ = poke.unbounded_send(());
                    }
                }) {
                    Ok(w) => Some(w),
                    Err(e) => {
                        log::warn!("dock: dock-widgets folder not watched: {e}");
                        None
                    }
                }
            })
            .await;
        _watch = watch_res;

        loop {
            let scan_dir = dir.clone();
            let widgets = cx
                .background_executor()
                .spawn(async move {
                    scan_widgets_dir(
                        &scan_dir,
                        now_unix_secs(),
                        crate::addons::program,
                        rf_win::dock::widget_proc::process_matches_exe,
                    )
                })
                .await;
            cx.update(|cx| {
                if cx.try_global::<DockWidgets>().is_some_and(|s| s.widgets != widgets) {
                    cx.update_global::<DockWidgets, _>(|s, _| s.widgets = widgets);
                }
            });
            if pokes.next().await.is_none() {
                return;
            }
            while pokes.try_recv().is_ok() {}
        }
    });

    cx.set_global(DockWidgets { widgets: Vec::new(), _feed: feed, _sweep: sweep });
}

pub(super) fn stop(cx: &mut App) {
    if cx.has_global::<DockWidgets>() {
        drop(cx.remove_global::<DockWidgets>());
    }
}

/// Starts or stops the watcher to match `Settings::dock_external_widgets`.
/// Returns true if the setting turned off while widgets were active (so `RightIsland` shrinks).
pub(super) fn on_settings(cx: &mut App) -> bool {
    let want = cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_external_widgets);
    if want {
        start(cx);
        false
    } else {
        let had_widgets = cx.try_global::<DockWidgets>().is_some_and(|s| !s.widgets.is_empty());
        stop(cx);
        had_widgets
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    // Explicit imports: `use super::*` brings in `gpui::test`, which shadows the built-in `#[test]` attribute.
    use super::{MAX_PAYLOAD_BYTES, is_widget_json_name, scan_widgets_dir, should_process_changes};
    use rf_win::watch::Changes;

    #[test]
    fn accepts_only_valid_widget_json_names_and_ignores_tmp() {
        assert!(is_widget_json_name("rustyfiles-prayer.json"));
        assert!(is_widget_json_name("prayer_2.JSON"));
        assert!(!is_widget_json_name("rustyfiles-prayer.json.tmp"));
        assert!(!is_widget_json_name("rustyfiles-prayer.TMP"));
        assert!(!is_widget_json_name("notes.txt"));
        assert!(!is_widget_json_name(".json"));
        assert!(!is_widget_json_name("UPPER.json"));
        assert!(!is_widget_json_name("../evil.json"));
        assert!(!is_widget_json_name("a b.json"));
        assert!(!is_widget_json_name("صلاة.json"));
        assert!(!is_widget_json_name("şarkı.tmp"));
    }

    #[test]
    fn change_filter_skips_tmp_bursts_and_accepts_json_or_rescan() {
        let tmp_only = Changes { names: vec!["prayer.json.tmp".into(), "readme.txt".into()], rescan: false };
        assert!(!should_process_changes(&tmp_only));

        let atomic_rename = Changes { names: vec!["prayer.json.tmp".into(), "prayer.json".into()], rescan: false };
        assert!(should_process_changes(&atomic_rename));

        let remove_json = Changes { names: vec!["prayer.json".into()], rescan: false };
        assert!(should_process_changes(&remove_json));

        let rescan = Changes { names: vec![], rescan: true };
        assert!(should_process_changes(&rescan));
    }

    #[test]
    fn scans_valid_widgets_and_filters_tmp_expired_dead_oversized_and_excess() {
        let now = 1_766_618_400_i64;
        let dir = std::env::temp_dir().join(format!("rf-widgets-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let write_w = |id: &str, pid: u32, updated: i64, order: i32| {
            let body = serde_json::json!({
                "version": 1,
                "id": id,
                "pid": pid,
                "pid_start_unix_ms": 1_000,
                "updated_at_unix": updated,
                "ttl_secs": 120,
                "title": id,
                "order": order,
                "pill": { "primary_text": id }
            })
            .to_string();
            std::fs::write(dir.join(format!("{id}.json")), body).unwrap();
        };

        write_w("w-uninstalled", 10, now, 0);
        write_w("w-spoofed", 10, now, 0);
        write_w("w-dead", 99, now, 1);
        write_w("w-expired", 10, now - 300, 1);
        write_w("w-3", 10, now, 3);
        write_w("w-1", 10, now, 1);
        write_w("w-4", 10, now, 4);
        write_w("w-2", 10, now, 2);
        write_w("w-5", 10, now, 5);
        std::fs::write(dir.join("ignored.json.tmp"), b"{}").unwrap();
        std::fs::write(dir.join("oversized.json"), vec![b' '; MAX_PAYLOAD_BYTES + 1]).unwrap();

        let found = scan_widgets_dir(
            &dir,
            now,
            |id| (id != "w-uninstalled").then(|| PathBuf::from(format!("/addons/{id}/0.1.0/{id}.exe"))),
            |pid, _, exe| {
                assert!(exe.starts_with("/addons/") && exe.extension().is_some_and(|e| e == "exe"));
                pid == 10 && exe != PathBuf::from("/addons/w-spoofed/0.1.0/w-spoofed.exe")
            },
        );
        let ids: Vec<&str> = found.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["w-1", "w-2", "w-3", "w-4"]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
