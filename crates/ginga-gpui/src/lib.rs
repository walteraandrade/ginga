//! [`ginga`] motion for GPUI views.
//!
//! Keep a [`Motion`] in your view, next to the state it animates, and call
//! [`Motion::toward`] while rendering:
//!
//! ```
//! use ginga_gpui::Spring;
//! use gpui::{Context, IntoElement, Pixels, Render, Styled, Window, div, px};
//!
//! struct Panel {
//!     open: bool,
//!     width: ginga_gpui::Motion<Pixels>,
//! }
//!
//! impl Render for Panel {
//!     fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
//!         let target = if self.open { px(320.) } else { px(0.) };
//!         let width = self.width.toward(target, Spring::SNAPPY, window, cx);
//!         div().w(width)
//!     }
//! }
//! ```
//!
//! `toward` reads the frame's clock, asks GPUI for another frame while the
//! value is moving, and moves at once under reduced motion (which the app turns
//! on with `cx.set_reduce_motion`; GPUI does not read it from the desktop),
//! once the transition's delay, if it has one, is over. Looks and `present`
//! keep their fades then; a bare motion does not know it is a fade.
//!
//! The book at <https://walteraandrade.github.io/ginga/> shows the whole API,
//! with recipes. For language models,
//! [`llms.txt`](https://walteraandrade.github.io/ginga/llms.txt) lists every
//! page, and [`llms-full.txt`](https://walteraandrade.github.io/ginga/llms-full.txt)
//! is the whole book as one Markdown file.
//!
//! # Which GPUI
//!
//! This crate pins one GPUI, `gpui-pre =0.3.12`, and an app must use the
//! same one: with another, the types do not match, and the compiler says
//! "expected `Pixels`, found `Pixels`". The code says `gpui::`, but the
//! crate on crates.io is `gpui-pre`, so rename it, and pin the version with
//! `=`. GPUI's platform, which opens the window, is `gpui-pre-platform`:
//!
//! ```toml
//! [dependencies]
//! ginga-gpui = "0.1"
//! gpui = { package = "gpui-pre", version = "=0.3.12" }
//! # `gpui_platform::application()` starts the app. The features turn on its
//! # parts: X11 and Wayland on Linux, font-kit on macOS.
//! gpui_platform = { package = "gpui-pre-platform", version = "=0.3.12", features = ["x11", "wayland", "font-kit"] }
//! ```

#![forbid(unsafe_code)]

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

pub use cover::{CoverExt, Coverable, Covered};
pub use drag::{Drag, DragExt, DragState, Dragged};
/// The engine itself, for what the adapter does not wrap: a [`ginga::Motion`]
/// that a [`Sequence`] moves, read with a view's [`Clock`].
pub use ginga;
use ginga::Animatable;
pub use ginga::{
    Coast, CoastError, Color, Easing, InOut, KeyframesError, Look, LookMotion, Map, MapError,
    Mapped, Order, Phase, Sample, Sequence, SettledOnce, Shown, ShownItem, Slot, Spring,
    SpringError, Step, Stop, Swap, Trace, Transition, Transitions, Tween,
};
pub use glide::{GlideExt, Glides};
pub use keyframes::Keyframes;
pub use look::{LookExt, LookState, Looked, WithLook, color, set_default_look_transitions};
pub use opened::{OpenExt, Opened};
pub use presence_list::PresenceList;
pub use present::{Present, present};
pub use shared::{Shared, SharedExt};
pub use variant::Variant;

mod cover;
mod drag;
mod glide;
mod keyframes;
mod look;
mod opened;
mod presence_list;
mod present;
mod shared;
mod variant;
use gpui::{
    AnyElement, App, Bounds, Context, FocusHandle, Hsla, IntoElement, Pixels, Point, Render, Rgba,
    Size, Window, point, px, size,
};

/// A GPUI value that ginga can move.
///
/// The orphan rule keeps this crate from implementing [`Animatable`] for
/// GPUI's own types, so each one names a stand-in that the engine moves.
pub trait Animate: Copy {
    /// The value as the engine sees it.
    type Repr: Animatable;

    /// The value for the engine.
    fn to_repr(self) -> Self::Repr;

    /// The value back from the engine.
    fn from_repr(repr: Self::Repr) -> Self;
}

/// Pixels as the engine sees them: they stop a tenth of a pixel from the target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InPixels<const N: usize>([f32; N]);

