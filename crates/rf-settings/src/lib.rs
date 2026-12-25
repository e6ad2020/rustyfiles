//! Persistent user settings (%APPDATA%\rustyfiles\settings.toml) as a GPUI global: the values, their defaults, reading, migrating
//! and writing the file. What a change DOES in the program (`apply_side_effects`, `update`) stays in rf-app's `settings.rs`.

#[cfg(target_os = "linux")]
extern crate rf_linux as rf_win;

pub mod appearance;
pub mod dock_parts;
pub mod keybindings;
pub mod merge;
pub mod quick_command;
pub mod size_pref;

/// How many files the quick search lists by default, and at most (Settings → Quick search).
pub const DEFAULT_FILE_RESULT_LIMIT: usize = 7;
pub const MAX_FILE_RESULT_LIMIT: usize = 60;

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use gpui::{Global, Pixels, Window, px};
use serde::{Deserialize, Serialize};

pub use rf_i18n::Lang;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    #[default]
    System,
    Light,
    Dark,
    /// Pure black for OLED screens: black surfaces, white text, no see-through material (issue 45: "A true black background
    /// (#000000). Pure white text (#FFFFFF)").
    Black,
}

impl ThemePref {
    /// The value as settings.toml stores it, which is also what an add-on is given in `--theme`.
    pub fn code(self) -> &'static str {
        match self {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
            ThemePref::Black => "black",
        }
    }
}

/// Generic file icons: the shell's current pictures or a freedesktop pack in `icon-themes/`.
/// Old settings have no key and stay on `Windows`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IconThemePref {
    #[default]
    Windows,
    Freedesktop,
    /// Value written by the discarded local XP build. Kept so that settings file still loads; behaves like `Windows`.
    #[serde(other)]
    Legacy,
}

/// Which pane goes when dual pane is switched off (discussion 970: "the right column is always closed").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DualPaneClose {
    /// The right (or lower) pane, as always.
    #[default]
    Right,
    Left,
    /// The pane that is not in use: the one with the focus stays.
    Inactive,
}

/// Which programs' commands the right-click menu lists: those of Windows 11's new menu (packaged apps: Terminal, Notepad, NanaZip…),
/// those of the classic menu (the shell extensions "Show more options" lists, Windows' own among them), or both, as before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProgramCommands {
    #[default]
    Both,
    NewMenu,
    Classic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DefaultView {
    Details,
    Grid,
    Columns,
    /// The List view (names in columns, filled top to bottom; issue 465).
    List,
    /// The Cards view (wide tiles with type and size beside the picture; issue 893).
    Cards,
    /// Picks per folder, like Explorer's folder types: mostly pictures/videos → grid, Pictures
    /// and Videos → grid, Downloads → newest first in date groups, otherwise details.
    #[default]
    Adaptive,
}

/// Checking copies after they are written (our engine).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CopyVerify {
    #[default]
    Off,
    /// Size and modification time.
    Quick,
    /// Every byte, read back from the disk.
    Full,
}

impl CopyVerify {
    pub fn engine(self) -> rf_win::fastcopy::Verify {
        match self {
            CopyVerify::Off => rf_win::fastcopy::Verify::Off,
            CopyVerify::Quick => rf_win::fastcopy::Verify::Quick,
            CopyVerify::Full => rf_win::fastcopy::Verify::Full,
        }
    }
}

/// The format a picture from the clipboard is written in when it is pasted as a file (issue 2795).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PasteImageFormat {
    /// Lossless, how it always was.
    #[default]
    Png,
    /// Smaller file, no transparency (the picture is laid on black).
    Jpeg,
    /// Smaller file, transparency kept (lossless WebP).
    Webp,
}

impl PasteImageFormat {
    pub fn ext(self) -> &'static str {
        match self {
            PasteImageFormat::Png => ".png",
            PasteImageFormat::Jpeg => ".jpg",
            PasteImageFormat::Webp => ".webp",
        }
    }
}

/// Where the progress of a running copy, move or delete is shown besides the Status Center
/// (whose button always has a progress ring).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TransferProgress {
    /// A strip in the status bar of every window.
    #[default]
    StatusBar,
    /// A card at the bottom right corner of the window's content.
    #[serde(rename = "card")]
    FloatingCard,
    /// Only in the Status Center (how it was before).
    #[serde(rename = "statuscenter")]
    StatusCenter,
}

/// How the "Recent changes heatmap" shows an item's age (Settings → Appearance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum HeatStyle {
    /// The whole box of the item is tinted.
    #[default]
    Row,
    /// Details has a column of its own with the age in a coloured badge, as One Commander's "Color File Age"; the rows stay plain.
    /// The other views, with no column to put it in, keep the tint.
    Column,
}

/// Which side the windows are laid out from (Settings → General, beside the language). Issue 4866: a Persian user wanted the
/// menus in Persian with the sidebar on the left, as in English; anyone can as well choose right to left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LayoutDirection {
    /// The language's own direction: right to left for Arabic, Hebrew and Persian (the behaviour before the setting).
    #[default]
    Auto,
    Ltr,
    Rtl,
}

impl LayoutDirection {
    /// Whether the windows are laid out right to left with this choice and the interface language `lang`.
    pub fn is_rtl(self, lang: Lang) -> bool {
        match self {
            Self::Auto => lang.resolve().is_rtl(),
            Self::Ltr => false,
            Self::Rtl => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DatePref {
    /// "5 dakika önce" for recent items.
    #[default]
    Application,
    System,
    Universal,
}

/// A window's tabs saved under a name, to open again later in a window of their own (issue 41: "a feature to save or load sessions
/// (similar to the Lister feature in Directory Opus)"). Written as the last session is: `session_tabs`, `session_panes`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamedSession {
    pub name: String,
    pub tabs: Vec<String>,
    pub panes: Vec<SessionPane>,
    pub active: usize,
    /// Which of the tabs were pinned or had a name of their own (see [`SessionTabMark`]).
    pub marks: Vec<SessionTabMark>,
}

/// A tab of the saved session that is pinned or has a name of its own. Kept apart from `session_tabs` (a list of places) so a settings
/// file from before tabs could be pinned or named still loads: it simply has none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionTabMark {
    /// The tab it belongs to: an index into `session_tabs`.
    pub tab: usize,
    pub pinned: bool,
    /// The name the user gave the tab ("" = none, the folder's name shows).
    pub name: String,
}

/// A group of folders in the sidebar (`Settings::sidebar_groups`): its name, its folders in the user's order, and whether it is folded
/// shut with a click on its heading. Groups are told apart by their names, which are kept unique (`sidebar_groups::checked_name`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidebarGroup {
    pub name: String,
    pub folders: Vec<std::path::PathBuf>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
}

/// A project (`Settings::projects`): a set of pinned folders and folder groups under a name of its own. The open project's folders are
/// in `Settings::pinned` and `Settings::sidebar_groups` meanwhile, and its lists here are empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub name: String,
    /// 0xRRGGBB
    pub color: u32,
    pub pinned: Vec<std::path::PathBuf>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<SidebarGroup>,
}

/// The second pane of a tab in the saved session (issue 20: a window split in two came back with one pane, at the left pane's
/// folder; only the left pane of each tab was written).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionPane {
    /// The tab it belongs to: an index into `session_tabs`.
    pub tab: usize,
    /// Where it was, written the way a tab of `session_tabs` is ("" = Home).
    pub location: String,
    /// It was the pane with the focus (the toolbar, the sidebar and the status bar acted on it).
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum StartupPref {
    /// Reopen last session's tabs.
    #[default]
    Continue,
    /// One Home tab.
    NewTab,
    /// The folders in `startup_pages`.
    Pages,
}

/// Settings → Appearance → Animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AnimPref {
    /// Follow Windows (Settings → Accessibility → Visual effects → Animation effects).
    #[default]
    System,
    On,
    Off,
}

/// Settings → Appearance → Tabs: how inactive tabs are separated visually from each other (issue 5765).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum InactiveTabStyle {
    #[default]
    Off,
    Dividers,
    ThickDividers,
    Outlines,
    Pills,
}

/// The desktop selection fade's default: Kirigami's short duration, which Plasma's rubber band fades over.
pub fn default_selection_fade_ms() -> u16 {
    100
}

/// The desktop selection fade as used: the setting clamped to what the slider offers (0 to 400 ms).
pub fn selection_fade_ms(s: &Settings) -> u16 {
    s.selection_fade_ms.min(400)
}

/// Settings > General > Seasonal: how thick the falling snow on the desktop is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SnowDensity {
    Light,
    #[default]
    Normal,
    Heavy,
}

impl SnowDensity {
    /// Flakes on a 1920x1080 desktop; other sizes scale by area (`seasonal::flakes`).
    pub fn flakes(self) -> u16 {
        match self {
            SnowDensity::Light => 60,
            SnowDensity::Normal => 120,
            SnowDensity::Heavy => 220,
        }
    }
}

/// The falling snow as the user set it: how many flakes on a 1920x1080 desktop, and size, speed and sway as percents of
/// the shipped snow. Every value is cut to its range when read (`Settings::snow`), so a hand-edited file cannot ask for
/// more than the desktop can draw cheaply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnowConfig {
    pub amount: u16,
    pub size: u16,
    pub speed: u16,
    pub sway: u16,
}

impl Default for SnowConfig {
    fn default() -> Self {
        SnowConfig { amount: 180, size: 100, speed: 100, sway: 100 }
    }
}

impl SnowConfig {
    pub const AMOUNT: (u16, u16) = (20, 320);
    pub const SIZE: (u16, u16) = (50, 200);
    pub const SPEED: (u16, u16) = (25, 250);
    pub const SWAY: (u16, u16) = (0, 200);

    pub fn clamped(self) -> Self {
        SnowConfig {
            amount: self.amount.clamp(Self::AMOUNT.0, Self::AMOUNT.1),
            size: self.size.clamp(Self::SIZE.0, Self::SIZE.1),
            speed: self.speed.clamp(Self::SPEED.0, Self::SPEED.1),
            sway: self.sway.clamp(Self::SWAY.0, Self::SWAY.1),
        }
    }
}

/// Settings → Appearance → Window → Folder transition animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FolderAnimPref {
    /// No folder content transition (default).
    #[default]
    Off,
    /// Context-aware WinUI 3 motion: right-to-left on subfolder/Forward, left-to-right on Back/Up, bottom-to-top on tabs/jumps.
    Auto,
    /// Slide gently from bottom to top on every folder or tab transition.
    BottomToTop,
    /// Slide gently from top to bottom on every folder or tab transition.
    TopToBottom,
    /// Slide gently from right to left on every folder or tab transition.
    RightToLeft,
    /// Slide gently from left to right on every folder or tab transition.
    LeftToRight,
}

impl FolderAnimPref {
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Auto => 1,
            Self::BottomToTop => 2,
            Self::TopToBottom => 3,
            Self::RightToLeft => 4,
            Self::LeftToRight => 5,
        }
    }

    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Auto,
            2 => Self::BottomToTop,
            3 => Self::TopToBottom,
            4 => Self::RightToLeft,
            5 => Self::LeftToRight,
            _ => Self::Off,
        }
    }

    pub const fn is_on(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// Settings -> Dock: how much the dock's icons grow under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockMagnify {
    /// They stay as they are.
    Off,
    /// They stay as they are, and the one under the pointer stands on a rounded plate, as on Windows' taskbar.
    Highlight,
    /// The icon under the pointer grows to 1.25 times.
    Subtle,
    /// To 1.55 times, like the Mac's dock.
    #[default]
    Full,
}

/// Backdrop strip behind the Dock in the reserved screen band while a maximised window is on that monitor (or always when `dock_backdrop_always` is on; issue 984).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DockMaximizedBackdrop {
    /// No backdrop strip behind the floating islands.
    #[default]
    Off,
    /// Liquid HyperGlass bar stretching from the middle island's rounded glass to fill the reserved band borderlessly.
    MergeBar,
    /// Live DWM Acrylic blur with a subtle theme tint.
    Blur,
    /// Seamless opaque theme bar with smooth fade.
    Solid,
}

impl DockMaximizedBackdrop {
    /// Whether the backdrop host's background tasks should run (nothing runs while Off; issue 1065).
    pub fn is_on(self) -> bool {
        self != DockMaximizedBackdrop::Off
    }

    /// Whether this choice depends on watching for maximised windows (`ZoomWatch` in `dock::thin`; unnecessary while `always` keeps the
    /// bar shown, unless `hide_maximized` needs the state to step the bar back).
    pub fn needs_maximized_watch(self, always: bool, hide_maximized: bool) -> bool {
        self.is_on() && (!always || hide_maximized)
    }

    /// Whether this choice may be selected in Settings while `always` ("Always one bar") is on (`Off` is disabled while always-on).
    pub fn allowed_when_always(self, always: bool) -> bool {
        !always || self.is_on()
    }
}

impl DockMagnify {
    /// What the dock's magnification takes.
    pub fn strength(self) -> rf_win::dock::magnify::Strength {
        use rf_win::dock::magnify::Strength;
        match self {
            DockMagnify::Off | DockMagnify::Highlight => Strength::Off,
            DockMagnify::Subtle => Strength::Subtle,
            DockMagnify::Full => Strength::Full,
        }
    }

    /// Whether the icon under the pointer gets a plate instead of growing.
    pub fn highlights(self) -> bool {
        self == DockMagnify::Highlight
    }
}

/// Settings -> Dock: the left island's search, as Windows 11's taskbar offers it (issue 41: "Add an option to show/hide search bar
/// on taskbar"). `Icon` is the button a narrow secondary monitor already gets; `Hidden` leaves the Start logo (and, on the primary
/// monitor, the weather).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockSearch {
    #[default]
    Field,
    Icon,
    Hidden,
}

/// The task buttons' title size in the One bar unless the user chose another (`Settings::dock_window_title_size`).
pub const DOCK_WINDOW_TITLE_SIZE: u8 = 12;

/// The edge on which the dock is placed. Older settings keep the bottom dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockPosition {
    #[default]
    Bottom,
    Right,
}

impl DockPosition {
    pub fn edge(self) -> rf_win::dock::layout::DockEdge {
        match self {
            Self::Bottom => rf_win::dock::layout::DockEdge::Bottom,
            Self::Right => rf_win::dock::layout::DockEdge::Right,
        }
    }
}

/// Settings -> Dock: which dock shows which running app when there is a dock on every monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DockAppsWhere {
    /// Every dock shows the pinned apps and every running app.
    #[default]
    All,
    /// The pins are on every dock; a running app that is not pinned is only on the dock of the monitor its window is on, and a pinned
    /// app's running mark only there.
    Window,
    /// The main screen's dock shows every running app, the other screens' docks only the apps whose windows are on them (pins on
    /// every dock), as Windows' taskbar can do (issue 907).
    Main,
}

impl DockAppsWhere {
    /// The rule `rf_win::dock::monitors` works with, on the main screen's dock (`home`) or another's.
    pub fn rule_on(self, home: bool) -> rf_win::dock::monitors::AppsWhere {
        match self {
            DockAppsWhere::All => rf_win::dock::monitors::AppsWhere::Everywhere,
            DockAppsWhere::Main if home => rf_win::dock::monitors::AppsWhere::Everywhere,
            DockAppsWhere::Window | DockAppsWhere::Main => rf_win::dock::monitors::AppsWhere::WindowMonitor,
        }
    }

    /// The rule on a screen that is not the main one.
    pub fn rule(self) -> rf_win::dock::monitors::AppsWhere {
        self.rule_on(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackdropPref {
    /// Default, like Explorer: a quiet desktop tint.
    #[default]
    Mica,
    /// Files' default: a more colorful variant of Mica.
    MicaAlt,
    Acrylic,
    Solid,
    /// The screen behind the window, bent and frosted like glass (rf_win::glass); drawn by the graphics card only (`glass_gpu`).
    /// An older version does not know this value and reads the field as the default (Mica);
    /// the other settings are kept (see `parse_lenient`).
    Glass,
}

/// The material for the app's popup menus. Colors come from the theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MenuMaterial {
    #[default]
    #[serde(alias = "auto")]
    Automatic,
    Mica,
    Solid,
    MicaAlt,
    Acrylic,
    Glass,
}

/// The size of the command bar's pictures (issue 248).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolbarIconSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// Hızlı Bakış penceresinin arka planı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LookBackdrop {
    #[default]
    Mica,
    Acrylic,
    Tabbed,
    /// Düz renk (tema rengi ya da `look_backdrop_color`).
    None,
}

/// Hızlı Bakış resim görüntüleyicisinin zemini.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LookImageTheme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DeletePref {
    Always,
    /// Only for permanent deletes (the Recycle Bin can undo the rest) — Explorer's behaviour.
    #[default]
    PermanentOnly,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ClickPref {
    #[default]
    Never,
    /// Only the folder tiles on Home open on one click; folder views keep the double click (issue 3544).
    Home,
    Folders,
    Always,
}

/// Which releases the updater takes (Settings, About, "Update channel"): Stable takes full releases only, Canary also takes
/// the betas published before a release, Nightly also takes the daily builds from main when they exist. Backwards-compatible
/// with the old beta switch: `false` loads as Stable and `true` as Canary, and those two save back as booleans so older
/// builds keep reading the file unchanged; only Nightly saves as a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateChannel {
    #[default]
    Stable,
    Canary,
    Nightly,
}

impl UpdateChannel {
    /// Whether a release version belongs to this channel: Stable is a full release, Canary adds the betas, Nightly adds
    /// everything, the nightly builds included. A pre-release that is neither beta nor nightly (an alpha, say) is Nightly's
    /// alone, so a new kind of test build never reaches Canary by surprise. Pure.
    pub fn accepts(self, version: &str) -> bool {
        let v = version.trim().trim_start_matches('v').split('+').next().unwrap_or("");
        let Some((_, pre)) = v.split_once('-') else { return true };
        match self {
            Self::Stable => false,
            Self::Canary => pre.starts_with("beta"),
            Self::Nightly => true,
        }
    }

    /// The channel a copy effectively follows: a copy that IS a beta or a nightly build follows at least its own channel
    /// whatever the setting says, or whoever installed one by hand would stay on it with no way on until a release newer
    /// than it. Pure.
    pub fn effective(self, this_version: &str) -> Self {
        let v = this_version.trim().trim_start_matches('v').split('+').next().unwrap_or("");
        let own = match v.split_once('-') {
            None => Self::Stable,
            Some((_, pre)) if pre.starts_with("beta") => Self::Canary,
            Some(_) => Self::Nightly,
        };
        // Stable < Canary < Nightly by declaration order of the match below, not by discriminant tricks
        match (self, own) {
            (Self::Nightly, _) | (_, Self::Nightly) => Self::Nightly,
            (Self::Canary, _) | (_, Self::Canary) => Self::Canary,
            _ => Self::Stable,
        }
    }
}

impl Serialize for UpdateChannel {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Stable => serializer.serialize_bool(false),
            Self::Canary => serializer.serialize_bool(true),
            Self::Nightly => serializer.serialize_str("nightly"),
        }
    }
}

impl<'de> Deserialize<'de> for UpdateChannel {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = UpdateChannel;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a boolean or one of \"stable\", \"canary\", \"nightly\"")
            }
            fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Self::Value, E> {
                Ok(if v { UpdateChannel::Canary } else { UpdateChannel::Stable })
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                match v.trim().to_ascii_lowercase().as_str() {
                    "stable" | "public" | "false" => Ok(UpdateChannel::Stable),
                    "canary" | "beta" | "tester" | "true" => Ok(UpdateChannel::Canary),
                    "nightly" | "dev" | "development" => Ok(UpdateChannel::Nightly),
                    _ => Err(E::invalid_value(serde::de::Unexpected::Str(v), &self)),
                }
            }
        }
        deserializer.deserialize_any(Visitor)
    }
}

/// Settings › Files & folders › "Windows' icons while pictures load": which items show Windows' icon for their type (a folder's, a
/// file type's, a custom one) until their own picture comes, and in the preview pane when they have none (issue 695).
///
/// Backwards-compatible with the original boolean setting: `false` loads as [`Self::Off`] and `true` loads as [`Self::All`], and those
/// two save back as booleans so older builds keep reading the file unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaceholderIconsPref {
    #[default]
    Off,
    Folders,
    Files,
    All,
}

impl PlaceholderIconsPref {
    /// Whether an item (`is_dir`: folder vs file/image) uses Windows' icon while its own picture loads.
    pub fn applies(self, is_dir: bool) -> bool {
        match self {
            Self::Off => false,
            Self::Folders => is_dir,
            Self::Files => !is_dir,
            Self::All => true,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Folders => 1,
            Self::Files => 2,
            Self::All => 3,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Folders,
            2 => Self::Files,
            3 => Self::All,
            _ => Self::Off,
        }
    }
}

impl Serialize for PlaceholderIconsPref {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Off => serializer.serialize_bool(false),
            Self::Folders => serializer.serialize_str("folders"),
            Self::Files => serializer.serialize_str("files"),
            Self::All => serializer.serialize_bool(true),
        }
    }
}

impl<'de> Deserialize<'de> for PlaceholderIconsPref {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl serde::de::Visitor<'_> for Visitor {
            type Value = PlaceholderIconsPref;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a boolean or one of \"off\", \"folders\", \"files\", \"all\"")
            }

            fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Self::Value, E> {
                Ok(if v { PlaceholderIconsPref::All } else { PlaceholderIconsPref::Off })
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                match v.trim().to_ascii_lowercase().as_str() {
                    "off" | "none" | "never" | "false" => Ok(PlaceholderIconsPref::Off),
                    "folders" | "folder" => Ok(PlaceholderIconsPref::Folders),
                    "files" | "file" => Ok(PlaceholderIconsPref::Files),
                    "all" | "both" | "always" | "true" => Ok(PlaceholderIconsPref::All),
                    _ => Err(E::invalid_value(serde::de::Unexpected::Str(v), &self)),
                }
            }
        }
        deserializer.deserialize_any(Visitor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum IdePref {
    #[default]
    GitRepos,
    Always,
    Never,
}

/// Which of our own entries the context menu shows (Settings → General → Context menu).
/// Where an archive opens when it is opened like a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveOpen {
    /// In the same tab, as a folder does.
    #[default]
    Here,
    NewTab,
    NewWindow,
    /// In the second pane of the split view (discussion 3003): the archive on the right, the folder the user was in on the left.
    OtherPane,
}

/// What a drag without Ctrl or Shift does to files (issue 466).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlainDrag {
    /// As Windows does: a move on the same drive, a copy to another.
    #[default]
    Auto,
    Move,
    Copy,
}

/// What a click on "Çıkar" itself does (Discord, 2026-11-29, after hearing that a click on Compress compresses at once: "It'd also be
/// cool to do the same with the Extract option").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QuickExtract {
    /// A click only opens the submenu.
    Menu,
    /// Into a new folder named after the archive ("Klasöre çıkar").
    #[default]
    Named,
    /// Its own folder when everything is under one folder, else a new one ("Akıllı çıkar").
    Smart,
    /// Into the archive's own folder ("Buraya çıkar").
    Here,
}

/// What an extraction does with a file whose name is taken (discussion 1580).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExtractTaken {
    /// The question a copy asks.
    #[default]
    Ask,
    Replace,
    Skip,
    KeepBoth,
}

/// Which answer of a copy's "already exists" question is the highlighted one in the operation's card (issue 4492: Keep both was the
/// only one, and a click on it out of habit left an update that was meant to replace the old files undone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPrimary {
    /// As it always was.
    #[default]
    KeepBoth,
    Replace,
    Skip,
}

/// The format a click on "Sıkıştır" compresses in (Discord, 2026-11-20: "a default zipping method setting in settings").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QuickCompress {
    /// A click only opens the submenu, as before.
    Menu,
    #[default]
    Zip,
    SevenZ,
    TarZst,
    TarGz,
    Tar,
    /// WinRAR's format, through its Rar.exe (only when WinRAR is installed).
    Rar,
}

