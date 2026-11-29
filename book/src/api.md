# The API at a glance

Every item at the root of both crates, with its signature, and under it the calls it has. Arguments are in the order a call takes them. The other pages show how the items work together; each one's full doc comment is on docs.rs, for [`ginga`](https://docs.rs/ginga) and [`ginga-gpui`](https://docs.rs/ginga-gpui).

A transition argument is `impl Into<Transition>`: a `Spring`, a `Tween` or a `Transition`. A look's is `impl Into<Transitions>`: the same, or a `Transitions`. `now` is a `Duration` on whatever clock the caller keeps; in a GPUI view, the adapter reads it from the frame and the call takes `cx` instead.

## `ginga`

The engine: no dependencies, time an argument.

### A value that moves

See [A value that moves](engine/motion.md).

- `pub trait Animatable: Copy { type Channels: Copy + Debug + Default + PartialEq + AsRef<[f32]> + AsMut<[f32]>; const PRECISION: f32 = 0.001; fn to_channels(self) -> Self::Channels; fn from_channels(channels: Self::Channels) -> Self; }`: a value the engine can move, as a fixed number of `f32` channels, in practice `[f32; N]`. Implemented for `f32`, tuples of two to four `f32`, `[f32; N]` and `Color`.
- `pub struct Motion<T: Animatable>`: a value on its way to a target, with no clock of its own.
  - `pub fn at(value: T) -> Self`
  - `pub fn toward(&mut self, target: T, transition: impl Into<Transition>, now: Duration) -> Sample<T>`: a new target only when it differs from the last.
  - `pub fn set_target(&mut self, target: T, transition: impl Into<Transition>, now: Duration)`: a new target even when it is the same one.
  - `pub fn jump_to(&mut self, value: T)`
  - `pub fn sample(&self, now: Duration) -> Sample<T>`
  - `pub fn velocity(&self, now: Duration) -> T::Channels`
  - `pub fn target(&self) -> T`
  - `pub fn settles_at(&self) -> Option<Duration>`
  - `pub fn coast(&mut self, velocity: T, coast: Coast, now: Duration)`
  - `pub fn coast_within(&mut self, velocity: T, coast: Coast, min: T, max: T, now: Duration)`
  - `pub fn coast_to_nearest(&mut self, velocity: T, coast: Coast, points: &[T], now: Duration)`
- `pub struct Sample<T> { pub value: T, pub settled: bool }`: the value at one time, and whether it is on its target for good.
- `pub enum Transition { Instant, Spring(Spring), Tween(Tween) }`: how a motion gets to its target. `From<Spring>` and `From<Tween>`.
  - `pub const fn delay(self, delay: Duration) -> Self`
  - `pub const fn without_motion(self) -> Self`: the same delay, then at the target at once.
- `pub struct Spring`: a transition with no fixed length that keeps the speed through a change of course.
  - `pub const SNAPPY: Self`, `pub const SMOOTH: Self`, `pub const BOUNCY: Self`
  - `pub fn new(response: Duration) -> Self`
  - `pub fn bounce(self, bounce: f32) -> Result<Self, SpringError>`: strictly between `-1.0` and `1.0`.
  - `pub fn physical(stiffness: f32, damping: f32, mass: f32) -> Result<Self, SpringError>`
  - `pub const fn delay(self, delay: Duration) -> Self`
- `pub enum SpringError { BounceOutOfRange(f32), NotASpring { stiffness: f32, damping: f32, mass: f32 } }`
- `pub struct Tween`: a transition with a duration and an easing.
  - `pub const fn new(duration: Duration, easing: Easing) -> Self`
  - `pub const fn delay(self, delay: Duration) -> Self`
- `pub enum Easing { Linear, In, Out, InOut, OutQuart, OutExpo, InOutSine, Bezier(f32, f32, f32, f32), Custom(fn(f32) -> f32) }`: a tween's shape; `Bezier` takes CSS's four numbers.
  - `pub fn at(self, progress: f32) -> f32`
