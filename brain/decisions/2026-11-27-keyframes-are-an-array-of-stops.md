# Keyframes are an array of stops

**Chosen.** `Keyframes<T, const N: usize>` keeps its stops in an array of `N`, each with its value's channels, checked once in `Keyframes::new`. A round, a repeat count, mirroring, a pause and a start time are plain fields beside it. Issue #30.

**Options.**

- An array of `N` stops, the length in the type.
- A `Vec<Stop<T>>`.
- A borrowed slice, `&'a [Stop<T>]`.
- A chain of motions, one per stop, played one after another.

**Why.**

- An array keeps keyframes `Copy` and makes building and reading them allocate nothing ([[principles/no-allocation-while-running]]). A `Vec` would allocate when they are built, and a view may still build them in a render.
- A slice would put a lifetime on every view that holds keyframes, for no gain over an array, which the compiler sizes from the literal.
- A chain of motions would step from stop to stop, so a skipped frame would have to replay every stop it jumped over. With stops in one array, the value at a time is a search for the stop after it and one easing ([[principles/closed-form-math]]).
- The cost is a const generic in the type: `Keyframes<f32, 3>`. Inference fills it in from the array.

**What follows from it.**

- A value is found by a linear search over the stops. Keyframes have a handful of stops; a binary search would only pay past dozens.
- Each stop is kept with its value's channels, worked out in `Keyframes::new`, so a frame converts only the value it gives back (#107). The cost moved to `new`, which converts all `N` stops where a sample converted two: keyframes are meant to be built once and sampled on every frame, as the view in `book/src/gpui/loop.md` owns them; built in a render, color keyframes of more than two stops sampled once cost more than before. The channels sit beside each stop, not in an array of their own: a separate array made the one-channel case 21 instructions per frame slower under cachegrind, while packed with the stop both it and a color got faster (349 to 317, and 1,187 to 619, with the `u64` split and the period worked out once).
- Stops at one time are allowed and are a jump. A first stop not at zero or stops out of order do not build (`KeyframesError`), and the message says what to do instead.
- A loop forever is never settled, and `settles_at` is `None` ([[principles/settled-is-exact]]). `ginga_gpui::Keyframes::at_most_every` is how a slow loop costs less than the display's rate.
