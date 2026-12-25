//! Settings → Dock: the dock's settings on a page of their own.
//!
//! THE ONE SWITCH. `dock_enabled` starts the dock with everything it needs: Start, search and the control centre, our desktop, the
//! programs' tray icons, Windows' taskbar hidden while it runs, the Windows key and Alt+Tab (`dock/parts.rs` is the rule). Since M28
//! (design 6.1) each part has its own switch on the page of what it replaces, on by default, and "What the Dock takes over" under the
//! one switch mirrors all six. A part that could not start is told under the switch (`dock/parts_status.rs`).
//!
//! The page is built from ONE list, [`entries`]:
//! every `dock_*` setting that has a control, with the section it sits in, what it needs, and the texts. The page
//! draws that list and nothing else, and the Settings search reads the same cards (every card builder notes its title and
//! description for the index), so the page and the index cannot drift apart. The list itself is plain data and is tested without a
//! window: no setting left out, none twice, every switch wired to its own field, the dependency on the dock.

use rf_ui::{Icon, IconName as L, tokens::icon};
use gpui::*;
use rf_ui::{FluentBuilder as _, h_flex, v_flex};

use crate::dock::{parts, parts_status};
use crate::dock::size_pref::DockSizePref;
use crate::settings::{self, DockAppsWhere, DockMagnify, DockMaximizedBackdrop, Settings};
use crate::settings_spec::{Changes, Needs, RowMenu, RowState, card_for, dimmed, inert_switch, inert_value, note_line, reason_line};
use crate::settings_view::{SliderSpec, button, card_body, dropdown, dropdown_with_disabled, hg_focus, section, shell, slider_dragged, slider_for, sw};
use crate::t;
use crate::theme::Palette;

/// The groups of the table, each the rows of one Settings page (design 1.3, M16: the pages are named by what is on them, not by
/// which island it is, so they no longer flip to "top" and "bottom" with the Dock on the right, discussion 1594, and people stop
/// looking for Start on "Dock", #11, I2647). In the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    /// Turning the Dock on, its size and place, several monitors, hiding, Windows' taskbar.
    Dock,
    /// The Dock's style (islands or one bar), the icons' size and growth, shape, text and motion.
    Look,
    /// The Dock's glass rows, drawn on Look and feel › Glass and transparency (design 1.2.2, M15): the one home for "glass". They stay
    /// entries of this table, so the Dock's tests still see every `dock_*` field once, whatever page hosts it.
    Glass,
    /// Start, the search box, the Windows key, the weather (was "Dock: left island").
    Start,
    /// Running and pinned apps, previews, HyperIsland (was "Dock: middle island").
    Apps,
    /// rustyfiles' window switcher (design 1.3.6: about twenty people looked through every page for it, FAQ #7).
    AltTab,
    /// The HyperTask add-on's row of this table, drawn on its add-on page (`rows_of`), not on the Dock's.
    HyperTask,
    /// The two keys left to another program as the Windows shell (issue 4296), drawn on Keyboard and mouse › Shortcuts everywhere
    /// (`rows_of`), not on the Dock's pages.
    Keys,
    /// Tray icons, clock, calendar, control centre, notifications (was "Dock: right island"). Last: the right island's own buttons'
    /// card ends it, and the page.
    Tray,
}

impl Section {
    /// The Settings sub-page a section's settings are on (`settings_nav`).
    pub(crate) fn sub(self) -> crate::settings_nav::Sub {
        use crate::settings_nav::Sub;
        match self {
            Section::Dock => Sub::DockGeneral,
            Section::Look => Sub::DockLook,
            Section::Glass => Sub::AppearanceGlass,
            Section::Start => Sub::DockLeft,
            Section::Apps => Sub::DockMiddle,
            Section::AltTab => Sub::DockAltTab,
            Section::HyperTask => Sub::AddonHyperTask,
            Section::Keys => Sub::ShortcutsGlobal,
            Section::Tray => Sub::DockRight,
        }
    }

    pub(crate) const ALL: [Section; 9] = [Section::Dock, Section::Look, Section::Glass, Section::Start, Section::Apps, Section::AltTab, Section::HyperTask, Section::Keys, Section::Tray];

    /// The section's heading: the page's own name, which the page's title says already (`settings_view::section` leaves it out), and
    /// on the Glass page the Dock's group there.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Section::Dock | Section::Glass => t!("Dock"),
            Section::Look => t!("Dock'un görünüşü"),
            Section::Start => t!("Başlat ve arama"),
            Section::Apps => t!("Uygulamalar"),
            Section::AltTab => t!("Alt+Tab"),
            Section::HyperTask => t!("HyperTask"),
            Section::Keys => t!("Windows kabuğuyken"),
            Section::Tray => t!("Tepsi, saat ve denetim merkezi"),
        }
    }
}

/// "rustyfiles as the Windows shell" was turned on: the Dock is the shell from the next sign-in, so its switch goes on too (issue 1085:
/// the shell's host ran with the switch off, its parts off). The shell's own dock holds it on whatever the file says
/// (`dock::parts::hold_on_as_shell`); this keeps the page saying the same.
pub fn switch_on_for_shell(cx: &mut App) {
    crate::settings::update(cx, |s| s.dock_enabled = true);
}

