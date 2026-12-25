//! The left island: the Windows logo (opens the Start menu), the search field (opens rustyfiles' quick search) and, at its right end,
//! the weather: for the PC's position when "Konumumu kullan" is on and Windows gives it, else for the city the user typed in Settings
//! (the order is in `rf_win::weather_location`).
//!
//! ON A SECONDARY MONITOR (`mon` is not the home dock) the island has the logo and the search and no weather (that is the primary
//! monitor's); on a narrow monitor the search field is a button as big as the logo (`rf_win::dock::monitors::content`). The pinned
//! apps that are not running stand at its right end on every monitor when the setting says so (issue 3072).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rf_ui::{Icon, IconName as L};
use gpui::*;
use rf_ui::{FluentBuilder as _, h_flex, v_flex};
use rf_win::dock::monitors::{Content, Search};
use rf_win::weather::{Observation, Outcome};
use rf_win::weather_location::LocatedWeather;

use super::backdrop::IslandGlass;
use super::host::{Kind, MonId};
use super::plan::{self, WeatherPicture};
use super::start_button::{self, StartButton};
use super::weather_text;
use crate::t;

pub struct LeftIsland {
    glass: Rc<RefCell<IslandGlass>>,
    /// The monitor whose dock this island is on.
    mon: MonId,
    /// The search shows as a field or, on a narrow secondary monitor, as a button (what the host's layout last said).
    search: Search,
    city: String,
    /// The weather is for the PC's position (the city is the fallback).
    location: bool,
    weather: Option<Observation>,
    /// The display has room for the condition line under the temperature (see `plan::condition_line_fits`); on a narrow display it is
    /// the first thing to go.
    condition_room: bool,
    /// Bumped whenever the source changes: a weather task of an older source ends when it sees it.
    weather_gen: u64,
    /// The width last reported to the host (logical px).
    reported: f32,
    /// The Start button's states and motion (`start_button.rs`), and the clock its events are timed on.
    button: StartButton,
    t0: Instant,
    /// How many launchers stand at the island's right end: the pinned apps that are not running, with `Settings::dock_pins_left` (this
    /// dock's middle island holds them and tells this one, `MiddleIsland::set_left_pins`).
    pins_n: usize,
    custom_icon_key: (String, u32),
    custom_icon_gen: u64,
    custom_icon: Option<start_button::CustomIcon>,
    icon_timer_armed: bool,
    /// A launcher that is pressed, and in the hand once the pointer has moved: what a drag to the middle island carries.
    carry: Option<Carry>,
    carry_watch: Option<gpui::Task<()>>,
    /// The release that ended a carry is not a click on the launcher it began on.
    swallow_click: bool,
    /// Single wall-clock-aligned timer for external widgets placed on the left island.
    widget_countdown_task: Option<gpui::Task<()>>,
}

/// A pressed launcher. `moving`: the pointer has left the place of the press, so it is a drag and no longer a click.
struct Carry {
    app: rf_win::dock::DockApp,
    picture: Option<std::sync::Arc<RenderImage>>,
    from: (i32, i32),
    moving: bool,
    ghost: Option<rf_win::dock::ghost::Ghost>,
}

/// How far the pointer has to move from the press before a launcher is in the hand (screen px, each way).
const CARRY_START: i32 = 6;

/// Whether the pointer at `at` has left the press at `from` far enough for a drag.
fn carry_begins(from: (i32, i32), at: (i32, i32)) -> bool {
    (at.0 - from.0).abs() > CARRY_START || (at.1 - from.1).abs() > CARRY_START
}

/// Whether a screen point (device px) is on a dock's left island: inside its glass, and the window under the pointer is the island's
/// own (where another program's window covers the island, that window is what the pointer is on). What an icon dragged out of the
/// middle island is let go over.
pub(super) fn at_screen(at: Option<(i32, i32)>, cx: &App) -> bool {
    island_at_screen(Kind::Left, at, cx)
}

/// [`at_screen`] for the islands of one kind: what a launcher dragged out of the left island is let go over is the middle one.
fn island_at_screen(kind: Kind, at: Option<(i32, i32)>, cx: &App) -> bool {
    super::host::dock_monitors(cx).into_iter().any(|(mon, _)| {
        let Some((_, hwnd)) = super::host::island_window_on(mon, kind, cx) else { return false };
        rf_win::dock::startdrag::dropped_on_island(at, super::host::visible_glass_rect_on(mon, kind, cx)) && !rf_win::window::other_window_at_cursor(hwnd)
    })
}

/// A launcher's square, the space between two, and the space before the first (dock units).
const PIN: f32 = plan::BUTTON;
const PIN_GAP: f32 = 4.0;
const PIN_START_GAP: f32 = plan::WEATHER_GAP;

/// What `n` launchers add to the island's width.
pub(super) fn pins_extra(n: usize) -> f32 {
    if n == 0 { 0.0 } else { PIN_START_GAP + n as f32 * PIN + (n - 1) as f32 * PIN_GAP }
}

/// The island's width with `pins` launchers at its right end, on the home dock and on the others alike (issue 3072).
fn island_width(base: f32, pins: usize) -> f32 {
    base + pins_extra(pins)
}

/// The launchers' boxes after a row `base` wide: the first stands where the row's trailing padding was, with the start gap before it,
/// and the last ends one padding before the island's edge.
fn pin_boxes_from(base: f32, pins: usize) -> Vec<[f32; 4]> {
    let x0 = base - plan::SIDE_PAD + PIN_START_GAP;
    let y = (rf_win::dock::layout::SIDE_HEIGHT - PIN) / 2.0;
    (0..pins).map(|i| [x0 + i as f32 * (PIN + PIN_GAP), y, PIN, PIN]).collect()
}

impl LeftIsland {
    pub fn new(glass: Rc<RefCell<IslandGlass>>, mon: MonId, city: &str, location: bool, content: Content, cx: &mut Context<Self>) -> Self {
        let mut me = LeftIsland {
            glass,
            mon,
            search: content.search,
            city: String::new(),
            location: false,
            weather: None,
            condition_room: true,
            weather_gen: 0,
            reported: if mon.is_home() { plan::left_width(None) } else { plan::left_width_secondary(content.search) },
            button: StartButton::new(),
            t0: Instant::now(),
            pins_n: 0,
            custom_icon_key: (String::new(), 0),
            custom_icon_gen: 0,
            custom_icon: None,
            icon_timer_armed: false,
            carry: None,
            carry_watch: None,
            swallow_click: false,
            widget_countdown_task: None,
        };
        if mon.is_home() {
            cx.observe_global::<super::widgets_feed::DockWidgets>(|me, cx| me.widgets_changed(cx)).detach();
        }
        me.sync_hover_grow(cx);
        me.set_weather_source(city, location, cx);
        me.sync_widget_timer(cx);
        me
    }

    pub fn width(&self) -> f32 {
        island_width(self.base_width(), self.pins_n)
    }

