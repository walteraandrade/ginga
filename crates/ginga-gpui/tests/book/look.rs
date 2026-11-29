//! `book/src/gpui/look.md`.

use gpui::{Context, IntoElement, Render, Window};

struct Card {
    open: bool,
}

impl Render for Card {
    #[rustfmt::skip]
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: card
use ginga_gpui::{Look, LookExt, Spring};
use gpui::{Styled, div, rgb};

let look = if self.open {
    Look::new().size(320., 200.).opacity(1.)
} else {
    Look::new().size(160., 100.).opacity(0.6)
};
div().bg(rgb(0x2a2f3a)).look("card", look, Spring::SNAPPY)
// ANCHOR_END: card
    }
}