/// The control of an entry, with how it reads and writes its own field (the tests check that it touches that field and no other).
#[derive(Clone, Copy)]
pub(crate) enum Control {
    /// A switch on a boolean setting.
    Switch(fn(&Settings) -> bool, fn(&mut Settings, bool)),
    /// The size slider (`dock::size_slider`, which writes the field itself): the setter is what ties the entry to its field in the tests.
    Size(fn(&Settings) -> DockSizePref, #[cfg_attr(not(test), allow(dead_code))] fn(&mut Settings, DockSizePref)),
    /// Optional opacity override (`None` keeps shipped defaults: 100% opaque in solid mode, default HyperGlass tint in glass mode).
    Opacity(fn(&Settings) -> Option<u8>, #[cfg_attr(not(test), allow(dead_code))] fn(&mut Settings, Option<u8>)),
    Magnify(fn(&Settings) -> DockMagnify, fn(&mut Settings, DockMagnify)),
    /// Backdrop behind the Dock when a window is maximised and space is reserved (a dropdown); the setter ties the entry to its field in the tests while the live control uses [`Settings::set_dock_maximized_backdrop`].
    MaximizedBackdrop(fn(&Settings) -> DockMaximizedBackdrop, #[cfg_attr(not(test), allow(dead_code))] fn(&mut Settings, DockMaximizedBackdrop)),
    /// Which dock shows which running app (a dropdown).
    AppsWhere(fn(&Settings) -> DockAppsWhere, fn(&mut Settings, DockAppsWhere)),
    /// The left island's search (a dropdown).
    Search(fn(&Settings) -> crate::settings::DockSearch, fn(&mut Settings, crate::settings::DockSearch)),
    City(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// The apps the dock leaves out ("chrome.exe, Spotify"): a text asked for in a window of its own, like the city, but with
    /// nothing of the weather in it.
    Apps(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// A published calendar's address: a text asked for in a window of its own, shown on the page only as set or not (it is a
    /// secret: a screenshot of Settings must not give the calendar away).
    Calendar(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// A number from a short list (a dropdown): the islands' corner radius, the previews' size (issue 463).
    Pick(fn(&Settings) -> u8, fn(&mut Settings, u8), fn() -> Vec<(u8, String)>),
    /// A colour, `#RRGGBB`, or empty for the look's own: a few to click and one's own written in a window (as the accent colour).
    Color(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// Custom image path for the dock's Start button (Browse + Reset).
    StartIcon(fn(&Settings) -> &str, fn(&mut Settings, String)),
}

/// One setting of the page.
#[derive(Clone, Copy)]
pub(crate) struct Entry {
    /// The control's element id (kept as it was on the old page).
    pub id: &'static str,
    /// The field of `Settings` it changes (only the tests read it: they compare these with the fields the struct really has).
    #[cfg_attr(not(test), allow(dead_code))]
    pub field: &'static str,
    pub section: Section,
    pub needs: Needs,
    pub icon: L,
    pub title: &'static str,
    /// The description; none for the city, whose line shows the city (see [`city_line`]), and none for the list of apps, whose line
    /// shows the list.
    pub desc: Option<&'static str>,
    pub control: Control,
}

impl Entry {
    /// Whether the control works or is inert with these settings.
    pub(crate) fn state(&self, s: &Settings) -> RowState {
        if self.needs.met(s) { RowState::Live } else { RowState::Inert }
    }
}

/// What the size slider does, under its title.
pub(crate) fn size_desc() -> &'static str {
    t!("Dock'un tamamı kaydırıcıyla seçtiğiniz oranda büyür ya da küçülür: adalar, simgeler, arama alanı, saat, tepsi simgeleri ve aralıklar. %100, Dock'un her zamanki boyutudur. Kaydırırken çalışan Dock sizinle birlikte değişir; ekranda ayrılan şerit ve simgelerin keskinliği bıraktığınızda güncellenir.")
}

/// The intro at the top of the page.
pub(crate) fn intro() -> &'static str {
    t!("Dock, ekranın altındaki üç yüzen adadır: Başlat ve arama, uygulamalar, sistem simgeleri ve saat. Tek anahtarla açılır ve gereken her şeyi birlikte getirir. Varsayılan olarak kapalıdır.")
}

/// Every dock setting that has a control, in the order of the page.
pub(crate) fn entries() -> Vec<Entry> {
    use Section::*;
    #[allow(clippy::too_many_arguments)]
    fn e(
        id: &'static str,
        field: &'static str,
        section: Section,
        needs: Needs,
        icon: L,
        title: &'static str,
        desc: Option<&'static str>,
        control: Control,
    ) -> Entry {
        Entry { id, field, section, needs, icon, title, desc, control }
    }
    let dock = Needs::DockOn;
    vec![
        // ---- DOCK
        e(
            "dock-show",
            "dock_enabled",
            Dock,
            Needs::Nothing,
            L::PanelBottom,
            parts::switch_title(),
            Some(parts::switch_description()),
            Control::Switch(|s| s.dock_enabled, |s, v| s.dock_enabled = v),
        ),
        e(
            "dock-size",
            "dock_size",
            Dock,
            dock,
            L::Maximize2,
            t!("Dock boyutu"),
            Some(size_desc()),
            Control::Size(|s| s.dock_size, |s, v| s.dock_size = v),
        ),
        e(
            "dock-side-tall",
            "dock_side_tall",
            Dock,
            dock,
            L::ChevronsUpDown,
            t!("Yan adalar Dock kadar yüksek olsun"),
            Some(t!("Sol ve sağ ada orta adayla aynı yükseklikte çizilir. Kapalıyken daha alçaktırlar. Dock bir pencere büyütüldüğü için inceldiğinde üçü de ince olur.")),
            Control::Switch(|s| s.dock_side_tall, |s, v| s.dock_side_tall = v),
        ),
        e(
            "dock-position",
            "dock_position",
            Dock,
            dock,
            L::PanelRight,
            t!("Dock'un yeri"),
            Some(t!("Sağda Dock ekranın sağ kenarı boyunca dik durur.")),
            // (a place, not a yes or no: it was the switch "Dock on the right edge", off for the bottom; design 2.3)
            Control::Pick(|s| (s.dock_position == crate::settings::DockPosition::Right) as u8, |s, v| s.dock_position = if v == 1 { crate::settings::DockPosition::Right } else { crate::settings::DockPosition::Bottom }, position_choices),
        ),
        e(
            "dock-edge-gap",
            "dock_edge_gap",
            Dock,
            dock,
            L::MoveVertical,
            t!("Ekran kenarına uzaklık"),
            Some(t!("Dock'un durduğu kenardan ne kadar açıkta durduğu. 0'da kenara bitişiktir; böylece kenara dek savrulan işaretçi Dock'un üstüne düşer. Büyütülmüş pencereler için ayrılan yer de buna uyar.")),
            Control::Pick(|s| s.dock_edge_gap, |s, v| s.dock_edge_gap = v, edge_gap_choices),
        ),
        e(
            "dock-all-monitors",
            "dock_all_monitors",
            Dock,
            dock,
            L::Monitor,
            t!("Dock'u her ekranda göster"),
            Some(t!("Birden çok ekranınız varsa her ekranın altında bir dock bulunur: Başlat logosu ve arama, uygulamalar, saat ve zil. Hava durumu, tepsi simgeleri, ağ ve ses düğmeleri yalnızca ana ekrandaki dock'ta kalır. Ekran dar kalırsa önce arama alanı düğmeye dönüşür, sonra zil gider. Kapalıyken ya da tek ekranda dock yalnızca ana ekrandadır.")),
            Control::Switch(|s| s.dock_all_monitors, |s, v| s.dock_all_monitors = v),
        ),
        e(
            "dock-apps-where",
            "dock_apps_where",
            Dock,
            dock,
            L::AppWindow,
            t!("Uygulamalar hangi ekranda görünsün"),
            Some(t!("Her ekranda hepsi: her dock sabitlenmiş uygulamaları ve çalışan tüm uygulamaları gösterir. Pencerenin olduğu ekranda: sabitlenmiş uygulamalar her dock'ta durur; sabitlenmemiş çalışan bir uygulama yalnızca penceresinin olduğu ekranın dock'unda görünür, sabitlenmiş bir uygulamanın çalışıyor işareti de yalnızca orada olur. Bir pencere başka ekrana taşınınca uygulaması, görev listesinin bir sonraki değişiminde onunla gider. Yalnızca birden çok ekranda ve \"Dock'u her ekranda göster\" açıkken bir şey değiştirir.")),
            Control::AppsWhere(|s| s.dock_apps_where, |s, v| s.dock_apps_where = v),
        ),
        e(
            "dock-pins-main-only",
            "dock_pins_main_only",
            Dock,
            dock,
            L::Pin,
            t!("Sabit uygulamalar yalnızca ana ekranda"),
            Some(t!("Her ekranda bir Dock varken sabitlenmiş ama o ekranda çalışmayan uygulamalar yalnızca ana ekranın Dock'unda durur; diğer ekranlardaki Dock'lar yalnızca çalışan uygulamaları gösterir.")),
            Control::Switch(|s| s.dock_pins_main_only, |s, v| s.dock_pins_main_only = v),
        ),
        e(
            "dock-places-main-only",
            "dock_places_main_only",
            Dock,
            dock,
            L::Trash,
            t!("Geri Dönüşüm Kutusu ve İndirilenler yalnızca ana ekranda"),
            Some(t!("Her ekranda bir Dock varken Geri Dönüşüm Kutusu ve İndirilenler yalnızca ana ekranın Dock'unda gösterilir.")),
            Control::Switch(|s| s.dock_places_main_only, |s, v| s.dock_places_main_only = v),
        ),
        e(
            "dock-start-main-only",
            "dock_start_main_only",
            Dock,
            dock,
            L::Monitor,
            t!("Başlat yalnızca ana ekranda"),
            Some(t!("Her ekranda bir Dock varken Başlat düğmesi yalnızca ana ekranın Dock'unda durur ve Başlat her zaman orada açılır.")),
            Control::Switch(|s| s.dock_start_main_only, |s, v| s.dock_start_main_only = v),
        ),
        e(
            "dock-autohide",
            "dock_autohide",
            Dock,
            dock,
            L::ArrowDownToLine,
            t!("Dock'u otomatik gizle"),
            Some(t!("Dock ekranın altında saklanır, imleç alt kenara gelince çıkar ve imleç ayrılınca yeniden saklanır. Açıkken pencereler için yer ayırmaz.")),
            Control::Switch(|s| s.dock_autohide, |s, v| s.dock_autohide = v),
        ),
        e(
            "dock-autohide-windows",
            "dock_autohide_windows",
            Dock,
            Needs::AutoHide,
            L::AppWindow,
            t!("Yalnızca bir pencere Dock'un üstüne gelince gizle"),
            Some(t!("Otomatik gizleme açıkken Dock yalnızca bir pencere onun durduğu yere uzanınca saklanır; pencere küçültülünce, kapanınca ya da çekilince kendiliğinden geri gelir.")),
            Control::Switch(|s| s.dock_autohide_windows, |s, v| s.dock_autohide_windows = v),
        ),
        e(
            "dock-autohide-delay",
            "dock_autohide_delay",
            Dock,
            Needs::AutoHide,
            L::Timer,
            t!("Gizlenmeden önce bekleme"),
            Some(t!("Otomatik gizleme açıkken imleç Dock'tan ayrıldıktan sonra ne kadar beklenip saklanacağı.")),
            Control::Pick(|s| s.dock_autohide_delay, |s, v| s.dock_autohide_delay = v, autohide_delay_choices),
        ),
        e(
            "dock-autohide-slide",
            "dock_autohide_slide",
            Dock,
            Needs::AutoHide,
            L::MoveVertical,
            t!("Kayarak gizlen"),
            Some(t!("Otomatik gizleme açıkken Dock bir anda kaybolmak yerine ekranın kenarından aşağı kayar ve yukarı kayarak geri gelir.")),
            Control::Switch(|s| s.dock_autohide_slide, |s, v| s.dock_autohide_slide = v),
        ),
        e(
            "dock-reveal-delay",
            "dock_reveal_delay",
            Dock,
            Needs::AutoHide,
            L::Clock,
            t!("Dock çıkmadan önce kenarda bekle"),
            Some(t!("Otomatik gizleme açıkken Dock, imleç ekranın kenarında bu kadar kalınca çıkar. Böylece penceresinin alt kenarında düğmeleri olan uygulamalar, imleç oradan her geçtiğinde Dock açılmadan kullanılabilir.")),
            Control::Pick(|s| s.dock_reveal_delay, |s, v| s.dock_reveal_delay = v, reveal_delay_choices),
        ),
        e(
            "dock-autohide-search",
            "dock_autohide_search",
            Dock,
            Needs::AutoHide,
            L::Search,
            t!("HyperSearch açıkken Dock'u göster"),
            Some(t!("Otomatik gizleme açıkken HyperSearch açılınca Dock da aynı ekranda çıkar, arama kapanınca yeniden saklanır.")),
            Control::Switch(|s| s.dock_autohide_search, |s, v| s.dock_autohide_search = v),
        ),
        e(
            "dock-reserve",
            "dock_reserve",
            Dock,
            dock,
            L::AppWindow,
            t!("Dock için ekranda yer ayır"),
            Some(t!("Büyütülmüş pencereler Dock'un üstünde durur. Tek çubuk tarzları için gerekir, otomatik gizleme açıkken de.")),
            Control::Switch(|s| s.dock_reserve, |s, v| s.dock_reserve = v),
        ),
        e(
            "dock-fullscreen-ignored-apps",
            "dock_fullscreen_ignored_apps",
            Dock,
            dock,
            L::Maximize,
            // (the line under the title shows the list, the example is in the title)
            t!("Dock'u tam ekran bir oyundaki gibi hiç gizletmeyen uygulamalar (örneğin FL64.exe, Lightshot.exe)"),
            None,
            Control::Apps(|s| s.dock_fullscreen_ignored_apps.as_str(), |s, v| s.dock_fullscreen_ignored_apps = v),
        ),
        // (one of the parts the one switch brings, a switch of its own since M28: design 6.1, the owner's decision. On by default as it
        // always was; off, Windows' taskbar stays beside the Dock)
        e(
            "dock-hide-taskbar",
            "shell_hide_taskbar",
            Dock,
            dock,
            L::PanelBottom,
            t!("Dock çalışırken Windows görev çubuğunu gizle"),
            Some(t!("Windows'un görev çubuğu Dock çalışırken gizlenir ve Dock durunca geri gelir. Kapalıyken iki çubuk birden görünür.")),
            Control::Switch(|s| s.shell_hide_taskbar, |s, v| s.shell_hide_taskbar = v),
        ),
        e(
            "dock-taskbar-fully-hidden",
            "shell_taskbar_fully_hidden",
            Dock,
            Needs::Taskbar,
            L::PanelBottom,
            t!("Windows görev çubuğu hiç kayarak çıkmasın"),
            Some(t!("Windows'un otomatik gizlenen görev çubuğu yolda durmaz, ekranın alt kenarında Dock'un üstüne kayarak çıkmaz.")),
            Control::Switch(|s| s.shell_taskbar_fully_hidden, |s, v| s.shell_taskbar_fully_hidden = v),
        ),
        e(
            "dock-minimize-flight",
            "dock_minimize_flight",
            Dock,
            Needs::Taskbar,
            L::Minimize2,
            t!("Küçültülen pencereler Dock'a doğru uçsun"),
            Some(t!("Açıkken Windows küçültme ve geri getirme hareketini yine yapar: pencere, gizli görev çubuğundaki düğmesinin yerine doğru uçar. Kapalıyken bu hareket yapılmaz, çünkü varacağı yer ekranda görünmez.")),
            Control::Switch(|s| s.dock_minimize_flight, |s, v| s.dock_minimize_flight = v),
        ),
        e(
            "dock-gap-menu",
            "dock_gap_menu",
            Dock,
            dock,
            L::MousePointer,
            t!("Adalar arasındaki boşlukta Dock menüsü"),
            Some(t!("Dock'un adaları arasındaki boşluğa ya da Dock ile ekranın kenarı arasındaki ince şeride sağ tıklayınca masaüstünün menüsü yerine Dock'un kendi menüsü açılır. Açıkken buralardaki sol tık ve tekerlek arkadaki pencereye ya da masaüstüne ulaşmaz; sürüklenen dosyalar yine arkadakine bırakılır.")),
            Control::Switch(|s| s.dock_gap_menu, |s, v| s.dock_gap_menu = v),
        ),
        // ---- DOCK'UN GÖRÜNÜŞÜ
        // The Dock's style (the owner, 2026-12-12: "always one bar" is a look of its own, not a detail of the backdrop): separate islands, or
        // one bar across the whole edge. The file keeps the value it always had (`dock_backdrop_always`), so nothing is migrated.
        e(
            "dock-backdrop-always",
            "dock_backdrop_always",
            Look,
            dock,
            L::PanelBottom,
            t!("Dock tarzı"),
            Some(t!("Üç ada ya da ekran boyunca tek bir çubuk; çubuğun görünüşü aşağıda seçilir. Tek çubuk tarzı “Dock için ekranda yer ayır”ı da açar; otomatik gizleme açık kalabilir.")),
            Control::Pick(style_of, set_style, style_choices),
        ),
        e(
            "dock-maximized-backdrop",
            "dock_maximized_backdrop",
            Look,
            dock,
            L::Layers,
            t!("Tek çubuğun görünüşü"),
            Some(t!("Tek çubuk tarzlarında, bir pencere büyütülmüşken Dock'un adalarının arkasındaki tam genişlikte çubuğun görünüşü.")),
            Control::MaximizedBackdrop(|s| s.dock_maximized_backdrop, |s, v| s.dock_maximized_backdrop = v),
        ),
        e(
            "dock-bar-app-theme",
            "dock_bar_app_theme",
            Look,
            dock,
            L::Palette,
            t!("Tek çubuk uygulamanın temasını izlesin"),
            Some(t!("Tek çubuk tarzında çubuk, adaları ve Dock'un panelleri RustyFiles'ın temasının renklerini alır: Açık, Koyu, OLED siyah, tema klasörü, vurgu rengi ve malzeme.")),
            Control::Switch(|s| s.dock_bar_app_theme, |s, v| s.dock_bar_app_theme = v),
        ),
        e(
            "dock-window-titles",
            "dock_window_titles",
            Look,
            dock,
            L::Type,
            t!("Tek çubukta pencere başlıklarını göster"),
            Some(t!("Tek çubuk tarzında, Dock alttayken çalışan her uygulama simgesiyle ve penceresinin başlığıyla bir düğme olur; çubuk ince kalır ve simgeler büyümez.")),
            Control::Switch(|s| s.dock_window_titles, |s, v| s.dock_window_titles = v),
        ),
        e(
            "dock-window-title-size",
            "dock_window_title_size",
            Look,
            dock,
            L::CaseSensitive,
            t!("Pencere başlıklarının yazı boyutu"),
            Some(t!("Tek çubuktaki pencere başlıklarının yazı boyutu. Düğme aynı genişlikte kalır; büyük yazıda başlığın daha azı görünür.")),
            Control::Pick(|s| s.dock_window_title_size, |s, v| s.dock_window_title_size = v, window_title_size_choices),
        ),
        e(
            "dock-backdrop-hide-maximized",
            "dock_backdrop_hide_maximized",
            Look,
            dock,
            L::Layers,
            t!("Pencere büyükken çubuk düz olsun"),
            Some(t!("Masaüstünde yalnızca adalar görünür (saydam); büyütülmüş bir pencere varken tam genişlikte çubuk ve adalar opak olur. Bir arka plan stili seçili ve \"Pencereler dock'un altına girmesin\" açık olmalı.")),
            Control::Switch(|s| s.dock_backdrop_hide_maximized, |s, v| s.dock_backdrop_hide_maximized = v),
        ),
        e(
            "dock-corner-radius",
            "dock_corner_radius",
            Look,
            dock,
            L::Square,
            t!("Köşe yuvarlaklığı"),
            Some(t!("Dock'un adalarının köşeleri.")),
            Control::Pick(|s| s.dock_corner_radius, |s, v| s.dock_corner_radius = v, radius_choices),
        ),
        e(
            "dock-labels",
            "dock_labels",
            Look,
            dock,
            L::CaseSensitive,
            t!("İkonların altında adlar"),
            Some(t!("Ortadaki adada her uygulamanın adı ikonunun altında yazar.")),
            Control::Switch(|s| s.dock_labels, |s, v| s.dock_labels = v),
        ),
        e(
            "dock-text-color",
            "dock_text_color",
            Look,
            dock,
            L::Palette,
            t!("Yazı rengi"),
            Some(t!("Pencere başlıkları, saat ve adlar bu renkte, tam opak yazılır. Varsayılan: Dock'un kendi rengi.")),
            Control::Color(|s| s.dock_text_color.as_str(), |s, v| s.dock_text_color = v),
        ),
        e(
            "dock-magnify",
            "dock_magnify",
            Look,
            dock,
            L::ZoomIn,
            t!("Simge büyütme"),
            Some(t!("Simgeler işaretçinin altında Mac'in Dock'undaki gibi büyür: Hafif 1,25 katına, Tam 1,55 katına kadar.")),
            Control::Magnify(|s| s.dock_magnify, |s, v| s.dock_magnify = v),
        ),
        e(
            "dock-lively",
            "dock_lively",
            Look,
            dock,
            L::Sparkles,
            t!("Yaylı animasyonlar"),
            Some(t!("Simgeler büyürken ve sürüklenip bırakılınca yerine kayarken hedefini biraz geçip geri gelir, yay gibi.")),
            Control::Switch(|s| s.dock_lively, |s, v| s.dock_lively = v),
        ),
        e(
            "dock-animation-speed",
            "dock_animation_speed",
            Look,
            dock,
            L::Gauge,
            t!("Animasyon hızı"),
            Some(t!("Dock'un hareketlerinin hızı: simgelerin büyümesi, yerine kayması, Dock'un incelip kalınlaşması ve gizlenirken kayması.")),
            Control::Pick(|s| s.dock_animation_speed, |s, v| s.dock_animation_speed = v, animation_speed_choices),
        ),
        // (the name of the setting is still `dock_start_grow`: it was the Start panel's, and now every panel's)
        e(
            "dock-start-grow",
            "dock_start_grow",
            Look,
            dock,
            L::Sparkles,
            t!("Paneller adalardan büyüyerek açılsın"),
            Some(t!("Başlat, denetim merkezi, takvim, bildirimler ve gizli simgeler paneli açılırken ilgili cam ada yukarı büyüyüp panele dönüşür, kapanırken adaya geri küçülür. Sağ adanın simgeleri, saati ve zili panelin alt satırı olarak yerinde kalır ve çalışır: açık panelin düğmesine basmak onu kapatır, satırdaki başka bir düğmeye basmak o panele geçirir (önceki küçülür, yenisi büyür). Kapalıyken paneller eskisi gibi adaların üstünde ayrı pencereler olarak açılır. Animasyonlar kapalıysa tek karede açılır.")),
            Control::Switch(|s| s.dock_start_grow, |s, v| s.dock_start_grow = v),
        ),
        e(
            "dock-lock-icons",
            "dock_lock_icons",
            Look,
            dock,
            L::Lock,
            t!("Simgeleri kilitle"),
            Some(t!("Dock'taki simgeler sürüklenince yer değiştirmez; yanlışlıkla bozulmaz.")),
            Control::Switch(|s| s.dock_lock_icons, |s, v| s.dock_lock_icons = v),
        ),
        e(
            "dock-thin-maximized",
            "dock_thin_when_maximized",
            Look,
            dock,
            L::PanelBottom,
            t!("Pencere büyütülünce Dock küçülsün"),
            Some(t!("Simgeler işaretçinin altında yeniden tam boyuna büyür. Hep aynı boyda kalan bir Dock için bunu kapatın.")),
            Control::Switch(|s| s.dock_thin_when_maximized, |s, v| s.dock_thin_when_maximized = v),
        ),
        e(
            "dock-keep-thin-hover",
            "dock_keep_thin_on_hover",
            Look,
            dock,
            L::PanelBottom,
            t!("İşaretçi üzerindeyken küçük kalsın"),
            Some(t!("Açıkken, büyütülmüş bir pencere varken fare orta adaya gelse bile dock tam yüksekliğe dönmez. Simge büyütme ayarı etkilenmez.")),
            Control::Switch(|s| s.dock_keep_thin_on_hover, |s, v| s.dock_keep_thin_on_hover = v),
        ),
        e(
            "dock-thin-when-idle",
            "dock_thin_when_idle",
            Look,
            dock,
            L::PanelBottom,
            t!("Pencere yokken de ince kalsın"),
            Some(t!("Açıkken, ekranda hiç pencere açık değilken de orta ada ince kalır, büyütülmüş bir pencere varmış gibi. Fare yaklaşınca yine büyür.")),
            Control::Switch(|s| s.dock_thin_when_idle, |s, v| s.dock_thin_when_idle = v),
        ),
        e(
            "dock-compact-when-thin",
            "dock_compact_when_thin",
            Look,
            dock,
            L::PanelBottom,
            t!("Daralsın da"),
            Some(t!("Dock inceleşirken simgeler arasındaki boşluğu koruyarak orta adayı yatay olarak daraltır.")),
            Control::Switch(|s| s.dock_compact_when_thin, |s, v| s.dock_compact_when_thin = v),
        ),
        e(
            "dock-middle-low",
            "dock_middle_low",
            Look,
            dock,
            L::PanelBottom,
            t!("Orta ada yan adalar kadar alçak olsun"),
            Some(t!("Orta ada her zaman sol ve sağ ada kadar alçak çizilir ve fare üzerine gelince büyümez; Dock'un ayırdığı yer de incelir. Simge büyütme ayarı etkilenmez.")),
            Control::Switch(|s| s.dock_middle_low, |s, v| s.dock_middle_low = v),
        ),
        // ---- BAŞLAT VE ARAMA
        // (one choice for the two switches that fought, design 4.7, M27: "Apps on the left" won over "Start and search in the middle"
        // and nothing said so, I2004, I2647, D2697, FAQ #11; stored as before, `taskbar_layout_of`)
        e(
            "dock-apps-left",
            "dock_apps_left",
            Start,
            dock,
            L::PanelLeft,
            t!("Görev çubuğu düzeni"),
            Some(t!("Alttaki Dock'ta Başlat, arama ve uygulamaların yeri. Dock sağ kenardayken etkisi yoktur.")),
            Control::Pick(taskbar_layout_of, set_taskbar_layout, taskbar_layout_choices),
        ),
        e(
            "dock-left-centre-space",
            "dock_left_centre_space",
            Start,
            dock,
            L::MoveHorizontal,
            t!("Başlat ile uygulamalar arasındaki boşluk"),
            Some(t!("Başlat ve arama ortadayken uygulamalarla aralarındaki boşluk. Büyütme açıkken küçük bir boşluk, simgelerin üzerine gelince büyüyeceği yeri azaltır.")),
            Control::Pick(|s| s.dock_left_centre_space, |s, v| s.dock_left_centre_space = v, left_centre_space_choices),
        ),
        e(
            "dock-own-start",
            "dock_own_start",
            Start,
            dock,
            L::Search,
            t!("rustyfiles Başlat menüsünü kullan"),
            Some(t!("Dock'taki logo ve arama alanı Windows'un Başlat menüsü yerine rustyfiles'ın kendi panelini açar. Kapalıyken Windows'un Başlat menüsü ve hızlı arama açılır.")),
            Control::Switch(|s| s.dock_own_start, |s, v| s.dock_own_start = v),
        ),
        e(
            "dock-start-icon",
            "dock_start_icon",
            Start,
            dock,
            L::Image,
            t!("Başlat düğmesi simgesi"),
            Some(t!("Dock'taki Başlat düğmesi için özel bir resim seçin (PNG, SVG, ICO, JPG, WebP). Varsayılan 4 kareli logoya dönmek için sıfırlayın.")),
            Control::StartIcon(|s| s.dock_start_icon.as_str(), |s, v| s.dock_start_icon = v),
        ),
        e(
            "dock-start-logo-round",
            "dock_start_logo_round",
            Start,
            dock,
            L::LayoutGrid,
            t!("Daha yuvarlak Başlat logosu"),
            Some(t!("Başlat düğmesindeki logonun dış köşeleri belirgin biçimde yuvarlatılır.")),
            Control::Switch(|s| s.dock_start_logo_round, |s, v| s.dock_start_logo_round = v),
        ),
        e(
            "dock-start-app-overview",
            "dock_start_app_overview",
            Start,
            dock,
            L::Search,
            t!("Başlat'ta sabitlenenleri ve tüm uygulamaları birlikte göster"),
            Some(t!("Tüm uygulamalar, önerilenler yerine sabitlenenlerin altında görünür.")),
            Control::Switch(|s| s.dock_start_app_overview, |s, v| s.dock_start_app_overview = v),
        ),
        e(
            "dock-start-recommended",
            "dock_start_recommended",
            Start,
            dock,
            L::Clock,
            t!("Başlat'ta önerilenler"),
            Some(t!("Başlat panelinde sabitlenmiş uygulamaların altında en son açtığınız belgeler (ne zaman açıldığıyla birlikte) görünür. Kapalıyken bölüm çizilmez ve sabitlenenler o yeri kullanır.")),
            Control::Switch(|s| s.dock_start_recommended, |s, v| s.dock_start_recommended = v),
        ),
        e(
            "dock-start-size",
            "dock_start_size",
            Start,
            dock,
            L::Maximize2,
            t!("Başlat'ın boyutu"),
            Some(t!("Başlat panelinin genişliği ve yüksekliği. Büyüdükçe yan yana ve alt alta daha çok sabitlenmiş uygulama sığar; ekranda yer yoksa panel ekrana sığdığı kadar yüksek olur.")),
            Control::Pick(|s| s.dock_start_size, |s, v| s.dock_start_size = v, start_size_choices),
        ),
        // (issue 3196: only Restart and Shut down ask for confirmation)
        e(
            "dock-power-skip-confirmation",
            "dock_power_skip_confirmation",
            Start,
            dock,
            L::Power,
            t!("Yeniden başlat ve kapat sormadan çalışsın"),
            Some(t!("Başlat panelinin ya da Dock menüsünün güç menüsünde Yeniden başlat ya da Kapat seçilince onay adımı atlanır")),
            Control::Switch(|s| s.dock_power_skip_confirmation, |s, v| s.dock_power_skip_confirmation = v),
        ),
        // (a part of the one switch, a switch of its own since M28, design 6.1: the one value that takes Win, Win+E/D/R and Space,
        // I4296, D3801. It does nothing with Windows' Start chosen: `keylayer::wanted` asks for our Start too, issue 155)
        e(
            "dock-win-key",
            "shell_win_key",
            Start,
            Needs::OwnStart,
            L::Command,
            t!("Windows tuşu rustyfiles Başlat'ını açsın"),
            Some(t!("Windows tuşuna tek başına basınca Windows'unki yerine rustyfiles'ın Başlat'ı açılır; rustyfiles Windows kabuğuyken Win+E, Win+D ve Win+R de onundur. Kapalıyken tuş Windows'undur.")),
            Control::Switch(|s| s.shell_win_key, |s, v| s.shell_win_key = v),
        ),
        e(
            "dock-win-search",
            "dock_win_search",
            Start,
            Needs::WinKey,
            L::Search,
            t!("Win+S ve Win+Q Dock'un aramasını açsın"),
            Some(t!("Bu tuşlar Windows'un araması yerine, ona tıklamak gibi Dock'un aramasını açar. Windows tuşu rustyfiles Başlat'ını açarken çalışır.")),
            Control::Switch(|s| s.dock_win_search, |s, v| s.dock_win_search = v),
        ),
        e(
            "dock-leave-digits",
            "dock_leave_digits",
            Start,
            dock,
            L::Keyboard,
            t!("Win+sayı diğer programlara kalsın"),
            Some(t!("Açıkken Win+1 … Win+9 ve Win+0 Dock'taki uygulamaları açmaz: tuşlar diğer programların kısayollarına gider. Windows tuşunun diğer işlevleri değişmez.")),
            Control::Switch(|s| s.dock_leave_digits, |s, v| s.dock_leave_digits = v),
        ),
        e(
            "dock-search",
            "dock_search",
            Start,
            dock,
            L::Search,
            t!("Dock'ta arama"),
            Some(t!("Sol adadaki arama: bir kutu, yalnızca simgesi ya da hiç. Logo Başlat'ı yine açar.")),
            Control::Search(|s| s.dock_search, |s, v| s.dock_search = v),
        ),
        e(
            "dock-search-hyper",
            "dock_search_hypersearch",
            Start,
            dock,
            L::Search,
            t!("Arama HyperSearch'ü açar"),
            Some(t!("Dock'taki arama kutusuna ya da simgesine tıklamak Başlat yerine HyperSearch'ü açar. Logo Başlat'ı yine açar.")),
            Control::Switch(|s| s.dock_search_hypersearch, |s, v| s.dock_search_hypersearch = v),
        ),
        e("dock-city-edit", "dock_weather_city", Start, dock, L::MapPin, t!("Hava durumu şehri"), None, Control::City(|s| s.dock_weather_city.as_str(), |s, v| s.dock_weather_city = v)),
        // ---- UYGULAMALAR
        e(
            "dock-hyperisland",
            "dock_hyperisland",
            Apps,
            dock,
            L::Sparkles,
            t!("HyperIsland: ses, medya ve aygıtlar için açılan ada (deneysel)"),
            Some(t!("Ses, parlaklık, kulaklık, şarj aleti, klavye dili ya da bir USB sürücü değişince orta ada büyüyüp bunu gösterir.")),
            Control::Switch(|s| s.dock_hyperisland, |s, v| s.dock_hyperisland = v),
        ),
        e(
            "dock-hyperisland-lock-keys",
            "dock_hyperisland_lock_keys",
            Apps,
            Needs::HyperIsland,
            L::Lock,
            t!("HyperIsland'da Caps Lock ve Num Lock"),
            Some(t!("Caps Lock, Num Lock ya da Scroll Lock tuşuna basınca HyperIsland kilidin açık mı kapalı mı olduğunu kısa bir süre gösterir.")),
            Control::Switch(|s| s.dock_hyperisland_lock_keys, |s, v| s.dock_hyperisland_lock_keys = v),
        ),
        e(
            "dock-hyperisland-hide-music-fullscreen",
            "dock_hyperisland_hide_music_fullscreen",
            Apps,
            Needs::HyperIsland,
            L::EyeOff,
            t!("Tam ekranda şarkı değişimini gizle"),
            Some(t!("Tam ekran bir oyun ya da uygulama öndeyken yeni bir şarkı başladığında HyperIsland açılmaz; tam ekrandan çıkınca şarkı bildirimleri yine görünür.")),
            Control::Switch(|s| s.dock_hyperisland_hide_music_fullscreen, |s, v| s.dock_hyperisland_hide_music_fullscreen = v),
        ),
        e(
            "dock-hover-previews",
            "dock_hover_previews",
            Apps,
            dock,
            L::AppWindow,
            t!("Simge üzerinde pencere önizlemesi"),
            Some(t!("Dock'taki çalışan bir uygulamanın simgesinde fareyi bir an bekletince, o uygulamanın pencereleri canlı küçük resimlerle üstte görünür: pencereye tıklayınca öne gelir, x pencereyi kapatmasını ister.")),
            Control::Switch(|s| s.dock_hover_previews, |s, v| s.dock_hover_previews = v),
        ),
        e(
            "dock-preview-size",
            "dock_preview_size",
            Apps,
            dock,
            L::Maximize,
            t!("Önizleme boyutu"),
            Some(t!("Dock'taki bir uygulamanın üzerine gelince açılan pencere önizlemeleri.")),
            Control::Pick(|s| s.dock_preview_size, |s, v| s.dock_preview_size = v, preview_choices),
        ),
        e(
            "dock-preview-near",
            "dock_preview_near",
            Apps,
            dock,
            L::ArrowDownToLine,
            t!("Önizlemeyi Dock'a yaklaştır"),
            Some(t!("Pencere önizlemeleri Dock'un hemen üstünde, büyüyen simgeye değmeden açılır. Kapalıyken diğer açılır pencereler kadar yukarıda durur.")),
            Control::Switch(|s| s.dock_preview_near, |s, v| s.dock_preview_near = v),
        ),
        e(
            "dock-preview-middle-close",
            "dock_preview_middle_close",
            Apps,
            dock,
            L::X,
            t!("Önizlemede orta tıkla pencereyi kapat"),
            Some(t!("Pencere önizlemesinde bir pencerenin üzerine farenin orta tuşuyla (tekerlek) tıklamak, Windows görev çubuğundaki gibi o pencereyi kapatmasını ister.")),
            Control::Switch(|s| s.dock_preview_middle_close, |s, v| s.dock_preview_middle_close = v),
        ),
        e(
            "dock-app-menu",
            "dock_app_menu",
            Apps,
            dock,
            L::Pin,
            t!("Simge sağ tık menüsü"),
            Some(t!("Dock'taki bir uygulamanın simgesine sağ tıklayınca rustyfiles'ın kendi menüsü açılır: uygulamanın adı, Dock'a sabitle / Dock'tan kaldır ve pencereleri kapat. Dock'un sabitleme listesi kendisinindir; Windows'un görev çubuğu sabitlerine yazılmaz.")),
            Control::Switch(|s| s.dock_app_menu, |s, v| s.dock_app_menu = v),
        ),
        e(
            "dock-middle-click-close",
            "dock_middle_click_close",
            Apps,
            dock,
            L::X,
            t!("Dock simgesine orta tıklayınca uygulama kapansın"),
            Some(t!("Dock'taki çalışan bir uygulamanın simgesine orta tıklamak (tekerlek), uygulama menüsündeki \"Pencereyi kapat\" gibi en son kullanılan penceresinin kapanmasını ister. Kapalıyken orta tıklama eskisi gibi yeni bir kopya başlatır.")),
            Control::Switch(|s| s.dock_middle_click_close, |s, v| s.dock_middle_click_close = v),
        ),
        e(
            "dock-attention-bounce",
            "dock_attention_bounce",
            Apps,
            dock,
            L::Bell,
            t!("Dikkat isteyen uygulamanın simgesi zıplasın"),
            Some(t!("Bir pencere yanıp söndüğünde (örneğin yeni bir mesajda) uygulamasının simgesi, ona geçene kadar en çok on saniye Dock'ta zıplar. Animasyonlar açık olmalı.")),
            Control::Switch(|s| s.dock_attention_bounce, |s, v| s.dock_attention_bounce = v),
        ),
        e(
            "dock-ignore-attention",
            "dock_ignore_attention",
            Apps,
            dock,
            L::BellOff,
            t!("Dikkat isteyen uygulamaları gösterme"),
            Some(t!("Bir pencere yanıp söndüğünde uygulamasının simgesinde kırmızı nokta çıkmaz, simge zıplamaz ve otomatik gizlenen Dock açılmaz. Windows'un \"Görev çubuğu uygulamalarında yanıp sönmeyi göster\" ayarı kapalıysa bu zaten böyledir.")),
            Control::Switch(|s| s.dock_ignore_attention, |s, v| s.dock_ignore_attention = v),
        ),
        e(
            "dock-app-badges",
            "dock_app_badges",
            Apps,
            Needs::TrayHost,
            L::Bell,
            t!("Uygulamaların düğmelerine koyduğu rozetler"),
            Some(t!("Örneğin bir sohbetin okunmamış ileti sayısı Dock'taki simgesinde görünür. Tepsi simgeleri gerekir; zaten çalışan bir uygulama rozetini yeniden başlatılınca gösterir.")),
            Control::Switch(|s| s.dock_app_badges, |s, v| s.dock_app_badges = v),
        ),
        e(
            "dock-pins-left",
            "dock_pins_left",
            Apps,
            dock,
            L::PanelLeft,
            if crate::settings::dock_on_right() { t!("Çalışmayan sabit uygulamalar üstte") } else { t!("Çalışmayan sabit uygulamalar solda") },
            Some(t!("Sabitlenmiş ama açık olmayan uygulamalar sol adada başlatıcı olarak durur; ortadaki adada yalnızca çalışan uygulamalar olur.")),
            Control::Switch(|s| s.dock_pins_left, |s, v| s.dock_pins_left = v),
        ),
        e(
            "dock-running-divider",
            "dock_running_divider",
            Apps,
            dock,
            L::Columns2,
            t!("Sabitlenenlerle çalışanlar arasında ayırıcı"),
            Some(t!("Sabitlenmiş uygulamalarla sabitlenmemiş çalışan uygulamalar arasına bir çizgi konur.")),
            Control::Switch(|s| s.dock_running_divider, |s, v| s.dock_running_divider = v),
        ),
        e(
            "dock-all-desktops",
            "dock_all_desktops",
            Apps,
            dock,
            L::Layers,
            t!("Tüm masaüstlerindeki pencereleri göster"),
            Some(t!("Dock, diğer sanal masaüstlerinde açık olan uygulamaları da gösterir; birine tıklayınca Windows onun masaüstüne geçer. Kapalıyken yalnızca bulunduğunuz masaüstündekiler görünür.")),
            Control::Switch(|s| s.dock_all_desktops, |s, v| s.dock_all_desktops = v),
        ),
        e(
            "dock-recent-apps",
            "dock_recent_apps",
            Apps,
            dock,
            L::Clock,
            t!("Son kullanılan uygulamalar"),
            Some(t!("Son kullanılıp kapatılan en çok üç uygulama, çalışan uygulamalardan sonra kendi çizgisinin ardında durur; bir tıkla yeniden açılır. Sabitlenmiş ya da çalışan uygulamalar burada tekrarlanmaz. Hangi uygulamaların çalıştığı yalnızca bu bilgisayarda, bu anahtar açıkken tutulur.")),
            Control::Switch(|s| s.dock_recent_apps, |s, v| s.dock_recent_apps = v),
        ),
        e(
            "dock-hide-recycle-bin",
            "dock_hide_recycle_bin",
            Apps,
            dock,
            L::Trash,
            t!("Geri Dönüşüm Kutusu'nu gizle"),
            Some(t!("Orta adanın sonundaki Geri Dönüşüm Kutusu simgesi gösterilmez.")),
            Control::Switch(|s| s.dock_hide_recycle_bin, |s, v| s.dock_hide_recycle_bin = v),
        ),
        e(
            "dock-hide-downloads",
            "dock_hide_downloads",
            Apps,
            dock,
            L::FolderDown,
            t!("İndirilenler'i gizle"),
            Some(t!("Orta adanın sonundaki İndirilenler simgesi gösterilmez.")),
            Control::Switch(|s| s.dock_hide_downloads, |s, v| s.dock_hide_downloads = v),
        ),
        e(
            "dock-show-task-manager",
            "dock_show_task_manager",
            Apps,
            dock,
            L::Activity,
            t!("Dock'ta Görev Yöneticisi"),
            Some(t!("Orta adanın sonuna bir Görev Yöneticisi simgesi eklenir.")),
            Control::Switch(|s| s.dock_show_task_manager, |s, v| s.dock_show_task_manager = v),
        ),
        e(
            "dock-ignored-apps",
            "dock_ignored_apps",
            Apps,
            dock,
            L::EyeOff,
            // (the line under the title shows the list, and none while it is empty: the example is in the title)
            t!("Dock'ta gösterilmeyecek uygulamalar (örneğin chrome.exe, Spotify)"),
            None,
            Control::Apps(|s| s.dock_ignored_apps.as_str(), |s, v| s.dock_ignored_apps = v),
        ),
        // (one choice for two switches where the second silently won, design 4.7, M27; stored as before, `scroll_volume_of`)
        e(
            "dock-scroll-volume",
            "dock_scroll_volume",
            Apps,
            dock,
            L::Volume1,
            t!("Simge üzerinde kaydırmak şunu değiştirsin"),
            Some(t!("Dock'taki bir uygulamanın simgesi üzerinde fare tekerleğini çevirmek; düzey simgenin üzerinde kısa süre gösterilir. Henüz ses çalmamış bir uygulamanın kendi sesi yoktur.")),
            Control::Pick(scroll_volume_of, set_scroll_volume, scroll_volume_choices),
        ),
        e(
            "dock-scroll-volume-step",
            "dock_scroll_volume_step",
            Apps,
            dock,
            L::Volume2,
            t!("Tekerleğin ses adımı"),
            Some(t!("Ses simgesi ya da bir uygulamanın Dock simgesi üzerinde fare tekerleğinin bir çentiği sesi bu kadar açar ya da kısar. Varsayılan, her birinin kendi adımıdır: sistemin sesi için %2, bir uygulamanınki için %5.")),
            Control::Pick(|s| s.dock_scroll_volume_step, |s, v| s.dock_scroll_volume_step = v, volume_step_choices),
        ),
        // ---- TEPSİ, SAAT VE DENETİM MERKEZİ
        // (a part of the one switch, a switch of its own since M28, design 6.1)
        e(
            "dock-tray-host",
            "shell_tray_host",
            Tray,
            dock,
            L::Inbox,
            t!("Programların tepsi simgeleri Dock'ta"),
            Some(t!("Programların bildirim alanına koyduğu simgeler Dock'un sağ adasında durur. Kapalıyken Windows'un görev çubuğunda kalırlar; görev çubuğu gizliyse hiçbir yerde görünmezler.")),
            Control::Switch(|s| s.shell_tray_host, |s, v| s.shell_tray_host = v),
        ),
        e(
            "dock-tray-all-icons",
            "dock_tray_all_icons",
            Tray,
            Needs::TrayHost,
            L::Grid2x2,
            t!("Tüm tepsi simgeleri adada (^ paneli olmadan)"),
            Some(t!("Her programın simgesi adada durur; ^ paneline hiçbiri gitmez. Windows'un kendi “Diğer sistem tepsisi simgeleri” anahtarlarına uyulmaz.")),
            Control::Switch(|s| s.dock_tray_all_icons, |s, v| s.dock_tray_all_icons = v),
        ),
        e(
            "dock-tray-compact",
            "dock_tray_compact",
            Tray,
            Needs::TrayHost,
            L::LayoutGrid,
            t!("Tepsi simgeleri sık dursun"),
            Some(t!("Tepsi simgelerinin arası daralır. ^ paneli yerine her simgeyi göstermek için yukarıdaki anahtarı kullanın.")),
            Control::Switch(|s| s.dock_tray_compact, |s, v| s.dock_tray_compact = v),
        ),
        e(
            "dock-tray-two-rows",
            "dock_tray_two_rows",
            Tray,
            Needs::TrayHost,
            L::Rows2,
            t!("Tepsi iki satırda"),
            Some(t!("Sağ adadaki tepsi simgeleri olağan boylarında, iki satır halinde dizilir; aynı genişliğe iki kat simge sığar. Yalnızca adada gösterilen program simgelerine uygulanır: ^ panelindekilere ve Windows'un kendi göstergelerine (ağ, ses, güvenlik) uygulanmaz.")),
            Control::Switch(|s| s.dock_tray_two_rows, |s, v| s.dock_tray_two_rows = v),
        ),
        e(
            "dock-own-cc",
            "dock_own_control_centre",
            Tray,
            dock,
            L::Volume2,
            t!("rustyfiles denetim merkezini kullan"),
            Some(t!("Dock'taki ağ ve ses simgeleri Windows'un hızlı ayarları yerine rustyfiles'ın panelini açar: ses, ağ, Bluetooth, şimdi çalan, parlaklık. Kapalıyken Windows'un hızlı ayarları açılır.")),
            Control::Switch(|s| s.dock_own_control_centre, |s, v| s.dock_own_control_centre = v),
        ),
        e(
            "dock-monitor-brightness",
            "dock_monitor_brightness",
            Tray,
            dock,
            L::Sun,
            t!("Harici monitörlerin parlaklığı"),
            Some(t!("Denetim merkezinde her harici monitör için bir parlaklık kaydırıcısı gösterir. Panel açılınca bir monitör kararıyor ya da bağlantısı kopup geliyorsa bunu kapatın.")),
            Control::Switch(|s| s.dock_monitor_brightness, |s, v| s.dock_monitor_brightness = v),
        ),
        e(
            "dock-volume-preview-sound",
            "dock_volume_preview_sound",
            Tray,
            dock,
            L::Volume1,
            t!("Ses değişince örnek ses çal"),
            Some(t!("Denetim merkezinde ses düzeyi değiştirilince Windows'un varsayılan uyarı sesi yeni düzeyde bir kez çalar.")),
            Control::Switch(|s| s.dock_volume_preview_sound, |s, v| s.dock_volume_preview_sound = v),
        ),
        e(
            "dock-volume-mixer",
            "dock_volume_mixer",
            Tray,
            dock,
            L::AppWindow,
            t!("Ses simgesi uygulama seslerini açsın"),
            Some(t!("Dock'taki ses simgesine tıklayınca denetim merkezi uygulama sesleri açık gelir: her çıkış aygıtı kendi ses düzeyiyle, altında o aygıtta çalan uygulamalar simgeleri ve kendi düzeyleriyle. Simgenin üstünde fare tekerleği yine sistemin sesini değiştirir. Yalnızca rustyfiles denetim merkezi kullanılırken.")),
            Control::Switch(|s| s.dock_volume_mixer, |s, v| s.dock_volume_mixer = v),
        ),
        e(
            "dock-volume-right-click-menu",
            "dock_volume_right_click_menu",
            Tray,
            dock,
            L::MousePointer,
            t!("Ses simgesine sağ tık menüyü açsın"),
            Some(t!("Dock'taki ses simgesine sağ tıklayınca ağ simgesindeki gibi bir menü açılır: ses ayarları, ses düzeyi karıştırıcısı, bu simgeyi gizle, dock ayarları. Kapalıyken sağ tık çıkış aygıtlarını hemen açar. Sol tık iki durumda da aynıdır.")),
            Control::Switch(|s| s.dock_volume_right_click_menu, |s, v| s.dock_volume_right_click_menu = v),
        ),
        e(
            "dock-cc-windows-button",
            "dock_cc_windows_button",
            Tray,
            dock,
            L::PanelRight,
            t!("Windows'un hızlı ayarları için düğme"),
            Some(t!("rustyfiles denetim merkezinin alt satırına Windows'un kendi hızlı ayarlarını açan bir düğme ekler. Win+A ve Dock'taki simgeler yine rustyfiles'ın panelini açar.")),
            Control::Switch(|s| s.dock_cc_windows_button, |s, v| s.dock_cc_windows_button = v),
        ),
        // (a part of the one switch, a switch of its own since M28, design 6.1; issue 2761)
        e(
            "dock-volume-keys",
            "shell_volume_keys",
            Tray,
            dock,
            L::Volume2,
            t!("Ses ve medya tuşları rustyfiles'ın açılır penceresini göstersin"),
            Some(t!("Kabuk modunda klavyenin ses ve medya tuşları rustyfiles'ın açılır penceresiyle çalışır; onsuz bu tuşlar hiçbir şey yapmaz. Explorer'ın yanında bir şey değiştirmez.")),
            Control::Switch(|s| s.shell_volume_keys, |s, v| s.shell_volume_keys = v),
        ),
        e(
            "dock-own-cal",
            "dock_own_calendar",
            Tray,
            dock,
            L::Calendar,
            t!("rustyfiles takvimini kullan"),
            Some(t!("Dock'taki saate tıklayınca Windows'un takvimi yerine rustyfiles'ın paneli açılır: ay, gün tablosu, saniyeli saat. Kapalıyken Windows'un bildirim merkezi ve takvimi açılır.")),
            Control::Switch(|s| s.dock_own_calendar, |s, v| s.dock_own_calendar = v),
        ),
        e(
            "dock-cal-weeks",
            "dock_calendar_weeks",
            Tray,
            dock,
            L::CalendarDays,
            t!("Takvimde ISO hafta numaralarını göster"),
            Some(t!("Her satırın başında o satırdaki perşembenin ISO 8601 hafta numarası görünür. Haftanın ilk günü değişmez.")),
            Control::Switch(|s| s.dock_calendar_weeks, |s, v| s.dock_calendar_weeks = v),
        ),
        e(
            "dock-calendar-url",
            "dock_calendar_url",
            Tray,
            dock,
            L::CalendarDays,
            t!("Takvim adresleri (iCal)"),
            None,
            Control::Calendar(|s| s.dock_calendar_url.as_str(), |s, v| s.dock_calendar_url = v),
        ),
        e(
            "dock-own-notif",
            "dock_own_notifications",
            Tray,
            dock,
            L::Bell,
            t!("rustyfiles bildirim panelini kullan"),
            Some(t!("Dock'taki zile tıklayınca Windows'un bildirim merkezi yerine rustyfiles'ın paneli açılır: diğer uygulamaların bildirimleri uygulamaya göre gruplanır, zilde bildirim varken vurgu renginde bir rozet ve bildirim sayısı görünür. Kapalıyken Windows'un bildirim merkezi açılır.")),
            Control::Switch(|s| s.dock_own_notifications, |s, v| s.dock_own_notifications = v),
        ),
        e(
            "dock-clock-seconds",
            "dock_clock_seconds",
            Tray,
            dock,
            L::Clock,
            t!("Saatte saniyeleri göster"),
            Some(t!("Dock'un saati saniyeleri de gösterir; saat o zaman dakikada bir değil, saniyede bir yeniden çizilir.")),
            Control::Switch(|s| s.dock_clock_seconds, |s, v| s.dock_clock_seconds = v),
        ),
        e(
            "dock-clock-hide-date",
            "dock_clock_hide_date",
            Tray,
            dock,
            L::Clock,
            t!("Saatin altında tarih"),
            Some(t!("Kapalıyken Dock'un saati tek satırdır; tarih, saatin üzerine gelince ve takvimde görünür.")),
            // (on shows the date: the stored value is "leave it out", so the switch reads it the other way; design 2.1 rule 1)
            Control::Switch(|s| !s.dock_clock_hide_date, |s, v| s.dock_clock_hide_date = !v),
        ),
        e(
            "dock-battery-level",
            "dock_battery_level",
            Tray,
            dock,
            L::BatteryMedium,
            t!("Pil seviyesini göster"),
            Some(t!("Pil düğmesi simgesinin altında yüzdeyi yazar; şarj olurken yeşil, pil azalınca turuncu, çok azalınca kırmızı olur. Yalnızca pili olan bilgisayarlarda görünür.")),
            Control::Switch(|s| s.dock_battery_level, |s, v| s.dock_battery_level = v),
        ),
        e(
            "dock-battery-block",
            "dock_battery_block",
            Tray,
            dock,
            L::BatteryFull,
            t!("Pil dolu bir blok olarak"),
            Some(t!("Pil düğmesi, doluluğu kadar dolan yuvarlak bir bloktur: içinde sayı, şarj olurken bir şimşek, bitmek üzereyken bir ünlem, pil tasarrufunda bir yaprak. Yalnızca pili olan bilgisayarlarda.")),
            Control::Switch(|s| s.dock_battery_block, |s, v| s.dock_battery_block = v),
        ),
        e(
            "dock-show-desktop",
            "dock_show_desktop",
            Tray,
            dock,
            L::Monitor,
            t!("Masaüstünü göster şeridi"),
            Some(t!("Sağ adanın en sağında, zilden sonra ince bir şerit: tıklayınca bütün pencereler küçülür ve masaüstü görünür, bir daha tıklayınca geri gelir.")),
            Control::Switch(|s| s.dock_show_desktop, |s, v| s.dock_show_desktop = v),
        ),
        e(
            "dock-external-widgets",
            "dock_external_widgets",
            Tray,
            dock,
            L::Puzzle,
            t!("Harici Dock bileşenleri"),
            Some(t!("Eklentilerin Dock adalarında canlı bileşenler göstermesine izin verir. Kapalıyken hiçbir izleyici çalışmaz.")),
            Control::Switch(|s| s.dock_external_widgets, |s, v| s.dock_external_widgets = v),
        ),
        e(
            "dock-language-hint",
            "dock_language_hint",
            Tray,
            dock,
            L::Languages,
            t!("Klavye dili değişince göster"),
            Some(t!("Klavye dili değişince (Win+Boşluk, Alt+Shift ya da başka bir yolla) yeni dilin kısa adı bir anlığına yazı imlecinin yanında, imleç bulunamazsa fare işaretçisinin yanında görünür.")),
            Control::Switch(|s| s.dock_language_hint, |s, v| s.dock_language_hint = v),
        ),
        // ---- ALT+TAB
        // (the page's hero, a part of the one switch with a switch of its own since M28: about twenty people looked for a way to keep
        // the Dock and have Windows' own Alt+Tab, design 6.1, FAQ #7, D4131)
        e(
            "dock-own-switcher",
            "shell_own_switcher",
            AltTab,
            dock,
            L::ArrowLeftRight,
            t!("Alt+Tab rustyfiles'ın pencere değiştiricisini açsın"),
            Some(t!("Kapalıyken Alt+Tab Windows'un kendi pencere değiştiricisini açar; Dock çalışmaya devam eder.")),
            Control::Switch(|s| s.shell_own_switcher, |s, v| s.shell_own_switcher = v),
        ),
        e(
            "dock-switcher-hover-selects",
            "dock_switcher_hover_selects",
            AltTab,
            Needs::Switcher,
            L::MousePointer,
            t!("Kartı fare seçsin"),
            Some(t!("Alt+Tab açıkken fareyle üzerine gelinen kart seçilir ve Alt bırakılınca o pencereye geçilir. Kapalıyken fare kartı yalnızca aydınlatır, seçim tuşlarda kalır.")),
            Control::Switch(|s| s.dock_switcher_hover_selects, |s, v| s.dock_switcher_hover_selects = v),
        ),
        e(
            "dock-switcher-glass",
            "dock_switcher_glass",
            AltTab,
            Needs::Switcher,
            L::Layers,
            t!("Değiştiricinin arkasında cam"),
            Some(t!("Açıkken Alt+Tab paneli sıvı camla açılır. Kapalıyken panel düz ve opak bir zeminle açılır: cam da yok, saydamlık da yok.")),
            Control::Switch(|s| s.dock_switcher_glass, |s, v| s.dock_switcher_glass = v),
        ),
        // (issue 4712: Alt+` taken by the switcher kept it from a program's or another tool's own shortcut)
        e(
            "dock-switcher-leave-grave",
            "dock_switcher_leave_grave",
            AltTab,
            Needs::Switcher,
            L::Keyboard,
            t!("Alt+` diğer programlara kalsın"),
            Some(t!("Açıkken Alt+` (Tab'ın üstündeki tuş) yalnızca öndeki uygulamanın pencerelerini gösteren değiştiriciyi açmaz: tuş öndeki programa ve diğer kısayollara gider. Alt+Tab değişmez.")),
            Control::Switch(|s| s.dock_switcher_leave_grave, |s, v| s.dock_switcher_leave_grave = v),
        ),
        // ---- CAM (Görünüm › Cam ve saydamlık)
        e(
            "dock-opaque",
            "dock_opaque",
            Glass,
            dock,
            L::Square,
            t!("Düz Dock (camsız)"),
            Some(t!("Adalar cam yerine düz, opak bir zeminle çizilir: hareketli bir duvar kâğıdında ya da pencerelerin önünde simgeler daha kolay seçilir.")),
            Control::Switch(|s| s.dock_opaque, |s, v| s.dock_opaque = v),
        ),
        e(
            "dock-opacity",
            "dock_opacity",
            Glass,
            dock,
            L::Sun,
            t!("Dock saydamlığı"),
            Some(t!("Dock adalarının yoğunluğunu ayarlar (%0 tamamen şeffaf, %100 tam yoğun). Değiştirilmedikçe cam ve düz arka plan varsayılan görünümünü korur.")),
            Control::Opacity(|s| s.dock_opacity, |s, v| s.dock_opacity = v),
        ),
        e(
            "dock-adaptive-tone",
            "dock_adaptive_tone",
            Glass,
            Needs::Glass,
            L::SunMoon,
            t!("Cam, arkasındakine uysun"),
            Some(t!("Açıkken parlak bir pencerenin ya da duvar kâğıdının önünde ada açık renk cama ve koyu yazıya geçer. Kapalıyken cam her zaman temayı izler.")),
            Control::Switch(|s| s.dock_adaptive_tone, |s, v| s.dock_adaptive_tone = v),
        ),
        e(
            "dock-icon-shadow",
            "dock_icon_shadow",
            Glass,
            dock,
            L::Sparkles,
            t!("Açık camda simgelerin altında gölge"),
            Some(t!("Dock'un camı açık renge döndüğünde beyaz ve açık gri simgeler görünür kalır.")),
            Control::Switch(|s| s.dock_icon_shadow, |s, v| s.dock_icon_shadow = v),
        ),
        e(
            "dock-performance",
            "dock_performance",
            Glass,
            dock,
            L::Gauge,
            t!("Dock performans kipi"),
            Some(t!("Dock hareket etmez ve cam yerine düz zeminle çizilir: bir oyun ekran kartını meşgul ederken daha az iş yapar.")),
            Control::Switch(|s| s.dock_performance, |s, v| s.dock_performance = v),
        ),
        // ---- HYPERTASK (Eklentiler › HyperTask)
        e(
            "dock-hypertask",
            "dock_hypertask",
            HyperTask,
            dock,
            L::Activity,
            t!("Windows Görev Yöneticisi yerine HyperTask'ı aç"),
            Some(t!("Dock'un sağ tık menüsündeki ve Başlat'taki Görev Yöneticisi, HyperTask kuruluysa onu açar (Ayarlar › Eklentiler). Kurulu değilse Windows'un Görev Yöneticisi eskisi gibi açılır.")),
            Control::Switch(|s| s.dock_hypertask, |s, v| s.dock_hypertask = v),
        ),
        // (issue 4296: the two chords went with the one switch of the Windows key, and other tools of the kind could not have them)
        e(
            "dock-leave-win-shift-s",
            "dock_leave_win_shift_s",
            Keys,
            Needs::AsShell,
            L::Scissors,
            t!("Win+Shift+S diğer programlara kalsın"),
            Some(t!("rustyfiles Explorer'ın yerine çalışırken Win+Shift+S ekran alıntısını başlatmaz; tuşu kullandığınız ekran görüntüsü programı alır. Alıntı, denetim merkezindeki düğmesinden açılmaya devam eder.")),
            Control::Switch(|s| s.dock_leave_win_shift_s, |s, v| s.dock_leave_win_shift_s = v),
        ),
        e(
            "dock-leave-win-v",
            "dock_leave_win_v",
            Keys,
            Needs::AsShellNoHistory,
            L::ClipboardPaste,
            t!("Win+V diğer programlara kalsın"),
            Some(t!("rustyfiles Explorer'ın yerine çalışırken Win+V'yi kullandığınız pano programı alır. rustyfiles'ın kendi pano geçmişi açıksa tuş onun olmaya devam eder.")),
            Control::Switch(|s| s.dock_leave_win_v, |s, v| s.dock_leave_win_v = v),
        ),
    ]
}

/// The entries of each section, in the order of the page; a section with no entry is not listed.
pub(crate) fn grouped(all: &[Entry]) -> Vec<(Section, Vec<Entry>)> {
    Section::ALL
        .iter()
        .map(|&sec| (sec, all.iter().copied().filter(|e| e.section == sec).collect::<Vec<_>>()))
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// The heading of the group a setting starts (`None`: it is not the first of a group). Each Dock sub-page was one flat list
/// (the user, 2026-12-20: "everything dry under each other and mixed up").
pub(crate) fn group_heading(field: &str) -> Option<&'static str> {
    Some(match field {
        // the Dock page (its first row is the page's own hero, with what the Dock takes over under it)
        "dock_size" => t!("Konum ve boyut"),
        "dock_all_monitors" => t!("Birden çok ekran"),
        "dock_autohide" => t!("Gizleme"),
        "dock_reserve" => t!("Davranış"),
        // the look page
        "dock_backdrop_always" => t!("Görünüm"),
        "dock_magnify" => t!("Hareket"),
        "dock_thin_when_maximized" => t!("Büyütülmüş pencerede"),
        // the apps page
        "dock_hyperisland" => t!("HyperIsland"),
        "dock_hover_previews" => t!("Önizlemeler"),
        "dock_app_menu" => t!("Uygulamalar ve simgeler"),
        "dock_scroll_volume" => t!("Simge üzerinde tekerlek"),
        // the tray page
        "shell_tray_host" => t!("Tepsi"),
        "dock_own_control_centre" => t!("Denetim merkezi ve ses"),
        "dock_own_calendar" => t!("Takvim ve bildirimler"),
        "dock_battery_level" => t!("Saat ve simgeler"),
        _ => return None,
    })
}

/// The text under the weather city: the city, or what happens without one.
pub(crate) fn city_line(city: &str) -> String {
    let city = city.trim();
    if city.is_empty() { t!("Ayarlanmadı: hava durumu gösterilmez").to_string() } else { city.to_string() }
}

// ---------------------------------------------------------------- the page

/// Effective opacity shown on the slider when `dock_opacity` has not been customized yet:
/// solid mode stays 100% opaque, glass mode stays at the 50% midpoint matching shipped HyperGlass tint.
fn displayed_opacity_of(s: &Settings, opacity: Option<u8>) -> u8 {
    opacity.map_or_else(|| if s.dock_opaque || s.dock_performance { 100 } else { 50 }, |v| v.min(100))
}

fn displayed_opacity(s: &Settings) -> u8 {
    displayed_opacity_of(s, s.dock_opacity)
}

pub(crate) fn opacity_slider(p: &Palette, s: &Settings, cx: &mut App) -> AnyElement {
    /// Slider ID (0..=4 are HyperGlass, 5 is `dock_size`, 6 is `dock_side_size`).
    const DOCK_OPACITY_SLIDER_ID: usize = 7;
    let val = displayed_opacity(s);
    let spec = SliderSpec {
        id: DOCK_OPACITY_SLIDER_ID,
        max: 100,
        big: 10,
        get: std::rc::Rc::new(|cx| displayed_opacity(cx.global::<Settings>())),
        apply: std::rc::Rc::new(|v, cx| {
            let v = v.min(100);
            if cx.global::<Settings>().dock_opacity != Some(v) {
                settings::update_live(cx, |s| s.dock_opacity = Some(v));
            }
        }),
        release: None,
    };
    let slider = slider_for(spec, p, val, hg_focus(cx, DOCK_OPACITY_SLIDER_ID), slider_dragged(cx, DOCK_OPACITY_SLIDER_ID));
    h_flex()
        .gap_3()
        .items_center()
        .child(slider)
        .child(div().w(px(44.)).flex_shrink_0().text_right().text_sm().text_color(p.text_secondary).child(format!("{val}%")))
        .child(button("dock-opacity-reset", p, t!("Sıfırla"), |_, cx| {
            if cx.global::<Settings>().dock_opacity.is_some() {
                settings::update(cx, |s| s.dock_opacity = None);
            }
        }))
        .into_any_element()
}

/// The page: the intro, then the sections. A control that needs the dock is drawn dimmed and inert, with a line that says why;
/// it is never left out, so it is found by the search and the user sees where it is. `size_slider` is the size row's slider, built by
/// the caller (it needs the app's focus handles); without one the row shows the value.
pub(crate) fn page(p: &Palette, s: &Settings, size_slider: Option<AnyElement>, side_card: Option<AnyElement>, opacity_slider: Option<AnyElement>) -> Vec<AnyElement> {
    let shell_holds_dock = shell_holds_dock_on();
    let effective;
    let s = if shell_holds_dock && !s.dock_enabled {
        effective = Settings { dock_enabled: true, ..s.clone() };
        &effective
    } else {
        s
    };
    let mut out: Vec<AnyElement> = vec![div().pb_1().text_sm().text_color(p.text_secondary).child(intro()).into_any_element()];
    let mut size_slider = size_slider;
    let mut side_card = side_card;
    let mut opacity_slider = opacity_slider;
    // (the file as a table once for the page: every row's Modified bar compares its field with the default)
    let changes = Changes::of(s);
    // (the HyperTask add-on's row is drawn on its own page, `rows_of`)
    for (sec, rows) in grouped(&entries()).into_iter().filter(|(sec, _)| !matches!(sec, Section::HyperTask | Section::Keys)) {
        crate::settings_view::part_at(out.len(), sec.sub());
        // (a section whose first setting starts a group has the group's heading on top, not the section's as well)
        if !rows.first().is_some_and(|e| group_heading(e.field).is_some()) {
            out.push(section(p, sec.title()));
        }
        // (FAQ D2, "dock from glass to acrylic": the islands have no Acrylic of their own, the one bar has)
        if sec == Section::Glass {
            out.push(div().pb_1().text_sm().text_color(p.text_secondary).child(t!("Dock'un adaları cam ya da düz olur. Akrilik, tek çubuğun bir görünüşüdür: “Tek çubuğun görünüşü” içinde “Bulanık (Akrilik)” (Dock'un görünüşü).")).into_any_element());
        }
        let mut rows = rows.into_iter().peekable();
        while let Some(e) = rows.next() {
            // (both only change the thin dock: issue 3834's switch is shown with it, as the hover one is)
            if (e.field == "dock_keep_thin_on_hover" || e.field == "dock_thin_when_idle") && !s.dock_thin_when_maximized {
                continue;
            }
            if let Some(heading) = group_heading(e.field) {
                out.push(section(p, heading));
            }
            let slider = if matches!(e.control, Control::Size(..)) {
                size_slider.take()
            } else if matches!(e.control, Control::Opacity(..)) {
                opacity_slider.take()
            } else {
                None
            };
            out.push(row(p, s, &e, slider, shell_holds_dock, &changes));
            if e.field == "dock_size"
                && let Some(card) = side_card.take()
            {
                out.push(card);
            }
            // what the one switch brings, each part with its own switch mirrored from its home (design 1.3.1, 6.1, M28): where the
            // file holds a part off, its switch shows it off (the "Turn all on" line these replace)
            if e.field == "dock_enabled" {
                out.extend(takes_over(p, s, shell_holds_dock));
            }
            // the weather from the PC's position belongs with the weather city: its card (`dock/weather_card.rs`, a switch and Windows' own
            // permission, which an entry cannot show) follows that row directly instead of standing at the end of the page
            if e.field == "dock_weather_city" {
                out.extend(crate::dock::weather_card::cards(p, s));
            }
            // what our control centre shows: a list too, so a card of its own (`dock/cc_card.rs`) right under the switch that chooses
            // our control centre; inert while the Dock is off or Windows' own quick settings are chosen
            if e.field == "dock_own_control_centre" {
                let live = Needs::DockOn.met(s) && s.dock_own_control_centre;
                out.push(crate::dock::cc_card::card(p, s, live).into_any_element());
            }
            // which rows that menu has: a list too, so a card of its own (`dock/menu_card.rs`) right under the menu's switch; inert while
            // the Dock or the menu is off
            if e.field == "dock_app_menu" {
                let live = Needs::DockOn.met(s) && s.dock_app_menu;
                out.push(crate::dock::menu_card::card(p, s, live).into_any_element());
            }
            // the right island's own buttons, their order and which are shown: a list, so a card of its own (`dock/status_card.rs`) at
            // the end of the right island's section; dimmed and inert with its line while the Dock is off, like the entries
            // (the last entry of the section: the language at the caret, after the clock's seconds)
            if e.field == "dock_language_hint" {
                let live = Needs::DockOn.met(s);
                out.push(crate::dock::status_card::card(p, s, live).when(!live, |d| d.child(reason_line(p, Needs::DockOn))).into_any_element());
            }
        }
    }
    out
}

/// The rows of one section drawn by another page than the Dock's (the HyperTask add-on's page draws `Section::HyperTask`): the same
/// rows as on the Dock's pages, Modified bar, … menu and the line with Turn on while the Dock is off included, so that no page but this
/// table's code draws a Dock setting (design 5.1 M16).
pub(crate) fn rows_of(p: &Palette, s: &Settings, sec: Section) -> Vec<AnyElement> {
    let held = shell_holds_dock_on();
    let changes = Changes::of(s);
    entries().iter().filter(|e| e.section == sec).map(|e| row(p, s, e, None, held, &changes)).collect()
}

/// Whether a running Dock draws HyperGlass with these settings (its islands are glass): what the Glass page asks before it dims the
/// HyperGlass sliders, which the Dock reads too. Here so that the Dock's fields are read by this table's code alone.
pub(crate) fn draws_glass(s: &Settings) -> bool {
    Needs::Glass.met(s)
}

/// The shell session does not change before sign-out. Cache the answer so drawing Settings does not scan processes each time.
/// (Shortcuts everywhere asks it too: its two shell-only keys are dimmed outside shell mode, M33.)
pub(crate) fn shell_holds_dock_on() -> bool {
    static HELD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HELD.get_or_init(crate::dock::control::shell_session_owns_the_dock)
}

fn row_state(e: &Entry, s: &Settings, shell_holds_dock: bool) -> RowState {
    if shell_holds_dock && e.field == "dock_enabled" { RowState::Inert } else { e.state(s) }
}

fn row(p: &Palette, s: &Settings, e: &Entry, slider: Option<AnyElement>, shell_holds_dock: bool, changes: &Changes) -> AnyElement {
    let state = row_state(e, s, shell_holds_dock);
    let desc: Option<String> = match e.control {
        Control::City(get, _) => Some(city_line(get(s))),
        Control::Apps(get, _) => Some(get(s).trim().to_string()).filter(|v| !v.is_empty()),
        Control::Calendar(get, _) => {
            let feeds = crate::dock::cal_feed::parse_urls(get(s)).len();
            Some(if feeds == 0 {
                t!("Ayarlanmadı: takvimde etkinlik gösterilmez").to_string()
            } else if feeds == 1 {
                t!("Ayarlandı: etkinlikleri saatin panelinde").to_string()
            } else {
                t!("Ayarlandı: {n} takvim, etkinlikleri saatin panelinde").replace("{n}", &feeds.to_string())
            })
        }
        Control::StartIcon(get, _) => {
            let p = get(s).trim();
            if p.is_empty() {
                e.desc.map(str::to_string)
            } else {
                let name = std::path::Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or(p);
                Some(format!("{name} ({p})"))
            }
        }
        _ => both_on_line(e, s).or_else(|| e.desc.map(str::to_string)),
    };
    let is_slider = matches!(e.control, Control::Size(..) | Control::Opacity(..));
    // (choices drawn as cards under the row's words instead of a list at its right, design 4.7; only the body differs: the row's tail
    // below, the line that says the Dock is off with its Turn on above all, stays the same for these rows, design 4.5)
    let body = if let (Some(preview), Control::Pick(get, set, choices)) = (card_preview(e), e.control) {
        let body = v_flex()
            .w_full()
            .child(card_body(p, e.icon, e.title.into(), desc.map(Into::into), None))
            .child(crate::settings_cards::pick_cards(e.id, p, get(s), choices(), preview, state != RowState::Inert, row_fields(e), set));
        dimmed(body, state)
    } else {
        let control = match slider {
            Some(slider) if is_slider && state != RowState::Inert => slider,
            // (the slider without its widget, as in a test, shows the value)
            _ if state == RowState::Inert || is_slider => inert_control(p, s, e),
            _ => live_control(p, s, e),
        };
        // (the card notes its title and description for the Settings search, usable or not)
        let body = card_body(p, e.icon, e.title.into(), desc.map(Into::into), Some(control));
        // (the opacity is the card's own: it reaches the icon, the texts and the control)
        dimmed(body, state)
    };
    let held = shell_holds_dock && e.field == "dock_enabled";
    let menu = row_menu(e, held);
    let changed = changes.any(&menu.fields);
    card_for(p, menu, changed, body)
        // (tokume_, Discord 2026-12-07: switched on to make a 4K screen's dock bigger, which is the size slider's job)
        .when(e.id == "dock-side-tall", |d| d.child(note_line(p, t!("Dock'un tamamını büyütmek için Dock boyutu'nu kullanın."), false)))
        // (auto-hide alone does not keep maximized windows off the Dock's room, band_backdrop.rs; nothing in Settings said so plainly,
        // I2508: design 2.4)
        .when(e.field == "dock_reserve" && s.dock_autohide, |d| d.child(note_line(p, t!("Dock kendiliğinden gizlenirken pencereler yine altına girer; tek çubuk tarzı bunu yine de ister."), false)))
        // (with the Dock off that is the reason, whatever else the row needs; away from the Dock's own page, where its switch is not at
        // the top, the line has the button that turns it on: design 4.5)
        .when(state == RowState::Inert && !(shell_holds_dock && e.field == "dock_enabled"), |d| {
            let why = match e.needs {
                // (the two shell keys: outside shell mode that is the reason, with the Dock on or off)
                Needs::AsShell | Needs::AsShellNoHistory if !shell_holds_dock => Needs::AsShell,
                Needs::AsShellNoHistory => e.needs,
                need if s.dock_enabled => need,
                _ => Needs::DockOn,
            };
            if why == Needs::DockOn && e.section.sub() != crate::settings_nav::Sub::DockGeneral {
                let line = t!("Dock kapalı: bu ayar yalnızca Dock çalışırken işe yarar.");
                d.child(crate::settings_view::turn_on_line(p, SharedString::from(format!("{}-dock-on", e.id)), 50., line, t!("Şimdi aç"), |_, cx| settings::update(cx, |s| s.dock_enabled = true)))
            } else if let Some(fix) = why.fix() {
                // (a part that is off, or Windows' Start chosen: one press turns on what the row needs, design 4.5)
                d.child(crate::settings_view::turn_on_line(p, SharedString::from(format!("{}-need-on", e.id)), 50., why.reason(), t!("Şimdi aç"), move |window, cx| {
                    let was = cx.global::<Settings>().shell_win_key;
                    settings::update(cx, fix);
                    // (Win+S's Turn on can turn the Windows key on: asked as its switch asks, design 4.9)
                    crate::settings_risky::ask_if_win_key_turned_on(was, window, cx);
                }))
            } else {
                d.child(reason_line(p, why))
            }
        })
        .when(shell_holds_dock && e.field == "dock_enabled", |d| {
            d.child(note_line(p, t!("rustyfiles bu oturumda Windows kabuğu. Dock açık kalır, çünkü kapatılırsa görev çubuğu kalmaz. Explorer'a dönmek için kabuk modunu kapatıp yeniden oturum açın."), false))
        })
        // under the one switch: what the risky parts do and how they end, then a part that could not start (the others go on)
        // (the two long notes wait behind "How it works": always open, they made the first card three paragraphs long, the user,
        // 2026-12-06. A part that could not start is always shown.)
        .when(e.field == "dock_enabled", |d| {
            let faults = if s.dock_enabled { parts::failure_lines(&parts_status::cached()) } else { Vec::new() };
            let open = HOW_OPEN.load(std::sync::atomic::Ordering::Relaxed);
            d.child(
                h_flex()
                    .id("dock-how")
                    .ml(px(50.))
                    .mb_3()
                    .gap_1()
                    .items_center()
                    .text_xs()
                    .text_color(p.accent)
                    .cursor_pointer()
                    .child(t!("Nasıl çalışır?"))
                    .child(Icon::new(if open { L::ChevronUp } else { L::ChevronDown }).size(icon::XS))
                    .on_click(|_, window, _| {
                        HOW_OPEN.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
                        window.refresh();
                    }),
            )
            .when(open, |d| d.child(note_line(p, parts::keyboard_warning(), false)).child(note_line(p, parts::taskbar_warning(), false)))
            .children(faults.into_iter().map(|line| note_line(p, line, true)))
        })
        .into_any_element()
}

/// What the row's … menu and Modified bar know of an entry (design 4.3, step M9): its one field, where it is, its default in words,
/// and its reset through its own setter. `held`: the Dock switch while rustyfiles is the shell, which nothing here may turn off.
fn row_menu(e: &Entry, held: bool) -> RowMenu {
    // (every part as the page shows it: the title is translated already, see `RowMenu::path`)
    let mut path = vec![t!("Ayarlar")];
    path.extend(crate::settings_view::path_sources(e.section.sub()).into_iter().map(crate::i18n::t));
    path.push(e.title);
    let entry = *e;
    RowMenu {
        id: e.id,
        // (the style is read from two fields, `style_of`: "one bar while maximized" is the backdrop's field alone, design F4; the
        // merged choices read two each)
        fields: row_fields(e),
        path,
        default: value_words(e, &Settings::default()),
        reset: (!held).then(|| std::rc::Rc::new(move |s: &mut Settings| reset_entry(&entry, s)) as std::rc::Rc<dyn Fn(&mut Settings)>),
    }
}

/// The Dock's rows that differ from their defaults in `s`, in the page's order, for the page reset's list
/// (`settings_spec::reset_lines`): each row's title, its value now and its default in words (where a word says them), and its fields.
/// A row whose fields an earlier row has listed already is left out: the style's row holds the maximized backdrop's field too
/// (`row_menu`), and that one change gave two lines until the two rows become one (M16).
pub(crate) fn changed_rows(s: &Settings) -> Vec<(&'static str, Option<String>, Option<String>, Vec<&'static str>)> {
    let changes = Changes::of(s);
    let d = Settings::default();
    let mut listed: Vec<&'static str> = Vec::new();
    let mut out = Vec::new();
    for e in &entries() {
        let fields = row_menu(e, false).fields;
        if !changes.any(&fields) || fields.iter().all(|f| listed.contains(f)) {
            continue;
        }
        listed.extend(fields.iter().copied());
        out.push((e.title, value_words(e, s), value_words(e, &d), fields));
    }
    out
}

/// An entry's value in words as its control shows it ("Kapalı", "Üç ada", "%100"); `None` for a text, which a word cannot say.
fn value_words(e: &Entry, s: &Settings) -> Option<String> {
    fn label_of<T: PartialEq>(choices: Vec<(T, String)>, v: T) -> Option<String> {
        choices.into_iter().find(|(c, _)| *c == v).map(|(_, l)| l)
    }
    match e.control {
        Control::Switch(get, _) => Some(if get(s) { t!("Açık") } else { t!("Kapalı") }.to_string()),
        Control::Size(get, _) => Some(get(s).percent_text(crate::i18n::is_tr())),
        Control::Opacity(get, _) => Some(format!("{}%", displayed_opacity_of(s, get(s)))),
        Control::Magnify(get, _) => label_of(magnify_choices(), get(s)),
        Control::MaximizedBackdrop(get, _) => label_of(maximized_backdrop_choices(), get(s)),
        Control::Pick(get, _, choices) => label_of(choices(), get(s)),
        Control::AppsWhere(get, _) => label_of(apps_where_choices(), get(s)),
        Control::Search(get, _) => label_of(search_choices(), get(s)),
        Control::Color(get, _) => Some(rf_win::accent::parse_hex(get(s)).map_or_else(|| t!("Varsayılan").to_string(), rf_win::accent::to_hex)),
        Control::City(..) | Control::Apps(..) | Control::Calendar(..) | Control::StartIcon(..) => None,
    }
}

/// `s` with the Dock's row of `field` back at its default through the row's own setter, as its … menu's reset does (`None`: no
/// row of the Dock writes it). The row whose own field it is first; else the merged row that holds it (the taskbar layout's second
/// switch). For the Changed view (M29).
pub(crate) fn reset_field(s: &Settings, field: &str) -> Option<Settings> {
    let all = entries();
    let e = all.iter().find(|e| e.field == field).or_else(|| all.iter().find(|e| row_fields(e).contains(&field)))?;
    let mut back = s.clone();
    reset_entry(e, &mut back);
    Some(back)
}

/// The value in words of the Dock's row of `field` (`None`: no row of the Dock; `Some(None)`: a text, which a word cannot say).
pub(crate) fn words_of(field: &str, s: &Settings) -> Option<Option<String>> {
    entries().iter().find(|e| e.field == field).map(|e| value_words(e, s))
}

/// Puts an entry back to its default through its own control's setter, as a pick of the default in the control would (the style's
/// setter keeps the backdrop it needs; the maximized backdrop's refuses Off while one bar is always on, and the menu then offers no
/// reset).
fn reset_entry(e: &Entry, s: &mut Settings) {
    let d = Settings::default();
    match e.control {
        Control::Switch(get, set) => set(s, get(&d)),
        Control::Size(get, set) => set(s, get(&d)),
        Control::Opacity(get, set) => set(s, get(&d)),
        Control::Magnify(get, set) => set(s, get(&d)),
        Control::MaximizedBackdrop(get, _) => s.set_dock_maximized_backdrop(get(&d)),
        Control::Pick(get, set, _) => set(s, get(&d)),
        Control::AppsWhere(get, set) => set(s, get(&d)),
        Control::Search(get, set) => set(s, get(&d)),
        Control::City(get, set) | Control::Apps(get, set) | Control::Calendar(get, set) | Control::Color(get, set) | Control::StartIcon(get, set) => {
            set(s, get(&d).to_string())
        }
    }
}

/// The fields of what the Dock takes over, in the design's order (1.3.1): Windows' taskbar, the Windows key, Alt+Tab, the tray
/// icons, the volume keys, the desktop. Each has its home on the page of what it replaces (`Part::field`).
pub(crate) const TAKES_OVER: [&str; 6] = ["shell_hide_taskbar", "shell_win_key", "shell_own_switcher", "shell_tray_host", "shell_volume_keys", "shell_desktop_cover"];

/// "What the Dock takes over" under the one switch (design 1.3.1, decided 6.1, M28): a mirror of each part's switch, written through
/// the home's own setter, with a chevron to its home. One of the three places a setting may be drawn twice (design 1.0, 6.10); the
/// rows are plain elements, so the search finds each part at its home only.
fn takes_over(p: &Palette, s: &Settings, shell_holds_dock: bool) -> Vec<AnyElement> {
    let rows: Vec<AnyElement> = TAKES_OVER
        .iter()
        .enumerate()
        .filter_map(|(i, &field)| {
            let (sub, title) = crate::settings_view::row_of_id(field)?;
            let title = title?;
            let control = if field == "shell_desktop_cover" {
                // (the desktop's home is the Desktop page's hero; it needs the Dock like the rest, and the shell holds it on)
                let (on, set) = crate::desktop_page::switch_of(s, field)?;
                if s.dock_enabled && !shell_holds_dock {
                    crate::settings_view::switch("dock-takes-desktop", p, on, move |_, cx| settings::update(cx, |s| set(s, !on)))
                } else {
                    dimmed(div().child(inert_switch("dock-takes-desktop", p, on)), RowState::Inert).into_any_element()
                }
            } else {
                mirror(p, s, field)?.0
            };
            Some(
                h_flex()
                    .min_h(px(48.))
                    .pl_4()
                    .pr_2()
                    .gap_3()
                    .items_center()
                    .when(i > 0, |d| d.border_t_1().border_color(p.border))
                    .child(div().flex_1().min_w_0().text_sm().whitespace_normal().child(title.clone()))
                    .child(div().flex_shrink_0().child(control))
                    .child(crate::settings_overview::go_button(p, ("dock-takes-go", i), sub, Some(title)))
                    .into_any_element(),
            )
        })
        .collect();
    vec![section(p, t!("Dock'un devraldıkları")), shell(p).children(rows).into_any_element()]
}

/// A small line under a card's text (aligned with it: past the icon).
/// Whether the Dock switch's "How it works" notes are open (closed at every start).
static HOW_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn apps_where_choices() -> Vec<(DockAppsWhere, String)> {
    vec![(DockAppsWhere::All, t!("Her ekranda hepsi").into()), (DockAppsWhere::Window, t!("Pencerenin olduğu ekranda").into()), (DockAppsWhere::Main, t!("Ana ekranda hepsi, diğerlerinde pencereninki").into())]
}

fn search_choices() -> Vec<(crate::settings::DockSearch, String)> {
    use crate::settings::DockSearch;
    vec![(DockSearch::Field, t!("Arama kutusu").into()), (DockSearch::Icon, t!("Yalnızca simge").into()), (DockSearch::Hidden, t!("Gizle").into())]
}

/// In tenths of a second (`Settings::dock_autohide_delay`).
fn autohide_delay_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Hemen").into()), (3, "300 ms".into()), (6, "600 ms".into()), (9, "900 ms".into()), (15, "1500 ms".into())]
}

/// Percent of the usual speed (`Settings::dock_animation_speed`).
fn animation_speed_choices() -> Vec<(u8, String)> {
    vec![(35, t!("Çok yavaş").into()), (50, t!("Yavaş").into()), (75, t!("Biraz yavaş").into()), (100, t!("Normal").into()), (150, t!("Hızlı").into()), (200, t!("Çok hızlı").into())]
}

/// In logical px (`Settings::dock_left_centre_space`): from the least gap between two islands to the default, which keeps the whole
/// room for the icons to grow (issue 971).
fn left_centre_space_choices() -> Vec<(u8, String)> {
    let default = rf_win::dock::layout::LEFT_CENTRE_SPACE as u8;
    let mut v: Vec<(u8, String)> = [8u8, 12, 16, 20, 24, 32].into_iter().map(|n| (n, format!("{n} px"))).collect();
    v.push((default, format!("{default} px ({})", t!("Varsayılan"))));
    v
}

/// Percent of the Start panel's usual size; one step is one column of tiles (`rf_win::dock::startpage::SIZE_CHOICES`).
fn start_size_choices() -> Vec<(u8, String)> {
    rf_win::dock::startpage::SIZE_CHOICES.into_iter().map(|n| (n, if n == 100 { format!("{n} % ({})", t!("Varsayılan")) } else { format!("{n} %") })).collect()
}

fn window_title_size_choices() -> Vec<(u8, String)> {
    let default = crate::settings::DOCK_WINDOW_TITLE_SIZE;
    (10u8..=16).map(|n| (n, if n == default { format!("{n} px ({})", t!("Varsayılan")) } else { format!("{n} px") })).collect()
}

/// How far a notch of the wheel turns a volume on the dock (`Settings::dock_scroll_volume_step`; 0 keeps each volume's own step).
fn volume_step_choices() -> Vec<(u8, String)> {
    std::iter::once((0, t!("Varsayılan").into())).chain([1, 2, 5, 10].map(|p| (p, format!("{p} %")))).collect()
}

fn preview_choices() -> Vec<(u8, String)> {
    vec![(80, t!("Küçük").into()), (100, t!("Orta boy").into()), (130, t!("Büyük").into()), (160, t!("Çok büyük").into())]
}

/// What the style's dropdown writes: one bar while the backdrop is off also picks the merged glass, so the bar shows at once (the
/// entry's own setter writes the field alone, which ties the entry to it in the tests).
/// The Dock's style from the two fields that make it: 0 separate islands, 1 one bar while a window is maximized (the backdrop on),
/// 2 always one bar (`dock_backdrop_always`). People who picked "Separate islands" after trying one bar kept the backdrop that one
/// bar had turned on, and saw one bar again at every maximized window ("I set separate but it shows one dock"): the style shows that
/// case as its own choice now, and "Separate islands" turns the backdrop off.
fn style_of(s: &Settings) -> u8 {
    if s.dock_backdrop_always {
        2
    } else if s.dock_maximized_backdrop.is_on() {
        1
    } else {
        0
    }
}

fn set_style(s: &mut Settings, v: u8) {
    match v {
        0 => {
            s.set_dock_backdrop_always(false);
            s.dock_maximized_backdrop = DockMaximizedBackdrop::Off;
        }
        1 => {
            s.set_dock_backdrop_always(false);
            if !s.dock_maximized_backdrop.is_on() {
                s.dock_maximized_backdrop = DockMaximizedBackdrop::MergeBar;
            }
            needs_for_one_bar(s);
        }
        _ => {
            s.set_dock_backdrop_always(true);
            needs_for_one_bar(s);
        }
    }
}

/// One bar is only drawn while windows stop above the Dock (`band_backdrop::wanted`). Picking it with that set the other way showed
/// nothing at all and nothing said why. Auto hide may stay on. The bar stands while the Dock is up and hides with it (issue 2508).
fn needs_for_one_bar(s: &mut Settings) {
    s.dock_reserve = true;
}

/// The Dock's three styles, as [`style_of`] numbers them.
fn style_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Üç ada").into()), (1, t!("Pencere büyükken tek çubuk").into()), (2, t!("Her zaman tek çubuk").into())]
}

/// The rows that read and write more than their entry's own field (design 4.7: the Dock style, "one row, two controls"; and the
/// merged choices over the switches that fought): the entry's field, then the others.
const MERGED: &[(&str, &[&str])] = &[
    ("dock_backdrop_always", &["dock_maximized_backdrop"]),
    ("dock_apps_left", &["dock_left_centre"]),
    ("dock_scroll_volume", &["dock_scroll_volume_overall"]),
];

/// The fields of an entry's row: what its Modified bar, its reset and the page reset's line look at.
pub(crate) fn row_fields(e: &Entry) -> Vec<&'static str> {
    let mut out = vec![e.field];
    if let Some((_, more)) = MERGED.iter().find(|(f, _)| *f == e.field) {
        out.extend(more.iter().copied());
    }
    out
}

/// The merged row whose change a change of `field` is, and all that row's fields (`None`: the field is a row of its own): its main
/// field, or one of its other fields that has no row of its own (the style's maximized backdrop has one). "Recently changed" keeps
/// such a change as one change of that row with the old values of all its fields, so that its Undo puts the choice back whole: the
/// layout's 0 to 1 changes `dock_left_centre` alone, which has no row, and an Undo of the scroll choice that put back one of its two
/// switches would leave the other on (design 4.6, 4.7).
pub(crate) fn merged_row_of(field: &str) -> Option<(&'static str, Vec<&'static str>)> {
    let (main, more) = MERGED.iter().find(|(f, more)| *f == field || more.contains(&field))?;
    if *main != field && entries().iter().any(|e| e.field == field) {
        return None;
    }
    let mut out = vec![*main];
    out.extend(more.iter().copied());
    Some((*main, out))
}

/// The taskbar layout from its two switches, as the Dock reads them (`dock/control.rs`: the apps at the left win): 0 Start at the
/// left and the apps in the middle, 1 Start and search in the middle (Windows 11), 2 everything at the left (Windows 10).
pub(crate) fn taskbar_layout_of(s: &Settings) -> u8 {
    if s.dock_apps_left {
        2
    } else if s.dock_left_centre {
        1
    } else {
        0
    }
}

pub(crate) fn set_taskbar_layout(s: &mut Settings, v: u8) {
    s.dock_apps_left = v == 2;
    s.dock_left_centre = v == 1;
}

fn taskbar_layout_choices() -> Vec<(u8, String)> {
    vec![
        (0, t!("Başlat solda, uygulamalar ortada").into()),
        (1, t!("Başlat ve arama ortada (Windows 11 gibi)").into()),
        (2, t!("Her şey solda (Windows 10 gibi)").into()),
    ]
}

/// What the wheel over an app's icon turns, from its two switches as the Dock reads them (`dock/middle.rs`: the overall volume
/// wins): 0 nothing, 1 the app's own volume, 2 the overall volume.
pub(crate) fn scroll_volume_of(s: &Settings) -> u8 {
    if s.dock_scroll_volume_overall {
        2
    } else if s.dock_scroll_volume {
        1
    } else {
        0
    }
}

pub(crate) fn set_scroll_volume(s: &mut Settings, v: u8) {
    s.dock_scroll_volume = v == 1;
    s.dock_scroll_volume_overall = v == 2;
}

fn scroll_volume_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Hiçbir şey").into()), (1, t!("Uygulamanın sesi").into()), (2, t!("Sistemin sesi").into())]
}

/// A file with both switches of a merged choice on matches no choice: the row shows the one that wins and says so (design 4.7).
fn both_on_line(e: &Entry, s: &Settings) -> Option<String> {
    let (both, wins) = match e.field {
        "dock_apps_left" => (s.dock_apps_left && s.dock_left_centre, t!("Her şey solda (Windows 10 gibi)")),
        "dock_scroll_volume" => (s.dock_scroll_volume && s.dock_scroll_volume_overall, t!("Sistemin sesi")),
        _ => (false, ""),
    };
    both.then(|| t!("Ayar dosyasında iki anahtar da açık: “{x}” geçerli. Bir seçim yapınca düzelir.").replace("{x}", wins))
}

/// The rows whose choices are cards with a preview (design 4.7): the Dock style, its position, the taskbar layout.
fn card_preview(e: &Entry) -> Option<fn(&Palette, u8) -> AnyElement> {
    match e.field {
        "dock_backdrop_always" => Some(crate::settings_cards::dock_style_preview),
        "dock_position" => Some(crate::settings_cards::position_preview),
        "dock_apps_left" => Some(crate::settings_cards::taskbar_preview),
        _ => None,
    }
}

/// The wait before an auto-hidden dock comes up, in tens of milliseconds (`Settings::dock_reveal_delay`).
fn reveal_delay_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Hemen").into()), (15, "150 ms".into()), (30, "300 ms".into()), (50, "500 ms".into())]
}