    /// How many launchers stand at the island's right end (the pinned apps that are not running, with `dock_pins_left`).
    pub(super) fn pins(&self) -> usize {
        self.pins_n
    }

    /// The width without the launchers: the padding, the logo, the search, the weather on the home dock, the padding.
    fn base_width(&self) -> f32 {
        if !self.mon.is_home() {
            // (no weather here: it is the primary monitor's)
            return plan::left_width_secondary(self.search);
        }
        let temp = self.weather.map(|o| o.text());
        plan::left_width_lines(temp.as_deref(), self.condition_text())
    }

    /// The left button went down on a launcher. Nothing shows yet: it is a click until the pointer moves away. From here the pointer
    /// and the button are looked at every 16 ms (a frame; the dock's windows hold no keyboard, and the release may come anywhere on
    /// the screen): once the pointer has moved the launcher is in the hand, its picture follows the pointer
    /// (`rf_win::dock::ghost`), the middle island lights up under it, and letting go over that island makes the app a pin there
    /// again. Escape, or letting go anywhere else, puts it back. Not with "Lock the icons" on.
    /// The pointer came onto a launcher (`on`) or left it: a running app's windows show in the Dock's preview, as over the middle
    /// island's icons, with the same rules (this dock is the active one, no panel open, nothing in the hand).
    fn launcher_hover(&mut self, on: bool, app: &rf_win::dock::DockApp, picture: &Option<std::sync::Arc<RenderImage>>, window: &Window, cx: &mut Context<Self>) {
        if !on {
            super::hover_preview::icon_hover(None, cx);
            return;
        }
        if !app.running() || self.carry.is_some() || super::panel::is_open(cx) || !super::host::claim_active(self.mon, cx) {
            return;
        }
        // (the preview stands over the pointer's place on the launcher: the launcher's box is not kept)
        let pointer = window.mouse_position();
        let origin = window.bounds().origin;
        let along = if super::host::vertical(cx) { f32::from(origin.y) + f32::from(pointer.y) } else { f32::from(origin.x) + f32::from(pointer.x) };
        super::hover_preview::icon_hover(
            Some(super::hover_preview::IconInfo {
                app: app.clone(),
                icon: picture.clone(),
                icon_small: picture.clone(),
                anchor_x: along * window.scale_factor(),
                // The left island's launchers do not magnify: the preview stands a small step over the glass.
                reach: 0.0,
                glass: self.glass.clone(),
            }),
            cx,
        );
    }

