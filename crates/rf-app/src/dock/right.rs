//! The right island: a network and a volume symbol (they show the real state and open our own control centre, `control_centre.rs`;
//! with "rustyfiles denetim merkezini kullan" off they open Windows' quick settings as before), a thin separator, the time and the date in two
//! lines (they open our own calendar panel, `cal_view.rs`; Windows' notification centre and calendar with "rustyfiles takvimini kullan"
//! off) and a bell (our own notification panel, `notif_view.rs`, with a badge carrying the count of notifications while there are
//! any; Windows' notification centre with "rustyfiles bildirim panelini kullan" off). All of it is the user's
//! own click on that element; nothing here ever presses a key by itself.
//!
//! THE SYMBOLS follow the system: the volume symbol is the level in steps, muted, or no sound device; the network symbol is Ethernet,
//! Wi-Fi in four strengths, or not connected (`sysstate.rs` keeps the sources, which call back when Windows says something changed).
//!
//! THE ISLAND'S OWN BUTTONS are those two symbols, Windows Security and safe removal (while a removable drive holds a volume). Their
//! order and which of them are shown are the user's (Settings > Dock > "Durum simgeleri"; `rf_win::dock::status_order`). A button
//! can also be DRAGGED to another place among them, as the programs' tray icons beside them are: the press is followed by looks at
//! the pointer (`tray_strip::step`, the same rule and the same four logical px before a press is a drag), the dragged button is drawn
//! faint, a thin mark in the accent colour shows where it would land, and the release writes the new order to the settings. A press
//! that never became a drag is the button's click.
//!
//! ON A SECONDARY MONITOR (`mon` is not the home dock) the island holds the clock and the bell only: the tray strip, the network and
//! volume symbols and the separator after them stay on the primary monitor's, as on Windows' secondary taskbars; on a narrow monitor the
//! bell goes too (`rf_win::dock::monitors::content`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use rf_ui::{Icon, IconName as L};
use gpui::*;
use rf_ui::{FluentBuilder as _, h_flex, v_flex};
use rf_win::dock::clock::{self, ClockLines};
use rf_win::dock::monitors::Content;
use rf_win::dock::panel as geo;
use rf_win::dock::status_order::{self, Status};
use rf_win::dock::tray_strip::{self as ts, PointerButton, Press, Step};

use super::backdrop::IslandGlass;
use super::host::{Kind, MonId};
use super::look::Palette;
use super::plan;

pub struct RightIsland {
    glass: Rc<RefCell<IslandGlass>>,
    /// The monitor whose dock this island is on.
    mon: MonId,
    /// What the host's layout last said this island holds (the bell may be gone on a narrow secondary monitor).
    content: Content,
    lines: ClockLines,
    /// The clock shows the seconds (`dock_clock_seconds`), as the island last read the setting.
    seconds: bool,
    /// The task that keeps the clock on time; replaced (and so ended) when `seconds` changes.
    clock_task: Option<Task<()>>,
    /// Wakes on the next external widget countdown boundary (dropped when no widget has a countdown).
    widget_countdown_task: Option<Task<()>>,
    reported: f32,
    /// What the tray strip adds to the island's width (logical px; 0 without one).
    tray_extra: f32,
    /// The keys, once the keyboard is in the tray strip (`tray_strip::focus_strip`). Made when the island first draws a strip: without
    /// one the island tracks no focus at all, so it behaves as it did before the strip existed.
    focus: Option<FocusHandle>,
    /// The drives have been read once: the first reading also tells the host the island's width with its own buttons.
    drives_read: bool,
    /// One of the island's own buttons is held, or dragged to another place.
    status_press: Option<StatusPress>,
    /// The input language of the window in front and how many keyboard layouts the user has (`rf_win::inputlang`; the primary
    /// monitor's island reads it). The button is there with two input methods or more, and the IME's mode while the window in front
    /// types through an IME.
    lang: rf_win::inputlang::Current,
    /// The own control the pointer rests on, for its tooltip (`own_hover`).
    tip_on: Option<OwnTip>,
    /// The icons of the IMEs the button has shown, by text service (`rf_win::inputlang::ImeTool::clsid`): read once each, on a worker.
    ime_icons: std::collections::HashMap<String, Option<std::sync::Arc<RenderImage>>>,
    /// A part of a wheel notch turned over the volume symbol and not used yet (a touchpad turns in small parts).
    vol_rest: f32,
}

/// A button held on one of the island's own buttons, from the press to the release.
struct StatusPress {
    which: Status,
    press: Press,
    /// While it is dragged: where it would be put, an index into the buttons the island shows (`status_order::drop_index`); `None`
    /// while the pointer is away from the island (a release there changes nothing).
    target: Option<usize>,
}

/// The right island's symbols (network, volume, the bell…), dock units: sized to sit within the 20-unit separator
/// height and balance with the 16-unit tray icons, language label, and two-line clock inside the 32-unit button.
const STATUS_GLYPH: f32 = 18.0;
/// The bell's badge, dock units (issue 1953: the 8-unit dot was easy to miss): macOS' dock badge, an accent pill over the glyph's
/// top-right corner with the count of notifications in it. As tall as a digit needs, never narrower than it is tall, and as wide as
/// its digits are.
const BELL_BADGE_H: f32 = 14.0;
const BELL_BADGE_PAD: f32 = 3.5;
const BELL_BADGE_TEXT: f32 = 10.0;
const BELL_BADGE_TOP: f32 = 0.0;
const BELL_BADGE_RIGHT: f32 = 0.0;
/// From this many notifications the badge reads "99+": a fourth digit would not fit inside the button.
const BELL_BADGE_MAX: usize = 99;

/// How often the pointer is looked at while one of the island's own buttons is held (the tray strip's rate).
const STATUS_POLL: Duration = Duration::from_millis(16);

/// The size the IMEs' icons are read at, device px (drawn at 20 units on the input language's button and 20 px in its list: sharp up
/// to about 160 % scale, and still clear above it).
const IME_ICON_PX: u32 = 32;

/// How often the removable drives are looked at (off the UI thread: a few system calls).
const DRIVES_EVERY: Duration = Duration::from_secs(3);

/// How often the input language of the window in front is looked at while its button is shown (off the UI thread: three system
/// calls, and two short questions to the IME with a Japanese, Chinese or Korean layout; the island hears of it only when it changed).
const LANG_EVERY: Duration = Duration::from_millis(350);
/// The same with one layout without an IME: only whether a second one was added.
const LANG_IDLE: Duration = Duration::from_secs(5);
/// The longest the worker looks without telling the island anything (the island may be gone: then the looking ends).
const LANG_ROUND: Duration = Duration::from_secs(10);

impl RightIsland {
    pub fn new(glass: Rc<RefCell<IslandGlass>>, mon: MonId, lines: ClockLines, content: Content, cx: &mut Context<Self>) -> Self {
        let reported = if mon.is_home() { plan::right_width(&lines) } else { plan::right_width_secondary(plan::clock_width(&lines), content.bell) };
        // The island's own safe-removal button (and Windows Security, beside the network and volume
        // symbols, as ours and not as Windows' notification icons, which reach a taskbar that is not Explorer's only by luck). It is
        // there while a removable drive holds a volume and opens OUR panel with the drives (`eject_view.rs`). The drives are read
        // every few seconds on a worker thread, and the island is drawn again only when they changed.
        if mon.is_home() {
            cx.spawn(async move |this, cx| {
                loop {
                    let drives = cx.background_executor().spawn(async { super::eject_view::read_drives() }).await;
                    if this.update(cx, |me, cx| me.set_drives(drives, cx)).is_err() {
                        break;
                    }
                    cx.background_executor().timer(DRIVES_EVERY).await;
                }
            })
            .detach();
            // The input language of the window in front (issue 21: "i don't see language switcher icon"). Read on a worker, which
            // comes back when it changed (or after a while, so that the looking ends with the island).
            cx.spawn(async move |this, cx| {
                let mut last = rf_win::inputlang::Current::default();
                loop {
                    let (prev, timers) = (last.clone(), cx.background_executor().clone());
                    let now = cx
                        .background_executor()
                        .spawn(async move {
                            let (began, mut empty) = (std::time::Instant::now(), 0);
                            loop {
                                let mut now = read_language();
                                // (no window in front for a moment, as between two windows, is not a change of language; for two
                                // readings in a row it is the desktop, and the IME's mode becomes "×", as on Windows' taskbar)
                                empty = if now.no_window { empty + 1 } else { 0 };
                                now.no_window = empty >= 2;
                                let same = now.no_window == prev.no_window && now.layouts == prev.layouts && now.methods == prev.methods && now.has_ime == prev.has_ime && ((now.code == prev.code && now.ime == prev.ime && now.mode == prev.mode && now.ime_layout == prev.ime_layout && now.tool == prev.tool) || now.code.is_empty());
                                if !same || began.elapsed() >= LANG_ROUND {
                                    return now;
                                }
                                timers.timer(if now.shown() { LANG_EVERY } else { LANG_IDLE }).await;
                            }
                        })
                        .await;
                    let Ok(kept) = this.update(cx, |me, cx| me.set_language(now, cx)) else { break };
                    last = kept;
                }
            })
            .detach();
        }
        let mut island = RightIsland { glass, mon, content, lines, seconds: clock_seconds_on(cx), clock_task: None, widget_countdown_task: None, reported, tray_extra: 0.0, focus: None, drives_read: false, status_press: None, lang: Default::default(), vol_rest: 0.0, tip_on: None, ime_icons: Default::default() };
        cx.observe_global::<super::sysstate::SysState>(|_, cx| cx.notify()).detach();
        if mon.is_home() {
            cx.observe_global::<super::widgets_feed::DockWidgets>(|me, cx| me.widgets_changed(cx)).detach();
            island.sync_widget_timer(cx);
        }
        island.start_clock(cx);
        island
    }

