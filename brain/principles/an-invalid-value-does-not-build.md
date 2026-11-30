# An invalid value does not build

**The rule.** A value the engine cannot run, such as a spring's bounce of `1.0` or more, is refused where it is built. Where a constructor can fail it returns a `Result`, and the error's message says what to use instead.

**Why.** A bad value that builds fails later, during a frame, far from the line that wrote it, or not at all: a spring with a bounce of `1.0` would never settle and the view would ask for frames forever. Refusing it at the constructor puts the failure where the mistake is, and a message that names the valid range turns it into a one-line fix. Presets (`Spring::SNAPPY` and the others) cover the common cases without a `Result`.

**How to apply it in a review.**

- A new parameter with a range that matters is checked in its constructor or builder, which returns a `Result` with an error type that has a doc comment and a `Display` message.
- The message says what is wrong and what to use, for example the range and its ends.
- A value that is checked only with `debug_assert!`, clamped silently, or left to panic in a frame is a finding.
- A test builds the invalid value and asserts the error.
- A value that is a type's own constant, such as `Animatable::PRECISION`, has no constructor to return an error: it is checked by a `const { assert!(..) }` in `Motion::at`, which every motion goes through, and a `compile_fail,E0080` doctest proves it. The check runs when the motion is built for that type, so `cargo build` and `cargo test` report it and `cargo check` does not (#108).
- A value that is not finite, given as where a motion should go (a target, a snap point, a limit), is ignored as a look ignores one: it would keep a motion from settling (#108). A limit that is `NaN` is no limit on its side; an infinite one stays a limit, so limits still go in either order. `jump_to` ignores one the same way. `Motion::at` has no earlier value to keep and returns no `Result`, so it puts each channel that is not finite at `0.0`, as a speed that is not finite is (#124).

Related: [[principles/a-small-api]].
