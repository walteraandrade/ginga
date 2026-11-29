//! Keyframes a view draws, with a cap on how often they ask for a frame.

use std::time::Duration;

use ginga::{KeyframesError, Stop};
use gpui::{App, EntityId, Window};

use crate::{Animate, Clock, reduced};

/// Keyframes owned by a view: a value through several stops, which can repeat.
///
/// ```
/// # use std::time::Duration;
/// # use ginga_gpui::{Easing, Keyframes, KeyframesError, Stop};
/// # use gpui::{Context, IntoElement, Render, Styled, Window, div, rgb};
/// # struct Dot { breath: Keyframes<f32, 2> }
/// # impl Dot {
/// # fn new() -> Result<Self, KeyframesError> {
/// let ms = Duration::from_millis;
///
/// // Built once, with the view:
/// let breath = Keyframes::new([
///     Stop::new(ms(0), 0.6, Easing::Linear),
///     Stop::new(ms(1_200), 1.0, Easing::InOutSine),
/// ])?
/// .forever()
/// .mirrored()
/// .at_most_every(ms(33));
/// # Ok(Self { breath })
/// # }
/// # }
/// # impl Render for Dot {
/// # fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
///
/// // While rendering:
/// let opacity = self.breath.frame(window, cx);
/// div().size_2().rounded_full().bg(rgb(0x3b6ef5)).opacity(opacity)
/// # }
/// # }
/// ```
///
/// They start on the first frame that draws them; [`restart`](Self::restart)
/// plays them again. While they move they ask GPUI to render the view again:
/// on the next frame, or with [`at_most_every`](Self::at_most_every), no
/// sooner than a set time after the last one. Under reduced motion they
/// rest where they end (or, when they repeat forever, on the first stop) and
/// ask for no frames.
///
/// The builders mirror [`ginga::Keyframes`]'s rather than taking one built
/// there: the engine's keyframes hold the stand-in of each value, such as
/// [`InPixels`](crate::InPixels) for pixels, which a view should not have to
/// spell.
#[derive(Debug, Clone, Copy)]
pub struct Keyframes<T: Animate, const N: usize> {
    stops: ginga::Keyframes<T::Repr, N>,
    clock: Clock,
    /// How long after the first frame, or after a restart, they start.
    delay: Duration,
    every: Option<Duration>,
    /// The view a capped frame is asked for, and the time until which it
    /// is: until then, that view asks for no other.
    asked: Option<(EntityId, Duration)>,
}

impl<T: Animate, const N: usize> Keyframes<T, N> {
    /// Keyframes through `stops`, played once.
    ///
    /// # Errors
    ///
    /// As [`ginga::Keyframes::new`]: when there are no stops, when the first
    /// is not at zero, or when they are not in order of time.
    pub fn new(stops: [Stop<T>; N]) -> Result<Self, KeyframesError> {
        let stops = stops.map(|stop| Stop::new(stop.at, stop.value.to_repr(), stop.easing));
        Ok(Self {
            stops: ginga::Keyframes::new(stops)?,
            clock: Clock::default(),
            delay: Duration::ZERO,
            every: None,
            asked: None,
        })
    }

    /// Plays `rounds` rounds in all. See [`ginga::Keyframes::times`].
    #[must_use]
    pub fn times(mut self, rounds: u32) -> Self {
        self.stops = self.stops.times(rounds);
        self
    }

    /// Plays round after round, forever. See [`ginga::Keyframes::forever`].
    #[must_use]
    pub fn forever(mut self) -> Self {
        self.stops = self.stops.forever();
        self
    }

    /// Plays every second round backward. See [`ginga::Keyframes::mirrored`].
    #[must_use]
    pub fn mirrored(mut self) -> Self {
        self.stops = self.stops.mirrored();
        self
    }

    /// Holds still for `pause` between rounds. See [`ginga::Keyframes::pause`].
    #[must_use]
    pub fn pause(mut self, pause: Duration) -> Self {
        self.stops = self.stops.pause(pause);
        self
    }

