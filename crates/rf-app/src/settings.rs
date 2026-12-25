//! Persistent user settings: the values live in the rf-settings crate; here is what a change does in the program.

use std::sync::atomic::Ordering;

use gpui::*;

pub use rf_settings::*;
#[cfg(target_os = "linux")]
use crate::gpui_platform_windows;

/// What only the program can do with the settings: start them, and carry a change into the program's parts.
pub(crate) trait SettingsExt {
    /// The settings file read and brought up to date, and its side effects applied (the program's start).
    fn load() -> Self;
    fn apply_side_effects(&self);
    fn apply_text_size(&self);
}

impl SettingsExt for Settings {
    fn load() -> Self {
        let s = Settings::load_raw();
        s.apply_side_effects();
        s
    }

    fn apply_side_effects(&self) {
        rf_core::history::HOME_AS_THIS_PC.store(self.home_as_this_pc, Ordering::Relaxed);
        rf_win::dock::layout::set_radius(self.dock_corner_radius as f32);
        rf_win::dock::layout::set_edge_gap(self.dock_edge_gap as f32);
        rf_win::dock::preview::set_size(self.dock_preview_size.max(1) as f32 / 100.0);
        rf_win::dock::fullscreen::set_ignored_apps(&self.dock_fullscreen_ignored_apps);
        sync_name_index(self.name_index, &self.index_excluded, self.index_hard_drives, &self.index_drives, &self.index_clouds);
        crate::i18n::set(self.language);
        crate::i18n::set_layout(self.layout_direction, self.language);
        crate::aliases::set(self.folder_aliases.clone());
        crate::quick_search::set_file_search_options(self.show_hidden, self.quick_search_file_limit());
        rf_win::openrules::set(self.open_rules.clone());
        rf_win::openrules::set_open_alone(self.open_packaged_alone);
        rf_win::shell::set_terminal(&self.terminal_path, &self.terminal_profile, argument_list(&self.terminal_arguments));
        rf_win::git_program::set(&self.git_path);
        rf_win::drives::set_hidden(rf_win::drives::mask_of_letters(&self.hidden_drives));
        // (a text that is no colour is no colour: Windows' accent)
        rf_win::accent::set_override(rf_win::accent::parse_hex(&self.accent_color));
        // (before the tray icon is added at the start, so it is added with the chosen app icon and not swapped a moment later: issue 1721)
        rf_win::tray::set_icon_file(self.app_icon.as_deref());
        crate::background::sync_tray(self.run_in_background, self.hide_tray_icon);
        crate::background::sync_explorer_catch(self.catch_explorer_windows);
        crate::cursor_blur::sync(self);
        crate::themes::set(&self.theme_folder);
        rf_win::thumb_disk::configure(
            local_data_dir().map(|d| d.join("thumbcache")),
            self.thumb_disk_cache,
            rf_core::thumbcache::disk_limit_mb(self.thumb_disk_mb) as u64,
        );
        crate::quick_search::sync(self);
        crate::usb_hotkey::sync(self);
        // (the system's own short date and time for the "System" style and older dates, issue 59; set once)
        rf_core::format::set_system_format(rf_win::datefmt::short_date_time);
        rf_core::format::set_system_date(rf_win::datefmt::short_date);
        rf_core::format::set_date_style(match self.date_format {
            DatePref::Application => rf_core::format::DateStyle::Relative,
            DatePref::System => rf_core::format::DateStyle::Local,
            DatePref::Universal => rf_core::format::DateStyle::Universal,
        });
        rf_core::format::set_decimal_sizes(self.decimal_sizes);
        rf_core::format::set_binary_prefixes(self.binary_prefixes);
        SOLID.store(self.backdrop == BackdropPref::Solid, Ordering::Relaxed);
        BACKDROP_KIND.store(match self.backdrop { BackdropPref::Mica => 0, BackdropPref::MicaAlt => 1, BackdropPref::Acrylic => 2, BackdropPref::Solid => 3, BackdropPref::Glass => 4 }, Ordering::Relaxed);
        HOME_RECENT_OWN_MENU.store(self.menu.home_recent_own_menu, Ordering::Relaxed);
        WINDOWS_PLACEHOLDER_ICONS.store(self.windows_placeholder_icons.as_u8(), Ordering::Relaxed);
        SOLID_CLEARTYPE.store(self.solid_cleartype, Ordering::Relaxed);
        EXPLORER_METRICS.store(self.windows_file_explorer_theme && self.explorer_metrics, Ordering::Relaxed);
        COMPACT_MENUS.store(self.windows_file_explorer_theme && self.compact_menus, Ordering::Relaxed);
        self.apply_text_size();
        COMMAND_BAR_HEIGHT.store(self.command_bar_height, Ordering::Relaxed);
        DOCK_ON_RIGHT.store(self.dock_position == DockPosition::Right, Ordering::Relaxed);
        MAIN_ONLY.store(main_window_only(self.backdrop), Ordering::Relaxed);
        // (the Dock's performance mode: no motion in the Dock's process, whatever the app's own setting)
        let dock_still = self.dock_performance && crate::background::DOCK_PROCESS.load(Ordering::Relaxed);
        ANIM.store(if dock_still { AnimPref::Off as u8 } else { self.animations as u8 }, Ordering::Relaxed);
        FOLDER_ANIM.store(self.folder_animations.to_u8(), Ordering::Relaxed);
        SCROLLBAR_ALWAYS.store(self.scrollbar_always, Ordering::Relaxed);
        DOCK_HYPERTASK.store(self.dock_hypertask, Ordering::Relaxed);
        // HyperGlass: the engine redraws every glass window once when the look changes, and does nothing for the same look again
        HG_SURFACE.store(self.hg_surface.min(100), Ordering::Relaxed);
        rf_win::glass::set_look(self.hyperglass_look());
        rf_win::glass::set_flat_maximized(self.hg_flat_maximized);
        if crate::background::DOCK_PROCESS.load(Ordering::Relaxed) {
            rf_win::glass::set_tint_opacity_override(self.dock_opacity.map(|v| f32::from(v.min(100)) / 100.0));
        }
        rf_win::glass::set_freeze_when_behind(self.hg_freeze_behind);
        gpui_platform_windows::SMOOTH_SCROLL.store(self.smooth_scroll, Ordering::Relaxed);
        WINDOWS_FILE_EXPLORER_THEME.store(self.windows_file_explorer_theme, Ordering::Relaxed);
        SHORTCUT_ARROWS_HIDDEN.store(self.hide_shortcut_arrows, Ordering::Relaxed);
        COMPACT_WINDOW.store(self.compact_window, Ordering::Relaxed);
        COMPACT_ITEMS.store(self.compact_items, Ordering::Relaxed);
        TILE_NAME_LINES.store(self.tile_name_lines.clamp(2, 4), Ordering::Relaxed);
        TILE_SIZE_LINE.store(self.tile_size_line, Ordering::Relaxed);
        crate::archive_view::set_remember_passwords(self.archive_remember_passwords);
        crate::places::RECENT_ARRIVALS.store(self.recent_arrivals, Ordering::Relaxed);
        rf_win::dnd::set_plain_drag(match self.plain_drag {
            PlainDrag::Auto => 0,
            PlainDrag::Move => 1,
            PlainDrag::Copy => 2,
        });
        rf_win::embedded_thumb::set_enabled(self.own_thumbnails);
        let wanted_dark = match self.theme {
            ThemePref::System => None,
            ThemePref::Light => Some(false),
            ThemePref::Dark | ThemePref::Black => Some(true),
        };
        // (Windows' own menus shown by this process: the classic context menu, issue 211)
        rf_win::menu_theme::set_wanted(wanted_dark);
        // every GPUI window's frame and material from its first frame: a light app on a dark Windows opened its menus black and kept
        // them dark-tinted
        gpui_platform_windows::set_frame_dark(wanted_dark);
        THEME.store(
            match self.theme {
                ThemePref::System => 0,
                ThemePref::Light => 1,
                ThemePref::Dark => 2,
                ThemePref::Black => 3,
            },
            Ordering::Relaxed,
        );
        set_effective_dark(compute_effective_dark());
        ICON_THEME.store(match self.icon_theme {
            IconThemePref::Freedesktop => 2,
            IconThemePref::Windows | IconThemePref::Legacy => 0,
        }, Ordering::Relaxed);
        *ICON_PACK.get_or_init(|| parking_lot::RwLock::new(String::new())).write() = self.icon_theme_pack.clone();
        // the card's busy-then-CPU move of Auto is the window layer's policy, and it is off until asked; a chosen Gpu or Cpu is applied now
        // (the interface moves within half a second), an explicit RUSTYFILES_RENDERER wins (debugging)
        gpui_platform_windows::hybrid::set_auto_policy(true);
        if std::env::var_os("RUSTYFILES_RENDERER").is_none() {
            gpui_platform_windows::hybrid::set_mode(renderer_mode(self.renderer, crate::background::DOCK_PROCESS.load(Ordering::Relaxed)));
        }
        // HyperGlass is the graphics card's: with the CPU renderer chosen the Glass backdrop shows as Acrylic (`rf_settings::glass_gpu`)
        let cpu = match env_renderer_pref() {
            Some(p) => p == RendererPref::Cpu,
            None => self.renderer == RendererPref::Cpu,
        };
        set_glass_cpu_renderer(cpu);
    }

    fn apply_text_size(&self) {
        TEXT_PERCENT.store(crate::themes::text_percent().unwrap_or(self.text_percent), Ordering::Relaxed);
    }
}

/// The renderer mode a process runs in. The dock (a process of its own, three small windows) is kept on the graphics card when the
/// setting is Auto: under Auto a card that another program keeps busy (a video render) makes the renderer build a software device and
/// move the islands to it, which costs seconds of CPU for windows that are a few hundred pixels wide. A user who chose the software
/// renderer on purpose keeps it.
pub(crate) fn renderer_mode(pref: RendererPref, dock: bool) -> gpui_platform_windows::hybrid::RendererMode {
    use gpui_platform_windows::hybrid::RendererMode;
    match pref {
        RendererPref::Auto if dock => RendererMode::Gpu,
        RendererPref::Auto => RendererMode::Auto,
        RendererPref::Gpu => RendererMode::Gpu,
        RendererPref::Cpu => RendererMode::Cpu,
    }
}

/// What `RUSTYFILES_RENDERER` (`auto`, `gpu`, `cpu`: a try or a debugging run) says, if it is set to one of them.
fn env_renderer_pref() -> Option<RendererPref> {
    match std::env::var("RUSTYFILES_RENDERER").ok()?.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(RendererPref::Auto),
        "gpu" => Some(RendererPref::Gpu),
        "cpu" => Some(RendererPref::Cpu),
        _ => None,
    }
}

/// What the settings file text says about the renderer (`renderer = "cpu"`), Auto where it says nothing or something else.
fn text_renderer_pref(text: &str) -> RendererPref {
    match toml::from_str::<toml::Table>(text).ok().and_then(|t| t.get("renderer").and_then(|v| v.as_str()).map(str::to_owned)).as_deref() {
        Some("gpu") => RendererPref::Gpu,
        Some("cpu") => RendererPref::Cpu,
        _ => RendererPref::Auto,
    }
}

/// The mode to start in: `RUSTYFILES_RENDERER`, else the setting. Asked before the platform starts (the first window's device is
/// made by it), so it reads the file itself, and only for that one key.
pub fn start_renderer_mode(dock: bool) -> gpui_platform_windows::hybrid::RendererMode {
    let pref = env_renderer_pref().unwrap_or_else(|| path().and_then(|p| std::fs::read_to_string(p).ok()).map_or(RendererPref::Auto, |t| text_renderer_pref(&t)));
    renderer_mode(pref, dock)
}

/// Windows switched between light and dark. With the system's theme the tooltips, menus and inputs must
/// follow as our palette does: their colours were set once, by [`apply_window_theme`] at start, and a hover tooltip kept the
/// old background under the new text (issue 954).
pub fn follow_system_appearance(cx: &mut App) {
    if matches!(cx.global::<Settings>().theme, ThemePref::System) {
        apply_window_theme(cx);
    }
}

/// GPUI animations also run in windows that never open a tab, including DirectLook.
#[cfg(windows)]
pub(crate) fn follow_system_motion(cx: &mut App) {
    cx.set_reduce_motion(!rf_win::sysparams::client_area_animation());
}