- `pub struct Color { pub red: f32, pub green: f32, pub blue: f32, pub alpha: f32 }`: sRGB and an alpha, each `0.0..=1.0`, moved in linear light, premultiplied.
  - `pub const TRANSPARENT: Self`
  - `pub const fn new(red: f32, green: f32, blue: f32, alpha: f32) -> Self`
  - `pub const fn hex(rgb: u32) -> Self`: `Color::hex(0x3b6ef5)`.
  - `pub const fn with_alpha(self, alpha: f32) -> Self`
- `pub struct Keyframes<T: Animatable, const N: usize>`: a motion through `N` stops, which can repeat.
  - `pub fn new(stops: [Stop<T>; N]) -> Result<Self, KeyframesError>`
  - `pub const fn times(self, rounds: u32) -> Self`, `pub const fn forever(self) -> Self`, `pub const fn mirrored(self) -> Self`
  - `pub const fn pause(self, pause: Duration) -> Self`
  - `pub const fn starting_at(self, start: Duration) -> Self`
  - `pub const fn behind(self, lag: Duration) -> Self`
  - `pub fn sample(&self, now: Duration) -> Sample<T>`
  - `pub fn settles_at(&self) -> Option<Duration>`: `None` forever.
  - `pub fn rest(&self) -> T`: the value to show under reduced motion.
- `pub struct Stop<T> { pub at: Duration, pub value: T, pub easing: Easing }`: one point of keyframes; the first is at zero.
  - `pub const fn new(at: Duration, value: T, easing: Easing) -> Self`
- `pub enum KeyframesError { NoStops, FirstNotAtZero(Duration), OutOfOrder { index: usize, at: Duration, before: Duration } }`
- `pub struct Coast`: a value let go with a speed that slows to a stop.
  - `pub const QUICK: Self`, `pub const SLOW: Self`
  - `pub fn new(time_constant: Duration) -> Result<Self, CoastError>`
  - `pub const fn spring(self, spring: Spring) -> Self`: the spring past a limit or to a snap point.
  - `pub fn rest<T: Animatable>(&self, from: T, velocity: T) -> T`: where it would come to rest.
- `pub enum CoastError { Zero }`
- `pub struct Trail<T>`: a value moved by hand, and the speed it is let go with. `Trail::default()`.
  - `pub fn note(&mut self, now: Duration, value: T)`
  - `pub fn clear(&mut self)`
  - `pub fn speed(&self, now: Duration) -> T`
- `pub struct Map<T: Animatable>`: one range of numbers mapped onto a range of values.
  - `pub fn new(from_start: f32, from_end: f32, to_start: T, to_end: T) -> Result<Self, MapError>`
  - `pub fn clamped(self) -> Self`
  - `pub fn at(&self, number: f32) -> T`
  - `pub fn of<'a>(&'a self, motion: &'a Motion<f32>) -> Mapped<'a, T>`
- `pub enum MapError { Empty, NotFinite }`
- `pub struct Mapped<'a, T: Animatable>`: a map read from a motion.
  - `pub fn sample(&self, now: Duration) -> Sample<T>`
- `pub struct Sequence`: motions started at set times.
  - `pub const fn starting_at(now: Duration) -> Self`
  - `pub const fn for_reduced_motion(self) -> Self`
  - `pub fn then<M: Retarget>(&mut self, motion: &mut M, target: M::Target, transition: impl Into<M::Transition>) -> Step`: after the step before.
  - `pub fn with<M: Retarget>(&mut self, motion: &mut M, target: M::Target, transition: impl Into<M::Transition>) -> Step`: with the step before.
  - `pub fn at<M: Retarget>(&mut self, starts: Duration, motion: &mut M, target: M::Target, transition: impl Into<M::Transition>) -> Step`
  - `pub const fn settles_at(&self) -> Duration`
