use core::time::Duration;

use crate::{Animatable, Coast, Easing, Spring, Transition, Tween, spring::Shape};

/// A value on its way to a target.
///
/// A `Motion` is plain data that you own: keep it next to the state it
/// animates. It has no clock and no timer. You hand it the time, as a
/// [`Duration`] since any fixed moment, and it answers with the value at that
/// time. The same times always give the same values, on any machine and at
/// any frame rate, so motion can be tested without a window.
///
/// Each frame, call [`Motion::toward`] with where the value should be:
///
/// ```
/// use std::time::Duration;
/// use ginga::{Motion, Spring};
///
/// let ms = Duration::from_millis;
/// let mut width = Motion::at(180.0);
///
/// let start = width.toward(320.0, Spring::SNAPPY, ms(0));
/// assert_eq!(start.value, 180.0);
///
/// let midway = width.toward(320.0, Spring::SNAPPY, ms(100));
/// assert!(midway.value > 180.0 && midway.value < 320.0);
/// assert!(!midway.settled);
///
/// let end = width.toward(320.0, Spring::SNAPPY, ms(2_000));
/// assert_eq!(end.value, 320.0);
/// assert!(end.settled);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Motion<T: Animatable> {
    /// The target as it was given, handed back once settled: a value rebuilt
    /// from its channels can be off in the last bit, as a color is.
    goal: T,
    target: T::Channels,
    drive: Drive<T::Channels>,
}

/// A [`Motion`] at one instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample<T> {
    /// The value at that instant.
    pub value: T,
    /// The value is at its target and will not move until the target changes.
    /// While this is `false`, draw another frame.
    pub settled: bool,
}

#[derive(Debug, Clone, Copy)]
enum Drive<C> {
    Rest {
        /// When the last target was set, if the value rested on it at once,
        /// with no motion: that is when it ended. `None` for a value only
        /// placed. Kept here, so a moving motion does not carry it.
        ended: Option<Duration>,
    },
    Spring {
        /// The spring's constants, worked out when the target was set.
        shape: Shape,
        start: Duration,
        /// Where each channel was released, measured from the target.
        offset: C,
        /// What each channel's release adds to the shape: its offset and its
        /// speed then, folded into the one number the closed form needs.
        coefficient: C,
        settle: Duration,
    },
    Tween {
        from: C,
        /// The tween's curve: its delay is in `start` already.
        easing: Easing,
        start: Duration,
        /// When it ends, `start` and its length.
        settle: Duration,
    },
    Coast {
        /// The coast's rate: its spring is only for a let-go that springs.
        rate: f32,
        start: Duration,
        /// The speed each channel was let go with.
        velocity: C,
        settle: Duration,
    },
}

struct State<C> {
    value: C,
    velocity: C,
}

/// What a reader needs. A spring's speed costs as much again as its place, and
/// a tween's two more looks at its curve, so a frame that only draws does not
/// ask for it.
#[derive(Clone, Copy)]
enum Read {
    /// The value alone. The `velocity` of the [`State`] is then zero, not the
    /// motion's speed: do not read it.
    Value,
    /// The value and its speed.
    ValueAndSpeed,
}

impl<T: Animatable> Motion<T> {
    /// A value at rest.
    ///
    /// Every motion starts here, so this is where a type's
    /// [`PRECISION`](Animatable::PRECISION) is checked: one that is not a
    /// finite number more than zero does not build.
    ///
    /// A channel of `value` that is not finite, such as `f32::NAN`, is put at
    /// `0.0`, as a speed that is not finite is: there is no value that far,
    /// and no earlier one to keep.
    #[must_use]
    pub fn at(value: T) -> Self {
        const {
            assert!(
                T::PRECISION > 0.0 && T::PRECISION < f32::INFINITY,
                "Animatable::PRECISION must be a finite number more than zero: \
                 use 0.001 for values in 0..=1, or 0.1 for pixels"
            );
        }
        let channels = value.to_channels();
        let (goal, target) = if all_finite(&channels) {
            (value, channels)
        } else {
            let channels = finite(channels);
            (T::from_channels(channels), channels)
        };
        Self {
            goal,
            target,
            drive: Drive::Rest { ended: None },
        }
    }

    /// Heads for `target` and returns the value at `now`.
    ///
    /// This is the one call a frame needs. It changes course only when
    /// `target` differs from the last one, and then it starts from the value
    /// and the speed the motion has at `now`. `transition` is used for that
    /// change of course and ignored otherwise.
    ///
    /// A target with a channel that is not finite, such as `f32::NAN`, is
    /// ignored, as by [`set_target`](Self::set_target): the motion keeps its
    /// course, and a settled one stays settled.
    // A frame's one call: inlined into the frame, it costs fewer instructions.
    #[inline]
    pub fn toward(
        &mut self,
        target: T,
        transition: impl Into<Transition>,
        now: Duration,
    ) -> Sample<T> {
        if !target.is_same_target(self.goal, &self.target) {
            self.set_target(target, transition, now);
        }
        self.sample(now)
    }

    /// Changes course at `now`, from the value and the speed the motion has then.
    ///
    /// A transition with a [delay](Transition::delay) holds the value still
    /// where it is until the delay is over, then moves from rest.
    ///
    /// A target with a channel that is not finite, such as `f32::NAN`, is
    /// ignored: there is no value that far, so the motion keeps its course.
    pub fn set_target(&mut self, target: T, transition: impl Into<Transition>, now: Duration) {
        let channels = target.to_channels();
        if !all_finite(&channels) {
            return;
        }
        let transition = transition.into();
        let delay = transition.start_delay();
        // Only a spring that starts now carries the speed on. A delayed motion
        // waits still, so it starts from rest.
        let read = match transition {
            Transition::Spring(spring) if delay.is_zero() && !spring.is_instant() => {
                Read::ValueAndSpeed
            }
            _ => Read::Value,
        };
        let mut state = self.state(now, read);
        if let Read::Value = read {
            // A coast read for its value alone still gives its speed, which
            // is not to be read: a motion that starts from rest gets none.
            state.velocity = T::Channels::default();
        }
        self.goal = target;
        self.target = channels;
        let start = now.saturating_add(delay);
        // Three ways to say "jump": no motion, a zero-length tween, a spring
        // with no response. Without a delay a jump rests on the target at once;
        // with one, it is a zero-length tween at the end of the delay.
        let jumps = match transition {
            Transition::Instant => true,
            Transition::Spring(spring) => spring.is_instant(),
            Transition::Tween(tween) => tween.duration.is_zero(),
        };
        self.drive = match transition {
            _ if jumps && delay.is_zero() => Drive::Rest { ended: Some(now) },
            _ if jumps => self.tween(
                Tween::new(Duration::ZERO, Easing::Linear),
                &state,
                start,
                now,
            ),
            Transition::Spring(spring) => self
                .spring(spring, &state, start)
                .unwrap_or(Drive::Rest { ended: Some(now) }),
            Transition::Tween(tween) => self.tween(tween, &state, start, now),
            Transition::Instant => Drive::Rest { ended: Some(now) },
        };
    }