    /// The clock follows the wall clock: one wake-up per minute (per second when it shows the seconds), a moment after it changes.
    fn start_clock(&mut self, cx: &mut Context<Self>) {
        let seconds = self.seconds;
        self.clock_task = Some(cx.spawn(async move |this, cx| {
            loop {
                let now = clock::local_time();
                let wait = if seconds { super::cal_view::ms_to_next_second(now.millisecond) + 5 } else { u64::from(clock::ms_until_next_minute(&now)) + 50 };
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                if this.update(cx, |me, cx| me.refresh_clock(cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// The settings were read again: the seconds or the date may have been switched on or off.
    pub fn clock_setting_changed(&mut self, cx: &mut Context<Self>) {
        let seconds = clock_seconds_on(cx);
        if seconds != self.seconds {
            self.seconds = seconds;
            self.start_clock(cx);
        }
        // (the lines are read again either way: the date's switch needs no new timer, and lines that did not change draw nothing)
        self.refresh_clock(cx);
    }

    /// The input language was read: the button follows it. A reading without a window in front keeps the name that was shown.
    /// Returns what the island now holds.
    fn set_language(&mut self, mut now: rf_win::inputlang::Current, cx: &mut Context<Self>) -> rf_win::inputlang::Current {
        if now.code.is_empty() && now.shown() {
            now.code = self.lang.code.clone();
            now.ime = self.lang.ime.clone();
            now.mode = self.lang.mode;
            now.ime_layout = self.lang.ime_layout;
            now.tool = self.lang.tool.clone();
            // (the desktop in front with an IME in use: nothing to type in, the mode is a cross (`ime_off`), and the window's mode is
            // not kept; the IME's button stays. A reading that has not seen the desktop twice yet, as the first of the worker's next
            // round, keeps it.)
            now.no_window |= self.lang.no_window;
            if now.no_window && now.ime_layout {
                (now.ime, now.mode) = (String::new(), None);
            }
        }
        // The input language's picture with an IME: the IME in use by its own icon, as Windows' taskbar shows it (read from the IME's
        // file once, on a worker).
        if let Some(tool) = now.tool.clone()
            && !self.ime_icons.contains_key(&tool.clsid)
        {
            self.ime_icons.insert(tool.clsid.clone(), None);
            cx.spawn(async move |this, cx| {
                let bgra = cx
                    .background_executor()
                    .spawn(async move {
                        let (file, index) = tool.icon.clone()?;
                        super::icons::load_bgra(&[rf_win::dock::IconSource::Resource { file, index }], IME_ICON_PX)
                    })
                    .await;
                let _ = this.update(cx, |me, cx| {
                    if let Some(img) = bgra.and_then(super::icons::to_image) {
                        me.ime_icons.insert(tool.clsid.clone(), Some(img));
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        if now != self.lang {
            // HyperIsland says the new keyboard language (Win+Space, the language bar): a change of the language itself, not of an
            // IME's mode, and not the first reading
            if !now.code.is_empty() && !self.lang.code.is_empty() && now.code != self.lang.code {
                let code = now.code.clone();
                cx.defer(move |cx| super::hyperisland::sources::push(rf_win::dock::hyperisland::Activity::Language { code }, cx));
            }
            self.lang = now;
            // (the button comes and goes with the second layout: the island's width follows, as with the drives)
            self.drives_changed(cx);
            // The tip over the IME's mode says the new mode at once, as the volume's says its new level: the mode also changes while
            // the pointer rests on it (the IME's key, or the desktop clicked), and the tip kept the old name. Only the text of a tip
            // already shown, and only with the pointer on the button: the island is not always told the pointer left (`tip_on` may
            // be stale), and a tip opened from here then stood where the pointer was not. After this update, not inside it (issue
            // 193: showing the tip reads this island).
            if self.tip_on.as_ref() == Some(&OwnTip::Status(Status::ImeMode))
                && let Some(anchor) = self.own_anchor(OwnTip::Status(Status::ImeMode), cx)
                && geo::cursor().is_some_and(|(x, y)| anchor.rect.contains(x, y))
            {
                cx.defer(move |cx| super::tray_tip::update(Some(anchor), cx));
            }
        }
        self.lang.clone()
    }

    /// A click on the IME's mode: what a click on Windows' own symbol does, a Japanese IME on or off (あ/A), a Chinese or Korean one
    /// between its letters and Latin ones (中/英, 가/A; `rf_win::inputlang::toggled`). The IME is asked with a short time limit: on a
    /// worker, and the island shows what it reads after.
    fn toggle_ime(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let now = cx.background_executor().spawn(async { (rf_win::inputlang::toggle_foreground_ime(), read_language()) }).await;
            if !now.0 {
                log::info!("dock: the IME was not turned on or off (no window in front, no IME, or it did not answer)");
            }
            let _ = this.update(cx, |me, cx| me.set_language(now.1, cx));
        })
        .detach();
    }

    /// The island's own buttons to draw now, in the user's order and without the ones the user hid (the settings `dock_status_order`
    /// and `dock_status_hidden`; `status_order::drawn`: the IME's mode with the input language). Safe removal is among them only while
    /// there is something to remove. They are the primary monitor's: a secondary monitor's island has none.
    fn status_buttons(&self, cx: &App) -> Vec<Status> {
        if !self.mon.is_home() {
            return Vec::new();
        }
        let (removable, languages, mode) = (!super::eject_view::drives(cx).is_empty(), self.lang.languages(), !self.lang.ime.is_empty() || self.ime_off());
        let list = match cx.try_global::<crate::settings::Settings>() {
            Some(s) => status_order::drawn(&s.dock_status_order, &s.dock_status_hidden, removable, languages, mode, super::sysstate::has_battery(cx)),
            None => status_order::drawn(&[], &[], removable, languages, mode, super::sysstate::has_battery(cx)),
        };
        // the tray strip leaves Windows' own icon out while its button is drawn here, and takes it back when the user hides the
        // button, so the icon falls back to the strip and its ^ panel instead of vanishing from both (issue 2741)
        let buttons = rf_win::trayhost::own_icons::OwnButtons {
            volume: list.contains(&Status::Volume),
            network: list.contains(&Status::Network),
            power: list.contains(&Status::Battery),
        };
        super::tray_feed::set_buttons_shown(buttons, list.contains(&Status::Security));
        list
    }

    /// Nothing can be typed in while an IME is in use (the desktop in front): the IME's mode is a cross, as on Windows' taskbar.
    fn ime_off(&self) -> bool {
        self.lang.no_window && self.lang.ime_layout
    }

    /// The icon of the IME in use, once it was read: the input language's picture while the window in front types through an IME.
    fn lang_icon(&self) -> Option<std::sync::Arc<RenderImage>> {
        self.lang.tool.as_ref().and_then(|t| self.ime_icons.get(&t.clsid).cloned().flatten())
    }

    /// The drives were read (by this island's own look every few seconds): kept where the panel reads them too, and when they
    /// changed the island's width and picture follow.
    fn set_drives(&mut self, drives: Vec<(char, String)>, cx: &mut Context<Self>) {
        // a drive that came after the first read (not one that was there when the dock started): AutoPlay, when we are the shell
        if self.drives_read {
            let before: Vec<char> = super::eject_view::drives(cx).iter().map(|(l, _)| *l).collect();
            for (letter, _) in drives.iter().filter(|(l, _)| !before.contains(l)) {
                crate::shell::autoplay::arrived(*letter);
            }
        }
        let changed = super::eject_view::set_drives(drives, cx);
        if changed || !self.drives_read {
            self.drives_read = true;
            self.drives_changed(cx);
        }
    }

    /// The island's own buttons on the screen (device px): the first one's left edge, the distance from one's left edge to the next
    /// one's, a button's width, and the glass they stand in as it is drawn now.
    fn status_geo(&self, cx: &App) -> Option<(i32, i32, i32, rf_win::dock::layout::Rect)> {
        let glass = rf_win::dock::layout::edge_axes(super::host::current_glass_rect_on(self.mon, Kind::Right, cx)?, super::host::dock_edge(cx));
        let unit = super::host::side_unit_on(self.mon, cx)?;
        let u = |v: f32| rf_win::dock::layout::px(v, unit);
        let start_extra = if self.mon.is_home() { plan::widgets_block_of(&self.home_widget_layout(cx).start_widths) } else { 0.0 };
        Some((glass.left + u(plan::SIDE_PAD + start_extra + self.tray_extra), u(plan::BUTTON + plan::RIGHT_GAP), u(plan::BUTTON), glass))
    }

    /// Where the pointer at `cursor` would put a dragged button: `None` when it is away from the island (more than the island's
    /// height above or below it, or more than a button beside it).
    fn status_target(&self, cursor: (i32, i32), cx: &App) -> Option<usize> {
        let cursor = if super::host::vertical(cx) { (cursor.1, cursor.0) } else { cursor };
        let (first, step, button, glass) = self.status_geo(cx)?;
        let near = cursor.1 >= glass.top - glass.height() && cursor.1 < glass.bottom + glass.height() && cursor.0 >= glass.left - step && cursor.0 < glass.right + step;
        near.then(|| status_order::drop_index(self.status_buttons(cx).len(), first, step, button, cursor.0))
    }

    /// Whether the pointer at `cursor` is on this button.
    fn status_hit(&self, which: Status, cursor: (i32, i32), cx: &App) -> bool {
        let cursor = if super::host::vertical(cx) { (cursor.1, cursor.0) } else { cursor };
        let Some((first, step, button, glass)) = self.status_geo(cx) else { return false };
        let Some(i) = self.status_buttons(cx).iter().position(|s| *s == which) else { return false };
        // (a wider battery block moves the buttons after it and is wider itself: `status_widths`)
        let Some(unit) = super::host::side_unit_on(self.mon, cx) else { return false };
        let widths = self.status_widths(cx);
        let extra = |w: f32| rf_win::dock::layout::px(w - plan::BUTTON, unit);
        let left = first + i as i32 * step + widths[..i].iter().map(|w| extra(*w)).sum::<i32>();
        rf_win::dock::layout::Rect::from_xywh(left, glass.top + (glass.height() - button) / 2, button + extra(widths[i]), button).contains(cursor.0, cursor.1)
    }

    /// The widths of the island's own buttons, in their order (dock units): `plan::BUTTON`, and the battery block's wider one
    /// (`plan::BATTERY_BLOCK_BUTTON`) with `dock_battery_block` on a horizontal dock (along a side edge the column keeps its width,
    /// and the block's button stays square).
    fn status_widths(&self, cx: &App) -> Vec<f32> {
        let block = battery_block_wide(cx);
        self.status_buttons(cx).iter().map(|s| if *s == Status::Battery && block { plan::BATTERY_BLOCK_BUTTON } else { plan::BUTTON }).collect()
    }

    /// The left button went down on one of the island's own buttons: the pointer is looked at until it is up again.
    fn status_down(&mut self, which: Status, count: usize, cx: &mut Context<Self>) {
        // (a second button pressed while one is held is ignored)
        if self.status_press.is_some() {
            return;
        }
        let Some(at) = geo::cursor() else { return };
        self.status_press = Some(StatusPress { which, press: Press { button: PointerButton::Left, count, at, dragging: false }, target: None });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(STATUS_POLL).await;
                if !this.update(cx, |me, cx| me.status_poll(cx)).unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
    }

    /// One look at the held button. False when the press is over: a drag that ended on the island wrote the new order, a press that
    /// never became a drag and ended on its button was that button's click.
    fn status_poll(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(mut sp) = self.status_press.take() else { return false };
        let cursor = geo::cursor().unwrap_or(sp.press.at);
        let scale = super::host::home_work(cx).map_or(1.0, |(s, _)| s);
        match ts::step(&mut sp.press, cursor, geo::any_button_down(), scale) {
            Step::Idle => {
                self.status_press = Some(sp);
                true
            }
            step @ (Step::DragBegan | Step::DragMove) => {
                let target = self.status_target(cursor, cx);
                if step == Step::DragBegan || target != sp.target {
                    cx.notify();
                }
                sp.target = target;
                self.status_press = Some(sp);
                true
            }
            Step::Released { dragged } => {
                if dragged {
                    let new = self.status_target(cursor, cx).and_then(|insert| {
                        let saved = cx.try_global::<crate::settings::Settings>().map(|s| s.dock_status_order.clone()).unwrap_or_default();
                        status_order::dropped(&saved, &self.status_buttons(cx), sp.which, insert)
                    });
                    if let Some(new) = new {
                        // (this process's own change of the settings: the save writes this key on top of the file as it is now)
                        crate::settings::update(cx, move |s| s.dock_status_order = new);
                    }
                } else if self.status_hit(sp.which, cursor, cx) {
                    if sp.which == Status::Language {
                        self.open_methods_menu(cx);
                    } else if sp.which == Status::ImeMode {
                        self.toggle_ime(cx);
                    } else {
                        run_status(sp.which, cx);
                    }
                }
                cx.notify();
                false
            }
        }
    }

    /// The island's own buttons changed (the removable drives were read here or one was removed from the panel, or the settings gave
    /// them another order or hid one): the island's width and its picture follow.
    pub fn drives_changed(&mut self, cx: &mut Context<Self>) {
        let w = self.wanted_width(cx);
        if (w - self.reported).abs() > 0.5 {
            self.reported = w;
            super::host::set_width(self.mon, Kind::Right, w, cx);
        }
        cx.notify();
    }

    /// External Dock widgets changed (or the feature was toggled off): refresh the countdown timer,
    /// report any width delta > 0.5 px, and redraw.
    pub fn widgets_changed(&mut self, cx: &mut Context<Self>) {
        self.sync_widget_timer(cx);
        let w = self.wanted_width(cx);
        if (w - self.reported).abs() > 0.5 {
            self.reported = w;
            super::host::set_width(self.mon, Kind::Right, w, cx);
        }
        cx.notify();
    }

    /// Runs a single wall-clock-aligned timer for the earliest external widget countdown tick.
    /// Dropped completely when no active widget has a countdown.
    fn sync_widget_timer(&mut self, cx: &mut Context<Self>) {
        if !self.mon.is_home() {
            self.widget_countdown_task = None;
            return;
        }
        let now_ms = super::widgets_feed::now_unix_ms();
        let next_ms = super::widgets_feed::list(cx)
            .iter()
            .filter(|w| w.slot == rf_core::dock_widget::WidgetSlot::Right)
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
                let w = me.wanted_width(cx);
                if (w - me.reported).abs() > 0.5 {
                    me.reported = w;
                    super::host::set_width(me.mon, Kind::Right, w, cx);
                }
                cx.notify();
            });
        }));
    }

    /// Computes active right-island external widgets split into before-clock and after-clock groups,
    /// their shared display mode, and their pill widths on the home dock.
    fn home_widget_layout(&self, cx: &App) -> RightWidgetLayout {
        if !self.mon.is_home() {
            return RightWidgetLayout::default();
        }
        let all: Vec<rf_core::dock_widget::ValidatedWidget> = super::widgets_feed::list(cx)
            .into_iter()
            .filter(|w| w.slot == rf_core::dock_widget::WidgetSlot::Right)
            .collect();
        if all.is_empty() {
            return RightWidgetLayout::default();
        }
        let mut start = Vec::new();
        let mut before = Vec::new();
        let mut after = Vec::new();
        for w in all {
            match w.position {
                rf_core::dock_widget::WidgetPosition::Start => start.push(w),
                rf_core::dock_widget::WidgetPosition::After => after.push(w),
                rf_core::dock_widget::WidgetPosition::Before | rf_core::dock_widget::WidgetPosition::Other => before.push(w),
            }
        }
        if super::host::vertical(cx) {
            let start_widths = vec![plan::CLOCK_H; start.len()];
            let before_widths = vec![plan::CLOCK_H; before.len()];
            let after_widths = vec![plan::CLOCK_H; after.len()];
            return RightWidgetLayout {
                start,
                before,
                after,
                mode: plan::WidgetDisplayMode::Compact,
                start_widths,
                before_widths,
                after_widths,
            };
        }
        let now = super::widgets_feed::now_unix_secs();
        let widths_for = |items: &[rf_core::dock_widget::ValidatedWidget], mode| -> Vec<f32> {
            items
                .iter()
                .map(|w| {
                    let sub = widget_secondary_text(w, now);
                    plan::widget_pill_width(w, sub.as_deref(), mode)
                })
                .collect()
        };
        let start_full = widths_for(&start, plan::WidgetDisplayMode::Full);
        let before_full = widths_for(&before, plan::WidgetDisplayMode::Full);
        let after_full = widths_for(&after, plan::WidgetDisplayMode::Full);
        let start_compact = widths_for(&start, plan::WidgetDisplayMode::Compact);
        let before_compact = widths_for(&before, plan::WidgetDisplayMode::Compact);
        let after_compact = widths_for(&after, plan::WidgetDisplayMode::Compact);
        let full_extra = plan::widgets_block_of(&start_full) + plan::widgets_block_of(&before_full) + plan::widgets_after_block_of(&after_full);
        let compact_extra = plan::widgets_block_of(&start_compact) + plan::widgets_block_of(&before_compact) + plan::widgets_after_block_of(&after_compact);
        let mode = match super::host::widget_room(cx) {
            Some((display, left, middle)) => {
                let right_base = plan::right_width_with(&self.lines, &self.status_widths(cx)) + self.tray_extra + if show_desktop_on(cx) { plan::SHOW_DESKTOP_EXTRA } else { 0.0 };
                plan::choose_widget_mode(display, left, middle, right_base, full_extra, compact_extra)
            }
            None => plan::WidgetDisplayMode::Full,
        };
        let (start_widths, before_widths, after_widths) = match mode {
            plan::WidgetDisplayMode::Full => (start_full, before_full, after_full),
            plan::WidgetDisplayMode::Compact => (start_compact, before_compact, after_compact),
            plan::WidgetDisplayMode::IconOnly => (vec![plan::BUTTON; start.len()], vec![plan::BUTTON; before.len()], vec![plan::BUTTON; after.len()]),
        };
        RightWidgetLayout { start, before, after, mode, start_widths, before_widths, after_widths }
    }

    /// The width the content needs now (logical px). The primary monitor's: the symbols, the clock and the bell, and the tray strip's
    /// room; a secondary monitor's: the clock and, when there is room, the bell.
    fn wanted_width(&self, cx: &App) -> f32 {
        let wl = self.home_widget_layout(cx);
        let widgets_extra = plan::widgets_block_of(&wl.start_widths) + plan::widgets_block_of(&wl.before_widths) + plan::widgets_after_block_of(&wl.after_widths);
        if super::host::vertical(cx) {
            let buttons = self.status_buttons(cx).len();
            let status = plan::status_block(buttons);
            // (the clock's length along the edge is its packed lines' height, never less than the horizontal block's, issue 1932)
            let clock = plan::vertical_height(&self.lines, plan::vertical_room(super::host::side_height_on(self.mon, cx))).max(plan::CLOCK_H);
            return 2.0 * plan::SIDE_PAD + status + widgets_extra + clock + self.tray_extra + if self.content.bell { plan::RIGHT_GAP + plan::BUTTON } else { 0.0 } + if self.mon.is_home() && show_desktop_on(cx) { plan::SHOW_DESKTOP_EXTRA } else { 0.0 };
        }
        if self.mon.is_home() {
            plan::right_width_with_widgets(&self.lines, &self.status_widths(cx), &wl.start_widths, &wl.before_widths, &wl.after_widths) + self.tray_extra + if show_desktop_on(cx) { plan::SHOW_DESKTOP_EXTRA } else { 0.0 }
        } else {
            plan::right_width_secondary(plan::clock_width(&self.lines), self.content.bell)
        }
    }

    /// The vertical clock block's length along the edge (dock units): its packed lines' height, never less than the horizontal
    /// block's (issue 1932 — the block used to be [`plan::CLOCK_H`] whatever the lines needed, so the wrapped extra lines spilled
    /// out of it).
    fn vertical_clock_h(&self, cx: &App) -> f32 {
        plan::vertical_height(&self.lines, plan::vertical_room(super::host::side_height_on(self.mon, cx))).max(plan::CLOCK_H)
    }

    /// The host's layout may have changed what this island holds (the bell, by the monitor's width): true when it did.
    fn sync_content(&mut self, cx: &App) -> bool {
        let content = super::host::content_on(self.mon, cx);
        std::mem::replace(&mut self.content, content) != content
    }

    /// Reads the time and the user's formats again (a minute or a second went by, or the system time or zone changed).
    pub fn refresh_clock(&mut self, cx: &mut Context<Self>) {
        let lines = clock_lines(self.seconds, cx);
        if lines != self.lines {
            self.lines = lines;
            let w = self.wanted_width(cx);
            if (w - self.reported).abs() > 0.5 {
                self.reported = w;
                super::host::set_width(self.mon, Kind::Right, w, cx);
            }
            cx.notify();
        }
    }

    /// The tray strip needs `extra` logical px of the island's width (0: it has gone). All three islands are placed again.
    pub fn set_tray_extra(&mut self, extra: f32, cx: &mut Context<Self>) {
        if (extra - self.tray_extra).abs() < 0.01 {
            return;
        }
        self.tray_extra = extra;
        let w = self.wanted_width(cx);
        if (w - self.reported).abs() > 0.5 {
            self.reported = w;
            super::host::set_width(self.mon, Kind::Right, w, cx);
        }
        cx.notify();
    }

    /// A right click at `at` (the window's logical px): the island's menu for what is there (`island_menu`): the empty glass (or
    /// anywhere on the island with Shift held, or a plain right click on the overflow chevron), one of the island's own symbols, the
    /// clock or the bell. Without Shift, a tray icon's right click is its program's: nothing here. The volume symbol's right click
    /// is its menu (sound settings, volume mixer) only with its switch on; off, it is the output devices (`open_output_devices`).
    fn right_click(&mut self, at: Point<Pixels>, shift: bool, cx: &mut Context<Self>) {
        let spot = if shift {
            super::island_menu::Spot::Glass
        } else {
            let Some(spot) = self.spot_at(at, true, cx) else { return };
            if spot == super::island_menu::Spot::Status(Status::Volume) && !volume_right_click_opens_menu(cx) {
                return;
            }
            spot
        };
        let Some((x, _)) = geo::cursor() else { return };
        let offered = if self.mon.is_home() { super::island_menu::offered(self.lang.shown(), super::sysstate::has_battery(cx)) } else { Vec::new() };
        let tray = self.mon.is_home() && super::tray_strip::shape(cx).is_some();
        let req = super::island_menu::MenuRequest { kind: Kind::Right, spot, mon: self.mon, offered, tray, anchor_x: x as f32, glass: self.glass.clone(), ime: None };
        // The IME's mode: its menu has the IME's modes and settings first, as Windows' own does. The window that types and its mode
        // are read now, before the menu takes the keyboard; the IME is asked with a short time limit and the registry is read, so on a
        // worker, and the menu opens after.
        if spot == super::island_menu::Spot::Status(Status::ImeMode) {
            cx.spawn(async move |_, cx| {
                let ime = cx
                    .background_executor()
                    .spawn(async {
                        // (the IME in use, when it can be told: only its settings, as its own menu on Windows' taskbar has; else
                        // every IME's)
                        let tools = rf_win::inputlang::ime_tools();
                        let active = rf_win::inputlang::active_tool(&tools);
                        let tools = match active {
                            Some(i) => tools.into_iter().skip(i).take(1).collect(),
                            None => tools,
                        };
                        super::island_menu::ImeMenu { target: rf_win::inputlang::japanese_ime_of_foreground(), tools, ..Default::default() }
                    })
                    .await;
                cx.update(|cx| super::island_menu::open(super::island_menu::MenuRequest { ime: Some(ime), ..req }, cx));
            })
            .detach();
            return;
        }
        super::island_menu::open(req, cx);
    }

    /// A click on the input language: the user's input methods to switch to, the one in use ticked, as Windows 11's taskbar lists
    /// them on a click on its button (`rf_win::inputlang::methods_of`: each keyboard layout, and each IME in its language's place).
    /// Read on a worker (registry reads and the window in front's threads), and the menu opens after. The list is read again here,
    /// not the one the reading of the indicator keeps, so an IME just added is in it.
    fn open_methods_menu(&mut self, cx: &mut Context<Self>) {
        let Some((x, _)) = geo::cursor() else { return };
        let spot = super::island_menu::Spot::Status(Status::Language);
        let offered = if self.mon.is_home() { super::island_menu::offered(self.lang.shown(), super::sysstate::has_battery(cx)) } else { Vec::new() };
        let tray = self.mon.is_home() && super::tray_strip::shape(cx).is_some();
        let req = super::island_menu::MenuRequest { kind: Kind::Right, spot, mon: self.mon, offered, tray, anchor_x: x as f32, glass: self.glass.clone(), ime: None };
        cx.spawn(async move |_, cx| {
            let ime = cx
                .background_executor()
                .spawn(async move {
                    use rf_win::inputlang as il;
                    let tools = il::methods_of(&il::layouts(), &il::ime_tools(), il::layout_name);
                    let active = il::of_foreground().and_then(|(_, layout)| il::active_method(&tools, layout));
                    // (each IME's own icon, read from its file, for its row; a keyboard layout has none)
                    let icons: Vec<_> = tools
                        .iter()
                        .map(|t| t.icon.clone().and_then(|(file, index)| super::icons::load_bgra(&[rf_win::dock::IconSource::Resource { file, index }], IME_ICON_PX)))
                        .collect();
                    // (each row's language by the name Windows' list gives it, and a keyboard layout's short name for its icon's place)
                    let langs = tools.iter().map(|t| il::language_name(t.lang)).collect();
                    let codes = tools.iter().map(|t| if t.layout != 0 { il::code(t.layout) } else { String::new() }).collect();
                    // (nothing to list, as when the layouts could not be read: the button's usual menu instead of an empty one)
                    let only = !tools.is_empty();
                    (super::island_menu::ImeMenu { target: None, tools, active, switch: true, only, icons: Vec::new(), langs, codes }, icons)
                })
                .await;
            let (mut ime, icons) = ime;
            ime.icons = icons.into_iter().map(|b| b.and_then(super::icons::to_image)).collect();
            cx.update(|cx| super::island_menu::open(super::island_menu::MenuRequest { ime: Some(ime), ..req }, cx));
        })
        .detach();
    }

    /// A left press at `at`: the second of a double click on the empty glass shows the desktop (again: brings the windows back), as
    /// the island's menu says beside "Masaüstünü göster".
    fn left_down(&mut self, at: Point<Pixels>, clicks: usize, cx: &mut Context<Self>) {
        if clicks == 2 && self.spot_at(at, false, cx) == Some(super::island_menu::Spot::Glass) {
            crate::shell::keylayer::toggle_show_desktop();
        }
    }

    /// What is at `at` (the window's logical px): the empty glass (the "Show desktop" strip counts as glass only for menus, and for a right click
    /// `for_menu = true` the tray overflow chevron counts as glass too), one of the island's own symbols, the clock or the bell.
    /// `None` off the glass and on a tray icon (and on the chevron for a left double click, so double-clicking it never minimizes windows).
    fn spot_at(&self, at: Point<Pixels>, for_menu: bool, cx: &App) -> Option<super::island_menu::Spot> {
        use super::island_menu::Spot;
        let k = super::host::side_size_on(self.mon, cx);
        let [ml, mt, ..] = super::host::insets_on(self.mon, Kind::Right, cx).margins;
        let point = ((f32::from(at.x) - ml) / k, (f32::from(at.y) - mt) / k);
        let point = if super::host::vertical(cx) { (point.1, point.0) } else { point };
        let (width, height) = (self.wanted_width(cx), super::host::side_height_on(self.mon, cx));
        let controls = self.controls(cx);
        if super::empty::side_is_empty(width, height, &controls, point) {
            return Some(Spot::Glass);
        }
        let down = (height - rf_win::dock::layout::SIDE_HEIGHT) / 2.0;
        let hit = controls.iter().position(|b| point.0 >= b[0] && point.0 < b[0] + b[2] && point.1 >= b[1] + down && point.1 < b[1] + down + b[3])?;
        if !self.mon.is_home() {
            return Some(if hit == 0 { Spot::Clock } else { Spot::Bell });
        }
        let shape = super::tray_strip::shape(cx);
        let visible = shape.map_or(0, |s| s.visible);
        let has_chevron = shape.is_some_and(|s| s.chevron);
        let buttons = self.status_buttons(cx);
        let wl = self.home_widget_layout(cx);
        classify_home_hit_with_widgets(hit, wl.start.len(), visible, has_chevron, &buttons, wl.before.len(), wl.after.len(), for_menu)
    }

    /// The boxes of the island's controls, dock units from its glass's top left corner (`empty.rs`).
    fn controls(&self, cx: &App) -> Vec<[f32; 4]> {
        let clock_width = if super::host::vertical(cx) { self.vertical_clock_h(cx) } else { plan::clock_width(&self.lines) };
        if self.mon.is_home() {
            let wl = self.home_widget_layout(cx);
            let mut c = super::empty::right_controls_with_widgets(clock_width, super::tray_strip::shape(cx), self.tray_extra, &self.status_widths(cx), &wl.start_widths, &wl.before_widths, &wl.after_widths);
            // the "Show desktop" strip after the bell (the last box), the island's full height
            if show_desktop_on(cx)
                && let Some(bell) = c.last().copied()
            {
                c.push([bell[0] + bell[2] + plan::RIGHT_GAP, 0.0, plan::SHOW_DESKTOP_W + plan::SIDE_PAD, super::host::side_height_on(self.mon, cx)]);
            }
            c
        } else {
            super::empty::right_controls_secondary(clock_width, self.content.bell)
        }
    }

    /// The pointer rests on (`on`) or left one of the island's own controls: the tray's tooltip window shows its name above it, as
    /// Windows' taskbar does for its symbols and its clock (issue 147: "The icons in the right dock don't show a tooltip when hovering
    /// over them"). A toolkit tooltip cannot be used: it is drawn inside the island's window, which is cut to the island's shape.
    fn own_hover(&mut self, which: OwnTip, on: bool, cx: &mut Context<Self>) {
        if !on {
            // (moving from one control to the next is a leave and then an enter: the tip is told only if nothing was entered)
            self.tip_on = self.tip_on.take().filter(|t| *t != which);
            cx.spawn(async move |this, cx| {
                let still = this.update(cx, |me, _| me.tip_on.is_some()).unwrap_or(false);
                if !still {
                    let _ = cx.update(|cx| super::tray_tip::hover(None, cx));
                }
            })
            .detach();
            return;
        }
        self.tip_on = Some(which.clone());
        let anchor = self.own_anchor(which, cx);
        super::tray_tip::hover(anchor, cx);
    }

    /// Where one of the island's own controls is on the screen (device px), with its tip's text.
    fn own_anchor(&self, which: OwnTip, cx: &App) -> Option<super::tray_tip::Anchor> {
        let glass = rf_win::dock::layout::edge_axes(super::host::current_glass_rect_on(self.mon, Kind::Right, cx)?, super::host::dock_edge(cx));
        let unit = super::host::side_unit_on(self.mon, cx)?;
        let clock_w = if super::host::vertical(cx) { self.vertical_clock_h(cx) } else { plan::clock_width(&self.lines) };
        let wl = self.home_widget_layout(cx);
        let (controls, first_button) = if self.mon.is_home() {
            let shape = super::tray_strip::shape(cx);
            let cells = shape.map_or(0, |s| s.visible + usize::from(s.chevron));
            (super::empty::right_controls_with_widgets(clock_w, shape, self.tray_extra, &self.status_widths(cx), &wl.start_widths, &wl.before_widths, &wl.after_widths), wl.start.len() + cells)
        } else {
            (super::empty::right_controls_secondary(clock_w, self.content.bell), 0)
        };
        let buttons = self.status_buttons(cx);
        let first_before = first_button + buttons.len();
        let clock_ix = if self.mon.is_home() { first_before + wl.before.len() } else { 0 };
        let first_after = clock_ix + 1;
        let bell_ix = first_after + if self.mon.is_home() { wl.after.len() } else { 0 };
        let (ix, text) = match &which {
            OwnTip::Status(s) => (
                first_button + buttons.iter().position(|b| b == s)?,
                // (the battery says its level and what it is doing, as Windows' own does)
                match s {
                    Status::Battery => super::sysstate::battery_tip(cx),
                    // (the volume says its level, as Windows' own symbol does: issue 147, "the Volume % when changing the volume")
                    Status::Volume => volume_tip(rf_win::sysstatus::audio::snapshot().filter(|a| a.available).map(|a| (a.volume, a.muted))),
                    // (the IME's mode by its name, as Windows' own symbol says it; the symbol itself for an IME whose modes have no
                    // name here)
                    Status::ImeMode if self.ime_off() => crate::t!("IME devre dışı").to_string(),
                    Status::ImeMode => self.lang.mode.map_or_else(|| self.lang.ime.clone(), |m| super::island_menu::mode_name(m).to_string()),
                    // (the input language with an IME: the IME in use by its name, when it can be told)
                    Status::Language if self.lang.ime_layout => self.lang.tool.as_ref().map_or_else(|| super::status_card::name(*s).to_string(), |t| t.name.clone()),
                    _ => super::status_card::name(*s).to_string(),
                },
            ),
            OwnTip::Widget(id) => {
                if let Some(pos) = wl.start.iter().position(|w| w.id == *id) {
                    let w = &wl.start[pos];
                    (pos, w.pill.tooltip.clone().unwrap_or_else(|| w.title.clone()))
                } else if let Some(pos) = wl.before.iter().position(|w| w.id == *id) {
                    let w = &wl.before[pos];
                    (first_before + pos, w.pill.tooltip.clone().unwrap_or_else(|| w.title.clone()))
                } else {
                    let pos = wl.after.iter().position(|w| w.id == *id)?;
                    let w = &wl.after[pos];
                    (first_after + pos, w.pill.tooltip.clone().unwrap_or_else(|| w.title.clone()))
                }
            }
            OwnTip::Clock => (clock_ix, rf_win::dock::clock::long_date().unwrap_or_else(|| self.lines.date.clone())),
            OwnTip::Bell => (bell_ix, crate::t!("Bildirimler").to_string()),
            OwnTip::ShowDesktop => (bell_ix + 1, crate::t!("Masaüstünü göster").to_string()),
        };
        let b = match (&which, controls.get(ix).copied()) {
            (_, Some(b)) => b,
            // (the "Show desktop" strip is not among the controls: it stands after the bell, the island's full height)
            (OwnTip::ShowDesktop, None) => {
                let bell = controls.last().copied()?;
                [bell[0] + bell[2] + plan::RIGHT_GAP, 0.0, plan::SHOW_DESKTOP_W + plan::SIDE_PAD, super::host::side_height_on(self.mon, cx)]
            }
            _ => return None,
        };
        let d = |v: f32| rf_win::dock::layout::px(v, unit);
        let edge = super::host::dock_edge(cx);
        let logical = rf_win::dock::layout::edge_axes(glass, edge);
        let down = (super::host::side_height_on(self.mon, cx) - rf_win::dock::layout::SIDE_HEIGHT) / 2.0;
        let rect = rf_win::dock::layout::edge_axes(rf_win::dock::layout::Rect::from_xywh(logical.left + d(b[0]), logical.top + d(b[1] + if super::host::vertical(cx) { down } else { 0.0 }), d(b[2]), d(b[3])), edge);
        Some(super::tray_tip::Anchor { key: which.key(), text, rect, clear_top: glass.top.min(rect.top) })
    }

    /// The island's glass (the tray strip's tips take its tone).
    pub fn island_glass(&self) -> Rc<RefCell<IslandGlass>> {
        self.glass.clone()
    }

    /// The focus the island's keys go to while the keyboard is in the tray strip.
    pub fn focus_handle(&self) -> Option<FocusHandle> {
        self.focus.clone()
    }
}

/// What a click on one of the island's own buttons does: safe removal opens our own panel with the drives, Windows Security opens
/// that app, the network and the volume symbol open the control centre. (The input language is the island's own:
/// `RightIsland::open_methods_menu`; the island does not take the focus, so the window the user types in is still in front.)
fn run_status(which: Status, cx: &mut App) {
    match which {
        Status::Eject => super::panel::toggle_eject(cx),
        Status::Security => super::panel_parts::open_uri("windowsdefender:"),
        // (the island's own: `RightIsland::open_methods_menu`, `RightIsland::toggle_ime`)
        Status::Language | Status::ImeMode => {}
        Status::Volume => open_volume(cx),
        Status::Network | Status::Battery => open_controls(cx),
    }
}

/// One of the island's own buttons as it looks; what it does is `run_status`, started by the island when a press ends on it
/// (`RightIsland::status_poll`), because the same press may turn into a drag. (`k` is the dock's size factor: the lengths are dock
/// units.)
fn icon_button(id: &'static str, icon: L, pal: Palette, k: f32) -> impl IntoElement {
    let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
    div()
        .id(id)
        .size(px(plan::BUTTON * k))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8. * k))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        // (18, not 16: the island's symbols looked small for its height, issue 455)
        .child(Icon::new(icon).size(px(STATUS_GLYPH * k)).text_color(pal.text().hsla()))
}

/// The network button. A Wi-Fi signal of fewer than full bars is drawn over the whole symbol in a faint tone, as Windows' taskbar
/// does: the symbols of fewer bars have no top arcs, so alone they sat low in the button beside the others, and read as a weak
/// signal even at two bars of three (#2376).
fn network_button(icon: L, pal: Palette, k: f32) -> gpui::AnyElement {
    if !matches!(icon, L::WifiZero | L::WifiLow | L::WifiHigh) {
        return icon_button("dock-network", icon, pal, k).into_any_element();
    }
    let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
    let glyph = px(STATUS_GLYPH * k);
    div()
        .id("dock-network")
        .size(px(plan::BUTTON * k))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8. * k))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(
            div()
                .relative()
                .size(glyph)
                .child(Icon::new(L::Wifi).size(glyph).text_color(pal.text().hsla().opacity(0.3)))
                .child(div().absolute().top_0().left_0().child(Icon::new(icon).size(glyph).text_color(pal.text().hsla()))),
        )
        .into_any_element()
}

/// The battery button: its symbol alone, or (`dock_battery_level`) a smaller symbol over the percentage, both coloured when the
/// battery charges or runs low (see `cc_model::battery_tone`), or (`dock_battery_block`) a filled block (`battery_level_block`), which on a
/// horizontal dock has a wider button (`battery_block_wide`).
fn battery_button(cx: &App, pal: Palette, k: f32) -> gpui::AnyElement {
    let icon = super::sysstate::battery_icon(cx);
    let level = cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_battery_level);
    let snap = cx.try_global::<super::sysstate::SysState>().map(|s| s.battery);
    let block = cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_battery_block);
    if let Some(snap) = snap.filter(|_| block) {
        let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
        let width = if battery_block_wide(cx) { plan::BATTERY_BLOCK_BUTTON } else { plan::BUTTON };
        return div()
            .id("dock-battery")
            .w(px(width * k))
            .h(px(plan::BUTTON * k))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8. * k))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .child(battery_level_block(&super::cc_model::battery_block(&snap), pal, k))
            .into_any_element();
    }
    let Some(snap) = snap.filter(|_| level) else { return icon_button("dock-battery", icon, pal, k).into_any_element() };
    let color: gpui::Hsla = match super::cc_model::battery_tone(&snap) {
        super::cc_model::BatteryTone::Plain => pal.text().hsla(),
        super::cc_model::BatteryTone::Charging => gpui::rgb(0x3fb950).into(),
        super::cc_model::BatteryTone::Low => gpui::rgb(0xf0a030).into(),
        super::cc_model::BatteryTone::Critical => gpui::rgb(0xf0504a).into(),
    };
    let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
    let mut b = div()
        .id("dock-battery")
        .size(px(plan::BUTTON * k))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .rounded(px(8. * k))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(Icon::new(icon).size(px(14. * k)).text_color(color));
    if let Some(p) = snap.percent {
        b = b.child(
            div().text_size(px(9. * k)).line_height(px(10. * k)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(color).child(SharedString::from(format!("{p}%"))),
        );
    }
    b.into_any_element()
}