    fn launcher_pressed(&mut self, app: rf_win::dock::DockApp, picture: Option<std::sync::Arc<RenderImage>>, cx: &mut Context<Self>) {
        self.swallow_click = false;
        if cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_lock_icons) {
            return;
        }
        let Some(from) = rf_win::dock::panel::cursor() else { return };
        self.carry = Some(Carry { app, picture, from, moving: false, ghost: None });
        self.carry_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                if !matches!(this.update(cx, |me, cx| me.carry_tick(cx)), Ok(true)) {
                    break;
                }
            }
        }));
    }

    /// One look at the pointer while a launcher is pressed or in the hand. False: it is over.
    fn carry_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(c) = self.carry.as_mut() else { return false };
        let at = rf_win::dock::panel::cursor();
        if rf_win::dock::dragkeys::escape_down() {
            self.end_carry(false, cx);
            return false;
        }
        if !rf_win::dock::panel::any_button_down() {
            let drop = c.moving && island_at_screen(Kind::Middle, at, cx);
            self.end_carry(drop, cx);
            return false;
        }
        let Some(at) = at else { return true };
        if !c.moving {
            if !carry_begins(c.from, at) {
                return true;
            }
            c.moving = true;
            self.swallow_click = true;
            c.ghost = c.picture.as_ref().and_then(|img| {
                let size = img.size(0);
                img.as_bytes(0).and_then(|px| rf_win::dock::ghost::Ghost::show(px, size.width.0 as u32, size.height.0 as u32, at))
            });
        } else if let Some(g) = &c.ghost {
            g.move_to(at);
        }
        // the middle island is where it can go: outlined from the first step, lit when the pointer is over it
        super::drop_hint::show(super::drop_hint::hint(true, island_at_screen(Kind::Middle, Some(at), cx)), super::drop_hint::Hint::Off, cx);
        true
    }

    /// The launcher is let go: over the middle island (`drop`) it becomes a pin there again; anywhere else nothing changes.
    fn end_carry(&mut self, drop: bool, cx: &mut Context<Self>) {
        let Some(c) = self.carry.take() else { return };
        if c.moving {
            super::drop_hint::clear(cx);
        }
        if drop {
            super::own_pins::unpin_left_to_middle(c.app, cx);
        }
    }

    /// The middle island has `n` launchers for this island now (issue 137): it takes its new width and draws them.
    pub fn pins_changed(&mut self, n: usize, cx: &mut Context<Self>) {
        if self.pins_n != n {
            self.pins_n = n;
            self.report_width(cx);
        }
        cx.notify();
    }

    /// The launchers' boxes (dock units from the glass's top left corner), after the rest of the row.
    fn pin_boxes(&self) -> Vec<[f32; 4]> {
        pin_boxes_from(self.base_width(), self.pins_n)
    }

    /// The condition in words, when there is weather and the display has room for the line.
    fn condition_text(&self) -> Option<&'static str> {
        self.weather.filter(|_| self.condition_room).and_then(|o| weather_text::code_label(o.code))
    }

    /// Works out whether the display has room for the condition line (told by the host's last layout). True when that changed, so the
    /// island's width has to be reported again.
    fn sync_room(&mut self, cx: &App) -> bool {
        let Some(o) = self.weather else { return false };
        let Some(label) = weather_text::code_label(o.code) else { return false };
        let Some((display, right, middle)) = super::host::weather_room(cx) else { return false };
        let fits = plan::condition_line_fits(display, right, middle, plan::left_width_lines(Some(&o.text()), Some(label)));
        std::mem::replace(&mut self.condition_room, fits) != fits
    }

    fn now_ms(&self) -> u64 {
        self.t0.elapsed().as_millis() as u64
    }

    fn sync_hover_grow(&mut self, cx: &App) {
        self.button.set_speed(super::plan::animation_speed(cx.try_global::<crate::settings::Settings>()));
        let grow = cx.try_global::<crate::settings::Settings>().is_none_or(|s| start_hover_grows(s.dock_hover()));
        self.button.set_hover_grow(grow, self.now_ms(), crate::settings::animations());
    }

    /// Where the pointer is now relative to the logo (told by the probe in `render` on every mouse move and when the pointer leaves
    /// the window). The toolkit's own hover callback is not used: it reports the pointer as gone on the first mouse move while a
    /// button is down on the element, even one pixel inside it, which would end the press before the button comes up.
    fn logo_pointer(&mut self, inside: bool, cx: &mut Context<Self>) {
        self.sync_hover_grow(cx);
        if inside == self.button.is_hovered() {
            return;
        }
        let (now, animate) = (self.now_ms(), crate::settings::animations());
        if inside {
            self.button.enter(now, animate);
        } else {
            self.button.leave(now, animate);
        }
        cx.notify();
    }

    fn logo_press(&mut self, cx: &mut Context<Self>) {
        let (now, animate) = (self.now_ms(), crate::settings::animations());
        self.button.press(now, animate);
        cx.notify();
    }

    /// The mouse button came up on the logo (`inside`) or somewhere else after going down on it.
    fn logo_release(&mut self, inside: bool, cx: &mut Context<Self>) {
        if !self.button.is_pressed() {
            return;
        }
        let (now, animate) = (self.now_ms(), crate::settings::animations());
        self.button.release(now, inside, animate);
        cx.notify();
    }

    /// The Start panel opened or closed (told by `panel.rs`): the logo keeps its plate while it is open, and plays one press and release
    /// when it was opened by the keyboard or the search field.
    pub fn panel_changed(&mut self, open: bool, cx: &mut Context<Self>) {
        let (now, animate) = (self.now_ms(), crate::settings::animations());
        self.button.set_speed(super::plan::animation_speed(cx.try_global::<crate::settings::Settings>()));
        self.button.panel_changed(open, now, animate);
        cx.notify();
    }

    /// Opens the dock's glass context menu anchored at the current cursor X position.
    fn open_glass_menu(&self, cx: &mut App) {
        let Some((x, _)) = rf_win::dock::panel::cursor() else { return };
        super::island_menu::open(
            super::island_menu::MenuRequest {
                kind: Kind::Left,
                spot: super::island_menu::Spot::Glass,
                mon: self.mon,
                offered: Vec::new(),
                tray: false,
                anchor_x: x as f32,
                glass: self.glass.clone(),
                ime: None,
            },
            cx,
        );
    }

    /// A right click at `at` (the window's logical px): on the island's empty glass (or anywhere on the island with Shift held) it
    /// opens the dock's menu; on the logo or a pinned launcher without Shift it is theirs and does nothing here.
    fn right_click(&mut self, at: Point<Pixels>, shift: bool, cx: &mut Context<Self>) {
        // While the glass has grown into the Start panel this row is its bottom row, under the panel's own content: a right click on
        // its empty glass is not a request for the dock's menu.
        if super::grow_host::island_fade(self.mon, Kind::Left, cx).is_some() {
            return;
        }
        if shift {
            self.open_glass_menu(cx);
            return;
        }
        if self.on_glass(at, cx) {
            self.open_glass_menu(cx);
        }
    }

    /// A left press at `at` (the window's logical px), the `clicks`-th press in a row: the second of a double click on the island's empty
    /// glass shows the desktop (again: brings the windows back), as the dock's own menu says beside "Masaüstünü göster" - the gesture
    /// lived only in the right island's strip, so this island's "Çift tık" promised something it never did (issue 1835).
    fn left_down(&mut self, at: Point<Pixels>, clicks: usize, cx: &mut Context<Self>) {
        // While the glass has grown into the Start panel this row is its bottom row, under the panel's own content: a press on its
        // empty glass belongs to the panel, not to the dock.
        if super::grow_host::island_fade(self.mon, Kind::Left, cx).is_some() {
            return;
        }
        if clicks == 2 && self.on_glass(at, cx) {
            crate::shell::keylayer::toggle_show_desktop();
        }
    }

    /// Whether `at` (the window's logical px) is the island's empty glass: not the logo, the field, the weather, an external widget or a pinned launcher,
    /// whose boxes mirror the row below (`empty.rs::left_controls`; change one, change both). Both the right click that opens the dock's
    /// menu and the left double click that shows the desktop ask this, so they agree on what "the glass" is.
    fn on_glass(&self, at: Point<Pixels>, cx: &App) -> bool {
        let k = super::host::side_size_on(self.mon, cx);
        let [ml, mt, ..] = super::host::insets_on(self.mon, Kind::Left, cx).margins;
        let point = ((f32::from(at.x) - ml) / k, (f32::from(at.y) - mt) / k);
        let vertical = super::host::vertical(cx);
        let point = if vertical { (point.1, point.0) } else { point };
        let lw = self.home_left_widget_layout(cx);
        let weather_w = if vertical {
            self.weather.map(|_| 36.0)
        } else {
            self.weather.map(|o| plan::weather_width_lines(&o.text(), self.condition_text()))
        };
        let widgets_extra = plan::widgets_left_block_of(&lw.before_widths) + plan::widgets_left_block_of(&lw.after_widths);
        let controls = if vertical {
            let mut c = super::empty::left_controls_with_widgets(Search::Button, &lw.before_widths, weather_w, &lw.after_widths);
            let start = self.wanted_length(cx) - plan::SIDE_PAD - pins_extra(self.pins_n) + PIN_START_GAP;
            c.extend((0..self.pins_n).map(|i| [start + i as f32 * (PIN + PIN_GAP), (rf_win::dock::layout::SIDE_HEIGHT - PIN) / 2.0, PIN, PIN]));
            c
        } else {
            let no_left_widgets = lw.before_widths.is_empty() && lw.after_widths.is_empty();
            let mut c = if !self.mon.is_home() {
                super::empty::left_controls_secondary(self.search)
            } else if no_left_widgets {
                super::empty::left_controls()
            } else {
                super::empty::left_controls_with_widgets(Search::Field, &lw.before_widths, weather_w, &lw.after_widths)
            };
            if no_left_widgets {
                c.extend(self.pin_boxes());
            } else {
                c.extend(pin_boxes_from(self.base_width() + widgets_extra, self.pins_n));
            }
            c
        };
        super::empty::side_is_empty(self.wanted_length(cx), super::host::side_height_on(self.mon, cx), &controls, point)
    }

    /// Tells the host the width the content needs now. Also while the Start panel is grown out of this island: the row stays as it is
    /// and the panel's field stands at the island's left edge plus a fixed offset, so a weather text that comes in meanwhile only
    /// widens the island's window, and the host's layout works the growth out again for it like for any island (`panel::layout_applied`).
    /// The search setting changed: the island is drawn again and tells the host its new width.
    pub fn search_setting_changed(&mut self, cx: &mut Context<Self>) {
        self.report_width(cx);
        cx.notify();
    }

    /// External Dock widgets changed (or the feature was toggled off): refresh the countdown timer,
    /// report any width delta > 0.5 px, and redraw.
    pub fn widgets_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_widget_timer(cx);
        self.report_width(cx);
        cx.notify();
    }

    /// Runs a single wall-clock-aligned timer for the earliest left-island external widget countdown tick.
    fn sync_widget_timer(&mut self, cx: &mut Context<Self>) {
        if !self.mon.is_home() {
            self.widget_countdown_task = None;
            return;
        }
        let now_ms = super::widgets_feed::now_unix_ms();
        let next_ms = super::widgets_feed::list(cx)
            .iter()
            .filter(|w| w.slot == rf_core::dock_widget::WidgetSlot::Left)
            .filter_map(|w| w.pill.countdown.as_ref().and_then(|c| rf_core::dock_widget::next_countdown_tick_ms(c, now_ms)))
            .min();
        let Some(wait_ms) = next_ms else {
            self.widget_countdown_task = None;
            return;
        };
        let wait = Duration::from_millis(wait_ms.max(50));
        self.widget_countdown_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |me, cx| {
                me.sync_widget_timer(cx);
                me.report_width(cx);
                cx.notify();
            });
        }));
    }

    fn home_left_widget_layout(&self, cx: &App) -> LeftWidgetLayout {
        if !self.mon.is_home() {
            return LeftWidgetLayout::default();
        }
        let all: Vec<rf_core::dock_widget::ValidatedWidget> = super::widgets_feed::list(cx)
            .into_iter()
            .filter(|w| w.slot == rf_core::dock_widget::WidgetSlot::Left)
            .collect();
        if all.is_empty() {
            return LeftWidgetLayout::default();
        }
        let mut before = Vec::new();
        let mut mid = Vec::new();
        let mut after = Vec::new();
        for w in all {
            match w.position {
                rf_core::dock_widget::WidgetPosition::Start => before.push(w),
                rf_core::dock_widget::WidgetPosition::After => after.push(w),
                rf_core::dock_widget::WidgetPosition::Before | rf_core::dock_widget::WidgetPosition::Other => mid.push(w),
            }
        }
        before.extend(mid);
        if super::host::vertical(cx) {
            let before_widths = vec![plan::CLOCK_H; before.len()];
            let after_widths = vec![plan::CLOCK_H; after.len()];
            return LeftWidgetLayout {
                before,
                after,
                mode: plan::WidgetDisplayMode::Compact,
                before_widths,
                after_widths,
            };
        }
        let now = super::widgets_feed::now_unix_secs();
        let widths_for = |items: &[rf_core::dock_widget::ValidatedWidget], mode| -> Vec<f32> {
            items
                .iter()
                .map(|w| {
                    let sub = super::right::widget_secondary_text(w, now);
                    plan::widget_pill_width(w, sub.as_deref(), mode)
                })
                .collect()
        };
        let before_full = widths_for(&before, plan::WidgetDisplayMode::Full);
        let after_full = widths_for(&after, plan::WidgetDisplayMode::Full);
        let before_compact = widths_for(&before, plan::WidgetDisplayMode::Compact);
        let after_compact = widths_for(&after, plan::WidgetDisplayMode::Compact);
        let full_extra = plan::widgets_left_block_of(&before_full) + plan::widgets_left_block_of(&after_full);
        let compact_extra = plan::widgets_left_block_of(&before_compact) + plan::widgets_left_block_of(&after_compact);
        let mode = match super::host::weather_room(cx) {
            Some((display, right, middle)) => {
                let left_base = self.width();
                plan::choose_left_widget_mode(display, left_base, middle, right, full_extra, compact_extra)
            }
            None => plan::WidgetDisplayMode::Full,
        };
        let (before_widths, after_widths) = match mode {
            plan::WidgetDisplayMode::Full => (before_full, after_full),
            plan::WidgetDisplayMode::Compact => (before_compact, after_compact),
            plan::WidgetDisplayMode::IconOnly => (vec![plan::BUTTON; before.len()], vec![plan::BUTTON; after.len()]),
        };
        LeftWidgetLayout { before, after, mode, before_widths, after_widths }
    }

    fn wanted_length(&self, cx: &App) -> f32 {
        let lw = self.home_left_widget_layout(cx);
        let widgets_extra = plan::widgets_left_block_of(&lw.before_widths) + plan::widgets_left_block_of(&lw.after_widths);
        if !super::host::vertical(cx) {
            return plan::left_width_with_widgets(self.width(), &lw.before_widths, &lw.after_widths);
        }
        let search = plan::shown_search(self.search).is_some();
        2.0 * plan::SIDE_PAD + plan::LOGO
            + if search { plan::LOGO_GAP + plan::SEARCH_BUTTON } else { 0.0 }
            + if self.weather.is_some() { plan::WEATHER_GAP + 36.0 } else { 0.0 }
            + widgets_extra
            + pins_extra(self.pins_n)
    }

    fn report_width(&mut self, cx: &mut Context<Self>) {
        // (the host counts the launchers in what this island wants, so on a narrow monitor the search gives way before the middle
        // island is squeezed: issue 3072)
        super::host::set_left_pins(self.mon, self.pins_n, cx);
        self.sync_room(cx);
        let wanted = self.wanted_length(cx);
        if let Some(w) = width_to_report(self.reported, wanted) {
            // (the host has no dock for this island yet while it is made: a width it did not take is asked for again, issue 2192)
            let taken = super::host::set_width(self.mon, Kind::Left, w, cx);
            self.reported = plan::remembered_width(self.reported, w, taken);
        }
    }

    /// The host's layout may have changed what this island holds (the search field or a button, by the monitor's width): true when it
    /// did, so the width has to be reported again.
    fn sync_content(&mut self, cx: &App) -> bool {
        let search = super::host::content_on(self.mon, cx).search;
        std::mem::replace(&mut self.search, search) != search
    }

    /// The weather's source changed (or is set for the first time): the city, or the switch for the PC's position. With neither, no
    /// weather is shown and no request of any kind is made (Windows' location service is not asked either).
    pub fn set_weather_source(&mut self, city: &str, location: bool, cx: &mut Context<Self>) {
        let city = city.trim().to_string();
        if city == self.city && location == self.location && self.weather_gen != 0 {
            return;
        }
        self.weather_gen += 1;
        self.city = city.clone();
        self.location = location;
        self.weather = None;
        self.report_width(cx);
        cx.notify();
        if city.is_empty() && !location {
            return;
        }
        let generation = self.weather_gen;
        cx.spawn(async move |this, cx| {
            let mut feed = LocatedWeather::new(&city, location);
            let mut failures = 0u32;
            // when the reading on the screen was fetched (see `plan::keeps_last_reading`)
            let mut good_at: Option<Instant> = None;
            loop {
                // Still the city the user wants? Checked before every request, also after the long wait: a city that was cleared or
                // changed while this task slept must not cost one more request.
                if !matches!(this.update(cx, |me, _| me.weather_gen == generation), Ok(true)) {
                    break;
                }
                // the requests block (and so does Windows' answer about the position): a worker thread; the feed comes back with what it holds
                let (back, outcome) = cx
                    .background_executor()
                    .spawn(async move {
                        let o = feed.poll();
                        (feed, o)
                    })
                    .await;
                feed = back;
                failures = if matches!(outcome, Outcome::Failed) { failures + 1 } else { 0 };
                let observation = outcome.observation();
                let keep = plan::keeps_last_reading(location, &outcome, good_at.map(|t| t.elapsed()));
                if observation.is_some() {
                    good_at = Some(Instant::now());
                }
                let alive = this.update(cx, |me, cx| {
                    if me.weather_gen != generation {
                        return false;
                    }
                    // a miss of the position-based weather leaves the last reading (and the island's width) as it is
                    if !keep {
                        me.weather = observation;
                        me.report_width(cx);
                        cx.notify();
                    }
                    true
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
                cx.background_executor().timer(plan::next_weather_refresh(&outcome, failures)).await;
            }
        })
        .detach();
    }
}

/// The width (logical px) to tell the host, if any: the content's width when it differs from the one told last.
fn width_to_report(reported: f32, wanted: f32) -> Option<f32> {
    ((wanted - reported).abs() > 0.5).then_some(wanted)
}

fn picture_icon(p: WeatherPicture) -> L {
    match p {
        WeatherPicture::Sun => L::Sun,
        WeatherPicture::Moon => L::Moon,
        WeatherPicture::CloudSun => L::CloudSun,
        WeatherPicture::CloudMoon => L::CloudMoon,
        WeatherPicture::Cloud => L::Cloud,
        WeatherPicture::Fog => L::CloudFog,
        WeatherPicture::Drizzle => L::CloudDrizzle,
        WeatherPicture::Rain => L::CloudRain,
        WeatherPicture::Snow => L::CloudSnow,
        WeatherPicture::Thunder => L::CloudLightning,
        WeatherPicture::Hail => L::CloudHail,
    }
}


/// Follows the pointer over the logo's `bounds` for the frame being painted: every mouse move says whether it is inside, and the
/// pointer leaving the window says it is not. Mouse capture while a button is down keeps the moves coming from outside the window.
fn pointer_probe(me: Entity<LeftIsland>, bounds: Bounds<Pixels>, window: &mut Window) {
    let moved = me.clone();
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble {
            let inside = bounds.contains(&e.position);
            moved.update(cx, |l, cx| l.logo_pointer(inside, cx));
        }
    });
    window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble {
            me.update(cx, |l, cx| l.logo_pointer(false, cx));
        }
    });
}

