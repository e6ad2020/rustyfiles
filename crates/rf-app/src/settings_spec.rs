//! The settings registry of the redesign (notes/settings-redesign/design.md, section 4.1): what every setting is and where it
//! lives, as data the pages, the search, the resets and the tests can all read, so they stop drifting apart.
//!
//! It is built step by step (design 5.1). This first step holds the placement table only: every field of `struct Settings` with
//! the page that becomes its one home in the new layout and what it is there (design section 1, as data). No page reads it yet;
//! the test below holds it against the struct, so a new field fails until it is placed, and against the reset lists of
//! `settings_reset`, so a field cannot be bookkeeping in one place and a setting in another.
//!
//! It also holds what a row needs before it does anything and how a row that does nothing is drawn (design 4.5). They were the
//! Dock page's own and moved here unchanged (step M1), so every page can use them as it moves onto the registry.

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, ClipboardItem, Div, ElementId, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, SharedString, StatefulInteractiveElement as _, Styled, Window, div, px,
};
use rf_ui::{FluentBuilder as _, h_flex};

use crate::settings::Settings;
use crate::settings_view::switch;
use crate::t;
use crate::theme::Palette;

/// The pages of the new layout (design section 1, "Categories and pages"), in the order of the left list. The old
/// `settings_nav::Sub` keeps drawing the window until each page moves over (design 5.1).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Page {
    Overview,
    WindowsExplorer,
    WindowsStartup,
    WindowsDialogs,
    AppearanceTheme,
    AppearanceGlass,
    AppearanceText,
    AppearanceWindow,
    AppearanceBars,
    AppearanceSidebar,
    AppearanceHome,
    AppearanceDecorations,
    Dock,
    DockLook,
    DockStart,
    DockApps,
    DockTray,
    DockAltTab,
    DockDesktop,
    FilesView,
    FilesLayout,
    FilesBehaviour,
    FilesDelete,
    FilesCopy,
    FilesArchives,
    FilesSizes,
    FilesTags,
    FilesAliases,
    FilesTypes,
    TabsOpening,
    Tabs,
    DualPane,
    ContextMenu,
    PreviewPane,
    DirectLook,
    DirectLookContent,
    HyperSearch,
    SearchFiles,
    Shortcuts,
    ShortcutsGlobal,
    Mouse,
    HyperMouse,
    AddonStore,
    AddonHyperDownload,
    AddonHyperTask,
    AddonInalterm,
    AddonHypersnip,
    AddonHyperdrive,
    Ferry,
    Organizer,
    Language,
    Updates,
    Backup,
    Performance,
    Permissions,
    Tools,
    Diagnostics,
    Privacy,
    About,
    Help,
}

#[cfg_attr(not(test), allow(dead_code))]
impl Page {
    pub(crate) const ALL: [Page; 60] = [
        Page::Overview,
        Page::WindowsExplorer, Page::WindowsStartup, Page::WindowsDialogs,
        Page::AppearanceTheme, Page::AppearanceGlass, Page::AppearanceText, Page::AppearanceWindow, Page::AppearanceBars,
        Page::AppearanceSidebar, Page::AppearanceHome, Page::AppearanceDecorations,
        Page::Dock, Page::DockLook, Page::DockStart, Page::DockApps, Page::DockTray, Page::DockAltTab, Page::DockDesktop,
        Page::FilesView, Page::FilesLayout, Page::FilesBehaviour, Page::FilesDelete, Page::FilesCopy, Page::FilesArchives,
        Page::FilesSizes, Page::FilesTags, Page::FilesAliases, Page::FilesTypes,
        Page::TabsOpening, Page::Tabs, Page::DualPane,
        Page::ContextMenu,
        Page::PreviewPane, Page::DirectLook, Page::DirectLookContent,
        Page::HyperSearch, Page::SearchFiles,
        Page::Shortcuts, Page::ShortcutsGlobal, Page::Mouse, Page::HyperMouse,
        Page::AddonStore, Page::AddonHyperDownload, Page::AddonHyperTask, Page::AddonInalterm, Page::AddonHypersnip,
        Page::AddonHyperdrive, Page::Ferry, Page::Organizer,
        Page::Language, Page::Updates, Page::Backup, Page::Performance, Page::Permissions, Page::Tools, Page::Diagnostics,
        Page::Privacy,
        Page::About, Page::Help,
    ];

    /// The page's address, `category/page`, as `--settings=` and "Copy link" will take it (design 4.13). An add-on's page is
    /// under its id in `addons.json`.
    pub(crate) fn address(self) -> &'static str {
        match self {
            Page::Overview => "overview",
            Page::WindowsExplorer => "windows/explorer",
            Page::WindowsStartup => "windows/startup",
            Page::WindowsDialogs => "windows/dialogs",
            Page::AppearanceTheme => "appearance/theme",
            Page::AppearanceGlass => "appearance/glass",
            Page::AppearanceText => "appearance/text",
            Page::AppearanceWindow => "appearance/window",
            Page::AppearanceBars => "appearance/bars",
            Page::AppearanceSidebar => "appearance/sidebar",
            Page::AppearanceHome => "appearance/home",
            Page::AppearanceDecorations => "appearance/decorations",
            Page::Dock => "dock/dock",
            Page::DockLook => "dock/look",
            Page::DockStart => "dock/start",
            Page::DockApps => "dock/apps",
            Page::DockTray => "dock/tray",
            Page::DockAltTab => "dock/alttab",
            Page::DockDesktop => "dock/desktop",
            Page::FilesView => "files/view",
            Page::FilesLayout => "files/layout",
            Page::FilesBehaviour => "files/behaviour",
            Page::FilesDelete => "files/delete",
            Page::FilesCopy => "files/copy",
            Page::FilesArchives => "files/archives",
            Page::FilesSizes => "files/sizes",
            Page::FilesTags => "files/tags",
            Page::FilesAliases => "files/aliases",
            Page::FilesTypes => "files/filetypes",
            Page::TabsOpening => "tabs/opening",
            Page::Tabs => "tabs/tabs",
            Page::DualPane => "tabs/dualpane",
            Page::ContextMenu => "contextmenu",
            Page::PreviewPane => "preview/pane",
            Page::DirectLook => "preview/directlook",
            Page::DirectLookContent => "preview/content",
            Page::HyperSearch => "search/hypersearch",
            Page::SearchFiles => "search/files",
            Page::Shortcuts => "input/shortcuts",
            Page::ShortcutsGlobal => "input/global",
            Page::Mouse => "input/mouse",
            Page::HyperMouse => "input/hypermouse",
            Page::AddonStore => "addons/store",
            Page::AddonHyperDownload => "addons/hyperdownload",
            Page::AddonHyperTask => "addons/hypertask",
            Page::AddonInalterm => "addons/inalterm",
            Page::AddonHypersnip => "addons/hypersnip",
            Page::AddonHyperdrive => "addons/hyperdrive",
            Page::Ferry => "addons/ferry",
            Page::Organizer => "addons/organizer",
            Page::Language => "system/language",
            Page::Updates => "system/updates",
            Page::Backup => "system/backup",
            Page::Performance => "system/performance",
            Page::Permissions => "system/permissions",
            Page::Tools => "system/tools",
            Page::Diagnostics => "system/diagnostics",
            Page::Privacy => "system/privacy",
            Page::About => "about/about",
            Page::Help => "about/help",
        }
    }
}

/// What a field is on its page (design 1.0).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// The page's one master switch at the top (Use the rustyfiles Dock, DirectLook, HyperSearch, Alt+Tab, the desktop, Ferry):
    /// the other rows need it through `Needs`, it is nobody's parent.
    Hero,
    /// A row of its own on the page (with or without children under it).
    Top,
    /// A row inside its parent's expander.
    Child,
    /// No control: state that the sidebar, a dialog, a bar's own menu or a migration sets, kept with the page that owns it so the
    /// page's reset reaches it (the "(no control)" rows of section 1).
    State,
    /// Not a setting: the run's bookkeeping and the window placement (design 1.14). No page, never reset: in
    /// `settings_reset::KEEP_ALWAYS` or `KEEP_PRIVATE`.
    Bookkeeping,
}

/// One field of `Settings` and its home.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    pub field: &'static str,
    /// The page that is the field's one home; `None` only for [`Role::Bookkeeping`].
    pub page: Option<Page>,
    pub role: Role,
}

#[cfg_attr(not(test), allow(dead_code))]
const fn p(field: &'static str, page: Option<Page>, role: Role) -> Place {
    Place { field, page, role }
}