- `pub struct Step { pub starts: Duration, pub ends: Duration }`: one motion's start and end in a sequence.
- `pub trait Retarget: Sealed { type Target; type Transition; }`: what a sequence can start, `Motion<T>` (with a `Transition`) and `LookMotion` (with `Transitions`); sealed.
- `pub struct SettledOnce`: `true` once, at the first check at or after an end. `SettledOnce::default()`.
  - `pub fn check(&mut self, settles_at: Option<Duration>, now: Duration) -> bool`

### Looks

See [A look on an element](gpui/look.md) and [A parent and its children](gpui/variants.md).

- `pub struct Look { pub offset: Option<(f32, f32)>, pub opacity: Option<f32>, pub width: Option<f32>, pub height: Option<f32>, pub radius: Option<f32>, pub background: Option<Color>, pub text_color: Option<Color>, pub border_color: Option<Color> }`: how a thing should look; a value it does not name is left alone.
  - `pub const fn new() -> Self`
  - `pub const fn offset(self, x: f32, y: f32) -> Self`, `pub const fn opacity(self, opacity: f32) -> Self`
  - `pub const fn width(self, width: f32) -> Self`, `pub const fn height(self, height: f32) -> Self`, `pub const fn size(self, width: f32, height: f32) -> Self`
  - `pub const fn radius(self, radius: f32) -> Self`
  - `pub const fn background(self, color: Color) -> Self`, `pub const fn text_color(self, color: Color) -> Self`, `pub const fn border_color(self, color: Color) -> Self`
  - `pub const fn or(self, under: Look) -> Self`: this look laid over `under`.
  - `pub fn mix(self, to: Look, part: f32) -> Look`
- `pub struct LookMotion`: a look on its way to another, one motion per value.
  - `pub fn at(look: Look) -> Self`
  - `pub fn toward(&mut self, look: Look, transitions: impl Into<Transitions>, now: Duration) -> Sample<Look>`
  - `pub fn set_target(&mut self, look: Look, transitions: impl Into<Transitions>, now: Duration)`
  - `pub fn jump_to(&mut self, look: Look)`
  - `pub fn sample(&self, now: Duration) -> Sample<Look>`
  - `pub fn target(&self) -> Look`
  - `pub fn settles_at(&self) -> Option<Duration>`
- `pub struct Transitions`: a transition for each value of a look, over defaults. `From<Transition>`, `From<Spring>`, `From<Tween>`.
  - `pub const fn new() -> Self`
  - `pub fn all(self, transition: impl Into<Transition>) -> Self`
  - `pub fn offset(self, transition: impl Into<Transition>) -> Self`, `pub fn opacity(self, transition: impl Into<Transition>) -> Self`
  - `pub fn width(self, transition: impl Into<Transition>) -> Self`, `pub fn height(self, transition: impl Into<Transition>) -> Self`, `pub fn radius(self, transition: impl Into<Transition>) -> Self`
  - `pub fn background(self, transition: impl Into<Transition>) -> Self`, `pub fn text_color(self, transition: impl Into<Transition>) -> Self`, `pub fn border_color(self, transition: impl Into<Transition>) -> Self`
  - `pub fn or(self, defaults: Transitions) -> Self`
  - `pub fn delay(self, delay: Duration) -> Self`
  - `pub fn without_motion(self) -> Self`
  - `pub fn for_reduced_motion(self) -> Self`: fades kept, the rest without motion.
- `pub struct Variant<N>`: a name a parent shows, which its children follow one after another.
  - `pub const fn new(name: N) -> Self`
  - `pub const fn stagger(self, step: Duration) -> Self`
  - `pub const fn order(self, order: Order) -> Self`
  - `pub fn name(&self) -> N`
  - `pub fn set(&mut self, name: N, now: Duration) -> bool`
  - `pub fn set_in_order(&mut self, name: N, order: Order, now: Duration) -> bool`
  - `pub fn parent_delay(&self, now: Duration) -> Duration`, `pub fn child_delay(&self, index: u32, now: Duration) -> Duration`
  - `pub fn parent_waits_for_children(&self) -> bool`
  - `pub fn parent_ends(&mut self, at: Duration)`, `pub fn child_ends(&mut self, at: Duration)`
