//! `book/src/gpui/loop.md`.

// ANCHOR: uses
use ginga_gpui::{Easing, Keyframes, Stop};
use gpui::{Styled, div, rgb};
use std::time::Duration;
// ANCHOR_END: uses

use ginga_gpui::KeyframesError;
use gpui::{Context, IntoElement, Render, Window};

struct Dot {
    breath: Keyframes<f32, 2>,
}

impl Dot {
    #[rustfmt::skip]
    fn new() -> Result<Self, KeyframesError> {
// ANCHOR: built
let ms = Duration::from_millis;

// Built once:
let breath = Keyframes::new([
    Stop::new(ms(0), 0.4, Easing::Linear),
    Stop::new(ms(600), 1.0, Easing::InOutSine),
])?
.forever()
.mirrored()
.at_most_every(ms(30)); // about 30 frames a second at 60 Hz
// ANCHOR_END: built
        Ok(Self { breath })
    }
}

impl Render for Dot {
    #[rustfmt::skip]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: render
// While rendering:
let opacity = self.breath.frame(window, cx);
div().size_2().rounded_full().bg(rgb(0x3b6ef5)).opacity(opacity)
// ANCHOR_END: render
    }
}