/// What the "Create archive" dialog last made, for the next one to start with (never the password).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchiveChoices {
    /// The format by its extension: "zip", "7z", "tar.zst", "tar.gz", "tar" or "rar". Empty (never made one): ZIP.
    pub format: String,
    /// The compression level as 7-Zip counts it: 0 none, 1 fast, 5 normal, 9 the most. `None`: normal.
    pub level: Option<u32>,
    /// The size of a part in bytes. 0: the list's own first choice.
    pub part: u64,
    /// That size as it was typed when it was one's own ("250 MB"); empty when it came from the list.
    pub own: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenuPrefs {
    pub open_in_new_tab: bool,
    /// Show "Open in new tab in background": a tab that opens without switching to it, whatever the
    /// "always switch to a new tab" setting says. Off by default: while it is shown, "Open in new tab" becomes a row of its own.
    pub open_in_background_tab: bool,
    pub open_in_new_window: bool,
    pub copy_path: bool,
    pub create_shortcut: bool,
    pub pin: bool,
    pub compress: bool,
    /// "Dönüştür": pictures into another format, next to the originals (the converter).
    pub convert: bool,
    /// The convert ring: resting while dragging files over the folder they come from shows their target formats around the
    /// pointer, and letting go on one converts them (the converter's step 1c, Filee-style).
    pub convert_ring: bool,
    pub tags: bool,
    /// "Seç": select all, none, invert (Discord, 2026-11-29: "a new context sub menu that gives you options to quickly select/de-select
    /// items without having to rely on keyboard shortcuts").
    pub select: bool,
    pub shelf: bool,
    pub terminal: bool,
    /// Explorer's "Send to" (the SendTo folder's entries and the drives) in the first menu. Issue 117.
    pub send_to: bool,
    /// "Yazdır" in the first menu for files Windows can print (issue 1125: "a print shop"). Off by default: it is otherwise under
    /// "Show more options", and most people print from the program.
    pub print: bool,
    /// "Klasöre taşı": the selection into one of this folder's own folders, into a new one (pull request 1103) or into any other. Off
    /// by default, as a new row of the item menu is.
    pub move_to: bool,
    /// The "Git" submenu of a folder's background menu (initialize a repository, clone one). On by default, as it always was;
    /// issue 2114 asked for a way to hide it.
    pub git_menu: bool,
    /// Shell extensions under "Show more options" (off = listed at the bottom of the menu).
    pub shell_submenu: bool,
    /// The row of icon buttons at the top of a menu (cut, copy, paste, rename, share, delete, properties) is gone, and its commands are
    /// ordinary rows with their names and keys at the top of the menu instead. Off. A user asked on 2026-12-14 to turn that row off
    /// ("not that useful to me") and for a longer menu.
    pub quick_as_rows: bool,
    /// A program that puts the same command into Windows 11's new menu and into the classic one (NanaZip does) is listed once: with
    /// this on the classic entry is the one kept, else the new one, as Windows' own first menu shows it. A user on Discord,
    /// 2026-11-24: "Only one item should be present, and we need a switch to select the preference (classic vs. modern)".
    pub prefer_classic_commands: bool,
    /// Which programs' commands are listed (Settings › Menu): both menus', Windows 11's new menu's, or the classic one's.
    pub program_commands: ProgramCommands,
    /// Programs' commands left out one by one (Settings › Menu › "Hidden commands"), by name: without access keys, a trailing
    /// ellipsis or case, as `ctx_menu::plain_title` gives it.
    pub hidden_commands: Vec<String>,
    /// A right click opens Windows' classic menu (the one Shift+right-click gives) instead of ours: for those who set Windows 11 to
    /// the classic menu everywhere (Discord, 2026-11-29).
    pub always_classic: bool,
    /// Shift+right-click opens Windows' classic menu, as it did until issue 833 (off: rustyfiles' menu with every command, which the
    /// settings and tips had promised).
    pub shift_classic: bool,
    /// A right click on Home's recent items opens rustyfiles' own menu, as on any file, instead of Windows' (issue 594).
    pub home_recent_own_menu: bool,
    /// An item's menu is built in the background once the pointer rests on it, so that a right click on it opens at once (the
    /// shell's handlers then run for items never right-clicked too).
    pub prepare_on_hover: bool,
    /// Show the "Open" item in the context menu.
    pub open: bool,
    /// Show the "Properties" item in the context menu.
    pub properties: bool,
    /// Show the "Refresh" item in the context menu.
    pub refresh: bool,
    /// Show the "Show hidden items" item in the context menu.
    pub show_hidden: bool,
    /// Show "Sort" in the empty space's menu (issue 5203); the toolbar's sort button and the column headers stay.
    pub sort: bool,
    /// Show "Group by" there.
    pub group_by: bool,
    /// Show "Show disk usage", there and in a folder's own menu.
    pub disk_usage: bool,
    /// Show "Copy name" there and in an item's menu. It went with `copy_path` before it had a switch and still does, so whoever
    /// turned that one off does not get the row back.
    pub copy_name: bool,
}

impl Default for MenuPrefs {
    fn default() -> Self {
        Self {
            open_in_new_tab: true,
            open_in_background_tab: false,
            open_in_new_window: true,
            copy_path: true,
            create_shortcut: true,
            pin: true,
            compress: true,
            convert: true,
            convert_ring: true,
            tags: true,
            select: true,
            shelf: true,
            terminal: true,
            send_to: true,
            print: false,
            move_to: false,
            git_menu: true,
            shell_submenu: true,
            quick_as_rows: false,
            prefer_classic_commands: false,
            program_commands: ProgramCommands::Both,
            hidden_commands: Vec::new(),
            always_classic: false,
            shift_classic: false,
            home_recent_own_menu: false,
            prepare_on_hover: false,
            open: true,
            properties: true,
            refresh: true,
            show_hidden: true,
            sort: true,
            group_by: true,
            disk_usage: true,
            copy_name: true,
        }
    }
}

/// Details-view columns that can be hidden (name is always shown).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnPrefs {
    /// The order of the Details columns after Name, by name (`folder_view::ColKey`), as dragged by their headers. A column it does
    /// not name stands in its default place after the named ones; empty: the default order. A property column is named by its
    /// canonical name (issue 3781); one that is not named stands after all the others.
    pub order: Vec<String>,
    pub modified: bool,
    pub created: bool,
    pub kind: bool,
    pub size: bool,
    /// Widths (px) of modified, created, type, size; dragged in the header.
    pub widths: [u16; 4],
    pub duration: bool,
    pub duration_width: u16,
    /// Files' "File tag", "Git status" and "Sync status" columns. Git shows only inside a
    /// repository, sync only in folders with cloud files.
    pub tags: bool,
    pub git: bool,
    pub sync: bool,
    /// Widths of tags, git, sync.
    pub extra_widths: [u16; 3],
    /// Width (px) of the heatmap's age column (`HeatStyle::Column`), dragged in the header.
    pub modified_age_width: u16,
    /// Files' commit columns (inside a repository): last commit message, author, date, hash.
    pub git_message: bool,
    pub git_author: bool,
    pub git_date: bool,
    pub git_hash: bool,
    pub git_widths: [u16; 4],
    /// Columns for Windows properties the user added ("Diğer sütunlar…"): `System.Media.Duration:140`
    /// (canonical name, width), in the order they were added (`order` says where they stand). Empty = none, and
    /// then nothing of the property columns runs and the file has no such key.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<String>,
    /// The Name column's width once a divider was dragged (issue 135: dividers work as in Explorer, the columns stand from the left
    /// and the room left over is at the right end). 0: the Name column takes whatever the others leave, as before any drag.
    #[serde(skip_serializing_if = "is_zero_u16")]
    pub name_width: u16,
    /// The Location column's width in search results once its divider was dragged (issue 2417: it had no divider at all, so its
    /// width could not be changed). 0: it shares the free width with the Name column, as before any drag. It is kept apart from
    /// the Type column's width because the two columns stand in the same place in different listings.
    #[serde(skip_serializing_if = "is_zero_u16")]
    pub location_width: u16,
    /// This folder chose which columns are on in it from the header menu or the property chooser. It stays false in Settings
    /// and in a folder entry a resize made. The widths and the order stay with the folder and which columns are on follows
    /// Settings until the folder makes that choice itself (issue 4053).
    #[serde(skip_serializing_if = "is_false")]
    pub chosen_in_folder: bool,
}

pub fn is_hundred(v: &u16) -> bool {
    *v == 100
}

/// The base size (rem) for a text size of `percent`, within 75 % and 125 % of the usual 16 px.
pub fn rem_for(percent: u16) -> f32 {
    16.0 * f32::from(percent.clamp(75, 125)) / 100.0
}

pub fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

pub fn is_false(v: &bool) -> bool {
    !*v
}

pub const DEFAULT_SEARCH_MAX_RESULTS: usize = 50_000;

pub fn default_search_max_results() -> usize {
    DEFAULT_SEARCH_MAX_RESULTS
}

pub fn is_default_search_max_results(v: &usize) -> bool {
    *v == DEFAULT_SEARCH_MAX_RESULTS
}

impl Default for ColumnPrefs {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            modified: true,
            created: false,
            kind: true,
            size: true,
            widths: [150, 150, 150, 100],
            duration: false,
            duration_width: 90,
            tags: true,
            git: true,
            sync: true,
            extra_widths: [130, 120, 150],
            modified_age_width: 84,
            git_message: false,
            git_author: false,
            git_date: false,
            git_hash: false,
            git_widths: [240, 130, 140, 90],
            properties: Vec::new(),
            name_width: 0,
            location_width: 0,
            chosen_in_folder: false,
        }
    }
}

impl ColumnPrefs {
    /// Which columns are on follows Settings until this folder chose them itself. The widths and the order and the chosen
    /// property columns stay as the folder has them (issue 4053).
    pub fn follow_settings(&mut self, settings: &Self) {
        if self.chosen_in_folder {
            return;
        }
        self.modified = settings.modified;
        self.created = settings.created;
        self.kind = settings.kind;
        self.size = settings.size;
        self.tags = settings.tags;
        self.git = settings.git;
        self.sync = settings.sync;
        self.git_message = settings.git_message;
        self.git_author = settings.git_author;
        self.git_date = settings.git_date;
        self.git_hash = settings.git_hash;
    }

    /// A change to which columns are on is the choice of that folder from then on. A width or order change alone is not.
    pub fn note_folder_choice(&mut self, before: &Self) {
        let shown = |c: &Self| {
            (
                c.modified, c.created, c.kind, c.size, c.tags, c.git, c.sync, c.git_message, c.git_author, c.git_date,
                c.git_hash,
            )
        };
        // (a function, not a closure: a closure cannot say that the names borrow from its argument)
        fn names(c: &ColumnPrefs) -> Vec<&str> {
            let mut names: Vec<&str> = c.properties.iter().map(|p| p.split(':').next().unwrap_or(p.as_str())).collect();
            names.sort_unstable();
            names
        }
        if shown(self) != shown(before) || names(self) != names(before) {
            self.chosen_in_folder = true;
        }
    }
}

/// Where the quick search's "search the web" row sends the query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WebSearch {
    #[default]
    Google,
    Bing,
    DuckDuckGo,
    Brave,
    Yandex,
}


/// How the interface is drawn: Auto moves to the CPU while the graphics card is busy and back, Gpu and Cpu stay where they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RendererPref {
    #[default]
    Auto,
    Gpu,
    Cpu,
}


pub fn is_true(b: &bool) -> bool {
    *b
}

pub fn is_default_preview_height(h: &f32) -> bool {
    *h == rf_core::previewpane::BOTTOM_DEFAULT_H
}

/// One item taken out of Home's Recent with the list's checkboxes: the path, and when it was used at that moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenRecent {
    pub path: String,
    pub used_ms: i64,
}

