//! `book/src/gpui/island.md`.

use gpui::{Context, Entity, IntoElement, Render, Window};

/// The heavy view beside the island.
struct Document;

impl Render for Document {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
    }
}

struct Page {
    document: Entity<Document>,
}

impl Render for Page {
    #[rustfmt::skip]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: island
use ginga_gpui::{Island, Motion, Spring};
use gpui::{AppContext, IntoElement, ParentElement, Pixels, StyleRefinement, Styled, div, px};

struct Dot {
    x: Motion<Pixels>,
    target: Pixels,
}

let dot = cx.new(|_| {
    Island::new(Dot { x: Motion::at(px(0.)), target: px(0.) }, |dot, window, cx| {
        let x = dot.x.toward(dot.target, Spring::SNAPPY, window, cx);
        div().absolute().left(x).size_2().into_any_element()
    })
});

// In the parent: the heavy view is cached, the island sits beside it.
div()
    .relative()
    .child(self.document.clone().cached(StyleRefinement::default().size_full()))
    .child(dot.clone())
// ANCHOR_END: island
    }
}
