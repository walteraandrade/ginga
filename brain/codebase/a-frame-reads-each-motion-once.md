# A frame reads each motion once

A frame takes one sample of each motion it draws (see *sample* in [[glossary]]). Issue #105 made the presences keep to that. What a later change to `presence.rs`, `slot.rs`, `presence_list.rs` or the adapter's `Presence` needs to know:

**Letting go asks when, not where.** Whether a way out is over needs only `settled`, and `Motion::has_settled(now)` (crate-private) answers it from the time the motion settles, without working out the value; `sample` asks it first and gives the same `settled`. `Presence::let_go`, `PresenceList::sweep` (for the amount and the position) and `place_all` use it. So `Presence::frame` and `Slot::frame` stay "let go, then sample": the one sample is the draw's. A `Slot::show` reads no amount at all, and content let go in a frame is not read in it.

**A sweep reads a position only when something was let go.** In `PresenceList::sweep`, a row's position is asked only to take the move of the rows let go before it (`moved != 0.0`). A frame then reads each row's amount and position once, leaving rows included, in the walk that draws it. The adapter's list walks the rows twice, once to ask for a frame and once to draw: its iterator is lazy, and keeping the rows of the first walk would cost more than the second walk does.

**The sweep's closure is `#[inline(always)]`.** Once the sweep used `has_settled`, LLVM stopped inlining the `retain_mut` closure: a call per row, about ten instructions a row more (`cg_annotate` showed `sweep::{closure#0}` as its own function). The attribute puts it back in the loop. Check for it with `CARGO_PROFILE_RELEASE_DEBUG=true` and `cg_annotate` after changing the sweep.

**The adapter draws the engine's frame.** `ginga_gpui::Presence::frame` keeps the `Shown` that the engine's `frame` returns; it used to drop it and sample again, three reads in all for content on its way out.

**Counting reads in a test.** Under `cfg(test)`, `Motion::sample` counts its calls on the thread: `crate::motion::samples()` gives the count and resets it. `has_settled` is not counted: it works out no value. The adapter's test counts with an `Easing::Custom` that counts its calls, which works only while a tween moves.

**What the bench says.** Instructions per frame, rustc 1.97.0, x86-64, `bench-ir`, main against the branch, each in a target directory of its own. The presence and slot cases came with #105, with ways out longer than a round so no frame lets go; the slot's first content is there at once (`InOut::INSTANT`), so the swap leaves from fully here. Their "main" is main built with the new bench file.

| case | main | #105 |
|---|---|---|
| list of 100 placed rows, frame, moving | 30,786 | 17,880 |
| list of 100 placed rows, frame, settled | 9,486 | 7,013 |
| presence leaving, frame | 295 | 174 |
| slot swapping, frame | 500 | 369 |

Reading the amount once and drawing from that read, instead of asking `has_settled` and then sampling, gave 150 for the presence and the same 369 for the slot, at the cost of a two-step protocol between `Slot` and `Presence`; it was dropped for the simpler code.
