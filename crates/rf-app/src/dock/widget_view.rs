//! HyperGlass flyout panel for declarative external Dock widgets (`<addons_root>/dock-widgets/<id>.json`).
//!
//! Renders the active widget's header, optional live `HH:MM:SS` countdown, scrollable schedule/info rows,
//! and optional trusted footer action button (`--settings` or `--dock-action <slug>`). The 1-second
//! countdown ticker runs strictly while the panel is open and showing a widget with `countdown_target_unix`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::*;
use rf_core::dock_widget::{self, IconTint, RowState, ValidatedAction, ValidatedWidget, WidgetTextSize};
use rf_ui::{FluentBuilder as _, Icon, h_flex, v_flex};
use rf_win::dock::panel::{self as geo, CloseCause};

use super::panel_parts::Look;
use crate::glass_watch::{self, PopupGlass};

/// Panel width, logical px (aligned with the right-island flyouts).
pub const WIDTH: f32 = 320.0;
const PAD: f32 = 16.0;
const SECTION_GAP: f32 = 10.0;
const HEADER_H: f32 = 24.0;
const SUBTITLE_H: f32 = 18.0;
const HERO_WITH_LABEL_H: f32 = 66.0;
const HERO_BARE_H: f32 = 50.0;
const ROW_H: f32 = 34.0;
const ROW_GAP: f32 = 4.0;
const FOOTER_H: f32 = 34.0;
const MIN_H: f32 = 96.0;
const MAX_H: f32 = 520.0;

#[derive(Clone, Copy)]
struct PanelMetrics {
    width: f32,
    header_h: f32,
    subtitle_h: f32,
    hero_label_h: f32,
    hero_bare_h: f32,
    row_h: f32,
    footer_h: f32,
    icon: f32,
    header_font: f32,
    subtitle_font: f32,
    hero_label_font: f32,
    hero_font: f32,
    hero_line: f32,
    body_font: f32,
    badge_font: f32,
    badge_max_w: f32,
    value_max_w: f32,
}