    /// Lets the value go at `now` with `velocity`, in units per second: it
    /// coasts on and slows to a stop where [`Coast::rest`] says. A speed that
    /// is not a number, or not finite, counts as none, and so does one that
    /// would carry a channel past every number.
    ///
    /// ```
    /// use std::time::Duration;
    /// use ginga::{Coast, Motion};
    ///
    /// let ms = Duration::from_millis;
    /// let mut card = Motion::at(0.0);
    /// card.coast(1_000.0, Coast::QUICK, ms(0));
    /// assert_eq!(card.target(), 100.0);
    /// assert!(card.sample(ms(100)).value > 60.0); // most of the way in one time constant
    /// assert_eq!(card.sample(ms(2_000)).value, 100.0);
    /// ```
    pub fn coast(&mut self, velocity: T, coast: Coast, now: Duration) {
        let from = self.state(now, Read::Value).value;
        let velocity = within_reach(coast, &from, finite(velocity.to_channels()));
        let mut seconds = 0f32;
        for speed in velocity.as_ref() {
            seconds = seconds.max(coast.settle_secs(*speed, T::PRECISION));
        }
        self.goal = coast.rest(T::from_channels(from), T::from_channels(velocity));
        self.target = self.goal.to_channels();
        self.drive = if seconds > 0.0 {
            Drive::Coast {
                rate: coast.rate,
                start: now,
                velocity,
                settle: now
                    .saturating_add(Duration::try_from_secs_f32(seconds).unwrap_or(Duration::MAX)),
            }
        } else {
            Drive::Rest { ended: Some(now) }
        };
    }

    /// As [`coast`](Self::coast), but it comes to rest with every channel
    /// within `min..=max`: a value that would coast past a limit moves with
    /// the coast's spring to that limit instead, keeping its speed, so it
    /// passes the limit a little and comes back. `min` and `max` may be given
    /// in either order on each channel, and an infinite limit bounds nothing
    /// on its side. A limit that is not a number is no limit: a channel of
    /// `min` that is `NaN` leaves no lower limit, and one of `max` no upper
    /// limit.
    ///
    /// The value moves as one: when any channel would pass a limit, every
    /// channel moves with the spring, to where it would have come to rest.
    /// A card thrown into a wall springs off it as a whole.
    pub fn coast_within(&mut self, velocity: T, coast: Coast, min: T, max: T, now: Duration) {
        let from = self.state(now, Read::Value).value;
        let velocity = T::from_channels(within_reach(coast, &from, finite(velocity.to_channels())));
        let from = T::from_channels(from);
        let mut rest = coast.rest(from, velocity).to_channels();
        let mut past = false;
        for ((place, one), other) in rest
            .as_mut()
            .iter_mut()
            .zip(min.to_channels().as_ref())
            .zip(max.to_channels().as_ref())
        {
            let one = number_or(*one, f32::NEG_INFINITY);
            let other = number_or(*other, f32::INFINITY);
            let inside = place.clamp(one.min(other), one.max(other));
            past |= inside != *place;
            *place = inside;
        }
        if past {
            let rest = T::from_channels(rest);
            self.fling(rest, coast.spring, velocity.to_channels(), now);
        } else {
            self.coast(velocity, coast, now);
        }
    }

    /// As [`coast`](Self::coast), but it comes to rest on whichever of
    /// `points` is nearest to where it would coast to, moving there with the
    /// coast's spring and keeping its speed. A point with a channel that is
    /// not finite is skipped; with no other points it coasts.
    pub fn coast_to_nearest(&mut self, velocity: T, coast: Coast, points: &[T], now: Duration) {
        let from = self.state(now, Read::Value).value;
        let velocity = T::from_channels(within_reach(coast, &from, finite(velocity.to_channels())));
        let from = T::from_channels(from);
        let rest = coast.rest(from, velocity).to_channels();
        let distance = |point: &T| -> f32 {
            point
                .to_channels()
                .as_ref()
                .iter()
                .zip(rest.as_ref())
                .map(|(a, b)| (a - b) * (a - b))
                .sum()
        };
        let nearest = points
            .iter()
            .filter(|point| all_finite(&point.to_channels()))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        match nearest {
            Some(&point) => self.fling(point, coast.spring, velocity.to_channels(), now),
            None => self.coast(velocity, coast, now),
        }
    }

    /// Heads for `target` with `spring`, from where the value is at `now` and
    /// with `velocity` instead of the speed it had.
    fn fling(&mut self, target: T, spring: Spring, velocity: T::Channels, now: Duration) {
        let state = State {
            value: self.state(now, Read::Value).value,
            velocity,
        };
        self.goal = target;
        self.target = target.to_channels();
        // A spring with no response moves the value there at once. A let-go
        // happens now, so a delay on the coast's spring is not waited for.
        self.drive = if spring.is_instant() {
            Drive::Rest { ended: Some(now) }
        } else {
            self.spring(spring, &state, now)
                .unwrap_or(Drive::Rest { ended: Some(now) })
        };
    }