impl HiddenRecent {
    /// Whether this removal hides the same path used at `used_ms`: a later use is newer and shows again.
    pub fn hides(&self, path: &str, used_ms: i64) -> bool {
        self.used_ms >= used_ms && self.path.eq_ignore_ascii_case(path)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NarrowPreviewMode {
    #[default]
    Hide,
    Float,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DialogPlacement {
    /// Centered on the monitor of the app that asked (the old behavior).
    #[default]
    Center,
    /// Top-left of the app's monitor's work area.
    TopLeft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemePref,
    /// UI language (`system` follows the Windows UI language).
    pub language: Lang,
    /// Which side the windows are laid out from; automatic follows the language (issue 4866).
    pub layout_direction: LayoutDirection,
    pub default_view: DefaultView,
    /// The size a folder without a layout of its own opens at (Discussion 730): the row size of Details and List, and the tile size
    /// of the grid, as indexes of their size steps (0 the smallest, 4 the largest).
    pub default_row_size: u8,
    pub default_grid_size: u8,
    pub show_hidden: bool,
    pub preview_open: bool,
    /// The preview pane of the Open/Save dialogs, kept apart from the main windows' (shown until it is closed once: issue 87).
    pub picker_preview_open: bool,
    /// The Open/Save dialogs' sidebar starts as the strip of icons (it opens over the list while hovered); dragged wider in a dialog,
    /// the next dialogs start with it open (issue 473: "keep the sidebar expanded while saving a file").
    pub picker_sidebar_rail: bool,
    /// The Open / Save window shows the main window's material even when it is HyperGlass or Acrylic (off: matte, so the program
    /// it opens over does not show through; a Discord request of 2026-11-30, "hyperglass theme" in the upload window).
    pub picker_see_through: bool,
    /// The Open/Save dialog's size as the user left it (logical px), as Windows' own dialogs remember theirs. Issue 89: "the size of
    /// the file selection window ... is too large for a standard 1920x1080 px laptop screen".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picker_size: Option<[u16; 2]>,
    /// Where the Open/Save window of other apps opens (issue 1022): centered on the monitor of the app that asked, or at the
    /// top-left of that monitor's work area.
    pub dialog_placement: DialogPlacement,
    /// Open / Save dialogs start in the active rustyfiles window's folder when the calling app did not explicitly choose one (issue 5544).
    /// Off by default to preserve per-app remembered folders.
    pub dialog_auto_jump: bool,
    pub sidebar_open: bool,
    /// The sidebar as a narrow strip of icons (drag it narrow to get there).
    pub sidebar_rail: bool,
    /// Pane widths (drag the pane edge to resize).
    pub sidebar_width: f32,
    /// Width used only while the Windows File Explorer look is enabled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explorer_sidebar_width: Option<f32>,
    /// Sidebar sections the user turned off ("drives", "cloud", "libraries", "network", "tags").
    pub sidebar_hidden: Vec<String>,
    /// Sidebar sections folded shut with a click on their heading ("pinned", "folders", "drives", "devices", "cloud", "libraries",
    /// "network", "tags"): the heading stays, the rows under it go (issues 351 and 1050). Not a choice of Settings but where the user left the
    /// sidebar, kept across starts like its width.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sidebar_folded: Vec<String>,
    /// The sidebar's text size, percent of the usual like `text_percent` (87, 93, 100, 112 or 125); 0 = the same as the window's
    /// (issue 266: the sidebar denser without the rest of the window changing).
    #[serde(skip_serializing_if = "is_zero_u16")]
    pub sidebar_text_percent: u16,
    /// Thinner sidebar rows (32 → 24, 36 → 28 in the Windows File Explorer look), for more places without scrolling (issue 266).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sidebar_compact: bool,
    /// The sidebar's rows halfway between the normal and the compact ones (off; discussion 879). `sidebar_compact` wins when both
    /// are on.
    pub sidebar_medium: bool,
    /// The fourth sidebar density choice: shorter rows, no row gaps and smaller section spacing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sidebar_extra_compact: bool,
    /// Folders of the user's own listed in the sidebar's Drives section after the drives (issue 408: a folder a phone is synced to,
    /// a share used every day).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drive_places: Vec<std::path::PathBuf>,
    /// The picture chosen for such a folder (issue 408: "set an icon (or glyph) for each folder that is added to the list as a
    /// Drive"), by its key in `places::DRIVE_PLACE_ICONS`; a folder not named here has the folder's.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub drive_place_icons: Vec<(std::path::PathBuf, String)>,
    /// Groups of folders in the sidebar under names of the user's own, under the pinned folders, as OneCommander has them
    /// (`crate::sidebar_groups`). Shown while `sidebar_groups_on` is; kept when it is switched off. The pins stay a list of their own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sidebar_groups: Vec<SidebarGroup>,
    /// The sidebar's folder groups and their New group button (Settings › Appearance › Sidebar sections; off by default).
    pub sidebar_groups_on: bool,
    /// Projects: sets of pinned folders of which the sidebar shows one at a time (off by default).
    pub projects_on: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<Project>,
    /// The open project's name; `None`: the folders pinned outside the projects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_open: Option<String>,
    /// While a project is open: `pinned` and `sidebar_groups` as they are outside the projects.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projects_outside_pinned: Option<Vec<PathBuf>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub projects_outside_groups: Vec<SidebarGroup>,
    /// Sections of the Home page that are hidden: "quick", "drives", "devices", "tags",
    /// "network", "recent".
    pub home_hidden: Vec<String>,
    /// The Home page's drives are three groups, as in This PC: local disks, removable drives (USB, discs) and network drives (off: one list).
    /// A group can be hidden on its own with `home_hidden` ("drives_local", "drives_removable", "drives_network").
    pub home_split_drives: bool,
    /// The Home page's drives are rows of a table, as This PC's Details view has them (name, a bar of how full, total size, free
    /// space, file system), instead of cards. Off. A user asked for it on 2026-12-14, with a picture of This PC.
    pub home_drives_list: bool,
    /// "Clear" on Home's recent items: only items used after this moment are listed (Windows'
    /// own list of recent items is left alone).
    pub recent_cleared_ms: i64,
    /// Items taken out of Home's Recent one by one (the list's checkboxes): the path and the moment they were used then. A later
    /// use of the same path is newer and shows again.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_hidden: Vec<HiddenRecent>,
    /// A recent item taken off Home with "Remove from recent items" (issue 2360): (its place, when it was taken off in ms).
    /// An item used again after that moment comes back; Windows' own list of recent items is left alone, as with the clear above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_removed: Vec<(std::path::PathBuf, i64)>,
    /// The last searches run with Enter (newest first, ten at most): offered under the empty
    /// search box.
    pub search_history: Vec<String>,
    /// The most hits one search returns. Set in settings.toml for folders and shares with more files than the default holds.
    #[serde(default = "default_search_max_results", skip_serializing_if = "is_default_search_max_results")]
    pub search_max_results: usize,
    /// Buttons of the command bar that are hidden ("new", "cut", "copy", "paste", "rename",
    /// "share", "delete", "props", "filter", "sort", "view", "preview").
    pub toolbar_hidden: Vec<String>,
    /// Buttons of the command bar that are off unless asked for ("newfolder", "terminal",
    /// "hidden", "refresh").
    pub toolbar_extra: Vec<String>,
    /// The order of the command bar's left group, with "sep" for a line (`toolbar_layout`; issues 373, 248, 258). Empty: the
    /// default order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub toolbar_order: Vec<String>,
    /// The order of the bar's right group (filter, sort, view, preview: `toolbar_layout::right_order`, issue 405). Empty: the default.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub toolbar_right_order: Vec<String>,
    /// How each command bar button is shown, "name=icon|text|both" (`toolbar_layout::Look`, issue 374). A button not named here is
    /// drawn as it always was.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub toolbar_look: Vec<String>,
    /// The size of the command bar's pictures (issue 248).
    pub toolbar_icon_size: ToolbarIconSize,
    /// The command bar's pictures are Windows' own (the Explorer look's) in the other look too (issue 382). Off.
    pub toolbar_windows_icons: bool,
    /// The sidebar's rows (and the folder tree's drives) and the tabs have Windows' own pictures, as in the Explorer look, in the
    /// other look too (issue 1211). Off.
    pub sidebar_windows_icons: bool,
    /// The command bar's pictures in the accent colour, as Files draws them (issue 413). Off.
    pub toolbar_accent_icons: bool,
    /// Windows File Explorer's pictures in the context menus without the rest of its look (issue 407). Off.
    pub menu_windows_icons: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub toolbar_commands: Vec<crate::quick_command::QuickCommand>,
    pub preview_width: f32,
    /// Where the preview pane sits: at the right of the list (the default) or under it. The key is written only for "bottom".
    #[serde(skip_serializing_if = "rf_core::previewpane::PreviewPos::is_right")]
    pub preview_position: rf_core::previewpane::PreviewPos,
    /// The Properties window's size (logical px) as the user last left it; `None`: the default size (`properties_view::DEFAULT_SIZE`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub props_size: Option<[f32; 2]>,
    /// The icon file of rustyfiles' own shortcuts (Start menu, desktop, taskbar pin); `None`: the program's own (`rf_win::app_icon`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_icon: Option<String>,
    /// The pane's height at the bottom (drag its top edge). Written only once the user has moved it.
    #[serde(skip_serializing_if = "is_default_preview_height")]
    pub preview_height: f32,
    /// The picture's height in the pane at the right (drag the line under it, issue 1133). `None`: each kind's own default; written
    /// only once the user has moved it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_picture_height: Option<f32>,
    /// The file's details under its preview (type, size, dates, location, the hash button). Asked for on the rustyfiles Discord: "Hope
    /// the Properties can have an option to hide".
    pub preview_details: bool,
    pub preview_autoplay_video: bool,
    pub preview_narrow_mode: NarrowPreviewMode,
    pub renderer: RendererPref,
    pub restore_session: bool,
    /// Last session's tab locations ("" = Home).
    pub session_tabs: Vec<String>,
    pub session_active: usize,
    /// The tabs of the last session that were split in two: the second pane of each (see [`SessionPane`]). A tab that is not named
    /// here had one pane.
    pub session_panes: Vec<SessionPane>,
    /// The tabs of the last session that were pinned or named (see [`SessionTabMark`]).
    pub session_tab_marks: Vec<SessionTabMark>,
    /// Sessions saved by name (the tab strip's menu: "Save session…", "Open session").
    pub saved_sessions: Vec<NamedSession>,
    /// User pins. `None` = the default known folders.
    pub pinned: Option<Vec<PathBuf>>,
    /// Folder aliases: `@name` in the address box (Files' folder aliases).
    pub folder_aliases: std::collections::BTreeMap<String, PathBuf>,
    /// The drives that are not listed (the sidebar, the Home page, the address bar's list of drives), as letters ("V"). A drive
    /// Explorer hides by its own policy is hidden too, without being named here (`rf_win::drives::visible_drives`).
    pub hidden_drives: Vec<String>,
    /// Cloud and WSL places taken off the sidebar one by one (their paths). Issue 141: "a way to hide a single entry in that section
    /// (right click > Hide), like "Hidden drives"".
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden_places: Vec<String>,
    /// The accent colour of rustyfiles as "#RRGGBB"; empty: Windows' own accent (Settings > Appearance).
    pub accent_color: String,
    /// A light wash of the accent colour over parts of the window's top, each on its own switch (Settings › Appearance › Theme): the
    /// selected tab, the address bar and the command bar. All off. A user asked on 2026-12-14 for "accent colour in the header or a
    /// few other elements of the UI", with a switch for each; the whole tab row in the accent was tried and found too much.
    pub accent_active_tab: bool,
    pub accent_address_bar: bool,
    pub accent_commandbar: bool,
    /// The user's own programs for kinds of files (Settings > File types; `rf_core::openrules`): the first program of a list opens
    /// such a file on a double click, all of them stand first under "Open with". Only rustyfiles follows them.
    pub open_rules: Vec<rf_core::openrules::OpenRule>,
    /// Whether a file Windows opens in one of its own packaged apps (Photos, Media Player) goes to that app on its own, without its
    /// folder (Settings › File types; issues 936 and 1449). Off: the app is told about the folder's other pictures, so Previous and
    /// Next walk the folder as they do from Explorer, and Windows asks "Is this from a trusted source?" for every file that carries
    /// a download mark, because that way of opening it ends before the app looks. On: the file goes to the app through the shell,
    /// as "Open with" does, and Windows does not ask; Previous and Next stay inside that one picture.
    pub open_packaged_alone: bool,
    /// Closing the last window keeps rustyfiles in the notification area (Files' "leave app
    /// running in the background"): the next window opens instantly. On for a new install since 2026-12-10 (a folder opened from
    /// scratch took several times as long, and the speed tests people ran showed that start); a settings file keeps its own value.
    pub run_in_background: bool,
    /// Keep running in the background without showing an icon in the notification area (issue 2504). Off by default so existing
    /// behaviour stays unchanged.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_tray_icon: bool,
    /// Status bar: listing time and the GPU/CPU renderer badge (developer info).
    pub show_perf_info: bool,
    /// A notification when a long operation finishes while rustyfiles is not in front.
    pub notify_long_ops: bool,
    /// A sound when a copy, move or other long operation ends (off; discussion 929, "like in TeraCopy"): Windows' own sounds.
    pub sound_long_ops: bool,
    /// Updates (GitHub Releases) are looked for and downloaded in the background.
    pub auto_update: bool,
    /// Which releases the updater takes: Stable by default, so a copy never moves to a test build by itself. A copy that IS a
    /// beta or a nightly build follows at least its own channel whatever this says (`UpdateChannel::effective`). Stored under
    /// the old switch's key, which the channel reads and, for Stable and Canary, writes back as the same boolean.
    #[serde(alias = "update_channel")]
    pub beta_updates: UpdateChannel,
    /// The downloaded update version the user put off with Later on its card (issue 2076): it waits for the Restart button
    /// instead of being applied by itself at the next start. A newer version is offered again.
    pub dismissed_update: Option<String>,
    /// The "What's new" tab that opens once in the first window after an update. ON by default, an exception to the rule that
    /// a new setting starts off: a page nobody is shown is no page. One switch (Settings → About) turns it off.
    pub show_whats_new: bool,
    /// The last version (its x.y.z) this copy decided the "What's new" page for, shown or not. Empty on a copy from before the page
    /// existed and on a new install (`whats_new::decide` tells them apart).
    pub whats_new_seen: String,
    /// The one-time "star it on GitHub" strip: first start (Unix ms), starts so far, and
    /// whether it was answered (starred or dismissed).
    pub first_start_ms: i64,
    pub starts: u32,
    pub star_asked: bool,
    /// The "buy me a coffee" strip, now and then: not before this time (Unix ms; 0 = by the
    /// first-start rule), never again once turned off, and how many times it was answered (its
    /// message changes each time).
    pub donate_next_ms: i64,
    pub donate_never: bool,
    pub donate_seen: u32,
    /// A star or coffee strip answered today still has the day to itself on Home.
    pub strip_answered_ms: i64,
    /// The Discord invitation on Home (Unix ms). Leaving it unanswered all day counts as "Later".
    /// The reminder date is cleared on its showing or a permanent answer.
    pub discord_shown_ms: i64,
    pub discord_answered_ms: i64,
    pub discord_next_ms: i64,
    /// SourceForge and Microsoft Store share one review invitation, independent of the Discord reminder.
    pub review_shown_ms: i64,
    pub review_answered_ms: i64,
    pub review_next_ms: i64,
    /// Quick setup on Home (`suggest`): closed with its ✕ (it is opened again from Settings › Genel), and the items that cannot
    /// be read back and were clicked (the archives' default app is Windows' own choice).
    pub quick_setup_closed: bool,
    pub quick_setup_clicked: Vec<String>,
    /// The tips' strip (`suggest`): all off, the tips answered either way, the ones something on screen asked for, and when the last
    /// was answered (Unix ms; the next waits a day).
    pub tips_off: bool,
    pub tips_done: Vec<String>,
    pub tips_waiting: Vec<String>,
    pub tip_answered_ms: i64,
    /// The one-time move from "details" to "adaptive" (0.3.3) has been made.
    pub adaptive_offered: bool,
    /// The one-time turn of "run in the background" to on for a file from before 1.2.0 (`migrate`) has been looked at.
    pub background_offered: bool,
    /// The one-time turn of `dock_minimize_flight` to on for an install from before it was the default (`migrate`) has been looked at.
    pub flight_offered: bool,
    /// That turn happened and its notice (`notices`, a strip at the window's foot) is still to be shown.
    pub background_notice_due: bool,
    pub show_extensions: bool,
    /// Hide shortcut extensions (`.lnk`, `.url`, `.pif`, `.appref-ms`) in folder views even while `show_extensions` is on. Off by default.
    pub hide_shortcut_extensions: bool,
    /// Shortcuts are drawn without the small arrow badge in their icon's corner, in folders and on the desktop (off). A user wanted
    /// the desktop's icons clean, as Windows users get them with a registry tweak; the name's missing extension still tells a
    /// shortcut apart.
    pub hide_shortcut_arrows: bool,
    /// Custom shortcuts: keystroke → action, e.g. `"ctrl-k" = "NewFolder"` (names as in the
    /// command palette's actions; `rustyfiles::` prefix optional). Applied at startup.
    /// Several commands may hold the same keys, written as a list ([`keybindings`]).
    pub keybindings: keybindings::Keybindings,
    /// The folder an app's Open / Save window always starts in, whatever folder the app asks for: the app's program name in lower
    /// case ("firefox.exe") to the folder. Set and cleared with the pin button of the dialog itself; listed in Settings › Advanced.
    /// A user on Discord, 2026-11-21: "per program default ... Say I use firefox ... open default storage location where i set it".
    pub dialog_folders: std::collections::BTreeMap<String, String>,
    /// The folder each app's Open / Save window was last finished in (its program name in lower case to the folder): the next one
    /// starts there unless the app names a folder itself or one is pinned (`dialog_folders`). See `picker::start_folders`.
    pub dialog_last_folders: std::collections::BTreeMap<String, String>,
    /// Programs (lower-case names, "myapp.exe") whose Open / Save windows stay Windows' own (issue 371). Added with the dialog's
    /// own button, removed in Settings › Advanced; mirrored to the file the dialog DLL reads (`rf_dialog::proto::windows_apps_path`).
    pub dialog_windows_apps: Vec<String>,
    /// Last window placement: [x, y, width, height, maximized (0/1)].
    pub window: Option<[f32; 5]>,
    /// Display UUID and the normal window's origin relative to that display.
    pub window_display: Option<(String, [f32; 2])>,

    // ---- General
    pub date_format: DatePref,
    pub startup: StartupPref,
    pub startup_pages: Vec<String>,
    /// Switch to tabs opened with Ctrl+click / middle click / "Open in new tab".
    pub focus_new_tab: bool,
    /// Switch to an existing tab showing the folder instead of opening a duplicate (issue 1825).
    pub reuse_existing_tab: bool,
    /// A new tab stands right after the one in front instead of at the end of the row (#1783).
    pub new_tabs_beside: bool,
    /// What a new tab opens (Ctrl+T, the "+" button, the tab menu): Home (the default) or the folder of the tab in front (a Reddit
    /// suggestion, 2026-11-18). Duplicating a tab keeps its folder either way.
    pub new_tab_opens: NewTabOpens,
    /// The folder a new tab opens with `NewTabOpens::Folder`; Home when it is empty or gone.
    pub new_tab_folder: String,
    /// Ctrl+T, the "+" button and the tab menu go to a tab that still shows what a new tab opens, instead of opening one more of the
    /// same (issue 3717). Not with `NewTabOpens::Current`: the tab in front always shows that, and no tab would ever open.
    pub reuse_new_tab: bool,
    /// What closing the window's only tab does (issue 456: a browser's "keep the window, open the new tab page").
    pub last_tab_close: LastTabClose,
    /// The x on the tabs (a discussion of 2026-11-30: off, the room goes to the title; a middle click or Ctrl+W still closes a tab).
    pub tab_close_buttons: bool,
    /// A double click on a tab closes it (issue 2906). Off: the second click only brings the tab forward, as before.
    pub double_click_closes_tab: bool,
    /// With the window maximized, the room above the tabs belongs to them: the pointer thrown to the top of the screen lands on a tab
    /// (Discord, 2026-12-01: "toss the mouse up ... and hover over tabs", as browsers do). Off: that strip stays the title bar, to grab
    /// the window by.
    pub tabs_reach_top: bool,
    /// A variant of a menu command (as administrator, in a new tab, to the left, move instead of copy) is a small button at the side
    /// of its row (on, the user's choice of 2026-11-30); off, it is a row of its own as before.
    pub menu_side_buttons: bool,
    /// Every command in the right-click menu without Shift (off: the seldom needed ones come with Shift+right click).
    pub menu_show_all: bool,
    /// A new tab (Ctrl+T, the + button) puts the keyboard in the address bar, ready for a typed or pasted path (issue 240).
    pub new_tab_address: bool,
    /// Backspace opens the parent folder instead of going back in history (PR 1248). Off.
    pub backspace_to_parent: bool,
    /// A click on the drive at the start of the address bar opens the list of drives (the one of Alt+F1 / Alt+F2) under it, for
    /// the pane the bar shows. Off: the click opens the drive's root, as before.
    pub drive_menu_on_path_click: bool,
    /// Going to This PC (the shell's folder of the drives: the sidebar, the address, Up from a drive's root, Back, a typed
    /// "This PC") opens Home instead, which shows the drives too. No This PC is put in the history, so Back never lands on it.
    /// On since 1.3.1 (the owner's choice, 2026-12-18: Home holds the drives, the phones and the pins in one place); off: This PC
    /// opens, as before.
    pub this_pc_opens_home: bool,
    /// Total Commander's keys in the file list: F5 copies and F6 moves the selection to the other pane, F7 makes a folder, Insert
    /// marks the item under the keyboard and steps on. Off: F5 refreshes and F6 switches panes, as before.
    pub tc_keys: bool,
    /// With `tc_keys`: F5, F6 and F8 (Delete) first show Total Commander's question: the items, and for a copy or a move the target
    /// folder in a box that can be edited. Off: they act at once, as before.
    pub tc_confirm_ops: bool,
    /// With `tc_keys`: the arrows, Home / End and Page Up / Down without Ctrl take every mark and the selection off as they move the
    /// cursor, as the list does without Total Commander's keys; Ctrl with them moves the cursor alone, Shift still extends, Insert,
    /// Space and * still mark. Off: the marks stay while the cursor moves, as in Total Commander.
    pub tc_arrows_unmark: bool,
    /// Switch to tabs 1–9 with Ctrl+1..9 (like Firefox). On by default.
    pub ctrl_number_tabs: bool,
    /// When `ctrl_number_tabs` is on, Ctrl+9 jumps to the last tab (like Firefox); off: jumps to the 9th tab.
    pub ctrl_9_last_tab: bool,
    /// Settings and the Recycle Bin open in a tab of their own instead of the tab in front, so its folder is not left (issue 386). Off.
    pub pages_in_new_tab: bool,
    /// The details shown when the pointer rests on an item (size, dates, a picture's size). Issue 264: some find them in the way.
    pub item_hover_details: bool,
    /// A folder opened from outside (Win+E, the desktop, another program) gets a window of its own instead of a tab in the newest
    /// window (issue 77). Off by default.
    pub launch_in_new_window: bool,
    /// Starting rustyfiles again with no folder to open (the Start menu, a shortcut, rustyfiles.exe) only brings the window that is
    /// already open to the front, restored if it was minimised, instead of adding a Home tab to it. A new window is made by New
    /// window (Ctrl+N, the menu, the tray). Off by default.
    pub reuse_window_on_launch: bool,
    /// A saved session opened from the tab menu takes the place of this window's tabs (they can be reopened, Ctrl+Shift+T) instead of
    /// opening a new window (issue 41). Off by default.
    pub sessions_in_this_window: bool,
    /// New tabs start split in two panes.
    pub dual_pane_new_tabs: bool,
    /// With `dual_pane_new_tabs` on: a file another program asks to be shown in its folder ("Show in folder" in a browser's
    /// downloads) opens in a single pane, where its selection is easy to see (off). Discussion 1244.
    pub reveal_single_pane: bool,
    /// Which pane closes when dual pane is switched off (the right one by default).
    pub dual_pane_close: DualPaneClose,
    /// Dual pane side by side (true) or stacked (false).
    pub dual_pane_vertical: bool,
    /// In dual pane, each pane shows its own folder's path above it (on): the address bar shows only the active pane's, and to see
    /// where the other one is one had to switch to it (Discussion 732).
    pub dual_pane_paths: bool,
    /// In dual pane, the strip above each pane also has that pane's own Back and Up buttons (they act on that pane, whichever is
    /// in front). Off by default.
    pub pane_nav_buttons: bool,
    /// A dual-pane tab shows both panes' folders in its title, left pane first ("ebooks | Children of Time"), instead of only the
    /// focused pane's (issue 915). Works together with `tab_shows_path`: then both panes' paths are shown, shortened from the front.
    /// The focused pane's part is highlighted, so the title still tells which pane is active.
    pub dual_pane_tab_titles: bool,
    /// The pointer on a dual-pane tab whose title names only the active pane: a card folds out under the tab with the other pane's
    /// folder, so the second pane of a tab can be told without switching to it. Off.
    pub dual_pane_tab_card: bool,
    /// The share of the tab the first pane takes (the left one, or the upper one when stacked): the divider between the two panes is
    /// dragged (issue 284: "I kept trying to drag the middle divider, but I cannot"). 0.5 is the middle.
    pub dual_pane_split: f32,
    pub menu: MenuPrefs,
    /// The conversion dialogs' kept rows, by family and format ("picture:JPEG"): see `convert_defaults`.
    pub convert_defaults: std::collections::BTreeMap<String, Vec<usize>>,
    pub smooth_scroll: bool,

    // ---- Appearance
    /// A scrollbar over the Details and Grid lists.
    pub show_scrollbar: bool,
    /// That scrollbar is shown all the time, not only while scrolling (issue 628: without a mouse wheel there was nothing to
    /// grab). Windows' own "Always show scrollbars" does the same for every program.
    pub scrollbar_always: bool,
    /// Generic file icons. `Windows` uses the shell, as before.
    pub icon_theme: IconThemePref,
    /// Folder name of a freedesktop pack under `%APPDATA%\rustyfiles\icon-themes` (empty = none).
    pub icon_theme_pack: String,
    pub animations: AnimPref,
    /// How long the desktop selection rectangle fades after the button comes up, in ms (0 = gone at once).
    /// The default is KDE Kirigami's short duration, as Plasma's rubber band uses.
    #[serde(default = "default_selection_fade_ms")]
    pub selection_fade_ms: u16,
    /// Brief WinUI-style slide and fade transitions when navigating folders or switching tabs (off by default).
    pub folder_animations: FolderAnimPref,
    /// Extend the Windows File Explorer look to the navigation, toolbar, and file-list appearance.
    pub windows_file_explorer_theme: bool,
    pub menu_material: MenuMaterial,
    /// "Compact window": the tab row, the address bar and the command bar are thinner and the content card has no margin or round
    /// corners at its right and bottom; icons and text keep their size (a Discord request, 2026-11-22: room on small laptop screens).
    #[serde(default)]
    pub compact_window: bool,
    /// With the Windows File Explorer look, File Explorer's own measures (issue 693): Segoe UI at 12 px (9 pt) in the list and the
    /// sidebar, black in the light theme, Details rows 28 px apart at the default size, the sidebar's rows 32.
    pub explorer_metrics: bool,
    /// With the Windows File Explorer look, menus at the size of Windows' own: rows 24 px apart (Windows' classic menu: 22), 12 px
    /// text, narrower (issue 693).
    pub compact_menus: bool,
    /// With the Windows File Explorer look, the command bar stands over the list only, as without that look, instead of across the
    /// window over the sidebar too (issue 693).
    pub commandbar_over_list: bool,
    /// The command bar stays on Home too, greyed out, in every look (the Windows look always keeps it, issue 229): with Home in one
    /// pane and a folder in the other, focusing one or the other no longer moves both lists up and down (off; discussion 1234).
    pub commandbar_on_home: bool,
    /// The same choice in the Windows File Explorer look, kept apart because that look has always kept the bar on Home (issue 229):
    /// on by default, so nothing changes for anyone; off hides it on Home in that look too (issue 1734).
    pub commandbar_on_home_explorer_look: bool,
    /// The search of an Open/Save dialog starts over every indexed drive (the globe as it was last left in a dialog; discussion
    /// 1231). Not a choice of Settings: where the user left the globe.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub picker_search_everywhere: bool,
    /// The command bar's height in pixels: 0 the look's own (58 with the Windows look, 44 without, 38 in a compact window), or 48,
    /// 44 or 36 (its buttons 28 high then) (issue 693).
    pub command_bar_height: u8,
    /// "Compact items", Explorer's "Compact view": every folder's Details rows are thinner (30 → 22 at the default size) and the grid's
    /// tiles closer, the name nearer its picture (a Discord request, 2026-11-23).
    #[serde(default)]
    pub compact_items: bool,
    /// "Alternating row colors": every other row of Details and Columns, and every other line of the grid's List, is lightly shaded so that
    /// rows next to each other are told apart.
    #[serde(default)]
    pub alternating_rows: bool,
    /// The unit of the Size column in Details (issue 5810: files side by side in KB, MB and GB are hard to compare). Automatic: each
    /// size has the unit that suits it, as everywhere else.
    #[serde(default)]
    pub size_column_unit: SizeUnit,
    /// "Selected files" (Settings → Files → Display): how strongly a selected file or folder is filled with the accent colour, in
    /// percent; 0 is the quiet grey fill (issue 5235: the selected item was hard to find in a long list). 0 by default.
    #[serde(default)]
    pub selection_accent: u8,
    /// "Scroll past the last item": a list longer than the window scrolls on until its last line stands at the top, as code editors
    /// do, with empty room under it to right-click or to drop files on (issue 5574). Off unless chosen.
    #[serde(default)]
    pub scroll_past_end: bool,
    /// "Recent changes heatmap" (Sort and group menu, Settings → Appearance): every item's box is lightly tinted by how recently it
    /// was modified or created, on One Commander's scale: red for what changed just now, through orange, yellow, green and blue, to
    /// violet for five years ago, so what changed lately stands out. Off by default.
    #[serde(default)]
    pub heatmap: bool,
    /// How the heatmap shows the age: the item's whole box (the default) or a column of badges in Details. Only matters with it on.
    #[serde(default)]
    pub heatmap_style: HeatStyle,
    /// Lines of a name under a tile in the grid (2 to 4; issue 452: two cut long names short). The row grows by a line each.
    pub tile_name_lines: u8,
    /// A line with the size under each tile's name in the grid (off; discussion 529: Cards show it, the grid did not). A folder's
    /// size when it is known (Calculate folder sizes, or measured by hand).
    pub tile_size_line: bool,
    /// A small play mark on a video's thumbnail in the grid, so that it is told from a picture (issue 452).
    pub video_badge: bool,
    /// The play mark small, in the bottom-left corner of the video's picture instead of large in its middle (off). Discussion 928:
    /// the mark in the middle "obscures a significant portion of the thumbnail".
    pub video_badge_corner: bool,
    /// The icon of the app that opens a file, small in the corner of its thumbnail in the grid (discussion 1282: a PSD's thumbnail
    /// looks like a JPEG's). Off by default.
    pub thumb_app_badge: bool,
    /// In the grid, sliding the pointer over a video's tile goes through its pictures. Off by default.
    pub tile_flip: bool,
    pub backdrop: BackdropPref,
    /// "ClearType text" with the Solid material: its windows are opaque, and so are solid menus' windows, so that GPUI draws their
    /// text with ClearType (it does only in an opaque window). Off: Mica under the palette's opaque colour, as Solid always had.
    pub solid_cleartype: bool,
    /// Background tint color (0xRRGGBB), `None` = the backdrop as is.
    pub tint: Option<u32>,
    pub background_image: Option<PathBuf>,
    /// 0.05 … 0.6
    pub background_opacity: f32,
    /// HyperGlass look (Settings > Appearance, shown while the backdrop is Glass), each 0..=100; a value outside is cut to that when it is
    /// used. See `rf_win::glass::LookParams` for what the first four do; the surface value is the app's own two washes over the glass.
    pub hg_frost: u8,
    pub hg_tint: u8,
    pub hg_refraction: u8,
    pub hg_flat_maximized: bool,
    pub hg_saturation: u8,
    pub hg_surface: u8,
    /// Freeze the glass of this app's windows while they are not in front: the last picture stays and nothing is captured or drawn for
    /// the window until it is in front again or the pointer is over it (`rf_win::glass::set_freeze_when_behind`). Off by default.
    pub hg_freeze_behind: bool,
    /// Pointer motion blur: fading copies of the pointer along its path while the mouse moves fast, on every screen and over every
    /// program, drawn by a helper process (`cursor_blur`; the design: notes/design/2026-12-13-imlec-bulanikligi.md). Off by default.
    pub cursor_blur: bool,
    /// Its strength next to the pointer, percent.
    pub cursor_blur_opacity: u8,
    /// How many milliseconds of the path it follows.
    pub cursor_blur_length: u8,
    /// From what speed on it shows, centimetres a second (nominal: 96 px an inch at 100 % scale).
    pub cursor_blur_speed: u8,
    /// While the mouse is very fast the real pointer is swapped for an invisible one, so that only the blur shows (the Windhawk mod's
    /// way, asked for by the user on 2026-12-13). On with the blur; the blur itself is off by default.
    pub cursor_blur_hide: bool,
    /// Shake to find, as on a Mac: the pointer grows while the mouse is shaken (the user, 2026-12-13: "it gets lost sometimes"). Its
    /// own switch, apart from the blur; drawn by the same helper. Off by default.
    pub cursor_shake: bool,
    /// UI font family; `None` = Segoe UI Variable / system.
    pub font: Option<String>,
    /// The text size of the file manager's windows, percent of the usual (87, 93, 100, 112 or 125). Issue 89: "For lower resolution screens,
    /// the current font size is too large". It sets the windows' base size, which the texts are measured in.
    #[serde(skip_serializing_if = "is_hundred")]
    pub text_percent: u16,
    /// The season's decorations (the New Year's: snow on the Dock's islands, ice on the search fields), drawn only while the season an
    /// update turned on holds (`seasonal::SEASON`). Off by default (2026-12-13: a look that changes by itself should be asked for):
    /// while a season holds, a notice strip offers it once (`notices`). Settings > General > Seasonal.
    pub seasonal_decor: bool,
    /// The decorations stay off the Dock (its snow, Start's snowy logo, the frost of its search fields) while the file manager's windows
    /// and HyperSearch keep theirs. Off by default: the Dock is decorated as before. Issues 2525 and 2667 disliked the snow on the
    /// taskbar, and turning `seasonal_decor` off took the frost away from the windows too. Settings > General > Seasonal.
    pub seasonal_decor_no_dock: bool,
    /// Snow falling over the desktop wallpaper (behind the icons), only while a season holds (`seasonal::SEASON`). Its own
    /// switch, off by default: unlike the resting snow it moves, so it asks for frames while it is on. Settings > General > Seasonal.
    pub seasonal_desktop_snow: bool,
    /// How thick that snow was, before the sliders below: kept so a file that chose Light or Heavy keeps its amount
    /// (`migrate` moves it into `seasonal_snow_amount` once and puts this back to Normal).
    pub seasonal_snow_density: SnowDensity,
    /// Flakes on a 1920x1080 desktop (20 to 320, 180 by default); other sizes scale by area, never past 320 drawn.
    pub seasonal_snow_amount: u16,
    /// Flake size, percent of the shipped snow (50 to 200, 100 by default: radii about 1.5 to 5 px).
    pub seasonal_snow_size: u16,
    /// Falling speed, percent of the shipped snow (25 to 250, 100 by default).
    pub seasonal_snow_speed: u16,
    /// How far flakes sway sideways, percent of the shipped snow (0 to 200, 100 by default; 0 falls straight).
    pub seasonal_snow_sway: u16,
    /// No longer read: the first day of the season whose Windows notification was sent ("2026-12-10"). Kept so that files that carry it
    /// load as they are.
    pub seasonal_notice: String,
    /// The first day of the season whose notice strip (`notices`) was answered. `seasonal_notice` stamped a Windows notification that
    /// was not seen in shell mode, so the strip has a stamp of its own.
    pub seasonal_strip_seen: String,
    /// The decorations were turned off once in every file (`migrate`, 2026-12-14).
    pub seasonal_reset_done: bool,
    pub show_toolbar: bool,
    pub show_statusbar: bool,
    /// Show the combined duration of selected video/audio files in the status bar. Off by default.
    pub statusbar_media_duration: bool,

    // ---- Layout
    /// One layout/sort for every folder (off = each folder remembers its own).
    pub sync_layout: bool,
    pub default_sort: rf_core::SortKey,
    pub default_sort_desc: bool,
    /// The columns after `default_sort` when the default sorts by several columns (issue 3226:
    /// making a folder layout the default kept only its first sort column). Written only when
    /// there are any, so a settings file without them reads as a single column as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_sort_then: Vec<(rf_core::SortKey, rf_core::SortDir)>,
    pub default_group: String,
    /// The groups folded in a folder are kept for it (`layouts::set_folds`) and folded again whenever it is opened, after a restart
    /// too (issue 3909). Off: Back and Up fold them again within a tab, any other visit opens every group.
    pub remember_folded_groups: bool,
    pub folders_first: bool,
    /// Files before folders (ignored while `folders_first` is on).
    pub files_first: bool,
    /// A list in descending order has its folders at the end, one in ascending order at the top, as in File Explorer (issue
    /// 5179). Off by default: the folders stay where they are.
    pub folders_follow_sort: bool,
    pub columns: ColumnPrefs,

    // ---- Files & folders
    pub show_system_files: bool,
    /// Names starting with "." count as hidden when off.
    pub show_dot_files: bool,
    pub show_thumbnails: bool,
    /// With thumbnails on, the List layout shows them too; off, its small rows keep the file type's icon while Tiles and Cards
    /// still show pictures (where an icon says more than a 16 px picture).
    pub list_thumbnails: bool,
    /// Folders are drawn with their plain icon, not with the pictures that are in them, while files keep their thumbnails
    /// (issue 4899). Off: a folder shows what is in it, as in Explorer.
    pub hide_folder_thumbnails: bool,
    /// Until an item's own picture comes, Windows' icon for its type (a folder's, a file type's, a custom one) instead of ours;
    /// while Windows' icon is on its way, nothing (issue 695).
    pub windows_placeholder_icons: PlaceholderIconsPref,
    /// Independent override for Windows' icons in the preview pane (items without a thumbnail). `None` follows
    /// [`Self::windows_placeholder_icons`] so existing configurations keep their behaviour unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows_preview_icons: Option<PlaceholderIconsPref>,
    /// The bookmarks bar under the address bar (`bookmarks`, issue 694).
    pub bookmarks_bar: bool,
    /// A bookmark dragged along the bar takes its new place while it is dragged, the others making room, as tabs do in a browser,
    /// instead of a line where it will go.
    pub bookmarks_live_drag: bool,
    /// The bookmarks bar as high as the tab row, its buttons as the tabs; off, as high as its text needs.
    pub bookmarks_bar_tab_height: bool,
    /// The marks sync and version-control programs put on icons in Explorer (Google Drive, OneDrive, TortoiseGit, Dropbox), drawn
    /// over ours. A user on Discord, 2026-11-20.
    pub show_overlays: bool,
    pub show_checkboxes: bool,
    /// Settings › Advanced › "Let scripts read the open folders": `rustyfiles --state` answers with the open windows' tabs, folders
    /// and selection (issue 690). Off by default.
    pub state_api: bool,
    pub single_click: ClickPref,
    pub open_folders_in_new_tab: bool,
    /// A click on a folder in the bookmarks bar opens it in a new tab instead of the one in front (issues 4478 and 5232). A switch of
    /// its own, not `open_folders_in_new_tab`: some want every bookmark in a tab of its own and the folders inside it to open in place.
    pub bookmarks_in_new_tab: bool,
    /// The same for a click on a place in the sidebar, its folder tree included (issue 5232).
    pub sidebar_in_new_tab: bool,
    pub confirm_delete: DeletePref,
    /// Delete (the key, the menu, the toolbar) sends to the Recycle Bin; off, it deletes permanently, as Shift+Delete always does
    /// (issue 458: to free the space at once). The question before a permanent delete follows `confirm_delete`.
    pub delete_to_bin: bool,
    pub warn_extension_change: bool,
    /// A name typed with characters Windows does not allow is tidied on Enter (`rf_core::rename::tidy_name`) instead of refused with
    /// what was typed lost (issue 370). On by default.
    pub fix_name_characters: bool,
    /// F2 on several items edits their names in place, all at once (issue 435); off: the bulk rename window opens.
    pub rename_several_in_place: bool,
    /// How F2 numbers several items that were given the same name (issue 5754: a name without the space before the number). " (1)", as
    /// File Explorer writes it, by default.
    pub same_name_number: SameNameNumber,
    /// A new file or folder opens its inline rename box as soon as it is listed, its name selected, so the name can be typed
    /// right away (discussion 2907). On by default, matching Explorer; off: the new item is only selected.
    pub rename_new_item: bool,
    /// In the rename box Down and Up apply the name and edit the next or the previous item's, as Tab and Shift+Tab always do
    /// (issue 5137). Off by default.
    pub rename_arrows: bool,
    pub select_on_hover: bool,
    /// Each tab as wide as its name (within the usual limits) instead of all tabs equally wide. Issue 119.
    pub tabs_fit_names: bool,
    /// Visual separation between inactive tabs in the tab bar (off by default).
    pub inactive_tab_style: InactiveTabStyle,
    /// The tabs stand in a column down the left of the window instead of a strip across the top, as browsers' vertical tabs
    /// (issue 1790). Off by default.
    pub vertical_tabs: bool,
    /// How wide that column is while it is out (issue 1790): its edge is dragged, and the width is kept here (200 px by
    /// default). A collapsed column is `VTAB_COLLAPSED_W` wide whatever this says.
    pub vertical_tabs_width: f32,
    /// The column at the left is collapsed to a narrow strip of icons, as a browser's vertical tabs (issue 1790). Off by default.
    pub vertical_tabs_collapsed: bool,
    /// The List layout fills each column from top to bottom and scrolls sideways, as Explorer's List does (issue 170).
    pub list_columns_first: bool,
    /// The Columns view starts at the folder that was opened (in the sidebar, the address bar, the bookmarks or on Home), with no
    /// columns for the folders above it, as the Mac app's option does (issues 1862, 5478). Off: folders above it come first.
    pub column_view_start_at_folder: bool,
    /// A click on the empty space of an earlier column of the Columns view leaves the columns after it open (issue 3573). Off: that
    /// column's folder becomes the list's and they close, as in Finder.
    pub column_view_keep_open: bool,
    /// How wide each item of the List (filled row by row) is: a stop of the Size slider, `folder_view::LIST_WIDTHS` and then "as wide
    /// as the longest name". 1, the width the List always had, unless the slider was moved (issue 797).
    pub list_item_width: u8,
    /// Ctrl+wheel steps through the layouts (Details, List, Cards, Grid, Columns) and Ctrl+Shift+wheel through the sizes of the one
    /// shown (issue 333). Off: Ctrl+wheel zooms as in Explorer, from the details list into the grid and through its sizes.
    pub ctrl_wheel_layouts: bool,
    /// Ctrl+wheel does nothing of its own: the list scrolls as without Ctrl (issue 2174: Ctrl held for Ctrl+click on a touchpad
    /// zoomed the list while scrolling). Off: Ctrl+wheel zooms or steps the layouts, as `ctrl_wheel_layouts` says.
    pub ctrl_wheel_scrolls: bool,
    /// A touchpad pinch over the list changes the item size, as Ctrl+wheel does (issue 2858). Off by default: a new input gesture
    /// its own switch. Explorer does this with a pinch too.
    pub pinch_zoom: bool,
    /// Two-finger horizontal swipes step through the folder's history.
    pub swipe_history: bool,
    /// Home's recent list also shows the files that arrived lately: new in Downloads, or copied onto this PC (issue 421); off, only
    /// what was opened (issue 563).
    pub recent_arrivals: bool,
    /// A folder's tab shows its whole path (smaller, shortened from the front) instead of its name (issue 162).
    pub tab_shows_path: bool,
    /// Explorer windows that other programs open are closed and their place opened here (issue 37). Off by default; a new install's
    /// first start turns it on with the default file manager (`installer::first_start_defaults`).
    pub catch_explorer_windows: bool,
    /// A theme folder's name in `<settings folder>\themes` (colours and icons, issues 93 and 94); empty: none.
    pub theme_folder: String,
    /// "Colour file names by type": a file's name takes the colour its extension has in the theme folder's `[[file_colors]]`
    /// (issue 2324). Off by default; with no theme folder, or one without file colours, it changes nothing.
    pub file_type_colors: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_bundle: Option<crate::appearance::Appearance>,
    /// The terminal button on each folder's tab. Issue 119: it was in the way of clicks on narrow tabs.
    pub tab_terminal_button: bool,
    /// Typing in a folder's list filters it by name (the filter bar opens with the letters); off: typing selects the item whose
    /// name starts with them. Issue 106.
    pub type_to_filter: bool,
    /// Opt-in filter navigation: Up/Down select results while the filter keeps keyboard focus.
    pub filter_arrow_navigation: bool,
    /// Typing in a folder's list goes into the search box instead (Discord, 2026-11-30: "like File Pilot, start typing and it
    /// searches"): the folder is filtered live by the letters and Enter searches its subfolders too, as the search box always does.
    /// Wins over `type_to_filter`; Settings shows the typing modes as one choice.
    pub type_to_search: bool,
    /// Ctrl+double-click on a folder opens it in a new tab, as a middle click does (discussion 3256). Off by default: Ctrl+double-
    /// click keeps doing what it did, as in Explorer, until someone turns this on.
    pub ctrl_double_new_tab: bool,
    pub double_click_up: bool,
    /// Middle-clicking empty space (or a Details row outside its name when `details_name_only` is on) goes up to the parent folder (#4349). Off by default.
    pub middle_click_up: bool,
    /// A ".." row first in the file list, the folder above, as in Total Commander: a double click or Enter on it goes up. It is no
    /// item (nothing selects, counts, drags or deletes it). Off.
    pub parent_row: bool,
    /// In the Details and Columns views a press on the empty space of a row starts a selection box, as in Explorer (issue 239). Off:
    /// the item is dragged from anywhere on its row, as before 0.9.9 (asked for on Discord, 2026-11-24: "It feels off").
    pub row_selection_box: bool,
    pub details_name_only: bool,
    pub select_previous_on_up: bool,
    pub decimal_sizes: bool,
    /// With binary sizes: KiB, MiB, GiB instead of Explorer's KB, MB, GB (a request on Discord, 2026-11-23).
    pub binary_prefixes: bool,
    pub calculate_folder_sizes: bool,
    /// The search box searches the subfolders while it is typed in; off: it filters the folder shown, and Enter searches.
    pub search_as_you_type: bool,
    /// The Home page is named "This PC" in the sidebar, on its tab and in the address bar (off).
    pub home_as_this_pc: bool,
    /// The disk usage page's list, as wide as its divider was last dragged.
    pub disk_list_width: f32,
    /// A button on the command bar that measures every folder listed (not shown while `calculate_folder_sizes` is on).
    pub folder_sizes_button: bool,
    /// The preview pane measures a selected folder's size only when its "Calculate size" button is pressed (off: at once). Discussion
    /// 1127: selecting a big folder or a network one walked all of it.
    pub preview_folder_size_on_request: bool,
    /// With two files selected (or one in each pane of a split tab) the preview pane offers to show their diff (issue 1915). Off:
    /// the bar would come up for any two files, most of which are not two versions of one file.
    pub preview_compare: bool,
    /// The preview pane draws PDF files itself, with the pages of DirectLook, instead of through the preview handler of the installed
    /// PDF program (issue 5047: Adobe's takes a while for every file). Off: that handler may have a search and a toolbar of its own.
    /// On by default on Linux, which has no such handler: a PDF would never be shown there otherwise.
    pub preview_pdf_own: bool,
    /// Folder sizes also on network drives and shares (a discussion of 2026-11-30: off keeps the network quiet while local folders
    /// are measured). Only counts while `calculate_folder_sizes` is on.
    pub folder_sizes_on_network: bool,
    /// Folder sizes from Everything's index (voidtools), when it is running and indexes folder sizes: every folder of a listing at
    /// once, in a few milliseconds, without walking the disk (`rf_win::everything`). A folder it does not know is walked only with
    /// `calculate_folder_sizes` on, or when its size is asked for by hand.
    pub folder_sizes_everything: bool,
    /// Disk usage's Duplicates tab leaves out files under this many MB (0: every file that is not empty). 1 MB by default, as agreed
    /// in issue 1378: small files are many, take long to compare and free little.
    pub duplicates_min_mb: u32,
    /// Folders show their size on disk (files rounded up to whole clusters) instead of the sum
    /// of their file sizes.
    pub folder_size_on_disk: bool,
    /// A folder whose hover details card opens is measured as the listing's folders are (Everything first, a network drive only with its switch on), even with "Calculate folder sizes" off,
    /// and the card's Size line shows the running total. The card's own wait (`ITEM_TIP_DELAY`) is the only one, so passing over
    /// folders measures nothing; the walk stops with the card. With `item_hover_details` off the switch is not shown.
    pub folder_size_on_hover: bool,
    /// Our own parallel engine for copies, moves to other drives and permanent deletes
    /// (off: Windows' engine for everything, like Explorer).
    pub fast_file_ops: bool,
    /// Disk kinds chosen by hand for the copy engine, by drive ("E:"): they win over what Windows reports (Settings › Advanced ›
    /// Disk kinds for copying). A drive not named here is detected.
    #[serde(default)]
    pub copy_disk_kinds: std::collections::BTreeMap<String, rf_win::drives::DiskKind>,
    /// To the Recycle Bin by renaming each item into it on NTFS drives (`rf_win::fastrecycle`), instead of Windows' engine, which
    /// takes ~47 s for 20,000 files. Its own switch, so it can be turned off by itself if it ever misbehaves on a PC.
    pub fast_recycle: bool,
    /// Check copies after writing them.
    pub copy_verify: CopyVerify,
    /// The highlighted answer when a copy or move meets names that already exist (Settings > Files > Copy and move).
    pub conflict_primary: ConflictPrimary,
    /// The format a picture from the clipboard is saved in when pasted as a file (issue 2795).
    pub paste_image_format: PasteImageFormat,
    /// A copy into a WSL distribution leaves no "file:Zone.Identifier" file beside it (the download mark Windows writes there as a
    /// file of its own). A user on Discord, 2026-11-20.
    pub wsl_drop_zone: bool,
    /// Copy speed limit in MB/s (0 = none).
    pub copy_speed_limit: u32,
    /// Run copy and move jobs one at a time in FIFO order (issue 4717).
    pub copy_queue_one: bool,
    /// Where a running operation's progress is shown (see [`TransferProgress`]).
    pub transfer_progress: TransferProgress,
    /// Finished operations leave the Status Center this many hours after they ended; 0: they stay until cleared (discussion 700).
    pub status_clear_hours: u32,
    /// The thumbnail cache's limit in MB (the cache is in memory); `None` = the default, 64 MB, and no key in the file.
    pub thumb_cache_mb: Option<u32>,
    /// Thumbnails are also kept in files of our own under the data folder, so that a folder opened a second time (or after a restart)
    /// reads them instead of making them again (`rf_win::thumb_disk`). On by default: it changes nothing that can be seen but speed,
    /// and the files are bounded (`thumb_disk_mb`) and can be cleared from Settings.
    pub thumb_disk_cache: bool,
    /// The limit of those files in MB; `None` = the default, 512 MB, and no key in the file.
    pub thumb_disk_mb: Option<u32>,
    pub show_libraries: bool,
    /// A "Kullanıcı klasörleri" section in the sidebar, under the pinned folders: Desktop, Downloads, Documents, Pictures, Music and
    /// Videos apart from the pins, as Explorer listed them under "This PC" before Windows 11 put them with the pins. Each is where
    /// Windows has it now (a folder moved to another drive or into a sync folder too). Off by default; the pins stay as they are.
    pub sidebar_user_folders: bool,
    /// How many folders the sidebar's "Son klasörler" section lists, the last visited ones, under the pins; 0, the default: no such
    /// section (discussion 914).
    pub sidebar_recent: usize,
    /// HyperDownload's row stands with the pinned folders, at the top of the sidebar, instead of above the Recycle Bin.
    pub hd_pinned_top: bool,
    /// HyperDownload's page opens in its own window, not in a tab (off; Discord, 2026-12-09: "opens hyperdownload in a separate window,
    /// which could then be enabled or disabled as needed").
    pub hd_own_window: bool,
    /// A torrent that starts or finishes says so in a Windows notification, with Watch for a video and Show in folder when it is
    /// done (on: the owner asked for it, 2026-12-24, "torrent indirmesi başlayınca bir de bildirim versin, bitince vs.").
    pub hd_torrent_notices: bool,
    /// With a hyperdownload that has a window of its own: its sidebar row opens rustyfiles' Downloads page instead (off: the owner
    /// chose hyperdownload's own window, 2026-12-24; the page stays for whoever prefers it).
    pub hd_downloads_in_tab: bool,
    /// Only an installed hyperdrive may start, and only after the user opts in.
    pub hyperdrive_enabled: bool,
    /// Preferred drive letters by account name. Mounts only last for this session.
    pub hyperdrive_letters: std::collections::BTreeMap<String, char>,
    /// Legacy switch migrated into `sidebar_recycle_place = "list"` on load; kept so older files still read cleanly.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sidebar_bin_in_list: bool,
    /// Where the Recycle Bin sits in the sidebar: at the bottom above Settings, in the scrollable list under tags
    /// (with HyperDownload), or among the pinned folders (PR 847).
    #[serde(skip_serializing_if = "SidebarRecyclePlace::is_bottom")]
    pub sidebar_recycle_place: SidebarRecyclePlace,
    /// Position among pinned folders when `sidebar_recycle_place == Pinned`; absent means the bottom, including after HyperDownload.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recycle_pin_position: Option<usize>,
    /// A newer version of an installed add-on is installed by itself, once HyperDownload is not downloading anything (the user,
    /// 2026-12-08). Off: the status bar says it is there and one click installs it.
    pub addons_auto_update: bool,
    /// Each drive in the sidebar says how much of it is used, in numbers ("238 GB / 500 GB"), under its bar. Issue 167.
    pub sidebar_drive_space: bool,
    /// Each drive in the sidebar has its capacity bar under its name (on; discussion 830 asked for a switch to hide them).
    pub sidebar_drive_bars: bool,
    /// With the numbers on: they say the free space of the total ("120 GB boş / 500 GB", as Home's drive cards and File Explorer do)
    /// instead of the used one (off; discussion 1215).
    pub sidebar_drive_free: bool,
    /// Network (mapped) drives are listed in the sidebar's Network section instead of under Drives (off; discussion 1174). Only while
    /// the Network section is shown: hidden, they stay with the other drives.
    pub sidebar_network_drives_apart: bool,
    /// A "Klasörler" section in the sidebar: the folder tree (drives and the profile folder as roots). Off by default.
    pub sidebar_tree: bool,
    /// The tree opens the branch to the open folder, marks it and scrolls it into view after every navigation.
    pub sidebar_tree_follow: bool,
    /// Text typed into the address field that names no place that exists is tried as a program (`cmd`, `wt`, `"C:\Tools\x.exe" /s`) and
    /// started in the open folder, as Explorer does (see `workspace/address_cmd.rs`). On by default, as in Explorer (the issue that asked
    /// for it expects it to work); only a name that IS a program on the search path starts anything, and the switch turns it off.
    pub address_commands: bool,
    /// The path in the address bar shows the folders' names on the disk (`C:\Users\me\Documents`) instead of the names Windows
    /// translates them to (`C:\Kullanıcılar\me\Belgeler`), as typed or used by programs (issue 442). Off: Explorer's look.
    pub address_real_names: bool,
    /// Double-clicking a ZIP/7z/tar opens it like a folder (read-only).
    pub browse_archives: bool,
    /// Double-clicking an archive extracts it, as a click on "Çıkar" does (`quick_extract`), whatever `browse_archives` says (issue 3055).
    pub extract_on_open: bool,
    /// Keep passwords entered for encrypted archives in memory for the current session (on by default, issue 3484).
    pub archive_remember_passwords: bool,
    /// Where an archive opened like a folder goes (Discord, 2026-11-20: "an option/toggle to make zips open separately from the
    /// normal window").
    pub archives_open_in: ArchiveOpen,
    /// What a click on "Sıkıştır" in the right-click menu does: compress at once in this format, or (`Menu`) only open its submenu.
    pub quick_compress: QuickCompress,
    /// The "Create archive" dialog's last format, level and part size, which the next one opens with.
    pub archive_choices: ArchiveChoices,
    /// What a click on "Çıkar" in the right-click menu does: extract at once, or (`Menu`) only open its submenu.
    pub quick_extract: QuickExtract,
    /// What an extraction does with a file whose name is taken.
    pub extract_taken: ExtractTaken,
    /// What a drag without Ctrl or Shift does (issue 466).
    pub plain_drag: PlainDrag,
    /// Files dragged over a folder and held there for a moment open that folder (a list row, a sidebar place, a tree row), as in
    /// Finder, so the drop can go deeper (`spring_load`).
    pub spring_folders: bool,
    /// Thumbnails of camera JPEGs and RAW files from the preview inside the file (`rf_win::embedded_thumb`) instead of the shell's
    /// decode of the whole picture. On unless the settings file says `own_thumbnails = false` (no switch in Settings: it is the
    /// way back to the shell's thumbnails should a camera's files come out wrong).
    #[serde(skip_serializing_if = "is_true")]
    pub own_thumbnails: bool,
    /// After extracting an archive into a new folder, that folder opens in a tab.
    pub open_after_extract: bool,
    /// After everything in an archive was extracted, the archive goes to the Recycle Bin (issues 3055, 3496).
    pub recycle_after_extract: bool,
    /// Search through the Windows Search index (contents, AQS) where the folder is indexed.
    pub search_index: bool,
    /// Our own name index of the local drives: searching in subfolders takes milliseconds.
    pub name_index: bool,
    /// Folders left out of the name index (searching inside them walks the disk).
    pub index_excluded: Vec<String>,
    /// Hard drives (disks with a seek penalty) in the name index too: off by default, walking one is minutes of audible seeking.
    pub index_hard_drives: bool,
    /// The drive letters the name index covers, when the user chose them one by one ("C", "Z:").
    /// Empty: the automatic set — every local fixed NTFS/ReFS drive (plus hard drives per
    /// [`Self::index_hard_drives`]); network drives are indexed only when picked here (issue 736:
    /// a share is walked, and not everyone wants that traffic).
    pub index_drives: Vec<String>,
    /// The cloud sync folders (OneDrive, Proton Drive, …) the name index covers, as paths.
    /// Empty: none — a cloud folder is walked only when picked here (issue 885), and an
    /// unpicked one is left out of its drive's walk like a folder the user excluded.
    pub index_clouds: Vec<String>,

    // ---- Developer tools
    pub ide_button: IdePref,
    /// Editor to open folders with ("code" when empty and VS Code is installed).
    pub ide_path: String,
    /// "Open in Terminal" starts this program (a path or a name such as `cmd.exe`); empty: Windows Terminal, else PowerShell (issue 224).
    pub terminal_path: String,
    /// The Windows Terminal profile "Open in Terminal" opens (its GUID, or its name for one without), when `terminal_path` is
    /// Windows Terminal; empty: Windows Terminal's own default profile.
    pub terminal_profile: String,
    /// Windows Terminal's arguments written by hand ("Custom…" in its menu), in place of a profile; empty: none.
    pub terminal_arguments: String,
    /// The program "Edit" (F4) opens files with: empty is Notepad (Discord, 2026-11-23: "select an alternative editor (e.g. Sublime
    /// Text, Notepad++, VS Code)").
    pub text_editor_path: String,
    /// The program every Git command runs (another Git, or `wslgit.exe`); empty: `git` from the PATH.
    pub git_path: String,
    /// Git status in the list (the column, the mark after a name, the commit columns) inside repositories (on). Off: no Git command
    /// is run for the list at all (Discussion 734: a Downloads folder inside a repository showed marks its owner never wanted).
    pub git_integration: bool,
    /// A reference `.docx` whose styles, theme, fonts and page setup the DOCX writer uses for Markdown, HTML and text; empty: the
    /// built-in layout.
    pub docx_template: String,

    // ---- Advanced
    pub show_flatten: bool,

    // ---- DirectLook (Hızlı Bakış, ayrı program): ayarları kendi dosyasında (`look::config`)
    /// DirectLook kullanılsın mı (kapalıyken rustyfiles onu başlatmaz, Boşluk bir şey yapmaz).
    pub directlook_enabled: bool,
    /// Space hands the file to QuickLook (QL-Win) instead of DirectLook (`quicklook`).
    pub space_quicklook: bool,
    /// Empty uses automatic QuickLook detection; otherwise start this executable.
    pub quicklook_path: String,
    /// Space hands the file to Seer (1218.io) instead of DirectLook (`seer`).
    pub space_seer: bool,
    /// A double click (or Enter) on a picture shows it in DirectLook instead of handing it to the system's photo viewer, so a
    /// folder of pictures can be flipped through with the preview's arrows.
    pub look_pictures_open: bool,

    // ---- Quick search (quick_search.rs)
    /// A global shortcut opens the quick search: apps, files, bookmarks, the web.
    pub quick_search: bool,
    /// Its shortcut, in GPUI's syntax ("alt-space").
    pub quick_search_keys: String,
    pub web_search: WebSearch,
    /// Chrome's and Edge's bookmarks are searched too (read on this PC only).
    pub quick_search_bookmarks: bool,
    /// Maximum file and folder matches shown in HyperSearch (issue 1847).
    pub quick_search_file_limit: usize,
    /// With nothing typed, HyperSearch lists what was opened lately; off: it shows nothing until something is typed (issue 41:
    /// "Add an option to show/hide recent searches").
    pub quick_search_recent: bool,
    /// A tap of the Windows key alone opens HyperSearch instead of Start, Windows' or ours (issue 5062). Off by default. It needs
    /// `quick_search`, and works with and without the Dock.
    pub quick_search_win_key: bool,
    /// HyperSearch as a narrow bar with round corners that springs open in the upper part of the screen; off: the ordinary window.
    pub quick_search_bar: bool,
    /// How far (right, down, logical px) the user has moved that bar from its own place; `None`: not moved.
    pub quick_search_bar_moved: Option<[f32; 2]>,
    /// The command palette (Ctrl+Shift+P) lists past folders among the commands once something is typed (`folder_history`). Off:
    /// commands only; Ctrl+P still searches past folders.
    pub palette_folder_history: bool,
    /// Tab and Shift+Tab go round the window's parts: the tab bar (Left and Right pick a tab, Enter brings it forward), the folder
    /// tree when it is shown (its own keys), the left pane and the right one of a split tab. Off: Tab walks the address bar, the tree
    /// and the list, as before.
    pub tab_focus_cycle: bool,
    /// Win+. opens our emoji panel independently of Start and clipboard history.
    pub emoji_panel: bool,
    /// Keep the emoji panel open after inserting an emoji, kaomoji or symbol instead of closing immediately (issue 5761).
    /// Off by default so the panel closes on Enter or click as before; clipboard history entries always close it.
    pub emoji_panel_stay_open: bool,
    /// A global shortcut force-stops the first removable USB drive, or reconnects a stopped one when there is one (#3065,
    /// `usb_hotkey.rs`). Off by default: stopping a drive can lose unsaved data, so nobody gets it without asking for it.
    pub usb_stop_hotkey: bool,
    /// Its shortcut, in GPUI's syntax ("ctrl-alt-u"). Empty while the shortcut was never chosen.
    pub usb_stop_hotkey_keys: String,

    // ---- Dock (dock/: `rustyfiles --dock`, a separate process; experimental)
    /// The dock runs: started with rustyfiles and when this is switched on, stopped when it is switched off.
    pub dock_enabled: bool,
    /// The dock keeps other windows from going under it (it registers as an application desktop toolbar).
    pub dock_reserve: bool,
    /// Backdrop strip behind the Dock in the reserved screen band while a maximised window is on that monitor.
    pub dock_maximized_backdrop: DockMaximizedBackdrop,
    /// Keep the chosen backdrop bar active even without a maximised window (still hidden in full screen and while tucked; issue 984).
    pub dock_backdrop_always: bool,
    /// Over the desktop only the islands show (translucent); while a window is maximised the full-width bar is there and the islands
    /// turn opaque (the taskbar behaviour of TranslucentTB's dynamic modes, on the dock's band).
    pub dock_backdrop_hide_maximized: bool,
    /// In the One bar style the bar, its islands and the dock's panels take RustyFiles' theme (Light, Dark, OLED black, a theme folder,
    /// the accent and the material) instead of the system's glass tones. Off: the dock looks as it always did.
    pub dock_bar_app_theme: bool,
    /// Place the dock on the bottom or right edge.
    pub dock_position: DockPosition,
    /// The city the dock's weather is for. Empty: no weather and no network request.
    pub dock_weather_city: String,
    /// The dock's weather is for the PC's approximate position from Windows' location service (off by default). The order: the position
    /// when this is on and Windows gives it, else the city above, else no weather (see `rf_win::weather_location`). The position is
    /// never stored here or anywhere else.
    pub dock_weather_location: bool,
    /// The dock's logo opens our own Start panel and its search field our own search (on). Off: the old behaviour, the logo sends the
    /// Windows key and the field opens the quick search window.
    pub dock_own_start: bool,
    /// Optional path to a custom Start button image (PNG, SVG, ICO, JPG, WebP, BMP, GIF). Empty uses the built-in 4-square logo.
    pub dock_start_icon: String,
    /// The dock's network and volume symbols open our own control centre (on). Off: the old behaviour, they send Win+A (Windows' quick
    /// settings).
    pub dock_own_control_centre: bool,
    /// Our control centre has a brightness slider for each external monitor (on). Off: external monitors are sent nothing (some
    /// go black or reconnect when asked over DDC/CI); a laptop's own panel keeps its slider.
    pub dock_monitor_brightness: bool,
    /// Our control centre's volume slider plays Windows' Default Beep when the volume is changed, as Windows 10's taskbar slider did
    /// (off; PR 1435).
    pub dock_volume_preview_sound: bool,
    /// A click on the dock's volume symbol opens our control centre with its mixer open (the output devices, each with its own
    /// level and the programs that play on it, as EarTrumpet's flyout) instead of with nothing opened out (off). Only with our own
    /// control centre; the wheel over the symbol is the system's volume either way.
    pub dock_volume_mixer: bool,
    /// A right click on the dock's volume symbol opens its menu (sound settings, volume mixer, hide this icon, dock settings), as
    /// the network symbol's does (off). Off: the released behaviour, the output devices at once. The left click is the same either way.
    pub dock_volume_right_click_menu: bool,
    /// Our control centre has a button that opens Windows' own quick settings (off; issue 4874): Win+A and the dock's symbols keep
    /// opening ours.
    pub dock_cc_windows_button: bool,
    /// The parts of our control centre the user hid (Settings > Dock): names of `dock::cc_model::PARTS` (a tile, a card, the row of
    /// quick buttons) and of single quick buttons (`Quick::key`). Empty: everything the machine has is shown.
    pub dock_cc_hidden: Vec<String>,
    /// The dock's clock opens our own calendar panel (on). Off: the old behaviour, it sends Win+N (Windows' notification centre and calendar).
    pub dock_own_calendar: bool,
    /// Show ISO week numbers beside the rows of the dock's own month grid.
    pub dock_calendar_weeks: bool,
    /// The dock's bell opens our own notification panel and wears a dot while there are notifications (on). Off: the old behaviour,
    /// it sends Win+N.
    pub dock_own_notifications: bool,
    /// The order of the right island's own buttons, as keys ("eject", "security", "network", "volume"); empty: the usual order. A list
    /// that names only some, or names a key this version does not know, is completed (`rf_win::dock::status_order`).
    pub dock_status_order: Vec<String>,
    /// Which of those buttons the user hid (the same keys); empty: all are shown.
    pub dock_status_hidden: Vec<String>,
    /// When the input language is switched in the window the user types in, its short name ("ENG", "RUS") shows for a moment next to
    /// the text caret, or the pointer when the window has no caret to find, as on a Mac (off; `dock/lang_hint.rs`). The dock shows it:
    /// nothing runs while the dock is off.
    pub dock_language_hint: bool,
    /// The left and the right island are as tall as the middle one (off: they are lower, as they always were). While the dock is thin
    /// under a maximised window all three are the thin height either way.
    pub dock_side_tall: bool,
    /// When on (default), the left and right islands follow `dock_size`; when off, they use `dock_side_size` independently.
    pub dock_side_same: bool,
    /// Independent scale for the left and right islands in percent (75..=150; used when `dock_side_same` is false).
    pub dock_side_size: u8,
    /// When on (default), the Docks on the other monitors have the main Dock's size; when off, they use `dock_other_size`.
    pub dock_other_same: bool,
    /// The Dock's size on the other monitors in percent, read as `dock_side_size` is (used when `dock_other_same` is false).
    pub dock_other_size: u8,
    /// The dock hides at the bottom of the screen and comes up when the pointer reaches the edge (off; issue 112). It reserves no
    /// band then: windows use the whole screen.
    pub dock_autohide: bool,
    /// With auto-hide on: the dock hides only while a window lies where it stands, and comes back up when that window is minimised,
    /// closed or moved away (off: it hides whenever the pointer leaves it). A user on Discord, 2026-11-20.
    pub dock_autohide_windows: bool,
    /// With auto-hide on: the dock comes up while HyperSearch is open, on the search's monitor (off: the pointer alone brings it up;
    /// issue 5321).
    pub dock_autohide_search: bool,
    /// With auto-hide on: how long the pointer may be away before the dock goes down, in tenths of a second (9 = 0.9 s, as before;
    /// 0 = at once). Pa.One1 on Discord, 2026-12-05: "remove the 1 sec wait after moving cursor away from the taskbar".
    pub dock_autohide_delay: u8,
    /// With auto-hide on: the dock slides down over the screen's edge and back up instead of vanishing and appearing at once. On by
    /// default since 2026-12-24 (the owner: with auto-hide on, the motion should be there). Pa.One1 on Discord, 2026-12-05:
    /// "Transitions (slide down) in autohide".
    pub dock_autohide_slide: bool,
    /// With a dock on every monitor: the Start button is on the main screen's dock only, and Start (its button, the Windows key, the
    /// corner, a search) always opens there (off; issue 907, as Windows' taskbar can be set).
    pub dock_start_main_only: bool,
    /// The Start logo's four outer corners clearly rounded, as the newer Windows logos have, instead of barely (off).
    pub dock_start_logo_round: bool,
    /// Published calendar addresses (iCal: Google Calendar's "secret address in iCal format", Outlook's or Apple's published link),
    /// one per line, each with the calendar's colour after it if the user wants (`https://… #30D158`): their events are shown together
    /// in the Dock's calendar, read-only (empty: none, and nothing is fetched). Secrets: never logged.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dock_calendar_url: String,
    /// With auto-hide on: how long the pointer has to stay at the screen's edge before the dock comes up, in tens of milliseconds
    /// (0: at once, as it always did). With a wait, the buttons along the bottom of a window can be used without the dock coming up
    /// over them each time the pointer passes the edge.
    pub dock_reveal_delay: u8,
    /// The dock's islands on a solid fill instead of the glass (off; issue 113).
    pub dock_opaque: bool,
    /// Optional opacity override for the dock islands (`0..=100%`). `None` keeps the shipped defaults (100% opaque in solid mode, default HyperGlass tint in glass mode).
    #[serde(default)]
    pub dock_opacity: Option<u8>,
    /// The glass's tone follows what is behind it: light glass with dark text over a bright page (off since 1.3.4, the user's choice;
    /// on before). Off: the theme alone decides,
    /// glass or not (issue 388: "the dark theme randomly resets to light" over a bright window).
    pub dock_adaptive_tone: bool,
    /// A soft shadow under the dock's and the tray's icons while the glass is light, so a white or light grey icon still shows (off;
    /// `rf_win::dock::icon_shadow`).
    pub dock_icon_shadow: bool,
    /// The Dock without its motions and on a solid fill: less work while a game keeps the graphics card busy (issue 133).
    pub dock_performance: bool,
    /// A thin "Show desktop" strip at the right end of the primary monitor's right island, after the bell, as on Windows' taskbar (off;
    /// issue 127).
    pub dock_show_desktop: bool,
    /// Allow out-of-process add-ons to publish declarative widgets on the Dock islands via
    /// `<addons_root>/dock-widgets/*.json` (off by default; no watcher runs while off; issue 3863).
    pub dock_external_widgets: bool,
    /// Task Manager from the Dock (the menu of a right click on an island's empty glass, Start) is the HyperTask add-on when it is
    /// installed, not Windows' own (off; issue 1096).
    pub dock_hypertask: bool,
    /// Ctrl+Shift+Esc opens the HyperTask add-on instead of Windows' Task Manager, caught by the keyboard layer, so that no
    /// administrator right or registry change is needed (off). Only while the add-on is installed; Windows' Task Manager is the way
    /// out when it fails to start.
    pub hypertask_key: bool,
    /// The snip (Win+Shift+S, the control centre's button, `--snip`) is the HyperSnip add-on's while it is installed. On: installing
    /// the add-on is the choice; the built-in snip stays for when it is switched off, removed, or fails to start.
    pub hypersnip_snip: bool,
    /// The Dock's clock shows the seconds, and is then drawn again every second (off by default).
    pub dock_clock_seconds: bool,
    /// The Dock's clock is the time alone, one line, without the date under it (off). A user wanted the bar as quiet as a clock
    /// that only says the time; the date stays one hover away in the clock's tooltip and one click away in the calendar.
    pub dock_clock_hide_date: bool,
    /// The battery button shows the percentage under its symbol, and both take a colour when it runs low or charges (off). A user
    /// on Discord, 2026-12-05: "I forget to charge my laptop because the icon remains white and with no battery level".
    pub dock_battery_level: bool,
    /// The battery button is a rounded block filled as far as the level, with the number and a small picture of the state (a bolt,
    /// "!" when nearly empty, battery saver's leaf) in it, as Samsung's One UI 7 draws its battery (off): on the small symbol the state
    /// could not be made out.
    pub dock_battery_block: bool,
    /// The app's name under each icon of the middle island (off). Issue 137: "would really like to see app names under the icon".
    pub dock_labels: bool,
    /// One colour for the Dock's text, `#RRGGBB` (empty: the look's own, light on dark glass and dark on light glass). A user wanted
    /// the window titles and the clock full white: the look draws them at 70 to 94 % white, and a theme folder's colours reach the
    /// Dock only in the One bar that follows the app's theme.
    pub dock_text_color: String,
    /// Pinned apps that are not running stand in the left island, as launchers; the middle one holds the running apps (off). Issue 137:
    /// "I would like to see apps pinned appearing on the left dock when they are not open".
    pub dock_pins_left: bool,
    /// The bottom dock's apps beside Start and search instead of in the middle of the screen, as on Windows 10 (off). Issue 2004;
    /// the layout is vtinev's, from pull request 2021.
    pub dock_apps_left: bool,
    /// The bottom dock's left island (Start and search) right before the apps instead of at the screen's left edge, the two centred
    /// together, as on Windows 11 (off). Issue 971.
    pub dock_left_centre: bool,
    /// The space between Start and the apps while they are centred together, logical px (`layout::LEFT_CENTRE_SPACE`, 48, unless
    /// chosen). Issue 971: the default room for the icons to grow looked like too big a gap with the magnification off.
    pub dock_left_centre_space: u8,
    /// Legacy combined switch migrated into `dock_hide_recycle_bin` and `dock_hide_downloads` on load; kept so older files still read cleanly.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dock_hide_places: bool,
    /// The middle island without the Recycle Bin (off by default).
    pub dock_hide_recycle_bin: bool,
    /// The middle island without the Downloads folder (off by default).
    pub dock_hide_downloads: bool,
    /// Task Manager shown in the middle island beside the places (off).
    pub dock_show_task_manager: bool,
    /// A line between the pinned apps and the running ones that are not pinned (off; the same request).
    pub dock_running_divider: bool,
    /// The apps used last, when they are neither pinned nor running, stand after the running apps behind a line of their own, as the
    /// macOS Dock keeps them (off; `rf_win::dock::recents`). Which apps ran is kept in `dock-recents.json` only while this is on.
    pub dock_recent_apps: bool,
    /// In our Alt+Tab switcher the card under the pointer becomes the selection, and letting go of Alt goes to it (off: the pointer
    /// only lights a card, the keys keep the selection). Both ways were asked for on Discord: a hand resting on the mouse took the
    /// selection from the keys (2026-12-04, 2026-12-06), and pointing at a card was how others chose (2026-12-07).
    pub dock_switcher_hover_selects: bool,
    /// Alt+` (the key above Tab) is left to the program in front and to other shortcuts instead of opening our switcher with only
    /// the front app's windows (off: Alt+` stays the switcher's, as it always was; issue 4712). Alt+Tab is not changed.
    pub dock_switcher_leave_grave: bool,
    /// With rustyfiles in Explorer's place: Win+Shift+S is left to another screenshot program instead of starting our snip (off: it
    /// goes with the other Windows-key chords, as it always did; issue 4296).
    pub dock_leave_win_shift_s: bool,
    /// The same for Win+V and a clipboard manager. Our own clipboard history (`shell_clip_panel`) still takes the key while it is on.
    pub dock_leave_win_v: bool,
    /// Win+1 .. Win+0 are left to other programs (a window manager's workspaces) instead of opening the dock's apps (off: the
    /// dock takes them, as the taskbar does). The rest of the Windows key stays the dock's.
    pub dock_leave_digits: bool,
    /// Our Alt+Tab switcher stands on liquid glass (on, as it always has; issue 1874). Off, the switcher opens on a solid opaque
    /// panel instead: no glass engine, no transparency, whatever the main window's backdrop and Windows' own transparency say.
    #[serde(skip_serializing_if = "is_true")]
    pub dock_switcher_glass: bool,
    /// The badges programs put on their taskbar buttons (a chat's unread count) are shown on their icons in the dock (off; issue 705).
    /// They come through the tray host (`rf_win::dock::badges`), so only while it runs.
    pub dock_app_badges: bool,
    /// The icon of an app whose window asks for attention bounces in the dock for a while, besides carrying the dot (off;
    /// `dock/feedback.rs`).
    pub dock_attention_bounce: bool,
    /// The dock shows nothing for a window that asks for attention: no dot, no bounce, and an auto-hidden dock does not come up for it
    /// (off; issue 4937). Windows' own "Show flashing on taskbar apps" does the same without this.
    pub dock_ignore_attention: bool,
    /// The dock's springs swing a little past their target and back (off): the icons' growth as the pointer comes in, an icon's
    /// slide into its new place.
    pub dock_lively: bool,
    /// How fast the dock's own motions run, in percent of their usual speed (100: as they always ran): the icons' growth, an icon's
    /// slide into its new place, the change between the thin and the full dock, auto-hide's slide and the Start logo.
    pub dock_animation_speed: u8,
    /// The dock's icons stay where they are: a drag does not move them (off; a Discord request, 2026-11-28: "fixing the icon
    /// position").
    pub dock_lock_icons: bool,
    /// The islands' corner radius in logical px (0 to 32; issue 463). 24 is the dock's own.
    pub dock_corner_radius: u8,
    /// The distance of the islands from the edge the dock stands at, in logical px (0 to 16; issue 4359). 4 is the dock's own;
    /// 0 stands flush with the screen edge.
    pub dock_edge_gap: u8,
    /// The size of the window previews over the Dock's icons, in percent of the normal (issue 463): 80, 100, 130 or 160.
    pub dock_preview_size: u8,
    /// Hover previews open closer to the Dock's glass (off by default).
    pub dock_preview_near: bool,
    /// Apps never shown in the dock: program file names or app names, separated by commas (the same request).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dock_ignored_apps: String,
    /// Programs whose windows never make the dock hide as for a full-screen game or video, even when they cover the whole monitor:
    /// program file names separated by commas (for example FL64.exe, Lightshot.exe).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub dock_fullscreen_ignored_apps: String,
    /// The left island's search: a field, its button only, or none (`DockSearch`).
    pub dock_search: DockSearch,
    /// A click on the dock's search field or button opens HyperSearch instead of the Start panel (issue 41). Off by default.
    pub dock_search_hypersearch: bool,
    /// Win+S and Win+Q open the dock's search (as a click on it) instead of Windows' search, while the Windows key opens our Start.
    /// Off by default: with it off the keys are Windows' own, as they always were.
    pub dock_win_search: bool,
    /// Win+V and in-memory clipboard history, also beside Explorer. Off independently of Win+.
    pub shell_clip_panel: bool,
    /// The tray icons of the right island stand closer together (18 px a cell instead of 24; off). Issue 34.
    pub dock_tray_compact: bool,
    /// The tray icons in two rows at their usual size (off). Issue 34: compact was too small on a wide screen.
    pub dock_tray_two_rows: bool,
    /// Every tray icon of the right island stands in the strip at all times (off): no cap, no chevron, nothing waits in the hidden-icons
    /// panel. The strip grows to the left as far as its icons need, and the island's width follows. A dock that is off by default
    /// (a new setting) and has its own switch on the Dock page and in the island's menu.
    pub dock_tray_all_icons: bool,
    /// Turning the mouse wheel over a running app's icon in the dock turns that app's own sound level up or down (on; issue 21).
    pub dock_scroll_volume: bool,
    /// With `dock_scroll_volume`, the wheel over a dock app's icon turns the system's overall volume instead of the app's own level,
    /// as the wheel over the volume symbol does (off; issue 3604).
    pub dock_scroll_volume_overall: bool,
    /// How far a notch of the wheel turns a volume on the dock, in hundredths: over the volume symbol and, with `dock_scroll_volume`
    /// or `dock_scroll_volume_overall`, over an app's icon. 0 (the default) keeps each one's own step: 2 for the system's volume, as
    /// over Windows' own symbol, and 5 for an app's.
    pub dock_scroll_volume_step: u8,
    /// How much the dock's icons grow under the pointer (off / subtle / full).
    pub dock_magnify: DockMagnify,
    /// Resting the pointer on a running app's icon in the dock shows a preview of its windows (on; the dock itself is opt-in). Off: nothing.
    pub dock_hover_previews: bool,
    /// HyperIsland (notes/design/2026-12-13-hyperisland.md): the middle island grows upwards for a moment when the volume, the
    /// brightness, a headset, the charger, the keyboard language or a drive changes. Off by default (a new setting), its own switch.
    pub dock_hyperisland: bool,
    /// HyperIsland also says whether Caps Lock, Num Lock or Scroll Lock is on when its key is pressed (off).
    pub dock_hyperisland_lock_keys: bool,
    /// Do not pop up HyperIsland for song changes while a full-screen program is on that monitor, borderless included (off; issue 4747).
    pub dock_hyperisland_hide_music_fullscreen: bool,
    /// A middle click on a window's card in the hover preview asks that window to close, as on Windows' taskbar (off).
    pub dock_preview_middle_close: bool,
    /// A middle click on a running app's icon in the dock asks the window used last to close instead of starting another
    /// instance (off).
    pub dock_middle_click_close: bool,
    /// A right click on an app's icon in the dock opens the dock's own app menu (on). Off: it does nothing, as before.
    pub dock_app_menu: bool,
    /// The rows of that menu the user hid (Settings > Dock): names of `rf_win::dock::appmenu::Hideable`. Empty: every row the app has
    /// is shown.
    pub dock_app_menu_hidden: Vec<String>,
    /// A right click in the room between two islands of the dock, or between the dock and the edge it stands at, opens the dock's own
    /// menu, the one of the empty glass (off). Off: the click goes to what is behind the dock, the desktop's menu on the bare desktop.
    /// On, that room takes every other click too.
    pub dock_gap_menu: bool,
    /// While a window is maximised on the dock's monitor the middle island drops to the side islands' height, the band it reserves
    /// shrinks with it, and it grows back when the pointer comes near (on; the dock itself is opt-in). Off: the dock of before.
    pub dock_thin_when_maximized: bool,
    /// Keep a thin middle island thin under the pointer while a maximised window stands on its band (off; magnification still works).
    pub dock_keep_thin_on_hover: bool,
    /// The thin dock stays thin while no window is open on its monitor too, as if one stood on its band, instead of growing to its full
    /// size over the empty desktop (off; issue 3834). It grows under the pointer as it does over a maximised window.
    pub dock_thin_when_idle: bool,
    /// The middle island is always as low as the side islands, as the thin dock is under a maximised window, and does not grow under
    /// the pointer (off). The user, 2026-12-21: "the reverse of Side islands as tall as the Dock".
    pub dock_middle_low: bool,
    /// Opt-in: contract the middle island horizontally while thin.
    pub dock_compact_when_thin: bool,
    /// In the One bar style at the bottom the middle island is a row of task buttons, a running app's with its window's title, that
    /// stays as thin as the bar. Off: the icons, as always.
    pub dock_window_titles: bool,
    /// The text size of those task buttons' titles, in the dock's own units (12, the size they always had). A user wanted them a
    /// size larger to read them at a glance on a 1440p screen; the button keeps its width, so a larger title shows fewer letters.
    pub dock_window_title_size: u8,
    /// The Start panel shows "Önerilenler" (the documents opened most recently) under the pinned apps (on). Off: the section is not
    /// drawn and the pinned grid takes its room.
    pub dock_start_recommended: bool,
    /// Skip the confirmation step when choosing Restart or Shut down from the Start panel or Dock power menu (issue 3196). Off by
    /// default so nobody loses unsaved work by accident.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dock_power_skip_confirmation: bool,
    /// Show pinned apps and the alphabetical list together when Start opens.
    pub dock_start_app_overview: bool,
    /// The Start panel grows out of the left island: the island's glass widens upwards into the panel and shrinks back into the island
    /// when it closes (`dock/grow_host.rs`). On by default; off: the panel opens above the island as a window of its own, as it always did.
    pub dock_start_grow: bool,
    /// The Start panel's size, percent of the panel as it always was (642 x 720, six columns of tiles): 100 unless the user chose
    /// another. The width goes by whole columns, the height by the percent (`rf_win::dock::startpage::dims`, which also holds it
    /// to what Settings offers). Read when the panel opens.
    pub dock_start_size: u8,
    /// How big the whole dock is (small / medium / large / extra large; medium is the dock as it always was).
    pub dock_size: crate::size_pref::DockSizePref,
    /// A dock on every monitor, not only the primary one (on by default; the dock itself is opt-in). The other
    /// monitors' docks hold the Start logo and search, the apps, and the clock and bell. Off, or with one monitor: the single dock of before.
    pub dock_all_monitors: bool,
    /// With a dock on every monitor: whether every dock shows every running app, or an app only where its window is.
    pub dock_apps_where: DockAppsWhere,
    /// With a dock on every monitor: keep idle pinned apps on the main screen's dock only; other screens' docks show only running
    /// apps (issue 1644). Off by default.
    pub dock_pins_main_only: bool,
    /// With a dock on every monitor: the Recycle Bin and Downloads on the main screen's dock only, so they are not repeated on
    /// every screen. The two hide switches above still apply to the main dock. Off by default.
    pub dock_places_main_only: bool,
    /// The Dock also shows the windows of the other virtual desktops, as Windows' taskbar can (issue 5261); a click goes to the
    /// window's desktop. Off by default: only the desktop the user is on.
    pub dock_all_desktops: bool,

    // ---- The dock's parts (shell/: `rustyfiles --shell`, the dock's process). ONE switch starts them all: `dock_enabled` (Settings ->
    // Dock). These are the parts' own values, kept in the file under their old names: a part runs when `dock_enabled` is on AND its own
    // value is not false (`dock/parts.rs` is the rule). Their default is true. Since the settings redesign's M28 each has its own
    // switch on the page of what it replaces, mirrored under the Dock switch. Files written before the one switch hold `false` here
    // (the old default was written into every saved file): a false is read as "held off", and that part's switch shows it off.
    /// Our desktop (the wallpaper, the icons) is drawn over Explorer's, one window per monitor, while the shell host runs. Explorer's
    /// desktop stays underneath and is visible again when the host stops.
    pub shell_desktop_cover: bool,
    /// A tap of the Windows key alone opens rustyfiles' Start panel instead of Windows' (the shell host listens to the keyboard with a
    /// system-wide hook while this or `shell_own_switcher` runs; see `shell/keylayer.rs`).
    pub shell_win_key: bool,
    /// Alt+Tab opens rustyfiles' window switcher instead of Windows' (same hook).
    pub shell_own_switcher: bool,
    /// The shell host owns a window of class `Shell_TrayWnd` in front of Explorer's, takes the icons programs send to the notification
    /// area, and passes every message on to Explorer's own window unchanged (see `shell/trayhost.rs`, `docs/design/tray-host.md`).
    pub shell_tray_host: bool,
    /// Explorer's taskbar windows (and with them its notification icons) are hidden while the dock runs and shown again when it stops;
    /// only with rustyfiles-shellguard.exe running as the safety net (see `shell/taskbar_hide.rs`).
    pub shell_hide_taskbar: bool,
    /// With `shell_hide_taskbar`: Explorer's own auto-hide is NOT turned on, so the hidden taskbar does not slide up when the pointer
    /// touches the screen's edge (off: the auto-hide is turned on, as before; see `shell/taskbar_hide.rs`).
    pub shell_taskbar_fully_hidden: bool,
    /// The shell's media and volume keys while nobody owns the shell window: the part of `shell/live.rs` that takes the keys
    /// Explorer would have answered (issue 2761). Like the five parts above it is on by default and follows the one dock switch:
    /// with Explorer away these keys are dead without it, and beside Explorer it does nothing either way.
    pub shell_volume_keys: bool,
    /// With `shell_hide_taskbar`: Windows keeps its minimize and restore flight, to where the window's button is on the hidden taskbar
    /// (off: the dock's shell hook drops that flight, as since 1.1.6; Discord, 2026-12-10: "app windows lose their transitions").
    /// See `shell/taskbar_hide.rs`.
    pub dock_minimize_flight: bool,
    /// Every screen snip is also saved to Pictures\Screenshots without asking (off: it is only copied to the clipboard, and the
    /// notice's Kaydet button saves it by hand). See `snip/`.
    pub snip_autosave: bool,
    /// A short sound when a snip is taken (on: the user, 2026-12-15, "there is still no sound when I snip"; it can be turned off).
    /// See `snip/` and `rf_win::sound::shutter`.
    pub snip_sound: bool,
    /// Set once a build with the one switch has read the file (`dock/parts.rs`, FILES FROM BEFORE). While the file does not have it and
    /// has the dock on, the parts it does not name are held off (see [`Settings::migrate`]); the first save writes it, together with the
    /// held values, so that the hold survives the marker.
    pub dock_one_switch: bool,
    /// Not in the file. The parts' own values the file did not name, when it came from before the one switch with the dock on: what
    /// [`Settings::migrate`] turns into held-off values. Empty for every other file.
    #[serde(skip)]
    pub parts_unnamed_in_old_file: Vec<String>,

    // ---- Desktop (shell/desktop/; Settings -> "Masaüstü"; experimental, it only matters while the desktop part runs)
    // Each system icon of the desktop (and "show desktop icons" as a whole) follows Windows' own setting by default; "show" and "hide"
    // are this app's own choice and are never written to Windows' settings (see `rf_core::desktop::virtuals`).
    pub desktop_icon_this_pc: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_user_files: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_network: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_recycle_bin: rf_core::desktop::virtuals::IconChoice,
    pub desktop_icon_control_panel: rf_core::desktop::virtuals::IconChoice,
    /// "Show desktop icons" as a whole: follow Windows, always show, or hide every icon (files included).
    pub desktop_show_icons: rf_core::desktop::virtuals::IconChoice,
    /// The desktop's wallpaper is drawn with rounded corners of this radius (logical px; 0, the default: square, as it always was).
    /// All four corners of every monitor, black behind them (`rf_core::desktop::corners` for the bottom pixel row). An experiment
    /// to go with the dock's round islands.
    pub desktop_corner_radius: u8,
    /// Leaves rustyfiles' desktop cover transparent so live wallpaper / widget apps (Wallpaper Engine, Lively, Rainmeter) show
    /// behind the icons, and starts the shell-mode `Progman` / `WorkerW` host when Explorer is not running (issues #1310, #961, #332).
    pub desktop_live_wallpaper: bool,
    /// Hide desktop badges without changing the folder view preference.
    pub desktop_hide_arrows: bool,
    /// `desktop_live_wallpaper` was turned on by itself once, because Wallpaper Engine or Lively was seen running (`shell::cover`), or
    /// that was looked at and the user had it on already. Never again after that: turned off later, it is the user's choice.
    pub live_wallpaper_offered: bool,
    /// That turn happened and its notice (`notices`) is still to be shown.
    pub live_wallpaper_notice_due: bool,
    /// A request, taken once: the next time rustyfiles' own desktop starts, it takes the icon positions of Windows' desktop again (as the
    /// first start does) and clears this. Off by itself afterwards; a copy that fails leaves it on for the start after.
    pub desktop_copy_windows: bool,

    // ---- Ferry (sending files to rustyfiles on the network's other devices; Settings -> "Ferry"; crates/rf-nearby and ferry.rs)
    /// Ferry runs in the main process (off by default: it listens on a network port, and Windows' firewall may ask about that).
    pub ferry_enabled: bool,
    /// Who sees this PC: nobody, its trusted devices (the default), or everyone. "Everyone" lasts ten minutes and a start reads it as
    /// trusted devices.
    pub ferry_visibility: FerryVisibility,
    /// The name the other devices show for this PC; empty: the PC's own name.
    pub ferry_name: String,
    /// Where received files go; empty: the Downloads folder.
    pub ferry_inbox: String,
    /// Where HyperDownload puts what the browsers hand it; empty: the Downloads folder (HyperDownload issues 1 and 3).
    pub hd_downloads: String,
    /// Files from a trusted device are taken without asking, into the folder above (on).
    pub ferry_auto_accept_trusted: bool,
    // ---- Settings' own memory (the settings redesign, design 4.2 and 6.8; kept by every reset and left out of an export)
    /// The last settings changed, newest first, at most 20: (the field, its value before the change as TOML, when in ms). The
    /// Overview shows five of them with an Undo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings_recent: Vec<(String, String, i64)>,
    /// The address of the Settings page shown last (`dock/look`); empty: Settings opens on the Overview.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub settings_page: String,
}

/// Settings -> Files: the number after the name of several items renamed to one name with F2 (issue 5754).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SameNameNumber {
    /// "name (1)", as File Explorer.
    #[default]
    Spaced,
    /// "name(1)".
    Tight,
    /// "name1".
    Plain,
    /// "name_01".
    Underscore,
}

impl SameNameNumber {
    /// What stands between the name and its extension for the number `n`.
    pub fn text(self, n: u32) -> String {
        match self {
            Self::Spaced => format!(" ({n})"),
            Self::Tight => format!("({n})"),
            Self::Plain => n.to_string(),
            Self::Underscore => format!("_{n:02}"),
        }
    }
}

/// Settings -> General: closing the window's only tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LastTabClose {
    /// The window closes with it, as in Explorer.
    #[default]
    Window,
    /// The window stays and the tab goes to Home (on Home already: nothing happens).
    Home,
}

/// Settings -> Files: the unit of the Size column in Details (issue 5810).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SizeUnit {
    #[default]
    Auto,
    Bytes,
    Kb,
    Mb,
    Gb,
}