impl PanelMetrics {
    fn of(size: WidgetTextSize) -> Self {
        match size {
            WidgetTextSize::Normal | WidgetTextSize::Other => Self {
                width: WIDTH,
                header_h: HEADER_H,
                subtitle_h: SUBTITLE_H,
                hero_label_h: HERO_WITH_LABEL_H,
                hero_bare_h: HERO_BARE_H,
                row_h: ROW_H,
                footer_h: FOOTER_H,
                icon: 18.0,
                header_font: 15.0,
                subtitle_font: 12.0,
                hero_label_font: 11.0,
                hero_font: 26.0,
                hero_line: 30.0,
                body_font: 13.0,
                badge_font: 10.0,
                badge_max_w: 76.0,
                value_max_w: 120.0,
            },
            WidgetTextSize::Large => Self {
                width: 340.0,
                header_h: 28.0,
                subtitle_h: 20.0,
                hero_label_h: 74.0,
                hero_bare_h: 56.0,
                row_h: 38.0,
                footer_h: 38.0,
                icon: 20.0,
                header_font: 17.0,
                subtitle_font: 13.5,
                hero_label_font: 12.5,
                hero_font: 30.0,
                hero_line: 34.0,
                body_font: 14.5,
                badge_font: 11.0,
                badge_max_w: 84.0,
                value_max_w: 132.0,
            },
            WidgetTextSize::Xlarge => Self {
                width: 360.0,
                header_h: 32.0,
                subtitle_h: 22.0,
                hero_label_h: 82.0,
                hero_bare_h: 62.0,
                row_h: 42.0,
                footer_h: 42.0,
                icon: 22.0,
                header_font: 19.0,
                subtitle_font: 15.0,
                hero_label_font: 14.0,
                hero_font: 34.0,
                hero_line: 38.0,
                body_font: 16.0,
                badge_font: 12.0,
                badge_max_w: 92.0,
                value_max_w: 144.0,
            },
        }
    }
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Currently selected widget ID shown by the shared `WIDGET` flyout panel.
#[derive(Default)]
pub struct ActiveWidget(pub Option<String>);

impl Global for ActiveWidget {}

pub fn active_widget_id(cx: &App) -> Option<String> {
    cx.try_global::<ActiveWidget>().and_then(|a| a.0.clone())
}

pub fn set_active_widget(id: Option<String>, cx: &mut App) {
    if !cx.has_global::<ActiveWidget>() {
        cx.set_global(ActiveWidget(id));
    } else {
        cx.update_global::<ActiveWidget, _>(|a, _| a.0 = id);
    }
}

pub fn active_widget(cx: &App) -> Option<ValidatedWidget> {
    let id = active_widget_id(cx)?;
    super::widgets_feed::list(cx).into_iter().find(|w| w.id == id)
}

/// Computes the flyout panel size `(width, height)` for the given widget.
pub fn size_for(widget: Option<&ValidatedWidget>) -> (f32, f32) {
    let Some(panel) = widget.and_then(|w| w.panel.as_ref()) else {
        return (WIDTH, MIN_H);
    };
    let m = PanelMetrics::of(panel.text_size);
    let mut h = 2.0 * PAD + m.header_h;
    if panel.subtitle.is_some() {
        h += m.subtitle_h;
    }
    if panel.countdown_target_unix.is_some() {
        h += SECTION_GAP + if panel.countdown_label.is_some() { m.hero_label_h } else { m.hero_bare_h };
    }
    if !panel.rows.is_empty() {
        let rows = panel.rows.len() as f32;
        let gaps = panel.rows.len().saturating_sub(1) as f32;
        h += SECTION_GAP + rows * m.row_h + gaps * ROW_GAP;
    }
    if panel.footer_action.is_some() {
        h += SECTION_GAP + m.footer_h;
    }
    (m.width, h.clamp(MIN_H, MAX_H))
}

/// Builds the fixed, allowlisted argv for a trusted add-on footer action (never passes through a shell).
pub(crate) fn action_args(theme: &str, lang: &str, action: &ValidatedAction) -> Vec<String> {
    let mut args = vec!["--theme".to_string(), theme.to_string(), "--lang".to_string(), lang.to_string()];
    match action {
        ValidatedAction::OpenSettings => args.push("--settings".to_string()),
        ValidatedAction::Custom(slug) => {
            args.push("--dock-action".to_string());
            args.push(slug.clone());
        }
    }
    args
}

/// Opt-in allowlisted directories for resolving a live same-user widget process in local dev mode.
/// Empty in production (when neither `RUSTYFILES_WIDGET_DEV_DIR` nor `RUSTYFILES_CONFIG_DIR` is set).
pub(crate) fn dev_allowed_roots(dev_dir_env: Option<&str>, config_dir_set: bool, addons_root: Option<PathBuf>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = dev_dir_env.map(str::trim).filter(|s| !s.is_empty()) {
        roots.push(PathBuf::from(dir));
    }
    if config_dir_set
        && let Some(root) = addons_root
    {
        roots.push(root);
    }
    roots
}

/// Dispatches a validated footer action strictly off the UI thread, closing the flyout immediately.
fn dispatch_footer_action(widget: &ValidatedWidget, action: ValidatedAction, cx: &mut App) {
    let (theme, lang) = match cx.try_global::<crate::settings::Settings>() {
        Some(s) => {
            let theme = match s.theme {
                crate::settings::ThemePref::System => "system",
                crate::settings::ThemePref::Light => "light",
                crate::settings::ThemePref::Dark => "dark",
                crate::settings::ThemePref::Black => "black",
            };
            (theme, s.language.code().to_string())
        }
        None => ("system", "en".to_string()),
    };
    let args = action_args(theme, &lang, &action);
    let id = widget.id.clone();
    let pid = widget.pid;
    let pid_start_ms = widget.pid_start_unix_ms;
    crate::addon_look::refresh(cx);
    let look = crate::addon_look::path();
    rf_win::look::win::allow_any_foreground();
    cx.defer(|cx| super::panel::close(CloseCause::Chosen, cx));

    cx.background_executor()
        .spawn(async move {
            let exe = crate::addons::program(&id).or_else(|| {
                let dev_dir = std::env::var("RUSTYFILES_WIDGET_DEV_DIR").ok();
                let config_set = std::env::var_os("RUSTYFILES_CONFIG_DIR").is_some();
                let roots = dev_allowed_roots(dev_dir.as_deref(), config_set, crate::addons::root());
                if roots.is_empty() {
                    return None;
                }
                rf_win::dock::widget_proc::dev_exe_of_pid(pid, pid_start_ms, &roots)
            });
            let Some(exe) = exe else {
                log::warn!("dock: widget {id} footer action ignored (no trusted executable found)");
                return;
            };
            let mut cmd = std::process::Command::new(&exe);
            cmd.args(&args);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            if let Some(look) = look {
                cmd.env("RUSTYFILES_LOOK", look);
            }
            if let Err(e) = cmd.spawn() {
                log::warn!("dock: widget {id} action failed to start {}: {e}", exe.display());
            }
        })
        .detach();
}

pub struct WidgetPanelView {
    panel_id: rf_win::dock::panel::PanelId,
    hwnd: isize,
    popup: Option<PopupGlass>,
    _watch: Option<Task<()>>,
    _tick: Option<Task<()>>,
    shown: bool,
    closing: bool,
    anim: Option<(Instant, bool)>,
    focus: FocusHandle,
    reported: (f32, f32),
    widget_id: Option<String>,
    _obs_widgets: Subscription,
    _obs_settings: Subscription,
}

impl WidgetPanelView {
    pub fn new_for(panel_id: rf_win::dock::panel::PanelId, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let obs_widgets = cx.observe_global::<super::widgets_feed::DockWidgets>(|this: &mut Self, cx| {
            this.on_widgets_changed(cx);
        });
        let obs_settings = cx.observe_global::<crate::settings::Settings>(|this: &mut Self, cx| {
            this.on_widgets_changed(cx);
        });
        let widget_id = active_widget_id(cx);
        let reported = size_for(active_widget(cx).as_ref());
        WidgetPanelView {
            panel_id,
            hwnd: crate::look::window::hwnd_of(window),
            popup: None,
            _watch: None,
            _tick: None,
            shown: false,
            closing: false,
            anim: None,
            focus: cx.focus_handle(),
            reported,
            widget_id,
            _obs_widgets: obs_widgets,
            _obs_settings: obs_settings,
        }
    }