#[cfg(target_os = "linux")]
pub(crate) fn follow_system_motion(cx: &mut App) {
    use ashpd::desktop::settings::{ReducedMotion, Settings as Portal};
    use futures::StreamExt as _;

    // The desktop may have no portal. Never hold the first window up for its reply.
    cx.spawn(async move |cx| {
        let Ok(portal) = Portal::new().await else { return };
        let changes = portal.receive_reduced_motion_changed().await;
        let mut last = false;
        let mut apply = |value| {
            let _ = cx.try_update(|cx| {
                // Leave an explicit change by the application in place.
                if cx.reduce_motion() == last {
                    last = value == ReducedMotion::ReducedMotion;
                    cx.set_reduce_motion(last);
                }
            });
        };
        if let Ok(value) = portal.reduced_motion().await {
            apply(value);
        }
        if let Ok(mut changes) = changes {
            while let Some(value) = changes.next().await {
                apply(value);
            }
        }
    }).detach();
}

pub(crate) fn popup_material(choice: MenuMaterial) -> rf_ui::look::Material {
    use rf_ui::look::Material;
    match choice {
        MenuMaterial::Automatic => Material::Automatic,
        MenuMaterial::Solid => Material::Solid,
        MenuMaterial::Mica => Material::Mica,
        MenuMaterial::MicaAlt => Material::MicaAlt,
        MenuMaterial::Acrylic => Material::Acrylic,
        MenuMaterial::Glass => Material::Glass,
    }
}

/// Resolve the same palette as the windows, including the theme folder's accent.
pub fn apply_window_theme(cx: &mut App) {
    let family = refresh_interface_font(cx);
    #[cfg(windows)]
    if let Some(panel) = crate::dock::panel_theme(cx) {
        return panel.install(family, cx);
    }
    let mut p = crate::theme::Palette::for_appearance(cx.global::<Settings>().theme, || cx.window_appearance());
    crate::themes::apply(&mut p);
    p.install(family, cx);
    // (the add-ons follow the same look: docs/addons.md)
    crate::addon_look::refresh(cx);
}

/// The dock can change the component theme for its own panels. Keep the desktop's copy of the interface font independent of it.
pub(crate) struct InterfaceFont(pub SharedString);
impl Global for InterfaceFont {}

/// The interface font as Settings choose it (a theme's own, the chosen family, Explorer's Segoe UI or the system's), kept as the
/// desktop's own copy too.
pub(crate) fn refresh_interface_font(cx: &mut App) -> SharedString {
    // A theme overrides the chosen family only while it is active and the family is available.
    crate::themes::prepare_font(cx);
    let s = cx.global::<Settings>();
    let explorer_font = s.windows_file_explorer_theme && s.explorer_metrics;
    let chosen = crate::themes::font().or_else(|| s.font.clone());
    let family: SharedString = if let Some(f) = chosen {
        // the built-in Inal Sans is loaded only when it is the chosen font
        crate::ui_font::prepare(&f, cx);
        f.into()
    } else if explorer_font {
        // with Explorer's measures, its typeface too: the classic File Explorer writes in Segoe UI, not in Windows 11's Segoe UI
        // Variable (other shapes, side by side)
        "Segoe UI".into()
    } else {
        rf_ui::theme::system_font(cx)
    };
    cx.set_global(InterfaceFont(family.clone()));
    family
}