/// Every field of `struct Settings` once, with its home (design section 1, in its order; 479 fields on cfde774c6).
///
/// A field drawn as several rows (the sidebar's and Home's sections, the list's columns, the right-click menu's commands, the
/// toolbar's buttons) is one entry here: the rows are entries of that one field, and the field takes the role of its first row.
/// A row over several fields (the Dock style, the size format, the sidebar row height) gives each of its fields the same place.
/// A field that is private (`settings_reset::KEEP_PRIVATE`) still has the page it is shown or set on.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const PLACEMENT: &[Place] = {
    use Page::*;
    use Role::*;
    &[
    // 1.1 windows/explorer
    p("catch_explorer_windows", Some(WindowsExplorer), Child),
    // 1.1 windows/startup
    p("run_in_background", Some(WindowsStartup), Top),
    p("hide_tray_icon", Some(WindowsStartup), Child),
    // 1.1 windows/dialogs
    p("picker_see_through", Some(WindowsDialogs), Child),
    p("picker_sidebar_rail", Some(WindowsDialogs), Child),
    p("dialog_placement", Some(WindowsDialogs), Child),
    p("dialog_auto_jump", Some(WindowsDialogs), Child),
    p("dialog_folders", Some(WindowsDialogs), Child),
    p("dialog_windows_apps", Some(WindowsDialogs), Top),
    p("dialog_last_folders", Some(WindowsDialogs), State),
    p("picker_preview_open", Some(WindowsDialogs), State),
    p("picker_size", Some(WindowsDialogs), State),
    p("picker_search_everywhere", Some(WindowsDialogs), State),
    // 1.2 appearance/theme
    p("theme", Some(AppearanceTheme), Top),
    p("accent_color", Some(AppearanceTheme), Top),
    p("accent_active_tab", Some(AppearanceTheme), Child),
    p("accent_address_bar", Some(AppearanceTheme), Child),
    p("accent_commandbar", Some(AppearanceTheme), Child),
    p("toolbar_accent_icons", Some(AppearanceTheme), Child),
    p("tint", Some(AppearanceTheme), Top),
    p("background_image", Some(AppearanceTheme), Top),
    p("background_opacity", Some(AppearanceTheme), Child),
    p("icon_theme", Some(AppearanceTheme), Top),
    p("icon_theme_pack", Some(AppearanceTheme), Top),
    p("app_icon", Some(AppearanceTheme), Top),
    p("theme_folder", Some(AppearanceTheme), Top),
    p("file_type_colors", Some(AppearanceTheme), Top),
    p("before_bundle", Some(AppearanceTheme), State),
    // 1.2 appearance/glass
    p("backdrop", Some(AppearanceGlass), Top),
    p("solid_cleartype", Some(AppearanceGlass), Child),
    p("menu_material", Some(AppearanceGlass), Top),
    p("hg_frost", Some(AppearanceGlass), Child),
    p("hg_tint", Some(AppearanceGlass), Child),
    p("hg_refraction", Some(AppearanceGlass), Child),
    p("hg_saturation", Some(AppearanceGlass), Child),
    p("hg_surface", Some(AppearanceGlass), Child),
    p("hg_flat_maximized", Some(AppearanceGlass), Child),
    p("hg_freeze_behind", Some(AppearanceGlass), Child),
    p("dock_opaque", Some(AppearanceGlass), Top),
    p("dock_opacity", Some(AppearanceGlass), Top),
    p("dock_adaptive_tone", Some(AppearanceGlass), Top),
    p("dock_icon_shadow", Some(AppearanceGlass), Top),
    p("dock_performance", Some(AppearanceGlass), Top),
    // 1.2 appearance/text
    p("font", Some(AppearanceText), Top),
    p("text_percent", Some(AppearanceText), Top),
    p("sidebar_text_percent", Some(AppearanceText), Top),
    p("compact_window", Some(AppearanceText), Top),
    p("sidebar_compact", Some(AppearanceText), Top),
    p("sidebar_medium", Some(AppearanceText), Top),
    p("sidebar_extra_compact", Some(AppearanceText), Top),
    // 1.2 appearance/window
    p("windows_file_explorer_theme", Some(AppearanceWindow), Top),
    p("explorer_metrics", Some(AppearanceWindow), Child),
    p("compact_menus", Some(AppearanceWindow), Child),
    p("commandbar_over_list", Some(AppearanceWindow), Child),
    p("animations", Some(AppearanceWindow), Top),
    p("selection_fade_ms", Some(AppearanceWindow), Top),
    p("folder_animations", Some(AppearanceWindow), Child),
    p("show_scrollbar", Some(AppearanceWindow), Top),
    p("scrollbar_always", Some(AppearanceWindow), Child),
    p("show_statusbar", Some(AppearanceWindow), Top),
    p("statusbar_media_duration", Some(AppearanceWindow), Child),
    p("show_perf_info", Some(AppearanceWindow), Child),
    p("sidebar_windows_icons", Some(AppearanceWindow), Top),
    p("toolbar_windows_icons", Some(AppearanceWindow), Top),
    p("menu_windows_icons", Some(AppearanceWindow), Top),
    // 1.2 appearance/bars
    p("show_toolbar", Some(AppearanceBars), Top),
    p("command_bar_height", Some(AppearanceBars), Child),
    p("commandbar_on_home", Some(AppearanceBars), Child),
    p("commandbar_on_home_explorer_look", Some(AppearanceBars), Child),
    p("toolbar_icon_size", Some(AppearanceBars), Child),
    p("toolbar_hidden", Some(AppearanceBars), Top),
    p("toolbar_extra", Some(AppearanceBars), Top),
    p("toolbar_order", Some(AppearanceBars), Top),
    p("toolbar_right_order", Some(AppearanceBars), Top),
    p("toolbar_look", Some(AppearanceBars), Top),
    p("toolbar_commands", Some(AppearanceBars), Child),
    p("address_commands", Some(AppearanceBars), Top),
    p("address_real_names", Some(AppearanceBars), Top),
    p("drive_menu_on_path_click", Some(AppearanceBars), Top),
    p("bookmarks_bar", Some(AppearanceBars), Top),
    p("bookmarks_live_drag", Some(AppearanceBars), Child),
    p("bookmarks_bar_tab_height", Some(AppearanceBars), State),
    // 1.2 appearance/sidebar
    p("sidebar_rail", Some(AppearanceSidebar), Top),
    p("sidebar_user_folders", Some(AppearanceSidebar), Top),
    p("sidebar_recent", Some(AppearanceSidebar), Top),
    p("sidebar_groups_on", Some(AppearanceSidebar), Top),
    p("sidebar_groups", Some(AppearanceSidebar), State),
    p("projects_on", Some(AppearanceSidebar), Top),
    p("projects", Some(AppearanceSidebar), State),
    p("project_open", Some(AppearanceSidebar), State),
    p("projects_outside_pinned", Some(AppearanceSidebar), State),
    p("projects_outside_groups", Some(AppearanceSidebar), State),
    p("sidebar_hidden", Some(AppearanceSidebar), Top),
    p("sidebar_drive_bars", Some(AppearanceSidebar), Child),
    p("sidebar_drive_space", Some(AppearanceSidebar), Child),
    p("sidebar_drive_free", Some(AppearanceSidebar), Child),
    p("hidden_drives", Some(AppearanceSidebar), Child),
    p("hidden_places", Some(AppearanceSidebar), Child),
    p("drive_places", Some(AppearanceSidebar), State),
    p("drive_place_icons", Some(AppearanceSidebar), State),
    p("show_libraries", Some(AppearanceSidebar), Top),
    p("sidebar_network_drives_apart", Some(AppearanceSidebar), Child),
    p("sidebar_recycle_place", Some(AppearanceSidebar), Child),
    p("sidebar_bin_in_list", Some(AppearanceSidebar), State),
    p("sidebar_tree", Some(AppearanceSidebar), Top),
    p("sidebar_tree_follow", Some(AppearanceSidebar), Child),
    p("sidebar_open", Some(AppearanceSidebar), State),
    p("sidebar_width", Some(AppearanceSidebar), State),
    p("explorer_sidebar_width", Some(AppearanceSidebar), State),
    p("pinned", Some(AppearanceSidebar), State),
    p("recycle_pin_position", Some(AppearanceSidebar), State),
    p("sidebar_folded", Some(AppearanceSidebar), State),
    // 1.2 appearance/home
    p("home_hidden", Some(AppearanceHome), Top),
    p("home_split_drives", Some(AppearanceHome), Child),
    p("home_as_this_pc", Some(AppearanceHome), Top),
    p("home_drives_list", Some(AppearanceHome), Child),
    p("recent_arrivals", Some(AppearanceHome), Child),
    p("recent_hidden", Some(AppearanceHome), State),
    p("recent_removed", Some(AppearanceHome), State),
    p("recent_cleared_ms", Some(AppearanceHome), State),
    // 1.2 appearance/decorations
    p("seasonal_decor", Some(AppearanceDecorations), Top),
    p("seasonal_decor_no_dock", Some(AppearanceDecorations), Child),
    p("seasonal_desktop_snow", Some(AppearanceDecorations), Top),
    p("seasonal_snow_amount", Some(AppearanceDecorations), Child),
    p("seasonal_snow_density", Some(AppearanceDecorations), Child),
    p("seasonal_snow_size", Some(AppearanceDecorations), Child),
    p("seasonal_snow_speed", Some(AppearanceDecorations), Child),
    p("seasonal_snow_sway", Some(AppearanceDecorations), Child),
    // 1.3 dock/dock
    p("dock_enabled", Some(Dock), Hero),
    p("dock_size", Some(Dock), Top),
    p("dock_side_same", Some(Dock), Child),
    p("dock_side_size", Some(Dock), Child),
    p("dock_other_same", Some(Dock), Child),
    p("dock_other_size", Some(Dock), Child),
    p("dock_side_tall", Some(Dock), Top),
    p("dock_position", Some(Dock), Top),
    p("dock_edge_gap", Some(Dock), Top),
    p("dock_all_monitors", Some(Dock), Top),
    p("dock_apps_where", Some(Dock), Child),
    p("dock_pins_main_only", Some(Dock), Child),
    p("dock_places_main_only", Some(Dock), Top),
    p("dock_autohide_search", Some(Dock), Child),
    p("dock_thin_when_idle", Some(DockLook), Child),
    p("dock_animation_speed", Some(DockLook), Top),
    p("dock_start_logo_round", Some(DockStart), Top),
    p("dock_leave_digits", Some(DockStart), Top),
    p("dock_start_main_only", Some(Dock), Child),
    p("dock_autohide", Some(Dock), Top),
    p("dock_autohide_windows", Some(Dock), Child),
    p("dock_autohide_delay", Some(Dock), Child),
    p("dock_autohide_slide", Some(Dock), Child),
    p("dock_reveal_delay", Some(Dock), Child),
    p("dock_reserve", Some(Dock), Top),
    p("dock_fullscreen_ignored_apps", Some(Dock), Top),
    p("shell_hide_taskbar", Some(Dock), Top),
    p("shell_taskbar_fully_hidden", Some(Dock), Child),
    p("dock_minimize_flight", Some(Dock), Child),
    p("dock_gap_menu", Some(Dock), Top),
    // 1.3 dock/look
    p("dock_backdrop_always", Some(DockLook), Top),
    p("dock_maximized_backdrop", Some(DockLook), Top),
    p("dock_bar_app_theme", Some(DockLook), Child),
    p("dock_window_titles", Some(DockLook), Child),
    p("dock_window_title_size", Some(DockLook), Child),
    p("dock_backdrop_hide_maximized", Some(DockLook), Child),
    p("dock_magnify", Some(DockLook), Top),
    p("dock_thin_when_maximized", Some(DockLook), Top),
    p("dock_keep_thin_on_hover", Some(DockLook), Child),
    p("dock_compact_when_thin", Some(DockLook), Child),
    p("dock_middle_low", Some(DockLook), Top),
    p("dock_corner_radius", Some(DockLook), Top),
    p("dock_labels", Some(DockLook), Top),
    p("dock_text_color", Some(DockLook), Top),
    p("dock_lively", Some(DockLook), Top),
    p("dock_start_grow", Some(DockLook), Top),
    p("dock_lock_icons", Some(DockLook), Top),
    // 1.3 dock/start
    p("dock_apps_left", Some(DockStart), Top),
    p("dock_left_centre", Some(DockStart), Top),
    p("dock_left_centre_space", Some(DockStart), Child),
    p("dock_own_start", Some(DockStart), Top),
    p("dock_start_icon", Some(DockStart), Child),
    p("dock_start_app_overview", Some(DockStart), Child),
    p("dock_start_recommended", Some(DockStart), Child),
    p("dock_start_size", Some(DockStart), Child),
    p("dock_power_skip_confirmation", Some(DockStart), Child),
    p("shell_win_key", Some(DockStart), Top),
    p("dock_win_search", Some(DockStart), Child),
    p("dock_search", Some(DockStart), Top),
    p("dock_search_hypersearch", Some(DockStart), Child),
    p("dock_weather_city", Some(DockStart), Top),
    p("dock_weather_location", Some(DockStart), Child),
    // 1.3 dock/apps
    p("dock_hyperisland", Some(DockApps), Top),
    p("dock_hyperisland_lock_keys", Some(DockApps), Child),
    p("dock_hover_previews", Some(DockApps), Top),
    p("dock_preview_size", Some(DockApps), Child),
    p("dock_preview_near", Some(DockApps), Child),
    p("dock_preview_middle_close", Some(DockApps), Child),
    p("dock_app_menu", Some(DockApps), Top),
    p("dock_app_menu_hidden", Some(DockApps), Child),
    p("dock_middle_click_close", Some(DockApps), Top),
    p("dock_hyperisland_hide_music_fullscreen", Some(DockApps), Child),
    p("dock_scroll_volume_step", Some(DockApps), Top),
    p("dock_ignore_attention", Some(DockApps), Top),
    p("dock_all_desktops", Some(DockApps), Top),
    p("dock_cc_windows_button", Some(DockTray), Top),
    p("dock_calendar_weeks", Some(DockTray), Child),
    p("dock_scroll_volume", Some(DockApps), Top),
    p("dock_scroll_volume_overall", Some(DockApps), Top),
    p("dock_attention_bounce", Some(DockApps), Top),
    p("dock_app_badges", Some(DockApps), Top),
    p("dock_pins_left", Some(DockApps), Top),
    p("dock_running_divider", Some(DockApps), Top),
    p("dock_recent_apps", Some(DockApps), Top),
    p("dock_hide_recycle_bin", Some(DockApps), Top),
    p("dock_hide_downloads", Some(DockApps), Top),
    p("dock_hide_places", Some(DockApps), State),
    p("dock_show_task_manager", Some(DockApps), Top),
    p("dock_ignored_apps", Some(DockApps), Top),
    // 1.3 dock/tray
    p("shell_tray_host", Some(DockTray), Top),
    p("dock_tray_all_icons", Some(DockTray), Child),
    p("dock_tray_compact", Some(DockTray), Child),
    p("dock_tray_two_rows", Some(DockTray), Child),
    p("dock_status_order", Some(DockTray), Top),
    p("dock_status_hidden", Some(DockTray), Top),
    p("dock_show_desktop", Some(DockTray), Top),
    p("dock_own_control_centre", Some(DockTray), Top),
    p("dock_cc_hidden", Some(DockTray), Child),
    p("dock_monitor_brightness", Some(DockTray), Child),
    p("dock_volume_preview_sound", Some(DockTray), Child),
    p("dock_volume_mixer", Some(DockTray), Child),
    p("dock_volume_right_click_menu", Some(DockTray), Top),
    p("shell_volume_keys", Some(DockTray), Top),
    p("dock_own_calendar", Some(DockTray), Top),
    p("dock_calendar_url", Some(DockTray), Child),
    p("dock_clock_seconds", Some(DockTray), Top),
    p("dock_clock_hide_date", Some(DockTray), Top),
    p("dock_own_notifications", Some(DockTray), Top),
    p("dock_battery_level", Some(DockTray), Top),
    p("dock_battery_block", Some(DockTray), Child),
    p("dock_external_widgets", Some(DockTray), Top),
    p("dock_language_hint", Some(DockTray), Top),
    // 1.3 dock/alttab
    p("shell_own_switcher", Some(DockAltTab), Hero),
    p("dock_switcher_hover_selects", Some(DockAltTab), Top),
    p("dock_switcher_glass", Some(DockAltTab), Top),
    p("dock_switcher_leave_grave", Some(DockAltTab), Top),
    // 1.3 dock/desktop
    p("shell_desktop_cover", Some(DockDesktop), Hero),
    p("desktop_show_icons", Some(DockDesktop), Top),
    p("desktop_corner_radius", Some(DockDesktop), Top),
    p("desktop_live_wallpaper", Some(DockDesktop), Top),
    p("desktop_hide_arrows", Some(DockDesktop), Top),
    p("desktop_copy_windows", Some(DockDesktop), Top),
    p("desktop_icon_this_pc", Some(DockDesktop), Top),
    p("desktop_icon_user_files", Some(DockDesktop), Top),
    p("desktop_icon_network", Some(DockDesktop), Top),
    p("desktop_icon_recycle_bin", Some(DockDesktop), Top),
    p("desktop_icon_control_panel", Some(DockDesktop), Top),
    // 1.4 files/view
    p("show_extensions", Some(FilesView), Top),
    p("hide_shortcut_extensions", Some(FilesView), Child),
    p("hide_shortcut_arrows", Some(FilesView), Top),
    p("show_overlays", Some(FilesView), Top),
    p("show_checkboxes", Some(FilesView), Top),
    p("parent_row", Some(FilesView), Top),
    p("show_hidden", Some(FilesView), Top),
    p("show_system_files", Some(FilesView), Child),
    p("show_dot_files", Some(FilesView), Child),
    p("show_thumbnails", Some(FilesView), Top),
    p("list_thumbnails", Some(FilesView), Child),
    p("video_badge", Some(FilesView), Child),
    p("video_badge_corner", Some(FilesView), Child),
    p("tile_flip", Some(FilesView), Child),
    p("thumb_app_badge", Some(FilesView), Child),
    p("windows_placeholder_icons", Some(FilesView), Child),
    p("windows_preview_icons", Some(FilesView), Child),
    p("own_thumbnails", Some(FilesView), State),
    p("compact_items", Some(FilesView), Top),
    p("alternating_rows", Some(FilesView), Top),
    p("size_column_unit", Some(FilesView), Top),
    p("selection_accent", Some(FilesView), Top),
    p("scroll_past_end", Some(FilesView), Top),
    p("hide_folder_thumbnails", Some(FilesView), Child),
    p("tile_name_lines", Some(FilesView), Top),
    p("tile_size_line", Some(FilesView), Top),
    p("heatmap", Some(FilesView), Top),
    p("heatmap_style", Some(FilesView), Child),
    // 1.4 files/layout
    p("sync_layout", Some(FilesLayout), Top),
    p("default_view", Some(FilesLayout), Top),
    p("column_view_start_at_folder", Some(FilesLayout), Top),
    p("column_view_keep_open", Some(FilesLayout), Top),
    p("folders_follow_sort", Some(FilesLayout), Top),
    p("remember_folded_groups", Some(FilesLayout), Top),
    p("default_row_size", Some(FilesLayout), Top),
    p("default_grid_size", Some(FilesLayout), Top),
    p("default_sort", Some(FilesLayout), Top),
    p("default_sort_desc", Some(FilesLayout), Top),
    p("folders_first", Some(FilesLayout), Top),
    p("default_group", Some(FilesLayout), Top),
    p("files_first", Some(FilesLayout), State),
    p("default_sort_then", Some(FilesLayout), State),
    p("list_columns_first", Some(FilesLayout), State),
    p("list_item_width", Some(FilesLayout), State),
    p("columns", Some(FilesLayout), Child),
    // 1.4 files/behaviour
    p("single_click", Some(FilesBehaviour), Top),
    p("double_click_up", Some(FilesBehaviour), Top),
    p("middle_click_up", Some(FilesBehaviour), Top),
    p("ctrl_double_new_tab", Some(FilesBehaviour), Top),
    p("this_pc_opens_home", Some(FilesBehaviour), Top),
    p("item_hover_details", Some(FilesBehaviour), Top),
    p("type_to_filter", Some(FilesBehaviour), Top),
    p("type_to_search", Some(FilesBehaviour), Top),
    p("filter_arrow_navigation", Some(FilesBehaviour), Top),
    p("select_on_hover", Some(FilesBehaviour), Top),
    p("row_selection_box", Some(FilesBehaviour), Top),
    p("details_name_only", Some(FilesBehaviour), Top),
    p("select_previous_on_up", Some(FilesBehaviour), Top),
    // 1.4 files/delete
    p("delete_to_bin", Some(FilesDelete), Top),
    p("fast_recycle", Some(FilesDelete), Child),
    p("confirm_delete", Some(FilesDelete), Top),
    p("warn_extension_change", Some(FilesDelete), Top),
    p("fix_name_characters", Some(FilesDelete), Top),
    p("rename_several_in_place", Some(FilesDelete), Top),
    p("same_name_number", Some(FilesDelete), Top),
    p("rename_new_item", Some(FilesDelete), Top),
    p("rename_arrows", Some(FilesDelete), Top),
    // 1.4 files/copy
    p("plain_drag", Some(FilesCopy), Top),
    p("spring_folders", Some(FilesCopy), Top),
    p("paste_image_format", Some(FilesCopy), Top),
    p("fast_file_ops", Some(FilesCopy), Top),
    p("copy_disk_kinds", Some(FilesCopy), Child),
    p("wsl_drop_zone", Some(FilesCopy), Child),
    p("copy_verify", Some(FilesCopy), Child),
    p("conflict_primary", Some(FilesCopy), Top),
    p("copy_speed_limit", Some(FilesCopy), Child),
    p("copy_queue_one", Some(FilesCopy), Top),
    p("transfer_progress", Some(FilesCopy), Top),
    p("status_clear_hours", Some(FilesCopy), Top),
    p("notify_long_ops", Some(FilesCopy), Top),
    p("sound_long_ops", Some(FilesCopy), Top),
    // 1.4 files/archives
    p("browse_archives", Some(FilesArchives), Top),
    p("archives_open_in", Some(FilesArchives), Child),
    p("archive_remember_passwords", Some(FilesArchives), Top),
    p("quick_compress", Some(FilesArchives), Top),
    p("quick_extract", Some(FilesArchives), Top),
    p("open_after_extract", Some(FilesArchives), Top),
    p("extract_taken", Some(FilesArchives), Top),
    p("extract_on_open", Some(FilesArchives), Top),
    p("recycle_after_extract", Some(FilesArchives), Top),
    p("archive_choices", Some(FilesArchives), State),
    p("convert_defaults", Some(FilesArchives), State),
    // 1.4 files/sizes
    p("calculate_folder_sizes", Some(FilesSizes), Top),
    p("folder_sizes_on_network", Some(FilesSizes), Child),
    p("folder_size_on_disk", Some(FilesSizes), Child),
    p("folder_size_on_hover", Some(FilesSizes), Top),
    p("preview_folder_size_on_request", Some(FilesSizes), Top),
    p("folder_sizes_everything", Some(FilesSizes), Top),
    p("duplicates_min_mb", Some(FilesSizes), Top),
    p("folder_sizes_button", Some(FilesSizes), Top),
    p("disk_list_width", None, Bookkeeping),
    // 1.4 files/aliases
    p("folder_aliases", Some(FilesAliases), Top),
    // 1.4 files/filetypes
    p("open_rules", Some(FilesTypes), Top),
    p("open_packaged_alone", Some(FilesTypes), Top),
    // 1.5 tabs/opening
    p("launch_in_new_window", Some(TabsOpening), Top),
    p("reuse_window_on_launch", Some(TabsOpening), Top),
    p("reuse_existing_tab", Some(TabsOpening), Top),
    p("open_folders_in_new_tab", Some(TabsOpening), Top),
    p("sidebar_in_new_tab", Some(TabsOpening), Top),
    p("bookmarks_in_new_tab", Some(TabsOpening), Top),
    p("pages_in_new_tab", Some(TabsOpening), Top),
    p("sessions_in_this_window", Some(TabsOpening), Top),
    p("startup", Some(TabsOpening), Top),
    p("startup_pages", Some(TabsOpening), Child),
    p("restore_session", Some(TabsOpening), State),
    p("session_tabs", Some(TabsOpening), State),
    p("session_active", Some(TabsOpening), State),
    p("session_panes", Some(TabsOpening), State),
    p("session_tab_marks", Some(TabsOpening), State),
    p("saved_sessions", Some(TabsOpening), State),
    // 1.5 tabs/tabs
    p("new_tab_opens", Some(Tabs), Top),
    p("reuse_new_tab", Some(Tabs), Top),
    p("new_tab_folder", Some(Tabs), Child),
    p("new_tab_address", Some(Tabs), Top),
    p("new_tabs_beside", Some(Tabs), Top),
    p("focus_new_tab", Some(Tabs), Top),
    p("last_tab_close", Some(Tabs), Top),
    p("double_click_closes_tab", Some(Tabs), Top),
    p("tab_close_buttons", Some(Tabs), Top),
    p("tabs_fit_names", Some(Tabs), Top),
    p("inactive_tab_style", Some(Tabs), Top),
    p("tab_shows_path", Some(Tabs), Top),
    p("tab_terminal_button", Some(Tabs), Top),
    p("tabs_reach_top", Some(Tabs), Top),
    p("vertical_tabs", Some(Tabs), Top),
    p("vertical_tabs_collapsed", Some(Tabs), Child),
    p("vertical_tabs_width", Some(Tabs), State),
    p("ctrl_number_tabs", Some(Tabs), Top),
    p("ctrl_9_last_tab", Some(Tabs), Child),
    // 1.5 tabs/dualpane
    p("dual_pane_new_tabs", Some(DualPane), Top),
    p("reveal_single_pane", Some(DualPane), Child),
    p("dual_pane_vertical", Some(DualPane), Top),
    p("dual_pane_close", Some(DualPane), Top),
    p("dual_pane_paths", Some(DualPane), Top),
    p("pane_nav_buttons", Some(DualPane), Top),
    p("dual_pane_tab_titles", Some(DualPane), Top),
    p("dual_pane_tab_card", Some(DualPane), Top),
    p("dual_pane_split", Some(DualPane), State),
    // 1.6 contextmenu
    p("menu", Some(ContextMenu), Top),
    p("menu_show_all", Some(ContextMenu), Top),
    p("show_flatten", Some(ContextMenu), Top),
    p("menu_side_buttons", Some(ContextMenu), Top),
    // 1.7 preview/pane
    p("preview_open", Some(PreviewPane), Top),
    p("preview_position", Some(PreviewPane), Child),
    p("preview_details", Some(PreviewPane), Child),
    p("preview_autoplay_video", Some(PreviewPane), Child),
    p("preview_narrow_mode", Some(PreviewPane), Child),
    p("preview_compare", Some(PreviewPane), Child),
    p("preview_pdf_own", Some(PreviewPane), Top),
    p("preview_width", Some(PreviewPane), State),
    p("preview_height", Some(PreviewPane), State),
    p("preview_picture_height", Some(PreviewPane), State),
    // 1.7 preview/directlook
    p("directlook_enabled", Some(DirectLook), Hero),
    p("space_quicklook", Some(DirectLook), Top),
    p("space_seer", Some(DirectLook), Top),
    p("quicklook_path", Some(DirectLook), Child),
    p("look_pictures_open", Some(DirectLook), Top),
    // 1.8 search/hypersearch
    p("quick_search", Some(HyperSearch), Hero),
    p("quick_search_win_key", Some(HyperSearch), Child),
    p("quick_search_keys", Some(HyperSearch), Top),
    p("quick_search_file_limit", Some(HyperSearch), Top),
    p("web_search", Some(HyperSearch), Top),
    p("quick_search_bookmarks", Some(HyperSearch), Top),
    p("quick_search_recent", Some(HyperSearch), Top),
    p("quick_search_bar", Some(HyperSearch), Top),
    p("quick_search_bar_moved", Some(HyperSearch), Child),
    // 1.8 search/files
    p("name_index", Some(SearchFiles), Top),
    p("index_hard_drives", Some(SearchFiles), Child),
    p("index_drives", Some(SearchFiles), Child),
    p("index_clouds", Some(SearchFiles), Child),
    p("index_excluded", Some(SearchFiles), Child),
    p("search_index", Some(SearchFiles), Top),
    p("search_as_you_type", Some(SearchFiles), Top),
    p("search_max_results", Some(SearchFiles), State),
    p("search_history", Some(SearchFiles), State),
    // 1.9 input/shortcuts
    p("keybindings", Some(Shortcuts), Top),
    p("palette_folder_history", Some(Shortcuts), Top),
    p("tab_focus_cycle", Some(Shortcuts), Top),
    p("backspace_to_parent", Some(Shortcuts), Top),
    p("tc_keys", Some(Shortcuts), Top),
    p("tc_confirm_ops", Some(Shortcuts), Child),
    p("tc_arrows_unmark", Some(Shortcuts), Child),
    // 1.9 input/global
    p("shell_clip_panel", Some(ShortcutsGlobal), Top),
    // (new in M33, design 6.11: group "As the Windows shell")
    p("dock_leave_win_shift_s", Some(ShortcutsGlobal), Top),
    p("dock_leave_win_v", Some(ShortcutsGlobal), Top),
    p("emoji_panel", Some(ShortcutsGlobal), Top),
    p("emoji_panel_stay_open", Some(ShortcutsGlobal), Child),
    p("usb_stop_hotkey", Some(ShortcutsGlobal), Top),
    p("usb_stop_hotkey_keys", Some(ShortcutsGlobal), Child),
    p("snip_autosave", Some(ShortcutsGlobal), Top),
    p("snip_sound", Some(ShortcutsGlobal), Top),
    // 1.9 input/mouse
    p("smooth_scroll", Some(Mouse), Top),
    p("swipe_history", Some(Mouse), Top),
    p("ctrl_wheel_layouts", Some(Mouse), Top),
    p("ctrl_wheel_scrolls", Some(Mouse), Top),
    p("pinch_zoom", Some(Mouse), Top),
    // 1.9 input/hypermouse
    p("cursor_blur", Some(HyperMouse), Top),
    p("cursor_blur_opacity", Some(HyperMouse), Child),
    p("cursor_blur_length", Some(HyperMouse), Child),
    p("cursor_blur_speed", Some(HyperMouse), Child),
    p("cursor_blur_hide", Some(HyperMouse), Child),
    p("cursor_shake", Some(HyperMouse), Top),
    // 1.10 Add-on store
    p("addons_auto_update", Some(AddonStore), Top),
    // 1.10 HyperDownload
    p("hd_downloads", Some(AddonHyperDownload), Top),
    p("hd_own_window", Some(AddonHyperDownload), Top),
    p("hd_downloads_in_tab", Some(AddonHyperDownload), Top),
    p("hd_torrent_notices", Some(AddonHyperDownload), Top),
    p("hd_pinned_top", Some(AddonHyperDownload), Top),
    // 1.10 HyperTask
    p("dock_hypertask", Some(AddonHyperTask), Top),
    p("hypertask_key", Some(AddonHyperTask), Top),
    // 1.10 hypersnip
    p("hypersnip_snip", Some(AddonHypersnip), Top),
    // 1.10 hyperdrive
    p("hyperdrive_enabled", Some(AddonHyperdrive), Top),
    p("hyperdrive_letters", Some(AddonHyperdrive), State),
    // 1.10 addons/ferry
    p("ferry_enabled", Some(Ferry), Hero),
    p("ferry_visibility", Some(Ferry), Child),
    p("ferry_name", Some(Ferry), Child),
    p("ferry_inbox", Some(Ferry), Child),
    p("ferry_auto_accept_trusted", Some(Ferry), Child),
    // 1.11 Language and region
    p("language", Some(Language), Top),
    p("layout_direction", Some(Language), Top),
    p("date_format", Some(Language), Top),
    p("decimal_sizes", Some(Language), Top),
    p("binary_prefixes", Some(Language), Top),
    // 1.11 Updates
    p("auto_update", Some(Updates), Top),
    p("beta_updates", Some(Updates), Top),
    p("show_whats_new", Some(Updates), Top),
    p("dismissed_update", Some(Updates), Top),
    // 1.11 Performance
    p("renderer", Some(Performance), Top),
    p("thumb_cache_mb", Some(Performance), Top),
    p("thumb_disk_cache", Some(Performance), Top),
    p("thumb_disk_mb", Some(Performance), Child),
    // 1.11 Tools
    p("terminal_path", Some(Tools), Top),
    p("terminal_profile", Some(Tools), Child),
    p("terminal_arguments", Some(Tools), Child),
    p("text_editor_path", Some(Tools), Top),
    p("ide_path", Some(Tools), Top),
    p("ide_button", Some(Tools), Child),
    p("git_integration", Some(Tools), Top),
    p("git_path", Some(Tools), Child),
    p("docx_template", Some(Tools), Top),
    p("state_api", Some(Tools), Top),
    // 1.12 Help and tips
    p("quick_setup_closed", Some(Help), Top),
    p("tips_off", Some(Help), Top),
    // 1.14 not settings
    p("strip_answered_ms", None, Bookkeeping),
    p("discord_shown_ms", None, Bookkeeping),
    p("discord_answered_ms", None, Bookkeeping),
    p("discord_next_ms", None, Bookkeeping),
    p("review_shown_ms", None, Bookkeeping),
    p("review_answered_ms", None, Bookkeeping),
    p("review_next_ms", None, Bookkeeping),
    p("donate_never", None, Bookkeeping),
    p("donate_next_ms", None, Bookkeeping),
    p("donate_seen", None, Bookkeeping),
    p("first_start_ms", None, Bookkeeping),
    p("star_asked", None, Bookkeeping),
    p("starts", None, Bookkeeping),
    p("adaptive_offered", None, Bookkeeping),
    p("background_offered", None, Bookkeeping),
    p("background_notice_due", None, Bookkeeping),
    p("flight_offered", None, Bookkeeping),
    p("live_wallpaper_offered", None, Bookkeeping),
    p("live_wallpaper_notice_due", None, Bookkeeping),
    p("quick_setup_clicked", None, Bookkeeping),
    p("tip_answered_ms", None, Bookkeeping),
    p("tips_done", None, Bookkeeping),
    p("tips_waiting", None, Bookkeeping),
    p("seasonal_notice", None, Bookkeeping),
    p("seasonal_strip_seen", None, Bookkeeping),
    p("seasonal_reset_done", None, Bookkeeping),
    p("whats_new_seen", None, Bookkeeping),
    p("dock_one_switch", None, Bookkeeping),
    p("parts_unnamed_in_old_file", None, Bookkeeping),
    p("window", None, Bookkeeping),
    p("window_display", None, Bookkeeping),
    p("props_size", None, Bookkeeping),
    // (Settings' own memory, design 1.14 since M26: the last changes the Overview offers to undo, and the page it opens on)
    p("settings_recent", None, Bookkeeping),
    p("settings_page", None, Bookkeeping),
    ]
};