impl SizeUnit {
    /// The unit as `rf_core::format::size_in_step` takes it.
    pub fn step(self) -> Option<usize> {
        match self {
            Self::Auto => None,
            Self::Bytes => Some(0),
            Self::Kb => Some(1),
            Self::Mb => Some(2),
            Self::Gb => Some(3),
        }
    }
}

/// Settings -> General: what a new tab opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum NewTabOpens {
    #[default]
    Home,
    Current,
    /// The folder in `new_tab_folder` (a discussion of 2026-11-25: "a folder of your choice for what the + button opens").
    Folder,
}

/// Settings -> Ferry: who sees this PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FerryVisibility {
    Off,
    #[default]
    Trusted,
    Everyone,
}

/// Where the Recycle Bin sits in the sidebar (PR 847).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SidebarRecyclePlace {
    /// At the bottom of the sidebar, above Settings, staying put while the list scrolls.
    #[default]
    Bottom,
    /// In the scrollable sidebar list, under the tags (HyperDownload moves there with it unless pinned).
    List,
    /// Among the pinned folders at the top of the sidebar, reorderable.
    Pinned,
}

impl SidebarRecyclePlace {
    pub fn is_bottom(&self) -> bool {
        matches!(self, Self::Bottom)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemePref::System,
            language: Lang::System,
            layout_direction: LayoutDirection::Auto,
            default_view: DefaultView::Adaptive,
            default_row_size: 1,
            default_grid_size: 2,
            show_hidden: false,
            preview_open: true,
            picker_preview_open: true,
            picker_sidebar_rail: true,
            picker_see_through: false,
            picker_size: None,
            dialog_placement: DialogPlacement::default(),
            dialog_auto_jump: false,
            sidebar_open: true,
            sidebar_rail: false,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            sidebar_text_percent: 0,
            sidebar_compact: false,
            sidebar_medium: false,
            sidebar_extra_compact: false,
            explorer_sidebar_width: None,
            sidebar_hidden: Vec::new(),
            sidebar_folded: Vec::new(),
            drive_places: Vec::new(),
            sidebar_groups: Vec::new(),
            sidebar_groups_on: false,
            projects_on: false,
            projects: Vec::new(),
            project_open: None,
            projects_outside_pinned: None,
            projects_outside_groups: Vec::new(),
            drive_place_icons: Vec::new(),
            home_hidden: Vec::new(),
            home_split_drives: false,
            home_drives_list: false,
            recent_cleared_ms: 0,
            recent_hidden: Vec::new(),
            recent_removed: Vec::new(),
            search_history: Vec::new(),
            search_max_results: DEFAULT_SEARCH_MAX_RESULTS,
            toolbar_hidden: Vec::new(),
            toolbar_order: Vec::new(),
            toolbar_right_order: Vec::new(),
            toolbar_look: Vec::new(),
            toolbar_icon_size: ToolbarIconSize::Medium,
            toolbar_windows_icons: false,
            sidebar_windows_icons: false,
            toolbar_accent_icons: false,
            menu_windows_icons: false,
            toolbar_extra: Vec::new(),
            toolbar_commands: Vec::new(),
            preview_width: 300.,
            preview_position: rf_core::previewpane::PreviewPos::Right,
            preview_height: rf_core::previewpane::BOTTOM_DEFAULT_H,
            preview_picture_height: None,
            restore_session: true,
            session_tabs: Vec::new(),
            session_panes: Vec::new(),
            session_tab_marks: Vec::new(),
            session_active: 0,
            saved_sessions: Vec::new(),
            pinned: None,
            folder_aliases: Default::default(),
            hidden_drives: Vec::new(),
            hidden_places: Vec::new(),
            accent_color: String::new(),
            accent_active_tab: false,
            accent_address_bar: false,
            accent_commandbar: false,
            open_rules: Vec::new(),
            open_packaged_alone: false,
            run_in_background: true,
            hide_tray_icon: false,
            show_perf_info: false,
            notify_long_ops: true,
            sound_long_ops: false,
            auto_update: true,
            beta_updates: UpdateChannel::Stable,
            dismissed_update: None,
            show_whats_new: true,
            whats_new_seen: String::new(),
            first_start_ms: 0,
            starts: 0,
            star_asked: false,
            donate_next_ms: 0,
            donate_never: false,
            donate_seen: 0,
            strip_answered_ms: 0,
            discord_shown_ms: 0,
            discord_answered_ms: 0,
            discord_next_ms: 0,
            review_shown_ms: 0,
            review_answered_ms: 0,
            review_next_ms: 0,
            quick_setup_closed: false,
            quick_setup_clicked: Vec::new(),
            tips_off: false,
            tips_done: Vec::new(),
            tips_waiting: Vec::new(),
            tip_answered_ms: 0,
            adaptive_offered: false,
            background_offered: false,
            flight_offered: false,
            background_notice_due: false,
            show_extensions: true,
            hide_shortcut_extensions: false,
            hide_shortcut_arrows: false,
            keybindings: Default::default(),
            dialog_folders: Default::default(),
            dialog_last_folders: Default::default(),
            dialog_windows_apps: Vec::new(),
            window: None,
            window_display: None,
            date_format: DatePref::Application,
            startup: StartupPref::Continue,
            startup_pages: Vec::new(),
            focus_new_tab: false,
            reuse_existing_tab: false,
            new_tabs_beside: false,
            new_tab_opens: NewTabOpens::Home,
            new_tab_folder: String::new(),
            reuse_new_tab: false,
            last_tab_close: LastTabClose::Window,
            tab_close_buttons: true,
            double_click_closes_tab: false,
            tabs_reach_top: true,
            menu_side_buttons: true,
            menu_show_all: false,
            new_tab_address: false,
            backspace_to_parent: false,
            drive_menu_on_path_click: false,
            this_pc_opens_home: true,
            tc_keys: false,
            tc_arrows_unmark: false,
            tc_confirm_ops: false,
            ctrl_number_tabs: true,
            ctrl_9_last_tab: true,
            pages_in_new_tab: false,
            item_hover_details: true,
            launch_in_new_window: false,
            reuse_window_on_launch: false,
            sessions_in_this_window: false,
            dual_pane_new_tabs: false,
            reveal_single_pane: false,
            dual_pane_close: DualPaneClose::Right,
            dual_pane_vertical: true,
            dual_pane_paths: true,
            pane_nav_buttons: false,
            dual_pane_tab_titles: false,
            dual_pane_tab_card: false,
            dual_pane_split: 0.5,
            menu: MenuPrefs::default(),
            convert_defaults: Default::default(),
            smooth_scroll: true,
            show_scrollbar: true,
            scrollbar_always: false,
            icon_theme: IconThemePref::Windows,
            icon_theme_pack: String::new(),
            animations: AnimPref::System,
            selection_fade_ms: default_selection_fade_ms(),
            folder_animations: FolderAnimPref::Off,
            windows_file_explorer_theme: false,
            menu_material: MenuMaterial::default(),
            compact_window: false,
            explorer_metrics: false,
            compact_menus: false,
            commandbar_over_list: false,
            commandbar_on_home: false,
            commandbar_on_home_explorer_look: true,
            picker_search_everywhere: false,
            command_bar_height: 0,
            compact_items: false,
            alternating_rows: false,
            size_column_unit: SizeUnit::Auto,
            selection_accent: 0,
            scroll_past_end: false,
            heatmap: false,
            heatmap_style: HeatStyle::Row,
            tile_name_lines: 2,
            tile_size_line: false,
            video_badge: true,
            video_badge_corner: false,
            thumb_app_badge: false,
            tile_flip: false,
            props_size: None,
            app_icon: None,
            backdrop: BackdropPref::Mica,
            solid_cleartype: false,
            tint: None,
            background_image: None,
            background_opacity: 0.2,
            hg_frost: HG_DEFAULT[0],
            hg_tint: HG_DEFAULT[1],
            hg_refraction: HG_DEFAULT[2],
            hg_flat_maximized: false,
            hg_saturation: HG_DEFAULT[3],
            hg_surface: HG_DEFAULT[4],
            hg_freeze_behind: false,
            cursor_blur: false,
            cursor_blur_opacity: rf_win::cursor_blur::Params::default().opacity,
            cursor_blur_length: rf_win::cursor_blur::Params::default().length,
            cursor_blur_speed: rf_win::cursor_blur::Params::default().min_speed,
            cursor_blur_hide: rf_win::cursor_blur::Params::default().hide,
            cursor_shake: false,
            font: None,
            text_percent: 100,
            seasonal_decor: false,
            seasonal_decor_no_dock: false,
            seasonal_desktop_snow: false,
            seasonal_snow_density: SnowDensity::Normal,
            seasonal_snow_amount: SnowConfig::default().amount,
            seasonal_snow_size: SnowConfig::default().size,
            seasonal_snow_speed: SnowConfig::default().speed,
            seasonal_snow_sway: SnowConfig::default().sway,
            seasonal_notice: String::new(),
            seasonal_strip_seen: String::new(),
            seasonal_reset_done: false,
            show_toolbar: true,
            show_statusbar: true,
            statusbar_media_duration: false,
            sync_layout: false,
            default_sort: rf_core::SortKey::Name,
            default_sort_desc: false,
            default_sort_then: Vec::new(),
            default_group: "none".into(),
            remember_folded_groups: false,
            folders_first: true,
            files_first: false,
            folders_follow_sort: false,
            columns: ColumnPrefs::default(),
            show_system_files: false,
            show_dot_files: true,
            show_thumbnails: true,
            list_thumbnails: true,
            hide_folder_thumbnails: false,
            windows_placeholder_icons: PlaceholderIconsPref::Off,
            windows_preview_icons: None,
            bookmarks_bar: false,
            bookmarks_live_drag: true,
            bookmarks_bar_tab_height: false,
            show_overlays: true,
            show_checkboxes: false,
            state_api: false,
            single_click: ClickPref::Never,
            open_folders_in_new_tab: false,
            bookmarks_in_new_tab: false,
            sidebar_in_new_tab: false,
            confirm_delete: DeletePref::PermanentOnly,
            delete_to_bin: true,
            warn_extension_change: true,
            fix_name_characters: true,
            rename_several_in_place: false,
            same_name_number: SameNameNumber::Spaced,
            rename_new_item: true,
            rename_arrows: false,
            select_on_hover: false,
            tabs_fit_names: false,
            inactive_tab_style: InactiveTabStyle::Off,
            vertical_tabs: false,
            vertical_tabs_width: 200.0,
            vertical_tabs_collapsed: false,
            list_columns_first: false,
            column_view_start_at_folder: false,
            column_view_keep_open: false,
            list_item_width: 1,
            ctrl_wheel_layouts: false,
            ctrl_wheel_scrolls: false,
            pinch_zoom: false,
            swipe_history: false,
            recent_arrivals: true,
            tab_shows_path: false,
            catch_explorer_windows: false,
            theme_folder: String::new(),
            file_type_colors: false,
            before_bundle: None,
            tab_terminal_button: true,
            preview_details: true,
            preview_autoplay_video: false,
            preview_narrow_mode: NarrowPreviewMode::Hide,
            renderer: RendererPref::Auto,
            type_to_filter: false,
            filter_arrow_navigation: false,
            type_to_search: false,
            ctrl_double_new_tab: false,
            double_click_up: true,
            middle_click_up: false,
            parent_row: false,
            row_selection_box: true,
            details_name_only: false,
            select_previous_on_up: true,
            decimal_sizes: false,
            binary_prefixes: false,
            calculate_folder_sizes: false,
            search_as_you_type: false,
            home_as_this_pc: false,
            disk_list_width: 430.,
            folder_sizes_button: false,
            preview_folder_size_on_request: false,
            preview_compare: false,
            preview_pdf_own: cfg!(target_os = "linux"),
            folder_sizes_on_network: true,
            folder_sizes_everything: false,
            duplicates_min_mb: 1,
            folder_size_on_disk: false,
            folder_size_on_hover: false,
            fast_file_ops: true,
            copy_disk_kinds: Default::default(),
            fast_recycle: true,
            copy_verify: CopyVerify::Off,
            conflict_primary: ConflictPrimary::KeepBoth,
            paste_image_format: PasteImageFormat::Png,
            wsl_drop_zone: false,
            copy_speed_limit: 0,
            copy_queue_one: false,
            status_clear_hours: 0,
            transfer_progress: TransferProgress::StatusBar,
            thumb_cache_mb: None,
            thumb_disk_cache: true,
            thumb_disk_mb: None,
            show_libraries: false,
            sidebar_user_folders: false,
            sidebar_recent: 0,
            hd_pinned_top: false,
            hd_own_window: false,
            hd_torrent_notices: true,
            hd_downloads_in_tab: false,
            hyperdrive_enabled: false,
            hyperdrive_letters: Default::default(),
            sidebar_bin_in_list: false,
            sidebar_recycle_place: SidebarRecyclePlace::Bottom,
            recycle_pin_position: None,
            addons_auto_update: false,
            sidebar_drive_space: false,
            sidebar_drive_bars: true,
            sidebar_drive_free: false,
            sidebar_network_drives_apart: false,
            sidebar_tree: false,
            sidebar_tree_follow: true,
            address_commands: true,
            address_real_names: false,
            browse_archives: true,
            extract_on_open: false,
            archive_remember_passwords: true,
            quick_compress: QuickCompress::Zip,
            archive_choices: ArchiveChoices::default(),
            quick_extract: QuickExtract::Named,
            extract_taken: ExtractTaken::Ask,
            plain_drag: PlainDrag::Auto,
            spring_folders: false,
            own_thumbnails: true,
            archives_open_in: ArchiveOpen::Here,
            open_after_extract: false,
            recycle_after_extract: false,
            search_index: true,
            name_index: true,
            index_excluded: Vec::new(),
            index_hard_drives: false,
            index_drives: Vec::new(),
            index_clouds: Vec::new(),
            ide_button: IdePref::GitRepos,
            ide_path: String::new(),
            terminal_path: String::new(),
            terminal_profile: String::new(),
            terminal_arguments: String::new(),
            text_editor_path: String::new(),
            git_path: String::new(),
            git_integration: true,
            docx_template: String::new(),
            show_flatten: false,
            space_quicklook: false,
            quicklook_path: String::new(),
            space_seer: false,
            look_pictures_open: false,
            directlook_enabled: true,
            quick_search: true,
            quick_search_keys: "alt-space".into(),
            web_search: WebSearch::Google,
            quick_search_bookmarks: true,
            quick_search_file_limit: crate::DEFAULT_FILE_RESULT_LIMIT,
            quick_search_recent: true,
            quick_search_win_key: false,
            quick_search_bar: false,
            quick_search_bar_moved: None,
            palette_folder_history: true,
            tab_focus_cycle: false,
            emoji_panel: false,
            emoji_panel_stay_open: false,
            usb_stop_hotkey: false,
            usb_stop_hotkey_keys: String::new(),
            dock_enabled: false,
            dock_reserve: true,
            dock_maximized_backdrop: DockMaximizedBackdrop::Off,
            dock_backdrop_always: false,
            dock_backdrop_hide_maximized: false,
            dock_bar_app_theme: false,
            dock_position: DockPosition::Bottom,
            dock_weather_city: String::new(),
            dock_weather_location: false,
            dock_own_start: true,
            dock_start_icon: String::new(),
            dock_own_control_centre: true,
            dock_monitor_brightness: true,
            dock_volume_preview_sound: false,
            dock_volume_mixer: false,
            dock_volume_right_click_menu: false,
            dock_cc_windows_button: false,
            dock_cc_hidden: Vec::new(),
            dock_own_calendar: true,
            dock_calendar_weeks: false,
            dock_own_notifications: true,
            dock_status_order: Vec::new(),
            dock_status_hidden: Vec::new(),
            dock_language_hint: false,
            dock_side_tall: false,
            dock_side_same: true,
            dock_side_size: 100,
            dock_other_same: true,
            dock_other_size: 100,
            dock_autohide: false,
            dock_autohide_windows: false,
            dock_autohide_search: false,
            dock_autohide_delay: 9,
            dock_autohide_slide: true,
            dock_start_main_only: false,
            dock_start_logo_round: false,
            dock_calendar_url: String::new(),
            dock_reveal_delay: 0,
            dock_opaque: false,
            dock_opacity: None,
            dock_adaptive_tone: false,
            dock_icon_shadow: false,
            dock_performance: false,
            dock_show_desktop: false,
            dock_external_widgets: false,
            dock_hypertask: false,
            hypertask_key: false,
            hypersnip_snip: true,
            dock_clock_seconds: false,
            dock_clock_hide_date: false,
            dock_battery_level: false,
            dock_battery_block: false,
            dock_labels: false,
            dock_text_color: String::new(),
            dock_pins_left: false,
            dock_apps_left: false,
            dock_left_centre: false,
            dock_left_centre_space: rf_win::dock::layout::LEFT_CENTRE_SPACE as u8,
            dock_hide_places: false,
            dock_hide_recycle_bin: false,
            dock_hide_downloads: false,
            dock_show_task_manager: false,
            dock_running_divider: false,
            dock_recent_apps: false,
            dock_switcher_hover_selects: false,
            dock_switcher_leave_grave: false,
            dock_leave_win_shift_s: false,
            dock_leave_win_v: false,
            dock_leave_digits: false,
            dock_switcher_glass: true,
            dock_app_badges: false,
            dock_attention_bounce: false,
            dock_ignore_attention: false,
            dock_lively: false,
            dock_animation_speed: 100,
            dock_lock_icons: false,
            dock_corner_radius: 24,
            dock_edge_gap: 4,
            dock_preview_size: 100,
            dock_preview_near: false,
            dock_ignored_apps: String::new(),
            dock_fullscreen_ignored_apps: String::new(),
            dock_search: DockSearch::Field,
            dock_search_hypersearch: false,
            dock_win_search: false,
            shell_clip_panel: false,
            dock_tray_compact: false,
            dock_tray_two_rows: false,
            dock_tray_all_icons: false,
            dock_scroll_volume: true,
            dock_scroll_volume_overall: false,
            dock_scroll_volume_step: 0,
            dock_magnify: DockMagnify::Full,
            dock_hover_previews: true,
            dock_hyperisland: false,
            dock_hyperisland_lock_keys: false,
            dock_hyperisland_hide_music_fullscreen: false,
            dock_preview_middle_close: false,
            dock_middle_click_close: false,
            dock_app_menu: true,
            dock_app_menu_hidden: Vec::new(),
            dock_gap_menu: false,
            dock_thin_when_maximized: true,
            dock_keep_thin_on_hover: false,
            dock_thin_when_idle: false,
            dock_middle_low: false,
            dock_compact_when_thin: false,
            dock_window_titles: false,
            dock_window_title_size: DOCK_WINDOW_TITLE_SIZE,
            dock_start_recommended: true,
            dock_power_skip_confirmation: false,
            dock_start_app_overview: false,
            // on: the Start panel grows out of the island; the switch on the Dock page turns it off
            dock_start_grow: true,
            dock_start_size: 100,
            dock_size: Default::default(),
            dock_all_monitors: true,
            dock_apps_where: DockAppsWhere::All,
            dock_pins_main_only: false,
            dock_places_main_only: false,
            dock_all_desktops: false,
            // (the parts' own values: true, so the one switch `dock_enabled` brings them all; see `dock/parts.rs`)
            shell_desktop_cover: true,
            shell_win_key: true,
            shell_own_switcher: true,
            shell_tray_host: true,
            shell_hide_taskbar: true,
            shell_taskbar_fully_hidden: false,
            shell_volume_keys: true,
            // on by default since 1.3.2 (the user, 2026-12-19: windows should keep their minimize motion; a genie into the Dock comes as a choice)
            dock_minimize_flight: true,
            snip_autosave: false,
            snip_sound: true,
            dock_one_switch: false,
            parts_unnamed_in_old_file: Vec::new(),
            desktop_icon_this_pc: Default::default(),
            desktop_icon_user_files: Default::default(),
            desktop_icon_network: Default::default(),
            desktop_icon_recycle_bin: Default::default(),
            desktop_icon_control_panel: Default::default(),
            desktop_show_icons: Default::default(),
            desktop_corner_radius: 0,
            desktop_live_wallpaper: false,
            desktop_hide_arrows: false,
            live_wallpaper_offered: false,
            live_wallpaper_notice_due: false,
            desktop_copy_windows: false,
            ferry_enabled: false,
            ferry_visibility: FerryVisibility::Trusted,
            ferry_name: String::new(),
            ferry_inbox: String::new(),
            hd_downloads: String::new(),
            ferry_auto_accept_trusted: true,
            settings_recent: Vec::new(),
            settings_page: String::new(),
        }
    }
}

