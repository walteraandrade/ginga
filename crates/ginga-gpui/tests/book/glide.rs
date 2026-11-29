//! `book/src/gpui/glide.md`.

use gpui::{Context, IntoElement, Render, SharedString, Window};

struct Card {
    id: u64,
    title: SharedString,
}

struct Cards {
    cards: Vec<Card>,
}

impl Render for Cards {
    #[rustfmt::skip]
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: cards
use ginga_gpui::{GlideExt, Spring};
use gpui::{ParentElement, Styled, div, px};

div().flex().flex_wrap().children(self.cards.iter().map(|card| {
    div().w(px(120.)).h(px(72.)).child(card.title.clone()).glides(("card", card.id), Spring::SNAPPY)
}))
// ANCHOR_END: cards
    }
}
