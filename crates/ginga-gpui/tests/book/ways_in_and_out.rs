//! `book/src/gpui/ways-in-and-out.md`.

use gpui::{Context, IntoElement, Render, Window};

struct Saved {
    saved: bool,
}

impl Render for Saved {
    #[rustfmt::skip]
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: toast
use std::time::Duration;
use ginga_gpui::{Easing, InOut, Look, Spring, Tween, present};
use gpui::{ParentElement, Styled, div, rgb};

let ms = Duration::from_millis;
let ways = InOut::new(Spring::SNAPPY, Tween::new(ms(200), Easing::In));
present("toast", self.saved.then_some("Saved"), ways, |text| {
    div().px_4().py_2().rounded_lg().bg(rgb(0x2f8a4e)).child(*text)
})
.arrive_from(Look::new().offset(0., 24.).opacity(0.))
.leave_to(Look::new().opacity(0.))
// ANCHOR_END: toast
    }
}