/// What a setting needs before it does anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Needs {
    /// Nothing: it is the switch that starts the dock.
    Nothing,
    /// The dock runs: the islands, the panels and the shell host are all one process, started only by the dock switch.
    DockOn,
    /// The dock runs and hides automatically: the settings of how it hides and comes back do nothing otherwise (the user, 2026-12-20:
    /// "Slide away" looked like a setting of its own while auto-hide was off).
    AutoHide,
    /// The dock runs with HyperIsland on: the settings of what HyperIsland shows.
    HyperIsland,
    /// The dock runs with glass: a solid Dock and the performance mode draw no glass, so what the glass does with what is behind it
    /// does nothing then (design 1.2.2).
    Glass,
    /// The dock runs and hides Windows' taskbar (`shell_hide_taskbar`, M28): how the hidden taskbar behaves does nothing otherwise.
    Taskbar,
    /// The dock runs with our Start menu: the Windows key opens our Start only then (`keylayer::wanted`: `runs(WinKey) &&
    /// dock_own_start`, issue 155), so its switch does nothing with Windows' Start chosen (design F8).
    OwnStart,
    /// The Windows key opens our Start (`keylayer::wanted`'s first: the Windows key's part on and our Start chosen): the Dock takes
    /// Win+S and Win+Q only then (`keylayer::apply`, `dock_keys`), so Win+S's switch does nothing while the key is Windows' own
    /// (review of M28).
    WinKey,
    /// The dock runs with our Alt+Tab (`shell_own_switcher`, the Alt+Tab page's hero since M28): how our switcher looks and works.
    Switcher,
    /// The dock runs and takes the programs' tray icons (`shell_tray_host`, M28): with no tray host there are no icons to arrange.
    TrayHost,
    /// rustyfiles is the Windows shell: the two keys left to another program (issue 4296) are Windows' own otherwise.
    AsShell,
    /// The same, and our clipboard history (which takes Win+V while it is on) off.
    AsShellNoHistory,
}