/// The edges the Dock stands at, as the position entry numbers them.
fn position_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Altta").into()), (1, t!("Sağda").into())]
}

fn edge_gap_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Kenara bitişik").into()), (2, "2 px".into()), (4, t!("Varsayılan").into()), (8, "8 px".into()), (12, "12 px".into()), (16, "16 px".into())]
}

fn radius_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Köşeli").into()), (8, t!("Az yuvarlak").into()), (16, t!("Yuvarlak").into()), (24, t!("Varsayılan").into()), (32, t!("Çok yuvarlak").into())]
}

fn magnify_choices() -> Vec<(DockMagnify, String)> {
    vec![(DockMagnify::Off, t!("Kapalı").into()), (DockMagnify::Highlight, t!("Yalnızca vurgu").into()), (DockMagnify::Subtle, t!("Hafif").into()), (DockMagnify::Full, t!("Tam").into())]
}

fn maximized_backdrop_choices() -> Vec<(DockMaximizedBackdrop, String)> {
    vec![
        (DockMaximizedBackdrop::Off, t!("Kapalı").into()),
        (DockMaximizedBackdrop::MergeBar, t!("Birleşik cam").into()),
        (DockMaximizedBackdrop::Blur, t!("Bulanık (Akrilik)").into()),
        (DockMaximizedBackdrop::Solid, t!("Düz").into()),
    ]
}