/// Whether a click is a primary activation (a left mouse click, a key, or a touch that was not held): GPUI's `on_click`
/// delivers non-left mouse clicks too, so controls that also handle a right click must ignore them (issue 3470).
fn is_left_click(ev: &ClickEvent) -> bool {
    match ev {
        ClickEvent::Mouse(click) => click.down.button == MouseButton::Left && click.up.button == MouseButton::Left,
        ClickEvent::Keyboard(_) => true,
        ClickEvent::Touch(click) => !click.long_press,
    }
}

/// What a click on the Start button does on `mon`'s dock: our Start panel opens or closes, or (ours switched off) Windows' Start,
/// by the Windows key. The screen's bottom-left corner does the same (`corners.rs`).
pub(super) fn press_start(mon: MonId, cx: &mut App) {
    if own_start(cx) {
        super::panel::toggle_start_on(mon, cx);
    } else {
        rf_win::dock::triggers::start_menu();
    }
}

/// Whether the logo and the search field open our own Start panel (the setting "rustyfiles Başlat menüsünü kullan"; on by default).
fn own_start(cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_none_or(|s| s.dock_own_start)
}

/// Whether hovering the Start logo grows it: follows the dock's magnification strength so both `Off` and `Highlight` keep it still (#3368).
fn start_hover_grows(magnify: crate::settings::DockMagnify) -> bool {
    magnify.strength() != rf_win::dock::magnify::Strength::Off
}