/// Whether rustyfiles is the Windows shell (never on Linux, which has no Dock).
fn as_shell() -> bool {
    #[cfg(windows)]
    {
        crate::dock_page::shell_holds_dock_on()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

impl Needs {
    /// Whether the control can be used with these settings.
    pub(crate) fn met(self, s: &Settings) -> bool {
        match self {
            Needs::Nothing => true,
            Needs::DockOn => s.dock_enabled,
            Needs::AutoHide => s.dock_enabled && s.dock_autohide,
            Needs::HyperIsland => s.dock_enabled && s.dock_hyperisland,
            Needs::Glass => s.dock_enabled && !s.dock_opaque && !s.dock_performance,
            Needs::Taskbar => s.dock_enabled && s.shell_hide_taskbar,
            Needs::OwnStart => s.dock_enabled && s.dock_own_start,
            Needs::WinKey => s.dock_enabled && s.dock_own_start && s.shell_win_key,
            Needs::Switcher => s.dock_enabled && s.shell_own_switcher,
            Needs::TrayHost => s.dock_enabled && s.shell_tray_host,
            Needs::AsShell => as_shell(),
            Needs::AsShellNoHistory => as_shell() && !s.shell_clip_panel,
        }
    }

    /// What turns the need on with one press, for the line's Turn on (design 4.5), where one switch meets it (the Dock's own
    /// switch has its line of its own; auto-hide, HyperIsland and the glass are choices the line only names).
    pub(crate) fn fix(self) -> Option<fn(&mut Settings)> {
        match self {
            Needs::Taskbar => Some(|s| s.shell_hide_taskbar = true),
            Needs::OwnStart => Some(|s| s.dock_own_start = true),
            Needs::WinKey => Some(|s| {
                s.dock_own_start = true;
                s.shell_win_key = true;
            }),
            Needs::Switcher => Some(|s| s.shell_own_switcher = true),
            Needs::TrayHost => Some(|s| s.shell_tray_host = true),
            Needs::Nothing | Needs::DockOn | Needs::AutoHide | Needs::HyperIsland | Needs::Glass | Needs::AsShell | Needs::AsShellNoHistory => None,
        }
    }

    /// The one line shown under a control that cannot be used yet.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Needs::Nothing => "",
            Needs::DockOn => t!("Dock kapalı: bu ayar yalnızca Dock çalışırken işe yarar. Açmak için sayfanın başındaki Dock anahtarını kullanın."),
            Needs::AutoHide => t!("Otomatik gizleme kapalı: bu ayar yalnızca \"Dock'u otomatik gizle\" açıkken işe yarar."),
            Needs::HyperIsland => t!("HyperIsland kapalı: bu ayar yalnızca HyperIsland açıkken işe yarar."),
            Needs::Glass => t!("Dock düz ya da performans kipindeyken cam yoktur: bu ayar yalnızca Dock'un adaları camken işe yarar."),
            Needs::Taskbar => t!("Windows görev çubuğu gizlenmiyor: bu ayar yalnızca “Dock çalışırken Windows görev çubuğunu gizle” açıkken işe yarar."),
            Needs::AsShell => t!("Yalnızca rustyfiles Windows kabuğuyken işe yarar."),
            Needs::AsShellNoHistory => t!("rustyfiles pano geçmişi açıkken Win+V onundur."),
            Needs::OwnStart => t!("Windows'un Başlat menüsü seçili: bu ayar yalnızca “rustyfiles Başlat menüsünü kullan” açıkken işe yarar."),
            Needs::WinKey => t!("Windows tuşu rustyfiles Başlat'ını açmıyor: bu ayar yalnızca “rustyfiles Başlat menüsünü kullan” ve “Windows tuşu rustyfiles Başlat'ını açsın” açıkken işe yarar."),
            Needs::Switcher => t!("Alt+Tab Windows'unkini açıyor: bu ayar yalnızca “Alt+Tab rustyfiles'ın pencere değiştiricisini açsın” açıkken işe yarar."),
            Needs::TrayHost => t!("Programların tepsi simgeleri Dock'ta değil: bu ayar yalnızca “Programların tepsi simgeleri Dock'ta” açıkken işe yarar."),
        }
    }
}

/// How an entry is drawn with the current settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowState {
    /// Fully usable.
    Live,
    /// The dock is off: dimmed, nothing to click, one line says why.
    Inert,
}

/// A row's body as its state draws it: an inert one dimmed (the opacity is the body's own: it reaches the icon, the texts and
/// the control).
pub(crate) fn dimmed<E: Styled>(body: E, state: RowState) -> E {
    if state == RowState::Inert { body.opacity(0.55) } else { body }
}

/// The line under an inert row that says what it needs.
pub(crate) fn reason_line(p: &Palette, needs: Needs) -> Div {
    note_line(p, needs.reason(), false)
}

/// A line under a row, lined up with the row's texts: why it is inert, or another note about it (`warning` in the danger colour).
pub(crate) fn note_line(p: &Palette, text: impl Into<SharedString>, warning: bool) -> Div {
    div().pl(px(50.)).pr_4().pb_3().text_xs().text_color(if warning { p.danger } else { p.text_secondary }).child(text.into())
}

/// What stands where a switch would be on an inert row: its state, with nothing to click.
pub(crate) fn inert_switch(id: &'static str, p: &Palette, on: bool) -> AnyElement {
    // over glass the same liquid switch as the live ones (a click does nothing); the card around it is dimmed
    if p.liquid {
        return switch(id, p, on, |_, _| {});
    }
    h_flex()
        .gap_3()
        .items_center()
        .child(div().text_sm().text_color(p.text_secondary).child(if on { t!("Açık") } else { t!("Kapalı") }))
        .child(
            h_flex()
                .w(px(40.))
                .h(px(20.))
                .px(px(3.))
                .items_center()
                .rounded_full()
                .border_1()
                .border_color(p.text_secondary)
                .when(on, |d| d.justify_end())
                .child(div().size(px(12.)).rounded_full().bg(p.text_secondary)),
        )
        .into_any_element()
}

/// What stands where any other control would be on an inert row: the current value in a plain box, nothing to click.
pub(crate) fn inert_value(p: &Palette, text: String) -> AnyElement {
    div().h(px(32.)).px_3().flex().items_center().rounded(crate::theme::RADIUS_SM).border_1().border_color(p.border).text_sm().child(text).into_any_element()
}

// ---------------------------------------------------------------- the Modified bar and the row's menu (design 4.3, step M9)

/// The settings file as a table, made once per page drawn: what every row's Modified bar compares with the defaults. It is the
/// compare `settings_reset::changed_on` makes, so a row shows the bar exactly when the page's reset would put that row back.
pub(crate) struct Changes(toml::Table);

impl Changes {
    pub(crate) fn of(s: &Settings) -> Self {
        Changes(toml::Table::try_from(s).unwrap_or_default())
    }

    /// Whether any of `fields` differs from its value in `Settings::default()`.
    pub(crate) fn any(&self, fields: &[&str]) -> bool {
        let defaults = default_table();
        fields.iter().any(|f| self.0.get(*f) != defaults.get(*f))
    }
}

/// `Settings::default()` as a table, made once: the defaults do not change while the program runs, and every page drawn compares
/// each of its rows with them.
fn default_table() -> &'static toml::Table {
    static DEFAULTS: std::sync::OnceLock<toml::Table> = std::sync::OnceLock::new();
    DEFAULTS.get_or_init(|| toml::Table::try_from(Settings::default()).unwrap_or_default())
}

/// What a row's … menu and its Modified bar know about the row.
#[derive(Clone)]
pub(crate) struct RowMenu {
    /// The row's own id: the button's and the bar's element ids are made from it.
    pub id: &'static str,
    /// The fields the row's control writes: the bar shows while one of them differs from its default.
    pub fields: Vec<&'static str>,
    /// Where the row is, in the interface's language as the page shows it: "Ayarlar", the category, the page (when the category has
    /// more than one) and the title. (Shown texts, not Turkish sources: an entry's title is translated when the page's list is made,
    /// so a path of sources mixed with shown parts gave "Einstellungen › Dock and shell › …" in English from a German interface.)
    pub path: Vec<&'static str>,
    /// The default in words ("Kapalı"), for "Varsayılana döndür (Kapalı)" and the bar's tip; `None` where no short word says it (a
    /// text, a list).
    pub default: Option<String>,
    /// Puts the row back to its default. Through the control's own setter where it has one, so what a setter keeps together (the
    /// Dock's style and its backdrop) stays together. `None`: the row cannot be reset from here (it is held, as the Dock switch is
    /// while rustyfiles is the shell).
    pub reset: Option<std::rc::Rc<dyn Fn(&mut Settings)>>,
}