- `pub enum Order { Together, ParentFirst, ChildrenFirst }`

### Things that come and go

See [Things that come and go](engine/presence.md).

- `pub struct Presence<T>`: a thing shown and hidden, kept while it leaves.
  - `pub fn absent() -> Self`, `pub fn present(content: T) -> Self`
  - `pub fn leaving(content: T, exit: impl Into<Transition>, now: Duration) -> Self`
  - `pub fn show(&mut self, content: T, enter: impl Into<Transition>, now: Duration)`
  - `pub fn hide(&mut self, exit: impl Into<Transition>, now: Duration)`
  - `pub fn frame(&mut self, now: Duration) -> Option<Shown<'_, T>>`: drops the content once it is gone.
  - `pub fn sample(&self, now: Duration) -> Option<Shown<'_, T>>`
  - `pub fn is_wanted(&self) -> bool`, `pub fn wanted(&self) -> Option<&T>`
- `pub struct Shown<'a, T> { pub content: &'a T, pub phase: Phase, pub progress: f32 }`: what to draw; `progress` is `0.0` out, `1.0` in.
  - `pub fn moving(&self) -> bool`
- `pub enum Phase { Entering, Present, Exiting }`
- `pub struct InOut { pub enter: Transition, pub exit: Transition }`: the way in and the way out.
  - `pub const INSTANT: Self`
  - `pub fn new(enter: impl Into<Transition>, exit: impl Into<Transition>) -> Self`
- `pub struct PresenceList<K, T>`: a list whose items arrive, leave and travel to a new place.
  - `pub fn new() -> Self`
  - `pub fn sync(&mut self, items: impl IntoIterator<Item = (K, T)>, in_out: InOut, now: Duration)`
  - `pub fn place_all(&mut self, place: impl FnMut(usize, &ShownItem<'_, K, T>) -> f32, transition: impl Into<Transition>, now: Duration)`
  - `pub fn frame(&mut self, now: Duration) -> impl Iterator<Item = ShownItem<'_, K, T>>`
  - `pub fn sample(&self, now: Duration) -> impl Iterator<Item = ShownItem<'_, K, T>>`
- `pub struct ShownItem<'a, K, T> { pub key: &'a K, pub content: &'a T, pub phase: Phase, pub progress: f32, pub offset: f32 }`
  - `pub fn moving(&self) -> bool`
- `pub struct Slot<T>`: one place whose content is swapped, the old leaving as the new arrives. `Slot::default()` swaps in sync.
  - `pub fn new(swap: Swap) -> Self`
  - `pub fn set_swap(&mut self, swap: Swap)`
  - `pub fn show(&mut self, content: T, ways: InOut, now: Duration)`
  - `pub fn hide(&mut self, exit: impl Into<Transition>, now: Duration)`
  - `pub fn frame(&mut self, now: Duration) -> [Option<Shown<'_, T>>; 3]`
  - `pub fn sample(&self, now: Duration) -> [Option<Shown<'_, T>>; 3]`
  - `pub fn take_gone(&mut self) -> Option<T>`
  - `pub fn is_wanted(&self) -> bool`
- `pub enum Swap { Sync, Wait }`: the new content arrives as the old leaves, or after.

### Motion as text

See [Motion as text](engine/trace.md).

- `pub struct Trace`: a motion written down, a row per step; prints as a table.
  - `pub fn of(motion: &impl Traceable, from: Duration, step: Duration) -> Self`: until it settles.
  - `pub fn rows(&self) -> &[Row]`
  - `pub fn extend(&mut self, later: Self)`
- `pub struct Row { pub at: Duration, pub values: Vec<f32>, pub settled: bool }`
- `pub trait Traceable: Sealed`: what a trace can write down: `Motion<T>`, `LookMotion`, `Keyframes<T, N>` and `Mapped<'_, T>`; sealed.