/// The working control of an entry.
fn live_control(p: &Palette, s: &Settings, e: &Entry) -> AnyElement {
    match e.control {
        // (turned on, the Windows key opens our Start only: if it then does not come, the key opens nothing, so the change is undone
        // by itself unless kept, design 4.9, M30; the mirrors under the Dock switch draw this same control)
        Control::Switch(get, set) if e.field == "shell_win_key" => {
            let on = get(s);
            let title = e.title;
            crate::settings_view::switch(e.id, p, on, move |window, cx| {
                settings::update(cx, |s| set(s, !on));
                if !on {
                    crate::settings_risky::ask(title, move |cx| settings::update(cx, |s| set(s, false)), window, cx);
                }
            })
        }
        Control::Switch(get, set) => {
            sw(e.id, p, get(s), set)
        }
        // (the slider is built by the caller and handed to `page`; with none the row shows the value)
        Control::Size(..) | Control::Opacity(..) => inert_control(p, s, e),
        Control::Magnify(get, set) => dropdown(e.id, p, get(s), magnify_choices(), set),
        Control::MaximizedBackdrop(get, _) => {
            let always = s.dock_backdrop_always;
            dropdown_with_disabled(
                e.id,
                p,
                get(s),
                maximized_backdrop_choices(),
                move |v| !v.allowed_when_always(always),
                Settings::set_dock_maximized_backdrop,
            )
        }
        Control::Pick(get, set, choices) => {
            dropdown(e.id, p, get(s), choices(), set)
        }
        Control::AppsWhere(get, set) => dropdown(e.id, p, get(s), apps_where_choices(), set),
        Control::Search(get, set) => dropdown(e.id, p, get(s), search_choices(), set),
        Control::Color(get, set) => color_picker(p, get(s), set),
        Control::City(get, set) => text_editor(
            e.id,
            p,
            get(s),
            set,
            "dock-city-clear",
            t!("Hava durumu şehri"),
            Some(t!("Dock'un sol adasında sıcaklık gösterilir (Open-Meteo). Boş bırakırsanız hava durumu gösterilmez ve ağa hiç istek gitmez.").to_string()),
            t!("Şehir adı, örneğin: Erzincan").to_string(),
            false,
        ),
        // (the window is titled with the row's own title, which holds the example: the list needs no text of its own)
        Control::Apps(get, set) => {
            // (two rows use this control: each has a clear button and an example of its own)
            let (clear_id, example) = if e.id == "dock-fullscreen-ignored-apps" { ("dock-fullscreen-ignored-apps-clear", "FL64.exe, Lightshot.exe") } else { ("dock-ignored-apps-clear", "chrome.exe, Spotify") };
            text_editor(e.id, p, get(s), set, clear_id, e.title, None, example.to_string(), false)
        }
        Control::Calendar(get, set) => text_editor(
            e.id,
            p,
            get(s),
            set,
            "dock-calendar-clear",
            e.title,
            Some(format!("{}\n\n{}", t!("Google Takvim'de: takvimin ayarları › \"iCal biçimindeki gizli adres\". Outlook ve Apple takvimlerinin yayımlanmış bağlantıları da olur. Etkinlikler yalnızca okunur, oturum açılmaz; adres bu bilgisayarda kalır. Birden fazla takvim için her satıra bir adres yazın; etkinlikler aynı panelde birleştirilir."), t!("Bir takvimin rengini seçmek için adresinden sonra bir boşluk bırakıp rengi yazın, örneğin: #30D158"))),
            "https://calendar.google.com/calendar/ical/…/basic.ics".to_string(),
            true,
        ),
        Control::StartIcon(get, set) => {
            let has = !get(s).trim().is_empty();
            h_flex()
                .gap_2()
                .child(button(e.id, p, t!("Gözat"), move |_, cx| pick_start_icon(cx, set)))
                .children(has.then(|| button("dock-start-icon-reset", p, t!("Sıfırla"), move |_, cx| settings::update(cx, |s| set(s, String::new())))))
                .into_any_element()
        }
    }
}