/// The group the … button shows with: hovering anywhere on the row brings it up (`group_hover` finds the innermost row).
const ROW_GROUP: &str = "set-row";

/// A setting's card with the Modified bar and the … menu (design 4.3): the card's shell around `body` (the row as the page draws
/// it, dimmed or not), the … button after it, and a right-click anywhere on the card opening the same menu. The caller adds the
/// lines that go under the row.
pub(crate) fn card_for(p: &Palette, row: RowMenu, changed: bool, body: impl IntoElement) -> Div {
    let menu = row.clone();
    crate::settings_view::shell(p)
        .relative()
        .group(ROW_GROUP)
        .on_mouse_down(MouseButton::Right, move |ev: &MouseDownEvent, window, cx| {
            open_row_menu(&menu, ev.position, window, cx);
            cx.stop_propagation();
        })
        // (the … button stands outside the row's body, so a dimmed row's opacity does not reach it: the one way to reset a row
        // whose parent is off stays readable)
        .child(h_flex().w_full().items_center().child(div().flex_1().min_w_0().child(body)).child(menu_button(p, row.clone())))
        .when(changed, |d| d.child(modified_bar(p, &row)))
}

/// The 3 px accent bar at the card's left edge while the row differs from its default, with the default in its tip.
fn modified_bar(p: &Palette, row: &RowMenu) -> AnyElement {
    let tip: SharedString = changed_tip(row.default.as_deref()).into();
    // (the bar is 3 px, its hit area 8 px, so the tip can be found with the mouse)
    let bar = div()
        .id(ElementId::Name(format!("{}-changed", row.id).into()))
        .absolute()
        .left_0()
        .top(px(10.))
        .bottom(px(10.))
        .w(px(8.))
        .child(div().h_full().w(px(3.)).rounded(px(2.)).bg(p.accent))
        .tooltip(move |_, cx| rf_ui::tooltip::text(tip.clone(), cx));
    if crate::settings::animations() {
        bar.with_animation(ElementId::Name(format!("{}-changed-fade", row.id).into()), Animation::new(rf_ui::tokens::motion::QUICK), |el, t| el.opacity(t))
            .into_any_element()
    } else {
        bar.into_any_element()
    }
}

/// The … button at the row's end: drawn on hover only (it keeps its room, so nothing moves when it comes), 32 px to hit. Hidden,
/// not see-through, until then: GPUI paints no listener of a hidden element, so an unseen button cannot be clicked where it sits
/// (it was `opacity(0.)`, which still took the click). Tab does not reach it yet (design 4.12, step M24).
fn menu_button(p: &Palette, row: RowMenu) -> AnyElement {
    let pressed = p.pressed;
    div()
        .id(ElementId::Name(format!("{}-menu", row.id).into()))
        .flex_shrink_0()
        .size(px(32.))
        .mr(rf_ui::tokens::space::SM)
        .flex()
        .items_center()
        .justify_center()
        .rounded(crate::theme::RADIUS_SM)
        .cursor_pointer()
        .invisible()
        .group_hover(ROW_GROUP, |s| s.visible())
        .hover(move |s| s.bg(pressed))
        .tooltip(|_, cx| rf_ui::tooltip::text(t!("Diğer seçenekler"), cx))
        .child(rf_ui::Icon::new(rf_ui::IconName::Ellipsis).size(rf_ui::tokens::icon::SM).text_color(p.text_secondary))
        .on_click(move |ev: &ClickEvent, window, cx| {
            open_row_menu(&row, ev.position(), window, cx);
            cx.stop_propagation();
        })
        .into_any_element()
}

/// The row's menu: Reset to default (only while the row differs and the reset brings it back) and Copy path, in the interface's
/// language and, outside English, in English too (the answers on Discord and GitHub are written in English).
pub(crate) fn open_row_menu(row: &RowMenu, pos: Point<Pixels>, window: &mut Window, cx: &mut App) {
    use crate::fluent_menu::{Item, Menu, MenuIcon};
    let s = cx.global::<Settings>().clone();
    let can_reset = row.reset.as_ref().is_some_and(|reset| {
        let mut after = s.clone();
        reset(&mut after);
        Changes::of(&s).any(&row.fields) && !Changes::of(&after).any(&row.fields)
    });
    let reset = row.reset.clone();
    let mut items = vec![
        Item::action(reset_label(row.default.as_deref()), MenuIcon::Lucide(rf_ui::IconName::RotateCcw), move |window, cx| {
            let was = crate::settings_risky::win_key_on(cx);
            if let Some(reset) = reset.clone() {
                crate::settings::update(cx, |s| reset(s));
            }
            // (the Windows key's default is on: a reset that brings it back asks as its switch does, design 4.9)
            crate::settings_risky::ask_if_win_key_turned_on(was, window, cx);
            window.refresh();
        })
        .enabled(can_reset),
    ];
    // (the row's address, for an answer on Discord or GitHub that opens it: design 4.13, M31)
    if let Some(link) = row.fields.first().and_then(|f| link_of(f)) {
        items.push(Item::action(t!("Bağlantıyı kopyala"), MenuIcon::Lucide(rf_ui::IconName::Link), move |_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
        }));
    }
    let path = row.path.clone();
    items.push(Item::action(t!("Yolu kopyala"), MenuIcon::Lucide(rf_ui::IconName::Copy), move |_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(path_words(&path, false)));
    }));
    if crate::i18n::active().resolve() != crate::i18n::Lang::En {
        let path = row.path.clone();
        items.push(Item::action(t!("Yolu İngilizce kopyala"), MenuIcon::None, move |_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(path_words(&path, true)));
        }));
    }
    crate::fluent_menu::show(Menu { quick: Vec::new(), items }, pos, window, cx);
}

/// "Varsayılana döndür (Kapalı)", or without the brackets when no short word says the default.
pub(crate) fn reset_label(default: Option<&str>) -> String {
    match default {
        Some(word) => format!("{} ({word})", t!("Varsayılana döndür")),
        None => t!("Varsayılana döndür").to_string(),
    }
}

/// The bar's tip: "Değiştirildi · varsayılan: Kapalı".
pub(crate) fn changed_tip(default: Option<&str>) -> String {
    match default {
        Some(word) => format!("{} · {} {word}", t!("Değiştirildi"), t!("varsayılan:")),
        None => t!("Değiştirildi").to_string(),
    }
}

/// A row's path as one line ("Ayarlar › Dock ve kabuk › Dock › Dock'u otomatik gizle"): the parts as shown (`RowMenu::path`), or
/// in English (`english`) through the table from shown text back to English the Settings search uses (issue 381); a part with no
/// English, or already English, stays as it is.
pub(crate) fn path_words(path: &[&'static str], english: bool) -> String {
    path.iter()
        .map(|part| if english { crate::i18n::english_of(part).unwrap_or(*part) } else { *part })
        .collect::<Vec<_>>()
        .join(" › ")
}

// ---------------------------------------------------------------- the page reset's list of what changes (design 4.6, step M10)

/// How the reset's list says a field's change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// By its label alone (a list, a number, a text: its value has no short word yet).
    Name,
    /// A switch: "Açık → Kapalı".
    Switch,
    /// A switch that shows the field turned round (`tips_off` is drawn as "Öneriler", on while the field is false).
    Flipped,
}