/// Whether the battery button is the battery block's wider one (`dock_battery_block`, a horizontal dock, a battery to show).
fn battery_block_wide(cx: &App) -> bool {
    !super::host::vertical(cx)
        && cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_battery_block)
        && cx.try_global::<super::sysstate::SysState>().is_some_and(|s| s.battery.present)
}

/// `dock_battery_block`: the level as Samsung's One UI 7 shows it, a rounded block, its track the text's colour faint, filled from
/// the left (`cc_model::battery_block`'s tone) as far as the level, and in it the state's small picture and the number in the
/// island's own dark (on the dark glass) or light (on the light glass), so they read on the fill and on the track alike. The whole
/// width of the button's square: smaller, the picture before the number could not be made out.
fn battery_level_block(b: &super::cc_model::BatteryBlock, pal: Palette, k: f32) -> gpui::AnyElement {
    use super::cc_model::BatteryTone;
    const W: f32 = 32.;
    // (19 high it stood out above the other symbols; 16 is about Windows' own battery's height)
    const H: f32 = 16.;
    const R: f32 = 5.;
    let fill: Hsla = match b.tone {
        BatteryTone::Plain => pal.text().hsla(),
        BatteryTone::Charging => gpui::rgb(0x3fb950).into(),
        BatteryTone::Low => gpui::rgb(0xf0a030).into(),
        BatteryTone::Critical => gpui::rgb(0xf0504a).into(),
    };
    // (the colours at full strength jumped out of the island; half their saturation reads as the state without shouting)
    let mut fill = fill;
    fill.s *= 0.55;
    let mut track = pal.text().hsla();
    track.a *= 0.4;
    // (dark on the dark glass's white fill, white on the light glass's dark one; the palette turns between the two)
    let ink = super::look::Tint::mix(super::look::Tint::new(0x101010, 1.0), super::look::Tint::new(0xffffff, 1.0), pal.mix).hsla();
    // (painted as the block's own shape cut off at the level, not as a bar rounded on its left: at a few percent such a bar is
    // narrower than the corner, and its square ends stuck out over the block's rounded edge)
    let level = b.fill;
    let bar = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let outline = super::cc_model::battery_fill_outline(w, h, R * k, w * level);
            if outline.len() < 3 {
                return;
            }
            let pts: Vec<Point<Pixels>> = outline.iter().map(|&(a, b)| point(px(x + a), px(y + b))).collect();
            let mut path = PathBuilder::fill();
            path.add_polygon(&pts, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, fill);
            }
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .size_full();
    let glyph = b.glyph.map(|g| match g {
        L::Zap => filled_bolt(ink, 11. * k),
        L::TriangleAlert => bold_exclamation(ink, 11. * k),
        _ => Icon::new(g).size(px(11. * k)).text_color(ink).into_any_element(),
    });
    let content = h_flex()
        .absolute()
        .left_0()
        .top_0()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(1. * k))
        .children(glyph)
        .child(div().text_size(px(11. * k)).line_height(px(H * k)).font_weight(gpui::FontWeight::BOLD).text_color(ink).child(SharedString::from(b.number.clone())));
    div().relative().w(px(W * k)).h(px(H * k)).rounded(px(R * k)).bg(track).child(bar).child(content).into_any_element()
}