impl<const N: usize> Animatable for InPixels<N>
where
    [f32; N]: Default,
{
    type Channels = [f32; N];

    const PRECISION: f32 = 0.1;

    fn to_channels(self) -> [f32; N] {
        self.0
    }

    fn from_channels(channels: [f32; N]) -> Self {
        Self(channels)
    }
}

impl Animate for f32 {
    type Repr = f32;

    fn to_repr(self) -> f32 {
        self
    }

    fn from_repr(repr: f32) -> Self {
        repr
    }
}

impl Animate for Pixels {
    type Repr = InPixels<1>;

    fn to_repr(self) -> InPixels<1> {
        InPixels([f32::from(self)])
    }

    fn from_repr(InPixels([value]): InPixels<1>) -> Self {
        px(value)
    }
}

/// A color moves as the engine's [`Color`]: in linear light, its alpha
/// premultiplied, so between two colors there are only colors between them.
impl Animate for Rgba {
    type Repr = Color;

    fn to_repr(self) -> Color {
        Color::new(self.r, self.g, self.b, self.a)
    }

    /// Each value held to `0.0..=1.0`: `Color`'s fields are public, so one
    /// can be written past its range without `Color::new`.
    fn from_repr(color: Color) -> Self {
        Rgba {
            r: color.red.clamp(0.0, 1.0),
            g: color.green.clamp(0.0, 1.0),
            b: color.blue.clamp(0.0, 1.0),
            a: color.alpha.clamp(0.0, 1.0),
        }
    }
}

/// As [`Rgba`]: the hue is not a channel, so red on its way to blue passes
/// through purple, not green.
impl Animate for Hsla {
    type Repr = Color;

    fn to_repr(self) -> Color {
        Rgba::from(self).to_repr()
    }

    fn from_repr(color: Color) -> Self {
        Rgba::from_repr(color).into()
    }
}

impl Animate for Point<Pixels> {
    type Repr = InPixels<2>;

    fn to_repr(self) -> InPixels<2> {
        InPixels([f32::from(self.x), f32::from(self.y)])
    }

    fn from_repr(InPixels([x, y]): InPixels<2>) -> Self {
        point(px(x), px(y))
    }
}

impl Animate for Size<Pixels> {
    type Repr = InPixels<2>;

    fn to_repr(self) -> InPixels<2> {
        InPixels([f32::from(self.width), f32::from(self.height)])
    }

    fn from_repr(InPixels([width, height]): InPixels<2>) -> Self {
        size(px(width), px(height))
    }
}

/// A box moves as its place and its size together: four channels that stop
/// a tenth of a pixel from the target.
impl Animate for Bounds<Pixels> {
    type Repr = InPixels<4>;

    fn to_repr(self) -> InPixels<4> {
        InPixels([
            f32::from(self.origin.x),
            f32::from(self.origin.y),
            f32::from(self.size.width),
            f32::from(self.size.height),
        ])
    }

    fn from_repr(InPixels([x, y, width, height]): InPixels<4>) -> Self {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }
}

/// The frame's time, as the [`Duration`] that [`ginga::Motion`] counts in.
///
/// Use it when the motion lives in code that knows nothing about GPUI: that
/// code takes the time as an argument, and the view supplies it.
///
/// ```
/// # use ginga_gpui::{Clock, ginga};
/// # use gpui::{Context, IntoElement, Render, Window, div};
/// use ginga_gpui::{Spring, unless_reduced};
///
/// # struct Caret { clock: Clock, caret: ginga::Motion<f32> }
/// # impl Render for Caret {
/// # fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
/// # let place = 12.;
/// // `self.caret` is a `ginga::Motion<f32>` that the other code keeps.
/// let now = self.clock.now(cx);
/// let sample = self.caret.toward(place, unless_reduced(Spring::SNAPPY, cx), now);
/// if !sample.settled {
///     window.request_animation_frame();
/// }
/// # div()
/// # }
/// # }
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct Clock {
    /// The first frame this clock saw; time is counted from there.
    epoch: Option<Instant>,
}

impl Clock {
    /// The time of the frame being rendered, counted from this clock's first frame.
    pub fn now(&mut self, cx: &App) -> Duration {
        self.at(Self::instant(cx))
    }