## `ginga_gpui`

The adapter for GPUI: the frame's clock, the frame request, reduced motion, and the calls on an element. Every call that moves asks for the next frame while it moves. Under reduced motion (GPUI's `reduce_motion`, which the app turns on), a fade is kept and a movement is not: a look (`.look`, `.look_with`, and its `.hover`, `.pressed` and `.focused`) keeps the transitions of its opacity and colors, and its offset, size and radius wait for their delay, then are at their target at once; a `present` way whose look names an opacity other than 1 fades where the content is laid out, and a way that only moves is at once after its delay; a `Motion`, a `Presence`, a `PresenceList`, `.glides` and `.height_glides` are at once after their delay (`unless_reduced`); `Keyframes` rest at their `rest()` value and ask for no frame; a thrown `.draggable` is at once where it comes to rest; a `.shared` element is in its new place at once, with no wait for a delay; a `Variant`'s and a `sequence`'s schedules are dropped, so each look waits only for its own delay and keeps its fades, and a `Motion` step is at once after its delay.

### In a view

See [In a GPUI view](gpui/view.md).

- `pub use ginga;`: the engine itself.
- `pub use ginga::{Coast, CoastError, Color, Easing, InOut, KeyframesError, Look, LookMotion, Map, MapError, Mapped, Order, Phase, Sample, Sequence, SettledOnce, Shown, ShownItem, Slot, Spring, SpringError, Step, Stop, Swap, Trace, Transition, Transitions, Tween};`: the engine's items above, so one import does; `Motion`, `Keyframes`, `Presence`, `PresenceList` and `Variant` are the adapter's own, below.
- `pub struct Motion<T: Animate>`: a value on its way to a target, owned by a view.
  - `pub fn at(value: T) -> Self`
  - `pub fn toward(&mut self, target: T, transition: impl Into<Transition>, window: &mut Window, cx: &mut App) -> T`
  - `pub fn jump_to(&mut self, value: T)`
  - `pub fn target(&self) -> T`
  - `pub fn inspect(&self, cx: &App) -> (&ginga::Motion<T::Repr>, Duration)`: the engine's motion and this frame's time, for `Trace::of`.
- `pub trait Animate: Copy { type Repr: Animatable; fn to_repr(self) -> Self::Repr; fn from_repr(repr: Self::Repr) -> Self; }`: a GPUI value that can move, through a stand-in. Implemented for `f32`, `Pixels`, `Point<Pixels>`, `Size<Pixels>`, `Bounds<Pixels>`, `Rgba` and `Hsla`.
- `pub struct InPixels<const N: usize>`: the stand-in for pixels; it stops a tenth of a pixel from the target.
- `pub struct Clock`: the frame's time, for an engine motion kept in a view. `Clock::default()`.
  - `pub fn now(&mut self, cx: &App) -> Duration`
- `pub fn unless_reduced(transition: impl Into<Transition>, cx: &App) -> Transition`: the transition, or under reduced motion the same without motion.
- `pub fn sequence(now: Duration, cx: &App) -> Sequence`: a sequence on the view's clock, with no schedule under reduced motion.
- `pub struct Presence<T>`: the engine's presence on the frame's clock.
  - `pub fn absent() -> Self`, `pub fn present(content: T) -> Self`
  - `pub fn leaving(content: T, exit: impl Into<Transition>, cx: &App) -> Self`
  - `pub fn show(&mut self, content: T, enter: impl Into<Transition>, cx: &App)`
  - `pub fn hide(&mut self, exit: impl Into<Transition>, cx: &App)`
  - `pub fn frame(&mut self, window: &mut Window, cx: &mut App) -> Option<Drawn<'_, T>>`
  - `pub fn sample(&self, cx: &App) -> Option<Shown<'_, T>>`: for an event handler with no window.
  - `pub fn is_wanted(&self) -> bool`, `pub fn wanted(&self) -> Option<&T>`