/// A bare, bold "!" for the battery block when the battery is all but empty (Lucide's own sit in a circle or a triangle, which at a
/// dozen pixels in a 16 px block read as a blot). As narrow as the mark itself, so it sits close to the number.
fn bold_exclamation(color: Hsla, size: f32) -> gpui::AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // on a 10 by 24 grid: a stroke narrowing downwards, and a dot under it
            const STROKE: [(f32, f32); 4] = [(2.5, 2.), (7.5, 2.), (6.5, 15.5), (3.5, 15.5)];
            const DOT: [(f32, f32); 4] = [(2.75, 18.), (7.25, 18.), (7.25, 22.), (2.75, 22.)];
            let s = f32::from(bounds.size.height) / 24.;
            let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            for part in [&STROKE, &DOT] {
                let pts: Vec<Point<Pixels>> = part.iter().map(|&(a, b)| point(px(x + a * s), px(y + b * s))).collect();
                let mut b = PathBuilder::fill();
                b.add_polygon(&pts, true);
                if let Ok(path) = b.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .w(px(size * 10. / 24.))
    .h(px(size))
    .into_any_element()
}

/// Lucide's bolt filled (its own is an outline, which at a dozen pixels reads as a scribble).
fn filled_bolt(color: Hsla, size: f32) -> gpui::AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            // Lucide's bolt on its 24 grid, as a polygon
            const BOLT: [(f32, f32); 6] = [(4., 14.), (14., 2.), (12., 10.), (20., 10.), (10., 22.), (12., 14.)];
            let s = f32::from(bounds.size.width) / 24.;
            let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let pts: Vec<Point<Pixels>> = BOLT.iter().map(|&(a, b)| point(px(x + a * s), px(y + b * s))).collect();
            let mut b = PathBuilder::fill();
            b.add_polygon(&pts, true);
            if let Ok(path) = b.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size(px(size))
    .into_any_element()
}