/// A colour setting: the look's own ("Varsayılan"), white or one of the accent colours, or any colour written as #RRGGBB, checked
/// as the accent colour is (`settings_view::accent_card`).
fn color_picker(p: &Palette, current: &str, set: fn(&mut Settings, String)) -> AnyElement {
    let chosen = rf_win::accent::parse_hex(current);
    let mut swatches = h_flex().flex_shrink_0().gap_2().items_center();
    for (i, c) in std::iter::once(0xFFFFFF).chain(crate::settings_view::ACCENT_CHOICES).enumerate() {
        swatches = swatches.child(
            div()
                .id(("dock-text-color-choice", i))
                .size(px(24.))
                .rounded_full()
                .bg(gpui::rgb(c))
                .border_2()
                // (a thin ring around the others too: the white one would not show on a light page)
                .border_color(if chosen == Some(c) { p.accent } else { p.border })
                .cursor_pointer()
                .on_click(move |_, _, cx| settings::update(cx, move |s| set(s, rf_win::accent::to_hex(c)))),
        );
    }
    let shown = current.trim().to_string();
    h_flex()
        .flex_wrap()
        .gap_2()
        .items_center()
        .justify_end()
        .children(chosen.is_some().then(|| button("dock-text-color-default", p, t!("Varsayılan"), move |_, cx| settings::update(cx, move |s| set(s, String::new())))))
        .child(swatches)
        .child(button("dock-text-color-own", p, t!("Kendi rengim…"), move |window, cx| {
            crate::prompt::show(
                t!("Yazı rengi"),
                Some(t!("Rengi #RRGGBB biçiminde yazın, örneğin #F7630C.").to_string()),
                Some((shown.clone(), "#FFFFFF".to_string())),
                vec![
                    crate::prompt::Button::new(t!("Kaydet"), crate::prompt::Kind::Primary, move |text, _, cx| {
                        let color = crate::settings_view::accent_answer(&text.unwrap_or_default())?;
                        settings::update(cx, move |s| set(s, color));
                        Ok(())
                    }),
                    crate::prompt::Button::cancel(),
                ],
                window,
                cx,
            );
        }))
        .into_any_element()
}