    /// The instant of the frame being rendered: the one place the adapter
    /// reads GPUI's clock, so every clock that counts from it reads the same.
    pub(crate) fn instant(cx: &App) -> Instant {
        cx.background_executor().now()
    }

    /// The time at `instant`, read once for the frame and handed to every
    /// clock that needs it, counted from this clock's first frame.
    pub(crate) fn at(&mut self, instant: Instant) -> Duration {
        instant.saturating_duration_since(*self.epoch.get_or_insert(instant))
    }

    /// The same time, read without starting the clock: zero before its
    /// first frame, as [`now`](Self::now) would say then.
    pub(crate) fn peek(&self, cx: &App) -> Duration {
        self.epoch.map_or(Duration::ZERO, |epoch| {
            Self::instant(cx).saturating_duration_since(epoch)
        })
    }
}

/// The transition to use this frame: `transition`, or, under reduced motion,
/// the same with no motion. A delay is timing, not motion, so it is kept:
/// the value holds still until it is over, then is at its target at once
/// ([`Transition::without_motion`]).
pub fn unless_reduced(transition: impl Into<Transition>, cx: &App) -> Transition {
    let transition = transition.into();
    if reduced(cx) {
        transition.without_motion()
    } else {
        transition
    }
}

/// A [`Sequence`] that starts at `now`, a time on the view's [`Clock`]. Under
/// reduced motion it has no schedule and no movement
/// ([`Sequence::for_reduced_motion`]): each step waits only for its own
/// delay, then a value is at its target at once and a look keeps its fades.
///
/// ```
/// # use std::time::Duration;
/// # use ginga_gpui::{Clock, Easing, Look, LookMotion, Spring, Transitions, Tween, ginga};
/// # use gpui::Context;
/// # struct Entrance { clock: Clock, card: LookMotion, count: ginga::Motion<f32> }
/// # impl Entrance {
/// # fn play(&mut self, cx: &mut Context<Self>) {
/// // On a click, with the view's clock and its engine motions:
/// let ms = Duration::from_millis;
/// let mut entrance = ginga_gpui::sequence(self.clock.now(cx), cx);
/// entrance.then(&mut self.card, Look::new().opacity(1.), Transitions::new().all(Spring::SNAPPY));
/// entrance.then(&mut self.count, 10., Tween::new(ms(200), Easing::Out));
/// # }
/// # }
/// ```
#[must_use]
pub fn sequence(now: Duration, cx: &App) -> Sequence {
    let sequence = Sequence::starting_at(now);
    if reduced(cx) {
        sequence.for_reduced_motion()
    } else {
        sequence
    }
}

/// The app asked for reduced motion (`cx.set_reduce_motion`): then a bare
/// motion is at its target at once after its delay, and a look or a
/// `present` way that fades keeps only its fades. The one place that asks.
fn reduced(cx: &App) -> bool {
    cx.reduce_motion()
}

/// A value on its way to a target, owned by a view.
#[derive(Debug, Clone, Copy)]
pub struct Motion<T: Animate> {
    motion: ginga::Motion<T::Repr>,
    clock: Clock,
}

impl<T: Animate> Motion<T> {
    /// A value at rest. A channel that is not finite, such as `f32::NAN`, is
    /// put at `0.0`, as by [`ginga::Motion::at`].
    #[must_use]
    pub fn at(value: T) -> Self {
        Self {
            motion: ginga::Motion::at(value.to_repr()),
            clock: Clock::default(),
        }
    }

    /// Heads for `target` and returns the value for this frame.
    ///
    /// Call it while rendering the view that owns the motion. While the value
    /// is moving it asks GPUI to render that view again on the next frame.
    /// Under reduced motion the value is at `target` at once, after the
    /// transition's delay (see [`unless_reduced`]).
    pub fn toward(
        &mut self,
        target: T,
        transition: impl Into<Transition>,
        window: &mut Window,
        cx: &mut App,
    ) -> T {
        let transition = unless_reduced(transition, cx);
        let now = self.clock.now(cx);
        let sample = self.motion.toward(target.to_repr(), transition, now);
        if !sample.settled {
            window.request_animation_frame();
        }
        T::from_repr(sample.value)
    }

    /// Puts the value at `value`, at rest, with no motion. A value with a
    /// channel that is not finite, such as `f32::NAN`, is ignored, as by
    /// [`ginga::Motion::jump_to`]: the motion keeps its course.
    pub fn jump_to(&mut self, value: T) {
        self.motion.jump_to(value.to_repr());
    }