/// The input language as the island reads it. `RUSTYFILES_DOCK_LANG=ENG` stands in for a second keyboard layout on a PC that has one,
/// so that the button can be looked at there (a developer's switch: a click still asks the window in front, which then has nothing
/// to switch to).
fn read_language() -> rf_win::inputlang::Current {
    match std::env::var("RUSTYFILES_DOCK_LANG") {
        Ok(code) if !code.trim().is_empty() => rf_win::inputlang::Current { layouts: 2, methods: 2, code: rf_win::inputlang::short_code(&code, ""), ..Default::default() },
        _ => rf_win::inputlang::current(),
    }
}

/// The input-language button: the language's short name ("TUR", "ENG") in a button of the others' size, as Windows' taskbar writes it.
/// The IME's mode button is the same with the IME's symbol ("あ", "A", "中"), larger, as Windows' does (`id` tells them apart).
/// Before the first reading with a window in front there is no name yet: the symbol stands in.
fn lang_button(id: &'static str, code: &str, pal: Palette, k: f32) -> gpui::AnyElement {
    if code.is_empty() {
        return icon_button(id, L::Languages, pal, k).into_any_element();
    }
    let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
    let (size, line) = if code.chars().count() == 1 { (14., 18.) } else { (11., 14.) };
    div()
        .id(id)
        .size(px(plan::BUTTON * k))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8. * k))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(pal.text().hsla())
        .child(div().text_size(px(size * k)).line_height(px(line * k)).child(SharedString::from(code.to_string())))
        .into_any_element()
}

/// The input language's button while the window in front types through an IME: the IME in use by its own icon, as Windows' taskbar
/// shows it (`rf_win::inputlang::active_tool`); a keyboard while the IME in use cannot be told (with "a different input method for
/// each app window" on) or its icon is not read yet.
fn ime_button(icon: Option<std::sync::Arc<RenderImage>>, pal: Palette, k: f32) -> gpui::AnyElement {
    let Some(icon) = icon else { return icon_button("dock-ime", L::Keyboard, pal, k).into_any_element() };
    let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
    div()
        .id("dock-ime")
        .size(px(plan::BUTTON * k))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8. * k))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(gpui::img(icon).size(px(20. * k)))
        .into_any_element()
}

/// Whether the symbols open our own control centre (the setting "rustyfiles denetim merkezini kullan"; on by default).
fn own_control_centre(cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_none_or(|s| s.dock_own_control_centre)
}

/// Whether the clock opens our own calendar (the setting "rustyfiles takvimini kullan"; on by default).
fn own_calendar(cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_none_or(|s| s.dock_own_calendar)
}

/// Whether the bell opens our own notification panel (the setting "rustyfiles bildirim panelini kullan"; on by default).
fn own_notifications(cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_none_or(|s| s.dock_own_notifications)
}

/// What a click on the clock does: our calendar, or Windows' notification centre and calendar (Win+N) as before.
fn open_calendar(mon: MonId, cx: &mut App) {
    if own_calendar(cx) {
        super::panel::toggle_calendar_on(mon, cx);
    } else {
        rf_win::dock::triggers::notification_center();
    }
}

/// What a click on the bell does: our notification panel, or Windows' notification centre (Win+N) as before.
fn open_notifications(mon: MonId, cx: &mut App) {
    if own_notifications(cx) {
        super::panel::toggle_notifications_on(mon, cx);
    } else {
        rf_win::dock::triggers::notification_center();
    }
}

/// The setting "Saatte saniyeleri göster".
pub fn clock_seconds_on(cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_clock_seconds)
}

/// The clock's lines as the island shows them: the time, and the date unless the setting leaves it out (`dock_clock_hide_date`;
/// an empty date is a clock of one line).
pub fn clock_lines(seconds: bool, cx: &App) -> ClockLines {
    let lines = clock::system_lines(seconds);
    let hide_date = cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_clock_hide_date);
    without_date(lines, hide_date)
}

fn without_date(lines: ClockLines, hide_date: bool) -> ClockLines {
    if hide_date { ClockLines { date: String::new(), ..lines } } else { lines }
}

/// The setting "Masaüstünü göster şeridi" (issue 127).
fn show_desktop_on(cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_show_desktop)
}

/// The "Show desktop" strip: a thin bar with a hairline on its left, as at the end of Windows' taskbar. A click minimizes every window
/// and shows the desktop, the next one brings them back (Win+D's own toggle, `shell::keylayer`).
fn show_desktop_strip(pal: Palette, k: f32, vertical: bool) -> impl IntoElement {
    div()
        .id("dock-show-desktop")
        .when(!vertical, |d| d.ml(px(plan::RIGHT_GAP * k)).w(px((plan::SHOW_DESKTOP_W + plan::SIDE_PAD) * k)).mr(px(-plan::SIDE_PAD * k)).h(px(plan::BUTTON * k)))
        .when(vertical, |d| d.mt(px(plan::RIGHT_GAP * k)).h(px((plan::SHOW_DESKTOP_W + plan::SIDE_PAD) * k)).mb(px(-plan::SIDE_PAD * k)).w(px(plan::BUTTON * k)))
        .flex_shrink_0()
        .rounded(px(3. * k))
        // the hairline stands between the strip and the clock: on its left on a horizontal dock, on its top on a vertical one (a
        // Discord report, 2026-12-19: on a right-side Dock the line ran down the strip's side)
        .when(!vertical, |d| d.border_l_1())
        .when(vertical, |d| d.border_t_1())
        .border_color(pal.separator().hsla())
        .hover(move |s| s.bg(pal.hover_fill().hsla()))
        .on_click(|_, _, _| crate::shell::keylayer::toggle_show_desktop())
}

/// One of the island's own controls that has a tooltip (`RightIsland::own_hover`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum OwnTip {
    Status(Status),
    Widget(String),
    Clock,
    Bell,
    ShowDesktop,
}

impl OwnTip {
    /// The tip machine's key: apart from every tray icon's (theirs are hashes; the chevron's is `u64::MAX`).
    fn key(&self) -> super::tray_source::IconKey {
        match self {
            OwnTip::Widget(id) => {
                let mut h = 0xcbf2_9ce4_8422_2325_u64;
                for b in id.as_bytes() {
                    h ^= u64::from(*b);
                    h = h.wrapping_mul(0x0100_0000_01b3);
                }
                u64::MAX - 0x1000 - (h % 0x00FF_FFFF)
            }
            other => {
                let n = match other {
                    OwnTip::Status(s) => 4 + *s as u64,
                    OwnTip::Clock => 1,
                    OwnTip::Bell => 2,
                    OwnTip::ShowDesktop => 3,
                    OwnTip::Widget(_) => 0,
                };
                u64::MAX - 0x100 - n
            }
        }
    }
}

/// The bell, wearing its badge while there are notifications: the count on an accent pill at the glyph's top-right corner, in the
/// colour that goes on the accent, as macOS' dock badge (issue 1953, where it was an 8-unit dot and easy to miss).
fn bell_button(pal: Palette, badge: Option<usize>, k: f32, on_click: impl Fn(&mut App) + 'static) -> impl IntoElement {
    let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
    // the accent the app wears (Settings > Appearance moves it, and the Windows accent is the default) with the colour that goes on
    // it, as the dock's panels take their pair: `Look`'s two colours.
    let look = super::panel_parts::Look::of(pal);
    div()
        .id("dock-bell")
        .relative()
        .size(px(plan::BUTTON * k))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8. * k))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(Icon::new(L::Bell).size(px(STATUS_GLYPH * k)).text_color(pal.text().hsla()))
        .when_some(badge, |d, count| {
            d.child(
                div()
                    .absolute()
                    .top(px(BELL_BADGE_TOP * k))
                    .right(px(BELL_BADGE_RIGHT * k))
                    .h(px(BELL_BADGE_H * k))
                    .min_w(px(BELL_BADGE_H * k))
                    .px(px(BELL_BADGE_PAD * k))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(look.accent)
                    .text_color(look.on_accent)
                    .text_size(px(BELL_BADGE_TEXT * k))
                    .line_height(px(BELL_BADGE_TEXT * 1.2 * k))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(badge_text(count)),
            )
        })
        .on_click(move |_, _, cx| on_click(cx))
}

/// What the bell's badge says for `count` notifications: the number, and "99+" from [`BELL_BADGE_MAX`] on (as macOS caps a dock badge
/// it cannot fit).
fn badge_text(count: usize) -> String {
    if count > BELL_BADGE_MAX { format!("{BELL_BADGE_MAX}+") } else { count.to_string() }
}

impl RightIsland {
    /// The wheel was turned over the volume symbol: the system's volume goes 2 % up or down a notch, as over Windows' own symbol (issue
    /// 136). An upward turn lifts the mute so the level can grow (issue 3420). A downward turn leaves the mute as it is.
    fn volume_scrolled(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        let lines = match ev.delta {
            ScrollDelta::Lines(p) => if p.y != 0.0 { p.y } else { p.x },
            ScrollDelta::Pixels(p) => f32::from(p.y) / 16.0,
            // (a wheel set to one screen at a time: a page is one notch)
        };
        let notches = rf_win::appvolume::take_notches(&mut self.vol_rest, rf_win::appvolume::notches_of_lines(lines, rf_win::appvolume::wheel_lines()));
        if notches == 0 {
            return;
        }
        let Some((after, muted)) = turn_system_volume(notches, wheel_step(cx.try_global::<crate::settings::Settings>(), true)) else { return };
        cx.stop_propagation();
        // the tip above the symbol says the new level at once (the snapshot may not have it yet)
        if self.tip_on.as_ref() == Some(&OwnTip::Status(Status::Volume))
            && let Some(mut anchor) = self.own_anchor(OwnTip::Status(Status::Volume), cx)
        {
            anchor.text = volume_tip(Some((after, muted)));
            // After this update, not inside it (issue 193, the dock crashed on a wheel turn over the volume): showing the tip reads
            // this island (its glass), and the toolkit stops the process for a read of an island that is being updated.
            cx.defer(move |cx| {
                super::tray_tip::update(Some(anchor.clone()), cx);
                super::tray_tip::hover(Some(anchor), cx);
            });
        }
    }
}