    fn current_widget(&self, cx: &App) -> Option<ValidatedWidget> {
        let id = self.widget_id.as_deref()?;
        super::widgets_feed::list(cx).into_iter().find(|w| w.id == id)
    }

    pub fn size(&self, cx: &App) -> (f32, f32) {
        size_for(self.current_widget(cx).as_ref())
    }

    fn live(&self) -> bool {
        self.shown && !self.closing
    }

    fn refit(&mut self, cx: &mut Context<Self>) {
        let size = self.size(cx);
        if size != self.reported {
            self.reported = size;
            super::panel::relayout_sized(self.panel_id, size, cx);
        }
    }

    /// Runs the 1-second aligned countdown timer strictly while visible with a countdown target.
    fn sync_ticker(&mut self, cx: &mut Context<Self>) {
        let want = self.live()
            && self
                .current_widget(cx)
                .and_then(|w| w.panel)
                .and_then(|p| p.countdown_target_unix)
                .is_some();
        if !want {
            self._tick = None;
            return;
        }
        if self._tick.is_some() {
            return;
        }
        self._tick = Some(cx.spawn(async move |this, cx| {
            loop {
                let wait = super::cal_view::ms_to_next_second(rf_win::dock::clock::local_time().millisecond) + 5;
                cx.background_executor().timer(Duration::from_millis(wait)).await;
                let keep = this
                    .update(cx, |me, cx| {
                        if !me.live() {
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        }));
    }

    fn on_widgets_changed(&mut self, cx: &mut Context<Self>) {
        if !self.shown {
            return;
        }
        let enabled = cx.try_global::<crate::settings::Settings>().is_some_and(|s| s.dock_external_widgets);
        let matching = self.current_widget(cx).is_some_and(|w| {
            let want_left = self.panel_id == super::panel::WIDGET_LEFT;
            let is_left = w.slot == dock_widget::WidgetSlot::Left;
            w.panel.is_some() && is_left == want_left
        });
        if !enabled || !matching {
            self._tick = None;
            if !self.closing {
                cx.defer(|cx| super::panel::close(CloseCause::Chosen, cx));
            }
            return;
        }
        self.sync_ticker(cx);
        self.refit(cx);
        cx.notify();
    }

    /// Switches the open flyout to another widget in place without closing the window.
    pub fn select(&mut self, widget_id: String, cx: &mut Context<Self>) {
        self.widget_id = Some(widget_id);
        self.sync_ticker(cx);
        self.refit(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------ opening and closing (called by widget_panel.rs)

    pub fn on_open(&mut self, _dark: bool, _window: &mut Window, cx: &mut Context<Self>) {
        self.widget_id = active_widget_id(cx);
        self.shown = true;
        self.closing = false;
        self.anim = Some((Instant::now(), true));
        self.reported = self.size(cx);
        self.sync_ticker(cx);
        cx.notify();
    }

    pub fn on_reopen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.widget_id = active_widget_id(cx);
        self.shown = true;
        self.closing = false;
        self.anim = None;
        self.sync_ticker(cx);
        self.refit(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn on_shown(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup.is_none() && self.shown {
            self.popup = Some(match super::grow_host::shape_for_attach(self.panel_id, cx) {
                Some((shape, radius)) => PopupGlass::start_dock_panel_shaped(self.hwnd, dark, shape, radius),
                None => PopupGlass::start_dock_panel(self.hwnd, dark),
            });
            self._watch = Some(glass_watch::watch(cx, |this: &mut Self| this.popup.as_mut()));
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn on_close(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.closing = true;
        self.anim = Some((Instant::now(), false));
        self._tick = None;
        cx.notify();
    }

    pub fn on_hidden(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.shown = false;
        self.closing = false;
        self.anim = None;
        self.popup = None;
        self._watch = None;
        self._tick = None;
        cx.notify();
    }
}

impl Render for WidgetPanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.keep_left_to_right(true);
        if !self.shown {
            return div().size_full().into_any_element();
        }
        let pal = super::panel::palette(cx);
        let look = Look::of(pal);
        let grown = super::grow_host::view_frame(self.panel_id, cx);
        let fill = glass_watch::dock_panel_fill(look.dark, grown.map_or_else(|| self.popup.as_ref().is_none_or(|g| g.fallback()), |g| g.plain));
        let frame = match (self.anim, grown) {
            (_, Some(_)) | (None, None) => geo::Frame { opacity: 1.0, drop_px: 0.0, done: true },
            (Some((t, opening)), None) => geo::frame(t.elapsed().as_millis() as u32, opening, crate::settings::animations()),
        };
        if !frame.done || grown.is_some_and(|g| g.moving) {
            window.request_animation_frame();
        }

        let (text, secondary) = (look.pal.text().hsla(), look.pal.text_secondary().hsla());
        let (hover, pressed, field) = (look.pal.hover_fill().hsla(), look.pal.press_plate().hsla(), look.pal.field_fill().hsla());

        let mut body = v_flex().size_full().p(px(PAD)).gap(px(SECTION_GAP)).opacity(frame.opacity).mt(px(frame.drop_px));
        let mut body_font = 13.0;

        if let Some(widget) = self.current_widget(cx)
            && let Some(panel) = widget.panel.clone()
        {
            let rtl = widget.is_rtl();
            let m = PanelMetrics::of(panel.text_size);
            body_font = m.body_font;
            let icon_color = match widget.pill.icon_tint {
                IconTint::Accent => look.accent,
                IconTint::Muted => secondary,
                IconTint::Default | IconTint::Other => text,
            };
            let icon_el = widget.pill.icon.map(|ic| Icon::new(super::right::widget_icon(ic)).size(px(m.icon)).text_color(icon_color));
            let header_text = v_flex()
                .flex_1()
                .min_w_0()
                .when(rtl, |d| d.items_end())
                .child(
                    div()
                        .w_full()
                        .h(px(m.header_h))
                        .flex()
                        .items_center()
                        .when(rtl, |d| d.justify_end().text_right())
                        .truncate()
                        .text_size(px(m.header_font))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(panel.header.clone())),
                )
                .when_some(panel.subtitle.clone(), |d, sub| {
                    d.child(
                        div()
                            .w_full()
                            .h(px(m.subtitle_h))
                            .when(rtl, |d| d.text_right())
                            .truncate()
                            .text_size(px(m.subtitle_font))
                            .text_color(secondary)
                            .child(SharedString::from(sub)),
                    )
                });
            let header_row = h_flex()
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .items_center()
                .gap(px(8.));
            body = body.child(if rtl {
                header_row.child(header_text).children(icon_el)
            } else {
                header_row.children(icon_el).child(header_text)
            });

            if let Some(target_unix) = panel.countdown_target_unix {
                let remaining = target_unix.saturating_sub(super::widgets_feed::now_unix_secs());
                let hms = dock_widget::format_countdown_hms(remaining);
                body = body.child(
                    v_flex()
                        .w_full()
                        .flex_shrink_0()
                        .rounded(px(10.))
                        .bg(field)
                        .px(px(12.))
                        .py(px(10.))
                        .gap(px(2.))
                        .when(rtl, |d| d.items_end())
                        .when_some(panel.countdown_label.clone(), |d, label| {
                            d.child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_size(px(m.hero_label_font))
                                    .text_color(secondary)
                                    .when(rtl, |d| d.text_right())
                                    .child(SharedString::from(label)),
                            )
                        })
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_size(px(m.hero_font))
                                .line_height(px(m.hero_line))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(text)
                                .when(rtl, |d| d.text_right())
                                .child(SharedString::from(hms)),
                        ),
                );
            }

            if !panel.rows.is_empty() {
                let mut rows_col = v_flex().id("widget-rows").w_full().flex_1().min_h_0().gap(px(ROW_GAP)).overflow_y_scroll();
                for row in &panel.rows {
                    let is_next = row.state == RowState::Next;
                    let is_current = row.state == RowState::Current;
                    let is_passed = row.state == RowState::Passed;
                    let is_muted = row.state == RowState::Muted;
                    let row_color = if is_passed || is_muted { secondary } else { text };
                    let weight = if is_next || is_current { FontWeight::SEMIBOLD } else { FontWeight::NORMAL };
                    let badge_bg = if is_next { look.accent } else { field };
                    let badge_fg = if is_next { look.on_accent } else { secondary };
                    let label_el = div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(rtl, |d| d.text_right())
                        .child(SharedString::from(row.label.clone()));
                    let badge_el = row.badge.clone().map(|badge| {
                        div()
                            .flex_shrink_0()
                            .max_w(px(m.badge_max_w))
                            .truncate()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded_full()
                            .bg(badge_bg)
                            .text_color(badge_fg)
                            .text_size(px(m.badge_font))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(badge))
                    });
                    let value_el = div()
                        .flex_shrink_0()
                        .max_w(px(m.value_max_w))
                        .truncate()
                        .when(rtl, |d| d.text_left())
                        .when(!rtl, |d| d.text_right())
                        .child(SharedString::from(row.value.clone()));
                    let row_flex = h_flex()
                        .w_full()
                        .min_w_0()
                        .h(px(m.row_h))
                        .flex_shrink_0()
                        .px(px(10.))
                        .gap(px(8.))
                        .items_center()
                        .rounded(px(8.))
                        .when(is_passed, |d| d.opacity(0.75))
                        .when(is_next, |d| d.bg(look.accent.opacity(0.16)).border_1().border_color(look.accent.opacity(0.35)))
                        .when(is_current, |d| d.bg(field))
                        .text_color(row_color)
                        .font_weight(weight);
                    rows_col = rows_col.child(if rtl {
                        row_flex.child(value_el).children(badge_el).child(label_el)
                    } else {
                        row_flex.child(label_el).children(badge_el).child(value_el)
                    });
                }
                body = body.child(rows_col);
            }

            if let Some(footer) = panel.footer_action.clone() {
                let widget_for_click = widget.clone();
                let action = footer.action.clone();
                body = body.child(
                    div()
                        .id("widget-footer-action")
                        .w_full()
                        .h(px(m.footer_h))
                        .flex_shrink_0()
                        .px(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .bg(field)
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .active(move |s| s.bg(pressed))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.live() {
                                dispatch_footer_action(&widget_for_click, action.clone(), cx);
                            }
                        }))
                        .child(div().max_w_full().truncate().font_weight(FontWeight::MEDIUM).child(SharedString::from(footer.label))),
                );
            }
        }

        div()
            .id("widget-panel")
            .relative()
            .size_full()
            .when(grown.is_none(), |d| d.bg(fill))
            .children(grown.map(|g| super::grow_view::wash(&g, fill)))
            .children(grown.and_then(|g| super::grow_view::hairline(&g, look.pal)))
            .text_color(text)
            .text_size(px(body_font))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if this.live() && ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.defer(|cx| super::panel::close(CloseCause::Escape, cx));
                }
            }))
            .child(match grown {
                Some(g) => super::grow_view::body(&g, body).into_any_element(),
                None => body.into_any_element(),
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rf_core::dock_widget::{
        IconTint, RowState, ValidatedAction, ValidatedFooterAction, ValidatedPanel, ValidatedPill, ValidatedRow, ValidatedWidget, WidgetDir, WidgetIcon,
        WidgetPosition, WidgetSlot, WidgetTextSize,
    };

    use super::{FOOTER_H, HEADER_H, HERO_BARE_H, HERO_WITH_LABEL_H, MAX_H, MIN_H, PAD, ROW_GAP, ROW_H, SECTION_GAP, SUBTITLE_H, WIDTH, action_args, dev_allowed_roots, size_for};

    fn widget_with(panel: Option<ValidatedPanel>) -> ValidatedWidget {
        ValidatedWidget {
            id: "rustyfiles-prayer".into(),
            pid: 1,
            pid_start_unix_ms: 1,
            updated_at_unix: 1,
            ttl_secs: 120,
            title: "Prayer Times".into(),
            dir: WidgetDir::Auto,
            slot: WidgetSlot::Right,
            position: WidgetPosition::Before,
            order: 100,
            pill: ValidatedPill {
                icon: Some(WidgetIcon::Moon),
                icon_tint: IconTint::Default,
                primary_text: "Asr".into(),
                secondary_text: None,
                countdown: None,
                min_width_units: None,
                tooltip: None,
                text_size: WidgetTextSize::Normal,
            },
            panel,
        }
    }

    fn row(n: usize) -> ValidatedRow {
        ValidatedRow { label: format!("Prayer {n}"), value: "12:00".into(), state: RowState::Normal, badge: None }
    }

    #[test]
    fn sizes_panel_for_empty_minimal_full_and_clamped_rows() {
        assert_eq!(size_for(None), (WIDTH, MIN_H));
        assert_eq!(size_for(Some(&widget_with(None))), (WIDTH, MIN_H));

        let header_only = widget_with(Some(ValidatedPanel {
            header: "Prayer".into(),
            subtitle: None,
            countdown_label: None,
            countdown_target_unix: None,
            rows: Vec::new(),
            footer_action: None,
            text_size: WidgetTextSize::Normal,
        }));
        assert_eq!(size_for(Some(&header_only)), (WIDTH, MIN_H));

        let bare_hero = widget_with(Some(ValidatedPanel {
            header: "Prayer".into(),
            subtitle: None,
            countdown_label: None,
            countdown_target_unix: Some(1_000),
            rows: Vec::new(),
            footer_action: None,
            text_size: WidgetTextSize::Normal,
        }));
        assert_eq!(size_for(Some(&bare_hero)), (WIDTH, 2.0 * PAD + HEADER_H + SECTION_GAP + HERO_BARE_H));

        let prayer = widget_with(Some(ValidatedPanel {
            header: "Prayer Times".into(),
            subtitle: Some("Cairo".into()),
            countdown_label: Some("Next prayer".into()),
            countdown_target_unix: Some(1_000),
            rows: (0..6).map(row).collect(),
            footer_action: Some(ValidatedFooterAction { label: "Settings".into(), action: ValidatedAction::OpenSettings }),
            text_size: WidgetTextSize::Normal,
        }));
        let expected = 2.0 * PAD + HEADER_H + SUBTITLE_H + SECTION_GAP + HERO_WITH_LABEL_H + SECTION_GAP + 6.0 * ROW_H + 5.0 * ROW_GAP + SECTION_GAP + FOOTER_H;
        assert_eq!(size_for(Some(&prayer)), (WIDTH, expected));

        let many = widget_with(Some(ValidatedPanel {
            header: "Prayer Times".into(),
            subtitle: Some("Cairo".into()),
            countdown_label: Some("Next".into()),
            countdown_target_unix: Some(1_000),
            rows: (0..16).map(row).collect(),
            footer_action: Some(ValidatedFooterAction { label: "Settings".into(), action: ValidatedAction::OpenSettings }),
            text_size: WidgetTextSize::Normal,
        }));
        assert_eq!(size_for(Some(&many)), (WIDTH, MAX_H));

        let sized = |sz| {
            size_for(Some(&widget_with(Some(ValidatedPanel {
                header: "Prayer Times".into(),
                subtitle: Some("Cairo".into()),
                countdown_label: Some("Next".into()),
                countdown_target_unix: Some(1_000),
                rows: (0..3).map(row).collect(),
                footer_action: Some(ValidatedFooterAction { label: "Settings".into(), action: ValidatedAction::OpenSettings }),
                text_size: sz,
            }))))
        };
        let sn = sized(WidgetTextSize::Normal);
        let sl = sized(WidgetTextSize::Large);
        let sx = sized(WidgetTextSize::Xlarge);
        assert!(sn.0 < sl.0 && sl.0 < sx.0);
        assert!(sn.1 < sl.1 && sl.1 < sx.1);
        assert!(sx.1 <= MAX_H);
    }

    #[test]
    fn builds_allowlisted_action_args_without_shell() {
        assert_eq!(action_args("dark", "en", &ValidatedAction::OpenSettings), vec!["--theme", "dark", "--lang", "en", "--settings"]);
        assert_eq!(
            action_args("light", "ar", &ValidatedAction::Custom("refresh".into())),
            vec!["--theme", "light", "--lang", "ar", "--dock-action", "refresh"]
        );
    }

    #[test]
    fn dev_allowed_roots_stay_empty_unless_opted_in() {
        let addons = PathBuf::from("/tmp/addons");
        assert!(dev_allowed_roots(None, false, Some(addons.clone())).is_empty());
        assert!(dev_allowed_roots(Some("   "), false, Some(addons.clone())).is_empty());
        assert_eq!(dev_allowed_roots(Some("/tmp/dev"), false, Some(addons.clone())), vec![PathBuf::from("/tmp/dev")]);
        assert_eq!(dev_allowed_roots(None, true, Some(addons.clone())), vec![addons.clone()]);
        assert_eq!(dev_allowed_roots(Some("/tmp/dev"), true, Some(addons.clone())), vec![PathBuf::from("/tmp/dev"), addons]);
    }
}