    /// Where the motion is heading.
    #[must_use]
    pub fn target(&self) -> T {
        T::from_repr(self.motion.target())
    }

    /// The engine's own motion and this frame's time on its clock, to read it
    /// with [`ginga::Motion::sample`] or write it down with [`Trace::of`].
    /// Reading it changes nothing and starts no clock: before the motion's
    /// first frame the time is zero.
    #[must_use]
    pub fn inspect(&self, cx: &App) -> (&ginga::Motion<T::Repr>, Duration) {
        (&self.motion, self.clock.peek(cx))
    }
}

/// Something a view shows and hides, and keeps to draw while it leaves.
///
/// ```
/// # use ginga_gpui::{Phase, Presence, Spring};
/// # use gpui::{Context, Div, IntoElement, ParentElement, Render, Styled, Window, div};
/// # struct Toast;
/// # impl Toast { fn new(_: &str) -> Self { Toast } }
/// # fn draw(_: &Toast, _leaving: bool) -> Div { div() }
/// # struct Page { toast: Presence<Toast> }
/// # impl Page {
/// # fn save(&mut self, cx: &mut Context<Self>) {
/// # let (enter, exit) = (Spring::SNAPPY, Spring::SNAPPY);
/// // When something happens:
/// self.toast.show(Toast::new("Saved"), enter, cx);
/// // Later:
/// self.toast.hide(exit, cx);
/// # }
/// # }
/// # impl Render for Page {
/// # fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
/// # let mut page = div();
///
/// // While rendering:
/// if let Some(drawn) = self.toast.frame(window, cx) {
///     let leaving = drawn.phase() == Phase::Exiting;
///     page = page.child(draw(drawn.content(), leaving).opacity(drawn.progress()));
/// }
/// # page
/// # }
/// # }
/// ```
///
/// `show` and `hide` move at once under reduced motion,
/// after the transition's delay (see [`unless_reduced`]).
#[derive(Debug)]
pub struct Presence<T> {
    engine: ginga::Presence<T>,
    clock: Clock,
    /// The marks [`cover`](CoverExt::cover) sets on what it covers, to tell whether
    /// the focus is inside.
    marks: Rc<RefCell<Marks>>,
}

/// A clone has marks of its own: a mark is one place in the focus tree, so
/// two presences sharing one would read each other's focus.
impl<T: Clone> Clone for Presence<T> {
    fn clone(&self) -> Self {
        Self {
            engine: self.engine.clone(),
            clock: self.clock,
            marks: Rc::default(),
        }
    }
}

/// The focus handles one presence's covers set on what they cover, one for
/// each cover, kept from frame to frame so no frame at rest makes one.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    handles: Vec<FocusHandle>,
    /// How many covers took a mark this frame.
    taken: usize,
    /// How many took one the frame before, whose focus tree is the window's
    /// rendered frame while this one renders.
    taken_before: usize,
    /// Hidden since the last frame: what it drew may be gone though content
    /// is here again, shown at once after it.
    hidden: bool,
}

impl Marks {
    /// A mark for one more cover this frame.
    pub(crate) fn take(&mut self, cx: &App) -> FocusHandle {
        if self.taken == self.handles.len() {
            self.handles.push(cx.focus_handle());
        }
        self.taken += 1;
        self.handles[self.taken - 1].clone()
    }

    /// A new frame begins: what was taken is the frame before's.
    fn begin_frame(&mut self) {
        self.taken_before = core::mem::take(&mut self.taken);
        self.hidden = false;
    }

    /// The focus is inside what the covers of the rendered frame covered.
    fn held_before(&self, window: &Window, cx: &App) -> bool {
        self.handles[..self.taken_before]
            .iter()
            .any(|mark| mark.contains_focused(window, cx))
    }

    /// The focus is inside what the covers of this frame cover, read once it
    /// is drawn.
    fn held(&self, window: &Window, cx: &App) -> bool {
        self.handles[..self.taken]
            .iter()
            .any(|mark| mark.contains_focused(window, cx))
    }
}