/// Turns the system's volume by `notches` of the wheel: `step` % a notch (2 unless the user picked another) from the level Windows reports, and an upward turn lifts the mute
/// so the level can grow (issue 3420). The new level and whether it is muted come back for the tip or the icon to show at once (the
/// snapshot may not have it yet); `None` when there is no sound device to turn. The volume symbol of the right island and, with
/// `dock_scroll_volume_overall`, the wheel over a dock icon both turn the system by this one rule (issue 3604).
pub(super) fn turn_system_volume(notches: i32, step: u8) -> Option<(f32, bool)> {
    let now = rf_win::sysstatus::audio::snapshot().filter(|s| s.available)?;
    let after = volume_after_notches(now.volume, notches, step);
    let unmute = wheel_unmutes(now.muted, notches, after);
    // (the user's own change: HyperIsland shows it, as it does for the volume keys)
    super::hyperisland::sources::note_user_change();
    rf_win::sysstatus::audio::set_volume(after);
    if unmute {
        rf_win::sysstatus::audio::set_muted(false);
    }
    Some((after, now.muted && !unmute))
}

/// The volume symbol's tip: its name and the level ("Ses: 42 %"), or that it is muted.
fn volume_tip(level: Option<(f32, bool)>) -> String {
    let name = super::status_card::name(Status::Volume);
    match level {
        Some((_, true)) => format!("{name}: {}", crate::t!("Sessiz")),
        Some((v, false)) => format!("{name}: {} %", (v * 100.0).round() as u32),
        None => name.to_string(),
    }
}

/// Whether a wheel turn over the volume symbol lifts the mute: only upward to a level above nothing (issue 3420).
fn wheel_unmutes(muted: bool, notches: i32, after: f32) -> bool {
    muted && notches > 0 && after > 0.0
}

/// What a notch of the wheel turns a volume on the dock by, in hundredths: `dock_scroll_volume_step`, or while that is 0 (the
/// default) each volume's own step: 2 for the system's, as over Windows' own symbol, and [`rf_win::appvolume::STEP`] for an app's.
pub(super) fn wheel_step(settings: Option<&crate::settings::Settings>, system: bool) -> u8 {
    match settings.map_or(0, |s| s.dock_scroll_volume_step) {
        0 if system => 2,
        0 => rf_win::appvolume::STEP as u8,
        step => step.min(100),
    }
}

/// The volume after `notches` wheel notches from `volume` (0.0 to 1.0): `step` % a notch (2 by default, as Windows' own symbol does).
fn volume_after_notches(volume: f32, notches: i32, step: u8) -> f32 {
    // shortcut: a step that doesn't divide 100 (only written by hand) leaves an uneven last step at the top; fine while the
    // dropdown offers divisors of 100 only
    let steps = 100.0 / f32::from(step.max(1));
    ((volume * steps).round() + notches as f32).clamp(0.0, steps) / steps
}

/// What a click on the network or the volume symbol does (the symbols are the primary monitor's).
fn open_controls(cx: &mut App) {
    if own_control_centre(cx) {
        super::panel::toggle_control_centre_on(MonId::HOME, cx);
    } else {
        rf_win::dock::triggers::quick_settings();
    }
}

/// Whether a click on the volume symbol opens our control centre with its mixer open (the setting "Ses simgesi uygulama seslerini
/// açsın"; off by default).
fn volume_opens_mixer(cx: &App) -> bool {
    cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_volume_mixer)
}

/// What a click on the volume symbol does: as the network symbol's, or, with the setting above, the control centre with its mixer
/// open: a user who had EarTrumpet for that wanted it in the one button he already clicks. The wheel over the symbol is the
/// system's volume either way (`RightIsland::volume_scrolled`).
fn open_volume(cx: &mut App) {
    if own_control_centre(cx) && volume_opens_mixer(cx) {
        super::panel::toggle_mixer_on(MonId::HOME, cx);
    } else {
        open_controls(cx);
    }
}

/// Whether a right click on the volume symbol opens its menu: only with the switch "Ses simgesine sağ tık menüyü açsın" on
/// (off by default, so the released right click, the output devices at once, stays).
fn volume_right_click_opens_menu(cx: &App) -> bool {
    volume_right_click_menu(cx.try_global::<crate::settings::Settings>().map(|s| s.dock_volume_right_click_menu))
}

/// The decision itself, apart from where the setting is read: no setting read yet is off, as the default is.
fn volume_right_click_menu(setting: Option<bool>) -> bool {
    setting.unwrap_or(false)
}

/// A right click on the volume symbol with the menu switch off: the output devices, to choose the one Windows plays to (issue 22).
/// Our control centre opens with its list of them open; with Windows' own quick settings in use, it is Windows' sound page.
fn open_output_devices(cx: &mut App) {
    if own_control_centre(cx) {
        super::panel::show_output_devices_on(MonId::HOME, cx);
    } else {
        super::panel_parts::open_uri("ms-settings:sound");
    }
}

impl Render for RightIsland {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // (an island places its clicks, its magnification and its region from its left edge: it is not mirrored for a right-to-left
        // language, as a dock reads the same both ways; `i18n::set`)
        window.keep_left_to_right(true);
        let (pal, fallback) = super::host::frame_palette(&self.glass, window);
        // While a panel's glass has grown out of this island (grow_host.rs) the island's own glass is put away and the whole row stays on
        // the panel's glass: the island paints no fill of its own over it (nothing of the row fades, so no frames are asked for).
        let grown = super::grow_host::island_fade(self.mon, Kind::Right, cx);
        let fallback = fallback && grown.is_none();
        // (the row stands on the panel's glass then, and takes the panel's tone; issue 4160)
        let pal = if grown.is_some() { super::panel::palette(cx) } else { pal };
        let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
        // every length below is a dock unit (the default size's logical px) times the side islands' size factor
        let k = super::host::side_size_on(self.mon, cx);
        // what the layout says this island holds at this monitor's width: the width is reported again from a task, never from inside this render
        // (also when a setting changed what it holds: the "Show desktop" strip)
        if self.sync_content(cx) || (self.wanted_width(cx) - self.reported).abs() > 0.5 {
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |me, cx| {
                    let w = me.wanted_width(cx);
                    if (w - me.reported).abs() > 0.5 {
                        me.reported = w;
                        super::host::set_width(me.mon, Kind::Right, w, cx);
                    }
                });
            })
            .detach();
        }
        let (mon, home) = (self.mon, self.mon.is_home());
        let vertical = super::host::vertical(cx);

        // the bell's badge: the count of notifications, while there are any (issue 1953)
        let badge = super::notif_state::badge(cx);
        let (network_icon, volume_icon) = (super::sysstate::network_icon(cx), super::sysstate::volume_icon(cx));

        // the island's own buttons, in the user's order (none on a secondary monitor's island, and none when the user hid them all)
        let buttons = self.status_buttons(cx);
        let wl = self.home_widget_layout(cx);
        let has_start = !wl.start.is_empty();
        let has_before = !wl.before.is_empty();
        let has_after = !wl.after.is_empty();
        let has_widgets = has_start || has_before || has_after;
        // (issue 1932: on the right edge the island is a narrow column, so the clock breaks at its separators into as many centred
        // lines as the column holds — `plan::vertical_lines` — shrunk only when one piece alone is wider than the column; the
        // block takes their height, `vertical_clock_h`)
        let (clock_h, clock_lines): (f32, Vec<gpui::AnyElement>) = if vertical {
            let room = plan::vertical_room(super::host::side_height_on(self.mon, cx));
            let scale = plan::vertical_scale(&self.lines, room);
            let lines = plan::vertical_lines(&self.lines, room)
                .into_iter()
                .map(|l| {
                    let (size, line, color) = if l.time {
                        (plan::CLOCK_TIME_SIZE * scale, plan::CLOCK_TIME_LINE * scale, pal.text().hsla())
                    } else {
                        (plan::CLOCK_DATE_SIZE * scale, plan::CLOCK_DATE_LINE * scale, pal.text_secondary().hsla())
                    };
                    div().text_size(px(size * k)).line_height(px(line * k)).text_color(color).text_center().child(l.text).into_any_element()
                })
                .collect();
            (self.vertical_clock_h(cx), lines)
        } else {
            (plan::CLOCK_H, vec![])
        };
        let now_unix = if has_widgets { super::widgets_feed::now_unix_secs() } else { 0 };
        let build_widgets_row = |items: &[rf_core::dock_widget::ValidatedWidget], widths: &[f32], id_prefix: &'static str, cx: &mut Context<Self>| {
            let mut row = h_flex().flex_shrink_0().items_center().when(vertical, |d| d.flex_col().w_full());
            for (i, (w, pill_w)) in items.iter().zip(widths).enumerate() {
                let id_tip = w.id.clone();
                let id_click = w.id.clone();
                let pill = external_widget_pill(w, *pill_w, wl.mode, vertical, now_unix, pal, k, move |cx| on_widget_click(&id_click, mon, cx));
                row = row.child(
                    div()
                        .id((id_prefix, i))
                        .when(!vertical, |d| d.ml(px(if i == 0 { 0.0 } else { plan::RIGHT_GAP } * k)))
                        .when(vertical, |d| d.mt(px(if i == 0 { 0.0 } else { plan::RIGHT_GAP } * k)).w_full())
                        .on_hover(cx.listener(move |me, on: &bool, _, cx| me.own_hover(OwnTip::Widget(id_tip.clone()), *on, cx)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| super::tray_tip::press(cx))
                        .child(pill),
                );
            }
            row
        };
        let widgets_start_row = has_start.then(|| build_widgets_row(&wl.start, &wl.start_widths, "dock-ext-widget-start", cx));
        let widgets_before_row = has_before.then(|| build_widgets_row(&wl.before, &wl.before_widths, "dock-ext-widget", cx));
        let widgets_after_row = has_after.then(|| build_widgets_row(&wl.after, &wl.after_widths, "dock-ext-widget-after", cx));
        let clock = v_flex()
            .id("dock-clock")
            // (the gap after the separator that follows the buttons or before-clock widgets; without either there is no separator)
            .when(!vertical, |d| d.ml(px(if buttons.is_empty() && !has_before { 0.0 } else { plan::RIGHT_SEP_GAP } * k)).w(px(plan::clock_width(&self.lines) * k)))
            .when(vertical, |d| d.mt(px(if buttons.is_empty() && !has_before { 0.0 } else { plan::RIGHT_SEP_GAP } * k)).w_full())
            .h(px(clock_h * k))
            .px(px(plan::CLOCK_PAD / 2.0 * k))
            .when(!vertical, |d| d.items_end()).when(vertical, |d| d.items_center())
            .justify_center()
            .rounded(px(8. * k))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(pressed))
            .children(clock_lines)
            .when(!vertical, |d| {
                d.child(div().text_size(px(plan::CLOCK_TIME_SIZE * k)).line_height(px(plan::CLOCK_TIME_LINE * k)).child(self.lines.time.clone()))
                    .when(!self.lines.date.is_empty(), |d| {
                        d.child(div().text_size(px(plan::CLOCK_DATE_SIZE * k)).line_height(px(plan::CLOCK_DATE_LINE * k)).text_color(pal.text_secondary().hsla()).child(self.lines.date.clone()))
                    })
            })
            .on_hover(cx.listener(|me, on: &bool, _, cx| me.own_hover(OwnTip::Clock, *on, cx)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| super::tray_tip::press(cx))
            .on_click(move |_, _, cx| open_calendar(mon, cx));

        // The island's own buttons with a gap between two of them. One that is being dragged is faint, and a thin mark in the accent
        // colour stands where it would land (as in the tray strip beside them).
        let dragged = self.status_press.as_ref().filter(|p| p.press.dragging).map(|p| (p.which, p.target));
        let status_row = (!buttons.is_empty()).then(|| {
            let mut row = h_flex().relative().flex_shrink_0().items_center().when(vertical, |d| d.flex_col());
            for (i, which) in buttons.iter().copied().enumerate() {
                let button = match which {
                    Status::Eject => icon_button("dock-eject", L::Eject, pal, k).into_any_element(),
                    Status::Security => icon_button("dock-security", L::ShieldCheck, pal, k).into_any_element(),
                    // (as Windows' taskbar: the IME in use by its icon while the window in front types through one, else the language)
                    Status::Language if self.lang.ime_layout => ime_button(self.lang_icon(), pal, k),
                    Status::Language => lang_button("dock-language", &self.lang.code, pal, k),
                    // (nothing to type in: a cross drawn as the other symbols are, as Windows' taskbar draws its own, not the letter)
                    Status::ImeMode if self.ime_off() => icon_button("dock-ime-mode", L::X, pal, k).into_any_element(),
                    Status::ImeMode => lang_button("dock-ime-mode", &self.lang.ime, pal, k),
                    Status::Network => network_button(network_icon, pal, k),
                    Status::Volume => icon_button("dock-volume", volume_icon, pal, k).into_any_element(),
                    Status::Battery => battery_button(cx, pal, k),
                };
                row = row.child(
                    div()
                        .when(!vertical, |d| d.ml(px(if i == 0 { 0.0 } else { plan::RIGHT_GAP } * k))).when(vertical, |d| d.mt(px(if i == 0 { 0.0 } else { plan::RIGHT_GAP } * k)))
                        .when(dragged.is_some_and(|(w, _)| w == which), |d| d.opacity(0.35))
                        .id(("dock-status", i))
                        .on_hover(cx.listener(move |me, on: &bool, _, cx| me.own_hover(OwnTip::Status(which), *on, cx)))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                            super::tray_tip::press(cx);
                            me.status_down(which, e.click_count, cx)
                        }))
                        // a right click on the volume symbol with its menu switch off: the output devices, to choose from
                        // (Shift+Right-click opens the dock menu instead; switch on, the island menu handles it)
                        .when(which == Status::Volume, |d| {
                            d.on_mouse_up(MouseButton::Right, |ev: &MouseUpEvent, _, cx| {
                                if !ev.modifiers.shift && !volume_right_click_opens_menu(cx) {
                                    open_output_devices(cx);
                                }
                            })
                        })
                        // the wheel over it: the system's volume, as over Windows' own symbol (issue 136)
                        .when(which == Status::Volume, |d| d.on_scroll(cx.listener(|me, ev: &ScrollEvent, _, cx| me.volume_scrolled(ev, cx))))
                        .child(button),
                );
            }
            if let Some((which, Some(insert))) = dragged
                && let Some(at) = buttons.iter().position(|b| *b == which)
                && status_order::drop_moves(at, insert)
            {
                let x = insert as f32 * (plan::BUTTON + plan::RIGHT_GAP) - plan::RIGHT_GAP / 2.0;
                let accent: Hsla = gpui::rgb(cx.try_global::<super::look::Env>().map_or(0x0078D4, |e| e.accent)).into();
                row = row.child(div().absolute().when(!vertical, |d| d.left(px(x * k - 1.0)).top(px(4. * k)).w(px(2.)).h(px((plan::BUTTON - 8.) * k))).when(vertical, |d| d.top(px(x * k - 1.0)).left(px(4. * k)).h(px(2.)).w(px((plan::BUTTON - 8.) * k))).rounded_full().bg(accent));
            }
            row
        });

        // the other programs' tray icons, with a thin separator after them (nothing at all without a tray source); the primary monitor's
        if home {
            super::tray_strip::set_start_offset(plan::widgets_block_of(&wl.start_widths));
        }
        let tray = if home { super::tray_strip::strip_element(pal, cx) } else { None };

        // (keys are listened to, and focus tracked, only while a strip is drawn)
        let focus = tray.is_some().then(|| self.focus.get_or_insert_with(|| cx.focus_handle()).clone());
        // the New Year's snow on the island's glass (seasonal.rs; the box is exactly the glass), none while the merged bar has it
        let snow = (grown.is_none() && crate::seasonal::on_dock(cx) && !self.glass.borrow().merged() && !super::snow_strip::covers(self.mon, cx))
            .then(|| crate::seasonal::snow_cap(None, rf_win::dock::layout::radius() * k, pal.mix < 0.5));
        super::host::island_box(pal, fallback, k)
            .children(snow)
            // a right click: the island's menu for what is under the pointer (`island_menu`; Shift+Right-click always opens the full
            // glass menu; the controls are told from the glass by their boxes, `empty.rs::right_controls`, which mirror the row below
            // in its order and distances: leading widgets, tray strip, the island's own buttons, separator, widgets, separator, clock, bell; change one, change both)
            .on_mouse_up(MouseButton::Right, cx.listener(|me, ev: &MouseUpEvent, _, cx| me.right_click(ev.position, ev.modifiers.shift, cx)))
            // a double click there: the desktop (`left_down`)
            .on_mouse_down(MouseButton::Left, cx.listener(|me, ev: &MouseDownEvent, _, cx| me.left_down(ev.position, ev.click_count, cx)))
            .when_some(focus, |d, focus| {
                d.track_focus(&focus).on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| {
                    if super::tray_strip::key_down(ev, cx) {
                        cx.stop_propagation();
                    }
                }))
            })
            .child(
            h_flex()
                .size_full()
                .when(!vertical, |d| d.px(px(plan::SIDE_PAD * k))).when(vertical, |d| d.flex_col().py(px(plan::SIDE_PAD * k)))
                .items_center()
                // external declarative widgets at the leading edge (before tray/status icons)
                .when_some(widgets_start_row, |d, row| {
                    d.child(row).child(
                        div()
                            .when(!vertical, |d| {
                                d.ml(px(plan::RIGHT_SEP_GAP * k))
                                    .mr(px(plan::RIGHT_SEP_GAP * k))
                                    .w(px(rf_win::dock::layout::SEPARATOR_WIDTH * k))
                                    .h(px(plan::RIGHT_SEP_HEIGHT * k))
                            })
                            .when(vertical, |d| {
                                d.mt(px(plan::RIGHT_SEP_GAP * k))
                                    .mb(px(plan::RIGHT_SEP_GAP * k))
                                    .h(px(rf_win::dock::layout::SEPARATOR_WIDTH * k))
                                    .w(px(plan::RIGHT_SEP_HEIGHT * k))
                            })
                            .bg(pal.separator().hsla()),
                    )
                })
                .children(tray)
                // the island's own buttons (`status_row` above), then the separator
                .children(status_row)
                .when(!buttons.is_empty(), |d| {
                    d.child(div().when(!vertical, |d| d.ml(px(plan::RIGHT_SEP_GAP * k)).w(px(rf_win::dock::layout::SEPARATOR_WIDTH * k)).h(px(plan::RIGHT_SEP_HEIGHT * k))).when(vertical, |d| d.mt(px(plan::RIGHT_SEP_GAP * k)).h(px(rf_win::dock::layout::SEPARATOR_WIDTH * k)).w(px(plan::RIGHT_SEP_HEIGHT * k))).bg(pal.separator().hsla()))
                })
                // external declarative widgets before the clock (only when dock_external_widgets is on and >=1 widget is live)
                .when_some(widgets_before_row, |d, row| {
                    d.child(div().when(!vertical, |d| d.ml(px(if buttons.is_empty() { 0.0 } else { plan::RIGHT_SEP_GAP } * k))).when(vertical, |d| d.mt(px(if buttons.is_empty() { 0.0 } else { plan::RIGHT_SEP_GAP } * k)).w_full()).child(row))
                        .child(div().when(!vertical, |d| d.ml(px(plan::RIGHT_SEP_GAP * k)).w(px(rf_win::dock::layout::SEPARATOR_WIDTH * k)).h(px(plan::RIGHT_SEP_HEIGHT * k))).when(vertical, |d| d.mt(px(plan::RIGHT_SEP_GAP * k)).h(px(rf_win::dock::layout::SEPARATOR_WIDTH * k)).w(px(plan::RIGHT_SEP_HEIGHT * k))).bg(pal.separator().hsla()))
                })
                .child(clock)
                // external declarative widgets after the clock (between clock and bell)
                .when_some(widgets_after_row, |d, row| {
                    d.child(div().when(!vertical, |d| d.ml(px(plan::RIGHT_GAP * k))).when(vertical, |d| d.mt(px(plan::RIGHT_GAP * k)).w_full()).child(row))
                })
                .when(self.content.bell, |d| {
                    d.child(
                        div()
                            .id("dock-bell-tip")
                            .when(!vertical, |d| d.ml(px(plan::RIGHT_GAP * k))).when(vertical, |d| d.mt(px(plan::RIGHT_GAP * k)))
                            .on_hover(cx.listener(|me, on: &bool, _, cx| me.own_hover(OwnTip::Bell, *on, cx)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| super::tray_tip::press(cx))
                            .child(bell_button(pal, badge, k, move |cx| open_notifications(mon, cx))),
                    )
                })
                .when(home && show_desktop_on(cx), |d| {
                    d.child(
                        div()
                            .id("dock-show-desktop-tip")
                            .on_hover(cx.listener(|me, on: &bool, _, cx| me.own_hover(OwnTip::ShowDesktop, *on, cx)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                super::tray_tip::press(cx);
                                cx.stop_propagation();
                            })
                            .child(show_desktop_strip(pal, k, vertical)),
                    )
                }),
        )
    }
}

