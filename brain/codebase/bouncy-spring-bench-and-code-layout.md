# The bouncy spring benchmark and code layout

Issue #6 asked why a one-channel spring benchmarked slower than a four-channel one. Pull request #19 found two causes and explained the effect that is left; #6 was closed on that explanation on 2026-11-27.

**Fixed.**

- The bench's frames were 16.666 µs, not 16.666 ms, so it only measured the first millisecond of each motion.
- A frame that only draws computed every channel's velocity and dropped it. `sample` now asks for the distance alone (`Phase::left`) and skips the speed. A test asserts `Phase::left` equals `Phase::apply(..).0` exactly, so values are bit for bit what they were.
- The bench hides each motion behind `black_box(&mut motion)`, so the optimizer cannot fold one case differently from another.

**Explained, not fixed.** On x86 the bouncy (under-damped) one-channel spring still reports slower than four channels: 28 against 21 ns per frame. It is not the work. Valgrind counts 237 instructions per frame for one channel and 261 for four. The under-damped frame comes out at about 18 or about 28 ns depending on code layout, and small unrelated edits flip which case gets the slow layout. `#[inline(always)]` on `state`, `#[inline(never)]` on `phase`, multiplying by `sin / wd` instead of dividing, and aligning branches for the JCC erratum each moved the slow layout without removing it.

Sharing the distance formula between `Phase::left` and `Phase::apply` through a helper was tried in review and reverted: valgrind counted 252 instructions per four-channel frame against 165, though the bench's one-channel bouncy case got faster with it. The bench alone would have called it a win.

**So:** #6's measure is now instructions per frame. A few ns of difference between bench cases is not evidence by itself. Check instruction counts under valgrind before changing code for it.

**How to count.** `crates/ginga/examples/bench-ir "<case>" [moving|settled]` gives instructions per frame for one bench case under cachegrind (#102). The bench has a case for every path an app pays per frame: springs, tweens, a coast, colors, keyframes, a look, a list's frame and sync, a sequence and a map. Each count includes the call the case makes per frame (`toward`, `sample`, `frame` or `sync`) and the harness's own loop, which `bench-ir "harness alone (an empty frame)"` gives: about 14. The script builds the bench of the checkout it sits in, wherever it is run from; before it did, a run from another worktree counted that worktree's code. The bench fails when a round allocates and its case does not say it does, timed or under `--ir`, and `bench-ir` fails with cachegrind's output when it gets no count. Count with a `CARGO_TARGET_DIR` of your own: worktrees that share one build the same `bench` binary, and one can replace it between the script's build and its run under valgrind, which gives the other branch's count. A case's moving frames end on the frame its value settles, as the value itself says: the list's rows settle at their own precision, sooner than an `f32` motion over the same travel.

Counts on the bench after #129 to #132, rustc 1.97.0, x86-64: spring 4 channels 189, bouncy spring 4 channels 244, new target every frame 1,371, coast 124 moving and 27 settled, keyframes `f32` 315, keyframes color 616, color tween 489 moving and 56 settled, look 1,677 moving and 368 settled, list of 100 rows 30,786 moving (20 frames) and 9,486 settled, sync of 1,000 rows 447 thousand (7.9 million reversed), a sequence of 3 tweens set 1,234, map moving 483; #129's own before and after, against 08b9fec, are in [[codebase/what-a-motion-frame-costs]]. Compare a change against counts from the same toolchain and machine.

Some speed-ups no test can see, because they give the same values. `color, tween, settled` guards `Color::is_same_target`: without it the three `powf` of `to_channels` come back on every frame, and the count climbs. `look of 5 values, toward, settled` guards a settled look's shortcut in `LookMotion::sample`.