/// The island's small text: the toolkit's own `text_sm` at the default size (so the default dock is exactly what it was, whatever
/// that style's value is), and 14 dock units times the size factor at any other size.
fn text_14<E: Styled>(el: E, k: f32) -> E {
    if k == 1.0 { el.text_sm() } else { el.text_size(px(14. * k)) }
}

impl LeftIsland {
    fn sync_custom_icon(&mut self, path: &str, px_size: u32, cx: &mut Context<Self>) {
        let trimmed = path.trim();
        let is_svg = std::path::Path::new(trimmed).extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let key_px = if is_svg { px_size.clamp(24, 256) } else { 0 };
        if self.custom_icon_key.0 == trimmed && self.custom_icon_key.1 == key_px {
            return;
        }
        let path_changed = self.custom_icon_key.0 != trimmed;
        self.custom_icon_key = (trimmed.to_string(), key_px);
        self.custom_icon_gen = self.custom_icon_gen.wrapping_add(1);
        let seq = self.custom_icon_gen;
        if trimmed.is_empty() {
            self.custom_icon = None;
            return;
        }
        if path_changed {
            self.custom_icon = None;
        }
        let path_owned = trimmed.to_string();
        let decode_px = px_size.clamp(24, 256);
        cx.spawn(async move |this, cx| {
            let media = cx.background_executor().spawn(async move { start_button::load_custom_icon_media(&path_owned, decode_px) }).await;
            let _ = this.update(cx, |me, cx| {
                if me.custom_icon_gen == seq {
                    me.custom_icon = media;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Render for LeftIsland {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // (an island places its clicks, its magnification and its region from its left edge: it is not mirrored for a right-to-left
        // language, as a dock reads the same both ways; `i18n::set`)
        window.keep_left_to_right(true);
        // only the island whose Start panel is open shows what is typed in it (the others keep their word)
        let typed = (super::host::active(cx) == self.mon).then(|| super::panel::typed_text(cx)).flatten();
        let (pal, fallback) = super::host::frame_palette(&self.glass, window);
        // (while this row stands on the Start panel's grown glass it takes the panel's tone, not its own; issue 4160)
        let pal = if super::grow_host::island_fade(self.mon, Kind::Left, cx).is_some() { super::panel::palette(cx) } else { pal };
        let pressed = pal.pressed_fill().hsla();
        // (a button held down on the search field: a plate stronger than the hover's, so that the press can be seen)
        let plate = pal.press_plate().hsla();
        let drop_fill = pal.hover_fill().hsla();
        let secondary = pal.text_secondary().hsla();

        // the Start button: the plate, the logo's size and whether more frames are needed all come from its states at this moment
        self.sync_hover_grow(cx);
        let now = self.now_ms();
        let frames = self.button.frames(now);
        if self.button.moving(now) {
            window.request_animation_frame();
        }
        // a layout that changed the display's room (a monitor, a size) may take the condition line away or give it back: the width is
        // reported again from a task, never from inside this render
        if self.sync_room(cx) | self.sync_content(cx) || (self.wanted_length(cx) - self.reported).abs() > 0.5 {
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |me, cx| me.report_width(cx));
            })
            .detach();
        }
        let scale_factor = window.scale_factor();
        // While the panel's glass has grown out of this island (grow_host.rs) the island's own glass is put away and the island paints no
        // fill of its own; the row itself stays exactly as it is (the logo, the weather), except that the search field is the panel's
        // now: the island's window is never activated and cannot take keys, so the panel draws its own field in this place.
        let grown = super::grow_host::island_fade(self.mon, Kind::Left, cx);
        let fallback = fallback && grown.is_none();
        let field_hidden = grown.is_some_and(|g| g.field_hidden);
        // the panel's field widens over the weather's room while the Start panel is open: the weather fades with the glass's motion
        let weather_alpha = grown.map_or(1.0, |g| g.weather);
        if grown.is_some_and(|g| g.moving) {
            window.request_animation_frame();
        }
        // every length below is a dock unit (the default size's logical px) times the side islands' size factor
        let k = super::host::side_size_on(self.mon, cx);
        let me = cx.entity();
        let mon = self.mon;
        let logo_glass = self.glass.clone();
        let vertical = super::host::vertical(cx);
        let start_icon_path = cx.try_global::<crate::settings::Settings>().map(|s| s.dock_start_icon.clone()).unwrap_or_default();
        let icon_px = ((plan::LOGO * k * scale_factor * start_button::OVERSHOOT).ceil() as u32).clamp(24, 256);
        self.sync_custom_icon(&start_icon_path, icon_px, cx);
        let logo_el = if let Some(media) = self.custom_icon.as_ref() {
            let (img, next_ms) = if crate::settings::animations() {
                media.frame_at(now)
            } else {
                (&media.frames[0].image, None)
            };
            if let Some(wait_ms) = next_ms
                && !self.icon_timer_armed
            {
                self.icon_timer_armed = true;
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(wait_ms.clamp(16, 2000))).await;
                    let _ = this.update(cx, |me, cx| {
                        me.icon_timer_armed = false;
                        cx.notify();
                    });
                })
                .detach();
            }
            start_button::custom_logo(img.clone(), frames, k, scale_factor).into_any_element()
        } else {
            start_button::logo(frames, k, scale_factor, pal.mix, crate::seasonal::on_dock(cx), cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_start_logo_round)).into_any_element()
        };
        let logo = div()
            .id("dock-logo")
            .relative()
            .size(px(plan::LOGO * k))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(logo_el)
            .child(canvas(|_, _, _| (), move |bounds, _, window, _| pointer_probe(me, bounds, window)).absolute().size_full())
            .on_mouse_down(MouseButton::Left, cx.listener(|me, _, _, cx| me.logo_press(cx)))
            // A right click opens the Start button's own menu of system tools in a standalone pop-up window (issue 156).
            .on_mouse_up(MouseButton::Right, move |ev: &MouseUpEvent, _, cx| {
                // Shift+Right-click anywhere on the island opens the dock's own menu instead of Start's.
                if ev.modifiers.shift {
                    return;
                }
                cx.stop_propagation();
                super::sys_menu::open(mon, logo_glass.clone(), cx);
            })
            .on_mouse_up(MouseButton::Left, cx.listener(|me, _, _, cx| me.logo_release(true, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|me, _, _, cx| me.logo_release(false, cx)))
            // the user's click is the only thing that ever sends the Windows key (and only when our own Start is switched off);
            // right-clicking the logo opens `sys_menu` above, so ignore non-left clicks here (issue 3470)
            .on_click(move |ev, _, cx| {
                if is_left_click(ev) {
                    press_start(mon, cx);
                }
            });

        // on a narrow secondary monitor the field is a button: the search picture alone; the setting can make it a button anywhere, or
        // hide it (`plan::shown_search`)
        let shown = plan::shown_search(self.search);
        // (issue 907: "Start only on the main screen" leaves the button off the other screens' docks, the vertical dock aside)
        let show_logo = vertical || self.mon.is_home() || plan::secondary_logo(shown);
        let button = vertical || shown == Some(Search::Button);
        let search = shown.is_some().then(|| h_flex()
            .id("dock-search")
            .when(!vertical && show_logo, |d| d.ml(px(plan::LOGO_GAP * k)))
            .when(vertical, |d| d.mt(px(plan::LOGO_GAP * k)))
            .w(px(if button { plan::SEARCH_BUTTON } else { plan::SEARCH_W } * k))
            .h(px(if button { plan::SEARCH_BUTTON } else { plan::SEARCH_H } * k))
            .when(!button, |d| d.px(px(plan::FIELD_PAD_X * k)).gap(px(plan::FIELD_GAP * k)))
            .items_center()
            .when(button, |d| d.justify_center())
            .rounded_full()
            .bg(pal.field_fill().hsla())
            .relative()
            // the New Year's frost (seasonal.rs)
            .when(crate::seasonal::on_dock(cx), |d| d.child(crate::seasonal::frost(if button { plan::SEARCH_BUTTON } else { plan::SEARCH_H } * k / 2.0, pal.mix < 0.5)))
            // (away: the panel's field stands in its place, same size, same look, with the keyboard; this one keeps its room, so the
            // weather does not move, and takes the press for the panel's field, which lies under this window: the text cursor over it,
            // and a press gives the keyboard to the panel's field and does not close the panel)
            .when(field_hidden, |d| {
                d.opacity(0.0)
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| super::panel::focus_start_field(cx))
                    .on_mouse_down(MouseButton::Right, |ev, window, cx| {
                        cx.stop_propagation();
                        let pos = window.bounds().origin + ev.position;
                        cx.defer(move |cx| super::panel::start_field_context_menu(pos, cx));
                    })
            })
            .when(!field_hidden, |d| d.cursor_pointer().hover(move |s| s.bg(pressed)).active(move |s| s.bg(plate)))
            .child(Icon::new(L::Search).size(px(plan::FIELD_ICON * k)).text_color(secondary))
            // what is being typed in the panel above is shown here too; the panel's own field takes the keys (this window is never
            // activated, so it cannot)
            .when(!button, |d| {
                d.child(match typed {
                    Some(text) => text_14(div().flex_1().min_w_0().truncate(), k).child(text),
                    None => text_14(div(), k).text_color(secondary).child(t!("Ara")),
                })
            })
            .when(!field_hidden, |d| {
                d.on_click(move |ev, _, cx| {
                    if !is_left_click(ev) {
                        return;
                    }
                    // (HyperSearch when the setting says so: issue 41)
                    if own_start(cx) && !cx.global::<crate::settings::Settings>().dock_search_hypersearch {
                        super::panel::toggle_start_on(mon, cx);
                    } else {
                        super::actions::open_quick_search();
                    }
                })
                // The search pill is a button (not a text input while Start is closed), so right-clicking it offers an easy
                // target for the dock's context menu without needing to aim at the narrow edge padding.
                .on_mouse_up(MouseButton::Right, cx.listener(|me, _, _, cx| {
                    cx.stop_propagation();
                    me.open_glass_menu(cx);
                }))
            }));

