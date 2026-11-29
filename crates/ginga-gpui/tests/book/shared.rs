//! `book/src/gpui/shared.md`.

use gpui::{IntoElement, Rgba};

#[rustfmt::skip]
fn tab(tab: &'static str, selected: &'static str, accent: Rgba) -> impl IntoElement {
// ANCHOR: tab
use ginga_gpui::{SharedExt, Spring};
use gpui::{InteractiveElement, ParentElement, Styled, div, px};

// In each tab: only the selected one draws the mark.
div().id(tab).children((tab == selected).then(|| {
    div().h(px(2.)).w_full().bg(accent).shared("tab-mark", Spring::SNAPPY)
}))
// ANCHOR_END: tab
}
