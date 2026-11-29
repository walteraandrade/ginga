//! `book/src/gpui/look-moment.md`.

use gpui::{Context, FocusHandle, IntoElement, Render, Window};

struct Save {
    focus: FocusHandle,
    saved: bool,
}

impl Save {
    fn save(&mut self, cx: &mut Context<Self>) {
        self.saved = true;
        cx.notify();
    }
}

impl Render for Save {
    #[rustfmt::skip]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (fill, ring) = (ginga_gpui::Color::hex(0x3b6ef5), ginga_gpui::Color::hex(0x9db4ff));
// ANCHOR: button
use ginga_gpui::{Color, Look, LookExt, Spring};
use gpui::{InteractiveElement, StatefulInteractiveElement, div};

// `fill` and `ring` are `Color`s, `self.focus` a `FocusHandle`.
div()
    .id("save")
    .track_focus(&self.focus)
    .on_click(cx.listener(|this, _, _, cx| this.save(cx)))
    // A value moves in a moment only when the element's own look names it too:
    // without the transparent border, the ring would snap on and off.
    .look("save", Look::new().size(120., 40.).background(fill).border_color(Color::TRANSPARENT), Spring::SNAPPY)
    .hover(Look::new().size(128., 44.))
    .pressed(Look::new().offset(0., 2.))
    .focused(&self.focus, Look::new().border_color(ring))
// ANCHOR_END: button
    }
}
