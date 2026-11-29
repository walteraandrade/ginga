//! `book/src/getting-started.md`: a window with the `Panel` of `view.md` in it.

use super::Panel;

// ANCHOR: window
use ginga_gpui::Motion;
use gpui::{App, AppContext, WindowOptions, px};

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| Panel { open: true, width: Motion::at(px(0.)) })
        })
        .expect("a window opens");
    });
}
// ANCHOR_END: window