- `pub struct Drawn<'a, T>`: what a presence's `frame` gives, read through methods.
  - `pub fn content(&self) -> &'a T`, `pub fn phase(&self) -> Phase`, `pub fn progress(&self) -> f32`, `pub fn moving(&self) -> bool`
- `pub trait CoverExt { fn cover<E: Coverable>(&self, element: E) -> Covered<E>; }`: `drawn.cover(element)` takes no clicks and no focus while it leaves. Implemented for `Drawn` and `Shown`.
- `pub trait Coverable: IntoElement + ParentElement + Styled + InteractiveElement + 'static {}`: an element that can be covered; every such element is.
- `pub struct Covered<E>`: a covered element.
- `pub struct PresenceList<K, T>`: the engine's presence list on the frame's clock.
  - `pub fn new() -> Self`
  - `pub fn sync(&mut self, items: impl IntoIterator<Item = (K, T)>, in_out: InOut, cx: &App)`
  - `pub fn place_all(&mut self, place: impl FnMut(usize, &ShownItem<'_, K, T>) -> f32, transition: impl Into<Transition>, cx: &App)`
  - `pub fn frame(&mut self, window: &Window, cx: &App) -> impl Iterator<Item = ShownItem<'_, K, T>>`
  - `pub fn sample(&self, cx: &App) -> impl Iterator<Item = ShownItem<'_, K, T>>`

### A look on an element

See [A look on an element](gpui/look.md) and [A look for a moment](gpui/look-moment.md).

- `pub trait LookExt: Styled + IntoElement + 'static`: the calls of a look, on every styled element.
  - `fn look(self, id: impl Into<ElementId>, look: Look, transitions: impl Into<Transitions>) -> Looked<Self>`
  - `fn look_with(self, state: &LookState, look: Look, transitions: impl Into<Transitions>) -> Looked<Self>`: the motion kept in a state the view owns.
  - `fn with_look(self, look: Look) -> WithLook<Self>`: the look as it is, with no motion.
- `pub struct Looked<E>`: an element with a declared look.
  - `pub fn from(self, start: Look) -> Self`: the look it starts from when first drawn.
  - `pub fn hover(self, look: Look) -> Self`, `pub fn pressed(self, look: Look) -> Self`
  - `pub fn focused(self, focus: &FocusHandle, look: Look) -> Self`
  - `pub fn leads<N: Copy + PartialEq + 'static>(self, variant: &Variant<N>) -> Self`
  - `pub fn follows<N: Copy + PartialEq + 'static>(self, variant: &Variant<N>, index: u32) -> Self`
- `pub struct LookState`: a look's motion owned by the view; clones share it. `LookState::default()`.
  - `pub fn inspect(&self, cx: &App) -> Option<(LookMotion, Duration)>`
- `pub struct WithLook<E>`: an element styled with a look, with no motion.
- `pub fn set_default_look_transitions(transitions: impl Into<Transitions>, cx: &mut App)`: the app's defaults under every look's transitions.
- `pub fn color(gpui_color: impl Into<Rgba>) -> Color`: a GPUI color as the engine's: `color(rgb(0x3b6ef5))`.

### Ways in and out, glides, opening, shared elements

See [Ways in and out](gpui/ways-in-and-out.md), [Gliding to a new place](gpui/glide.md), [Opening to its own height](gpui/opened.md) and [One thing in two places](gpui/shared.md).

- `pub fn present<T, E>(id: impl Into<ElementId>, content: Option<T>, ways: InOut, draw: impl Fn(&T) -> E + 'static) -> Present<T> where T: PartialEq + 'static, E: IntoElement`: an element that arrives and leaves, drawn on its way out.
- `pub struct Present<T>`
  - `pub fn arrive_from(self, look: Look) -> Self`, `pub fn leave_to(self, look: Look) -> Self`
  - `pub fn swap(self, swap: Swap) -> Self`
  - `pub fn on_gone(self, gone: impl FnMut(T, &mut Window, &mut App) + 'static) -> Self`