impl Global for Settings {}

/// The HyperGlass defaults in the order frost, tint, refraction, saturation, surface. The first four are the engine's own defaults
/// (`LookParams::DEFAULT`, a test keeps them equal); the surface default is the wash the app shipped with over glass.
pub const HG_DEFAULT: [u8; 5] = [52, 50, 67, 62, 50];

pub static THEME: AtomicU8 = AtomicU8::new(0);
pub static WINDOWS_FILE_EXPLORER_THEME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `hide_shortcut_arrows`, read where an icon is drawn (folders and the desktop) without a `Settings` global at hand.
pub static SHORTCUT_ARROWS_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Shortcuts are drawn without their arrow badge (`Settings::hide_shortcut_arrows`).
pub fn shortcut_arrows_hidden() -> bool {
    SHORTCUT_ARROWS_HIDDEN.load(Ordering::Relaxed)
}
pub static COMPACT_WINDOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static COMPACT_ITEMS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static ICON_THEME: AtomicU8 = AtomicU8::new(0);
/// The selected freedesktop pack's folder name, read by the icon cache without a `Settings` global.
pub static ICON_PACK: std::sync::OnceLock<parking_lot::RwLock<String>> = std::sync::OnceLock::new();
/// The surface value (0..=100) the palette reads on every call, cheaper than the settings struct.
pub static HG_SURFACE: AtomicU8 = AtomicU8::new(HG_DEFAULT[4]);
pub static SOLID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The chosen material as a number, which the palette reads on every call (the Linux tint of the window, theme.rs).
pub static BACKDROP_KIND: AtomicU8 = AtomicU8::new(0);

