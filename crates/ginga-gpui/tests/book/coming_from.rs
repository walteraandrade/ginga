//! `book/src/coming-from.md`.

use ginga_gpui::{Look, Map, Motion, Variant};
use gpui::{Context, IntoElement, Render, ScrollHandle, Window};

struct Rows {
    menu: Variant<bool>,
}

impl Rows {
    #[rustfmt::skip]
    fn backward(&self, n: u32, last: u32, open: bool, row: Look) -> impl IntoElement {
// ANCHOR: backward
use ginga_gpui::{LookExt, Spring};
use gpui::div;

// `n` is the child's place, and `last` the last child's `n`.
div().look(("row", n), row, Spring::SNAPPY).follows(&self.menu, if open { n } else { last - n })
// ANCHOR_END: backward
    }

    #[rustfmt::skip]
    fn out_from_the_middle(&self, n: u32, mid: u32, row: Look) -> impl IntoElement {
// ANCHOR: middle
use ginga_gpui::{LookExt, Spring};
use gpui::div;

div().look(("row", n), row, Spring::SNAPPY).follows(&self.menu, n.abs_diff(mid))
// ANCHOR_END: middle
    }
}

struct Page {
    scroll: ScrollHandle,
    header: Map<f32>,
    glide: Option<Motion<f32>>,
}

impl Render for Page {
    #[rustfmt::skip]
    #[expect(clippy::float_cmp, reason = "a settled motion is exactly on its target")]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = 0.;
// ANCHOR: scroll
use ginga_gpui::Spring;
use gpui::{InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div, point, px};

let (offset, max) = (self.scroll.offset(), self.scroll.max_offset());
let progress = (-offset.y / max.y.max(px(1.))).clamp(0., 1.);
// `self.header` is a `Map::new(0., 1., 64., 40.)?.clamped()`, built once in `new`.
let header = self.header.at(progress);

// A scroll that glides to `target`: `self.glide` is an `Option<Motion<f32>>`.
// It starts from where the scroll is, not where an old glide left it:
//     self.glide = Some(Motion::at(-self.scroll.offset().y.as_f32()));
if let Some(glide) = &mut self.glide {
    let y = glide.toward(target, Spring::SMOOTH, window, cx);
    self.scroll.set_offset(point(px(0.), px(-y)));
    if y == target {
        self.glide = None; // settled, so exactly there: the scroll is the user's again
    }
}
// and on the scroll area, the user's own scroll gives it up:
div()
    .id("scroll-area")
    .overflow_y_scroll()
    .track_scroll(&self.scroll)
    .on_scroll(cx.listener(|this, _, _, _| this.glide = None))
    .child(div().h(px(header)))
// ANCHOR_END: scroll
    }
}

struct Chevron {
    turned: Motion<f32>,
    open: bool,
}

impl Render for Chevron {
    #[rustfmt::skip]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.open;
// ANCHOR: turn
use std::f32::consts::TAU;
use ginga_gpui::Spring;
use gpui::{Styled, Transformation, px, radians, rgb, svg};

let turned = self.turned.toward(if open { 0.25 } else { 0. }, Spring::SNAPPY, window, cx);
svg()
    .path("icons/chevron.svg") // from the app's `AssetSource`
    .size(px(24.))
    .text_color(rgb(0xe0e2e6)) // an svg draws only in its own text color
    .with_transformation(Transformation::rotate(radians(turned * TAU)))
// ANCHOR_END: turn
    }
}
