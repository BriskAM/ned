//! Small floating windows. A link opens one, and a link in it opens the next.

use super::{icon, icon_button, kind_icon};
use crate::app::{Ned, Tab};
use crate::theme::Palette;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::*;
use gpui_kit::*;

const WIDTH: f32 = 540.;
const HEIGHT: f32 = 460.;
const MOST: usize = 8;

pub struct Popup {
    pub tab: Tab,
    pub at: Point<Pixels>,
}

impl Ned {
    pub fn open_popup(&mut self, id: ned_core::Id, cx: &mut Context<Self>) {
        self.open_popup_tab(Tab::Note(self.world.note(id).path.clone()), cx);
    }

    pub fn open_popup_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.remember(&tab);
        if let Some(i) = self.popups.iter().position(|p| p.tab == tab) {
            let popup = self.popups.remove(i);
            self.popups.push(popup);
        } else {
            if self.popups.len() == MOST {
                self.popups.remove(0);
            }
            let step = self.popups.len() as f32 * 28.;
            let left = (f32::from(self.viewport.width) - WIDTH) / 2. + 40. + step;
            self.popups.push(Popup { tab, at: point(px(left.max(20.)), px(76. + step)) });
        }
        self.sync_terminal(cx);
        cx.notify();
    }

    pub fn close_popup(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.popups.len() {
            self.popups.remove(index);
            self.sync_terminal(cx);
            cx.notify();
        }
    }

    /// Moves a popup into a tab of the focused pane.
    pub fn popup_to_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.popups.len() {
            let popup = self.popups.remove(index);
            self.open_tab(popup.tab, cx);
            self.sync_terminal(cx);
        }
    }

    pub(super) fn popup_views(&self, p: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let height = (HEIGHT * self.ui_scale).min(f32::from(self.viewport.height) - 120.);
        let width = (WIDTH * self.ui_scale).min(f32::from(self.viewport.width) - 40.);
        let mut out = Vec::new();
        for (i, popup) in self.popups.iter().enumerate() {
            let (title, glyph, colour) = match &popup.tab {
                Tab::Note(path) => {
                    let Some(id) = self.world.find_path(path) else { continue };
                    let note = self.world.note(id);
                    (note.title.clone(), kind_icon(note.kind), p.kind(note.kind))
                }
                Tab::Asset(path) => {
                    let glyph = match ned_core::Media::of(path) {
                        Some(ned_core::Media::Audio) => IconName::AudioLines,
                        Some(ned_core::Media::Video) => IconName::Film,
                        _ => IconName::Image,
                    };
                    (path.file_name().unwrap_or_default().to_string_lossy().into_owned(), glyph, p.muted)
                }
                Tab::File(path) => (path.file_name().unwrap_or_default().to_string_lossy().into_owned(), IconName::File, p.muted),
                Tab::Diff { .. } => continue,
            };
            let head = div()
                .id(("popup-head", i))
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .h(rems(super::HEAD))
                .pl_2p5()
                .pr_1()
                .bg(p.panel)
                .border_b_1()
                .border_color(p.border)
                .cursor_move()
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    // The dragged popup comes to the front.
                    let popup = this.popups.remove(i);
                    let grab = event.position - popup.at;
                    this.popups.push(popup);
                    this.popup_drag = Some(grab);
                    cx.notify();
                }))
                .child(icon(glyph, colour))
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().child(title))
                .when(matches!(&popup.tab, Tab::Note(path) | Tab::File(path) if self.dirty(path)), |d| d.child(div().flex_none().size(rems(6./14.)).rounded_full().bg(p.yellow)))
                .child(super::hint_key(icon_button(("popup-tab", i), IconName::Maximize2, false, p), "Open in a tab", crate::PopupToTab).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(move |this, _, _, cx| this.popup_to_tab(i, cx))))
                .child(super::hint_key(icon_button(("popup-close", i), IconName::X, false, p), "Close", crate::Dismiss).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(cx.listener(move |this, _, window, cx| this.ask_close_popup(i, window, cx))));
            let body = match &popup.tab {
                Tab::Asset(path) => self.asset_view(100 + i, path, p, cx),
                Tab::File(path) => self.file_view(100 + i, path, p, cx),
                Tab::Note(path) | Tab::Diff { path, .. } => match self.world.find_path(path) {
                    Some(id) => self.note_body(100 + i, id, p, cx),
                    None => continue,
                },
            };
            out.push(
                div()
                    .absolute()
                    .left(popup.at.x)
                    .top(popup.at.y)
                    .w(px(width))
                    .h(px(height))
                    .flex()
                    .flex_col()
                    .bg(p.editor)
                    .border_1()
                    .border_color(p.border)
                    .rounded_lg()
                    .shadow_xl()
                    .overflow_hidden()
                    .occlude()
                    .child(head)
                    .child(div().flex_1().min_h_0().child(body))
                    .into_any_element(),
            );
        }
        // While a popup is dragged, the whole window follows the pointer.
        if let Some(grab) = self.popup_drag {
            out.push(
                div()
                    .id("popup-drag")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .cursor_move()
                    .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                        if let Some(popup) = this.popups.last_mut() {
                            popup.at = event.position - grab;
                        }
                        if event.pressed_button != Some(MouseButton::Left) {
                            this.popup_drag = None;
                        }
                        cx.notify();
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.popup_drag = None;
                        this.sync_terminal(cx);
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        out
    }

    /// Whether a popup or a menu lies over the bottom panel. The terminal is a
    /// native layer and would draw over it.
    pub fn over_dock(&self) -> bool {
        let scale = crate::theme::scale();
        let dock = self.dock_bounds.get();
        let covers = |at: Point<Pixels>, w: f32, h: f32| dock.intersects(&Bounds { origin: at, size: size(px(w * scale), px(h * scale)) });
        let menu = self.row_menu.as_ref().map(|m| m.1).or(self.tab_menu.as_ref().map(|m| m.2));
        // A title bar list may be as tall as this.
        let list = self.view_menu.is_some() && f32::from(dock.top()) < 480. * scale;
        list || self.popups.iter().any(|p| covers(p.at, WIDTH, HEIGHT)) || menu.is_some_and(|at| covers(super::menu_place(at, 7, self.viewport), 200., 170.))
    }
}
