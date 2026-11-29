//! `book/src/gpui/opened.md`.

use gpui::{Context, IntoElement, Render, SharedString, Window};

struct Question {
    answer: ginga_gpui::Presence<&'static str>,
}

impl Render for Question {
    #[rustfmt::skip]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let question = "Does it open to its own height?";
// ANCHOR: answer
use ginga_gpui::OpenExt;
use gpui::{ParentElement, Styled, div};

// `self.answer` is a `ginga_gpui::Presence<&'static str>`.
let answer = self.answer.frame(window, cx).map(|drawn| {
    div().p_2().child(*drawn.content()).opened("answer", drawn.progress())
});
div().child(question).children(answer)
// ANCHOR_END: answer
    }
}

struct Toast {
    message: SharedString,
}

impl Render for Toast {
    #[rustfmt::skip]
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: toast
use ginga_gpui::{OpenExt, Spring};
use gpui::{ParentElement, Styled, div};

div().p_2().child(self.message.clone()).opened("toast", 1.).height_glides(Spring::SNAPPY)
// ANCHOR_END: toast
    }
}
