# `#[must_use]` on results reported once, and on elements

Two kinds of value are a bug to drop, and both warn (#114):

- **A result reported once.** `SettledOnce::check` gives its `true` once and `Slot::take_gone` hands content back once; a dropped one is lost for good. Clippy's `must_use_candidate` skips `&mut self` methods, so the pedantic lints never asked for these. A new call that reports something once and records it as reported needs the attribute by hand, with a message that says it is once.
- **An element of the adapter.** `Looked`, `WithLook`, `Present`, `Glides`, `Opened`, `Shared`, `Dragged` and `Covered` carry `#[must_use]` on the type, so every call that returns one warns when it is dropped: `div().look(..)` as a statement, a builder such as `.from(..)` or `.on_gone(..)`, and `present(..)`. A new element type of the adapter gets it too.

**No bare `#[must_use]` on a method that returns one of those types.** Clippy's `double_must_use` fails the build: the type already says it. That is why the builder methods on them carry none, while the same builders on `Drag`, `Variant` or `Keyframes`, which are not must-use types, do.

**A test keeps each attribute.** A statement that drops the value carries `#[expect(unused_must_use, reason = "..")]`: `sequence.rs` and `slot.rs` for the results, `tests/look.rs` for `Looked`, and `tests/must_use.rs` for `WithLook`, `Glides`, `Shared`, `Dragged`, `Covered` and `Opened`. If the attribute is removed, the expectation is unfulfilled and `cargo clippy -- -D warnings` fails; plain `cargo test` only warns. `Present` and `Opened` are kept twice: without the attribute, their builders also trip clippy's `return_self_not_must_use`. Give each drop its own test function: several such statements in one function, after a `let` that borrows, were all reported unfulfilled even with every attribute in place.