fn pick_start_icon(cx: &mut App, set: fn(&mut Settings, String)) {
    let (tx, rx) = futures::channel::oneshot::channel::<Option<std::path::PathBuf>>();
    let title = t!("Başlat düğmesi simgesi").to_string();
    let filter_label = t!("Simge dosyaları").to_string();
    rf_win::sta::run(move |owner| {
        use rf_win::dialogs::{Pick, pick};
        let filters = [(filter_label.as_str(), "*.png;*.apng;*.svg;*.ico;*.jpg;*.jpeg;*.webp;*.bmp;*.gif")];
        let r = pick(owner, &title, Pick::File { filters: &filters });
        let _ = tx.send(r);
    });
    cx.spawn(async move |cx| {
        let Ok(Some(path)) = rx.await else { return };
        let _ = cx.update(|cx| settings::update(cx, |s| set(s, path.display().to_string())));
    })
    .detach();
}

/// A text setting asked for in a window of its own: the button opens the window with the current text, "Kaydet" writes the text
/// through `set`, and "Temizle" (shown while there is a text) empties the setting. `clear_id` is the clear button's element id.
#[allow(clippy::too_many_arguments)]
fn text_editor(
    id: &'static str,
    p: &Palette,
    current: &str,
    set: fn(&mut Settings, String),
    clear_id: &'static str,
    title: &'static str,
    message: Option<String>,
    hint: String,
    multiline: bool,
) -> AnyElement {
    let current = current.trim().to_string();
    h_flex()
        .gap_2()
        .child(button(id, p, t!("Değiştir…"), {
            let current = current.clone();
            move |window, cx| {
                let ok = crate::prompt::Button::new(t!("Kaydet"), crate::prompt::Kind::Primary, move |text, _, cx| {
                    let text = text.unwrap_or_default().trim().to_string();
                    settings::update(cx, |s| set(s, text));
                    Ok(())
                });
                let buttons = vec![ok, crate::prompt::Button::cancel()];
                let input = Some((current.clone(), hint.clone()));
                if multiline {
                    crate::prompt::show_multiline(title, message.clone(), input, buttons, window, cx);
                } else {
                    crate::prompt::show(title, message.clone(), input, buttons, window, cx);
                }
            }
        }))
        .children((!current.is_empty()).then(|| button(clear_id, p, t!("Temizle"), move |_, cx| settings::update(cx, |s| set(s, String::new())))))
        .into_any_element()
}

/// An entry's control and its value in words, drawn away from its row: the Overview's tiles and feature chips, one of the three
/// places that may mirror a setting (design 1.0, 4.10, M26). The same control as the row's, live or inert by the row's own state,
/// so the mirror writes the field exactly as the home does. `None` for a field that is no entry of this table.
pub(crate) fn mirror(p: &Palette, s: &Settings, field: &str) -> Option<(AnyElement, Option<String>)> {
    let e = entries().into_iter().find(|e| e.field == field)?;
    let state = row_state(&e, s, shell_holds_dock_on());
    // (a slider needs the widget its page builds: the value stands in for it)
    let control = if state == RowState::Inert || matches!(e.control, Control::Size(..) | Control::Opacity(..)) { inert_control(p, s, &e) } else { live_control(p, s, &e) };
    Some((dimmed(div().child(control), state).into_any_element(), value_words(&e, s)))
}

/// A switch entry's own setter and whether it can be used now (not held on by the shell, its needs met): the Overview's feature
/// chips turn the hero switches on and off through it (design 4.10).
pub(crate) fn switch_of(s: &Settings, field: &str) -> Option<(bool, bool, fn(&mut Settings, bool))> {
    let e = entries().into_iter().find(|e| e.field == field)?;
    let Control::Switch(get, set) = e.control else { return None };
    Some((get(s), row_state(&e, s, shell_holds_dock_on()) == RowState::Live, set))
}