- `pub trait GlideExt: IntoElement + 'static { fn glides(self, id: impl Into<ElementId>, transition: impl Into<Transition>) -> Glides<Self>; }`: travels to where layout puts it.
- `pub struct Glides<E>`
- `pub trait OpenExt: Styled + IntoElement + 'static { fn opened(self, id: impl Into<ElementId>, progress: f32) -> Opened<Self>; }`: opens to its own height as `progress` goes from `0.0` to `1.0`.
- `pub struct Opened<E>`
  - `pub fn height_glides(self, transition: impl Into<Transition>) -> Self`
- `pub trait SharedExt: Styled + IntoElement + 'static { fn shared(self, key: impl Into<SharedString>, transition: impl Into<Transition>) -> Shared<Self>; }`: one thing in two places, flying from one to the other.
- `pub struct Shared<E>`

### A parent and its children

See [A parent and its children](gpui/variants.md).

- `pub struct Variant<N>`: the engine's variant as a handle the view passes to `.leads` and `.follows`; clones share it.
  - `pub fn new(name: N) -> Self`
  - `pub fn stagger(self, step: Duration) -> Self`
  - `pub fn order(self, order: Order) -> Self`
  - `pub fn name(&self) -> N`
  - `pub fn set(&self, name: N, cx: &mut App)`
  - `pub fn set_in_order(&self, name: N, order: Order, cx: &mut App)`

### Drag, loops, islands

See [An element to drag](gpui/drag.md), [A loop in a view](gpui/loop.md) and [Motion that redraws little](gpui/island.md).

- `pub trait DragExt: Styled + IntoElement + 'static { fn draggable(self, state: &DragState, drag: Drag) -> Dragged<Self>; }`
- `pub struct Drag`: how an element drags and is thrown. `Drag::default()` is `Drag::new()`.
  - `pub fn new() -> Self`
  - `pub fn along(self, axis: Axis) -> Self`
  - `pub fn within(self, min: Point<Pixels>, max: Point<Pixels>) -> Self`
  - `pub fn snap_to(self, points: impl IntoIterator<Item = Point<Pixels>>) -> Self`
  - `pub fn coast(self, coast: Coast) -> Self`
- `pub struct DragState`: where a dragged element is, owned by the view; clones share it. `DragState::default()`.
  - `pub fn at(offset: Point<Pixels>) -> Self`
  - `pub fn offset(&self) -> Point<Pixels>`, `pub fn rest(&self) -> Point<Pixels>`, `pub fn is_held(&self) -> bool`
  - `pub fn throw(&self, velocity: Point<Pixels>, drag: &Drag, cx: &App)`
- `pub struct Dragged<E>`
- `pub struct Keyframes<T: Animate, const N: usize>`: the engine's keyframes in a view.
  - `pub fn new(stops: [Stop<T>; N]) -> Result<Self, KeyframesError>`
  - `pub fn times(self, rounds: u32) -> Self`, `pub fn forever(self) -> Self`, `pub fn mirrored(self) -> Self`
  - `pub fn pause(self, pause: Duration) -> Self`, `pub fn starting_at(self, start: Duration) -> Self`, `pub fn behind(self, lag: Duration) -> Self`
  - `pub fn at_most_every(self, every: Duration) -> Self`: a frame cap.
  - `pub fn restart(&mut self, cx: &App)`
  - `pub fn frame(&mut self, window: &Window, cx: &App) -> T`
- `pub struct Island<S>`: a small view that draws what moves, so the heavy views beside it are not rendered again.
  - `pub fn new(state: S, draw: impl Fn(&mut S, &mut Window, &mut Context<Self>) -> AnyElement + 'static) -> Self`
  - `pub fn state(&self) -> &S`, `pub fn state_mut(&mut self) -> &mut S`