    /// Puts the value at `value`, at rest, with no motion.
    ///
    /// A value with a channel that is not finite, such as `f32::NAN`, is
    /// ignored, as by [`set_target`](Self::set_target): the motion keeps its
    /// course.
    pub fn jump_to(&mut self, value: T) {
        // `at`'s check of `PRECISION` has run already: this motion exists.
        let target = value.to_channels();
        if all_finite(&target) {
            *self = Self {
                goal: value,
                target,
                drive: Drive::Rest { ended: None },
            };
        }
    }

    /// The value at `now`. It never changes the motion, so any number of
    /// readers can ask, in any order of time.
    #[must_use]
    pub fn sample(&self, now: Duration) -> Sample<T> {
        #[cfg(test)]
        SAMPLES.set(SAMPLES.get() + 1);
        // Settled first, and apart from the rest: a frame of a settled motion,
        // the most common kind, then pays nothing for what a moving one needs.
        if self.has_settled(now) {
            return Sample {
                value: self.goal,
                settled: true,
            };
        }
        Sample {
            value: T::from_channels(self.moving(now, Read::Value).value),
            settled: false,
        }
    }

    /// How fast each channel moves at `now`, in units per second.
    #[must_use]
    pub fn velocity(&self, now: Duration) -> T::Channels {
        self.state(now, Read::ValueAndSpeed).velocity
    }

    /// Where the motion is heading.
    #[must_use]
    pub fn target(&self) -> T {
        self.goal
    }

    /// When the value reaches its target. For a spring this is a safe bound:
    /// the value may arrive a little earlier. A target the value took at once,
    /// with no motion or because it was there already, was reached when it
    /// was set. `None` for a value only placed, with [`at`](Self::at) or
    /// [`jump_to`](Self::jump_to).
    #[must_use]
    pub fn settles_at(&self) -> Option<Duration> {
        match self.drive {
            Drive::Rest { ended } => ended,
            Drive::Spring { settle, .. }
            | Drive::Coast { settle, .. }
            | Drive::Tween { settle, .. } => Some(settle),
        }
    }

    /// A spring from `state` that starts at `now`, or `None` if the value is
    /// on its target already. A spring returns `None` and a tween takes `set`
    /// for its rest: of the ways measured, these two cost a change of course
    /// the fewest instructions.
    fn spring(
        &self,
        spring: Spring,
        state: &State<T::Channels>,
        now: Duration,
    ) -> Option<Drive<T::Channels>> {
        let shape = spring.shape();
        let (mut offset, mut coefficient) = (state.value, state.value);
        let mut seconds = 0f32;
        for (((left, folded), speed), target) in offset
            .as_mut()
            .iter_mut()
            .zip(coefficient.as_mut())
            .zip(state.velocity.as_ref())
            .zip(self.target.as_ref())
        {
            *left -= target;
            *folded = shape.coefficient(*left, *speed);
        }
        // A loop of its own: folded into the one above, a change of course
        // cost 41 instructions more.
        for (left, folded) in offset.as_ref().iter().zip(coefficient.as_ref()) {
            seconds = seconds.max(shape.settle_secs(*left, *folded, T::PRECISION));
        }
        if seconds <= 0.0 {
            return None;
        }
        Some(Drive::Spring {
            shape,
            start: now,
            offset,
            coefficient,
            settle: now.saturating_add(Duration::from_secs_f32(seconds)),
        })
    }

    /// A tween from `state` that starts at `now`, or, if the value is on its
    /// target already, a rest that ended at `set`, when the target was set.
    fn tween(
        &self,
        tween: Tween,
        state: &State<T::Channels>,
        now: Duration,
        set: Duration,
    ) -> Drive<T::Channels> {
        if state.value == self.target {
            return Drive::Rest { ended: Some(set) };
        }
        Drive::Tween {
            from: state.value,
            easing: tween.easing,
            start: now,
            settle: now.saturating_add(tween.duration),
        }
    }

    /// Where a spring of `shape` is `elapsed` after it released each channel
    /// `offset` away from its target, with the `coefficient` of that release,
    /// and how fast it goes there when `read` asks for the speed. Each arm
    /// takes its own phase: the `exp` and `sin_cos` then keep fewer values
    /// alive across them, which costs a frame fewer instructions.
    fn springing(
        &self,
        shape: Shape,
        elapsed: Duration,
        offset: T::Channels,
        coefficient: T::Channels,
        read: Read,
    ) -> State<T::Channels> {
        let seconds = elapsed.as_secs_f32();
        let mut value = self.target;
        let velocity = match read {
            Read::Value => {
                let phase = shape.phase(seconds);
                for ((place, released), folded) in value
                    .as_mut()
                    .iter_mut()
                    .zip(offset.as_ref())
                    .zip(coefficient.as_ref())
                {
                    *place += phase.left(*released, *folded);
                }
                T::Channels::default()
            }
            Read::ValueAndSpeed => {
                let phase = shape.phase(seconds);
                // Each channel's coefficient, turned into its speed.
                let mut velocity = coefficient;
                for ((place, folded), released) in value
                    .as_mut()
                    .iter_mut()
                    .zip(velocity.as_mut())
                    .zip(offset.as_ref())
                {
                    let (left, moving) = phase.apply(*released, *folded);
                    *place += left;
                    *folded = moving;
                }
                velocity
            }
        };
        State { value, velocity }
    }

    /// Where a tween from `from` is `elapsed` after it starts, and how fast it
    /// goes there when `read` asks for the speed.
    fn tweening(
        &self,
        easing: Easing,
        length: Duration,
        elapsed: Duration,
        from: T::Channels,
        read: Read,
    ) -> State<T::Channels> {
        let length = length.as_secs_f32();
        let progress = elapsed.as_secs_f32() / length;
        let eased = easing.at(progress);
        let slope = match read {
            Read::Value => 0.0,
            Read::ValueAndSpeed => easing.slope(progress) / length,
        };
        let (mut value, mut velocity) = (from, from);
        for ((place, speed), target) in value
            .as_mut()
            .iter_mut()
            .zip(velocity.as_mut())
            .zip(self.target.as_ref())
        {
            let span = target - *place;
            *speed = span * slope;
            *place += span * eased;
        }
        State { value, velocity }
    }