/// The chosen material, cheaper than the settings struct.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn backdrop_kind() -> BackdropPref {
    match BACKDROP_KIND.load(Ordering::Relaxed) {
        1 => BackdropPref::MicaAlt,
        2 => BackdropPref::Acrylic,
        3 => BackdropPref::Solid,
        // (HyperGlass needs the graphics card: without it the windows take Acrylic, see `glass_gpu`)
        4 if glass_gpu() => BackdropPref::Glass,
        4 => BackdropPref::Acrylic,
        _ => BackdropPref::Mica,
    }
}
pub static HOME_RECENT_OWN_MENU: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static WINDOWS_PLACEHOLDER_ICONS: AtomicU8 = AtomicU8::new(0);
pub static SOLID_CLEARTYPE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static EXPLORER_METRICS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static COMPACT_MENUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static DOCK_ON_RIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The Dock stands on the screen's right edge: its islands are top, middle and bottom (the texts that name them follow).
pub fn dock_on_right() -> bool {
    DOCK_ON_RIGHT.load(Ordering::Relaxed)
}
pub static COMMAND_BAR_HEIGHT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub static TEXT_PERCENT: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(100);
/// The chosen material is one a Windows without materials can still give the MAIN window (Acrylic, HyperGlass): see
/// [`main_window_only`].
pub static MAIN_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub static ANIM: AtomicU8 = AtomicU8::new(0);
pub static FOLDER_ANIM: AtomicU8 = AtomicU8::new(0);