    /// Starts `start` after the first frame that draws them instead of on
    /// it, and as long after each [`restart`](Self::restart); before then
    /// they rest on the first stop. See [`ginga::Keyframes::starting_at`].
    #[must_use]
    pub fn starting_at(mut self, start: Duration) -> Self {
        self.delay = start;
        self.stops = self.stops.starting_at(start);
        self
    }

    /// Plays `lag` behind the same keyframes without it. A loop is partway
    /// through a round from the first frame: copies of one loop, each a step
    /// further behind, play it one after another. A count of rounds rests on
    /// the first stop until `lag` has passed. See
    /// [`ginga::Keyframes::behind`].
    #[must_use]
    pub fn behind(mut self, lag: Duration) -> Self {
        self.stops = self.stops.behind(lag);
        self
    }

    /// Asks for a frame no sooner than `every` after the one being drawn, to
    /// draw a slow loop at a lower rate than the display's. The values stay
    /// those of each frame's time.
    ///
    /// The frame after the wait is drawn when the display next draws, so the
    /// rate is a little lower than one every `every`: at 60 Hz, 30 ms gives
    /// about 30 frames a second, and 33 ms about 20. It caps only the frames
    /// these keyframes ask for: another motion in the same view, or in a view
    /// below it, that asks for every frame draws the view, and these keyframes
    /// with it, on every frame. Draw a capped loop in a view of its own, such
    /// as an [`Island`](crate::Island). A cap of zero is no cap: the loop asks
    /// for every frame.
    ///
    /// So the cap belongs to one set of keyframes, not to the view, as GPUI's
    /// `Animation::with_max_fps` belongs to one animated element. Two capped
    /// sets in one view keep a timer each: started on one frame with one
    /// `every`, they stay in step and the view is drawn once per `every`;
    /// started apart, as after a `restart`, the view can be drawn up to once
    /// per set in each `every`. To draw several things at one capped rate,
    /// call `frame` on one set and draw them all with its value.
    #[must_use]
    pub fn at_most_every(mut self, every: Duration) -> Self {
        self.every = (!every.is_zero()).then_some(every);
        self
    }

    /// Plays the keyframes again, now: from their first stop, or after the
    /// delay of [`starting_at`](Self::starting_at). A loop
    /// [`behind`](Self::behind) others stays as far behind, partway through
    /// a round, so restarted copies keep their places in the loop.
    pub fn restart(&mut self, cx: &App) {
        let now = self.clock.now(cx);
        self.stops = self.stops.starting_at(now.saturating_add(self.delay));
    }

    /// The value to draw this frame.
    ///
    /// Call it while rendering the view that owns the keyframes. While they
    /// move it asks GPUI to render that view again.
    pub fn frame(&mut self, window: &Window, cx: &App) -> T {
        // Under reduced motion they rest, and ask for no frame.
        if reduced(cx) {
            return T::from_repr(self.stops.rest());
        }
        // The frame's time, read once: the value and the cap count from it.
        let now = self.clock.now(cx);
        let sample = self.stops.sample(now);
        if !sample.settled {
            self.ask_for_a_frame(now, window, cx);
        }
        T::from_repr(sample.value)
    }

    /// Asks for the next frame, or, with a cap, for a frame `every` after
    /// `now`, the time this frame was drawn at.
    fn ask_for_a_frame(&mut self, now: Duration, window: &Window, cx: &App) {
        let Some(every) = self.every else {
            window.request_animation_frame();
            return;
        };
        let view = window.current_view();
        if self
            .asked
            .is_some_and(|(asked, until)| asked == view && now < until)
        {
            return;
        }
        self.asked = Some((view, now.saturating_add(every)));
        let timer = cx.background_executor().timer(every);
        cx.spawn(async move |cx| {
            timer.await;
            cx.update(|cx| cx.notify(view));
        })
        .detach();
    }
}
