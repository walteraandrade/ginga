//! Each element of the adapter warns when it is dropped, because it is drawn
//! only when a view returns it or puts it in a parent.
//!
//! The guard is the `#[expect(unused_must_use)]` on each statement: if a type
//! loses its `#[must_use]`, the expectation is unfulfilled and
//! `cargo clippy --all-targets -- -D warnings` fails. Plain `cargo test` only
//! warns.

use std::time::Duration;

use ginga_gpui::{
    CoverExt, Drag, DragExt, DragState, Easing, GlideExt, Look, LookExt, OpenExt, SharedExt, Tween,
    ginga,
};
use gpui::{InteractiveElement, div};

fn glide() -> Tween {
    Tween::new(Duration::from_millis(100), Easing::Linear)
}

#[test]
fn with_look_left_unused_must_warn() {
    #[expect(unused_must_use, reason = "a `WithLook` that is dropped must warn")]
    div().with_look(Look::new().width(100.));
}

#[test]
fn glides_left_unused_must_warn() {
    #[expect(unused_must_use, reason = "a `Glides` that is dropped must warn")]
    div().glides("box", glide());
}

#[test]
fn shared_left_unused_must_warn() {
    #[expect(unused_must_use, reason = "a `Shared` that is dropped must warn")]
    div().shared("mark", glide());
}

#[test]
fn draggable_left_unused_must_warn() {
    #[expect(unused_must_use, reason = "a `Dragged` that is dropped must warn")]
    div().draggable(&DragState::default(), Drag::new());
}

#[test]
fn opened_left_unused_must_warn() {
    #[expect(unused_must_use, reason = "a `Opened` that is dropped must warn")]
    div().opened("box", 1.);
}

#[test]
fn cover_left_unused_must_warn() {
    let mut presence = ginga::Presence::default();
    presence.show("panel", glide(), Duration::ZERO);
    let shown = presence.sample(Duration::ZERO).expect("shown once shown");
    assert_eq!(shown.content, &"panel", "a shown content to cover");
    #[expect(unused_must_use, reason = "a `Covered` that is dropped must warn")]
    shown.cover(div().id("panel"));
}
