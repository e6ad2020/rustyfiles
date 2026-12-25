//! The external Dock widgets' flyout panels as slots of `panel.rs`: placed above the right or left island
//! with HyperGlass, one panel at a time, sharing the same closing and focus rules as `eject_panel.rs` and
//! `panel_more.rs`. A child module of `panel.rs` (included with `#[path]`) so it can use the machinery's
//! private parts. Each window is created lazily on first click for that side; nothing is allocated at startup.

use std::rc::Rc;

use gpui::*;
use rf_core::dock_widget::WidgetSlot as WireSlot;
use rf_win::dock::panel::CloseCause;

use super::{Hooks, PanelId, Side, Slot, host, host_global, open_hidden, panel};
use crate::dock::host::{Kind, MonId};
use crate::dock::widget_view::{self, WidgetPanelView};

/// The shared flyout panel for external Dock widgets anchored to the right island.
pub const WIDGET: PanelId = PanelId("widget");
/// The shared flyout panel for external Dock widgets anchored to the left island.
pub const WIDGET_LEFT: PanelId = PanelId("widget-left");

#[derive(Default)]
struct WidgetSlots {
    right: Option<Entity<WidgetPanelView>>,
    left: Option<Entity<WidgetPanelView>>,
}

impl WidgetSlots {
    fn get(&self, id: PanelId) -> Option<Entity<WidgetPanelView>> {
        if id == WIDGET_LEFT { self.left.clone() } else { self.right.clone() }
    }

    fn set(&mut self, id: PanelId, view: Option<Entity<WidgetPanelView>>) {
        if id == WIDGET_LEFT {
            self.left = view;
        } else {
            self.right = view;
        }
    }
}

impl Global for WidgetSlots {}

struct WidgetHooks {
    id: PanelId,
    handle: WindowHandle<WidgetPanelView>,
    view: Entity<WidgetPanelView>,
}

impl Hooks for WidgetHooks {
    fn on_open(&self, dark: bool, cx: &mut App) {
        let _ = self.handle.update(cx, |v, window, cx| v.on_open(dark, window, cx));
    }
    fn on_reopen(&self, _dark: bool, cx: &mut App) {
        let _ = self.handle.update(cx, |v, window, cx| v.on_reopen(window, cx));
    }
    fn redraw(&self, cx: &mut App) {
        let _ = self.handle.update(cx, |_, window, _| window.refresh());
    }
    fn on_shown(&self, dark: bool, cx: &mut App) {
        let _ = self.handle.update(cx, |v, window, cx| v.on_shown(dark, window, cx));
    }
    fn on_close(&self, cx: &mut App) {
        let _ = self.handle.update(cx, |v, window, cx| v.on_close(window, cx));
    }
    fn on_hidden(&self, cx: &mut App) {
        let _ = self.handle.update(cx, |v, window, cx| v.on_hidden(window, cx));
        scrub(&self.handle, cx);
    }
    fn size(&self, cx: &App) -> (f32, f32) {
        self.view.read(cx).size(cx)
    }
    fn remove(&self, cx: &mut App) {
        let _ = self.handle.update(cx, |v, window, cx| {
            v.on_hidden(window, cx);
            window.remove_window();
        });
        if cx.has_global::<WidgetSlots>() {
            let id = self.id;
            cx.update_global::<WidgetSlots, _>(|s, _| s.set(id, None));
        }
    }
}

/// Replaces the hidden window's retained frame and shaped text buffers with two empty draws (matching `panel_more.rs`).
fn scrub(handle: &WindowHandle<WidgetPanelView>, cx: &mut App) {
    for _ in 0..2 {
        let _ = cx.update_window((*handle).into(), |_, window, cx| window.draw(cx).clear(cx));
    }
}

/// Makes the requested widget panel window (`WIDGET` or `WIDGET_LEFT`), hidden, and its slot.
pub(super) fn create_for(id: PanelId, cx: &mut App) -> bool {
    if panel(cx).is_some_and(|p| p.slot(id).is_some()) {
        return true;
    }
    let (kind, side, island_opt) = if id == WIDGET_LEFT {
        (Kind::Left, Side::Left, panel(cx).and_then(|p| p.left_island.clone()))
    } else {
        (Kind::Right, Side::Right, panel(cx).and_then(|p| p.right_island.clone()))
    };
    let Some((scale, _)) = host::monitor_work(cx) else { return false };
    let Some(near) = host::visible_glass_rect(kind, cx) else { return false };
    let Some(island) = island_opt else { return false };
    let display = cx.primary_display().map(|d| d.id());
    let size = widget_view::size_for(widget_view::active_widget(cx).as_ref());
    let Some(handle) = open_hidden(size, display, near, scale, move |window, cx| WidgetPanelView::new_for(id, window, cx), cx) else { return false };
    let Ok(view) = handle.entity(cx) else { return false };
    let hwnd = handle.update(cx, |_, window, _| crate::look::window::hwnd_of(window)).unwrap_or(0);
    if hwnd == 0 {
        return false;
    }
    let window = handle.window_id();
    if !cx.has_global::<WidgetSlots>() {
        cx.set_global(WidgetSlots::default());
    }
    let view_clone = view.clone();
    cx.update_global::<WidgetSlots, _>(|s, _| s.set(id, Some(view_clone)));
    host_global(cx).slots.push(Slot { id, kind, side, hwnd, window, island, hooks: Rc::new(WidgetHooks { id, handle, view }) });
    true
}

/// Opens the flyout for `widget_id` anchored to its owning island (`WIDGET_LEFT` or `WIDGET`),
/// switches content in place when already open on that same island for a different widget,
/// or closes it when clicking the currently shown widget again.
pub fn toggle_widget(widget_id: &str, mon: MonId, cx: &mut App) {
    let Some(target) = crate::dock::widgets_feed::list(cx)
        .into_iter()
        .find(|w| w.id == widget_id && w.panel.is_some())
    else {
        return;
    };
    let target_panel = if target.slot == WireSlot::Left { WIDGET_LEFT } else { WIDGET };
    let is_open = panel(cx).is_some_and(|p| p.open == Some(target_panel));
    let same_mon = host::active(cx) == mon;
    let current = widget_view::active_widget_id(cx);
    if is_open && same_mon && current.as_deref() != Some(widget_id) {
        widget_view::set_active_widget(Some(widget_id.to_string()), cx);
        if let Some(view) = cx.try_global::<WidgetSlots>().and_then(|s| s.get(target_panel)) {
            view.update(cx, |v, cx| v.select(widget_id.to_string(), cx));
        }
        return;
    }
    widget_view::set_active_widget(Some(widget_id.to_string()), cx);
    super::more::toggle_made(target_panel, mon, cx);
}

/// Closes either widget flyout if currently open (e.g., when `dock_external_widgets` is switched off).
pub fn close_widget_if_open(cx: &mut App) {
    if panel(cx).is_some_and(|p| p.open == Some(WIDGET) || p.open == Some(WIDGET_LEFT)) {
        super::close(CloseCause::Chosen, cx);
    }
}
