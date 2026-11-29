# A frame reads each motion once

A frame takes one sample of each motion it draws (see *sample* in [[glossary]]). Issue #105 made the presences keep to that, but for a list row on its way out (see below). What a later change to `presence.rs`, `slot.rs`, `presence_list.rs` or the adapter's `Presence` needs to know:

**A presence reads its amount once, and draws with that read.** `Presence::read_and_let_go` reads the amount, lets go of content whose way out is over, and gives both; `Presence::shown` builds the `Shown` from that amount. `Presence::frame` and `Slot::frame` call one, then the other, and never `sample`, which would read the motion again. `Presence::let_go`, which `Slot::show` uses through `Slot::let_go`, reads only content on its way out: the guard lives in `Presence`, so no caller has to remember it. `Slot::frame` skips wanted content that waits: it has nothing to let go and is not drawn. Content hidden by a call later than the frame's time can be waiting and not wanted: it is let go as anything else, and still not drawn.

**The adapter draws the engine's frame.** `ginga_gpui::Presence::frame` keeps the `Shown` that the engine's `frame` returns; it used to drop it and sample again, three reads in all for content on its way out.

**A sweep reads a position only when something was let go.** In `PresenceList::sweep`, a row's position is read only to take the move of the rows let go before it (`moved != 0.0`). With nothing let go, a sweep reads no position, and a frame reads a wanted row's amount and position once, in the walk that draws it. A row on its way out is still read twice for its amount, once by the sweep to know if its way out is over and once by the walk that draws it: #105 did not change that. The adapter's list walks the rows twice, once to ask for a frame and once to draw: its iterator is lazy, and keeping the rows of the first walk would cost more than the second walk does.

**Counting reads in a test.** Under `cfg(test)`, `Motion::sample` counts its calls on the thread: `crate::motion::samples()` gives the count and resets it. The adapter's test counts with an `Easing::Custom` that counts its calls, which works only while a tween moves.

**What the bench says.** Instructions per frame, rustc 1.97.0, x86-64, `bench-ir`, against main before #105. The presence and slot cases came with #105, each with a way out longer than a round so no frame lets it go; their "before" is main built with the new bench file.

| case | before | after |
|---|---|---|
| list of 100 placed rows, frame, moving | 30,786 | 18,486 |
| list of 100 placed rows, frame, settled | 9,486 | 7,619 |
| presence leaving, frame | 295 | 150 |
| slot swapping, frame | 254 | 231 |

The slot gains less than the presence; why was not measured.
