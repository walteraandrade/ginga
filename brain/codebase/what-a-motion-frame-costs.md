# What a motion frame costs

Issue #103 cut the instructions a `Motion` pays per frame, measured with `crates/ginga/examples/bench-ir` (see [[codebase/bouncy-spring-bench-and-code-layout]]). What it found, for the next change to `motion.rs` or `spring.rs`:

**Fixed when the target is set, not each frame.** `Drive::Spring` keeps the spring's shape and one coefficient per channel (see *shape and coefficient* in [[glossary]]), worked out in `Motion::spring`. A frame then does only `exp` and `sin_cos`. The operations are the ones the frame used to do, in the same order, so values are the same to the bit; `every_kind_of_spring_gives_the_same_values_to_the_bit` pins a fingerprint of 80 frames of each kind of spring, taken before the change.

**A settled frame returns first.** `Motion::sample` asks `has_settled` before anything else and only then calls `moving`. While `state` held every path in one function, the spring's calls to `exp` and `sin_cos` made it save more registers on entry, and an at-rest frame paid for them too: 2 to 6 instructions, from one to three more saved registers. Most frames an app draws are settled, so this path matters most.

**Small things that moved the count, each measured:**

- Each `Read` arm of `springing` takes its own `shape.phase(..)`. One phase before the `match read` kept `read` alive across the calls and cost every path, at rest included, three more saved registers.
- `State` has no `settled` field: 8 bytes for one channel come back in a register.
- `#[inline]` on `toward` lets it go into the frame: -20 at rest. On `sample` it helped `list frame` but cost `list sync` 0.3 %, so it is not there.
- A drive keeps only what it uses: a tween its easing and when it ends (its delay is in `start`), a coast its rate, a rest the time it ended. A tween keeps its end, `settle`, as a spring and a coast do, not its length: `has_settled` and `settles_at` then read one field for all three, and a moving tween pays one match on its drive, not two (20 instructions fewer on a tween frame, moving or settled, than keeping the length). `Motion<f32>` went from 104 to 72 bytes, `LookMotion` from 1064 to 816. `#[repr(u32)]` on `Drive` did not help once the drives were slim, and was dropped.

**Tried and dropped.** Taking a coast's decay once per frame and skipping its speed when only the value is read: LLVM already hoists the `exp`, and the skip cost 5 instructions. `#[inline(never)]` on `springing`, on `Shape::phase` or on an over-damped helper each cost the spring cases 10 to 20.

**A quirk left as it is.** `Read::Value` of a coast still returns the coast's speed. So a delayed spring set during a coast moves, after its delay, with that speed, though `Spring::delay` says it starts from rest. While it waits, its speed now reads zero (`a_spring_waiting_out_its_delay_has_no_speed`). Making it start from rest would change values; it is for its own issue.

**Measuring traps.** `bench-ir` runs the binary in `CARGO_TARGET_DIR`: with a target directory shared by several worktrees, another one can rebuild the bench between the build and the run, and the count is of their code. Give it a target directory of its own. And `git stash` is shared by every worktree of a repository: do not stash to measure the base; build it from `git archive <base>` instead.
