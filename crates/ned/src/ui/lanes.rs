//! The rows of the git graph and the timeline: lanes on the left, then cells.

use super::row;
use crate::theme::Palette;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ned_core::lanes::{END, MID, Row};

/// The width of one lane and the height of one row, in rems.
const LANE: f32 = 1.125;
const HIGH: f32 = 1.875;

/// The graph column holds its name even with one lane.
fn column(lanes: usize) -> Rems {
    rems((lanes as f32 * LANE).max(3.5))
}

pub(super) fn colour(lane: usize, p: Palette) -> Hsla {
    [p.accent, p.purple, p.green, p.yellow, p.teal, p.orange, p.pink][lane % 7]
}

/// The column names, above the rows.
pub(super) fn head(lanes: usize, columns: &[(&'static str, Option<f32>)], p: Palette) -> Div {
    let mut head = div()
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .px_2()
        .h(rems(HIGH))
        .border_b_1()
        .border_color(p.border)
        .text_sm()
        .text_color(p.muted)
        .child(div().flex_none().w(column(lanes)).child("Graph"));
    for &(name, width) in columns {
        head = head.child(match width {
            Some(w) => div().flex_none().w(rems(w / 13.)).child(name),
            None => div().flex_1().min_w_0().child(name),
        });
    }
    head
}

/// A row with its part of the graph drawn.
pub(super) fn row_of(id: impl Into<ElementId>, lanes: &Row, width: usize, p: Palette) -> Stateful<Div> {
    let lanes = lanes.clone();
    let graph = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let lane_width = bounds.size.width / width as f32;
            let x = |lane: usize| bounds.origin.x + lane_width * (lane as f32 + 0.5);
            let y = |part: u8| match part {
                MID => bounds.origin.y + bounds.size.height / 2.,
                END => bounds.origin.y + bounds.size.height,
                _ => bounds.origin.y,
            };
            for line in &lanes.lines {
                let (from, to) = (point(x(line.from.0), y(line.from.1)), point(x(line.to.0), y(line.to.1)));
                let mut path = PathBuilder::stroke(px(1.5));
                path.move_to(from);
                if from.x == to.x {
                    path.line_to(to);
                } else {
                    let half = (from.y + to.y) / 2.;
                    path.cubic_bezier_to(to, point(from.x, half), point(to.x, half));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, colour(line.colour, p));
                }
            }
            let size = px(8.);
            let dot = Bounds::new(point(x(lanes.lane) - size / 2., y(MID) - size / 2.), gpui_kit::size(size, size));
            window.paint_quad(fill(dot, colour(lanes.lane, p)).corner_radii(size / 2.));
        },
    )
    .flex_none()
    .w(rems(width as f32 * LANE))
    .h_full();
    row(id, p).h(rems(HIGH)).gap_3().child(div().flex_none().w(column(width)).h_full().child(graph))
}

/// A branch, tag or plot name in its lane's colour.
pub(super) fn tag(name: String, colour: Hsla, p: Palette) -> Div {
    div().flex_none().px_1p5().rounded_sm().border_1().border_color(colour.opacity(0.5)).bg(colour.opacity(0.12)).text_sm().text_color(p.text).child(name)
}

/// The wide cell: tags, then the text.
pub(super) fn main_cell(tags: impl Iterator<Item = Div>, text: String) -> Div {
    div().flex().flex_1().min_w_0().items_center().gap_1p5().overflow_hidden().children(tags).child(div().min_w_0().overflow_hidden().text_ellipsis().child(text))
}

pub(super) fn cell(width: f32, text: String, p: Palette) -> Div {
    div().flex_none().w(rems(width / 13.)).overflow_hidden().text_ellipsis().text_sm().text_color(p.muted).child(text)
}
