//! `book/src/gpui/view.md`, and the window of `book/src/getting-started.md`.

// ANCHOR: panel
use ginga_gpui::Spring;
use gpui::{Context, IntoElement, Pixels, Render, Styled, Window, div, px};

struct Panel {
    open: bool,
    width: ginga_gpui::Motion<Pixels>,
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = if self.open { px(320.) } else { px(0.) };
        let width = self.width.toward(target, Spring::SNAPPY, window, cx);
        div().w(width)
    }
}
// ANCHOR_END: panel

/// GPUI's platform is a dev-dependency on Linux only. The file is kept from
/// `rustfmt`, which would break the struct over lines the book shows as one.
#[cfg(target_os = "linux")]
#[rustfmt::skip]
mod getting_started;