/// The label of each setting a page's reset puts back, outside the Dock's pages (their entries hold their own titles): the Turkish
/// title of the row that writes the field, as the pages draw it today, and how its change is said. Read from the page code on
/// cd69626c6 and held against it by `every_label_is_drawn_with_its_field`, so a title that changes on the page fails there. Rows
/// whose title the code could not tie to one field are left out (the sidebar's and the toolbar's lists, the context menu's group,
/// the startup page list...): the dialog counts them in "and N more" instead of naming them wrong. The registry (design 4.1) takes
/// this over: once a page is drawn from its specs, its labels come from there and its lines here go.
pub(crate) const LABELS: &[(&str, &str, Shown)] = &[
    ("binary_prefixes", "Boyut biçimi", Shown::Name),
    ("date_format", "Tarih biçimi", Shown::Name),
    ("decimal_sizes", "Boyut biçimi", Shown::Name),
    ("language", "Dil", Shown::Name),
    ("quick_setup_closed", "Hızlı kurulum", Shown::Name),
    ("tips_off", "Öneriler", Shown::Flipped),
    ("hide_tray_icon", "Tepsi simgesini gizle", Shown::Switch),
    ("run_in_background", "Pencere kapatılınca arka planda çalışmaya devam et", Shown::Switch),
    ("notify_long_ops", "Uzun işlemler bitince bildirim göster", Shown::Switch),
    ("sound_long_ops", "Uzun işlemler bitince ses çal", Shown::Switch),
    ("status_clear_hours", "Biten işlemleri temizle", Shown::Name),
    ("transfer_progress", "İlerleme nerede görünsün", Shown::Name),
    ("seasonal_decor", "Yılbaşı süsleri", Shown::Switch),
    ("seasonal_decor_no_dock", "Dock'ta süs olmasın", Shown::Switch),
    ("background_opacity", "Resmin belirginliği", Shown::Name),
    ("font", "Yazı tipi", Shown::Name),
    ("hg_freeze_behind", "Odakta değilken camı dondur", Shown::Switch),
    ("menu_material", "Menü arka planı", Shown::Name),
    ("solid_cleartype", "ClearType yazı", Shown::Switch),
    ("text_percent", "Yazı boyutu", Shown::Name),
    ("theme", "Tema", Shown::Name),
    ("tint", "Arka plan rengi", Shown::Name),
    ("animations", "Animasyonlar", Shown::Name),
    ("compact_menus", "Kompakt menüler", Shown::Switch),
    ("compact_window", "Kompakt pencere", Shown::Switch),
    ("explorer_metrics", "Dosya Gezgini'nin boyutları ve aralıkları", Shown::Switch),
    ("scrollbar_always", "Kaydırma çubuğu hep görünsün", Shown::Switch),
    ("show_scrollbar", "Kaydırma çubuğunu göster", Shown::Switch),
    ("show_statusbar", "Durum çubuğunu göster", Shown::Switch),
    ("statusbar_media_duration", "Durum çubuğunda toplam medya süresi", Shown::Switch),
    ("windows_file_explorer_theme", "Windows Dosya Gezgini gibi görünsün", Shown::Switch),
    ("bookmarks_bar", "Yer imleri çubuğu", Shown::Switch),
    ("bookmarks_live_drag", "Sürüklenen yer imine yer açılsın", Shown::Switch),
    ("command_bar_height", "Araç çubuğunun yüksekliği", Shown::Name),
    ("commandbar_on_home", "Araç çubuğu Ana Sayfa'da da kalsın", Shown::Switch),
    ("commandbar_on_home_explorer_look", "Araç çubuğu Ana Sayfa'da da kalsın", Shown::Switch),
    ("commandbar_over_list", "Komut çubuğu yalnızca listenin üstünde", Shown::Switch),
    ("show_toolbar", "Araç çubuğunu göster (Ctrl+Shift+B)", Shown::Switch),
    ("toolbar_accent_icons", "Simgeler vurgu renginde", Shown::Switch),
    ("toolbar_icon_size", "Simge boyutu", Shown::Name),
    ("toolbar_windows_icons", "Windows'un simgeleri: araç çubuğunda", Shown::Switch),
    ("show_libraries", "Kütüphaneler", Shown::Switch),
    ("sidebar_compact", "Kenar çubuğu satırları", Shown::Name),
    ("sidebar_drive_bars", "Sürücülerin doluluk çubuğu", Shown::Switch),
    ("sidebar_drive_free", "Boş alanı göster", Shown::Switch),
    ("sidebar_drive_space", "Sürücü alanı sayıyla", Shown::Switch),
    ("sidebar_extra_compact", "Kenar çubuğu satırları", Shown::Name),
    ("sidebar_medium", "Kenar çubuğu satırları", Shown::Name),
    ("sidebar_network_drives_apart", "Ağ sürücüleri Ağ bölümünde", Shown::Switch),
    ("sidebar_rail", "Dar kenar çubuğu (yalnızca simgeler)", Shown::Switch),
    ("sidebar_recycle_place", "Geri Dönüşüm Kutusu'nun yeri", Shown::Name),
    ("sidebar_text_percent", "Kenar çubuğunda yazı boyutu", Shown::Name),
    ("sidebar_tree", "Klasör ağacı", Shown::Switch),
    ("sidebar_tree_follow", "Açık klasörü izle", Shown::Switch),
    ("sidebar_user_folders", "Kullanıcı klasörleri", Shown::Switch),
    ("sidebar_windows_icons", "Windows'un simgeleri: kenar çubuğunda ve sekmelerde", Shown::Switch),
    ("recent_arrivals", "Son kullanılanlarda indirilen ve kopyalanan dosyalar", Shown::Switch),
    ("ctrl_9_last_tab", "Ctrl+9 son sekmeye geçsin", Shown::Switch),
    ("ctrl_number_tabs", "Ctrl+1–9 ile sekmeler arasında geç", Shown::Switch),
    ("focus_new_tab", "Yeni sekmede açılan klasöre her zaman geç", Shown::Switch),
    ("last_tab_close", "Son sekme kapatılınca", Shown::Name),
    ("launch_in_new_window", "Başka programlardan açılan klasörler şurada açılsın", Shown::Name),
    ("reuse_window_on_launch", "rustyfiles'ı yeniden başlatmak açık pencereyi öne getirsin", Shown::Switch),
    ("new_tab_address", "Yeni sekmede adres çubuğuna yaz", Shown::Switch),
    ("new_tab_folder", "Yeni sekmenin klasörü", Shown::Name),
    ("new_tab_opens", "Yeni sekme şunu açar", Shown::Name),
    ("pages_in_new_tab", "Ayarlar ve Geri Dönüşüm Kutusu yeni sekmede açılsın", Shown::Switch),
    ("reuse_existing_tab", "Klasör zaten bir sekmede açıksa yenisini açmak yerine o sekmeye geç", Shown::Switch),
    ("sessions_in_this_window", "Kayıtlı oturumlar bu pencerede açılsın", Shown::Switch),
    ("tab_close_buttons", "Sekmelerde kapatma düğmesi", Shown::Switch),
    ("tab_shows_path", "Sekmede klasörün yolu", Shown::Switch),
    ("tab_terminal_button", "Sekmelerde terminal düğmesi", Shown::Switch),
    ("tabs_fit_names", "Sekmeler adları kadar geniş", Shown::Switch),
    ("inactive_tab_style", "Etkin olmayan sekmeler", Shown::Name),
    ("tabs_reach_top", "Pencere büyükken sekmeler ekranın üst kenarına kadar", Shown::Switch),
    ("dual_pane_close", "Çift bölme kapanınca kapanan bölme", Shown::Name),
    ("dual_pane_new_tabs", "Yeni sekmeleri çift bölmeyle aç", Shown::Switch),
    ("dual_pane_paths", "Çift bölmede her bölmenin yolu", Shown::Switch),
    ("pane_nav_buttons", "Çift bölmede her bölmenin Geri ve Yukarı düğmeleri", Shown::Switch),
    ("dual_pane_tab_card", "Sekmenin üzerine gelince öbür bölmenin klasörü", Shown::Switch),
    ("dual_pane_tab_titles", "Sekme başlığında iki klasör", Shown::Switch),
    ("dual_pane_vertical", "Bölmeler", Shown::Name),
    ("reveal_single_pane", "\"Klasörde göster\" istekleri tek bölmede açılsın", Shown::Switch),
    ("alternating_rows", "Dönüşümlü satır renkleri", Shown::Switch),
    ("size_column_unit", "Boyut sütununun birimi", Shown::Name),
    ("columns", "Sütunlar", Shown::Name),
    ("compact_items", "Sıkışık öğeler", Shown::Switch),
    ("heatmap", "Son değişiklikler ısı haritası", Shown::Switch),
    ("hide_shortcut_arrows", "Kısayol oklarını gizle", Shown::Switch),
    ("hide_shortcut_extensions", "Kısayol uzantılarını gizle", Shown::Switch),
    ("list_thumbnails", "Liste düzeninde de", Shown::Switch),
    ("parent_row", "Listenin başında üst klasör (..) satırı", Shown::Switch),
    ("show_checkboxes", "Seçerken onay kutularını göster", Shown::Switch),
    ("show_dot_files", "Nokta ile başlayan dosyaları göster", Shown::Switch),
    ("show_extensions", "Dosya uzantılarını göster", Shown::Switch),
    ("show_hidden", "Gizli öğeleri göster", Shown::Switch),
    ("show_overlays", "Diğer programların simge rozetleri", Shown::Switch),
    ("show_system_files", "Korunan işletim sistemi dosyaları da", Shown::Switch),
    ("show_thumbnails", "Küçük resimleri göster", Shown::Switch),
    ("thumb_app_badge", "Küçük resimlerde uygulamanın simgesi", Shown::Switch),
    ("tile_name_lines", "Izgarada ad satırları", Shown::Name),
    ("tile_size_line", "Izgarada adın altında boyut", Shown::Switch),
    ("video_badge", "Videolarda oynat işareti", Shown::Name),
    ("video_badge_corner", "Videolarda oynat işareti", Shown::Name),
    ("tile_flip", "Videoların üzerinde kaydırarak gezin", Shown::Switch),
    ("windows_placeholder_icons", "Yüklenirken Windows simgeleri", Shown::Name),
    ("windows_preview_icons", "…önizleme panelinde", Shown::Name),
    // (one choice over both since M20, design 1.9.3)
    ("ctrl_wheel_layouts", "Ctrl+tekerlek", Shown::Name),
    ("ctrl_wheel_scrolls", "Ctrl+tekerlek", Shown::Name),
    ("pinch_zoom", "Dokunmatik yüzeyle sıkıştırınca boyut değişsin", Shown::Switch),
    ("default_grid_size", "Simge boyutu (Izgara)", Shown::Name),
    ("default_group", "Gruplandır", Shown::Name),
    ("default_row_size", "Satır boyutu (Ayrıntılar)", Shown::Name),
    ("default_sort", "Sırala", Shown::Name),
    ("default_sort_desc", "Azalan sırada", Shown::Switch),
    ("default_view", "Yeni klasörlerin düzeni", Shown::Name),
    ("folders_first", "Önce klasörler", Shown::Switch),
    ("sync_layout", "Her klasörde aynı düzen ve sıralama", Shown::Switch),
    ("address_commands", "Adres çubuğundan komut çalıştır", Shown::Switch),
    ("address_real_names", "Adres çubuğunda klasörlerin gerçek adları", Shown::Switch),
    ("backspace_to_parent", "Backspace ile üst klasöre git", Shown::Switch),
    ("ctrl_double_new_tab", "Ctrl+çift tıklamayla klasörü yeni sekmede aç", Shown::Switch),
    ("double_click_up", "Boş alana çift tıklayınca üst klasöre çık", Shown::Switch),
    ("filter_arrow_navigation", "Klasörde yazınca", Shown::Name),
    ("item_hover_details", "Üzerine gelince ayrıntıları göster", Shown::Switch),
    ("open_folders_in_new_tab", "Listeden açılan klasörler yeni sekmede açılsın", Shown::Switch),
    ("row_selection_box", "Satırın boş yerinden sürükleyince seçim kutusu çizilsin", Shown::Switch),
    ("select_on_hover", "Üzerine gelince seç", Shown::Switch),
    ("select_previous_on_up", "Yukarı çıkınca önceki klasörü seç", Shown::Switch),
    ("single_click", "Öğeleri tek tıklamayla aç", Shown::Name),
    ("tc_keys", "Total Commander tuşları", Shown::Switch),
    ("tc_confirm_ops", "Total Commander tuşları önce sorsun (F5, F6, F8)", Shown::Switch),
    ("tc_arrows_unmark", "Total Commander tuşlarında oklar işaretleri kaldırsın", Shown::Switch),
    ("this_pc_opens_home", "Bu bilgisayar yerine Ana Sayfayı aç", Shown::Switch),
    ("type_to_filter", "Klasörde yazınca", Shown::Name),
    ("type_to_search", "Klasörde yazınca", Shown::Name),
    ("confirm_delete", "Silmeden önce sor", Shown::Name),
    ("delete_to_bin", "Silinenleri Geri Dönüşüm Kutusu'na taşı", Shown::Switch),
    ("fast_recycle", "Hızlı Geri Dönüşüm Kutusu", Shown::Switch),
    ("fix_name_characters", "Windows'un adlarda izin vermediği karakterleri düzelt", Shown::Switch),
    ("rename_new_item", "Yeni öğeyi hemen yeniden adlandır", Shown::Switch),
    ("rename_several_in_place", "F2 birden çok öğeyi yerinde yeniden adlandırır", Shown::Switch),
    ("same_name_number", "Aynı adı alan öğelerin numarası", Shown::Name),
    ("warn_extension_change", "Uzantı değişince uyar", Shown::Switch),
    ("copy_disk_kinds", "Kopyalamada disk türleri", Shown::Name),
    ("copy_queue_one", "Kopyalama ve taşıma işlerini sırayla çalıştır", Shown::Switch),
    ("copy_speed_limit", "Kopyalama hız sınırı", Shown::Name),
    ("copy_verify", "Kopyaları doğrula", Shown::Name),
    ("fast_file_ops", "Hızlı dosya işlemleri", Shown::Switch),
    ("plain_drag", "Sürükleyip bırakınca", Shown::Name),
    ("spring_folders", "Sürüklerken üzerinde bekletilen klasör açılsın", Shown::Switch),
    ("wsl_drop_zone", "WSL'e kopyalarken indirme işaretini bırakma", Shown::Switch),
    ("archive_remember_passwords", "Şifreli arşiv parolalarını oturum boyunca hatırla", Shown::Switch),
    ("archives_open_in", "Arşivler nerede açılsın", Shown::Name),
    ("browse_archives", "Arşivleri klasör gibi aç", Shown::Switch),
    ("extract_taken", "Çıkarılan dosyanın adı zaten varsa", Shown::Name),
    ("open_after_extract", "Çıkardıktan sonra klasörü aç", Shown::Switch),
    ("quick_compress", "Sıkıştır'a tıklayınca", Shown::Name),
    ("quick_extract", "Çıkar'a tıklayınca", Shown::Name),
    ("calculate_folder_sizes", "Klasör boyutlarını hesapla", Shown::Switch),
    ("duplicates_min_mb", "En küçük kopya dosya", Shown::Name),
    ("folder_size_on_disk", "Klasörlerde disk üzerindeki boyutu göster", Shown::Switch),
    ("folder_sizes_everything", "Klasör boyutlarını Everything'den al", Shown::Switch),
    ("folder_sizes_on_network", "Ağ sürücülerinde de hesapla", Shown::Switch),
    ("preview_details", "Önizlemede dosya bilgileri", Shown::Switch),
    ("preview_folder_size_on_request", "Klasör boyutu yalnızca istenince", Shown::Switch),
    ("preview_open", "Önizleme paneli", Shown::Switch),
    ("preview_position", "Önizleme paneli yeri", Shown::Name),
    ("open_packaged_alone", "Windows'un kendi uygulamaları klasörü değil, yalnızca dosyayı açsın", Shown::Switch),
    ("menu_show_all", "Tüm komutları göster", Shown::Switch),
    ("menu_side_buttons", "Benzer komutlar satırın yanında düğme olarak", Shown::Switch),
    ("menu_windows_icons", "Windows'un simgeleri: menülerde", Shown::Switch),
    ("show_flatten", "Düzleştirme seçeneğini göster", Shown::Switch),
    ("shell_clip_panel", "Win+V ile rustyfiles pano geçmişini aç", Shown::Switch),
    ("emoji_panel", "Win+. ile rustyfiles emoji panelini aç", Shown::Switch),
    ("emoji_panel_stay_open", "Emoji ekledikten sonra paneli açık tut", Shown::Switch),
    ("palette_folder_history", "Komut paletinde geçmiş klasörleri göster", Shown::Switch),
    ("tab_focus_cycle", "Tab ile sekmeler, kenar çubuğu ve paneller arasında dolaş", Shown::Switch),
    ("smooth_scroll", "Akıcı kaydırma", Shown::Switch),
    ("cursor_blur_hide", "Hızlıyken gerçek imleci gizle", Shown::Switch),
    ("cursor_shake", "Sallayınca imleci büyüt", Shown::Switch),
    ("quick_search_bar", "Çubuk görünümü", Shown::Switch),
    ("quick_search_bookmarks", "Chrome ve Edge yer imlerini de ara", Shown::Switch),
    ("quick_search_file_limit", "Gösterilen dosya ve klasör sayısı", Shown::Name),
    ("quick_search_recent", "Boşken son kullanılanları göster", Shown::Switch),
    ("web_search", "Web araması", Shown::Name),
    ("index_hard_drives", "Sabit diskleri de dizinle", Shown::Switch),
    ("name_index", "rustyfiles'ın ad dizini (hızlı)", Shown::Switch),
    ("search_index", "Windows Arama dizini (dosya içerikleri, kind:, size:)", Shown::Switch),
    ("catch_explorer_windows", "Explorer pencereleri rustyfiles'a taşınsın", Shown::Switch),
    ("picker_see_through", "Aç / Kaydet penceresinde de HyperGlass", Shown::Switch),
    ("picker_sidebar_rail", "Aç / Kaydet penceresinde kenar çubuğu açık", Shown::Flipped),
    ("dialog_auto_jump", "Aç / Kaydet penceresi açık rustyfiles klasöründe başlasın", Shown::Switch),
    ("directlook_enabled", "DirectLook: Boşlukla önizleme", Shown::Switch),
    ("look_pictures_open", "Çift tıklama resimleri DirectLook'ta açsın", Shown::Switch),
    ("addons_auto_update", "Eklentileri kendiliğinden güncelle", Shown::Switch),
    ("hd_downloads", "İndirme klasörü", Shown::Name),
    ("hd_own_window", "İndirilenler ayrı pencerede açılsın", Shown::Switch),
    ("hd_downloads_in_tab", "İndirilenler rustyfiles sekmesinde açılsın", Shown::Switch),
    ("hd_torrent_notices", "Torrent başlayınca ve bitince bildir", Shown::Switch),
    ("hypertask_key", "Ctrl+Shift+Esc HyperTask'i açsın", Shown::Switch),
    ("hypersnip_snip", "Ekran alıntısını hypersnip alsın", Shown::Switch),
    ("hyperdrive_enabled", "hyperdrive hesaplarını göster", Shown::Switch),
    ("renderer", "Çizim", Shown::Name),
    ("show_perf_info", "Durum çubuğunda performans bilgisi", Shown::Switch),
    ("git_integration", "Git durumunu göster", Shown::Switch),
    ("ide_button", "Durum çubuğunda \"Düzenleyicide aç\" düğmesi", Shown::Name),
    ("ide_path", "Kod düzenleyici (“Düzenleyicide aç”)", Shown::Name),
    ("state_api", "Betikler açık klasörleri okuyabilsin", Shown::Switch),
    ("text_editor_path", "Metin düzenleyici (F4)", Shown::Name),
    ("auto_update", "Güncellemeleri kendiliğinden denetle ve indir", Shown::Switch),
    ("show_whats_new", "Güncellemeden sonra yenilikleri göster", Shown::Switch),
    ("layout_direction", "Yerleşim yönü", Shown::Name),
    ("reuse_new_tab", "Yeni sekme zaten açıksa ona geç", Shown::Switch),
    ("drive_menu_on_path_click", "Yol çubuğunda sürücüye tıklayınca sürücü listesini aç", Shown::Switch),
    ("selection_accent", "Seçili dosyalar", Shown::Name),
    ("scroll_past_end", "Son öğenin ötesine kaydır", Shown::Switch),
    ("hide_folder_thumbnails", "Klasörlerin küçük resimlerini gizle", Shown::Switch),
    ("column_view_start_at_folder", "Sütun görünümünü açılan klasörden başlat", Shown::Switch),
    ("column_view_keep_open", "Boş yere tıklayınca sonraki sütunlar açık kalsın", Shown::Switch),
    ("folders_follow_sort", "Klasörler sıralamayla birlikte döner", Shown::Switch),
    ("remember_folded_groups", "Daraltılan grupları hatırla", Shown::Switch),
    ("file_type_colors", "Dosya adlarını türüne göre renklendir", Shown::Switch),
    ("home_as_this_pc", "Ana sayfanın adı \"Bu bilgisayar\" olsun", Shown::Switch),
    ("conflict_primary", "Ad çakışmasında öne çıkan yanıt", Shown::Name),
    ("extract_on_open", "Arşivleri çift tıklayınca çıkar", Shown::Switch),
    ("recycle_after_extract", "Çıkardıktan sonra arşivi Geri Dönüşüm Kutusu'na taşı", Shown::Switch),
    ("folder_sizes_button", "Tüm klasör boyutları için düğme", Shown::Switch),
    ("preview_pdf_own", "PDF dosyalarını rustyfiles gösterir", Shown::Switch),
    ("swipe_history", "İki parmakla kaydırarak geri veya ileri git", Shown::Switch),
    ("docx_template", "DOCX şablonu", Shown::Name),
    ("middle_click_up", "Orta tuşa tıklayınca üst klasöre çık", Shown::Switch),
    ("rename_arrows", "Ad düzenlenirken ↑ ve ↓ komşu öğenin adına geçer", Shown::Switch),
    ("bookmarks_in_new_tab", "Yer imlerini yeni sekmede aç", Shown::Switch),
    ("sidebar_in_new_tab", "Kenar çubuğundakileri yeni sekmede aç", Shown::Switch),
    ("search_as_you_type", "Yazarken alt klasörlerde de ara", Shown::Switch),
    ("quick_search_win_key", "Windows tuşu HyperSearch'ü açsın", Shown::Switch),
];

