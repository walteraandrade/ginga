# In a GPUI view

Keep the motion next to the state it animates:

```rust,ignore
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
```

`toward` reads the frame's clock, asks GPUI for another frame while the value moves, and moves at once under reduced motion (GPUI's `reduce_motion`). GPUI 0.3.12 starts that flag off and never reads the desktop's setting, so nothing is reduced until the app turns it on, from its own setting: `cx.set_reduce_motion(true)`. A test turns it on the same way. A delay is timing, not motion, so it is kept: under reduced motion a delayed value holds still until its delay is over, then is at its target at once (`Transition::without_motion`). A look keeps its fades then (`Transitions::for_reduced_motion`, below). A `ginga_gpui::Motion` moves `f32` and GPUI's `Pixels`, `Point<Pixels>`, `Size<Pixels>`, `Bounds<Pixels>`, `Rgba` and `Hsla`; another GPUI type gets an `Animate` impl, whose `Repr` is a stand-in the engine moves: `Pixels` goes through `InPixels<1>`, which stops a tenth of a pixel from its target. `motion.inspect(cx)` hands back the engine's motion and this frame's time, to write it down with `Trace::of`. `ginga_gpui::Presence` is a `Presence` read on the frame's clock: `show(content, enter, cx)`, `hide(exit, cx)` and `frame(window, cx)`. `drawn.cover(element)` (`CoverExt`) draws what `frame` gave covered while it leaves: it takes no clicks, and the keyboard focus is taken from inside it, as `present` does. `frame` hands back a `Drawn`, read through methods, `drawn.content()`, `drawn.phase()` and `drawn.progress()`, while the engine's `Shown` and a list's `ShownItem` are read through fields, `shown.progress` and `row.content`. A `Drawn` gives no `Shown` out, so its cover always takes the focus: covered from it, content whose way out takes no time, such as `hide(Transition::Instant, cx)` or an undelayed way out under reduced motion, takes the focus away on the first frame without it, though no frame draws it leaving. An event handler with no window reads `wanted()`, the content that should be on screen, and `sample(cx)`, what `frame` would hand back, as a `Shown`; `Presence::leaving(content, exit, cx)` makes a thing that is only seen leaving. `ginga_gpui::PresenceList` is a `PresenceList` on the same clock: `sync(items, in_out, cx)`, `place_all(place, transition, cx)` and `frame(window, cx)`, which asks for the next frame while any item arrives, leaves or travels, and applies reduced motion to each way and each travel to a new place; `sample(cx)` is what `frame` would hand back, for an event handler with no window.

The calls on an element come from traits; the crate has no prelude, so import the trait with the call:

| Call | Import |
| --- | --- |
| `.look(id, look, transitions)`, `.look_with(&state, ..)`, `.with_look(look)` | `ginga_gpui::LookExt` |
| `.hover(..)`, `.pressed(..)`, `.focused(..)`, `.from(..)`, `.leads(..)`, `.follows(..)` | nothing: methods of the `Looked` that `.look` returns |
| `.glides(id, transition)` | `ginga_gpui::GlideExt` |
| `.opened(id, progress)`, then `.height_glides(..)` | `ginga_gpui::OpenExt` |
| `.shared(key, transition)` | `ginga_gpui::SharedExt` |
| `.draggable(&state, drag)` | `ginga_gpui::DragExt` |
| `drawn.cover(element)` | `ginga_gpui::CoverExt` |
| `present(id, content, ways, draw)`, then `.arrive_from(..)`, `.leave_to(..)`, `.swap(..)`, `.on_gone(..)` | the function `ginga_gpui::present` |
| GPUI's own: `.w(..)`, `.bg(..)`, `.child(..)`, `.id(..)`, `.on_click(..)` | `gpui::Styled`, `gpui::ParentElement`, `gpui::InteractiveElement`, `gpui::StatefulInteractiveElement`, or all of them with `gpui::prelude::*` |

`.look`, `.glides`, `.opened` and `present` keep their motion in GPUI's element state under the id they are given. So an id must be unique under its nearest ancestor with an id: GPUI tells elements apart only by the ids around them, and a `div` without an id is not one of them, so two elements with the same id share one motion and move wrong, with no error, even in two different rows of a list. In a list, give each row an id, or put the key in every id inside it: `("row", row.id)`.

When the logic of a motion lives in a crate that knows nothing about GPUI, that crate keeps a `ginga::Motion` and takes the time as an argument; the view supplies it with `ginga_gpui::Clock`. Such a motion does not hear reduced motion by itself: give it `ginga_gpui::unless_reduced(transition, cx)`, the same transition, or under reduced motion the same without motion, its delay kept.