struct RightWidgetLayout {
    start: Vec<rf_core::dock_widget::ValidatedWidget>,
    before: Vec<rf_core::dock_widget::ValidatedWidget>,
    after: Vec<rf_core::dock_widget::ValidatedWidget>,
    mode: plan::WidgetDisplayMode,
    start_widths: Vec<f32>,
    before_widths: Vec<f32>,
    after_widths: Vec<f32>,
}

impl Default for RightWidgetLayout {
    fn default() -> Self {
        Self {
            start: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
            mode: plan::WidgetDisplayMode::Full,
            start_widths: Vec::new(),
            before_widths: Vec::new(),
            after_widths: Vec::new(),
        }
    }
}

/// Resolves the secondary line for a widget pill: live countdown overrides static `secondary_text`.
pub(super) fn widget_secondary_text(w: &rf_core::dock_widget::ValidatedWidget, now_unix: i64) -> Option<String> {
    if let Some(cd) = &w.pill.countdown {
        Some(rf_core::dock_widget::format_pill_countdown(cd, now_unix))
    } else {
        w.pill.secondary_text.clone()
    }
}

pub(super) fn widget_icon(icon: rf_core::dock_widget::WidgetIcon) -> L {
    use rf_core::dock_widget::WidgetIcon as W;
    match icon {
        W::Moon => L::Moon,
        W::Sun => L::Sun,
        W::Sunset => L::Sunset,
        W::SunMoon => L::SunMoon,
        W::CloudSun => L::CloudSun,
        W::CloudMoon => L::CloudMoon,
        W::Clock => L::Clock,
        W::Timer => L::Timer,
        W::Bell => L::Bell,
        W::BellOff => L::BellOff,
        W::Calendar => L::Calendar,
        W::CalendarClock => L::CalendarClock,
        W::Sparkles => L::Sparkles,
        W::Star => L::Star,
        W::Puzzle => L::Puzzle,
    }
}

fn on_widget_click(id: &str, mon: MonId, cx: &mut App) {
    super::panel::toggle_widget(id, mon, cx);
}

pub(super) fn external_widget_pill(
    w: &rf_core::dock_widget::ValidatedWidget,
    width: f32,
    mode: plan::WidgetDisplayMode,
    vertical: bool,
    now_unix: i64,
    pal: Palette,
    k: f32,
    on_click: impl Fn(&mut App) + 'static,
) -> gpui::AnyElement {
    let (hover, pressed) = (pal.hover_fill().hsla(), pal.press_plate().hsla());
    let icon_color = match w.pill.icon_tint {
        rf_core::dock_widget::IconTint::Accent => super::panel_parts::Look::of(pal).accent,
        rf_core::dock_widget::IconTint::Muted => pal.text_secondary().hsla(),
        rf_core::dock_widget::IconTint::Default | rf_core::dock_widget::IconTint::Other => pal.text().hsla(),
    };
    let rtl = w.is_rtl();
    let m = plan::widget_text_metrics(w.pill.text_size);
    let secondary = widget_secondary_text(w, now_unix);
    let glyph = w.pill.icon.map(|ic| Icon::new(widget_icon(ic)).size(px(m.icon_size * k)).text_color(icon_color));

    let base = div()
        .id(SharedString::from(format!("dock-widget-{}", w.id)))
        .h(px(plan::CLOCK_H * k))
        .rounded(px(8. * k))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .on_click(move |_, _, cx| on_click(cx));

    if vertical {
        let short = secondary.unwrap_or_else(|| w.pill.primary_text.clone());
        return base
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(1. * k))
            .children(glyph)
            .child(
                div()
                    .max_w_full()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_size(px(m.sub_size * k))
                    .line_height(px(m.sub_line * k))
                    .text_color(pal.text_secondary().hsla())
                    .text_center()
                    .child(SharedString::from(short)),
            )
            .into_any_element();
    }

    match mode {
        plan::WidgetDisplayMode::IconOnly => {
            let ic = w.pill.icon.unwrap_or(rf_core::dock_widget::WidgetIcon::Clock);
            base.w(px(width * k))
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(widget_icon(ic)).size(px(m.icon_size * k)).text_color(icon_color))
                .into_any_element()
        }
        plan::WidgetDisplayMode::Compact => {
            let label = secondary.filter(|s| !s.is_empty()).unwrap_or_else(|| w.pill.primary_text.clone());
            let text_el = div()
                .overflow_hidden()
                .text_ellipsis()
                .text_size(px(m.sub_size * k))
                .line_height(px(m.sub_line * k))
                .text_color(pal.text().hsla())
                .when(m.bold_primary, |d| d.font_weight(FontWeight::SEMIBOLD))
                .when(rtl, |d| d.text_right())
                .child(SharedString::from(label));
            let row = base
                .w(px(width * k))
                .px(px(plan::WIDGET_PAD_X * k))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(plan::WIDGET_ICON_GAP * k));
            if rtl {
                row.child(text_el).children(glyph).into_any_element()
            } else {
                row.children(glyph).child(text_el).into_any_element()
            }
        }
        plan::WidgetDisplayMode::Full => {
            let single_line = w.pill.primary_text.is_empty() || secondary.is_none();
            let text_col = if single_line {
                let line = if w.pill.primary_text.is_empty() { secondary.unwrap_or_default() } else { w.pill.primary_text.clone() };
                v_flex()
                    .overflow_hidden()
                    .justify_center()
                    .when(rtl, |d| d.items_end())
                    .when(!rtl, |d| d.items_start())
                    .child(
                        div()
                            .max_w_full()
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(m.single_size * k))
                            .line_height(px(m.single_line * k))
                            .text_color(pal.text().hsla())
                            .when(m.bold_primary, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .when(rtl, |d| d.text_right())
                            .child(SharedString::from(line)),
                    )
            } else {
                v_flex()
                    .overflow_hidden()
                    .justify_center()
                    .when(rtl, |d| d.items_end())
                    .when(!rtl, |d| d.items_start())
                    .child(
                        div()
                            .max_w_full()
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(m.primary_size * k))
                            .line_height(px(m.primary_line * k))
                            .text_color(pal.text().hsla())
                            .when(m.bold_primary, |d| d.font_weight(FontWeight::SEMIBOLD))
                            .when(rtl, |d| d.text_right())
                            .child(SharedString::from(w.pill.primary_text.clone())),
                    )
                    .when_some(secondary, |d, sub| {
                        d.child(
                            div()
                                .max_w_full()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_size(px(m.sub_size * k))
                                .line_height(px(m.sub_line * k))
                                .text_color(pal.text_secondary().hsla())
                                .when(rtl, |d| d.text_right())
                                .child(SharedString::from(sub)),
                        )
                    })
            };
            let row = base
                .w(px(width * k))
                .px(px(plan::WIDGET_PAD_X * k))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(plan::WIDGET_ICON_GAP * k));
            if rtl {
                row.child(text_col).children(glyph).into_any_element()
            } else {
                row.children(glyph).child(text_col).into_any_element()
            }
        }
    }
}