/// [`Settings::dock_hypertask`], read by the Dock's actions (where there is no `App`).
pub static DOCK_HYPERTASK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn dock_hypertask() -> bool {
    DOCK_HYPERTASK.load(Ordering::Relaxed)
}

/// [`Settings::scrollbar_always`], for the scrollbars' mode (`folder_view::scrollbar_mode`).
pub static SCROLLBAR_ALWAYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether UI animations play (Settings → Appearance → Animations; "System" follows Windows'
/// Animation effects, read each time: it's one cheap call and may change while we run).
pub fn animations() -> bool {
    match ANIM.load(Ordering::Relaxed) {
        x if x == AnimPref::On as u8 => true,
        x if x == AnimPref::Off as u8 => false,
        _ => rf_win::sysparams::client_area_animation(),
    }
}

/// Active folder navigation and tab content transition mode (opt-in; returns [`FolderAnimPref::Off`] whenever [`animations`] is off).
pub fn folder_animations() -> FolderAnimPref {
    if !animations() {
        return FolderAnimPref::Off;
    }
    FolderAnimPref::from_u8(FOLDER_ANIM.load(Ordering::Relaxed))
}

/// "Solid" background material: the palette paints an opaque window background. Also on a Windows without materials, whatever the
/// setting says and in every process (a side process that never loads these settings asks too).
/// Settings › Right-click menu › "rustyfiles' menu on Recent items", read by the list's selection (where there is no `App`).
pub fn home_recent_own_menu() -> bool {
    HOME_RECENT_OWN_MENU.load(Ordering::Relaxed)
}

/// Settings › "Windows' icons while pictures load", read where there is no `App` at hand.
pub fn windows_placeholder_icons() -> PlaceholderIconsPref {
    PlaceholderIconsPref::from_u8(WINDOWS_PLACEHOLDER_ICONS.load(Ordering::Relaxed))
}

/// Whether Windows' placeholder icons are enabled for an item of this kind (`is_dir`: folder vs file/image).
pub fn windows_placeholder_icons_for(is_dir: bool) -> bool {
    windows_placeholder_icons().applies(is_dir)
}

/// Settings › Appearance › "ClearType text" (shown with the Solid material), read where there is no `App` at hand.
pub fn solid_cleartype() -> bool {
    SOLID_CLEARTYPE.load(Ordering::Relaxed)
}

/// Settings › "File Explorer's measures", with the Windows look on, read where there is no `App` at hand.
pub fn explorer_metrics() -> bool {
    EXPLORER_METRICS.load(Ordering::Relaxed)
}

/// The size of the list's text: Explorer's 12 px with its measures, else `text_sm`.
pub fn list_text_px(window: &Window) -> Pixels {
    if explorer_metrics() { px(12.) } else { px(f32::from(window.rem_size()) * 0.875) }
}

/// Settings › "Compact menus", with the Windows look on: read by the menus' measures, where there is no `App` at hand.
pub fn compact_menus() -> bool {
    COMPACT_MENUS.load(Ordering::Relaxed)
}

/// Settings › Appearance › "Text size" as the base size (rem) of a window: the popup menus and lists open windows of their own, which
/// do not get the main window's, so they set it from here and size their rows by [`text_scale`].
pub fn text_rem() -> f32 {
    rem_for(TEXT_PERCENT.load(Ordering::Relaxed))
}


/// The text size as a factor of the usual (0.75 to 1.25), for the measures given in px.
pub fn text_scale() -> f32 {
    text_rem() / 16.0
}

/// Settings › "Command bar height" (0: the look's own), read by the bar's measures.
pub fn command_bar_height() -> u8 {
    COMMAND_BAR_HEIGHT.load(Ordering::Relaxed)
}

pub fn solid_backdrop() -> bool {
    SOLID.load(Ordering::Relaxed) || (!materials_available() && !MAIN_ONLY.load(Ordering::Relaxed))
}

/// The materials a Windows without Windows 11's materials (Windows 10) still gives the MAIN window: Acrylic, as the old blur behind
/// it, and HyperGlass, which rustyfiles draws itself. Menus and popups stay plain there, since the blur-behind of a popup covered its
/// whole frame (issue 24). Mica is not among them: there it left the window see-through. Issue 78: a Windows 10 user found Acrylic
/// right on their PC and asked for it and HyperGlass back.
pub fn main_window_only(b: BackdropPref) -> bool {
    matches!(b, BackdropPref::Acrylic | BackdropPref::Glass)
}

/// Whether Windows gives windows a material (Mica, Mica Alt, Acrylic): from Windows 11 22H2 on (`rf_win::osver`, issue 24). Where it
/// does not, every window is the "Solid" look and every popup paints itself: see `theme::window_material` and `rf_ui::look::Popup`.
/// `RUSTYFILES_NO_BACKDROP=1` answers "no" on any Windows, to look at that state on a developer's PC. Read once.
pub fn materials_available() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var_os("RUSTYFILES_NO_BACKDROP").is_none() && rf_win::osver::system_backdrops())
}

/// Whether rustyfiles's own HyperGlass (D3D11 + DirectComposition) may attach to the dock and glass popups.
/// Unlike Windows's Mica and Acrylic (`materials_available`, Windows 11 22H2+), HyperGlass does not use
/// `DWMWA_SYSTEMBACKDROP_TYPE` and runs on Windows 10 via Desktop Duplication (as the main window already
/// does, issue 78). `RUSTYFILES_NO_BACKDROP=1` still turns it off for testing the plain fallback.
pub fn glass_available() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| glass_available_for(std::env::var_os("RUSTYFILES_NO_BACKDROP").is_some())) && glass_gpu()
}

/// HyperGlass is drawn by the graphics card only (user, 2026-12-23: "HyperGlass is GPU only; on the CPU it falls back to Acrylic").
/// It is not while the interface is drawn by the CPU (Settings › Advanced › Performance › Renderer: CPU), and not once the glass
/// engine found no Direct3D 11 device it can make on this PC (a DirectX 10 card: every window then tried and failed again, thousands
/// of times in a reporter's log, each try a short freeze on a PC that is slow already). The Glass backdrop is then shown as Acrylic,
/// and nothing asks the engine. The second reason is kept for this run only: a new run (a new graphics card) tries again, and so does
/// choosing HyperGlass again in Settings.
static GLASS_CPU_RENDERER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static GLASS_NO_DEVICE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether HyperGlass can be drawn now (see [`GLASS_CPU_RENDERER`]).
pub fn glass_gpu() -> bool {
    !GLASS_CPU_RENDERER.load(Ordering::Relaxed) && !GLASS_NO_DEVICE.load(Ordering::Relaxed)
}

/// The interface is drawn by the CPU (the renderer setting).
pub fn set_glass_cpu_renderer(on: bool) {
    GLASS_CPU_RENDERER.store(on, Ordering::Relaxed);
}

/// The glass engine could not make its Direct3D 11 device (`true`), or HyperGlass was chosen again and may try once more (`false`).
pub fn set_glass_no_device(on: bool) {
    GLASS_NO_DEVICE.store(on, Ordering::Relaxed);
}

/// Why HyperGlass is not drawn now: the CPU renderer (`Some(true)`), no usable device (`Some(false)`), or it can be (`None`).
pub fn glass_gpu_block() -> Option<bool> {
    if GLASS_CPU_RENDERER.load(Ordering::Relaxed) {
        Some(true)
    } else if GLASS_NO_DEVICE.load(Ordering::Relaxed) {
        Some(false)
    } else {
        None
    }
}

/// Pure check behind [`glass_available`].
pub fn glass_available_for(no_backdrop_env: bool) -> bool {
    !no_backdrop_env
}

/// How strongly the app's own washes lie over the glass, 0..=100 (Settings > HyperGlass > Surface wash).
pub fn hg_surface() -> u8 {
    HG_SURFACE.load(Ordering::Relaxed)
}

/// Read by `Palette::for_window` without needing an `App`.
pub fn theme_override() -> ThemePref {
    match THEME.load(Ordering::Relaxed) {
        1 => ThemePref::Light,
        2 => ThemePref::Dark,
        3 => ThemePref::Black,
        _ => ThemePref::System,
    }
}

/// Read by the window palette without needing an `App`.
/// The setting "Compact window", read without an `App` (the bars' heights, see `theme::titlebar_h`).
pub fn compact_window() -> bool {
    COMPACT_WINDOW.load(Ordering::Relaxed)
}

/// The setting "Compact items", read without an `App` (the lists' row heights, see `FolderView::row_h`).
/// Lines of a name under a grid tile (`Settings::tile_name_lines`), read where there is no `App` at hand like `compact_items`.
pub fn tile_name_lines() -> u8 {
    TILE_NAME_LINES.load(std::sync::atomic::Ordering::Relaxed)
}

/// A grid tile has a line with the item's size under its name (`Settings::tile_size_line`).
pub fn tile_size_line() -> bool {
    TILE_SIZE_LINE.load(std::sync::atomic::Ordering::Relaxed)
}

pub static TILE_SIZE_LINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub static TILE_NAME_LINES: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);

pub fn compact_items() -> bool {
    COMPACT_ITEMS.load(Ordering::Relaxed)
}

pub fn windows_file_explorer_theme() -> bool {
    WINDOWS_FILE_EXPLORER_THEME.load(Ordering::Relaxed)
}

/// Effective light/dark appearance without needing an `App`. Kept in an atomic: rows ask for it on every frame,
/// and `ThemePref::System` would otherwise read the registry for every row. Icon packs use it to pick a matching variant.
/// The light / dark the app shows now. One cell for [`effective_dark`] and [`set_effective_dark`]: each had a `static` of its own, so a
/// change of Windows' appearance was written where nothing read it and the icon caches stayed on the start's.
pub static EFFECTIVE_DARK: OnceLock<std::sync::atomic::AtomicBool> = OnceLock::new();

pub fn effective_dark() -> bool {
    EFFECTIVE_DARK.get_or_init(|| std::sync::atomic::AtomicBool::new(compute_effective_dark())).load(Ordering::Relaxed)
}

pub fn compute_effective_dark() -> bool {
    match theme_override() {
        ThemePref::Light => false,
        ThemePref::Dark | ThemePref::Black => true,
        ThemePref::System => rf_win::accent::system_is_dark(),
    }
}

/// The OS appearance changed while the app was open. Only `System` follows it; a fixed choice stays.
/// Whether the system's light / dark is other than the last one a window reported (the first report counts as a change). Every
/// window hears the switch, and a window also hears it when it is made: without this a new window cleared every icon cache, the
/// shared generic icons included, so its first frame drew placeholder icons (the speed test of 2026-12-08).
pub fn system_dark_changed(dark: bool) -> bool {
    static LAST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    LAST.swap(if dark { 2 } else { 1 }, Ordering::Relaxed) != if dark { 2 } else { 1 }
}

pub fn system_appearance_changed(dark: bool) {
    if theme_override() == ThemePref::System {
        set_effective_dark(dark);
    }
}

pub fn set_effective_dark(dark: bool) {
    EFFECTIVE_DARK.get_or_init(|| std::sync::atomic::AtomicBool::new(dark)).store(dark, Ordering::Relaxed);
}

/// Read without a `Settings` global, for the shared icon cache.
pub fn icon_theme() -> IconThemePref {
    match ICON_THEME.load(Ordering::Relaxed) {
        2 => IconThemePref::Freedesktop,
        _ => IconThemePref::Windows,
    }
}

/// The selected freedesktop pack's folder name.
pub fn icon_theme_pack() -> String {
    ICON_PACK.get_or_init(|| parking_lot::RwLock::new(String::new())).read().clone()
}

pub fn path() -> Option<PathBuf> {
    app_dir().map(|d| d.join("settings.toml"))
}

/// What reading the settings file gave.
pub enum FileRead {
    /// There is no file (or no folder to keep one in): the defaults apply.
    Missing,
    /// The file could not be read or understood.
    Bad,
    Read(Box<Settings>),
}

pub const DEFAULT_SIDEBAR_WIDTH: f32 = 232.;
pub const DEFAULT_EXPLORER_SIDEBAR_WIDTH: f32 = 366.;

impl Settings {
    /// What a hovered Dock icon does: `dock_magnify`, but in Performance mode a plate where it would grow. That mode turns the Dock's
    /// animations off, so the icons would jump between sizes, and its Settings text promises a Dock that does not move.
    pub fn dock_hover(&self) -> DockMagnify {
        match self.dock_magnify {
            DockMagnify::Subtle | DockMagnify::Full if self.dock_performance => DockMagnify::Highlight,
            chosen => chosen,
        }
    }

