# Getting started

Early work: until 1.0, a new minor version can change the API. Two crates, on crates.io:

| Crate | What it is | Depends on |
| --- | --- | --- |
| [`ginga`](https://github.com/walteraandrade/ginga/tree/main/crates/ginga) | The engine: springs, tweens, keyframes, coasting, colors, looks, presences and slots, derived values, sequences, trails and the trace. | nothing |
| [`ginga-gpui`](https://github.com/walteraandrade/ginga/tree/main/crates/ginga-gpui) | GPUI views: the frame's clock and frame requests, reduced motion, a look declared on an element, variants, ways in and out, shared elements, dragging, loops and islands. | `gpui-pre =0.3.12`, the GPUI that `gpui-kit` 0.9.1 builds on |

```toml
[dependencies]
ginga = "0.1"
```

A GPUI app adds the adapter, the GPUI it pins and GPUI's platform, which opens the window:

```toml
[dependencies]
ginga-gpui = "0.1"
# The code says `gpui::`; the crate on crates.io is `gpui-pre`, at this exact version.
gpui = { package = "gpui-pre", version = "=0.3.12" }
# `gpui_platform::application()` starts the app on this computer's platform.
# The features turn on its parts: X11 and Wayland on Linux, font-kit on macOS.
gpui_platform = { package = "gpui-pre-platform", version = "=0.3.12", features = ["x11", "wayland", "font-kit"] }
```

The adapter needs Rust 1.95 or newer, the oldest that builds its GPUI; the engine alone builds on 1.87 ([Contributing](contributing.md)). On Linux, GPUI's platform builds against the system's X11, Wayland and font libraries: on Debian and Ubuntu, `sudo apt-get install libxkbcommon-x11-dev libwayland-dev libfontconfig-dev libfreetype-dev`.

A window with the `Panel` of [In a GPUI view](gpui/view.md) in it:

```rust,ignore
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
```

To follow `main` instead, depend on them from GitHub, both from the same revision:

```toml
[dependencies]
ginga = { git = "https://github.com/walteraandrade/ginga" }
ginga-gpui = { git = "https://github.com/walteraandrade/ginga" }
```

`ginga-gpui` pins one GPUI, `gpui-pre =0.3.12`: an app must use the same one, or the types do not match, and the compiler says so as "expected `Pixels`, found `Pixels`". The crate named `gpui` on crates.io is an older GPUI, 0.2 at most, so `gpui = "0.3"` does not resolve; and without the `=`, Cargo takes a later `gpui-pre`. The adapter also re-exports the engine as `ginga_gpui::ginga`.

GPUI 0.3.12 starts its reduced-motion flag off and never reads the desktop's setting: the app turns it on with `cx.set_reduce_motion(true)`, from its own setting. The adapter follows the flag ([In a GPUI view](gpui/view.md)).
