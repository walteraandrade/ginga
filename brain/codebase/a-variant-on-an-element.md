# A variant on an element

`.leads(&variant)` and `.follows(&variant, n)` put an `Rc<dyn Schedule>` and a role on a `Looked`. The schedule hides the variant's name type, so `Looked` stays generic over its element only.

## When the look changes

- `Looked::frame` reads the transitions only when the wanted look differs from the motion's target. A variant's delay is applied then: `transitions.or(app).delay(schedule.delay(role, variant_now))`. The delay goes on last, because `Transitions::delay` resolves every value's transition, ginga's defaults included, and anything laid under it afterwards does nothing.
- Only a change of look that comes with a new name is scheduled. The handle counts changes of name (`Schedule::changes`), and each element keeps the count it last drew with (`Moving::heard`). A hover or another change of the app's own goes at once and reports nothing; `tests/variant.rs` has a test that fails otherwise.
- A new element starts with `heard` one short of the count, so a row drawn only once a menu is open hears the change that drew it and takes its place in the schedule, as Motion's `staggerChildren` does for children mounted with it (#113). Only one with `.from(..)` has a change of look to schedule; without it the first frame finds the look unchanged. On a variant that never changed the count is 0 and stays 0 (`saturating_sub`). A row mounted after its place has passed has no delay. A `.leads` parent mounted late with `.from` is scheduled too: its delay is 0, but it tells the schedule a new end (`parent_ends` replaces), so `ParentFirst` rows drawn with it stagger after it again; `tests/variant.rs` checks both.
- `Transitions::delay` adds to each value's own delay, so a stagger on a value is kept.
- After it changes course, the element tells the schedule when it will be settled (`tell_the_end`). Each element and the handle have their own `Clock`, with its own epoch, so a time crosses clocks as "this long after now".
- The frame's time is read once, in layout: one `Instant` that the element's clock (`Clock::at`) and the variant's (`Schedule::time_at`) both count from. `Schedule::delay` and `ends` take that time and read no clock. A real window's clock moves between a parent's layout and its prepaint, so a parent that read it again in `finish` started early by however long the layout pass took; GPUI's test platform does not move it there, so `tests/variant.rs` moves it from a `canvas` inside the parent.

## A parent after its children

GPUI lays out a parent's children inside the parent's `request_layout`, but a cached view of children only in prepaint. A parent with `Order::ChildrenFirst` keeps its old course for this frame and keeps a `Held` change in the element. Its value this frame is the one it would have anyway, because a delayed motion holds still. In its own `prepaint`, after its children's, every child inside it has said when it ends, and `finish` sets the target at the frame's time with the right delay. It reaches the motion again with a second `with_element_state` call on its id in the same frame, which GPUI allows: it looks in the next frame's states first.

The `Held` lives in the element, not in its state, so state stays as small as before (#112). A frame can lay an element out and skip its prepaint: `.opened(.., 0.0)` measures closed content, and a `.shared` element's first frame only measures. So the parent hears the new name (`Moving::heard`) only in `finish`, and the next frame finds the name still new and holds the change again. Setting `heard` in layout made that next frame go at once, off the schedule, and tell no end. For the same reason the hold asks for no frame: a closed box holds again on every frame, and asking there asked forever. `finish` asks for one frame every time: its frame was laid out at the old look, so even a course settled at once, as an instant transition is, needs one more frame to be drawn. `tests/variant.rs` has tests inside `.opened`.

## Rendering again

Each element tells the handle which view drew it (`window.current_view()`). `Variant::set` notifies those views and forgets them, and they register again when they draw. This is how a cached view of children learns of the change. Without it no view renders, and the tests in `tests/variant.rs` fail.

Related: [[codebase/a-look-on-an-element]], [[decisions/2026-11-27-variants-are-a-handle-passed-by-hand]].