/// Takes the focus away once this frame is drawn: it was in content that is
/// gone. Not if something moved it in the meantime, as a focus-lost listener
/// or an `on_gone` may, nor if `held` finds it still in something drawn.
pub(crate) fn take_the_focus_once_drawn(
    window: &mut Window,
    cx: &mut App,
    held: impl Fn(&Window, &App) -> bool + 'static,
) {
    let lost = window.focused(cx);
    window.defer(cx, move |window, cx| {
        if window.focused(cx) == lost && !held(window, cx) {
            window.blur(cx);
        }
    });
}

impl<T> Default for Presence<T> {
    fn default() -> Self {
        Self::absent()
    }
}

impl<T> Presence<T> {
    /// Nothing is shown.
    #[must_use]
    pub fn absent() -> Self {
        Self {
            engine: ginga::Presence::absent(),
            clock: Clock::default(),
            marks: Rc::default(),
        }
    }

    /// `content` is shown, and has been: it does not arrive.
    #[must_use]
    pub fn present(content: T) -> Self {
        Self {
            engine: ginga::Presence::present(content),
            clock: Clock::default(),
            marks: Rc::default(),
        }
    }

    /// `content` on its way out with `exit` from now, from fully here: a
    /// thing that is only seen leaving, made where it goes, such as in an
    /// event handler. Its way out counts from this call, not from the frame
    /// that first draws it. Under reduced motion it is
    /// gone at once.
    #[must_use]
    pub fn leaving(content: T, exit: impl Into<Transition>, cx: &App) -> Self {
        let mut clock = Clock::default();
        let now = clock.now(cx);
        Self {
            engine: ginga::Presence::leaving(content, unless_reduced(exit, cx), now),
            clock,
            marks: Rc::default(),
        }
    }

    /// Shows `content`. What was hidden or leaving arrives with `enter`; what
    /// was already shown only changes content.
    pub fn show(&mut self, content: T, enter: impl Into<Transition>, cx: &App) {
        let now = self.clock.now(cx);
        self.engine.show(content, unless_reduced(enter, cx), now);
    }

    /// Starts the way out with `exit`. The content stays, to be drawn, until
    /// the way out is over.
    pub fn hide(&mut self, exit: impl Into<Transition>, cx: &App) {
        let now = self.clock.now(cx);
        self.engine.hide(unless_reduced(exit, cx), now);
        self.marks.borrow_mut().hidden = true;
    }

    /// What to draw this frame, or `None` when nothing is here.
    ///
    /// Call it while rendering the view that owns the presence. While the
    /// content is arriving or leaving it asks GPUI to render that view again
    /// on the next frame.
    ///
    /// Content drawn through [`cover`](CoverExt::cover) keeps the focus from staying
    /// on it once it is gone: when a way out takes no time, such as
    /// `hide(Transition::Instant, cx)` or an undelayed way out under reduced
    /// motion, no frame draws it leaving, and the first frame without it
    /// takes the focus away if it was inside.
    pub fn frame(&mut self, window: &mut Window, cx: &mut App) -> Option<Drawn<'_, T>> {
        let now = self.clock.now(cx);
        let shown = self.engine.frame(now);
        if shown.as_ref().is_some_and(Shown::moving) {
            window.request_animation_frame();
        }
        let mut marks = self.marks.borrow_mut();
        // Gone since the last frame, which was the last to draw it, or hidden
        // and shown again: its focus tree says whether the focus was inside.
        let changed = shown.is_none() || marks.hidden;
        marks.begin_frame();
        if changed && marks.held_before(window, cx) {
            let marks = self.marks.clone();
            take_the_focus_once_drawn(window, cx, move |window, cx| {
                marks.borrow().held(window, cx)
            });
        }
        drop(marks);
        shown.map(|shown| Drawn {
            shown,
            marks: self.marks.clone(),
        })
    }

    /// What [`frame`](Self::frame) would hand back now, read from `&self`
    /// with no window: for an event handler, between frames. It asks for no
    /// frame and lets go of nothing. While rendering, call `frame` once and
    /// hand on the [`Drawn`] it returns: a second read of the time in one
    /// render can disagree with the first.
    #[must_use]
    pub fn sample(&self, cx: &App) -> Option<Shown<'_, T>> {
        self.engine.sample(self.clock.peek(cx))
    }

    /// The content should be on screen: it was shown and not hidden since.
    /// The same as `wanted().is_some()`.
    #[must_use]
    pub fn is_wanted(&self) -> bool {
        self.engine.is_wanted()
    }

    /// The content that should be on screen, for an event handler that asks
    /// what is open: `None` from the moment of `hide`, while it still leaves.
    #[must_use]
    pub fn wanted(&self) -> Option<&T> {
        self.engine.wanted()
    }
}