/// What stands where the control would be while the dock is off: the current value, with nothing to click.
fn inert_control(p: &Palette, s: &Settings, e: &Entry) -> AnyElement {
    let label = |text: String| inert_value(p, text);
    match e.control {
        Control::Switch(get, _) => inert_switch(e.id, p, get(s)),
        Control::Size(get, _) => label(get(s).percent_text(crate::i18n::is_tr())),
        Control::Opacity(get, _) => label(format!("{}%", displayed_opacity_of(s, get(s)))),
        Control::Magnify(get, _) => label(magnify_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::MaximizedBackdrop(get, _) => label(maximized_backdrop_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::Pick(get, _, choices) => label(choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_else(|| get(s).to_string())),
        Control::AppsWhere(get, _) => label(apps_where_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::Search(get, _) => label(search_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::Color(get, _) => label(rf_win::accent::parse_hex(get(s)).map_or_else(|| t!("Varsayılan").to_string(), rf_win::accent::to_hex)),
        Control::City(..) | Control::Apps(..) | Control::Calendar(..) | Control::StartIcon(..) => v_flex().into_any_element(),
    }
}

/// For tests that compare texts: the interface language is one process-wide value and one test of `i18n` switches it for a few
/// milliseconds, so a test that reads the Turkish keys runs its body again when the language was not Turkish all the way through.
#[cfg(test)]
pub(crate) fn while_turkish(body: impl Fn()) {
    for _ in 0..400 {
        if crate::i18n::is_tr() {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&body));
            if crate::i18n::is_tr() {
                if let Err(e) = result {
                    std::panic::resume_unwind(e);
                }
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the interface language did not settle on Turkish");
}


/// How rustyfiles runs, in the English words of a bug report ("shell mode", "Dock beside Explorer", "file manager"). Here because the
/// Dock's switch is read on this page alone (see the test below); the bug form in Settings › About asks for it.
pub(crate) fn run_mode_words(s: &Settings) -> &'static str {
    match crate::shell::live::current() {
        Some(rf_win::shellhost::mode::ShellMode::Shell) => "shell mode",
        _ if s.dock_enabled => "Dock beside Explorer",
        _ => "file manager",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    // Explicit imports keep GPUI's test attribute from shadowing #[test].
    use super::{Control, Entry, Needs, RowState, Section, apps_where_choices, city_line, entries, group_heading, grouped, intro, magnify_choices, maximized_backdrop_choices, page, reset_entry, row_menu, row_state, search_choices, value_words, while_turkish};
    use crate::settings_spec::{Changes, changed_tip, path_words, reset_label};
    use crate::dock::parts::{self, Part};
    use crate::dock::size_pref::DockSizePref;
    use crate::settings::Settings;
    use crate::theme::Palette;

    #[test]
    fn ids_and_fields_are_unique() {
        let all = entries();
        let ids: HashSet<_> = all.iter().map(|e| e.id).collect();
        let fields: HashSet<_> = all.iter().map(|e| e.field).collect();
        assert_eq!(ids.len(), all.len(), "an element id is used twice");
        assert_eq!(fields.len(), all.len(), "a setting is on the page twice");
    }

    /// The `dock_*` and `shell_*` fields the settings struct has (the parts' own values too, since M28: five are rows here, the
    /// desktop's is the Desktop page's), read from its source, so a setting added later without a place on the page fails here
    /// instead of being lost again.
    fn struct_fields() -> HashSet<String> {
        include_str!("../../rf-settings/src/lib.rs")
            .lines()
            .filter_map(|l| {
                let rest = l.trim_start().strip_prefix("pub ")?;
                let name = rest.split(':').next()?.trim();
                // (`shell_submenu` is the context menu's "Show more options" switch, nothing to do with the shell host)
                // (the desktop's own value is the Desktop page's hero: `desktop_page.rs`)
                // (`dock_one_switch` is the marker that the one switch's migration ran: written by the program, never shown: `settings.rs`)
                // (`dock_hide_places` is the legacy combined switch migrated into `dock_hide_recycle_bin` and `dock_hide_downloads` on load: `settings.rs`)
                // (`dock_weather_location` is on this page too, drawn by a card of its own right after the weather city's row: `dock/weather_card.rs`,
                // added by `page` above; it shows Windows' own permission, which an entry cannot)
                // (`dock_status_order` and `dock_status_hidden` are on this page too: the list of the right island's own buttons, a card of
                // its own at the end of the right island's section, `dock/status_card.rs`, added by `page` above)
                // (`dock_cc_hidden` is on this page too: what our control centre shows, a card of its own: `dock/cc_card.rs`)
                // (`dock_app_menu_hidden` is on this page too: the rows of the icons' right-click menu, a card of its own: `dock/menu_card.rs`)
                // (`dock_side_*` and `dock_other_*` live in the two size cards right under `dock_size`: `dock/side_card.rs`)
                let own_cards = ["dock_weather_location", "dock_status_order", "dock_status_hidden", "dock_cc_hidden", "dock_app_menu_hidden", "dock_side_same", "dock_side_size", "dock_other_same", "dock_other_size"];
                // Clipboard history lives with Win+. in Shortcuts, including when the Dock is off
                if name == "shell_clip_panel" {
                    assert!(uses_field(include_str!("settings_view.rs"), name));
                    return None;
                }
                let ours = (name.starts_with("dock_") || name.starts_with("shell_")) && name != "shell_submenu" && name != Part::Desktop.field() && !own_cards.contains(&name) && name != "dock_one_switch" && name != "dock_hide_places";
                (ours && rest.contains(':') && !rest.contains('(')).then(|| name.to_string())
            })
            .collect()
    }

    /// Every `dock_*` / `shell_*` field has exactly one entry, whatever page hosts it (design 5.1 M15: the glass rows are drawn on
    /// Look and feel › Glass and transparency, from this same table).
    #[test]
    fn every_dock_setting_has_one_entry_whatever_page_hosts_it() {
        // (a merged choice's second switch is its row's, design 4.7: `row_fields`)
        let on_page: HashSet<String> = entries().iter().flat_map(|e| super::row_fields(e)).map(str::to_string).collect();
        let in_struct = struct_fields();
        assert!(in_struct.len() >= 12, "the source scan found too little: {in_struct:?}");
        let missing: Vec<_> = in_struct.difference(&on_page).collect();
        let unknown: Vec<_> = on_page.difference(&in_struct).collect();
        assert!(missing.is_empty(), "settings with no entry: {missing:?}");
        assert!(unknown.is_empty(), "entries for a setting that does not exist: {unknown:?}");
    }

    /// Guard 14 of the design (5.2) in its M28 form (decided 6.1): each part has exactly one home, on the page of what it replaces,
    /// and one mirror, under the Dock's switch, and its default is on (the one switch still brings everything).
    #[test]
    fn each_part_has_one_home_and_one_mirror_and_its_default_is_on() {
        use crate::settings_spec::{Page, place_of};
        let d = Settings::default();
        let dock: Vec<&str> = entries().iter().map(|e| e.field).collect();
        let desktop: Vec<&str> = crate::desktop_page::entries().iter().map(|e| e.field).collect();
        for p in Part::ALL {
            let f = p.field();
            let homes = dock.iter().filter(|x| **x == f).count() + desktop.iter().filter(|x| **x == f).count();
            assert_eq!(homes, 1, "{p:?} has {homes} homes");
            assert_eq!(super::TAKES_OVER.iter().filter(|x| **x == f).count(), 1, "{p:?} is mirrored once under the Dock switch");
            assert!(p.own_value(&d), "{p:?}: on by default");
            let want = match p {
                Part::Taskbar => Page::Dock,
                Part::WinKey => Page::DockStart,
                Part::Switcher => Page::DockAltTab,
                Part::TrayHost | Part::VolumeKeys => Page::DockTray,
                Part::Desktop => Page::DockDesktop,
            };
            assert_eq!(place_of(f).and_then(|pl| pl.page), Some(want), "{p:?} is not on the page of what it replaces");
            // (the home's switch writes the part's own value and nothing else)
            let Some((on, _, set)) = super::switch_of(&Settings { dock_enabled: true, ..d.clone() }, f).or_else(|| crate::desktop_page::switch_of(&d, f).map(|(on, set)| (on, true, set))) else { panic!("{p:?} has no switch") };
            assert!(on);
            let mut s = Settings { dock_enabled: true, ..Default::default() };
            set(&mut s, false);
            assert!(!p.own_value(&s) && !parts::runs(&s, p) && s.dock_enabled, "{p:?}");
        }
        assert_eq!(super::TAKES_OVER.len(), Part::ALL.len());
        // the Alt+Tab page's hero is its part: its rows need it, and Turn on brings it back
        let off = Settings { dock_enabled: true, shell_own_switcher: false, ..Default::default() };
        for e in entries().iter().filter(|e| e.section == Section::AltTab && e.field != "shell_own_switcher") {
            assert_eq!(e.state(&off), RowState::Inert, "{}", e.field);
            let mut fixed = off.clone();
            (e.needs.fix().expect("a Turn on"))(&mut fixed);
            assert_eq!(e.state(&fixed), RowState::Live, "{}", e.field);
        }
    }

    /// Design 5.2 #3 (F8): the Windows key's switch does nothing with Windows' Start chosen, so its row is inert then, with a Turn on
    /// that chooses ours.
    #[test]
    fn the_windows_key_row_is_inert_with_windows_start_chosen() {
        let e = entries().into_iter().find(|e| e.field == "shell_win_key").unwrap();
        let theirs = Settings { dock_enabled: true, dock_own_start: false, ..Default::default() };
        assert_eq!(e.state(&theirs), RowState::Inert);
        assert_eq!(e.state(&Settings { dock_enabled: true, ..Default::default() }), RowState::Live);
        let mut fixed = theirs.clone();
        (e.needs.fix().unwrap())(&mut fixed);
        assert!(fixed.dock_own_start);
        // Win+S and Win+Q are the Dock's only while the Windows key opens our Start (keylayer's `dock_keys`): their row is inert with
        // either off, and its Turn on turns both on (review of M28)
        let search = entries().into_iter().find(|e| e.field == "dock_win_search").unwrap();
        for off in [theirs.clone(), Settings { dock_enabled: true, shell_win_key: false, ..Default::default() }] {
            assert_eq!(search.state(&off), RowState::Inert);
            let mut fixed = off.clone();
            (search.needs.fix().unwrap())(&mut fixed);
            assert_eq!(search.state(&fixed), RowState::Live);
            #[cfg(windows)]
            assert!(crate::shell::keylayer::wanted(&fixed).0, "the key layer takes the Windows key then");
        }
        assert_eq!(search.state(&Settings { dock_enabled: true, ..Default::default() }), RowState::Live);
    }

    /// No page but this table's rows draws a `dock_*` setting or a part, wherever those rows are drawn.
    #[test]
    fn no_page_but_the_dock_rows_draws_a_dock_setting_or_a_part() {
        // the old block lived in settings_view.rs; nothing of it may come back there (or be drawn a second time), also not on the
        // Glass page, which draws the Dock's glass rows through `page` (M15)
        let other = include_str!("settings_view.rs");
        for e in entries() {
            assert!(!uses_field(other, e.field), "settings_view.rs still uses {}", e.field);
        }
        for p in Part::ALL {
            assert!(!uses_field(other, p.field()), "settings_view.rs still uses {}", p.field());
            // (the Masaüstü page draws the desktop's own switch, its hero)
            assert!(p == Part::Desktop || !uses_field(include_str!("desktop_page.rs"), p.field()), "desktop_page.rs still uses {}", p.field());
        }
    }

    /// Whether `src` reads or writes `.field` on any binding (`s.`, `st.`, `settings.`, `cx.global::<Settings>().`), not a longer name
    /// that only starts with it.
    fn uses_field(src: &str, field: &str) -> bool {
        let needle = format!(".{field}");
        src.match_indices(&needle).any(|(at, _)| !src[at + needle.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    }

    #[test]
    fn the_field_scan_sees_any_binding_name_and_not_longer_names() {
        assert!(uses_field("let on = s.dock_size;", "dock_size"));
        assert!(uses_field("if settings.dock_size == x {}", "dock_size"));
        assert!(uses_field("st.shell_win_key=true", "shell_win_key"));
        assert!(uses_field("cx.global::<Settings>().dock_reserve.clone()", "dock_reserve"));
        assert!(!uses_field("let on = s.dock_size_extra;", "dock_size"));
        assert!(!uses_field("dock_size without a dot", "dock_size"));
        assert!(!uses_field("s.dock_enabled_x + s.hdock_enabled", "dock_enabled"));
    }

    /// Guard 15 of the design (5.2) for the Dock's table: every entry is drawn on the page the placement puts it on (its section's
    /// page), so a row cannot drift to another page unnoticed (M16).
    #[test]
    fn every_entry_is_drawn_on_the_page_it_is_placed_on() {
        use crate::settings_spec::{Page, place_of};
        let page_of = |sec: Section| match sec {
            Section::Dock => Page::Dock,
            Section::Look => Page::DockLook,
            Section::Glass => Page::AppearanceGlass,
            Section::Start => Page::DockStart,
            Section::Apps => Page::DockApps,
            Section::AltTab => Page::DockAltTab,
            Section::HyperTask => Page::AddonHyperTask,
            Section::Keys => Page::ShortcutsGlobal,
            Section::Tray => Page::DockTray,
        };
        for e in entries() {
            assert_eq!(place_of(e.field).and_then(|p| p.page), Some(page_of(e.section)), "{} is drawn on {:?}", e.field, e.section);
            // (and the page's address opens the sub-page that draws that section)
            assert_eq!(crate::settings_nav::drawn_on(page_of(e.section)), e.section.sub(), "{:?}", e.section);
        }
    }

    /// The Glass section is the Glass page's (design 1.2.2): its rows are the entries placed there, and what the glass rows need is
    /// as the review found it (F5): the glass's tone waits for glass, the icons' shadow for the Dock alone (light glass also comes
    /// from the light theme).
    #[test]
    fn the_glass_rows_are_the_glass_pages_and_need_what_they_do() {
        use crate::settings_spec::{Page, place_of};
        for e in entries() {
            let placed = place_of(e.field).and_then(|p| p.page);
            assert_eq!(e.section == Section::Glass, placed == Some(Page::AppearanceGlass), "{}", e.field);
        }
        assert_eq!(Section::Glass.sub(), crate::settings_nav::Sub::AppearanceGlass);
        let find = |f: &str| entries().into_iter().find(|e| e.field == f).unwrap();
        let on = Settings { dock_enabled: true, ..Default::default() };
        assert!(!on.dock_adaptive_tone);
        assert_eq!(find("dock_icon_shadow").state(&on), RowState::Live, "F5: the shadow does not wait for the adaptive tone");
        assert_eq!(find("dock_adaptive_tone").state(&on), RowState::Live);
        for solid in [Settings { dock_opaque: true, ..on.clone() }, Settings { dock_performance: true, ..on.clone() }] {
            assert_eq!(find("dock_adaptive_tone").state(&solid), RowState::Inert, "no glass, nothing to adapt");
            assert_eq!(find("dock_icon_shadow").state(&solid), RowState::Live);
            assert_eq!(find("dock_opacity").state(&solid), RowState::Live, "the opacity is the solid Dock's too");
        }
    }

    #[test]
    fn every_section_has_entries_and_follows_the_order() {
        let g = grouped(&entries());
        let secs: Vec<Section> = g.iter().map(|(s, _)| *s).collect();
        assert_eq!(secs, Section::ALL.to_vec(), "an empty section would be a heading with nothing under it");
        // the sections hold what the page promises
        let ids = |sec: Section| g.iter().find(|(s, _)| *s == sec).map(|(_, v)| v.iter().map(|e| e.field).collect::<Vec<_>>()).unwrap();
        assert_eq!(ids(Section::Dock), ["dock_enabled", "dock_size", "dock_side_tall", "dock_position", "dock_edge_gap", "dock_all_monitors", "dock_apps_where", "dock_pins_main_only", "dock_places_main_only", "dock_start_main_only", "dock_autohide", "dock_autohide_windows", "dock_autohide_delay", "dock_autohide_slide", "dock_reveal_delay", "dock_autohide_search", "dock_reserve", "dock_fullscreen_ignored_apps", "shell_hide_taskbar", "shell_taskbar_fully_hidden", "dock_minimize_flight", "dock_gap_menu"]);
        assert_eq!(ids(Section::Look), ["dock_backdrop_always", "dock_maximized_backdrop", "dock_bar_app_theme", "dock_window_titles", "dock_window_title_size", "dock_backdrop_hide_maximized", "dock_corner_radius", "dock_labels", "dock_text_color", "dock_magnify", "dock_lively", "dock_animation_speed", "dock_start_grow", "dock_lock_icons", "dock_thin_when_maximized", "dock_keep_thin_on_hover", "dock_thin_when_idle", "dock_compact_when_thin", "dock_middle_low"]);
        assert_eq!(ids(Section::Glass), ["dock_opaque", "dock_opacity", "dock_adaptive_tone", "dock_icon_shadow", "dock_performance"]);
        assert_eq!(ids(Section::Start), ["dock_apps_left", "dock_left_centre_space", "dock_own_start", "dock_start_icon", "dock_start_logo_round", "dock_start_app_overview", "dock_start_recommended", "dock_start_size", "dock_power_skip_confirmation", "shell_win_key", "dock_win_search", "dock_leave_digits", "dock_search", "dock_search_hypersearch", "dock_weather_city"]);
        assert_eq!(ids(Section::Apps), ["dock_hyperisland", "dock_hyperisland_lock_keys", "dock_hyperisland_hide_music_fullscreen", "dock_hover_previews", "dock_preview_size", "dock_preview_near", "dock_preview_middle_close", "dock_app_menu", "dock_middle_click_close", "dock_attention_bounce", "dock_ignore_attention", "dock_app_badges", "dock_pins_left", "dock_running_divider", "dock_all_desktops", "dock_recent_apps", "dock_hide_recycle_bin", "dock_hide_downloads", "dock_show_task_manager", "dock_ignored_apps", "dock_scroll_volume", "dock_scroll_volume_step"]);
        assert_eq!(ids(Section::AltTab), ["shell_own_switcher", "dock_switcher_hover_selects", "dock_switcher_glass", "dock_switcher_leave_grave"]);
        assert_eq!(ids(Section::Keys), ["dock_leave_win_shift_s", "dock_leave_win_v"]);
        assert_eq!(ids(Section::HyperTask), ["dock_hypertask"]);
        assert_eq!(ids(Section::Tray), ["shell_tray_host", "dock_tray_all_icons", "dock_tray_compact", "dock_tray_two_rows", "dock_own_control_centre", "dock_monitor_brightness", "dock_volume_preview_sound", "dock_volume_mixer", "dock_volume_right_click_menu", "dock_cc_windows_button", "shell_volume_keys", "dock_own_calendar", "dock_calendar_weeks", "dock_calendar_url", "dock_own_notifications", "dock_clock_seconds", "dock_clock_hide_date", "dock_battery_level", "dock_battery_block", "dock_show_desktop", "dock_external_widgets", "dock_language_hint"]);
    }

    /// "Reset to defaults" on a page puts back the settings one sees there: a row that moves to another page takes its reset along.
    #[test]
    fn a_row_is_reset_on_the_page_it_is_on() {
        for e in entries() {
            let on: Vec<Section> = Section::ALL.into_iter().filter(|s| crate::settings_reset::fields_on(s.sub()).contains(&e.field)).collect();
            assert!(on.is_empty() || on.contains(&e.section), "{} is on {:?} and is reset on {on:?}", e.field, e.section);
        }
    }

    /// Every group heading stands over a setting of the page, each of the four long pages has its groups, and no heading is used twice.
    #[test]
    fn the_group_headings_start_groups_of_the_page() {
        let all = entries();
        let headed: Vec<&Entry> = all.iter().filter(|e| group_heading(e.field).is_some()).collect();
        assert_eq!(headed.len(), 15, "a heading for a field that is not on the page is never drawn");
        let mut titles: Vec<&str> = headed.iter().filter_map(|e| group_heading(e.field)).collect();
        titles.sort();
        titles.dedup();
        assert_eq!(titles.len(), headed.len(), "two groups with one heading");
        for sec in [Section::Look, Section::Apps, Section::Tray] {
            let rows = &grouped(&all).into_iter().find(|(s, _)| *s == sec).unwrap().1;
            assert!(group_heading(rows[0].field).is_some(), "{sec:?} starts with rows that belong to no group");
        }
    }

    #[test]
    fn each_switch_reads_and_writes_its_own_field_only() {
        let switches: Vec<Entry> = entries().into_iter().filter(|e| matches!(e.control, Control::Switch(..))).collect();
        assert!(switches.len() >= 9);
        for (i, e) in switches.iter().enumerate() {
            let Control::Switch(get, set) = e.control else { unreachable!() };
            for start in [false, true] {
                // begin from a state where every switch has the same value, flip one, and only that one may differ
                let mut s = Settings::default();
                for o in &switches {
                    if let Control::Switch(_, set_o) = o.control {
                        set_o(&mut s, start);
                    }
                }
                set(&mut s, !start);
                for (j, o) in switches.iter().enumerate() {
                    let Control::Switch(get_o, _) = o.control else { unreachable!() };
                    assert_eq!(get_o(&s), if i == j { !start } else { start }, "{} was changed through {}", o.field, e.field);
                }
                assert_eq!(get(&s), !start);
            }
        }
    }

    #[test]
    fn a_switch_shows_the_value_the_default_settings_have() {
        let d = Settings::default();
        let get = |f: &str| match entries().into_iter().find(|e| e.field == f).unwrap().control {
            Control::Switch(g, _) => g(&d),
            _ => panic!("{f} is not a switch"),
        };
        assert!(!get("dock_enabled"), "experimental: off until asked for");
        assert!(get("dock_reserve"));
        // the parts come with the dock: their own values default to true (and nothing runs while the dock is off)
        assert!(Part::ALL.iter().all(|p| p.own_value(&d)));
    }

    #[test]
    fn everything_but_the_dock_switch_needs_the_dock() {
        let off = Settings { dock_enabled: false, ..Default::default() };
        let on = Settings { dock_enabled: true, dock_autohide: true, dock_hyperisland: true, ..Default::default() };
        for e in entries() {
            // (the two keys left to other programs need the Windows shell, which a test never is: inert either way)
            if e.section == Section::Keys {
                assert!(matches!(e.needs, Needs::AsShell | Needs::AsShellNoHistory), "{}", e.field);
                assert!(!e.needs.reason().is_empty());
                // (this PC may have rustyfiles as its shell: then they are live)
                let want = if super::shell_holds_dock_on() && (e.needs == Needs::AsShell || !on.shell_clip_panel) { RowState::Live } else { RowState::Inert };
                assert_eq!(e.state(&on), want, "{}", e.field);
                continue;
            }
            if e.field == "dock_enabled" {
                assert_eq!(e.needs, Needs::Nothing);
                assert!(e.needs.met(&off), "the switch that starts the dock must work while the dock is off");
                assert_eq!(e.state(&off), RowState::Live);
            } else {
                assert!(matches!(e.needs, Needs::DockOn | Needs::AutoHide | Needs::HyperIsland | Needs::Glass | Needs::Taskbar | Needs::OwnStart | Needs::WinKey | Needs::Switcher | Needs::TrayHost), "{}", e.field);
                assert!(!e.needs.met(&off), "{} must not be usable while the dock is off", e.field);
                assert!(e.needs.met(&on));
                assert!(!e.needs.reason().is_empty());
                assert_eq!(e.state(&off), RowState::Inert, "{}", e.field);
            }
            assert_eq!(e.state(&on), RowState::Live, "{}", e.field);
        }
        assert!(Needs::Nothing.reason().is_empty());
        // how the dock hides and comes back: only while it hides automatically
        let shown = Settings { dock_enabled: true, dock_autohide: false, ..Default::default() };
        for f in ["dock_autohide_windows", "dock_autohide_delay", "dock_autohide_slide", "dock_reveal_delay", "dock_autohide_search"] {
            let e = entries().into_iter().find(|e| e.field == f).unwrap();
            assert_eq!(e.needs, Needs::AutoHide, "{f}");
            assert_eq!(e.state(&shown), RowState::Inert, "{f} does nothing while the dock never hides");
        }
        assert_eq!(entries().into_iter().find(|e| e.field == "dock_autohide").unwrap().needs, Needs::DockOn);
    }

    /// Writes a control once with a value other than the current one.
    fn change_once(e: &Entry, s: &mut Settings) {
        match e.control {
            Control::Switch(get, set) => set(s, !get(s)),
            Control::Size(get, set) => set(s, DockSizePref::at_position((get(s).position() + 1) % (rf_win::dock::size_live::POSITIONS + 1))),
            Control::Opacity(get, set) => set(s, Some(match get(s) { Some(v) => (v + 10) % 101, None => 70 })),
            Control::Magnify(get, set) => set(s, magnify_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::MaximizedBackdrop(get, set) => set(s, maximized_backdrop_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::Pick(get, set, choices) => set(s, choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::AppsWhere(get, set) => set(s, apps_where_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::Search(get, set) => set(s, search_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::Color(get, set) => {
                assert_ne!(get(s), "#FFFFFF");
                set(s, "#FFFFFF".to_string());
            }
            Control::City(get, set) => {
                assert_ne!(get(s), "Erzincan");
                set(s, "Erzincan".to_string());
            }
            Control::Apps(get, set) => {
                assert_ne!(get(s), "chrome.exe");
                set(s, "chrome.exe".to_string());
            }
            Control::Calendar(get, set) => {
                assert_ne!(get(s), "https://example.com/c.ics");
                set(s, "https://example.com/c.ics".to_string());
            }
            Control::StartIcon(get, set) => {
                assert_ne!(get(s), "custom.png");
                set(s, "custom.png".to_string());
            }
        }
    }

    /// Every control written once, and the JSON of the settings before and after: exactly the entry's own field may differ. This ties
    /// a dropdown's or the city's closure to its entry, which the switches' test above cannot.
    #[test]
    fn every_control_changes_its_own_field_and_no_other() {
        let before = serde_json::to_value(Settings::default()).unwrap();
        let before = before.as_object().unwrap();
        for e in entries() {
            let mut s = Settings::default();
            change_once(&e, &mut s);
            let after = serde_json::to_value(&s).unwrap();
            let after = after.as_object().unwrap();
            let all: HashSet<&String> = before.keys().chain(after.keys()).collect();
            let changed: Vec<&String> = all.into_iter().filter(|k| before.get(*k) != after.get(*k)).collect();
            // (the Dock's style is made of two fields, see `style_of`: its control may write either)
            if e.field == "dock_backdrop_always" {
                let its_own = ["dock_backdrop_always", "dock_maximized_backdrop", "dock_reserve", "dock_autohide"];
                assert!(!changed.is_empty() && changed.iter().all(|k| its_own.contains(&k.as_str())), "the style changed {changed:?}");
                continue;
            }
            // (a merged choice writes its two switches, `MERGED`)
            let own = super::row_fields(&e);
            assert!(!changed.is_empty() && changed.iter().all(|k| own.contains(&k.as_str())), "the control of {} changed {changed:?}", e.field);
        }
    }

    /// Guard 13 of the design (5.2): each merged choice writes the switches as the Dock reads them, reading them back gives the
    /// choice, and the old both-on state reads as the one the Dock lets win, with a line on its row.
    #[test]
    fn the_merged_choices_read_and_write_their_switches_as_the_dock_does() {
        use super::{both_on_line, scroll_volume_of, set_scroll_volume, set_taskbar_layout, taskbar_layout_of};
        for v in 0..3u8 {
            let mut s = Settings::default();
            set_taskbar_layout(&mut s, v);
            assert_eq!(taskbar_layout_of(&s), v);
            assert!(!(s.dock_apps_left && s.dock_left_centre), "a choice never writes the both-on state");
            let mut s = Settings { dock_scroll_volume_overall: true, ..Default::default() };
            set_scroll_volume(&mut s, v);
            assert_eq!(scroll_volume_of(&s), v);
        }
        let mut s = Settings::default();
        set_taskbar_layout(&mut s, 2);
        assert!(s.dock_apps_left && !s.dock_left_centre, "Windows 10: the apps at the left");
        set_taskbar_layout(&mut s, 1);
        assert!(!s.dock_apps_left && s.dock_left_centre, "Windows 11: Start and search in the middle");
        let both = Settings { dock_apps_left: true, dock_left_centre: true, ..Default::default() };
        assert_eq!(taskbar_layout_of(&both), 2, "the apps at the left win, as dock/control.rs hands them over");
        let loud = Settings { dock_scroll_volume: true, dock_scroll_volume_overall: true, ..Default::default() };
        assert_eq!(scroll_volume_of(&loud), 2, "the overall volume wins (dock/middle.rs, wheel_target)");
        assert_eq!((taskbar_layout_of(&Settings::default()), scroll_volume_of(&Settings::default())), (0, 1), "the defaults read as before");
        let row = |f: &str| entries().into_iter().find(|e| e.field == f).unwrap();
        assert!(both_on_line(&row("dock_apps_left"), &both).is_some());
        assert!(both_on_line(&row("dock_scroll_volume"), &loud).is_some());
        assert!(both_on_line(&row("dock_apps_left"), &Settings::default()).is_none());
    }

    /// The fields the Dock's style may write besides its own (see `style_of`, `needs_for_one_bar`).
    const STYLE_WRITES: [&str; 4] = ["dock_backdrop_always", "dock_maximized_backdrop", "dock_reserve", "dock_autohide"];

    /// Design 5.2 #11 for the Modified bar and the row's reset (step M9): a changed setting marks its own row and no other, and the
    /// row's "Reset to default" puts that field back and leaves every other row's field as it was.
    #[test]
    fn a_changed_setting_marks_its_own_row_and_its_reset_puts_back_only_that_row() {
        let all = entries();
        let fields = |e: &Entry| row_menu(e, false).fields;
        let unchanged = Changes::of(&Settings::default());
        assert!(all.iter().all(|e| !unchanged.any(&fields(e))), "no row is marked with the default settings");
        for e in &all {
            let mut s = Settings::default();
            change_once(e, &mut s);
            let marks = Changes::of(&s);
            assert!(marks.any(&fields(e)), "{} is changed but its row has no bar", e.field);
            let style = e.field == "dock_backdrop_always";
            for other in all.iter().filter(|o| o.field != e.field) {
                // (the style shows the maximized backdrop's field too: a change of one marks both rows)
                let shared = (style && STYLE_WRITES.contains(&other.field)) || (e.field == "dock_maximized_backdrop" && other.field == "dock_backdrop_always");
                if shared {
                    continue;
                }
                assert!(!marks.any(&fields(other)), "changing {} marks the row of {}", e.field, other.field);
            }
            let before = serde_json::to_value(&s).unwrap();
            reset_entry(e, &mut s);
            assert!(!Changes::of(&s).any(&fields(e)), "the reset of {} leaves it changed", e.field);
            let after = serde_json::to_value(&s).unwrap();
            let (before, after) = (before.as_object().unwrap(), after.as_object().unwrap());
            let keys: HashSet<&String> = before.keys().chain(after.keys()).collect();
            for k in keys.into_iter().filter(|k| before.get(*k) != after.get(*k)) {
                assert!(super::row_fields(e).contains(&k.as_str()) || style && STYLE_WRITES.contains(&k.as_str()), "the reset of {} also changed {k}", e.field);
            }
        }
    }

    /// Design 5.2 #11: a field is in the fields of exactly one row, so one change marks one row and gives one line in the page
    /// reset's list. The one exception is the maximized backdrop, read by the style's row too (`style_of`): remove it at M16, when
    /// the two rows become one.
    #[test]
    fn every_field_is_in_the_fields_of_exactly_one_row() {
        const IN_TWO_ROWS: &str = "dock_maximized_backdrop";
        let all = entries();
        let mut count: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for e in &all {
            for f in row_menu(e, false).fields {
                *count.entry(f).or_default() += 1;
            }
        }
        for e in &all {
            assert!(count.contains_key(e.field), "{} is in no row's fields", e.field);
        }
        for (f, n) in count {
            let want = if f == IN_TWO_ROWS { 2 } else { 1 };
            assert_eq!(n, want, "{f} is in the fields of {n} rows");
        }
        // and that one field gives one line, the style's
        let s = Settings { dock_maximized_backdrop: crate::settings::DockMaximizedBackdrop::Blur, ..Default::default() };
        let rows = super::changed_rows(&s);
        assert_eq!(rows.len(), 1, "{:?}", rows.iter().map(|r| r.0).collect::<Vec<_>>());
        assert_eq!(rows[0].3, ["dock_backdrop_always", IN_TWO_ROWS]);
    }

    /// The menu of a row: its default in words where a word says it, no reset for the Dock switch the shell holds on, and the path
    /// as the left list shows it, every part of it with an English text for "Copy path in English".
    #[test]
    fn the_row_menu_names_the_default_and_the_path() {
        while_turkish(|| {
            let all = entries();
            let find = |f: &str| *all.iter().find(|e| e.field == f).unwrap();
            let autohide = row_menu(&find("dock_autohide"), false);
            assert_eq!(autohide.fields, ["dock_autohide"]);
            assert_eq!(row_menu(&find("dock_backdrop_always"), false).fields, ["dock_backdrop_always", "dock_maximized_backdrop"]);
            assert_eq!(autohide.default.as_deref(), Some("Kapalı"));
            assert_eq!(reset_label(autohide.default.as_deref()), "Varsayılana döndür (Kapalı)");
            assert_eq!(changed_tip(autohide.default.as_deref()), "Değiştirildi · varsayılan: Kapalı");
            assert!(autohide.reset.is_some());
            assert!(row_menu(&find("dock_enabled"), true).reset.is_none(), "the shell holds the Dock on: no reset turns it off");
            assert!(row_menu(&find("dock_enabled"), false).reset.is_some());
            assert_eq!(value_words(&find("dock_backdrop_always"), &Settings::default()).as_deref(), Some("Üç ada"));
            assert_eq!(value_words(&find("dock_weather_city"), &Settings::default()), None);
            assert_eq!(autohide.path.first(), Some(&"Ayarlar"));
            assert_eq!(autohide.path.last(), Some(&find("dock_autohide").title));
            assert!(path_words(&autohide.path, false).starts_with("Ayarlar › "));
            let en: HashSet<&str> = crate::i18n_en::EN.iter().map(|(k, _)| *k).collect();
            for e in &all {
                for part in row_menu(e, false).path {
                    assert!(en.contains(part), "no English for {part:?} in the path of {}", e.field);
                }
            }
            assert!(path_words(&autohide.path, true).starts_with("Settings › "));
            assert!(!path_words(&autohide.path, true).contains("Ayarlar"));
        });
    }

    /// "Copy path in English" gives, from any language, the path the English interface shows, every part of it: the titles are
    /// translated when the page's list is made, and a German title used to stay German beside the English category
    /// ("Einstellungen › Dock and shell › Dock › …").
    #[test]
    fn the_path_in_english_is_the_same_from_every_language() {
        use crate::i18n::Lang;
        let paths = |english: bool| -> Vec<String> { entries().iter().map(|e| path_words(&row_menu(e, false).path, english)).collect() };
        // (the language a test sets is its own thread's, so this does not reach the tests that read Turkish)
        crate::i18n::set(Lang::En);
        let english = paths(false);
        assert_eq!(paths(true), english);
        for path in &english {
            assert!(path.starts_with("Settings › "), "{path}");
            assert!(path.replace(" › ", "").is_ascii(), "a part of {path:?} is not English");
        }
        for lang in [Lang::Tr, Lang::from_code("de-DE")] {
            // ("de" is no locale's code: it was System, which is English on an English PC, CI's runner)
            assert_ne!(lang, Lang::System);
            crate::i18n::set(lang);
            let shown = paths(false);
            assert!(shown.iter().all(|p| p.starts_with(&format!("{} › ", crate::t!("Ayarlar")))), "{lang:?}");
            assert_ne!(shown, english, "{lang:?} shows its own words");
            assert_eq!(paths(true), english, "the English path from {lang:?}");
        }
        crate::i18n::set(Lang::Tr);
    }

    #[test]
    fn the_dock_switch_has_its_texts_and_every_text_has_its_english_pair() {
        while_turkish(|| {
            let en: HashSet<&str> = crate::i18n_en::EN.iter().map(|(k, _)| *k).collect();
            let has = |text: &str| en.contains(text);
            for e in entries() {
                if e.field == "dock_enabled" {
                    assert_eq!(e.title, parts::switch_title());
                    assert_eq!(e.desc, Some(parts::switch_description()));
                }
                assert!(has(e.title), "no English for the title of {}", e.field);
                assert!(e.desc.is_none_or(has), "no English for the description of {}", e.field);
            }
            for sec in Section::ALL {
                assert!(has(sec.title()), "{sec:?}");
            }
            for text in [intro(), Needs::DockOn.reason()] {
                assert!(has(text), "{text}");
            }
            for (_, l) in magnify_choices() {
                assert!(has(&l), "{l}");
            }
            for (_, l) in maximized_backdrop_choices() {
                assert!(has(&l), "{l}");
            }
            for (_, l) in apps_where_choices() {
                assert!(has(&l), "{l}");
            }
        });
    }

    #[test]
    fn the_switch_says_what_it_does_in_a_few_short_lines_with_the_old_names_in_them() {
        while_turkish(|| {
            let desc = entries().into_iter().find(|e| e.field == "dock_enabled").unwrap().desc.unwrap();
            assert!(desc.lines().count() >= 4);
            for word in ["Başlat", "arama", "denetim merkezi", "masaüstü", "tepsi simgeleri", "görev çubuğu", "Windows tuşu", "Alt+Tab"] {
                assert!(desc.contains(word), "the description lacks `{word}`");
            }
        });
    }

    /// The ignored apps row once shared the weather city's control, so its button opened the window "Hava durumu şehri" and its line
    /// said that no weather is shown.
    #[test]
    fn the_ignored_apps_row_has_a_control_of_its_own_and_not_the_weather_cities() {
        let all = entries();
        let apps = all.iter().find(|e| e.field == "dock_ignored_apps").expect("the ignored apps row");
        assert!(matches!(apps.control, Control::Apps(..)), "the row must not use the weather city's control");
        let city = all.iter().find(|e| e.field == "dock_weather_city").expect("the weather city row");
        assert!(matches!(city.control, Control::City(..)));
    }

    #[test]
    fn the_dock_switch_is_inert_while_rustyfiles_is_the_shell() {
        let all = entries();
        let dock = all.iter().find(|e| e.field == "dock_enabled").unwrap();
        let reserve = all.iter().find(|e| e.field == "dock_reserve").unwrap();
        let on = Settings { dock_enabled: true, ..Default::default() };
        assert_eq!(row_state(dock, &on, true), RowState::Inert);
        assert_eq!(row_state(reserve, &on, true), RowState::Live);
        assert_eq!(row_state(dock, &on, false), RowState::Live);
    }

    #[test]
    fn every_entry_has_texts_and_the_city_line_is_made_from_the_city() {
        while_turkish(|| {
            for e in entries() {
                assert!(!e.title.is_empty(), "{}", e.field);
                assert!(e.desc.is_some_and(|d| !d.is_empty()) || matches!(e.control, Control::City(..) | Control::Apps(..) | Control::Calendar(..)), "{} has no description", e.field);
                assert!(!e.id.is_empty());
            }
            assert!(!intro().is_empty());
            assert_eq!(city_line("  Erzincan "), "Erzincan");
            assert!(!city_line("   ").is_empty() && city_line("   ") != "   ");
        });
    }

    #[test]
    fn the_style_is_its_own_row_and_one_bar_picks_a_backdrop() {
        let all = entries();
        let style = all.iter().find(|e| e.field == "dock_backdrop_always").expect("the style entry");
        assert!(matches!(style.control, Control::Pick(..)), "the style is a choice, not a switch inside the backdrop's card");
        // choosing one bar while the backdrop is off gives it the merged glass, so the bar shows at once
        let mut s = Settings { dock_autohide: true, ..Default::default() };
        if let Control::Pick(get, set, _) = style.control {
            assert_eq!(get(&s), 0);
            set(&mut s, 2);
            assert_eq!(get(&s), 2);
            assert!(s.dock_backdrop_always);
            assert_eq!(s.dock_maximized_backdrop, crate::settings::DockMaximizedBackdrop::MergeBar);
            // auto hide stays as the user set it and the band is reserved for the bar
            assert!(s.dock_autohide);
            assert!(s.dock_reserve);
            // back to separate islands: no bar at a maximized window either (it was left on, and people saw one bar there)
            set(&mut s, 0);
            assert_eq!(get(&s), 0);
            assert!(!s.dock_backdrop_always);
            assert!(!s.dock_maximized_backdrop.is_on());
            // one bar only while a window is maximized keeps a look that was picked
            s.dock_maximized_backdrop = crate::settings::DockMaximizedBackdrop::Solid;
            assert_eq!(get(&s), 1);
            set(&mut s, 1);
            assert_eq!((s.dock_backdrop_always, s.dock_maximized_backdrop), (false, crate::settings::DockMaximizedBackdrop::Solid));
        }
        let p = Palette::light();
        let s = Settings { dock_enabled: true, ..Default::default() };
        // (the HyperTask add-on's row is drawn on its add-on page, the two shell keys on Shortcuts everywhere, not on the Dock's; a
        // section that opens with a group shows that group's heading instead of its own)
        let dock_pages = |e: &Entry| !matches!(e.section, Section::HyperTask | Section::Keys);
        let sections = grouped(&all).iter().filter(|(sec, rows)| !matches!(sec, Section::HyperTask | Section::Keys) && group_heading(rows[0].field).is_none()).count() + all.iter().filter(|e| group_heading(e.field).is_some()).count();
        let all: Vec<Entry> = all.into_iter().filter(dock_pages).collect();
        // (+ "What the Dock takes over": its heading and its card under the one switch, M28; + the card of the icons' menu rows;
        // + the Glass section's line under its heading)
        let extras = 2 + crate::dock::weather_card::cards(&p, &s).len() + 3 + 1;
        let ungrouped = 1 + sections + all.len() + extras;
        assert_eq!(page(&p, &s, None, None, None).len(), ungrouped, "every entry is a row of its own: the style is no longer drawn inside the backdrop's card");
        let off = Settings { dock_enabled: false, ..Default::default() };
        let off_extras = 2 + crate::dock::weather_card::cards(&p, &off).len() + 3 + 1;
        assert_eq!(page(&p, &off, None, None, None).len(), 1 + sections + all.len() + off_extras);
    }
}
