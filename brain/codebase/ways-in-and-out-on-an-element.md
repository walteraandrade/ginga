# Ways in and out on an element

How `ginga_gpui::present` draws a thing until its way out is over, and the traps it avoids (#28).

## Where it is kept

- Under the element's id, with `window.with_element_state`: a `Slot` of numbered content, its clock, and the next number. The view calls `present` every frame, with `None` once the thing should go. The element itself is always drawn, so GPUI keeps its state.
- Each content is numbered when it is first shown, and drawn in a `div` whose id is its number. So when it swaps from arriving to leaving, what it holds under its own ids (a look motion, a focus) stays with it. Two contents are the same when the content is, whatever their numbers: `Numbered`'s `PartialEq` compares the content only.
- `Slot::show` with the same content does not replace it, so the number is kept. That is why `Presence` has `come_back`, which shows again without a new content. A new number is spent only when no content drawn equals the new one.
- Content that turns around on its way out (`came_back`) comes back from its *leaving* look, not its arriving one: the progress is continuous, and switching looks at the turn would jump. A test covers it.

## How it is drawn

- The look is `arrive_from.mix(Look::new(), progress)` while entering, and `leave_to.mix(..)` while exiting. Mixed into an empty look, only an offset and an opacity move (to none and to opaque). Other values in an arriving look are left out (see `Look::mix`).
- What a swap sends away is drawn `absolute` at the top left of a `relative` box, under the arriving one, and takes no room. The look's offset is painted from there (see [[codebase/a-look-on-an-element]]), so it adds to the top left instead of replacing it.
- Each content's box is drawn through `shown.cover(..)` (see Cover below), so while it leaves it takes no clicks and the focus leaves it on the frame the way out starts; `present` keeps no focus handle per content and no `Vec` per frame. The cover makes a focus handle and a deferred check (a boxed closure) each frame for each leaving content while it may hold the focus; `present` tells it when not (`Covered::focus_outside`), from its mark in the last frame's focus tree, so with the focus elsewhere nothing is made. The last frame is enough: content leaves only after a frame drew it under the mark, and a focus moved into it since is found there. A `Presence`'s cover has no such mark per content and makes them whenever anything in the window is focused: the adapter has no no-alloc rule, and GPUI's element tree allocates every frame anyway.
- `way(look, transition, reduced)` is the one place that says what a way is this frame. Without `arrive_from` the way in is `Instant`, and without `leave_to` the way out is. Under reduced motion a way that fades (an opacity other than 1) keeps its transition and loses its offset, so it fades where it is laid out; a way that only moves has no motion, after its own delay. See [[decisions/2026-11-28-reduced-motion-keeps-fades]].

## Swap and Wait

`Swap::Wait` delays the new content's way in by what is left of the ways out (`Presence::gone_at`, from `settles_at`), and `Slot` hides it until then (`waits_until`): an arriving look without an opacity would otherwise show it over the old one. Content shown during the wait takes the waiting one's place, unseen, so nothing leaves twice. Up to two contents leave at once; a fourth swap within one way out lets the oldest go. `Present` sets the swap each frame (`set_swap`), so a change applies to the next swap.

## Cover

`cover` (`Covered`) is how both a `Presence`'s content and each `present` content are covered while they leave, without element state: it makes a focus handle each frame while the content leaves, and checks it in `window.defer`, which runs after `Window::draw` swaps in the frame it just built, so the check reads this frame's focus tree with no frame of lag. It decorates the element instead of wrapping it, so the layout is the same in every phase (a wrapper gave an `absolute` element a cover of zero height).

## A way out that takes no time

`Transition::Instant`, or an undelayed way out under reduced motion, is over before any frame draws the content leaving, so neither cover nor `present` ever tracks a handle on it as `Exiting` (#75). GPUI keeps `window.focus` on a handle that is no longer drawn: it fires its focus-lost listeners, but `is_focused` stays true and the focus comes back if the content does. The fix marks what is drawn with a focus handle set by `window.set_focus_handle` in the element's own `prepaint`, which adds a focusable node to the dispatch tree without `track_focus`'s mouse-down listener, so a click on plain content does not focus the mark.

- While a view renders, `window.rendered_frame` is still the last frame, so `mark.contains_focused` there says whether the focus was inside what was drawn then.
- `ginga_gpui::Presence` owns its marks and hands them to `cover` through `Drawn`, since a cover keeps no state and is not drawn on the frame its content is gone. Each cover takes a mark of its own: GPUI keeps one dispatch node for each focus id (`focusable_node_ids.insert`), so one mark set on two covers would only look under the last. The marks are kept from frame to frame (`Marks`), so no frame at rest makes a handle. A clone of a presence gets marks of its own, or two presences would read each other's focus. `frame` takes `&mut Window` and `&mut App` to defer the blur. A `Shown` from anything else (a list, `sample`) has no mark. `Drawn` has no `Deref` to `Shown` and gives none out, so a cover from it cannot lose its mark without a build error (Waltinho's choice on #101).
- `present` sets its mark on its own element, around every content. When something is gone this frame and the mark held the focus last frame, it defers a check: if the focus has not moved and the mark no longer holds it, it was in what went, and the window is blurred.
- Both go through `take_the_focus_once_drawn`: the deferred blur runs only if the focus is still the one that was lost, so a focus-lost listener that moved it keeps it moved (tested), and only if the mark no longer holds it once the frame is drawn.
- `present` sets its mark only on frames that draw content. An empty element's mark would stay in the dispatch tree, and GPUI's `focus_lost_restore_target` would hand it to a listener as the closest focusable ancestor of the focus that was lost (tested).
- A `Presence` hidden and shown again before the next frame has content on that frame, so `hide` notes it: the check runs then too, and keeps the focus when what is drawn again holds it.

Related: [[codebase/a-look-on-an-element]], [[glossary]] (slot, swap, mix, arriving look).

**Gone.** The engine says what is gone: `Slot` keeps each content it lets go after it was seen (`gone`, the last three, as many as one `show` or `frame` can let go), and `take_gone` hands them back once each. `Present` takes them after `show` and again after `frame`, so none is dropped, and passes each to `on_gone` with the content: the issue asked for it, and a swap through several contents leaves the view no other way to tell which went. Unseen content is never gone: a wait replaced or hidden drops it, and a turn-around while one waits drops the waiting one instead of sending it out. A first version diffed the numbers drawn on two frames in the adapter; the roundtable moved it to the engine, where it is tested with exact times. The callback is deferred with `window.defer` after the element's own `request_layout`: before, a `cx.notify()` made while the frame is drawn would be lost, and a nested `present`'s deferred blur would undo a focus `on_gone` moved (#82).