        // the picture at the left of the temperature and, when the display has room, the condition in words under it
        let words = if vertical { None } else { self.condition_text() };
        let weather = self.weather.map(|o| {
            // the text column is exactly as wide as the plan says (the island's width is the sum), whatever the real font makes of the
            // words: a longer one is cut with an ellipsis inside the column and never pushes into the search field
            let column = px(plan::weather_text_width(&o.text(), words) * k);
            let text = match words {
                Some(words) => v_flex()
                    .w(column)
                    .flex_shrink_0()
                    .overflow_hidden()
                    .child(text_14(div(), k).line_height(px(17. * k)).child(o.text()))
                    .child(div().text_size(px(11. * k)).line_height(px(14. * k)).text_color(secondary).truncate().child(words))
                    .into_any_element(),
                None => text_14(div(), k).child(o.text()).into_any_element(),
            };
            h_flex()
                .when(!vertical, |d| d.ml(px(plan::WEATHER_GAP * k)).gap(px(plan::WEATHER_TEXT_GAP * k)))
                .when(vertical, |d| d.flex_col().mt(px(plan::WEATHER_GAP * k)).gap(px(2. * k)))
                .items_center()
                .opacity(weather_alpha)
                // (the panel's widened field lies under this part of the island's window: a press here is a press on that field)
                .when(field_hidden, |d| {
                    d.cursor_text()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| super::panel::focus_start_field(cx))
                        .on_mouse_down(MouseButton::Right, |ev, window, cx| {
                            cx.stop_propagation();
                            let pos = window.bounds().origin + ev.position;
                            cx.defer(move |cx| super::panel::start_field_context_menu(pos, cx));
                        })
                })
                .child(Icon::new(picture_icon(plan::weather_picture(o.code, o.is_day))).size(px(plan::WEATHER_ICON * k)).text_color(pal.text().hsla()))
                .child(text)
        });

        // The launchers at the island's right end: the island's own (apps dropped on it, which stand here whether they run or not)
        // and, with the setting, the middle island's pinned apps that are not running (issue 137). A click starts the app or brings
        // its window, a right click opens its menu, as on the middle island; a running one has the middle island's mark under it.
        let launchers = (self.pins_n > 0)
            .then(|| super::host::middle_island_on(self.mon, cx).map(|m| m.read(cx).left_pins(24.0 * k * scale_factor)))
            .flatten()
            .filter(|p| !p.is_empty())
            .map(|pins| {
                let hover = pal.hover_fill().hsla();
                // (the Start panel's field stops before the launchers, so they keep their place and take clicks while it is open:
                // only the weather fades into the room the field takes)
                let mut row = h_flex().when(!vertical, |d| d.ml(px(PIN_START_GAP * k))).when(vertical, |d| d.flex_col().mt(px(PIN_START_GAP * k))).gap(px(PIN_GAP * k)).items_center();
                for (i, (app, picture)) in pins.into_iter().enumerate() {
                    let glass = self.glass.clone();
                    let (for_click, for_menu, menu_pic) = (app.clone(), app.clone(), picture.clone());
                    let (for_carry, carry_pic) = (app.clone(), picture.clone());
                    let (for_preview, preview_pic) = (app.clone(), picture.clone());
                    let mon = self.mon;
                    let (running, in_front) = (app.running(), app.active);
                    let (dw, dh) = super::look::running_dot_size(in_front);
                    let dot = pal.running_dot(in_front).hsla();
                    let face: AnyElement = match picture {
                        Some(im) => gpui::img(im).size(px(24. * k)).into_any_element(),
                        None => text_14(div(), k).child(plan::initial(&app.name)).into_any_element(),
                    };
                    row = row.child(
                        div()
                            .id(("dock-left-pin", i))
                            .size(px(PIN * k))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8. * k))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .active(move |s| s.bg(plate))
                            .relative()
                            .child(face)
                            .when(running, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .when(!vertical, |d| d.bottom(px(1. * k)).left(px((PIN - dw) / 2. * k)).w(px(dw * k)).h(px(dh * k)))
                                        .when(vertical, |d| d.right(px(1. * k)).top(px((PIN - dw) / 2. * k)).w(px(dh * k)).h(px(dw * k)))
                                        .rounded_full()
                                        .bg(dot),
                                )
                            })
                            // a running app's windows, as over its icon on the middle island (the user, 2026-12-23: the left island's apps
                            // had no preview)
                            .on_hover(cx.listener(move |me, on: &bool, window, cx| me.launcher_hover(*on, &for_preview, &preview_pic, window, cx)))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |me, _: &MouseDownEvent, _, cx| me.launcher_pressed(for_carry.clone(), carry_pic.clone(), cx)))
                            .on_click(cx.listener(move |me, _, _, cx| {
                                // (the release that ended a drag is not a click on the launcher)
                                if std::mem::take(&mut me.swallow_click) {
                                    return;
                                }
                                // (the app comes forward: its preview goes, as on the middle island)
                                super::hover_preview::clicked(cx);
                                super::actions::click_app_reporting(&for_click, rf_win::dock::foreground_root(), |_| {})
                            }))
                            .on_mouse_up(MouseButton::Right, move |ev: &MouseUpEvent, window, cx| {
                                if ev.modifiers.shift {
                                    return;
                                }
                                cx.stop_propagation();
                                // (the menu is placed from the active dock's numbers: this dock is made the active one first, as the
                                // middle island does, or a launcher on one monitor opened its menu on the other)
                                if !super::host::claim_active(mon, cx) {
                                    super::panel::close(rf_win::dock::panel::CloseCause::ClickOutside, cx);
                                    super::host::force_active(mon, cx);
                                }
                                let anchor_x = if super::host::vertical(cx) { (f32::from(window.bounds().origin.y) + f32::from(ev.position.y)) * window.scale_factor() } else { (f32::from(window.bounds().origin.x) + f32::from(ev.position.x)) * window.scale_factor() };
                                super::app_menu::open(super::app_menu::MenuRequest { app: for_menu.clone(), icon: menu_pic.clone(), anchor_x, glass: glass.clone() }, cx);
                            }),
                    );
                }
                row
            });

        let lw = self.home_left_widget_layout(cx);
        let has_lw_before = !lw.before.is_empty();
        let has_lw_after = !lw.after.is_empty();
        let now_unix = if has_lw_before || has_lw_after { super::widgets_feed::now_unix_secs() } else { 0 };
        let build_left_widgets = |items: &[rf_core::dock_widget::ValidatedWidget], widths: &[f32]| {
            let mut row = h_flex()
                .flex_shrink_0()
                .items_center()
                .opacity(weather_alpha)
                .when(!vertical, |d| d.ml(px(plan::WEATHER_GAP * k)))
                .when(vertical, |d| d.flex_col().mt(px(plan::WEATHER_GAP * k)).w_full());
            for (i, (w, pill_w)) in items.iter().zip(widths).enumerate() {
                let id_click = w.id.clone();
                let pill = super::right::external_widget_pill(w, *pill_w, lw.mode, vertical, now_unix, pal, k, move |cx| {
                    super::panel::toggle_widget(&id_click, mon, cx);
                });
                row = row.child(
                    div()
                        .when(!vertical, |d| d.ml(px(if i == 0 { 0.0 } else { plan::RIGHT_GAP } * k)))
                        .when(vertical, |d| d.mt(px(if i == 0 { 0.0 } else { plan::RIGHT_GAP } * k)).w_full())
                        .child(pill),
                );
            }
            row
        };
        let widgets_before_row = has_lw_before.then(|| build_left_widgets(&lw.before, &lw.before_widths));
        let widgets_after_row = has_lw_after.then(|| build_left_widgets(&lw.after, &lw.after_widths));

        // the New Year's snow on the island's glass (seasonal.rs; the box is exactly the glass), none while the merged bar has it
        let snow = (grown.is_none() && crate::seasonal::on_dock(cx) && !self.glass.borrow().merged() && !super::snow_strip::covers(self.mon, cx))
            .then(|| crate::seasonal::snow_cap(None, rf_win::dock::layout::radius() * k, pal.mix < 0.5));
        // where an icon in the hand can go (`drop_hint.rs`: nothing at rest). The box is exactly the glass.
        let hint = super::drop_hint::overlay(super::drop_hint::left(cx), pal, None, px(rf_win::dock::layout::radius() * k), true);
        super::host::island_box(pal, fallback, k)
            .children(snow)
            .children(hint)
            // a right click on the glass between and around the controls (or Shift+Right-click anywhere on the island): dock menu
            // (the controls are told from the glass by their boxes, `empty.rs::left_controls`, which mirror the row below: padding,
            // logo, gap, field; change one, change both)
            .on_mouse_up(MouseButton::Right, cx.listener(|me, ev: &MouseUpEvent, _, cx| me.right_click(ev.position, ev.modifiers.shift, cx)))
            // a double click on the same glass shows the desktop (again: brings the windows back), as the island's menu says
            .on_mouse_down(MouseButton::Left, cx.listener(|me, ev: &MouseDownEvent, _, cx| me.left_down(ev.position, ev.click_count, cx)))
            // A shortcut, a program or a folder dropped anywhere on the island becomes one of its own launchers (from a file list,
            // the desktop, or the Start panel, whose classic apps are dragged as their shortcut files). The island lights up under it.
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(drop_fill).rounded(px(rf_win::dock::layout::radius() * k)))
            .on_drop(cx.listener(|_, paths: &ExternalPaths, _, cx| super::own_pins::pin_left_paths(paths.paths().to_vec(), cx)))
            .child(
                h_flex()
                    .size_full()
                    .when(!vertical, |d| d.px(px(plan::SIDE_PAD * k)))
                    .when(vertical, |d| d.flex_col().py(px(plan::SIDE_PAD * k)))
                    .items_center()
                    .when(show_logo, |d| d.child(logo))
                    .children(search)
                    .children(widgets_before_row)
                    .children(weather)
                    .children(widgets_after_row)
                    .children(launchers),
            )
    }
}

