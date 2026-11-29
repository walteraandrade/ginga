//! The book's GPUI examples. Each page includes its snippets from these files,
//! the lines between `// ANCHOR: name` and `// ANCHOR_END: name`, with mdBook's
//! `{{#include file:name}}`: so `cargo test -p ginga-gpui` compiles every one,
//! and the book's own crate, which runs the engine's examples, needs no GPUI.
//! They are built, not run: most need a window and a frame.
//!
//! A snippet in a function is written from the line's start, as the book shows
//! it, so the function is kept from `rustfmt`.
#![expect(
    dead_code,
    reason = "the examples are compiled for the book, and no test calls them"
)]
#![expect(
    clippy::unreadable_literal,
    clippy::items_after_statements,
    reason = "the examples read as the book shows them: colors as CSS writes them, and imports where they are used"
)]

mod coming_from;
mod drag;
mod glide;
mod island;
mod look;
mod look_moment;
mod r#loop;
mod opened;
mod presence;
mod shared;
mod variants;
mod view;
mod ways_in_and_out;