    /// Where a coast is `elapsed` after its release at `velocity`: short of
    /// its rest by what it has yet to travel, and as fast as it still goes.
    fn coasting(&self, rate: f32, elapsed: Duration, velocity: T::Channels) -> State<T::Channels> {
        let seconds = elapsed.as_secs_f32();
        let (mut value, mut speeds) = (self.target, velocity);
        for (place, speed) in value.as_mut().iter_mut().zip(speeds.as_mut()) {
            let (left, moving) = Coast::left(rate, *speed, seconds);
            *place -= left;
            *speed = moving;
        }
        State {
            value,
            velocity: speeds,
        }
    }

    /// The motion is on its target at `now`, and stays there: what
    /// [`sample`](Self::sample) says in `settled`, without working out the value.
    pub(crate) fn has_settled(&self, now: Duration) -> bool {
        match self.drive {
            Drive::Rest { .. } => true,
            Drive::Spring { settle, .. }
            | Drive::Coast { settle, .. }
            | Drive::Tween { settle, .. } => now >= settle,
        }
    }

    /// The motion on its target, still.
    fn resting(&self) -> State<T::Channels> {
        State {
            value: self.target,
            velocity: T::Channels::default(),
        }
    }

    fn state(&self, now: Duration, read: Read) -> State<T::Channels> {
        if self.has_settled(now) {
            self.resting()
        } else {
            self.moving(now, read)
        }
    }

    /// Where a motion that has not settled is at `now`.
    fn moving(&self, now: Duration, read: Read) -> State<T::Channels> {
        match self.drive {
            // At rest it has settled, so it does not come here.
            Drive::Rest { .. } => self.resting(),
            Drive::Spring { start, offset, .. } if now < start => {
                // Waiting out its delay, the value holds still.
                let mut value = self.target;
                for (place, released) in value.as_mut().iter_mut().zip(offset.as_ref()) {
                    *place += released;
                }
                State {
                    value,
                    velocity: T::Channels::default(),
                }
            }
            Drive::Tween { start, from, .. } if now < start => State {
                value: from,
                velocity: T::Channels::default(),
            },
            Drive::Spring {
                shape,
                start,
                offset,
                coefficient,
                ..
            } => self.springing(shape, now.saturating_sub(start), offset, coefficient, read),
            Drive::Coast {
                rate,
                start,
                velocity,
                ..
            } => self.coasting(rate, now.saturating_sub(start), velocity),
            Drive::Tween {
                from,
                easing,
                start,
                settle,
            } => {
                // Neither takes away more than there is: `settle` was made by adding to
                // `start`, and the arm above took `now < start`. `abs_diff` says so
                // without a saturating branch, which cost a moving tween 14 instructions.
                let (length, elapsed) = (settle.abs_diff(start), now.abs_diff(start));
                self.tweening(easing, length, elapsed, from, read)
            }
        }
    }
}

/// `velocity` with each channel that would coast from `from` past every
/// number as zero: there is no place that far to come to rest.
fn within_reach<C: AsRef<[f32]> + AsMut<[f32]>>(coast: Coast, from: &C, mut velocity: C) -> C {
    for (speed, from) in velocity.as_mut().iter_mut().zip(from.as_ref()) {
        if !coast.rest(*from, *speed).is_finite() {
            *speed = 0.0;
        }
    }
    velocity
}

/// `value`, or `fallback` when it is not a number.
fn number_or(value: f32, fallback: f32) -> f32 {
    if value.is_nan() { fallback } else { value }
}

/// Every channel is a finite number.
fn all_finite<C: AsRef<[f32]>>(channels: &C) -> bool {
    channels.as_ref().iter().all(|channel| channel.is_finite())
}

/// `channels` with each that is not finite as zero: a speed that is not a
/// number is no speed.
fn finite<C: AsMut<[f32]>>(mut channels: C) -> C {
    for channel in channels.as_mut() {
        if !channel.is_finite() {
            *channel = 0.0;
        }
    }
    channels
}