struct LeftWidgetLayout {
    before: Vec<rf_core::dock_widget::ValidatedWidget>,
    after: Vec<rf_core::dock_widget::ValidatedWidget>,
    mode: plan::WidgetDisplayMode,
    before_widths: Vec<f32>,
    after_widths: Vec<f32>,
}

impl Default for LeftWidgetLayout {
    fn default() -> Self {
        Self {
            before: Vec::new(),
            after: Vec::new(),
            mode: plan::WidgetDisplayMode::Full,
            before_widths: Vec::new(),
            after_widths: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{WeatherPicture, carry_begins, is_left_click, island_width, pin_boxes_from, picture_icon, start_hover_grows, width_to_report};

    #[test]
    fn a_pressed_launcher_is_in_the_hand_only_after_the_pointer_has_moved_away() {
        assert!(!carry_begins((100, 100), (100, 100)));
        assert!(!carry_begins((100, 100), (106, 94)), "a hand that trembles on a click is still a click");
        assert!(carry_begins((100, 100), (107, 100)));
        assert!(carry_begins((100, 100), (100, 90)));
    }

    #[test]
    fn start_logo_only_grows_when_magnification_grows_icons() {
        use crate::settings::DockMagnify;
        assert!(!start_hover_grows(DockMagnify::Off));
        assert!(!start_hover_grows(DockMagnify::Highlight));
        assert!(start_hover_grows(DockMagnify::Subtle));
        assert!(start_hover_grows(DockMagnify::Full));
    }

    #[test]
    fn only_primary_clicks_activate_start_and_search() {
        use gpui::{ClickEvent, KeyboardClickEvent, MouseButton, MouseClickEvent, MouseDownEvent, MouseUpEvent, TouchClickEvent};
        let mouse = |down, up| {
            ClickEvent::Mouse(MouseClickEvent {
                down: MouseDownEvent { button: down, ..Default::default() },
                up: MouseUpEvent { button: up, ..Default::default() },
            })
        };
        assert!(is_left_click(&mouse(MouseButton::Left, MouseButton::Left)));
        assert!(!is_left_click(&mouse(MouseButton::Right, MouseButton::Right)));
        assert!(!is_left_click(&mouse(MouseButton::Left, MouseButton::Right)));
        assert!(!is_left_click(&mouse(MouseButton::Right, MouseButton::Left)));
        assert!(!is_left_click(&mouse(MouseButton::Middle, MouseButton::Middle)));
        assert!(is_left_click(&ClickEvent::Keyboard(KeyboardClickEvent::default())));
        assert!(is_left_click(&ClickEvent::Touch(TouchClickEvent { long_press: false, ..Default::default() })));
        assert!(!is_left_click(&ClickEvent::Touch(TouchClickEvent { long_press: true, ..Default::default() })));
    }

    /// The width is told whenever the content needs a different one, also while the Start panel is grown out of the island: the row stays
    /// as it is and nothing of the panel stands under the island's window any more (the gear and the power button moved to the header).
    #[test]
    fn the_islands_width_is_told_when_it_changes_by_half_a_pixel_or_more() {
        assert_eq!(width_to_report(330.0, 372.0), Some(372.0));
        assert_eq!(width_to_report(330.0, 330.2), None, "a change below half a pixel is no change");
        assert_eq!(width_to_report(372.0, 330.0), Some(330.0));
    }

    #[test]
    fn a_secondary_island_holds_its_launchers_inside_its_width() {
        use rf_win::dock::monitors::Search;
        // issue 3072: the launchers stand on the other monitors too, after the logo and the search and inside the island's width
        for search in [Search::Field, Search::Button] {
            let base = super::plan::left_width_secondary(search);
            let boxes = pin_boxes_from(base, 2);
            assert_eq!(boxes.len(), 2);
            assert!(boxes[0][0] > base - super::plan::SIDE_PAD, "{search:?}: the first launcher stands after the search");
            let last = boxes.last().unwrap();
            assert_eq!(last[0] + last[2] + super::plan::SIDE_PAD, island_width(base, 2), "{search:?}: the last launcher ends one padding before the edge");
            assert_eq!(island_width(base, 0), base, "{search:?}: no launchers, no extra width");
        }
    }

    #[test]
    fn different_conditions_get_different_pictures() {
        use WeatherPicture::*;
        let all = [Sun, Moon, CloudSun, CloudMoon, Cloud, Fog, Drizzle, Rain, Snow, Thunder, Hail];
        let icons: std::collections::HashSet<_> = all.iter().map(|p| format!("{:?}", picture_icon(*p))).collect();
        assert_eq!(icons.len(), all.len(), "two conditions share a picture");
    }
}