/// Rasterize the common pack icons before the next paint. A new pack (or a new light/dark variant)
/// would otherwise make the first folder render parse every SVG on the UI thread.
pub fn prewarm_icon_pack(cx: &mut App) {
    let s = cx.global::<Settings>();
    if s.icon_theme != IconThemePref::Freedesktop || s.icon_theme_pack.is_empty() {
        return;
    }
    // COM known-folder lookups happen once here, before rows ask for their icon names.
    crate::icon_theme::prewarm_known_folders();
    let pack = s.icon_theme_pack.clone();
    cx.spawn(async move |cx| {
        cx.background_executor().spawn(async move { crate::icon_theme::prewarm(&pack) }).await;
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

/// DirectLook is a separate process and may already be showing a preview.
pub(crate) fn window_theme_changed(old: &Settings, new: &Settings) -> bool {
    old.theme != new.theme || old.theme_folder != new.theme_folder || old.accent_color != new.accent_color
        || old.menu_material != new.menu_material || old.font != new.font || old.text_percent != new.text_percent
        || old.windows_file_explorer_theme != new.windows_file_explorer_theme || old.explorer_metrics != new.explorer_metrics
}

/// How many times the settings were changed through [`update`] or [`update_live`] in this process: what Settings compares before it
/// serialises all of them again at a draw to see what changed (the Overview's "Recently changed", design 4.6), so that a draw with
/// no change does no work. (The suggestions' card writes only bookkeeping, which nothing there records.)
static CHANGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn changes() -> u64 {
    CHANGES.load(std::sync::atomic::Ordering::Relaxed)
}

/// Mutates the global settings, applies side effects, saves in the background and refreshes windows.
pub fn update(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    let old = cx.global::<Settings>().clone();
    cx.update_global::<Settings, _>(|s, _| f(s));
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    #[cfg(windows)]
    if old.hyperdrive_enabled && !cx.global::<Settings>().hyperdrive_enabled
        && crate::hyperdrive::mount::defer(crate::hyperdrive::mount::End::Disable, cx) {
        cx.update_global::<Settings, _>(|s, _| s.hyperdrive_enabled = true);
    }
    let s = cx.global::<Settings>().clone();
    let window_changed = window_theme_changed(&old, &s);
    let directlook_reload = window_changed
        || s.run_in_background != old.run_in_background
        || s.hide_tray_icon != old.hide_tray_icon;
    // the dialog DLL reads its per-app list from a file of its own (issue 371)
    if s.dialog_windows_apps != old.dialog_windows_apps {
        crate::picker::mirror_windows_apps(s.dialog_windows_apps.clone());
    }
    if s.state_api != old.state_api {
        crate::state_api::apply(s.state_api, cx);
    }
    #[cfg(windows)]
    if s.hyperdrive_enabled != old.hyperdrive_enabled && !crate::background::side_process() && !crate::background::one_shot() {
        crate::hyperdrive::apply(s.hyperdrive_enabled, cx);
    }
    s.apply_side_effects();
    if window_changed {
        apply_window_theme(cx);
    }
    let icon_pack_changed = s.icon_theme != old.icon_theme || s.icon_theme_pack != old.icon_theme_pack || s.theme_folder != old.theme_folder;
    let theme_changed = s.theme != old.theme;
    std::thread::spawn(move || {
        s.save();
        // after the save, or DirectLook reads the old value (two tray icons once background mode was turned on)
        if directlook_reload {
            crate::look::ipc::send(crate::look::ipc::Msg::Reload, false);
        }
        // after the save: the dock process reads the file when it is told to reload
        crate::dock::control::sync_process(&s);
    });
    // (Ferry follows its settings: started, stopped, started anew, or shown to others differently)
    crate::ferry::apply(cx);
    if icon_pack_changed || theme_changed {
        // A newly installed pack must be visible without a restart, and a system-theme switch must pick the other variant.
        crate::icon_theme::clear_caches();
        crate::image_cache::clear_for_pack_change(cx);
    }
    if icon_pack_changed {
        crate::icon_theme::refresh_packs();
        prewarm_icon_pack(cx);
    }
    // (the material, HyperGlass' values and the language are in the add-ons' look too)
    crate::addon_look::refresh(cx);
    cx.refresh_windows();
}

/// Like [`update`] for a control that changes on every step of a drag (a slider): the change is applied and drawn at once, the file is
/// written once the changes have settled (the pane resize does the same), so a drag is not hundreds of writes.
pub fn update_live(cx: &mut App, f: impl FnOnce(&mut Settings)) {
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let old = cx.global::<Settings>().clone();
    cx.update_global::<Settings, _>(|s, _| f(s));
    CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    cx.global::<Settings>().apply_side_effects();
    let look_changed = old.theme != cx.global::<Settings>().theme;
    if look_changed {
        apply_window_theme(cx);
        crate::icon_theme::clear_caches();
        crate::image_cache::clear_for_pack_change(cx);
        prewarm_icon_pack(cx);
    }
    crate::addon_look::refresh(cx);
    cx.refresh_windows();
    let mine = SERIAL.fetch_add(1, Ordering::Relaxed) + 1;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(std::time::Duration::from_millis(400)).await;
        // a later step has its own timer: only the last one writes
        if SERIAL.load(Ordering::Relaxed) == mine {
            cx.update(|cx| {
                let snapshot = cx.global::<Settings>().clone();
                std::thread::spawn(move || {
                    snapshot.save();
                    // the running dock takes the look from the file: tell it, or it hears of a slider only at its next look at the file
                    crate::dock::control::sync_process(&snapshot);
                });
            });
        }
    })
    .detach();
}

/// Whether creating a file or folder starts its inline rename box at once (discussion 2907). A named rule so the Settings
/// switch has one meaning everywhere and can be tested without a window.
pub fn starts_rename_after_create(s: &Settings) -> bool {
    s.rename_new_item
}

#[cfg(test)]
mod tests {
    #[test]
    fn duration_column_defaults_off_and_roundtrips_in_settings() {
        let def = Settings::default();
        assert!(!def.columns.duration, "the Duration column is opt-in");
        assert_eq!(def.columns.duration_width, 90);
        // a file written before the column existed reads as hidden at the stock width
        let older = Settings::parse_lenient("[columns]\nmodified = true\n").unwrap();
        assert!(!older.columns.duration && older.columns.duration_width == 90);
        // shown and resized: both survive the settings file
        let mut s = Settings::default();
        s.columns.duration = true;
        s.columns.duration_width = 124;
        let text = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert!(back.columns.duration);
        assert_eq!(back.columns.duration_width, 124);
        // reset all puts the column away again
        let mut reset = s;
        crate::settings_reset::reset_all_fields(&mut reset);
        assert!(!reset.columns.duration && reset.columns.duration_width == 90);
    }

    #[test]
    fn theme_updates_include_fonts_and_accents_but_skip_unrelated_switches() {
        let old = Settings::default();
        let mut new = old.clone();
        new.rename_new_item = !new.rename_new_item;
        assert!(!super::window_theme_changed(&old, &new));
        new.font = Some("Inal Sans".into());
        assert!(super::window_theme_changed(&old, &new));
        new.font = None;
        new.accent_color = "#348CAB".into();
        assert!(super::window_theme_changed(&old, &new));
    }

    /// Discussion 2907: renaming a new item right away is on by default (matching Explorer), stays on in a file that never
    /// named it, and survives a save and load once turned off.
    #[test]
    fn renaming_a_new_item_is_on_by_default_and_survives_save_and_load() {
        let def = Settings::default();
        assert!(def.rename_new_item, "discussion 2907: on by default");
        assert!(super::starts_rename_after_create(&def), "a new item opens its rename box by default");

        let mut settings = Settings::parse_lenient("").unwrap();
        assert!(settings.rename_new_item);
        settings.rename_new_item = false;
        assert!(!super::starts_rename_after_create(&settings));
        let text = toml::to_string_pretty(&settings).unwrap();
        assert!(text.contains("rename_new_item = false"), "{text}");
        let restored = Settings::parse_migrated(&text).unwrap();
        assert!(!restored.rename_new_item);
        assert!(!super::starts_rename_after_create(&restored));

        let explicit_on = Settings::parse_migrated("rename_new_item = true\n").unwrap();
        assert!(explicit_on.rename_new_item);
        assert!(super::starts_rename_after_create(&explicit_on));
    }

    /// Issue 4053: a resize saved the whole column set for the folder and Settings toggles stopped reaching it. The folder
    /// keeps its widths and follows Settings for which columns are on until it chooses them itself.
    #[test]
    fn a_resized_folder_follows_settings_for_which_columns_are_on() {
        let mut settings = super::ColumnPrefs::default();
        settings.created = true;
        settings.git = false;
        let mut folder = super::ColumnPrefs::default();
        folder.widths[1] = 220;
        folder.follow_settings(&settings);
        assert!(folder.created && !folder.git);
        assert_eq!(folder.widths[1], 220);

        let before = folder.clone();
        folder.widths[1] = 240;
        folder.properties = vec!["System.Media.Duration:180".into()];
        folder.note_folder_choice(&before);
        assert!(folder.chosen_in_folder);

        let mut resized = before.clone();
        resized.widths[1] = 240;
        resized.note_folder_choice(&before);
        assert!(!resized.chosen_in_folder);

        folder.created = false;
        folder.follow_settings(&settings);
        assert!(!folder.created);
    }

    #[test]
    fn hypersearch_file_result_limit_defaults_and_survives_save_and_load() {
        let mut settings = super::Settings::parse_lenient("quick_search = true\n").unwrap();
        assert_eq!(settings.quick_search_file_limit(), 7);

        settings.quick_search_file_limit = 30;
        let text = toml::to_string_pretty(&settings).unwrap();
        let mut restored = super::Settings::parse_migrated(&text).unwrap();
        assert_eq!(restored.quick_search_file_limit(), 30);

        restored.quick_search_file_limit = 0;
        assert_eq!(restored.quick_search_file_limit(), 1);
        restored.quick_search_file_limit = usize::MAX;
        assert_eq!(restored.quick_search_file_limit(), 60);
    }

    /// The USB stop hotkey (#3065) is off and unbound until the user turns it on: force-stopping a drive is not a
    /// default anybody should get by accident.
    #[test]
    fn usb_stop_hotkey_is_off_by_default_and_survives_save_and_load() {
        let mut settings = super::Settings::parse_lenient("").unwrap();
        assert!(!settings.usb_stop_hotkey);
        assert!(settings.usb_stop_hotkey_keys.is_empty());

        settings.usb_stop_hotkey = true;
        settings.usb_stop_hotkey_keys = "ctrl-alt-u".into();
        let text = toml::to_string_pretty(&settings).unwrap();
        let restored = super::Settings::parse_migrated(&text).unwrap();
        assert!(restored.usb_stop_hotkey);
        assert_eq!(restored.usb_stop_hotkey_keys, "ctrl-alt-u");
    }

    /// Issue 3226: the columns after the first in the default sort are kept with their own
    /// directions, and a file written before them reads as a single column.
    #[test]
    fn the_default_sort_columns_after_the_first_survive_save_and_load() {
        use rf_core::{SortDir, SortKey};
        let mut s = super::Settings::parse_lenient("").unwrap();
        assert!(s.default_sort_then.is_empty());
        s.default_sort = SortKey::Type;
        s.default_sort_then = vec![(SortKey::Size, SortDir::Desc), (SortKey::Name, SortDir::Asc)];
        let text = toml::to_string_pretty(&s).unwrap();
        let back = super::Settings::parse_migrated(&text).unwrap();
        assert_eq!(back.default_sort, SortKey::Type);
        assert_eq!(back.default_sort_then, s.default_sort_then, "{text}");
        // making a single column sort the default again clears the extra columns from the file
        let mut single = back;
        single.default_sort_then.clear();
        assert!(!toml::to_string_pretty(&single).unwrap().contains("default_sort_then"));
    }

    #[test]
    fn search_max_results_defaults_and_survives_save_and_load() {
        let mut settings = super::Settings::parse_lenient("").unwrap();
        assert_eq!(settings.search_max_results, 50_000);
        settings.search_max_results = 200_000;
        let text = toml::to_string_pretty(&settings).unwrap();
        assert!(text.contains("search_max_results = 200000"), "{text}");
        let restored = super::Settings::parse_migrated(&text).unwrap();
        assert_eq!(restored.search_max_results, 200_000);
    }

    #[test]
    fn quicklook_path_roundtrips_without_enabling_external_preview() {
        let mut s = Settings::parse_lenient("").unwrap();
        assert!(!s.space_quicklook && s.quicklook_path.is_empty());
        s.quicklook_path = r"C:\Portable Apps\QuickLook\QuickLook.exe".into();
        let back = Settings::parse_lenient(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert!(!back.space_quicklook);
        assert_eq!(back.quicklook_path, s.quicklook_path);
    }

    /// The emoji panel (Win+.) and its stay-open switch (issue 5761) are off unless asked for, and survive a save and load either way.
    #[test]
    fn emoji_panel_is_independent_and_off_for_old_settings() {
        assert!(!Settings::default().emoji_panel);
        assert!(!Settings::default().emoji_panel_stay_open);
        let old = Settings::parse_lenient("").unwrap();
        assert!(!old.emoji_panel && !old.emoji_panel_stay_open);
        let bad = Settings::parse_lenient("emoji_panel_stay_open = \"yes\"\n").unwrap();
        assert!(!bad.emoji_panel_stay_open);
        let s = Settings { emoji_panel: true, emoji_panel_stay_open: true, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert!(back.emoji_panel && back.emoji_panel_stay_open && !back.shell_clip_panel);
    }

    /// Issue 4296 (design 6.11): the two keys left to other programs are new settings, off by default, and a file from before reads them off.
    #[test]
    fn the_keys_left_to_other_programs_are_off_by_default() {
        let d = Settings::default();
        assert!(!d.dock_leave_win_shift_s && !d.dock_leave_win_v);
        let old = Settings::parse_lenient("dock_enabled = true\n").unwrap();
        assert!(!old.dock_leave_win_shift_s && !old.dock_leave_win_v);
        let s = Settings { dock_leave_win_shift_s: true, dock_leave_win_v: true, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert!(back.dock_leave_win_shift_s && back.dock_leave_win_v);
    }

    #[test]
    fn shell_clip_panel_is_off_by_default() {
        assert!(!Settings::default().shell_clip_panel);
        assert!(!Settings::parse_lenient("").unwrap().shell_clip_panel, "a file from before the switch reads it as off");
        let mut s = Settings::default();
        s.shell_clip_panel = true;
        let back = Settings::parse_lenient(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert!(back.shell_clip_panel);
        s.shell_clip_panel = false;
        let back = Settings::parse_lenient(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert!(!back.shell_clip_panel);
    }

    /// Issue 1800: an FTP folder pinned to the sidebar came back as `ftp:\...`. The settings file keeps it as it was.
    #[test]
    fn an_ftp_pin_survives_a_save_and_a_load() {
        let mut s = super::Settings::default();
        let url = std::path::PathBuf::from("ftp://user:pw@host/enpub/sub");
        s.pinned = Some(vec![url.clone()]);
        let text = toml::to_string_pretty(&s).unwrap();
        let back = super::Settings::parse_migrated(&text).unwrap();
        assert_eq!(back.pinned, Some(vec![url]), "{text}");
    }

    #[test]
    fn the_start_reads_the_renderer_from_the_settings_text() {
        use super::{RendererPref as P, text_renderer_pref};
        assert_eq!(text_renderer_pref("renderer = \"cpu\"\nlanguage = \"tr\"\n"), P::Cpu);
        assert_eq!(text_renderer_pref("renderer = \"gpu\"\n"), P::Gpu);
        assert_eq!(text_renderer_pref("renderer = \"auto\"\n"), P::Auto);
        assert_eq!(text_renderer_pref("language = \"tr\"\n"), P::Auto);
        assert_eq!(text_renderer_pref("not toml {{{"), P::Auto);
    }

    #[test]
    fn the_dock_stays_on_the_graphics_card_unless_the_user_chose_the_software_renderer() {
        use super::{RendererPref as P, renderer_mode};
        // Linux provides the Windows API through a local module (#5071).
        #[cfg(target_os = "linux")]
        use crate::gpui_platform_windows;
        use gpui_platform_windows::hybrid::RendererMode as M;
        assert_eq!(renderer_mode(P::Auto, false), M::Auto, "the file manager keeps the automatic switch");
        assert_eq!(renderer_mode(P::Auto, true), M::Gpu, "the dock never builds a software device on its own");
        assert_eq!(renderer_mode(P::Cpu, true), M::Cpu, "a choice made on purpose is kept");
        assert_eq!(renderer_mode(P::Gpu, true), M::Gpu);
        assert_eq!(renderer_mode(P::Gpu, false), M::Gpu);
        assert_eq!(renderer_mode(P::Cpu, false), M::Cpu);
    }

    #[test]
    fn the_snow_density_preset_becomes_the_amount_slider_once() {
        // a file that chose a preset keeps that amount; the preset itself goes back to Normal
        let light = super::Settings::parse_migrated("seasonal_snow_density = \"light\"\n").unwrap();
        assert_eq!(light.snow().amount, 60);
        assert_eq!(light.seasonal_snow_density, super::SnowDensity::Normal);
        let heavy = super::Settings::parse_migrated("seasonal_snow_density = \"heavy\"\n").unwrap();
        assert_eq!(heavy.snow().amount, 220);
        // Normal, or no preset at all, gets the new default snow
        let plain = super::Settings::parse_migrated("seasonal_snow_density = \"normal\"\n").unwrap();
        assert_eq!(plain.snow(), super::SnowConfig::default());
        assert_eq!(super::Settings::parse_migrated("").unwrap().snow(), super::SnowConfig::default());
        // a slider choice already in the file wins over the preset, and survives a save and a load
        let set = super::Settings::parse_migrated("seasonal_snow_density = \"light\"\nseasonal_snow_amount = 250\nseasonal_snow_size = 150\n").unwrap();
        assert_eq!((set.snow().amount, set.snow().size), (250, 150));
        let back = super::Settings::parse_migrated(&toml::to_string_pretty(&set).unwrap()).unwrap();
        assert_eq!(back.snow(), set.snow());
        // values past the ranges are cut when read, not when saved
        let wild = super::Settings::parse_migrated("seasonal_snow_amount = 9000\nseasonal_snow_speed = 9000\n").unwrap();
        assert_eq!((wild.snow().amount, wild.snow().speed), (320, 250));
    }

    #[test]
    fn the_new_years_decorations_are_turned_off_once() {
        let mut s = super::Settings::parse_lenient("seasonal_decor = true\n").unwrap();
        s.migrate();
        assert!(!s.seasonal_decor && s.seasonal_reset_done);
        // turned on again afterwards, they stay on
        let mut s = super::Settings::parse_lenient("seasonal_decor = true\nseasonal_reset_done = true\n").unwrap();
        s.migrate();
        assert!(s.seasonal_decor);
    }

    #[test]
    fn keeping_the_decorations_off_the_dock_is_read_from_the_file_and_off_by_default() {
        // a file from before the switch: the Dock stays decorated, as it was
        let mut s = super::Settings::parse_lenient("seasonal_decor = true\nseasonal_reset_done = true\n").unwrap();
        s.migrate();
        assert!(s.seasonal_decor && !s.seasonal_decor_no_dock);
        // the switch on survives the migration and leaves the decorations themselves on
        let mut s = super::Settings::parse_lenient("seasonal_decor = true\nseasonal_reset_done = true\nseasonal_decor_no_dock = true\n").unwrap();
        s.migrate();
        assert!(s.seasonal_decor && s.seasonal_decor_no_dock);
    }

    #[test]
    fn the_minimize_flight_is_turned_on_once_where_off_was_the_old_default() {
        let before = "first_start_ms = 1795000000000\ndock_minimize_flight = false\n";
        // an install from before the flight was the default: turned on
        let mut s = super::Settings::parse_lenient(before).unwrap();
        s.migrate();
        assert!(s.dock_minimize_flight && s.flight_offered);
        // once only: turned off afterwards, it stays off
        let mut s = super::Settings::parse_lenient(&format!("{before}flight_offered = true\n")).unwrap();
        s.migrate();
        assert!(!s.dock_minimize_flight);
        // an install that began with the flight on by default: off is a choice
        let mut s = super::Settings::parse_lenient("first_start_ms = 1797700000000\ndock_minimize_flight = false\n").unwrap();
        s.migrate();
        assert!(!s.dock_minimize_flight && s.flight_offered);
        // a test copy (no first start) is left alone
        let mut s = super::Settings::parse_lenient("dock_minimize_flight = false\n").unwrap();
        s.migrate();
        assert!(!s.dock_minimize_flight);
    }

    #[test]
    fn background_is_turned_on_once_where_off_was_the_old_default() {
        let before = "first_start_ms = 1795000000000\nrun_in_background = false\n";
        // an install from before 1.2.0: off was the old default, so it is turned on and the notice is due
        let mut s = super::Settings::parse_lenient(before).unwrap();
        s.migrate();
        assert!(s.run_in_background && s.background_notice_due && s.background_offered);
        // once only: turned off afterwards, it stays off
        let mut s = super::Settings::parse_lenient(&format!("{before}background_offered = true\n")).unwrap();
        s.migrate();
        assert!(!s.run_in_background && !s.background_notice_due);
        // the tip that offers it was answered: a choice
        let mut s = super::Settings::parse_lenient(&format!("{before}tips_done = [\"background\"]\n")).unwrap();
        s.migrate();
        assert!(!s.run_in_background && !s.background_notice_due);
        // an install that began with 1.2.0 or later had it on by default: off is a choice
        let mut s = super::Settings::parse_lenient("first_start_ms = 1797000000000\nrun_in_background = false\n").unwrap();
        s.migrate();
        assert!(!s.run_in_background && !s.background_notice_due);
        // a test copy never stamps a first start (the speed test's cold copy must stay off)
        let mut s = super::Settings::parse_lenient("run_in_background = false\n").unwrap();
        s.migrate();
        assert!(!s.run_in_background && !s.background_notice_due);
        // on already: nothing to say
        let mut s = super::Settings::parse_lenient("first_start_ms = 1795000000000\n").unwrap();
        s.migrate();
        assert!(s.run_in_background && !s.background_notice_due);
    }

    #[test]
    fn details_moves_to_adaptive_once() {
        // a file from before the move: details becomes adaptive
        let mut s = super::Settings::parse_lenient("default_view = \"details\"\n").unwrap();
        s.migrate();
        assert_eq!(s.default_view, super::DefaultView::Adaptive);
        assert!(s.adaptive_offered);
        // chosen afterwards: stays
        let mut s = super::Settings::parse_lenient("default_view = \"details\"\nadaptive_offered = true\n").unwrap();
        s.migrate();
        assert_eq!(s.default_view, super::DefaultView::Details);
        // grid was a real choice
        let mut s = super::Settings::parse_lenient("default_view = \"grid\"\n").unwrap();
        s.migrate();
        assert_eq!(s.default_view, super::DefaultView::Grid);
    }

    use super::{ArchiveOpen, Settings, SidebarRecyclePlace, ThemePref};

    #[test]
    fn dock_hide_places_migrates_and_independent_switches_roundtrip() {
        let def = Settings::parse_migrated("").unwrap();
        assert!(!def.dock_hide_places && !def.dock_hide_recycle_bin && !def.dock_hide_downloads);
        let text = toml::to_string(&def).unwrap();
        assert!(!text.contains("dock_hide_places"));

        // Older settings with the former combined switch hide both places and drop the legacy key.
        let migrated = Settings::parse_migrated("dock_hide_places = true\n").unwrap();
        assert!(migrated.dock_hide_recycle_bin && migrated.dock_hide_downloads);
        assert!(!migrated.dock_hide_places);
        assert!(!toml::to_string(&migrated).unwrap().contains("dock_hide_places"));

        // Explicit new switch wins over a stale legacy boolean left in the file.
        let explicit = Settings::parse_migrated("dock_hide_places = true\ndock_hide_recycle_bin = true\ndock_hide_downloads = false\n").unwrap();
        assert!(explicit.dock_hide_recycle_bin && !explicit.dock_hide_downloads && !explicit.dock_hide_places);

        // Each switch can hide its place independently.
        let only_bin = Settings::parse_migrated("dock_hide_recycle_bin = true\n").unwrap();
        assert!(only_bin.dock_hide_recycle_bin && !only_bin.dock_hide_downloads);
        let only_dl = Settings::parse_migrated("dock_hide_downloads = true\n").unwrap();
        assert!(!only_dl.dock_hide_recycle_bin && only_dl.dock_hide_downloads);
    }

    #[test]
    fn recycle_bin_placement_defaults_migrates_and_roundtrips() {
        let old: Settings = Settings::parse_migrated("sidebar_hidden = [\"recycle\"]\n").unwrap();
        assert_eq!(old.sidebar_recycle_place, SidebarRecyclePlace::Bottom);
        assert!(!old.sidebar_bin_in_list);
        assert_eq!(old.recycle_pin_position, None);
        let text = toml::to_string(&old).unwrap();
        assert!(!text.contains("sidebar_recycle_place"));
        assert!(!text.contains("sidebar_bin_in_list"));

        // Older settings with the former boolean migrate cleanly into List.
        let migrated = Settings::parse_migrated("sidebar_bin_in_list = true\n").unwrap();
        assert_eq!(migrated.sidebar_recycle_place, SidebarRecyclePlace::List);
        assert!(!migrated.sidebar_bin_in_list);

        // An explicit placement wins over a stale boolean left in the file.
        let explicit = Settings::parse_migrated("sidebar_bin_in_list = true\nsidebar_recycle_place = \"pinned\"\n").unwrap();
        assert_eq!(explicit.sidebar_recycle_place, SidebarRecyclePlace::Pinned);
        assert!(!explicit.sidebar_bin_in_list);

        // Pinned placement and custom order survive round-trip.
        let chosen = Settings {
            sidebar_recycle_place: SidebarRecyclePlace::Pinned,
            recycle_pin_position: Some(2),
            ..old
        };
        let back = Settings::parse_migrated(&toml::to_string(&chosen).unwrap()).unwrap();
        assert_eq!(back.sidebar_recycle_place, SidebarRecyclePlace::Pinned);
        assert_eq!(back.recycle_pin_position, Some(2));
        assert_eq!(back.sidebar_hidden, vec!["recycle"]);
    }

    #[test]
    fn extra_compact_sidebar_preserves_existing_density_choices() {
        for old_compact in [false, true] {
            let old: Settings = toml::from_str(&format!("sidebar_compact = {old_compact}")).unwrap();
            assert_eq!(old.sidebar_compact, old_compact);
            assert!(!old.sidebar_extra_compact);
            let text = toml::to_string(&old).unwrap();
            assert!(!text.contains("sidebar_extra_compact"));
            let chosen = Settings { sidebar_extra_compact: true, ..old };
            let back: Settings = toml::from_str(&toml::to_string(&chosen).unwrap()).unwrap();
            assert!(back.sidebar_extra_compact);
            assert_eq!(back.sidebar_compact, old_compact);
        }
    }

    #[test]
    fn hide_tray_icon_defaults_off_and_persists_across_roundtrip() {
        let def = Settings::default();
        assert!(!def.hide_tray_icon);
        assert!(def.run_in_background);
        let default_toml = toml::to_string_pretty(&def).unwrap();
        assert!(!default_toml.contains("hide_tray_icon"), "default settings must not gain hide_tray_icon key");

        let hidden = Settings { hide_tray_icon: true, ..def };
        let text = toml::to_string_pretty(&hidden).unwrap();
        assert!(text.contains("hide_tray_icon = true"), "{text}");
        let back = Settings::parse_migrated(&text).unwrap();
        assert!(back.hide_tray_icon);
        assert!(back.run_in_background);

        let explicit_off = Settings::parse_migrated("hide_tray_icon = false\n").unwrap();
        assert!(!explicit_off.hide_tray_icon);
    }

    #[test]
    fn dock_power_skip_confirmation_defaults_off_and_persists_across_roundtrip() {
        let def = Settings::default();
        assert!(!def.dock_power_skip_confirmation);
        let default_toml = toml::to_string_pretty(&def).unwrap();
        assert!(!default_toml.contains("dock_power_skip_confirmation"), "default settings must not gain dock_power_skip_confirmation key");

        let skipped = Settings { dock_power_skip_confirmation: true, ..def };
        let text = toml::to_string_pretty(&skipped).unwrap();
        assert!(text.contains("dock_power_skip_confirmation = true"), "{text}");
        let back = Settings::parse_migrated(&text).unwrap();
        assert!(back.dock_power_skip_confirmation);

        let explicit_off = Settings::parse_migrated("dock_power_skip_confirmation = false\n").unwrap();
        assert!(!explicit_off.dock_power_skip_confirmation);
        assert!(!Settings::parse_lenient("dock_power_skip_confirmation = \"yes\"\n").unwrap().dock_power_skip_confirmation, "a wrong value falls back to off");
    }

    #[test]
    fn roundtrip_and_defaults() {
        let s = Settings { show_hidden: true, session_tabs: vec!["C:\\".into()], ..Default::default() };
        let t = toml::to_string_pretty(&s).unwrap();
        let back: Settings = toml::from_str(&t).unwrap();
        assert!(back.show_hidden);
        assert_eq!(back.session_tabs, vec!["C:\\".to_string()]);
        // unknown/missing keys fall back to defaults
        let partial: Settings = toml::from_str("theme = \"dark\"").unwrap();
        assert_eq!(partial.theme, ThemePref::Dark);
        // a settings file written before icon themes keeps the shell icons
        assert_eq!(partial.icon_theme, super::IconThemePref::Windows);
        let legacy: Settings = toml::from_str("icon_theme = \"xp\"").unwrap();
        assert_eq!(legacy.icon_theme, super::IconThemePref::Legacy);
        assert!(partial.restore_session);
    }

    /// The Freedesktop choice and its pack survive the file; an unknown choice is inert, a bad pack is dropped.
    #[test]
    fn icon_theme_choice_and_pack_roundtrip() {
        let s = Settings { icon_theme: super::IconThemePref::Freedesktop, icon_theme_pack: "Papirus".into(), ..Default::default() };
        let back: Settings = toml::from_str(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert_eq!(back.icon_theme, super::IconThemePref::Freedesktop);
        assert_eq!(back.icon_theme_pack, "Papirus");
        let modern: Settings = toml::from_str("icon_theme = \"freedesktop\"\nicon_theme_pack = \"Adwaita\"\n").unwrap();
        assert_eq!(modern.icon_theme, super::IconThemePref::Freedesktop);
        assert_eq!(modern.icon_theme_pack, "Adwaita");
        let bad = Settings::parse_lenient("icon_theme = \"nope\"\nicon_theme_pack = 7\n").unwrap();
        assert_eq!(bad.icon_theme, super::IconThemePref::Legacy, "an unknown older value stays inert");
        assert!(bad.icon_theme_pack.is_empty(), "a non-string pack is ignored");
    }

    /// The second panes of the session survive the settings file, and a file from before them has none.
    #[test]
    fn the_sessions_second_panes_survive_the_file() {
        use super::SessionPane;
        let panes = vec![SessionPane { tab: 0, location: "D:\\Yedek".into(), active: true }, SessionPane { tab: 2, location: String::new(), active: false }];
        let s = Settings { session_tabs: vec!["C:\\".into(), "E:\\".into(), "F:\\".into()], session_panes: panes.clone(), ..Default::default() };
        let back: Settings = toml::from_str(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert_eq!(back.session_panes, panes);
        assert_eq!(back.session_tabs.len(), 3);
        let old: Settings = toml::from_str("session_tabs = [\"C:\\\\\"]").unwrap();
        assert!(old.session_panes.is_empty());
        // an entry that names only its tab reads with the rest at their defaults
        let part: Settings = toml::from_str("[[session_panes]]\ntab = 1").unwrap();
        assert_eq!(part.session_panes, [SessionPane { tab: 1, location: String::new(), active: false }]);
    }

    #[test]
    fn the_preview_position_leaves_no_key_until_it_is_asked_for() {
        use rf_core::previewpane::{BOTTOM_DEFAULT_H, PreviewPos};
        let d = Settings::default();
        assert_eq!((d.preview_position, d.preview_height, d.preview_picture_height), (PreviewPos::Right, BOTTOM_DEFAULT_H, None));
        let text = toml::to_string_pretty(&d).unwrap();
        assert!(!text.contains("preview_position") && !text.contains("preview_height") && !text.contains("preview_picture_height"), "default settings must not gain keys");
        let resized = Settings { preview_picture_height: Some(380.), ..Default::default() };
        let back: Settings = toml::from_str(&toml::to_string_pretty(&resized).unwrap()).unwrap();
        assert_eq!(back.preview_picture_height, Some(380.));
        let bottom = Settings { preview_position: PreviewPos::Bottom, preview_height: 260., ..Default::default() };
        let text = toml::to_string_pretty(&bottom).unwrap();
        assert!(text.contains("preview_position = \"bottom\"") && text.contains("preview_height = 260.0"), "{text}");
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!((back.preview_position, back.preview_height), (PreviewPos::Bottom, 260.));
        // an unknown word does not break the file
        let odd: Settings = toml::from_str("preview_position = \"left\"
show_hidden = true").unwrap();
        assert_eq!(odd.preview_position, PreviewPos::Right);
        assert!(odd.show_hidden);
    }

    /// A click on a sidebar section's heading folds it, a second click opens it; the other sections stay as they were, and the
    /// state survives the settings file. A file from before folding has every section open and gains no key until one is folded.
    #[test]
    fn a_sidebar_section_folds_and_opens_again_and_is_kept() {
        let mut s = Settings::default();
        assert!(!s.sidebar_section_folded("drives"), "every section starts open");
        assert!(!toml::to_string_pretty(&s).unwrap().contains("sidebar_folded"), "default settings must not gain keys");
        s.toggle_sidebar_section("drives");
        s.toggle_sidebar_section("tags");
        assert!(s.sidebar_section_folded("drives") && s.sidebar_section_folded("tags"));
        assert!(!s.sidebar_section_folded("pinned"), "folding one section leaves the others open");
        let back: Settings = toml::from_str(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert!(back.sidebar_section_folded("drives") && back.sidebar_section_folded("tags"), "kept across a restart");
        s.toggle_sidebar_section("drives");
        assert!(!s.sidebar_section_folded("drives"), "a second click opens it again");
        assert_eq!(s.sidebar_folded, ["tags"], "opened, it leaves nothing behind");
        let old: Settings = toml::from_str("sidebar_hidden = [\"network\"]").unwrap();
        assert!(old.sidebar_folded.is_empty());
    }

    #[test]
    fn menu_prefs_default_to_true() {
        use crate::settings::MenuPrefs;
        let prefs = MenuPrefs::default();
        assert!(prefs.open, "Open should be visible by default");
        assert!(prefs.properties, "Properties should be visible by default");
        assert!(prefs.refresh, "Refresh should be visible by default");
        assert!(prefs.show_hidden, "Show hidden items should be visible by default");
        // issue 5203: a settings file from before these switches shows the rows as it did
        let old: MenuPrefs = toml::from_str("refresh = false").unwrap();
        assert!(!old.refresh && old.sort && old.group_by && old.disk_usage && old.copy_name);
        assert!(!prefs.open_in_background_tab, "Open in new tab in background is off by default: \"Open in new tab\" stays a side button");
    }

    #[test]
    fn a_double_click_on_a_tab_does_not_close_it_until_asked() {
        assert!(!Settings::default().double_click_closes_tab, "issue 2906: off by default, a double click is easy to make by accident");
        // a settings file written before the switch existed reads as off
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert!(!old.double_click_closes_tab);
    }

    #[test]
    fn archives_open_here_unless_the_user_chose_otherwise() {
        assert_eq!(Settings::default().archives_open_in, ArchiveOpen::Here, "a settings file written before the other pane existed opens archives as it did");
        // every choice survives the file, and the new one reads back from a name an older build never wrote
        for (json, choice) in [
            ("\"here\"", ArchiveOpen::Here),
            ("\"new_tab\"", ArchiveOpen::NewTab),
            ("\"new_window\"", ArchiveOpen::NewWindow),
            ("\"other_pane\"", ArchiveOpen::OtherPane),
        ] {
            assert_eq!(serde_json::from_str::<ArchiveOpen>(json).unwrap(), choice);
            assert_eq!(serde_json::to_string(&choice).unwrap(), json);
        }
    }
}


/// Arguments typed as one text, as the list a program gets (the toolbar commands' reading). An empty list for a text Windows cannot read.
pub(crate) fn argument_list(text: &str) -> Vec<String> {
    match crate::program_launch::split_arguments(text) {
        Ok(args) => args.into_iter().map(|arg| arg.to_string_lossy().into_owned()).collect(),
        Err(e) => {
            log::warn!("arguments {text:?}: {e:#}");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod lenient_tests {
    use super::{DEFAULT_EXPLORER_SIDEBAR_WIDTH, DEFAULT_SIDEBAR_WIDTH, Settings};

    #[test]
    fn popup_material_defaults_to_automatic_and_parses_saved_choices() {
        use super::MenuMaterial;
        assert_eq!(Settings::parse_lenient("").unwrap().menu_material, MenuMaterial::Automatic);
        for (stored, expected) in [
            ("auto", MenuMaterial::Automatic),
            ("automatic", MenuMaterial::Automatic),
            ("mica", MenuMaterial::Mica),
            ("micaalt", MenuMaterial::MicaAlt),
            ("acrylic", MenuMaterial::Acrylic),
            ("solid", MenuMaterial::Solid),
            ("glass", MenuMaterial::Glass),
        ] {
            assert_eq!(Settings::parse_lenient(&format!("menu_material = \"{stored}\"")).unwrap().menu_material, expected);
        }
    }

    #[test]
    fn popup_material_automatic_preserves_host_and_explorer_appearance() {
        use super::MenuMaterial::{Automatic, Glass, Mica, Solid};
        use rf_ui::look::Popup;
        let resolve = |choice, owner, explorer, materials, glass| super::popup_material(choice).resolve(owner, explorer, materials, glass);
        assert_eq!(resolve(Automatic, false, false, true, true), Popup::Acrylic);
        assert_eq!(resolve(Automatic, true, false, true, true), Popup::Glass);
        assert_eq!(resolve(Automatic, true, true, true, true), Popup::Card);
        assert_eq!(resolve(Automatic, false, true, false, true), Popup::Card);
        assert_eq!(resolve(Automatic, false, false, false, true), Popup::Plain);
        assert_eq!(resolve(Mica, true, true, true, true), Popup::Mica);
        assert_eq!(resolve(Mica, true, true, false, true), Popup::Card);
        assert_eq!(resolve(Solid, true, false, true, true), Popup::Card);
        assert_eq!(resolve(Glass, false, true, true, true), Popup::Glass);
        assert_eq!(resolve(Glass, false, true, false, true), Popup::Glass);
        assert_eq!(resolve(Glass, true, false, false, false), Popup::Card);
    }

    #[test]
    fn windows_file_explorer_theme_defaults_off_and_round_trips() {
        assert!(!Settings::default().windows_file_explorer_theme);
        assert_eq!(Settings::default().sidebar_width, DEFAULT_SIDEBAR_WIDTH);
        assert_eq!(Settings::default().explorer_sidebar_width, None);
        assert_eq!(Settings::default().sidebar_width_for_explorer_look(), DEFAULT_EXPLORER_SIDEBAR_WIDTH);
        assert_eq!(
            Settings { sidebar_width: 420., ..Default::default() }.sidebar_width_for_explorer_look(),
            420.
        );
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().windows_file_explorer_theme, "older settings files omit the new option");

        let enabled = Settings { windows_file_explorer_theme: true, explorer_sidebar_width: Some(410.), ..Default::default() };
        let text = toml::to_string_pretty(&enabled).unwrap();
        assert!(text.contains("windows_file_explorer_theme = true"));
        let back = Settings::parse_lenient(&text).unwrap();
        assert!(back.windows_file_explorer_theme);
        assert_eq!(back.explorer_sidebar_width, Some(410.));
        assert_eq!(back.sidebar_width_for_explorer_look(), 410.);
    }

    #[test]
    fn user_folders_section_defaults_off_and_round_trips() {
        assert!(!Settings::default().sidebar_user_folders);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().sidebar_user_folders, "older settings files omit the new option");
        let on = Settings { sidebar_user_folders: true, ..Default::default() };
        let text = toml::to_string_pretty(&on).unwrap();
        assert!(text.contains("sidebar_user_folders = true"));
        let back = Settings::parse_lenient(&text).unwrap();
        assert!(back.sidebar_user_folders);
        // the section is a switch of its own: the pins are not touched
        assert_eq!(back.pinned, Settings::default().pinned);
    }

    #[test]
    fn folder_groups_default_off_and_round_trip_beside_the_pins() {
        let s = Settings::parse_lenient("theme = \"dark\"\npinned = ['C:\\Work']\n").unwrap();
        assert!(!s.sidebar_groups_on && s.sidebar_groups.is_empty(), "older settings files have no groups");
        let groups = vec![
            super::SidebarGroup { name: "Projects".into(), folders: vec![r"D:\Projects\website".into(), r"D:\Projects\app".into()], folded: false },
            super::SidebarGroup { name: "Work".into(), folders: vec![r"C:\Work\clients".into()], folded: true },
        ];
        let on = Settings { sidebar_groups_on: true, sidebar_groups: groups.clone(), pinned: s.pinned.clone(), ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap();
        assert!(back.sidebar_groups_on);
        assert_eq!(back.sidebar_groups, groups);
        assert_eq!(back.pinned, Some(vec![std::path::PathBuf::from(r"C:\Work")]), "the pins are a list of their own");
    }

    #[test]
    fn unknown_values_fall_back_per_field() {
        let s = Settings::parse_lenient("theme = \"mor\"
show_hidden = true
sidebar_width = \"geniş\"
yeni_alan = 3").unwrap();
        assert!(s.show_hidden, "valid fields survive");
        assert_eq!(s.sidebar_width, Settings::default().sidebar_width);
        assert!(Settings::parse_lenient("[[[bozuk").is_err(), "syntax errors still fail");
    }

    #[test]
    fn glass_backdrop_round_trips() {
        use super::BackdropPref;
        let s = Settings { backdrop: BackdropPref::Glass, ..Default::default() };
        let text = toml::to_string_pretty(&s).unwrap();
        assert!(text.contains("backdrop = \"glass\""), "serialized as \"glass\": {text}");
        let back: Settings = toml::from_str(&text).unwrap();
        assert_eq!(back.backdrop, BackdropPref::Glass);
        // through the loader the app uses
        assert_eq!(Settings::parse_lenient(&text).unwrap().backdrop, BackdropPref::Glass);
        // the default stays Mica
        assert_eq!(Settings::default().backdrop, BackdropPref::Mica);
    }

    #[test]
    fn hyperglass_defaults_match_the_engine_and_the_shipped_look() {
        let d = Settings::default();
        let engine = rf_win::glass::LookParams::DEFAULT;
        assert_eq!(d.hyperglass_look(), engine, "the settings default is the engine's default");
        assert_eq!(super::HG_DEFAULT.map(f32::from)[..4], [engine.frost, engine.tint, engine.refraction, engine.saturation]);
        assert_eq!(d.hg_surface, 50);
        assert_eq!(super::hg_surface(), 50, "the palette's atomic starts at the default as well");
    }

    #[test]
    fn hyperglass_values_round_trip() {
        let s = Settings { hg_frost: 0, hg_tint: 100, hg_refraction: 13, hg_flat_maximized: true, hg_saturation: 77, hg_surface: 5, ..Default::default() };
        let text = toml::to_string_pretty(&s).unwrap();
        let back = Settings::parse_lenient(&text).unwrap();
        assert_eq!((back.hg_frost, back.hg_tint, back.hg_refraction, back.hg_saturation, back.hg_surface), (0, 100, 13, 77, 5));
        assert!(back.hg_flat_maximized);
        // an old file has none of them: every one is the default
        let old = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert_eq!(super::HG_DEFAULT, [old.hg_frost, old.hg_tint, old.hg_refraction, old.hg_saturation, old.hg_surface]);
        assert!(!old.hg_flat_maximized);
    }

    #[test]
    fn a_bad_hyperglass_value_costs_only_that_field() {
        // a negative number, a word, a float and a number too big for the field: each falls back alone, the neighbours and the other
        // settings survive
        let s = Settings::parse_lenient(
            "hg_frost = -3
hg_tint = \"cok\"
hg_refraction = 12.5
hg_saturation = 9999
hg_surface = 80
show_hidden = true
",
        )
        .unwrap();
        assert_eq!(s.hg_frost, super::HG_DEFAULT[0]);
        assert_eq!(s.hg_tint, super::HG_DEFAULT[1]);
        assert_eq!(s.hg_refraction, super::HG_DEFAULT[2]);
        assert_eq!(s.hg_saturation, super::HG_DEFAULT[3]);
        assert_eq!(s.hg_surface, 80, "the good value next to the bad ones is kept");
        assert!(s.show_hidden);
    }

    #[test]
    fn a_hyperglass_value_above_100_is_cut_when_used() {
        let s = Settings::parse_lenient("hg_frost = 200
hg_tint = 101
").unwrap();
        assert_eq!((s.hg_frost, s.hg_tint), (200, 101), "the file's number is kept as it is");
        let look = s.hyperglass_look();
        assert_eq!((look.frost, look.tint), (100.0, 100.0));
    }

    #[test]
    fn resetting_hyperglass_leaves_the_rest_alone() {
        let mut s = Settings { hg_frost: 1, hg_tint: 2, hg_refraction: 3, hg_saturation: 4, hg_surface: 5, show_hidden: true, ..Default::default() };
        s.reset_hyperglass();
        assert_eq!(super::HG_DEFAULT, [s.hg_frost, s.hg_tint, s.hg_refraction, s.hg_saturation, s.hg_surface]);
        assert!(s.show_hidden);
    }

    #[test]
    fn unknown_backdrop_value_costs_only_that_field() {
        // what a version without Glass meets after the user picked it and went back: the value
        // is dropped (Mica), every other setting of the file survives
        use super::BackdropPref;
        let s = Settings::parse_lenient("backdrop = \"cam\"
show_hidden = true
theme = \"dark\"
").unwrap();
        assert_eq!(s.backdrop, BackdropPref::Mica);
        assert!(s.show_hidden);
        assert_eq!(s.theme, super::ThemePref::Dark);
    }

    #[test]
    fn placeholder_icons_applies_by_item_kind() {
        use super::PlaceholderIconsPref as P;
        assert!(!P::Off.applies(true) && !P::Off.applies(false));
        assert!(P::Folders.applies(true) && !P::Folders.applies(false));
        assert!(!P::Files.applies(true) && P::Files.applies(false));
        assert!(P::All.applies(true) && P::All.applies(false));
        for pref in [P::Off, P::Folders, P::Files, P::All] {
            assert_eq!(P::from_u8(pref.as_u8()), pref);
        }
        assert_eq!(P::from_u8(99), P::Off);
    }

    #[test]
    fn placeholder_icons_round_trip_and_legacy_booleans() {
        use super::PlaceholderIconsPref as P;
        // legacy booleans still load and save as booleans
        assert_eq!(Settings::parse_lenient("windows_placeholder_icons = false\n").unwrap().windows_placeholder_icons, P::Off);
        assert_eq!(Settings::parse_lenient("windows_placeholder_icons = true\n").unwrap().windows_placeholder_icons, P::All);
        assert!(toml::to_string_pretty(&Settings { windows_placeholder_icons: P::Off, ..Default::default() }).unwrap().contains("windows_placeholder_icons = false"));
        assert!(toml::to_string_pretty(&Settings { windows_placeholder_icons: P::All, ..Default::default() }).unwrap().contains("windows_placeholder_icons = true"));
        // string modes round-trip cleanly
        for (pref, expected) in [(P::Folders, "windows_placeholder_icons = \"folders\""), (P::Files, "windows_placeholder_icons = \"files\"")] {
            let text = toml::to_string_pretty(&Settings { windows_placeholder_icons: pref, ..Default::default() }).unwrap();
            assert!(text.contains(expected), "{text}");
            assert_eq!(Settings::parse_lenient(&text).unwrap().windows_placeholder_icons, pref);
        }
        assert_eq!(Settings::parse_lenient("windows_placeholder_icons = \"off\"\n").unwrap().windows_placeholder_icons, P::Off);
        assert_eq!(Settings::parse_lenient("windows_placeholder_icons = \"all\"\n").unwrap().windows_placeholder_icons, P::All);
        // unknown value falls back to Off without losing neighbouring fields
        let bad = Settings::parse_lenient("windows_placeholder_icons = \"bogus\"\nshow_hidden = true\n").unwrap();
        assert_eq!(bad.windows_placeholder_icons, P::Off);
        assert!(bad.show_hidden);
        // preview pane override defaults to following windows_placeholder_icons and leaves no key until set
        let legacy_on = Settings::parse_lenient("windows_placeholder_icons = true\n").unwrap();
        assert_eq!(legacy_on.windows_preview_icons, None);
        assert_eq!(legacy_on.effective_windows_preview_icons(), P::All);
        assert!(!toml::to_string_pretty(&legacy_on).unwrap().contains("windows_preview_icons"));
        let split = Settings { windows_placeholder_icons: P::Folders, windows_preview_icons: Some(P::Off), ..Default::default() };
        assert_eq!(split.effective_windows_preview_icons(), P::Off);
        let split_text = toml::to_string_pretty(&split).unwrap();
        assert!(split_text.contains("windows_preview_icons = false"), "{split_text}");
        let split_back = Settings::parse_lenient(&split_text).unwrap();
        assert_eq!((split_back.windows_placeholder_icons, split_back.windows_preview_icons), (P::Folders, Some(P::Off)));
    }

    #[test]
    fn statusbar_media_duration_defaults_off_and_round_trips() {
        assert!(!Settings::default().statusbar_media_duration);

        let empty: Settings = toml::from_str("").unwrap();
        assert!(!empty.statusbar_media_duration);

        let legacy = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(!legacy.statusbar_media_duration);

        let on = Settings { statusbar_media_duration: true, ..Default::default() };
        let text = toml::to_string_pretty(&on).unwrap();
        let back: Settings = toml::from_str(&text).unwrap();
        assert!(back.statusbar_media_duration);
        let lenient_back = Settings::parse_lenient(&text).unwrap();
        assert!(lenient_back.statusbar_media_duration);
    }

    #[test]
    fn folder_animations_defaults_off_and_round_trips_all_modes() {
        use super::FolderAnimPref;

        assert_eq!(Settings::default().folder_animations, FolderAnimPref::Off);
        assert_eq!(toml::from_str::<Settings>("").unwrap().folder_animations, FolderAnimPref::Off);

        for mode in [
            FolderAnimPref::Off,
            FolderAnimPref::Auto,
            FolderAnimPref::BottomToTop,
            FolderAnimPref::TopToBottom,
            FolderAnimPref::RightToLeft,
            FolderAnimPref::LeftToRight,
        ] {
            let s = Settings { folder_animations: mode, ..Default::default() };
            let text = toml::to_string_pretty(&s).unwrap();
            assert_eq!(toml::from_str::<Settings>(&text).unwrap().folder_animations, mode);
            assert_eq!(Settings::parse_lenient(&text).unwrap().folder_animations, mode);
            assert_eq!(FolderAnimPref::from_u8(mode.to_u8()), mode);
        }
    }
}

/// Starts or stops the name index when the setting changes. The first start waits a few seconds
/// so it never competes with opening the window.
fn sync_name_index(on: bool, excluded: &[String], hard_drives: bool, drives: &[String], clouds: &[String]) {
    use std::sync::atomic::{AtomicU8, Ordering};
    // DirectLook reads these settings too: the index is rustyfiles' (a second indexer would walk
    // every drive again and write the same index files)
    if crate::background::side_process() {
        return;
    }
    // 0 = not decided yet, 1 = off, 2 = on
    static STATE: AtomicU8 = AtomicU8::new(0);
    static EXCLUDED: parking_lot::Mutex<Option<Vec<String>>> = parking_lot::Mutex::new(None);
    static HARD_DRIVES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static DRIVES: parking_lot::Mutex<Option<Vec<String>>> = parking_lot::Mutex::new(None);
    static CLOUDS: parking_lot::Mutex<Option<Vec<String>>> = parking_lot::Mutex::new(None);
    let list_changed = {
        let mut e = EXCLUDED.lock();
        let excluded_changed = e.as_deref() != Some(excluded);
        let mut c = CLOUDS.lock();
        let clouds_changed = c.as_deref() != Some(clouds);
        if clouds_changed {
            *c = Some(clouds.to_vec());
        }
        // the cloud folders not picked for the index are left out of their drive's walk like
        // folders the user excluded (the walk does enter cloud folders, issue 885); the skip
        // list is rebuilt only when one of its two sources changed
        if excluded_changed || clouds_changed {
            let picked: Vec<String> = clouds.iter().map(|s| s.trim_end_matches('\\').to_lowercase()).collect();
            let mut skip: Vec<std::path::PathBuf> = excluded.iter().map(std::path::PathBuf::from).collect();
            for r in rf_win::syncroots::list() {
                let p = r.path.to_string_lossy().trim_end_matches('\\').to_lowercase();
                if !picked.iter().any(|k| *k == p) {
                    skip.push(r.path.clone());
                }
            }
            rf_win::nameindex::set_excluded(&skip);
        }
        if excluded_changed {
            *e = Some(excluded.to_vec());
        }
        // (hard drives in or out: another set of roots, started anew like a changed list)
        let mut changed = HARD_DRIVES.swap(hard_drives, Ordering::Relaxed) != hard_drives || excluded_changed || clouds_changed;
        let mut d = DRIVES.lock();
        if d.as_deref() != Some(drives) {
            *d = Some(drives.to_vec());
            // a letter taken in or out is another set of roots, started anew like a changed list
            changed = true;
        }
        changed
    };
    let want = if on { 2 } else { 1 };
    let was = STATE.swap(want, Ordering::Relaxed);
    // a changed exclusion list rebuilds a running index (the fresh walk leaves the folders out); so do hard drives taken in or out
    if was == want && !(on && list_changed && was != 0) {
        return;
    }
    if !on {
        std::thread::spawn(rf_win::indexer::stop);
        return;
    }
    let delay = if was == 0 { 5 } else { 0 };
    let drives = drives.to_vec();
    let clouds = clouds.to_vec();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(delay));
        // extra instances (tests, the speed test's) leave it to the main one
        // (RUSTYFILES_INDEX=1 indexes there too, for testing)
        let extra = (std::env::var_os("RUSTYFILES_MULTI_INSTANCE").is_some() || std::env::var_os("RUSTYFILES_INSTANCE").is_some()) && std::env::var_os("RUSTYFILES_INDEX").is_none();
        if STATE.load(Ordering::Relaxed) != 2 || std::env::var_os("RUSTYFILES_NO_INDEX").is_some() || extra {
            return;
        }
        // a copy with its own settings folder (tests, portable) keeps its index there too
        let dir = match std::env::var_os("RUSTYFILES_CONFIG_DIR").map(std::path::PathBuf::from).or_else(rf_win::portable::data_dir) {
            Some(cfg) => cfg.join("index"),
            None => std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, std::path::PathBuf::from).join("rustyfiles").join("index"),
        };
        // RUSTYFILES_INDEX_ROOTS="E:\;F:\" picks the roots (testing)
        let roots = match std::env::var("RUSTYFILES_INDEX_ROOTS") {
            Ok(v) => v.split(';').filter(|s| !s.is_empty()).map(std::path::PathBuf::from).collect(),
            // the drives picked one by one (empty: the automatic set — every local fixed
            // NTFS/ReFS drive, plus hard drives per the setting; network drives only when
            // picked) and the cloud folders picked on top (issue 885)
            Err(_) => {
                let mut roots = if drives.is_empty() { rf_win::indexer::local_roots(HARD_DRIVES.load(Ordering::Relaxed)) } else { rf_win::indexer::roots_for_letters(&drives) };
                roots.extend(clouds.iter().map(std::path::PathBuf::from));
                roots
            }
        };
        rf_win::indexer::start(roots, dir);
    });
}

#[cfg(test)]
mod dock_tests {
    use super::Settings;

    #[test]
    fn the_dock_is_off_keeps_windows_out_from_under_it_and_has_no_city() {
        let s = Settings::default();
        assert!(!s.dock_enabled, "experimental: off until asked for");
        assert!(s.dock_reserve);
        assert!(s.dock_weather_city.is_empty(), "no city, so no weather request");
        // a settings file from before the dock has none of the keys: the same defaults
        let old = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(!old.dock_enabled && old.dock_reserve && old.dock_weather_city.is_empty());
        assert!(!old.dock_window_titles);
        assert!(!old.dock_bar_app_theme);
    }

    #[test]
    fn the_dock_opens_our_own_control_centre_unless_told_not_to() {
        assert!(Settings::default().dock_own_control_centre);
        assert!(Settings::parse_lenient("theme = \"dark\"
").unwrap().dock_own_control_centre, "a file from before it: on");
        let off = Settings { dock_own_control_centre: false, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&off).unwrap()).unwrap();
        assert!(!back.dock_own_control_centre);
        assert!(Settings::parse_lenient("dock_own_control_centre = 3
").unwrap().dock_own_control_centre, "a wrong value falls back to the default");
    }

    /// The volume symbol opens the mixer only for a user who asked for it: off by default and for a file from before it.
    #[test]
    fn the_volume_symbol_opens_the_mixer_only_when_asked_to() {
        assert!(!Settings::default().dock_volume_mixer);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_volume_mixer, "a file from before it: off");
        let on = Settings { dock_volume_mixer: true, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap();
        assert!(back.dock_volume_mixer, "on survives a save and a load");
        assert!(!Settings::parse_lenient("dock_volume_mixer = \"yes\"\n").unwrap().dock_volume_mixer, "a wrong value falls back to the default");
    }

    /// The volume symbol's right click keeps the released behaviour unless the menu is asked for: off by default and for a file
    /// from before it.
    #[test]
    fn the_volume_right_click_menu_is_off_unless_asked_for() {
        assert!(!Settings::default().dock_volume_right_click_menu);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_volume_right_click_menu, "a file from before it: off");
        let on = Settings { dock_volume_right_click_menu: true, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap();
        assert!(back.dock_volume_right_click_menu, "on survives a save and a load");
        assert!(!Settings::parse_lenient("dock_volume_right_click_menu = \"yes\"\n").unwrap().dock_volume_right_click_menu, "a wrong value falls back to the default");
    }

    #[test]
    fn hyperisland_is_off_unless_turned_on() {
        assert!(!Settings::default().dock_hyperisland);
        assert!(!Settings::default().dock_hyperisland_lock_keys);
        assert!(!Settings::default().dock_hyperisland_hide_music_fullscreen);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_hyperisland_hide_music_fullscreen, "a file from before it: off");
        let on = Settings { dock_hyperisland: true, dock_hyperisland_hide_music_fullscreen: true, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap();
        assert!(back.dock_hyperisland, "on survives a save and a load");
        assert!(back.dock_hyperisland_hide_music_fullscreen, "hide music in full screen survives a save and a load");
        assert!(!Settings::parse_lenient("dock_hyperisland = 3\n").unwrap().dock_hyperisland, "a wrong value falls back to off");
        assert!(!Settings::parse_lenient("dock_hyperisland_hide_music_fullscreen = 3\n").unwrap().dock_hyperisland_hide_music_fullscreen, "a wrong value falls back to off");
    }

    #[test]
    fn dock_calendar_weeks_are_opt_in_and_survive_a_save() {
        assert!(!Settings::default().dock_calendar_weeks);
        assert!(!Settings::parse_lenient("dock_own_calendar = true\n").unwrap().dock_calendar_weeks);
        let on = Settings { dock_calendar_weeks: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap().dock_calendar_weeks);
    }

    #[test]
    fn the_dock_opens_our_own_calendar_and_notification_panels_unless_told_not_to() {
        let d = Settings::default();
        assert!(d.dock_own_calendar && d.dock_own_notifications);
        // a settings file from before them has neither key: both on
        let old = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert!(old.dock_own_calendar && old.dock_own_notifications, "a file from before them: on");
        let off = Settings { dock_own_calendar: false, dock_own_notifications: false, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&off).unwrap()).unwrap();
        assert!(!back.dock_own_calendar && !back.dock_own_notifications, "off survives a save and a load");
        let wrong = Settings::parse_lenient("dock_own_calendar = \"nein\"
dock_own_notifications = 3
").unwrap();
        assert!(wrong.dock_own_calendar && wrong.dock_own_notifications, "wrong values fall back to the default");
    }

    /// The language shown at the caret is new behaviour: off by default and for a file from before it, and on survives a save.
    #[test]
    fn the_language_at_the_caret_is_off_unless_asked_for() {
        assert!(!Settings::default().dock_language_hint);
        assert!(!Settings::parse_lenient("theme = \"dark\"
").unwrap().dock_language_hint, "a file from before it: off");
        let on = Settings { dock_language_hint: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap().dock_language_hint);
        assert!(!Settings::parse_lenient("dock_language_hint = \"yes\"
").unwrap().dock_language_hint, "a wrong value: off");
    }

    /// External Dock widgets watch `<addons_root>/dock-widgets`: off by default and for older files, and a wrong value stays off.
    #[test]
    fn external_dock_widgets_are_off_unless_asked_for() {
        assert!(!Settings::default().dock_external_widgets);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_external_widgets, "a file from before it: off");
        let on = Settings { dock_external_widgets: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap().dock_external_widgets);
        assert!(!Settings::parse_lenient("dock_external_widgets = \"yes\"\n").unwrap().dock_external_widgets, "a wrong value: off");
    }

    /// The weather from the PC's position is a mode nobody gets without asking: off by default, off for a file from before it, and a
    /// wrong value costs nothing.
    #[test]
    fn the_weather_from_the_position_is_off_unless_asked_for() {
        assert!(!Settings::default().dock_weather_location);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_weather_location, "a file from before it: off");
        let on = Settings { dock_weather_location: true, ..Default::default() };
        let text = toml::to_string_pretty(&on).unwrap();
        assert!(Settings::parse_lenient(&text).unwrap().dock_weather_location);
        assert!(!Settings::parse_lenient("dock_weather_location = \"yes\"\n").unwrap().dock_weather_location, "a wrong value falls back to off");
        // and no coordinates are ever part of the settings file
        assert!(!text.to_lowercase().contains("latitude") && !text.to_lowercase().contains("longitude"));
    }

    /// The shadow under the icons is off by default and for a file from before it; a wrong value costs nothing.
    #[test]
    fn the_icon_shadow_is_off_unless_asked_for() {
        assert!(!Settings::default().dock_icon_shadow);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_icon_shadow, "a file from before it: off");
        let on = Settings { dock_icon_shadow: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&on).unwrap()).unwrap().dock_icon_shadow);
        assert!(!Settings::parse_lenient("dock_icon_shadow = \"yes\"\n").unwrap().dock_icon_shadow, "a wrong value falls back to off");
    }

    #[test]
    fn the_dock_opens_our_own_start_unless_told_not_to() {
        assert!(Settings::default().dock_own_start);
        assert!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_own_start, "a file from before it: on");
        let off = Settings { dock_own_start: false, ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&off).unwrap()).unwrap();
        assert!(!back.dock_own_start);
        assert!(Settings::parse_lenient("dock_own_start = \"nein\"\n").unwrap().dock_own_start, "a wrong value falls back to the default");
    }

    #[test]
    fn the_dock_settings_round_trip() {
        use super::DockPosition;
        assert_eq!(Settings::default().dock_position, DockPosition::Bottom);
        assert!(Settings::default().dock_start_icon.is_empty());
        assert!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_start_icon.is_empty());
        let s = Settings { dock_enabled: true, dock_reserve: false, dock_show_task_manager: true, dock_window_titles: true, dock_bar_app_theme: true, dock_position: DockPosition::Right, dock_weather_city: "Erzincan".into(), dock_start_icon: "custom-start.png".into(), ..Default::default() };
        let text = toml::to_string_pretty(&s).unwrap();
        let back = Settings::parse_lenient(&text).unwrap();
        assert!(back.dock_enabled);
        assert!(!back.dock_reserve);
        assert!(back.dock_show_task_manager);
        assert!(!Settings::default().dock_show_task_manager);
        assert!(back.dock_window_titles);
        assert!(back.dock_bar_app_theme);
        assert_eq!(back.dock_weather_city, "Erzincan");
        assert_eq!(back.dock_start_icon, "custom-start.png");
        assert_eq!(back.dock_position, DockPosition::Right);
        assert_eq!(back.dock_position.edge(), rf_win::dock::layout::DockEdge::Right);
        assert_eq!(Settings::default().dock_maximized_backdrop, super::DockMaximizedBackdrop::Off);
        assert!(!Settings::default().dock_backdrop_always);
        assert!(!super::DockMaximizedBackdrop::Off.is_on());
        assert!(!super::DockMaximizedBackdrop::Off.needs_maximized_watch(false, false));
        assert!(!super::DockMaximizedBackdrop::Off.needs_maximized_watch(true, false));
        assert!(!super::DockMaximizedBackdrop::Off.needs_maximized_watch(true, true));
        for mode in [
            super::DockMaximizedBackdrop::MergeBar,
            super::DockMaximizedBackdrop::Blur,
            super::DockMaximizedBackdrop::Solid,
        ] {
            assert!(mode.is_on());
            assert!(mode.needs_maximized_watch(false, false));
            assert!(!mode.needs_maximized_watch(true, false));
            assert!(mode.needs_maximized_watch(true, true), "stepping the bar back needs the maximised state even with the bar always on");
            for always in [false, true] {
                let m = Settings { dock_maximized_backdrop: mode, dock_backdrop_always: always, ..Default::default() };
                let back_m = Settings::parse_lenient(&toml::to_string_pretty(&m).unwrap()).unwrap();
                assert_eq!(back_m.dock_maximized_backdrop, mode);
                assert_eq!(back_m.dock_backdrop_always, always);
            }
        }
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_backdrop_always);
        assert!(!Settings::parse_lenient("dock_backdrop_always = \"yes\"\n").unwrap().dock_backdrop_always);
        let removed = Settings::parse_lenient("dock_maximized_backdrop = \"always_bar\"\nshow_hidden = true\n").unwrap();
        assert_eq!(removed.dock_maximized_backdrop, super::DockMaximizedBackdrop::Off);
        assert!(removed.show_hidden);
    }

    #[test]
    fn one_or_many_calendar_addresses_load_and_round_trip() {
        assert!(Settings::default().dock_calendar_url.is_empty());
        let old = Settings::parse_lenient("dock_calendar_url = \"https://a.example/a.ics\"\n").unwrap();
        assert_eq!(old.dock_calendar_url, "https://a.example/a.ics", "an address saved before several feeds stays as it was");
        let many = "https://a.example/a.ics\nhttps://b.example/b.ics\n";
        let s = Settings { dock_calendar_url: many.into(), ..Default::default() };
        let back = Settings::parse_lenient(&toml::to_string_pretty(&s).unwrap()).unwrap();
        assert_eq!(back.dock_calendar_url, many);
    }

    #[test]
    fn dock_backdrop_always_activates_merge_bar_and_blocks_off() {
        use super::DockMaximizedBackdrop::{Blur, MergeBar, Off, Solid};

        assert!(Off.allowed_when_always(false));
        assert!(!Off.allowed_when_always(true));
        for mode in [MergeBar, Blur, Solid] {
            assert!(mode.allowed_when_always(false));
            assert!(mode.allowed_when_always(true));
        }

        let mut s = Settings::default();
        assert_eq!((s.dock_maximized_backdrop, s.dock_backdrop_always), (Off, false));
        s.set_dock_backdrop_always(true);
        assert_eq!((s.dock_maximized_backdrop, s.dock_backdrop_always), (MergeBar, true));

        for mode in [Blur, Solid] {
            let mut s = Settings { dock_maximized_backdrop: mode, dock_backdrop_always: false, ..Default::default() };
            s.set_dock_backdrop_always(true);
            assert_eq!((s.dock_maximized_backdrop, s.dock_backdrop_always), (mode, true));
            s.set_dock_backdrop_always(false);
            assert_eq!((s.dock_maximized_backdrop, s.dock_backdrop_always), (mode, false));
        }

        let mut s = Settings { dock_maximized_backdrop: MergeBar, dock_backdrop_always: true, ..Default::default() };
        s.set_dock_maximized_backdrop(Off);
        assert_eq!(s.dock_maximized_backdrop, MergeBar);
        for mode in [Blur, Solid, MergeBar] {
            s.set_dock_maximized_backdrop(mode);
            assert_eq!(s.dock_maximized_backdrop, mode);
        }
        s.set_dock_backdrop_always(false);
        assert_eq!(s.dock_maximized_backdrop, MergeBar);
        s.set_dock_maximized_backdrop(Off);
        assert_eq!(s.dock_maximized_backdrop, Off);
    }

    #[test]
    fn the_magnification_is_full_by_default_and_round_trips() {
        use super::DockMagnify;
        use rf_win::dock::magnify::Strength;
        assert_eq!(Settings::default().dock_magnify, DockMagnify::Full);
        // the user's own programs for a kind of file: none at first, and a list comes back from the file as it was written
        assert!(Settings::default().open_rules.is_empty());
        // the accent: Windows' own until the user writes a colour, and a text that is no colour is none
        assert!(Settings::default().accent_color.is_empty());
        assert_eq!(Settings::parse_lenient("accent_color = '#F7630C'\n").unwrap().accent_color, "#F7630C");
        assert_eq!(rf_win::accent::parse_hex(&Settings::parse_lenient("accent_color = 'turuncu'\n").unwrap().accent_color), None);
        let rule = rf_core::openrules::OpenRule { exts: vec!["dll".into(), "sys".into()], programs: vec![r"C:\Araçlar\dnSpy.exe".into()], double_click: false };
        let text = toml::to_string_pretty(&Settings { open_rules: vec![rule.clone()], ..Default::default() }).unwrap();
        assert!(text.contains("[[open_rules]]"), "{text}");
        assert_eq!(Settings::parse_lenient(&text).unwrap().open_rules, vec![rule]);
        let by_hand = Settings::parse_lenient("[[open_rules]]\nexts = [\"js\"]\nprograms = ['C:\\x.exe']\n").unwrap();
        assert!(by_hand.open_rules[0].double_click, "a list written by hand without the switch opens on a double click");
        // the wheel over an icon: on, also for a file from before, and it can be switched off
        assert!(Settings::default().dock_scroll_volume);
        assert!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_scroll_volume);
        assert!(!Settings::parse_lenient("dock_scroll_volume = false\n").unwrap().dock_scroll_volume);
        // the wheel turns the overall volume instead: off for a new install and for a file from before, and on when written (issue 3604)
        assert!(!Settings::default().dock_scroll_volume_overall);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_scroll_volume_overall);
        assert!(Settings::parse_lenient("dock_scroll_volume_overall = true\n").unwrap().dock_scroll_volume_overall);
        // the wheel's step: each volume's own (0) for a new install and for a file from before, and the one written when there is one
        assert_eq!(Settings::default().dock_scroll_volume_step, 0);
        assert_eq!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_scroll_volume_step, 0);
        assert_eq!(Settings::parse_lenient("dock_scroll_volume_step = 1\n").unwrap().dock_scroll_volume_step, 1);
        assert_eq!(Settings::parse_lenient("theme = \"dark\"\n").unwrap().dock_magnify, DockMagnify::Full, "a file from before has none: the default");
        // "highlight": the icons keep their size (no magnification) and the one under the pointer gets a plate, as on Windows' taskbar
        for (m, s, name) in [(DockMagnify::Off, Strength::Off, "off"), (DockMagnify::Highlight, Strength::Off, "highlight"), (DockMagnify::Subtle, Strength::Subtle, "subtle"), (DockMagnify::Full, Strength::Full, "full")] {
            assert_eq!(m.strength(), s);
            assert_eq!(m.highlights(), m == DockMagnify::Highlight);
            let text = toml::to_string_pretty(&Settings { dock_magnify: m, ..Default::default() }).unwrap();
            assert!(text.contains(&format!("dock_magnify = \"{name}\"")), "{text}");
            assert_eq!(Settings::parse_lenient(&text).unwrap().dock_magnify, m);
        }
        // a value this version does not know falls back to the default, the rest of the file is kept
        let s = Settings::parse_lenient("dock_magnify = \"huge\"\nshow_hidden = true\n").unwrap();
        assert_eq!(s.dock_magnify, DockMagnify::Full);
        assert!(s.show_hidden);
    }

    #[test]
    fn performance_mode_shows_a_plate_instead_of_magnifying() {
        use super::DockMagnify::{self, Full, Highlight, Off, Subtle};
        let hover = |dock_magnify: DockMagnify, dock_performance| Settings { dock_magnify, dock_performance, ..Default::default() }.dock_hover();
        for (chosen, in_performance) in [(Off, Off), (Highlight, Highlight), (Subtle, Highlight), (Full, Highlight)] {
            assert_eq!(hover(chosen, false), chosen);
            assert_eq!(hover(chosen, true), in_performance);
        }
    }

    #[test]
    fn a_wrong_dock_value_falls_back_without_costing_the_other_settings() {
        let s = Settings::parse_lenient("dock_enabled = \"evet\"\ndock_reserve = false\nshow_hidden = true\n").unwrap();
        assert!(!s.dock_enabled);
        assert!(!s.dock_reserve);
        assert!(s.show_hidden);
    }

    /// The round of Tab over the tab bar, the tree and the panes changes what Tab does: off until the user turns it on.
    #[test]
    fn tab_focus_cycle_defaults_off_and_round_trips() {
        assert!(!Settings::default().tab_focus_cycle);
        let older = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert!(!older.tab_focus_cycle);
        let custom = Settings { tab_focus_cycle: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().tab_focus_cycle);
    }

    #[test]
    fn backspace_defaults_to_history_and_parent_mode_round_trips() {
        assert!(!Settings::default().backspace_to_parent);
        let older = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(!older.backspace_to_parent);

        let custom = Settings { backspace_to_parent: true, ..Default::default() };
        let text = toml::to_string_pretty(&custom).unwrap();
        assert!(Settings::parse_lenient(&text).unwrap().backspace_to_parent);
    }

    /// Opening Home instead of This PC is the default (also for a settings file written before the switch existed), and a user
    /// who turned it off keeps This PC.
    #[test]
    fn this_pc_opens_home_defaults_on_and_round_trips() {
        assert!(Settings::default().this_pc_opens_home);
        let older = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(older.this_pc_opens_home);
        let custom = Settings { this_pc_opens_home: false, ..Default::default() };
        assert!(!Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().this_pc_opens_home);
    }

    /// The panes' own Back and Up buttons are a new way of the strip: off until the user turns them on, and kept once on.
    #[test]
    fn pane_nav_buttons_default_off_and_round_trip() {
        assert!(!Settings::default().pane_nav_buttons);
        let older = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(!older.pane_nav_buttons);
        let custom = Settings { pane_nav_buttons: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().pane_nav_buttons);
    }

    /// The ".." row is a new way of the list: off until the user turns it on, and kept once on.
    #[test]
    fn parent_row_defaults_off_and_round_trips() {
        assert!(!Settings::default().parent_row);
        let older = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert!(!older.parent_row);
        let custom = Settings { parent_row: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().parent_row);
    }

    #[test]
    fn ctrl_number_tab_settings_default_on_and_round_trip() {
        let d = Settings::default();
        assert!(d.ctrl_number_tabs);
        assert!(d.ctrl_9_last_tab);

        let older = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(older.ctrl_number_tabs);
        assert!(older.ctrl_9_last_tab);

        let custom = Settings { ctrl_number_tabs: false, ctrl_9_last_tab: false, ..Default::default() };
        let text = toml::to_string_pretty(&custom).unwrap();
        let parsed = Settings::parse_lenient(&text).unwrap();
        assert!(!parsed.ctrl_number_tabs);
        assert!(!parsed.ctrl_9_last_tab);
    }

    /// Total Commander's keys change what F5 and F6 do: off until the user turns them on, and kept once on.
    #[test]
    fn reuse_window_on_launch_default_off_and_round_trips() {
        assert!(!Settings::default().reuse_window_on_launch);
        let older = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(!older.reuse_window_on_launch);
        let custom = Settings { reuse_window_on_launch: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().reuse_window_on_launch);
    }
    fn tc_confirm_ops_default_off_and_round_trips() {
        assert!(!Settings::default().tc_confirm_ops);
        let older = Settings::parse_lenient("theme = \"dark\"\n").unwrap();
        assert!(!older.tc_confirm_ops);
        let custom = Settings { tc_confirm_ops: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().tc_confirm_ops);
    }

    #[test]
    fn tc_arrows_unmark_default_off_and_round_trip() {
        assert!(!Settings::default().tc_arrows_unmark);
        assert!(!Settings::parse_lenient("tc_keys = true\n").unwrap().tc_arrows_unmark);
        let custom = Settings { tc_arrows_unmark: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().tc_arrows_unmark);
    }

    #[test]
    fn tc_keys_default_off_and_round_trip() {
        assert!(!Settings::default().tc_keys);
        let older = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert!(!older.tc_keys);
        let custom = Settings { tc_keys: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().tc_keys);
    }

    #[test]
    fn vertical_tabs_default_off_and_round_trip() {
        assert!(!Settings::default().vertical_tabs);
        assert_eq!(Settings::default().vertical_tabs_width, 200.0);
        assert!(!Settings::default().vertical_tabs_collapsed);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().vertical_tabs);

        let custom = Settings { vertical_tabs: true, vertical_tabs_width: 240.0, vertical_tabs_collapsed: true, ..Default::default() };
        let text = toml::to_string_pretty(&custom).unwrap();
        let parsed = Settings::parse_lenient(&text).unwrap();
        assert!(parsed.vertical_tabs);
        assert_eq!(parsed.vertical_tabs_width, 240.0);
        assert!(parsed.vertical_tabs_collapsed);
    }

    /// The card under a dual-pane tab is a new way of the tab bar: off until the user turns it on, and kept once on.
    #[test]
    fn dual_pane_tab_card_defaults_off_and_round_trips() {
        assert!(!Settings::default().dual_pane_tab_card);
        let older = Settings::parse_lenient("theme = \"dark\"
").unwrap();
        assert!(!older.dual_pane_tab_card);
        let custom = Settings { dual_pane_tab_card: true, ..Default::default() };
        assert!(Settings::parse_lenient(&toml::to_string_pretty(&custom).unwrap()).unwrap().dual_pane_tab_card);
    }

    #[test]
    fn glass_availability_only_depends_on_the_no_backdrop_override() {
        assert!(super::glass_available_for(false));
        assert!(!super::glass_available_for(true));
    }

    #[test]
    fn hide_shortcut_extensions_defaults_off_and_round_trips() {
        assert!(!Settings::default().hide_shortcut_extensions);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().hide_shortcut_extensions);
        let custom = Settings { hide_shortcut_extensions: true, ..Default::default() };
        let text = toml::to_string_pretty(&custom).unwrap();
        assert!(Settings::parse_lenient(&text).unwrap().hide_shortcut_extensions);
    }

    #[test]
    fn middle_click_up_defaults_off_and_round_trips() {
        assert!(!Settings::default().middle_click_up);
        assert!(!Settings::parse_lenient("theme = \"dark\"\n").unwrap().middle_click_up);
        let custom = Settings { middle_click_up: true, ..Default::default() };
        let text = toml::to_string_pretty(&custom).unwrap();
        assert!(Settings::parse_lenient(&text).unwrap().middle_click_up);
    }
}

#[cfg(test)]
mod hidden_recent_tests {
    use super::HiddenRecent;

    #[test]
    fn a_removal_hides_the_same_path_until_it_is_used_again() {
        let h = HiddenRecent { path: r"C:\a.txt".into(), used_ms: 100 };
        assert!(h.hides(r"c:\A.TXT", 100), "paths compare without case");
        assert!(h.hides(r"C:\a.txt", 90), "an older use is the one removed");
        assert!(!h.hides(r"C:\a.txt", 110), "used again later: shown again");
        assert!(!h.hides(r"C:\b.txt", 100), "another path");
    }

    /// A file that is valid as a whole takes one deserialization; one bad key must still cost only that key.
    #[test]
    fn whole_file_fast_path_agrees_with_the_key_by_key_loop() {
        use super::Settings;
        let mut s = Settings::default();
        s.show_hidden = true;
        s.dismissed_update = Some("9.9.9".into());
        let good = toml::to_string_pretty(&s).unwrap();
        let fast = Settings::parse_lenient(&good).unwrap();
        assert_eq!(toml::to_string_pretty(&fast).unwrap(), good);
        // the same file with one wrong value: that key falls back, every other one is kept
        let bad = good.lines().map(|l| if l.starts_with("theme = ") { "theme = \"mor\"" } else { l }).collect::<Vec<_>>().join("\n");
        assert!(bad != good, "the test file really has a theme line to spoil");
        let slow = Settings::parse_lenient(&bad).unwrap();
        assert!(slow.show_hidden && slow.dismissed_update.as_deref() == Some("9.9.9"));
    }

    /// Measurement for the perf review (finding 3): `cargo test -p rf-app --lib settings_parse_timing --release -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn settings_parse_timing() {
        use super::Settings;
        let good = toml::to_string_pretty(&Settings::default()).unwrap();
        let keys = good.lines().filter(|l| l.contains(" = ")).count();
        let t = std::time::Instant::now();
        for _ in 0..20 {
            Settings::parse_lenient(&good).unwrap();
        }
        let fast = t.elapsed() / 20;
        // a duplicate-free bad key forces the old key-by-key loop
        let bad = good.lines().map(|l| if l.starts_with("theme = ") { "theme = \"mor\"" } else { l }).collect::<Vec<_>>().join("\n");
        let t = std::time::Instant::now();
        for _ in 0..20 {
            Settings::parse_lenient(&bad).unwrap();
        }
        let slow = t.elapsed() / 20;
        let table: toml::Table = toml::from_str(&good).unwrap();
        let t = std::time::Instant::now();
        let whole_ok = <Settings as serde::Deserialize>::deserialize(toml::Value::Table(table.clone())).is_ok();
        eprintln!("top-level keys {}, whole deserialize ok={whole_ok} in {:?}", table.len(), t.elapsed());
        eprintln!("settings lines ~{keys}: whole-file parse {fast:?}, key-by-key parse {slow:?}");
    }
}