#[cfg(test)]
std::thread_local! {
    static SAMPLES: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// How many times, on this thread, any motion was sampled since this was
/// last asked: for a test of how often a frame reads its motions.
#[cfg(test)]
pub(crate) fn samples() -> usize {
    SAMPLES.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Easing;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn linear(millis: u64) -> Tween {
        Tween::new(ms(millis), Easing::Linear)
    }

    #[test]
    fn a_value_at_rest_stays_put_and_asks_for_no_frames() {
        let motion = Motion::at(7.0);
        assert_eq!(
            motion.sample(ms(5_000)),
            Sample {
                value: 7.0,
                settled: true
            }
        );
        assert_eq!(motion.settles_at(), None);
    }

    #[test]
    fn a_tween_runs_from_the_value_to_the_target_in_its_time() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, linear(200), ms(1_000));
        assert_eq!(motion.sample(ms(1_000)).value, 0.0);
        assert_eq!(motion.sample(ms(1_050)).value, 25.0);
        assert!(!motion.sample(ms(1_199)).settled);
        assert_eq!(
            motion.sample(ms(1_200)),
            Sample {
                value: 100.0,
                settled: true
            }
        );
        assert_eq!(motion.settles_at(), Some(ms(1_200)));
    }

    #[test]
    fn the_same_time_gives_the_same_value_whatever_was_asked_before() {
        let mut motion = Motion::at((0.0, 0.0));
        motion.set_target((300.0, -40.0), Spring::BOUNCY, ms(0));
        let once = motion.sample(ms(137));
        for millis in [900, 3, 500, 136, 138] {
            let _ = motion.sample(ms(millis));
        }
        assert_eq!(motion.sample(ms(137)), once);
    }

    #[test]
    fn toward_changes_course_only_when_the_target_changes() {
        let mut motion = Motion::at(0.0);
        motion.toward(100.0, linear(200), ms(0));
        let halfway = motion.toward(100.0, linear(200), ms(100));
        assert_eq!(halfway.value, 50.0);
        let turned = motion.toward(0.0, linear(200), ms(100));
        assert_eq!(turned.value, 50.0);
        assert_eq!(motion.toward(0.0, linear(200), ms(200)).value, 25.0);
    }

    #[test]
    fn a_retargeted_spring_keeps_its_place_and_its_speed() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, Spring::SMOOTH, ms(0));
        let before = (motion.sample(ms(80)).value, motion.velocity(ms(80))[0]);
        assert!(before.1 > 100.0, "it is moving at {} per second", before.1);
        motion.set_target(-50.0, Spring::SMOOTH, ms(80));
        let after = (motion.sample(ms(80)).value, motion.velocity(ms(80))[0]);
        assert!((after.0 - before.0).abs() < 1e-3);
        assert!((after.1 - before.1).abs() < 1e-2);
        assert!(
            motion.sample(ms(90)).value > after.0,
            "it still coasts forward"
        );
    }

    #[test]
    fn drawing_reads_the_same_values_as_reading_the_speed_too() {
        let over = Spring::SMOOTH.bounce(-0.5).unwrap();
        for spring in [Spring::SMOOTH, Spring::BOUNCY, over] {
            let mut motion = Motion::at((0.0, 10.0, -40.0, 1.0));
            motion.set_target((300.0, 80.0, 12.0, 0.0), spring, ms(0));
            // A change of course mid-flight: each channel carries its own speed.
            motion.set_target((-20.0, 200.0, 12.0, 0.5), spring, ms(90));
            for millis in (90..1_500).step_by(7) {
                let now = ms(millis);
                let drawn = motion.state(now, Read::Value).value;
                let read = motion.state(now, Read::ValueAndSpeed).value;
                assert_eq!(drawn, read, "{spring:?} at {millis} ms");
            }
        }
    }

    #[test]
    fn a_spring_picks_up_the_speed_of_the_tween_it_interrupts() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, linear(200), ms(0));
        motion.set_target(100.0, Spring::SMOOTH, ms(100));
        assert!((motion.velocity(ms(100))[0] - 500.0).abs() < 1.0);
    }

    #[test]
    fn a_spring_lands_exactly_on_its_target() {
        let mut motion = Motion::at((0.0, 10.0));
        motion.set_target((250.0, 10.0), Spring::BOUNCY, ms(0));
        let settle = motion.settles_at().unwrap();
        assert!(
            settle > ms(300) && settle < ms(3_000),
            "settles at {settle:?}"
        );
        assert!(!motion.sample(settle.saturating_sub(ms(1))).settled);
        assert_eq!(
            motion.sample(settle),
            Sample {
                value: (250.0, 10.0),
                settled: true
            }
        );
    }

    #[test]
    fn instant_transitions_and_zero_lengths_do_not_move() {
        let transitions = [
            Transition::Instant,
            linear(0).into(),
            Spring::new(Duration::ZERO).into(),
        ];
        for transition in transitions {
            let mut motion = Motion::at(0.0);
            let sample = motion.toward(100.0, transition, ms(10));
            assert_eq!(
                sample,
                Sample {
                    value: 100.0,
                    settled: true
                },
                "{transition:?}"
            );
            assert_eq!(
                motion.settles_at(),
                Some(ms(10)),
                "{transition:?} rests at once, and ended when it was set"
            );
        }
    }

    #[test]
    fn a_delay_too_long_to_add_holds_the_value_and_does_not_panic() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, Spring::SMOOTH.delay(Duration::MAX), ms(10));
        let sample = motion.sample(ms(1_000));
        assert_eq!(sample.value, 0.0);
        assert!(!sample.settled);
        motion.set_target(100.0, linear(200).delay(Duration::MAX), ms(10));
        assert_eq!(motion.sample(ms(1_000)).value, 0.0);
    }

    #[test]
    fn a_move_smaller_than_the_precision_is_not_a_motion() {
        let mut motion = Motion::at(1.0);
        motion.set_target(1.0 + f32::PRECISION / 2.0, Spring::SMOOTH, ms(0));
        assert_eq!(motion.settles_at(), Some(ms(0)));
        assert!(motion.sample(ms(0)).settled);
    }

    #[test]
    fn a_jump_forgets_the_motion() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, Spring::SMOOTH, ms(0));
        motion.jump_to(40.0);
        assert_eq!(
            motion.sample(ms(1)),
            Sample {
                value: 40.0,
                settled: true
            }
        );
        assert_eq!(motion.target(), 40.0);
    }

    #[test]
    fn a_delayed_tween_holds_still_then_runs_its_time() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, linear(200).delay(ms(50)), ms(1_000));
        assert_eq!(
            motion.sample(ms(1_049)),
            Sample {
                value: 0.0,
                settled: false
            }
        );
        assert_eq!(motion.sample(ms(1_100)).value, 25.0);
        assert_eq!(motion.settles_at(), Some(ms(1_250)));
        assert!(motion.sample(ms(1_250)).settled);
    }

    #[test]
    fn a_delayed_spring_waits_where_it_is_and_starts_from_rest() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, Spring::SMOOTH, ms(0));
        let caught = motion.sample(ms(80)).value;
        motion.set_target(-50.0, Spring::SMOOTH.delay(ms(100)), ms(80));
        // The spring is kept as an offset from its target, so the value it
        // holds is `caught` to within rounding, and the same all through.
        let held = motion.sample(ms(80)).value;
        assert!((held - caught).abs() < 1e-4, "{held} holds {caught}");
        for millis in [80, 120, 179, 180] {
            assert_eq!(motion.sample(ms(millis)).value, held, "at {millis} ms");
            assert!(!motion.sample(ms(millis)).settled, "waiting is not settled");
            assert_eq!(motion.velocity(ms(millis)), [0.0]);
        }
        assert!(motion.sample(ms(200)).value < caught);
        let settle = motion.settles_at().unwrap();
        assert!(settle > ms(180), "settles at {settle:?}, after the delay");
        assert_eq!(motion.sample(settle).value, -50.0);
    }

    #[test]
    fn a_delayed_motion_reads_the_same_in_any_order() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, linear(100).delay(ms(50)), ms(1_000));
        let times = [1_100, 1_049, 1_075, 1_020, 1_100, 1_049];
        let values: Vec<_> = times.iter().map(|&t| motion.sample(ms(t)).value).collect();
        assert_eq!(values, [50.0, 0.0, 25.0, 0.0, 50.0, 0.0]);
    }

    #[test]
    fn a_new_course_during_a_delay_starts_from_the_held_value() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, linear(100), ms(0));
        motion.set_target(-100.0, linear(100).delay(ms(100)), ms(50));
        // Halfway through the wait, a new target with no delay.
        motion.set_target(150.0, linear(100), ms(100));
        assert_eq!(motion.sample(ms(100)).value, 50.0);
        assert_eq!(motion.sample(ms(150)).value, 100.0);
        assert_eq!(motion.sample(ms(200)).value, 150.0);
    }

    #[test]
    fn a_delayed_instant_jumps_when_the_delay_is_over() {
        let mut motion = Motion::at(0.0);
        let late = Transition::Instant.delay(ms(30));
        motion.set_target(1.0, late, ms(0));
        assert_eq!(motion.sample(ms(29)).value, 0.0);
        assert!(!motion.sample(ms(29)).settled);
        assert_eq!(
            motion.sample(ms(30)),
            Sample {
                value: 1.0,
                settled: true
            }
        );
        let mut motion = Motion::at(0.0);
        motion.set_target(1.0, Spring::new(Duration::ZERO).delay(ms(30)), ms(0));
        assert_eq!(motion.sample(ms(29)).value, 0.0);
        assert_eq!(motion.sample(ms(30)).value, 1.0);
    }

    #[test]
    fn staggered_items_each_start_one_step_after_the_one_before() {
        let step = ms(40);
        let mut items = [Motion::at(0.0); 5];
        for (n, item) in (0..).zip(&mut items) {
            item.set_target(100.0, linear(100).delay(step * n), ms(0));
        }
        let traces: Vec<crate::Trace> = items
            .iter()
            .map(|item| crate::Trace::of(item, ms(0), ms(20)))
            .collect();
        let starts: Vec<Duration> = traces
            .iter()
            .map(|trace| {
                trace
                    .rows()
                    .iter()
                    .find(|row| row.values[0] > 0.0)
                    .unwrap()
                    .at
            })
            .collect();
        assert_eq!(starts, [ms(20), ms(60), ms(100), ms(140), ms(180)]);
        assert_eq!(
            traces[2].to_string(),
            "\
ms           value
0            0.000
20           0.000
40           0.000
60           0.000
80           0.000
100         20.000
120         40.000
140         60.000
160         80.000
180        100.000  settled
"
        );
    }

    /// A value that counts how often it is split into channels, and compares
    /// itself first as a [`Color`](crate::Color) does. Its override is a copy
    /// of `Color`'s, so the test with it guards how `toward` asks, not
    /// `Color` itself: the bench's `color, tween, settled` count does that.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Counted(f32);

    std::thread_local! {
        static SPLITS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    }

    impl Animatable for Counted {
        type Channels = [f32; 1];

        fn to_channels(self) -> [f32; 1] {
            SPLITS.with(|splits| splits.set(splits.get() + 1));
            [self.0]
        }

        fn from_channels([value]: [f32; 1]) -> Self {
            Self(value)
        }

        fn is_same_target(self, goal: Self, goal_channels: &[f32; 1]) -> bool {
            self == goal || self.to_channels() == *goal_channels
        }
    }

    fn splits() -> usize {
        SPLITS.with(core::cell::Cell::take)
    }

    /// A value that counts how often it is split into channels, and keeps
    /// the default comparison.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Plain(f32);

    impl Animatable for Plain {
        type Channels = [f32; 1];

        fn to_channels(self) -> [f32; 1] {
            SPLITS.with(|splits| splits.set(splits.get() + 1));
            [self.0]
        }

        fn from_channels([value]: [f32; 1]) -> Self {
            Self(value)
        }
    }

    #[test]
    fn by_default_the_target_it_is_already_going_to_is_split_once() {
        let mut motion = Motion::at(Plain(0.0));
        motion.toward(Plain(100.0), linear(200), ms(0));
        splits();
        for now in [0, 50, 100, 200, 400] {
            motion.toward(Plain(100.0), linear(200), ms(now));
            assert_eq!(splits(), 1, "at {now} ms");
        }
        assert_eq!(motion.sample(ms(100)).value, Plain(50.0));
    }

    #[test]
    fn the_target_it_is_already_going_to_is_not_split_into_channels() {
        let mut motion = Motion::at(Counted(0.0));
        splits();
        motion.toward(Counted(100.0), linear(200), ms(0));
        assert!(splits() > 0, "a new target is split");
        for now in [0, 50, 100, 200, 400] {
            motion.toward(Counted(100.0), linear(200), ms(now));
        }
        assert_eq!(splits(), 0);
        assert_eq!(motion.sample(ms(100)).value, Counted(50.0));
    }

    #[test]
    fn time_before_the_start_reads_as_the_start() {
        let mut motion = Motion::at(0.0);
        motion.set_target(100.0, linear(200), ms(1_000));
        assert_eq!(motion.sample(ms(400)).value, 0.0);
    }

    #[test]
    fn a_target_that_is_not_a_number_leaves_a_settled_motion_settled() {
        let mut motion = Motion::at(0.0);
        let mut ended = crate::SettledOnce::default();
        motion.set_target(1.0, linear(100), ms(0));
        assert!(ended.check(motion.settles_at(), ms(100)));
        for frame in 1..=20 {
            let now = ms(100 + 16 * frame);
            let sample = motion.toward(f32::NAN, linear(100), now);
            assert_eq!(
                sample,
                Sample {
                    value: 1.0,
                    settled: true
                }
            );
            assert_eq!(motion.settles_at(), Some(ms(100)));
            assert!(!ended.check(motion.settles_at(), now));
        }
    }

    #[test]
    fn a_motion_put_at_a_value_that_is_not_finite_is_at_zero() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut motion = Motion::at(bad);
            assert_eq!(
                motion.sample(ms(0)),
                Sample {
                    value: 0.0,
                    settled: true
                }
            );
            motion.set_target(100.0, linear(100), ms(0));
            assert_eq!(motion.sample(ms(50)).value, 50.0);
            assert_eq!(motion.settles_at(), Some(ms(100)));
        }
        let corner = Motion::at((10.0, f32::NAN));
        assert_eq!(
            corner.sample(ms(0)),
            Sample {
                value: (10.0, 0.0),
                settled: true
            }
        );
    }

    #[test]
    fn a_jump_to_a_value_that_is_not_finite_keeps_the_course() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut motion = Motion::at(0.0);
            motion.set_target(100.0, linear(100), ms(0));
            motion.jump_to(bad);
            assert_eq!(motion.target(), 100.0);
            assert_eq!(motion.sample(ms(50)).value, 50.0);
            assert_eq!(
                motion.sample(ms(100)),
                Sample {
                    value: 100.0,
                    settled: true
                }
            );
        }
        let mut corner = Motion::at((0.0, 0.0));
        corner.jump_to((10.0, f32::NAN));
        assert_eq!(corner.target(), (0.0, 0.0));
    }

    #[test]
    fn a_target_that_is_not_finite_keeps_the_course() {
        for target in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut motion = Motion::at(0.0);
            motion.set_target(100.0, linear(200), ms(0));
            motion.set_target(target, Spring::SNAPPY, ms(100));
            assert_eq!(motion.target(), 100.0);
            assert_eq!(motion.sample(ms(150)).value, 75.0);
            assert_eq!(motion.settles_at(), Some(ms(200)));
        }
        let mut corner = Motion::at((0.0, 0.0));
        corner.set_target((10.0, f32::NAN), linear(100), ms(0));
        assert_eq!(
            corner.sample(ms(0)),
            Sample {
                value: (0.0, 0.0),
                settled: true
            }
        );
    }

    #[test]
    fn a_snap_point_that_is_not_finite_is_skipped() {
        for bad in [f32::NAN, -f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut card = Motion::at(0.0);
            card.coast_to_nearest(1_000.0, Coast::QUICK, &[bad, 300.0], ms(0));
            assert_eq!(card.target(), 300.0, "with {bad} among the points");
            card.coast_to_nearest(1_000.0, Coast::QUICK, &[bad], ms(0));
            assert_eq!(card.target(), 100.0, "with only {bad}: it coasts");
        }
    }

    #[test]
    fn a_limit_that_is_not_a_number_is_no_limit() {
        let nan = f32::NAN;
        // Coasting from 0 at 1,000 comes to rest at 100.
        let mut card = Motion::at(0.0);
        card.coast_within(1_000.0, Coast::QUICK, nan, 200.0, ms(0));
        assert_eq!(card.target(), 100.0, "no lower limit, 200 above");
        card.coast_within(1_000.0, Coast::QUICK, 0.0, nan, ms(0));
        assert_eq!(card.target(), 100.0, "0 below, no upper limit");
        card.coast_within(1_000.0, Coast::QUICK, nan, 50.0, ms(0));
        assert_eq!(card.target(), 50.0, "no lower limit, 50 above");
        // The side of a limit beside one that is not a number is its place.
        card.coast_within(1_000.0, Coast::QUICK, 200.0, nan, ms(0));
        assert_eq!(card.target(), 200.0, "200 below, no upper limit");
        card.coast_within(1_000.0, Coast::QUICK, nan, -50.0, ms(0));
        assert_eq!(card.target(), -50.0, "no lower limit, -50 above");
    }

    #[test]
    fn infinite_limits_bound_their_side_in_either_order() {
        let mut card = Motion::at(0.0);
        card.coast_within(1_000.0, Coast::QUICK, f32::INFINITY, 0.0, ms(0));
        assert_eq!(card.target(), 100.0, "within 0 and infinity");
        card.coast_within(1_000.0, Coast::QUICK, 200.0, f32::NEG_INFINITY, ms(0));
        assert_eq!(card.target(), 100.0, "within minus infinity and 200");
        card.coast_within(1_000.0, Coast::QUICK, f32::INFINITY, 200.0, ms(0));
        assert_eq!(card.target(), 200.0, "within 200 and infinity");
    }

    #[test]
    fn a_limit_not_a_number_on_one_channel_leaves_the_others_bounded() {
        let mut card = Motion::at((0.0, 0.0));
        card.coast_within(
            (1_000.0, 1_000.0),
            Coast::QUICK,
            (f32::NAN, 0.0),
            (f32::NAN, 50.0),
            ms(0),
        );
        assert_eq!(card.target(), (100.0, 50.0));
    }

    #[test]
    fn a_snap_point_with_one_channel_not_finite_is_skipped_whole() {
        let mut card = Motion::at((0.0, 0.0));
        card.coast_to_nearest(
            (1_000.0, 1_000.0),
            Coast::QUICK,
            &[(100.0, f32::NAN), (300.0, 300.0)],
            ms(0),
        );
        assert_eq!(card.target(), (300.0, 300.0));
    }

    #[test]
    fn a_speed_that_would_coast_past_every_number_is_no_speed() {
        let slow = Coast::new(Duration::from_secs(10)).expect("a positive time");
        let mut card = Motion::at((0.0, 0.0));
        card.coast((f32::MAX, 1_000.0), slow, ms(0));
        assert_eq!(card.target(), (0.0, 10_000.0));
        assert!(
            card.settles_at()
                .is_some_and(|at| at < Duration::from_secs(600))
        );
        card.coast_within(
            (f32::MAX, 1_000.0),
            slow,
            (0.0, 0.0),
            (f32::NAN, 50.0),
            ms(0),
        );
        assert_eq!(card.target(), (0.0, 50.0));
        let end = card.settles_at().expect("it settles");
        assert_eq!(card.sample(end).value, (0.0, 50.0));
        card.coast_to_nearest((f32::MAX, 0.0), slow, &[(0.0, 50.0)], ms(0));
        assert_eq!(card.target(), (0.0, 50.0));
    }

    #[test]
    fn after_a_target_not_a_number_the_next_target_is_taken() {
        let mut motion = Motion::at(0.0);
        let tween = Tween::new(ms(100), Easing::Linear);
        motion.toward(f32::NAN, tween, ms(0));
        assert_eq!(motion.target(), 0.0);
        motion.toward(10.0, tween, ms(0));
        assert_eq!(motion.target(), 10.0);
        assert_eq!(motion.sample(ms(50)).value, 5.0);
    }

    type Four = (f32, f32, f32, f32);

    /// Holds `motion` to `want`, the place and the speed each frame should
    /// have, to the bit, for `frames` frames 16 ms apart from `from`, while it
    /// moves; once settled, it must be on its target. A difference names the
    /// first frame and channel that differ, and both values.
    fn same_bits(
        name: &str,
        motion: &Motion<Four>,
        from: u64,
        frames: u64,
        want: impl Fn(Duration, usize) -> (f32, f32),
    ) {
        let mut moving = 0;
        for frame in 0..frames {
            let now = ms(from + frame * 16);
            let sample = motion.sample(now);
            let (a, b, c, d) = sample.value;
            if sample.settled {
                assert_eq!(sample.value, motion.target(), "{name} at {now:?}");
                continue;
            }
            moving += 1;
            let speeds = motion.velocity(now);
            for (channel, (place, speed)) in [a, b, c, d].into_iter().zip(speeds).enumerate() {
                let (place_wanted, speed_wanted) = want(now, channel);
                assert_eq!(
                    (place.to_bits(), speed.to_bits()),
                    (place_wanted.to_bits(), speed_wanted.to_bits()),
                    "{name} at {now:?}, channel {channel}: place {place} and speed {speed}, \
                     not {place_wanted} and {speed_wanted}"
                );
            }
        }
        assert!(moving > 20, "{name} moved for {moving} frames only");
    }

    fn channels(value: Four) -> [f32; 4] {
        [value.0, value.1, value.2, value.3]
    }

    #[test]
    fn every_kind_of_spring_gives_the_values_of_its_unfolded_closed_form() {
        // The spring keeps its shape and a coefficient from the change of
        // course: that must not move a single bit from working each frame out
        // from the spring alone, on whatever machine the test runs.
        let over = Spring::SMOOTH.bounce(-0.5).unwrap();
        let springs = [
            ("critical", Spring::SNAPPY),
            ("bouncy", Spring::BOUNCY),
            ("over-damped", over),
        ];
        let (first, then) = ((300.0, 80.0, 12.0, 0.0), (-40.0, 200.0, 12.0, 0.5));
        for (name, spring) in springs {
            let mut motion = Motion::at((0.0, 0.0, 0.0, 1.0));
            motion.set_target(first, spring, ms(0));
            // Change course mid-way, so each channel is released with a speed.
            motion.set_target(then, spring, ms(96));
            let released = |channel: usize| {
                let (from, to) = (
                    channels((0.0, 0.0, 0.0, 1.0))[channel],
                    channels(first)[channel],
                );
                let (left, speed) = spring.unfolded(ms(96).as_secs_f32(), from - to, 0.0);
                (to + left - channels(then)[channel], speed)
            };
            same_bits(name, &motion, 96, 80, |now, channel| {
                let (offset, speed) = released(channel);
                let seconds = now.saturating_sub(ms(96)).as_secs_f32();
                let (left, moving) = spring.unfolded(seconds, offset, speed);
                (channels(then)[channel] + left, moving)
            });
        }
    }

    #[test]
    fn a_coast_gives_the_values_of_its_closed_form() {
        let speeds = (3000.0, -2000.0, 1000.0, 0.5);
        let mut motion = Motion::at((0.0, 0.0, 0.0, 0.0));
        motion.coast(speeds, Coast::SLOW, ms(0));
        let rest = channels(motion.target());
        same_bits("coast", &motion, 0, 120, |now, channel| {
            let (rate, speed) = (Coast::SLOW.rate, channels(speeds)[channel]);
            let decay = (-rate * now.as_secs_f32()).exp();
            (rest[channel] - speed / rate * decay, speed * decay)
        });
    }

    /// `actual` is `want` to within what another machine's `exp` could move.
    fn near(actual: f32, want: f32, at: u64) {
        assert!(
            (actual - want).abs() < 1e-3,
            "{actual} at {at} ms, not {want}"
        );
    }

    #[test]
    fn a_new_course_while_a_spring_waits_starts_from_rest() {
        // A delayed spring holds the value still, so a spring that takes over
        // during the delay starts from that value at rest, not with the speed
        // of the coast the delayed one was set during.
        let mut motion = Motion::at(0.0);
        motion.coast(1_000.0, Coast::QUICK, ms(0));
        motion.set_target(0.0, Spring::SMOOTH.delay(ms(100)), ms(50));
        let held = motion.sample(ms(80)).value;
        motion.set_target(50.0, Spring::SMOOTH, ms(80));
        assert_eq!(motion.sample(ms(80)).value, held);
        assert_eq!(motion.velocity(ms(80)), [0.0]);
        // With the coast's 606.5 per second it was at 47.180, 52.057 and
        // 56.385, past its target of 50.
        for (at, want) in [(80, 39.347), (96, 39.632), (112, 40.316), (200, 45.334)] {
            near(motion.sample(ms(at)).value, want, at);
        }
        let settle = motion.settles_at().unwrap();
        assert!(
            settle > ms(820) && settle < ms(840),
            "settles at {settle:?}"
        );
        assert_eq!(motion.sample(settle).value, 50.0);
    }

    #[test]
    fn a_spring_set_during_a_coast_waits_and_starts_from_rest() {
        // A coast's own speed was there to be kept, and is not: the spring
        // waits with no speed, starts from rest when its delay ends, and
        // heads for its target from there.
        let mut motion = Motion::at(0.0);
        motion.coast(1_000.0, Coast::QUICK, ms(0));
        motion.set_target(0.0, Spring::SMOOTH.delay(ms(100)), ms(50));
        let held = motion.sample(ms(50)).value;
        for millis in [50, 100, 149, 150] {
            assert_eq!(motion.sample(ms(millis)).value, held, "at {millis} ms");
            assert_eq!(motion.velocity(ms(millis)), [0.0], "at {millis} ms");
        }
        // With the coast's 606.5 per second it went away from its target
        // first: 45.842 at 166 ms and 45.857 at 200 ms.
        for (at, want) in [(150, 39.347), (166, 38.294), (200, 32.030), (300, 12.516)] {
            near(motion.sample(ms(at)).value, want, at);
        }
        assert!(motion.velocity(ms(166))[0] < 0.0, "it heads for its target");
    }
}