/// What a [`Presence`] draws this frame: what a [`Shown`] says, read as
/// `drawn.content()`, `drawn.phase()` and `drawn.progress()`, and what
/// [`cover`](CoverExt::cover) needs to take the focus away once it is gone.
///
/// It gives no [`Shown`] out, so a cover always has its mark: content it
/// covers loses the focus when a way out takes no time.
pub struct Drawn<'a, T> {
    shown: Shown<'a, T>,
    pub(crate) marks: Rc<RefCell<Marks>>,
}

impl<T> Clone for Drawn<'_, T> {
    fn clone(&self) -> Self {
        Self {
            shown: Shown { ..self.shown },
            marks: self.marks.clone(),
        }
    }
}

impl<T> core::fmt::Debug for Drawn<'_, T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Drawn")
            .field("phase", &self.shown.phase)
            .field("progress", &self.shown.progress)
            .finish_non_exhaustive()
    }
}

impl<'a, T> Drawn<'a, T> {
    /// What to draw. While it leaves, this is what it was when it was hidden.
    #[must_use]
    pub fn content(&self) -> &'a T {
        self.shown.content
    }

    /// Where it is in its life.
    #[must_use]
    pub fn phase(&self) -> Phase {
        self.shown.phase
    }

    /// How much of it is here: `0.0` gone, `1.0` fully here. A spring with
    /// bounce passes both ends a little.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.shown.progress
    }

    /// It is still arriving or leaving: draw another frame.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.shown.moving()
    }
}

/// A view that draws on its own, so that its motion redraws little.
///
/// GPUI renders again the view that asks for an animation frame, and every
/// view above it, on each frame of a motion. Views beside them are left alone
/// only when they are cached. So a motion is cheap when three things hold:
///
/// - what moves is drawn by a small view of its own, such as this one;
/// - the heavy views are beside it, not above it, and are embedded with
///   `.cached(style)`;
/// - the views above it are cheap to render.
///
/// An island keeps a state and a function that draws it. Motions that the
/// function drives ask for frames of the island, so the island and the views
/// above it render again on each frame, and the cached views beside it don't.
///
/// ```
/// # use ginga_gpui::{Island, Motion, Spring};
/// # use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Pixels, Render, StyleRefinement, Styled, Window, div, px};
/// # struct Document;
/// # impl Render for Document {
/// # fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement { div() }
/// # }
/// # struct Page { document: Entity<Document> }
/// # impl Render for Page {
/// # fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
/// struct Dot {
///     x: ginga_gpui::Motion<Pixels>,
///     target: Pixels,
/// }
///
/// let dot = cx.new(|_| {
///     Island::new(Dot { x: Motion::at(px(0.)), target: px(0.) }, |dot, window, cx| {
///         let x = dot.x.toward(dot.target, Spring::SNAPPY, window, cx);
///         div().absolute().left(x).size_2().into_any_element()
///     })
/// });
///
/// // In the parent: the heavy view is cached, the island sits beside it.
/// div()
///     .relative()
///     .child(self.document.clone().cached(StyleRefinement::default().size_full()))
///     .child(dot.clone())
/// # }
/// # }
/// ```
pub struct Island<S> {
    state: S,
    draw: Draw<S>,
}

type Draw<S> = Box<dyn Fn(&mut S, &mut Window, &mut Context<Island<S>>) -> AnyElement>;

impl<S: 'static> Island<S> {
    /// An island that keeps `state` and draws it with `draw`.
    pub fn new(
        state: S,
        draw: impl Fn(&mut S, &mut Window, &mut Context<Self>) -> AnyElement + 'static,
    ) -> Self {
        Self {
            state,
            draw: Box::new(draw),
        }
    }

    /// The island's state.
    pub fn state(&self) -> &S {
        &self.state
    }

    /// The island's state, to change it. Call `cx.notify()` after a change
    /// that should be drawn.
    pub fn state_mut(&mut self) -> &mut S {
        &mut self.state
    }
}

impl<S: 'static> Render for Island<S> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.draw)(&mut self.state, window, cx)
    }
}