/// The most lines the page reset's dialog names; the rest are counted.
pub(crate) const RESET_LINES: usize = 12;

/// The lines of the page reset's dialog: the changed settings `changed` (from `settings_reset::changed_on`) by their labels, with
/// "now → default" where a word says the value (a switch, a Dock row), in the page's order, one line per row (two fields of one
/// row make one line), at most [`RESET_LINES`], then "ve N ayar daha" for the settings of the lines left out and for fields that
/// have no label here. When not one line has a label, a count with the page's name (`page`, as shown) instead: "and 3 more" with
/// nothing before it said nothing (about 170 page-reset fields have no label until the registry holds their titles).
pub(crate) fn reset_lines(s: &Settings, changed: &[&'static str], page: &str) -> Vec<String> {
    // (each line with the number of changed fields it stands for, so what is left out is counted in one unit, settings, and not
    // rows for the lines past the limit plus fields for the unlabelled)
    let mut lines: Vec<(String, usize)> = Vec::new();
    let mut left: Vec<&'static str> = changed.to_vec();
    // (the Dock's rows first: their entries know their titles and say their values as their controls do)
    for (title, now, default, fields) in crate::dock_page::changed_rows(s) {
        let count = fields.iter().filter(|f| changed.contains(f)).count();
        if count == 0 {
            continue;
        }
        left.retain(|f| !fields.contains(f));
        lines.push((change_line(title, now.zip(default)), count));
    }
    let mine = toml::Table::try_from(s).unwrap_or_default();
    let switch = |f: &str| mine.get(f).and_then(|v| v.as_bool()).zip(default_table().get(f).and_then(|v| v.as_bool()));
    let mut named: Vec<(&str, usize)> = Vec::new();
    let mut unnamed = 0;
    for f in left {
        let Some((_, title, shown)) = LABELS.iter().find(|(k, ..)| *k == f) else {
            unnamed += 1;
            continue;
        };
        if let Some(&(_, at)) = named.iter().find(|(t, _)| t == title) {
            lines[at].1 += 1;
            continue;
        }
        named.push((title, lines.len()));
        let words = |on: bool| if on { t!("Açık") } else { t!("Kapalı") }.to_string();
        let values = match shown {
            Shown::Name => None,
            Shown::Switch => switch(f).map(|(now, default)| (words(now), words(default))),
            Shown::Flipped => switch(f).map(|(now, default)| (words(!now), words(!default))),
        };
        // (a label is a Turkish source; the Dock's titles above are shown texts already)
        lines.push((change_line(crate::i18n::t(title), values), 1));
    }
    let kept = lines.len().min(RESET_LINES);
    let more = lines[kept..].iter().map(|(_, n)| n).sum::<usize>() + unnamed;
    let mut out: Vec<String> = lines.into_iter().take(kept).map(|(line, _)| line).collect();
    if out.is_empty() && more > 0 {
        out.push(t!("{page} sayfasının ayarları: {n}").replace("{page}", page).replace("{n}", &more.to_string()));
    } else if more > 0 {
        out.push(t!("ve {n} ayar daha").replace("{n}", &more.to_string()));
    }
    out
}

/// A setting's value in words as its row says it ("Açık", "Üç ada"), for the old value of "Recently changed" (design 4.6): the Dock's
/// rows as their controls say it, the desktop's switches and the labelled ones "Açık"/"Kapalı". `None` for a value no short word says
/// yet (a list, a number, a text: `Shown::Name`), which the reset's list leaves out too.
pub(crate) fn value_words(field: &str, s: &Settings) -> Option<String> {
    if let Some(words) = crate::dock_page::words_of(field, s) {
        return words;
    }
    let words = |on: bool| if on { t!("Açık") } else { t!("Kapalı") }.to_string();
    if let Some((on, _)) = crate::desktop_page::switch_of(s, field) {
        return Some(words(on));
    }
    let (_, _, shown) = LABELS.iter().find(|(k, ..)| *k == field)?;
    let on = toml::Table::try_from(s).ok()?.get(field)?.as_bool()?;
    match shown {
        Shown::Name => None,
        Shown::Switch => Some(words(on)),
        Shown::Flipped => Some(words(!on)),
    }
}

/// "Gizli öğeleri göster: Açık → Kapalı", or the label alone.
fn change_line(title: &str, values: Option<(String, String)>) -> String {
    match values {
        Some((now, default)) => format!("{title}: {now} → {default}"),
        None => title.to_string(),
    }
}

/// The place of `field`, if it is a field of `Settings`.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn place_of(field: &str) -> Option<&'static Place> {
    PLACEMENT.iter().find(|p| p.field == field)
}

/// What the row's "Copy link" copies (design 4.13, M31): the command line that opens the setting's page at its row,
/// `rustyfiles.exe --settings=dock/dock#dock_autohide`. `None` for a field with no page.
pub(crate) fn link_of(field: &str) -> Option<String> {
    let page = place_of(field)?.page?;
    Some(format!("rustyfiles.exe --settings={}#{field}", page.address()))
}

// ---------------------------------------------------------------- the trail of the redesign's renames and moves (design 4.14, M31)

/// The last version whose search results still say "Renamed from …" for the names this redesign changed (two versions after the
/// one it ships in), and the last whose pages still say "Moved here from …" (one version). Set by the lead when the branch merges:
/// the old names stay search words after that (`settings_search::OLD_NAMES`), only the lines go.
pub(crate) const RENAMED_UNTIL: &str = "1.3.6";
pub(crate) const MOVED_UNTIL: &str = "1.3.5";

/// Whether a trail is still shown in version `now`: its release numbers are at most `until`'s (a beta of a version counts as that
/// version; a number that cannot be read shows the trail, which is the harmless side).
pub(crate) fn trail_shown(now: &str, until: &str) -> bool {
    fn nums(v: &str) -> Option<(u32, u32, u32)> {
        let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
        let mut it = core.split('.').map(|n| n.parse::<u32>().ok());
        Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
    }
    match (nums(now), nums(until)) {
        (Some(n), Some(u)) => n <= u,
        _ => true,
    }
}

/// The pages whose settings stood elsewhere, or under another name, before this redesign (design 3.6's old paths): the old name,
/// a Turkish source, said once under the page's title while [`MOVED_UNTIL`] holds.
pub(crate) const MOVED_HERE: &[(crate::settings_nav::Sub, &str)] = &[
    (crate::settings_nav::Sub::DockLeft, "Dock: sol ada"),
    (crate::settings_nav::Sub::DockMiddle, "Dock: orta ada"),
    (crate::settings_nav::Sub::DockRight, "Dock: sağ ada"),
    (crate::settings_nav::Sub::FilesCopy, "İşlemler ve bildirimler"),
    (crate::settings_nav::Sub::Scrolling, "Kaydırma ve fare"),
];

/// The "Moved here from …" line of a page, while it is shown.
pub(crate) fn moved_line(sub: crate::settings_nav::Sub) -> Option<String> {
    if !trail_shown(env!("CARGO_PKG_VERSION"), MOVED_UNTIL) {
        return None;
    }
    let (_, old) = MOVED_HERE.iter().find(|(s, _)| *s == sub)?;
    Some(t!("Buraya ‘{x}’ sayfasından taşındı").replace("{x}", crate::i18n::t(old)))
}