/// Classifies a hit control index on the home right island into its menu spot.
/// The tray overflow chevron opens the full glass menu on right-click (`for_menu = true`) since it has no right-click action of its
/// own, while returning `None` for left double-clicks (`for_menu = false`) so rapidly toggling the overflow panel never triggers Show desktop.
#[cfg_attr(not(test), allow(dead_code))]
fn classify_home_hit(hit: usize, visible_tray: usize, has_chevron: bool, buttons: &[Status], for_menu: bool) -> Option<super::island_menu::Spot> {
    classify_home_hit_with_widgets(hit, 0, visible_tray, has_chevron, buttons, 0, 0, for_menu)
}

fn classify_home_hit_with_widgets(
    hit: usize,
    start_count: usize,
    visible_tray: usize,
    has_chevron: bool,
    buttons: &[Status],
    before_count: usize,
    after_count: usize,
    for_menu: bool,
) -> Option<super::island_menu::Spot> {
    use super::island_menu::Spot;
    let hit = hit.checked_sub(start_count)?;
    let cells = visible_tray + usize::from(has_chevron);
    let clock_ix = buttons.len() + before_count;
    let bell_ix = clock_ix + 1 + after_count;
    match hit.checked_sub(cells) {
        None => (for_menu && has_chevron && hit == visible_tray).then_some(Spot::Glass),
        Some(i) if i < buttons.len() => Some(Spot::Status(buttons[i])),
        Some(i) if i < clock_ix => None,
        Some(i) if i == clock_ix => Some(Spot::Clock),
        Some(i) if i < bell_ix => None,
        Some(i) if i == bell_ix => Some(Spot::Bell),
        // (the "Show desktop" strip)
        Some(_) => for_menu.then_some(Spot::Glass),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_wheel_notch_over_the_volume_symbol_is_two_percent() {
        assert_eq!(super::volume_after_notches(0.40, 1, 2), 0.42);
        assert_eq!(super::volume_after_notches(0.40, -3, 2), 0.34);
        assert_eq!(super::volume_after_notches(0.99, 2, 2), 1.0);
        assert_eq!(super::volume_after_notches(0.01, -1, 2), 0.0);
        // a level between steps comes to the nearest step first
        assert_eq!(super::volume_after_notches(0.411, 1, 2), 0.44, "0.411 is taken as the step 0.42, one notch up");
        // a step the user picked (Settings > Dock)
        assert_eq!(super::volume_after_notches(0.40, 1, 1), 0.41);
        assert_eq!(super::volume_after_notches(0.40, -1, 5), 0.35);
        assert_eq!(super::volume_after_notches(0.97, 1, 10), 1.0);
    }

    #[test]
    fn the_wheel_step_is_each_volumes_own_unless_one_is_picked() {
        use crate::settings::Settings;
        let step = |v: u8| Settings { dock_scroll_volume_step: v, ..Default::default() };
        assert_eq!(super::wheel_step(None, true), 2, "no setting read yet: the default");
        assert_eq!(super::wheel_step(None, false), rf_win::appvolume::STEP as u8);
        assert_eq!(super::wheel_step(Some(&step(0)), true), 2);
        assert_eq!(super::wheel_step(Some(&step(0)), false), rf_win::appvolume::STEP as u8);
        assert_eq!(super::wheel_step(Some(&step(1)), true), 1);
        assert_eq!(super::wheel_step(Some(&step(1)), false), 1);
        assert_eq!(super::wheel_step(Some(&step(250)), true), 100, "a number written by hand above the whole is the whole");
    }

    #[test]
    fn the_volume_right_click_is_the_output_devices_unless_the_menu_is_asked_for() {
        assert!(!super::volume_right_click_menu(None), "no setting read yet: off, as the default is");
        assert!(!super::volume_right_click_menu(Some(false)), "switch off: today's right click");
        assert!(super::volume_right_click_menu(Some(true)), "switch on: the menu");
    }

    #[test]
    fn an_upward_wheel_turn_lifts_the_mute() {
        assert!(super::wheel_unmutes(true, 1, 0.42));
        assert!(!super::wheel_unmutes(true, -1, 0.38), "a downward turn leaves the mute as it is");
        assert!(!super::wheel_unmutes(true, 1, 0.0));
        assert!(!super::wheel_unmutes(false, 1, 0.42));
    }

    #[test]
    fn tray_chevron_opens_glass_menu_on_right_click_but_not_double_click_show_desktop() {
        use super::Status;
        use super::super::island_menu::Spot;
        let buttons = [Status::Network, Status::Volume];
        // 2 visible tray icons (indices 0, 1) + chevron (index 2)
        assert_eq!(super::classify_home_hit(0, 2, true, &buttons, true), None, "tray icon keeps its own app menu");
        assert_eq!(super::classify_home_hit(1, 2, true, &buttons, true), None, "tray icon keeps its own app menu");
        assert_eq!(super::classify_home_hit(2, 2, true, &buttons, true), Some(Spot::Glass), "chevron right-click opens full dock menu");
        assert_eq!(super::classify_home_hit(2, 2, true, &buttons, false), None, "chevron double-click must not toggle show desktop");
        assert_eq!(super::classify_home_hit(3, 2, true, &buttons, true), Some(Spot::Status(Status::Network)));
        assert_eq!(super::classify_home_hit(4, 2, true, &buttons, true), Some(Spot::Status(Status::Volume)));
        assert_eq!(super::classify_home_hit(5, 2, true, &buttons, true), Some(Spot::Clock));
        assert_eq!(super::classify_home_hit(6, 2, true, &buttons, true), Some(Spot::Bell));
        assert_eq!(super::classify_home_hit(7, 2, true, &buttons, true), Some(Spot::Glass), "show desktop strip");
        assert_eq!(super::classify_home_hit(7, 2, true, &buttons, false), None, "the strip already toggles on click");
    }

    #[test]
    fn status_glyphs_fit_within_buttons_and_separator_height() {
        use super::{BELL_BADGE_H, BELL_BADGE_RIGHT, BELL_BADGE_TEXT, BELL_BADGE_TOP, STATUS_GLYPH, plan};
        use rf_win::dock::tray_strip as ts;

        assert!(STATUS_GLYPH >= ts::ICON);
        assert!(STATUS_GLYPH <= plan::RIGHT_SEP_HEIGHT, "status icons should not exceed the separator height");
        assert!(STATUS_GLYPH <= plan::BUTTON - 8.0, "status icons keep breathing room inside the 32-unit button");

        // The bell's badge stays inside the button and sits over the glyph's top-right corner, as macOS' dock badge does (issue 1953).
        let glyph_left = (plan::BUTTON - STATUS_GLYPH) / 2.0;
        let badge_right = plan::BUTTON - BELL_BADGE_RIGHT;
        assert!(badge_right <= plan::BUTTON, "the badge stays inside the button");
        assert!(BELL_BADGE_TOP >= 0.0 && BELL_BADGE_TOP + BELL_BADGE_H <= plan::BUTTON, "the badge stays inside the button");
        assert!(BELL_BADGE_TOP + BELL_BADGE_H > glyph_left, "the badge reaches the bell's own corner");
        assert!(badge_right > glyph_left + STATUS_GLYPH / 2.0, "the badge sits over the glyph's right half, not beside it");
        assert!(BELL_BADGE_H > 8.0, "taller than the dot it replaces");
        assert!(BELL_BADGE_TEXT + 2.0 <= BELL_BADGE_H, "the digits have room inside the pill");
    }

    #[test]
    fn the_bell_badge_shows_the_count_and_99_plus_beyond_it() {
        assert_eq!(super::badge_text(0), "0");
        assert_eq!(super::badge_text(1), "1");
        assert_eq!(super::badge_text(42), "42");
        assert_eq!(super::badge_text(99), "99");
        assert_eq!(super::badge_text(100), "99+");
        assert_eq!(super::badge_text(4000), "99+");
    }

    #[test]
    fn external_widgets_shift_clock_and_bell_and_have_isolated_tip_keys() {
        use super::{OwnTip, Status};
        use super::super::island_menu::Spot;
        let buttons = [Status::Network, Status::Volume];
        assert_eq!(super::classify_home_hit_with_widgets(0, 0, 0, false, &buttons, 2, 1, true), Some(Spot::Status(Status::Network)));
        assert_eq!(super::classify_home_hit_with_widgets(1, 0, 0, false, &buttons, 2, 1, true), Some(Spot::Status(Status::Volume)));
        assert_eq!(super::classify_home_hit_with_widgets(2, 0, 0, false, &buttons, 2, 1, true), None);
        assert_eq!(super::classify_home_hit_with_widgets(3, 0, 0, false, &buttons, 2, 1, true), None);
        assert_eq!(super::classify_home_hit_with_widgets(4, 0, 0, false, &buttons, 2, 1, true), Some(Spot::Clock));
        assert_eq!(super::classify_home_hit_with_widgets(5, 0, 0, false, &buttons, 2, 1, true), None);
        assert_eq!(super::classify_home_hit_with_widgets(6, 0, 0, false, &buttons, 2, 1, true), Some(Spot::Bell));
        assert_eq!(super::classify_home_hit_with_widgets(7, 0, 0, false, &buttons, 2, 1, true), Some(Spot::Glass));

        // 1 leading start widget + 2 tray icons + chevron + 2 status + 1 before + clock + 1 after + bell + show desktop
        assert_eq!(super::classify_home_hit_with_widgets(0, 1, 2, true, &buttons, 1, 1, true), None);
        assert_eq!(super::classify_home_hit_with_widgets(1, 1, 2, true, &buttons, 1, 1, true), None);
        assert_eq!(super::classify_home_hit_with_widgets(3, 1, 2, true, &buttons, 1, 1, true), Some(Spot::Glass));
        assert_eq!(super::classify_home_hit_with_widgets(3, 1, 2, true, &buttons, 1, 1, false), None);
        assert_eq!(super::classify_home_hit_with_widgets(4, 1, 2, true, &buttons, 1, 1, true), Some(Spot::Status(Status::Network)));
        assert_eq!(super::classify_home_hit_with_widgets(5, 1, 2, true, &buttons, 1, 1, true), Some(Spot::Status(Status::Volume)));
        assert_eq!(super::classify_home_hit_with_widgets(6, 1, 2, true, &buttons, 1, 1, true), None);
        assert_eq!(super::classify_home_hit_with_widgets(7, 1, 2, true, &buttons, 1, 1, true), Some(Spot::Clock));
        assert_eq!(super::classify_home_hit_with_widgets(8, 1, 2, true, &buttons, 1, 1, true), None);
        assert_eq!(super::classify_home_hit_with_widgets(9, 1, 2, true, &buttons, 1, 1, true), Some(Spot::Bell));
        assert_eq!(super::classify_home_hit_with_widgets(10, 1, 2, true, &buttons, 1, 1, true), Some(Spot::Glass));

        let k_clock = OwnTip::Clock.key();
        let k_bell = OwnTip::Bell.key();
        let k_prayer = OwnTip::Widget("rustyfiles-prayer".into()).key();
        let k_timer = OwnTip::Widget("other-timer".into()).key();
        assert_ne!(k_prayer, k_clock);
        assert_ne!(k_prayer, k_bell);
        assert_ne!(k_prayer, k_timer);
        assert_eq!(k_prayer, OwnTip::Widget("rustyfiles-prayer".into()).key());
    }
}