    pub fn quick_search_file_limit(&self) -> usize {
        self.quick_search_file_limit.clamp(1, crate::MAX_FILE_RESULT_LIMIT)
    }

    /// Whether an item of a list gets a picture of what is in it: `show_thumbnails`, less the folders when they are to keep their
    /// plain icon (`hide_folder_thumbnails`).
    pub fn thumbnails_for(&self, is_dir: bool) -> bool {
        self.show_thumbnails && !(is_dir && self.hide_folder_thumbnails)
    }

    /// Whether a sidebar section is folded shut (`sidebar_folded`).
    pub fn sidebar_section_folded(&self, key: &str) -> bool {
        self.sidebar_folded.iter().any(|k| k == key)
    }

    /// Folds a sidebar section shut, or opens a folded one again (a click on its heading).
    pub fn toggle_sidebar_section(&mut self, key: &str) {
        if self.sidebar_section_folded(key) {
            self.sidebar_folded.retain(|k| k != key);
        } else {
            self.sidebar_folded.push(key.to_string());
        }
    }

    /// Keep a user's existing single sidebar width when first enabling the separate Explorer width.
    pub fn sidebar_width_for_explorer_look(&self) -> f32 {
        self.explorer_sidebar_width.unwrap_or_else(|| {
            if self.sidebar_width == DEFAULT_SIDEBAR_WIDTH {
                DEFAULT_EXPLORER_SIDEBAR_WIDTH
            } else {
                self.sidebar_width
            }
        })
    }

    /// Reads the file. With `set_aside_bad` an unreadable or broken file is moved aside (so the next save does not overwrite what
    /// the user may want to repair); a reader that is not the owner of the file leaves it where it is.
    pub fn read_file(set_aside_bad: bool) -> FileRead {
        let Some(p) = path() else { return FileRead::Missing };
        let text = match rf_core::read_config(&p) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return FileRead::Missing,
            Err(e) => {
                // unreadable (not UTF-8, locked): keep it aside rather than overwrite it
                log::warn!("settings: {e}");
                if set_aside_bad {
                    rf_core::backup_corrupt(&p);
                }
                return FileRead::Bad;
            }
        };
        match Self::parse_lenient(text.trim_start_matches('\u{feff}')) {
            Ok(s) => FileRead::Read(Box::new(s)),
            Err(e) => {
                // a typo while hand-editing must not cost the user every setting:
                // keep the file aside, start with defaults
                log::warn!("settings: {e}");
                if set_aside_bad {
                    rf_core::backup_corrupt(&p);
                }
                FileRead::Bad
            }
        }
    }

    /// The settings file read and brought up to date, without the process-wide side effects (rf-app's `SettingsExt::load` adds them).
    pub fn load_raw() -> Self {
        let mut s = match Self::read_file(true) {
            FileRead::Read(s) => *s,
            FileRead::Missing | FileRead::Bad => Settings::default(),
        };
        // what the file held, as a save would write it: the base of every later save's "what did THIS process change" (merge.rs).
        // Taken before the migration, so a migrated value counts as this process's change and is written.
        *BASELINE.lock() = toml::Table::try_from(&s).ok();
        s.migrate();
        s
    }

    /// For a process that only follows the file (the dock): the settings as the file has them now, brought up to date but with no
    /// side effects yet (call [`Settings::apply_side_effects`] on the thread that wants them) and without touching the file. `None`
    /// when the file is there but cannot be read or understood right now (locked, mid-edit): the caller keeps what it has.
    /// Blocks briefly (the read retries a locked file): not for the UI thread.
    pub fn load_readonly() -> Option<Self> {
        Self::load_followed_with(false).map(|(s, _)| s)
    }

    /// Only `dismissed_update`, for the first thing `main` does (`installer::startup`): it needs that one value, and reading it
    /// through [`Settings::load_readonly`] cost a full parse of the file before the second launch even forwarded.
    pub fn dismissed_update_only() -> Option<String> {
        let text = rf_core::read_config(&path()?).ok()?;
        let table: toml::Table = toml::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        table.get("dismissed_update")?.as_str().map(str::to_string)
    }

    /// [`Settings::load_readonly`] and the file as it was read (in the table form a save produces, before the migration): for a process
    /// that REPLACES its settings with the reload and so also has to move its baseline to this table ([`Settings::follow_file`]).
    pub fn load_followed() -> Option<(Self, toml::Table)> {
        Self::load_followed_with(true)
    }

    pub fn load_followed_with(want_file: bool) -> Option<(Self, toml::Table)> {
        let mut s = match Self::read_file(false) {
            FileRead::Read(s) => *s,
            FileRead::Missing => Settings::default(),
            FileRead::Bad => return None,
        };
        // (a caller that drops the table, `load_readonly`, does not pay for building it)
        let file = if want_file { toml::Table::try_from(&s).unwrap_or_default() } else { toml::Table::new() };
        s.migrate();
        Some((s, file))
    }

    /// The process has replaced its settings with a [`Settings::load_followed`]: what the file held then is what it now knows. Without
    /// this its next save would take every value the file got from another writer since start-up for its own change and write it back
    /// over whatever the file has become meanwhile (see `merge::follow`).
    pub fn follow_file(file: toml::Table) {
        crate::merge::follow(&BASELINE, file);
    }

    /// The material the windows really have: the chosen one, or "Solid" on a Windows without materials. The setting itself is left
    /// as it is (the same file may be read on a Windows 11 later).
    pub fn backdrop_in_use(&self) -> BackdropPref {
        // (HyperGlass needs the graphics card: without it the windows take Acrylic, see `glass_gpu`)
        let chosen = if self.backdrop == BackdropPref::Glass && !glass_gpu() { BackdropPref::Acrylic } else { self.backdrop };
        if materials_available() || main_window_only(chosen) { chosen } else { BackdropPref::Solid }
    }

    /// Brings settings written by older versions up to date.
    pub fn migrate(&mut self) {
        // older files: "restore_session = false" means "start with a new tab"
        if !self.restore_session && self.startup == StartupPref::Continue {
            self.startup = StartupPref::NewTab;
            self.restore_session = true;
        }
        // older files: "dock_hide_places = true" hid both the Recycle Bin and Downloads together
        if self.dock_hide_places {
            if !self.dock_hide_recycle_bin && !self.dock_hide_downloads {
                self.dock_hide_recycle_bin = true;
                self.dock_hide_downloads = true;
            }
            self.dock_hide_places = false;
        }
        // older files: "sidebar_bin_in_list = true" moves into the single placement choice (PR 847)
        if self.sidebar_bin_in_list {
            if self.sidebar_recycle_place == SidebarRecyclePlace::Bottom {
                self.sidebar_recycle_place = SidebarRecyclePlace::List;
            }
            self.sidebar_bin_in_list = false;
        }
        // "details" was the default before 0.3.3, so it says nothing about a choice: move it
        // once to "adaptive" (plain folders still open as details). Grid and columns stay.
        if !self.adaptive_offered {
            if self.default_view == DefaultView::Details {
                self.default_view = DefaultView::Adaptive;
            }
            self.adaptive_offered = true;
        }
        // Running in the background became a new install's default in 1.2.0, but a file from before keeps the `false` the old default
        // wrote into it, so nearly nobody who updated got the fast start, and the speed tests people shared showed the slow one. The file
        // cannot tell "never touched" from "turned off"; what can: before 1.2.0 the switch was off unless someone turned it on, so a
        // `false` from an install that began then is almost always the old default. Turned on once, with a notice that turns it off again
        // in one click; kept off where it is a choice: an install that began with 1.2.0 or later, and anyone who answered the tip that
        // offers it. Test copies never stamp a first start, so they are left alone (the speed test's cold copy keeps it off).
        if !self.background_offered {
            if !self.run_in_background && background_off_is_old_default(self.first_start_ms, &self.tips_done) {
                self.run_in_background = true;
                self.background_notice_due = true;
            }
            self.background_offered = true;
        }
        // The minimize flight became the default with the Dock on 2026-12-19 (the user's decision). Before, it was off by default, and a
        // file that says `false` mostly says nothing more than that: on an install from before then it is turned on, once. The cost,
        // which the user accepted: someone who had turned it off on purpose sees it on once and turns it off again.
        if !self.flight_offered {
            if !self.dock_minimize_flight && flight_off_is_old_default(self.first_start_ms) {
                self.dock_minimize_flight = true;
            }
            self.flight_offered = true;
        }
        // The one dock switch (`dock/parts.rs`): a file with the dock on that came from before it and does not name a part cannot be
        // told from "the user chose this" (a save writes only what changed, so the old `false` defaults were often never written), and
        // nobody is given a keyboard hook or a hidden taskbar by an update: the parts it does not name are held off, the Dock page
        // says so, and "Hepsini aç" clears it. The marker makes this happen once; the first save writes it and the held values.
        if !self.dock_one_switch {
            for field in std::mem::take(&mut self.parts_unnamed_in_old_file) {
                if let Some(part) = crate::dock_parts::Part::from_field(&field) {
                    part.set_own_value(self, false);
                }
            }
            self.dock_one_switch = true;
        }
        self.parts_unnamed_in_old_file.clear();
        // The New Year's decorations are off for everyone (2026-12-14): whoever had turned them on, from the strip that offered them or
        // from Settings, finds them off once; turned on again in Settings, they stay on.
        if !self.seasonal_reset_done {
            self.seasonal_decor = false;
            self.seasonal_reset_done = true;
        }
        // The falling snow's density preset became sliders: a file that chose Light or Heavy keeps that amount, a file
        // that left Normal (or never had the switch) gets the new default amount. The preset goes back to Normal so
        // this runs once and a later slider choice of exactly the default amount is not undone on the next load.
        if self.seasonal_snow_density != SnowDensity::Normal {
            if self.seasonal_snow_amount == SnowConfig::default().amount {
                self.seasonal_snow_amount = self.seasonal_snow_density.flakes();
            }
            self.seasonal_snow_density = SnowDensity::Normal;
        }
    }

    /// The falling snow as set, every value cut to its range.
    pub fn snow(&self) -> SnowConfig {
        SnowConfig {
            amount: self.seasonal_snow_amount,
            size: self.seasonal_snow_size,
            speed: self.seasonal_snow_speed,
            sway: self.seasonal_snow_sway,
        }
        .clamped()
    }

    /// Field by field: a value this version doesn't understand (a newer build's theme, a
    /// mistyped enum) falls back to its default instead of resetting every setting. Only a
    /// TOML syntax error fails.
    pub fn parse_lenient(text: &str) -> Result<Settings, toml::de::Error> {
        let table: toml::Table = toml::from_str(text)?;
        // (before the loop takes the table apart) a file from before the one switch that has the dock on: which parts does it not name?
        let unnamed: Vec<String> = if matches!(table.get("dock_enabled"), Some(toml::Value::Boolean(true))) && !table.contains_key("dock_one_switch") {
            crate::dock_parts::Part::ALL.iter().map(|p| p.field()).filter(|f| !table.contains_key(*f)).map(str::to_string).collect()
        } else {
            Vec::new()
        };
        let mut base = toml::Table::try_from(Settings::default()).unwrap_or_default();
        // A file that is valid as a whole (nearly every file) needs ONE deserialization. The key-by-key loop below costs a full
        // deserialization and two table clones per key (about 170 keys in a real file, twice before the first paint), and is only
        // needed to find which key is the bad one.
        {
            let mut whole = base.clone();
            for (k, v) in &table {
                whole.insert(k.clone(), v.clone());
            }
            if let Ok(mut s) = Settings::deserialize(toml::Value::Table(whole)) {
                s.parts_unnamed_in_old_file = unnamed;
                return Ok(s);
            }
        }
        for (k, v) in table {
            let mut trial = base.clone();
            trial.insert(k.clone(), v);
            if Settings::deserialize(toml::Value::Table(trial.clone())).is_ok() {
                base = trial;
            } else {
                log::warn!("settings: ignoring invalid value for '{k}'");
                // A part's own value that cannot be read holds the part OFF, not on: the default of these is true, and a typo must not
                // install a keyboard hook or hide the taskbar. The Dock page lists it among the parts the file holds off.
                if crate::dock_parts::Part::from_field(&k).is_some() {
                    base.insert(k, toml::Value::Boolean(false));
                }
            }
        }
        let mut s = Settings::deserialize(toml::Value::Table(base)).unwrap_or_default();
        s.parts_unnamed_in_old_file = unnamed;
        Ok(s)
    }

    /// What `load` makes of a file's text (parsed, then brought up to date): for the tests of what an old file becomes (rf-app's too).
    #[doc(hidden)]
    pub fn parse_migrated(text: &str) -> Result<Settings, toml::de::Error> {
        let mut s = Self::parse_lenient(text)?;
        s.migrate();
        Ok(s)
    }

    /// The four values the engine takes, cut to 0..=100.
    pub fn hyperglass_look(&self) -> rf_win::glass::LookParams {
        rf_win::glass::LookParams {
            frost: f32::from(self.hg_frost.min(100)),
            tint: f32::from(self.hg_tint.min(100)),
            refraction: f32::from(self.hg_refraction.min(100)),
            saturation: f32::from(self.hg_saturation.min(100)),
        }
    }

    /// Back to the shipped look (the "Reset to defaults" button).
    pub fn reset_hyperglass(&mut self) {
        [self.hg_frost, self.hg_tint, self.hg_refraction, self.hg_saturation, self.hg_surface] = HG_DEFAULT;
    }

    /// Which items use Windows' icons in the preview pane: the independent override when set, otherwise [`Self::windows_placeholder_icons`].
    pub fn effective_windows_preview_icons(&self) -> PlaceholderIconsPref {
        self.windows_preview_icons.unwrap_or(self.windows_placeholder_icons)
    }

    /// Toggles `dock_backdrop_always`; turning it on while `dock_maximized_backdrop` is `Off` automatically selects `MergeBar`
    /// in the same write so the full-width bar activates immediately (issue 984).
    pub fn set_dock_backdrop_always(&mut self, on: bool) {
        self.dock_backdrop_always = on;
        if on && !self.dock_maximized_backdrop.is_on() {
            self.dock_maximized_backdrop = DockMaximizedBackdrop::MergeBar;
        }
    }

    /// Sets `dock_maximized_backdrop`, refusing `Off` while `dock_backdrop_always` is on.
    pub fn set_dock_maximized_backdrop(&mut self, mode: DockMaximizedBackdrop) {
        if mode.allowed_when_always(self.dock_backdrop_always) {
            self.dock_maximized_backdrop = mode;
        }
    }

    /// For "Import settings".
    pub fn parse_lenient_pub(text: &str) -> Result<Settings, toml::de::Error> {
        Self::parse_lenient(text)
    }

    /// Chooses the terminal. The profile and the arguments of the one chosen before go with it.
    pub fn choose_terminal(&mut self, program: String) {
        self.terminal_path = program;
        self.terminal_profile.clear();
        self.terminal_arguments.clear();
    }


    /// Writes the settings file: only what THIS process changed since it read the file, on top of what the file holds now (a change
    /// another writer made meanwhile survives, a key this build does not know survives, a process that changed nothing writes nothing).
    /// The rule and its tests are in `merge.rs`.
    pub fn save(&self) {
        // One writer at a time inside this process (saves come from several threads); other processes are kept apart by the file lock.
        static LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
        let _one = LOCK.lock();
        let Some(p) = path() else { return };
        let mine = match toml::Table::try_from(self) {
            Ok(t) => t,
            Err(e) => {
                log::warn!("settings save: {e}");
                return;
            }
        };
        // (the baseline moves to what we hold once the save went through or needed no write; a save that did not happen keeps it, so the
        // next one carries the same changes again)
        crate::merge::save_tracked(&BASELINE, &p, mine, || toml::Table::try_from(Settings::default()).unwrap_or_default());
    }
}

/// When 1.2.0, the first release that runs in the background by default, came out (Unix ms).
pub const BACKGROUND_DEFAULT_SINCE_MS: i64 = 1_796_923_978_000;

/// Whether "run in the background" being off says nothing about a choice (see `migrate`): the install began before it was the default,
/// and the tip offering it was never answered.
pub fn background_off_is_old_default(first_start_ms: i64, tips_done: &[String]) -> bool {
    first_start_ms > 0 && first_start_ms < BACKGROUND_DEFAULT_SINCE_MS && !tips_done.iter().any(|t| t == "background")
}

/// When the minimize flight became the default (Unix ms, 2026-12-19 16:49 UTC).
pub const FLIGHT_DEFAULT_SINCE_MS: i64 = 1_797_698_965_000;

/// Whether the minimize flight being off says nothing about a choice (see `migrate`): the install began before it was the default. Test
/// copies never stamp a first start and are left alone.
pub fn flight_off_is_old_default(first_start_ms: i64) -> bool {
    first_start_ms > 0 && first_start_ms < FLIGHT_DEFAULT_SINCE_MS
}

/// What this process last knew the settings file to hold (see [`Settings::save`]); `None` before the first `load`.
pub static BASELINE: crate::merge::BaselineCell = parking_lot::Mutex::new(None);

/// Where data that can be rebuilt lives (remembered folder sizes): `%LOCALAPPDATA%\rustyfiles`,
/// or `RUSTYFILES_CONFIG_DIR` when set, so test copies keep their data apart.
pub fn local_data_dir() -> Option<std::path::PathBuf> {
    if let Some(d) = std::env::var_os("RUSTYFILES_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(std::path::PathBuf::from(d));
    }
    // the portable copy keeps everything in its own folder (issue 71)
    if let Some(d) = rf_win::portable::data_dir() {
        return Some(d);
    }
    dirs::data_local_dir().map(|d| d.join("rustyfiles"))
}

/// `%APPDATA%\rustyfiles`, or `RUSTYFILES_CONFIG_DIR` when set (portable use, tests).
pub fn app_dir() -> Option<std::path::PathBuf> {
    if let Some(d) = std::env::var_os("RUSTYFILES_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(std::path::PathBuf::from(d));
    }
    // the portable copy: its own `data` folder (`rf_win::portable`, issue 71)
    if let Some(d) = rf_win::portable::data_dir() {
        return Some(d);
    }
    dirs::config_dir().map(|d| d.join("rustyfiles"))
}

#[cfg(test)]
mod thumbnail_tests {
    use super::Settings;

    #[test]
    fn folders_can_keep_their_plain_icon_while_files_show_pictures() {
        let mut s = Settings::default();
        assert!(s.thumbnails_for(true) && s.thumbnails_for(false), "as before the setting: a folder shows what is in it");
        s.hide_folder_thumbnails = true;
        assert!(!s.thumbnails_for(true) && s.thumbnails_for(false));
        // (the switch for all of them still turns off all of them)
        s.show_thumbnails = false;
        assert!(!s.thumbnails_for(true) && !s.thumbnails_for(false));
        s.hide_folder_thumbnails = false;
        assert!(!s.thumbnails_for(true) && !s.thumbnails_for(false));
    }
}

#[cfg(test)]
mod layout_direction_tests {
    // (named, not `super::*`: the GPUI kit's own `test` attribute would stand in for the standard one)
    use super::{Lang, LayoutDirection, Settings};

    /// Issue 4866: the layout follows the language unless the user chose a side, and a settings file from before the choice
    /// keeps today's behaviour.
    #[test]
    fn the_layout_direction_follows_the_language_unless_chosen() {
        assert_eq!(Settings::default().layout_direction, LayoutDirection::Auto);
        let old = Settings::parse_lenient("language = \"fa-IR\"\n").unwrap();
        assert_eq!(old.layout_direction, LayoutDirection::Auto, "a file from before the setting: automatic");
        for (dir, text) in [(LayoutDirection::Auto, "auto"), (LayoutDirection::Ltr, "ltr"), (LayoutDirection::Rtl, "rtl")] {
            let s = Settings { layout_direction: dir, ..Default::default() };
            let saved = toml::to_string_pretty(&s).unwrap();
            assert!(saved.contains(&format!("layout_direction = \"{text}\"")), "{dir:?} is written as {text}");
            assert_eq!(Settings::parse_lenient(&saved).unwrap().layout_direction, dir, "{dir:?} survives a save");
        }
        assert_eq!(Settings::parse_lenient("layout_direction = \"sideways\"\n").unwrap().layout_direction, LayoutDirection::Auto, "a wrong value: automatic");

        let rtl_langs = ["ar", "he-IL", "fa-IR"].map(Lang::from_code);
        let ltr_langs = [Lang::Tr, Lang::En, Lang::from_code("de-DE"), Lang::from_code("ja-JP")];
        for l in rtl_langs {
            assert!(l.is_rtl(), "{l:?}");
            assert!(LayoutDirection::Auto.is_rtl(l), "automatic follows {l:?}");
            assert!(!LayoutDirection::Ltr.is_rtl(l), "left to right wins over {l:?}");
            assert!(LayoutDirection::Rtl.is_rtl(l));
        }
        for l in ltr_langs {
            assert!(!LayoutDirection::Auto.is_rtl(l), "automatic follows {l:?}");
            assert!(!LayoutDirection::Ltr.is_rtl(l));
            assert!(LayoutDirection::Rtl.is_rtl(l), "right to left wins over {l:?}");
        }
        // "use the system setting" is the language Windows is in
        assert_eq!(LayoutDirection::Auto.is_rtl(Lang::System), Lang::System.resolve().is_rtl());
        assert!(!LayoutDirection::Ltr.is_rtl(Lang::System));
        assert!(LayoutDirection::Rtl.is_rtl(Lang::System));
    }
}

#[cfg(test)]
mod inactive_tab_style_tests {
    use super::{InactiveTabStyle, Settings};

    #[test]
    fn inactive_tab_style_defaults_off_and_round_trips() {
        assert_eq!(Settings::default().inactive_tab_style, InactiveTabStyle::Off);
        assert_eq!(Settings::parse_lenient("").unwrap().inactive_tab_style, InactiveTabStyle::Off);
        for (style, text) in [
            (InactiveTabStyle::Off, "off"),
            (InactiveTabStyle::Dividers, "dividers"),
            (InactiveTabStyle::ThickDividers, "thickdividers"),
            (InactiveTabStyle::Outlines, "outlines"),
            (InactiveTabStyle::Pills, "pills"),
        ] {
            let s = Settings { inactive_tab_style: style, ..Default::default() };
            let saved = toml::to_string_pretty(&s).unwrap();
            assert!(saved.contains(&format!("inactive_tab_style = \"{text}\"")), "{style:?} is written as {text}");
            assert_eq!(Settings::parse_lenient(&saved).unwrap().inactive_tab_style, style, "{style:?} survives a save");
        }
        assert_eq!(
            Settings::parse_lenient("inactive_tab_style = \"unknown\"\n").unwrap().inactive_tab_style,
            InactiveTabStyle::Off,
            "an unknown value falls back to off"
        );
    }
}

#[cfg(test)]
mod preview_pdf_tests {
    use super::Settings;

    #[test]
    fn the_preview_pane_draws_pdf_files_itself_where_there_is_no_preview_handler() {
        // Linux has no preview handler of an installed PDF program to hand the file to: without this a PDF would never be shown there
        assert_eq!(Settings::default().preview_pdf_own, cfg!(target_os = "linux"));
        // a settings file with no word of it (every file written before the setting) gets that default, and one that says off stays off
        let unsaid: Settings = toml::from_str("").unwrap();
        assert_eq!(unsaid.preview_pdf_own, cfg!(target_os = "linux"));
        let off: Settings = toml::from_str("preview_pdf_own = false").unwrap();
        assert!(!off.preview_pdf_own);
    }
}

#[cfg(test)]
mod dialog_auto_jump_tests {
    use super::Settings;

    #[test]
    fn dialog_auto_jump_defaults_off_and_round_trips() {
        assert!(!Settings::default().dialog_auto_jump);
        assert!(!Settings::parse_lenient("").unwrap().dialog_auto_jump);
        let s = Settings { dialog_auto_jump: true, ..Default::default() };
        let saved = toml::to_string_pretty(&s).unwrap();
        assert!(Settings::parse_lenient(&saved).unwrap().dialog_auto_jump);
    }
}
