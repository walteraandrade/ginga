//! `book/src/gpui/drag.md`.

use ginga_gpui::DragState;
use gpui::{Context, IntoElement, Render, Window};

struct Slider {
    knob: DragState,
}

impl Render for Slider {
    #[rustfmt::skip]
    #[expect(clippy::cast_precision_loss, reason = "a stop's number, from 0 to 4")]
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: knob
use ginga_gpui::{Drag, DragExt};
use gpui::{Axis, Styled, div, point, px};

// The view owns `knob: DragState`. A slider's knob with five stops:
let stops = (0..5).map(|stop| point(px(93. * stop as f32), px(0.)));
div().size(px(28.)).draggable(&self.knob, Drag::new().along(Axis::Horizontal).snap_to(stops))
// ANCHOR_END: knob
    }
}