/// The names of the fields of `struct Settings`, read from its source in declaration order (the way the Dock page's tests read
/// it), so the tests see a new field the moment it is written, even one that leaves no key in the default's file.
#[cfg(test)]
pub(crate) fn struct_fields() -> Vec<&'static str> {
    let src = include_str!("../../rf-settings/src/lib.rs");
    let body = src.split_once("\npub struct Settings {").expect("struct Settings in rf-settings").1;
    let body = body.split_once("\n}").expect("the end of struct Settings").0;
    body.lines()
        .filter_map(|l| {
            let rest = l.trim_start().strip_prefix("pub ")?;
            let (name, _) = rest.split_once(':')?;
            let name = name.trim();
            name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_').then_some(name)
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    /// Guard 1 of the design (5.2): every field of `Settings` has exactly one home in the table, and the table names nothing
    /// else. A new field fails here until it is placed.
    #[test]
    fn every_struct_field_is_placed_once() {
        let fields = struct_fields();
        assert!(fields.len() >= 479, "the source scan found too little: {}", fields.len());
        let mut seen = HashSet::new();
        let twice: Vec<&str> = PLACEMENT.iter().map(|p| p.field).filter(|f| !seen.insert(*f)).collect();
        assert!(twice.is_empty(), "fields placed twice: {twice:?}");
        let missing: Vec<&str> = fields.iter().copied().filter(|f| place_of(f).is_none()).collect();
        assert!(missing.is_empty(), "fields of Settings with no place (add each to PLACEMENT, design section 1): {missing:?}");
        let unknown: Vec<&str> = PLACEMENT.iter().map(|p| p.field).filter(|f| !fields.contains(f)).collect();
        assert!(unknown.is_empty(), "placed names that are not fields of Settings: {unknown:?}");
        // a page for every setting, none for the bookkeeping
        let wrong: Vec<&str> = PLACEMENT.iter().filter(|p| p.page.is_none() != (p.role == Role::Bookkeeping)).map(|p| p.field).collect();
        assert!(wrong.is_empty(), "a setting with no page, or bookkeeping with one: {wrong:?}");
    }

    /// Guard 2 of the design (5.2), in its form since M25: the page resets are read from this table (`settings_reset::fields_on`),
    /// so a field's reset page is its home's, by construction. What is left to hold is what is a setting: bookkeeping is exactly
    /// what no reset touches and has no page, a field kept private is reset by no page, and every other field by its home's.
    #[test]
    fn the_reset_lists_agree_with_the_placement() {
        use crate::settings_reset as r;
        for place in PLACEMENT {
            let f = place.field;
            let kept = r::KEEP_ALWAYS.contains(&f) || r::KEEP_PRIVATE.contains(&f);
            if place.role == Role::Bookkeeping {
                assert!(kept, "{f} is bookkeeping (design 1.14) but a reset touches it");
            } else {
                assert!(!r::KEEP_ALWAYS.contains(&f), "{f} has a page but is in KEEP_ALWAYS");
            }
            let want = (!kept).then(|| crate::settings_nav::drawn_on(place.page.unwrap()));
            assert_eq!(r::sub_of_field(f), want, "{f}");
        }
    }

    /// Every page has its own address, and an add-on's page is an add-on of `addons.json`.
    #[test]
    fn every_page_has_its_own_address() {
        let mut seen = HashSet::new();
        for page in Page::ALL {
            assert!(seen.insert(page.address()), "{page:?} shares its address");
        }
        let list = include_str!("../../../addons.json");
        for page in [Page::AddonHyperDownload, Page::AddonHyperTask, Page::AddonInalterm, Page::AddonHypersnip, Page::AddonHyperdrive] {
            let id = page.address().strip_prefix("addons/").unwrap();
            assert!(list.contains(&format!("\"id\": \"{id}\"")), "{id} is not an add-on of addons.json");
        }
    }

    /// The page code the labels were read from (`LABELS`).
    fn page_sources() -> String {
        [include_str!("settings_view.rs"), include_str!("open_rules_page.rs"), include_str!("addons_page.rs")].concat()
    }

    /// Whether `window` writes `field` of the settings (`s.field = …`, its setter, or a change of a list in it).
    fn writes(window: &str, field: &str) -> bool {
        let at = format!("s.{field}");
        window.match_indices(&at).any(|(i, _)| {
            let rest = &window[i + at.len()..];
            let next = rest.chars().next().unwrap_or(' ');
            if next.is_ascii_alphanumeric() || next == '_' {
                return false;
            }
            // (a group's own field counts: `s.columns.modified = v`)
            let rest = match rest.strip_prefix('.') {
                Some(r) if r.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_').trim_start().starts_with('=') => {
                    r.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_')
                }
                _ => rest,
            };
            let t = rest.trim_start();
            (t.starts_with('=') && !t.starts_with("==")) || ["push", "retain", "insert", "remove", "clear", "toggle", "set"].iter().any(|m| rest.starts_with(&format!(".{m}")))
        }) || window.contains(&format!("s.set_{field}("))
    }

    /// Every label of the reset's list is the title of a row that writes its field (read from the page code), so a title changed
    /// or moved on a page fails here instead of the dialog naming the wrong setting; and every label has its English.
    #[test]
    fn every_label_is_drawn_with_its_field() {
        let src = page_sources();
        let en: HashSet<&str> = crate::i18n_en::EN.iter().map(|(k, _)| *k).collect();
        let mut seen = HashSet::new();
        for (field, title, _) in LABELS {
            assert!(seen.insert(*field), "{field} has two labels");
            assert!(crate::settings_reset::sub_of_field(field).is_some(), "{field} is reset by no page: it never shows in a page reset's list");
            assert!(en.contains(title), "no English for the label {title:?}");
            let lit = format!("t!(\"{}\")", title.replace('"', "\\\""));
            let near = src.match_indices(&lit).any(|(i, _)| {
                let end = (i + lit.len() + 1300).min(src.len());
                let end = (end..src.len()).find(|e| src.is_char_boundary(*e)).unwrap_or(src.len());
                writes(&src[i..end], field)
            });
            assert!(near, "no row titled {title:?} writes {field}");
        }
    }

    /// The page reset's list names the changed rows by their labels with "now → default", one line for a row of two fields, the
    /// Dock's rows by their entries, at most `RESET_LINES` lines and the rest counted.
    #[test]
    fn the_reset_list_names_what_changes() {
        use crate::settings_nav::Sub;
        use crate::settings_reset::changed_on;
        crate::dock_page::while_turkish(|| {
            let d = Settings::default();
            let s = Settings { show_hidden: !d.show_hidden, show_extensions: !d.show_extensions, ..Default::default() };
            let lines = reset_lines(&s, &changed_on(&s, Sub::FilesView), "Görünüm");
            let word = |on: bool| if on { "Açık" } else { "Kapalı" };
            assert!(lines.contains(&format!("Gizli öğeleri göster: {} → {}", word(s.show_hidden), word(d.show_hidden))), "{lines:?}");
            assert!(lines.contains(&format!("Dosya uzantılarını göster: {} → {}", word(s.show_extensions), word(d.show_extensions))), "{lines:?}");
            assert_eq!(lines.len(), 2, "{lines:?}");
            // a switch drawn turned round says what the switch shows
            let s = Settings { tips_off: !d.tips_off, ..Default::default() };
            let lines = reset_lines(&s, &changed_on(&s, Sub::GeneralStartup), "Yardım ve ipuçları");
            assert_eq!(lines, [format!("Öneriler: {} → {}", word(!s.tips_off), word(!d.tips_off))]);
            // two fields of one row: one line, by the label alone
            let s = Settings { decimal_sizes: !d.decimal_sizes, binary_prefixes: !d.binary_prefixes, ..Default::default() };
            assert_eq!(reset_lines(&s, &changed_on(&s, Sub::GeneralLanguage), "Dil"), ["Boyut biçimi"]);
            // the Dock's rows by their entries' titles and words
            let s = Settings { dock_autohide: !d.dock_autohide, ..Default::default() };
            let title = crate::dock_page::entries().into_iter().find(|e| e.field == "dock_autohide").unwrap().title;
            assert_eq!(reset_lines(&s, &changed_on(&s, Sub::DockGeneral), "Dock"), [format!("{title}: {} → {}", word(s.dock_autohide), word(d.dock_autohide))]);
            // nothing changed, nothing listed
            assert!(reset_lines(&d, &changed_on(&d, Sub::FilesView), "Görünüm").is_empty());
        });
    }

    /// Changed settings that have no label: with no line named before it, the count says the page ("and 2 more settings" alone
    /// said nothing); after a named line, "and N more" counts them.
    #[test]
    fn unlabelled_changes_are_counted_with_the_page_name() {
        use crate::settings_nav::Sub;
        use crate::settings_reset::changed_on;
        crate::dock_page::while_turkish(|| {
            let d = Settings::default();
            let unlabelled = ["preview_width", "preview_height"];
            assert!(unlabelled.iter().all(|f| !LABELS.iter().any(|(k, ..)| k == f)), "the test needs fields with no label");
            let s = Settings { preview_width: d.preview_width + 40., preview_height: d.preview_height + 40., ..Default::default() };
            let changed = changed_on(&s, Sub::FilesPreview);
            assert_eq!(changed.len(), 2, "{changed:?}");
            assert_eq!(reset_lines(&s, &changed, "Önizleme bölmesi"), ["Önizleme bölmesi sayfasının ayarları: 2"]);
            // one of them beside a labelled switch: the switch by its label, the other counted after it
            let s = Settings { preview_width: d.preview_width + 40., preview_open: !d.preview_open, ..Default::default() };
            let lines = reset_lines(&s, &changed_on(&s, Sub::FilesPreview), "Önizleme bölmesi");
            assert_eq!(lines.len(), 2, "{lines:?}");
            assert_eq!(lines[1], "ve 1 ayar daha");
        });
    }

    /// More changes than the dialog names: the first `RESET_LINES` by label, then one line counting the rest and the fields that
    /// have no label.
    #[test]
    fn a_long_reset_list_counts_the_rest() {
        use crate::settings_nav::Sub;
        use crate::settings_reset::{changed_on, fields_on};
        crate::dock_page::while_turkish(|| {
            let page = fields_on(Sub::FilesView);
            let switches: Vec<&str> = LABELS.iter().filter(|(f, _, shown)| *shown == Shown::Switch && page.contains(f)).map(|(f, ..)| *f).collect();
            assert!(switches.len() > RESET_LINES, "the test needs more switches than lines");
            // every one of them turned the other way, through the file as a table (they are plain booleans)
            let mut table = toml::Table::try_from(Settings::default()).unwrap();
            for f in &switches {
                let on = table.get(*f).and_then(|v| v.as_bool()).unwrap();
                table.insert(f.to_string(), toml::Value::Boolean(!on));
            }
            let s = Settings::parse_lenient_pub(&toml::to_string(&table).unwrap()).unwrap();
            let changed = changed_on(&s, Sub::FilesView);
            let lines = reset_lines(&s, &changed, "Görünüm");
            assert_eq!(lines.len(), RESET_LINES + 1, "{lines:?}");
            let rest = changed.len() - RESET_LINES;
            assert_eq!(lines.last().unwrap(), &format!("ve {rest} ayar daha"));
        });
    }
    /// The `t!()` sources of the Settings pages, as they stand in the code: (file, line, source with its escapes undone).
    fn page_texts() -> Vec<(&'static str, usize, String)> {
        let files = [
            ("settings_view.rs", include_str!("settings_view.rs")),
            ("dock_page.rs", include_str!("dock_page.rs")),
            ("desktop_page.rs", include_str!("desktop_page.rs")),
            ("addons_page.rs", include_str!("addons_page.rs")),
            ("open_rules_page.rs", include_str!("open_rules_page.rs")),
            ("settings_spec.rs", include_str!("settings_spec.rs")),
            ("settings_search.rs", include_str!("settings_search.rs")),
            ("settings_related.rs", include_str!("settings_related.rs")),
            ("settings_overview.rs", include_str!("settings_overview.rs")),
            ("settings_changed.rs", include_str!("settings_changed.rs")),
            ("settings_risky.rs", include_str!("settings_risky.rs")),
            ("settings_cards.rs", include_str!("settings_cards.rs")),
        ];
        let mut out = Vec::new();
        for (name, src) in files {
            for (i, _) in src.match_indices("t!(\"") {
                // (`format!(` ends in the same letters)
                if src[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let mut text = String::new();
                let mut chars = src[i + 4..].chars();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => text.push('\n'),
                            Some(e) => text.push(e),
                            None => break,
                        },
                        c => text.push(c),
                    }
                }
                out.push((name, src[..i].lines().count(), text));
            }
        }
        out
    }

    /// Guard 8 of the design (5.2): every text of the Settings pages, and every page and category name, has its English, and none is
    /// an English text standing in for the Turkish source. Such a source shows in English in all 47 languages, because the
    /// translations are made from the Turkish (design 2.5; there were sixteen, "Hide system tray icon" among them). The names in
    /// `SAME_IN_BOTH` read the same in Turkish and English; the list may only get shorter.
    #[test]
    fn every_settings_text_has_a_turkish_source_and_its_english() {
        const SAME_IN_BOTH: &[&str] = &[
            "Dock", "Alt+Tab", "HyperTask", "HyperSearch", "HyperIsland", "HyperMouse", "hyperdownload", "Ferry", "inalterm", "hypersnip", "hyperdrive",
            "Terminal", "Normal", "SATA SSD", "NVMe SSD",
        ];
        let en: HashMap<&str, &str> = crate::i18n_en::EN.iter().copied().collect();
        let mut texts = page_texts();
        for i in crate::settings_nav::SUBS.iter() {
            texts.push(("settings_nav.rs", 0, i.name.to_string()));
            texts.push(("settings_nav.rs", 0, i.blurb.to_string()));
        }
        for c in crate::settings_nav::CATS.iter() {
            texts.push(("settings_nav.rs", 0, c.2.to_string()));
        }
        assert!(texts.len() > 1000, "the pages' texts were read ({})", texts.len());
        let mut used = HashSet::new();
        for (file, line, text) in &texts {
            // (a name needs no English line: `t` gives the source back when there is none)
            if SAME_IN_BOTH.contains(&text.as_str()) {
                used.insert(text.as_str());
                continue;
            }
            let english = en.get(text.as_str()).unwrap_or_else(|| panic!("{file}:{line}: no English for {text:?}"));
            assert!(*english != text.as_str(), "{file}:{line}: {text:?} is English in the Turkish source");
        }
        for name in SAME_IN_BOTH {
            assert!(used.contains(name), "{name:?} is no longer a Settings text: take it off the list");
        }
    }

    /// Design 4.13 / 5.2 #9 (M31): the link a row's "Copy link" copies opens that row's page and names the row, for every setting
    /// that has a row; with the page part in capitals too.
    #[test]
    fn every_copied_link_opens_its_page_at_its_row() {
        let mut n = 0;
        for pl in PLACEMENT.iter().filter(|pl| matches!(pl.role, Role::Hero | Role::Top | Role::Child)) {
            let Some(page) = pl.page else { continue };
            let link = link_of(pl.field).unwrap();
            let arg = link.strip_prefix("rustyfiles.exe --settings=").expect("the command line");
            for arg in [arg.to_string(), arg.replacen(page.address(), &page.address().to_uppercase(), 1)] {
                let target = crate::settings_nav::place_from_arg(&arg);
                assert_eq!(target.place.and_then(|p| p.sub), Some(crate::settings_nav::drawn_on(page)), "{link}");
                assert_eq!(target.id.as_deref(), Some(pl.field), "{link}");
            }
            n += 1;
        }
        assert!(n > 300, "only {n} links");
        assert_eq!(link_of("settings_recent"), None, "bookkeeping has no row to link to");
    }

    /// Design 4.14 (M31): "Renamed from" for two versions, "Moved here" for one; a beta counts as its version.
    #[test]
    fn the_trail_is_shown_until_its_version() {
        assert!(trail_shown("1.3.4-beta.3", "1.3.6"));
        assert!(trail_shown("1.3.6", "1.3.6"));
        assert!(!trail_shown("1.3.7", "1.3.6"));
        assert!(!trail_shown("1.4.0-beta.1", "1.3.6"));
        assert!(trail_shown("garbage", "1.3.6"), "an unreadable version keeps the line");
        // (no check of the running version against the two: a plain version bump past them would turn the tests red, while the lines
        // only stop showing then, which is what they are for; review of M31)
        assert!(trail_shown(MOVED_UNTIL, RENAMED_UNTIL), "the moves go before the renames");
        let en: HashSet<&str> = crate::i18n_en::EN.iter().map(|(k, _)| *k).collect();
        let mut subs = HashSet::new();
        for (sub, old) in MOVED_HERE {
            assert!(subs.insert(*sub), "{sub:?} twice");
            assert!(en.contains(old), "{old} has no English");
        }
        crate::dock_page::while_turkish(|| assert!(moved_line(crate::settings_nav::Sub::DockLeft).unwrap().contains("Dock: sol ada")));
        assert!(moved_line(crate::settings_nav::Sub::Overview).is_none());
    }
}
