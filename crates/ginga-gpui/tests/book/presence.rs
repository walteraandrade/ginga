//! `book/src/engine/presence.md`: a list's rows in a GPUI view.

use gpui::{Context, IntoElement, Render, SharedString, Window};

struct Row {
    label: SharedString,
}

struct Rows {
    rows: ginga_gpui::PresenceList<u64, Row>,
}

impl Render for Rows {
    #[rustfmt::skip]
    #[expect(clippy::cast_precision_loss, reason = "a row's index, far below 2^24")]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: rows
use ginga_gpui::Spring;
use gpui::{ParentElement, Styled, div, px};

const ROW: f32 = 40.;

// `rows` is a `ginga_gpui::PresenceList`: it reads the frame's clock, asks
// for the next frame while a row moves, and applies reduced motion.
self.rows.place_all(|index, _| index as f32 * ROW, Spring::SNAPPY, cx);

let rows: Vec<_> = self
    .rows
    .frame(window, cx)
    .map(|row| {
        div()
            .h(px(ROW))
            .relative()
            .top(px(row.offset))
            .opacity(row.progress)
            .child(row.content.label.clone())
    })
    .collect();
div().flex().flex_col().children(rows)
// ANCHOR_END: rows
    }
}
