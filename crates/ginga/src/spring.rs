use core::{f32::consts::TAU, fmt, time::Duration};

/// Springs within this distance of a damping ratio of one use the critical form.
const CRITICAL_BAND: f32 = 1e-3;
/// No spring is asked to settle later than this many seconds.
const LONGEST_SETTLE: f32 = 60.0;

/// A spring: motion that keeps its speed when its target changes.
///
/// Start from a preset. Build your own with [`Spring::new`] and [`Spring::bounce`].
///
/// ```
/// use std::time::Duration;
/// use ginga::Spring;
///
/// let quick = Spring::SNAPPY;
/// let playful = Spring::new(Duration::from_millis(400)).bounce(0.3)?;
/// # let _ = (quick, playful);
/// # Ok::<(), ginga::SpringError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// The natural frequency, in radians per second.
    omega: f32,
    /// The damping ratio: one does not overshoot, less than one does.
    zeta: f32,
    /// How long after the target is set the spring is released.
    pub(crate) delay: Duration,
}

/// Why a [`Spring`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpringError {
    /// The bounce is not a number strictly between `-1.0` and `1.0`.
    BounceOutOfRange(f32),
    /// A stiffness, damping and mass that make no spring: each must be
    /// finite and more than zero, and together they must make a spring the
    /// closed form can compute, not one that rings or dies out too fast or
    /// too slowly for an `f32`.
    NotASpring {
        /// The stiffness given.
        stiffness: f32,
        /// The damping given.
        damping: f32,
        /// The mass given.
        mass: f32,
    },
}

impl fmt::Display for SpringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BounceOutOfRange(bounce) => write!(
                f,
                "spring bounce must be more than -1.0 and less than 1.0, got {bounce}; \
                 use 0.0 for no overshoot and about 0.3 for a playful one"
            ),
            Self::NotASpring {
                stiffness,
                damping,
                mass,
            } if each_given(*stiffness, *damping, *mass) => write!(
                f,
                "stiffness {stiffness}, damping {damping} and mass {mass} make a spring too fast, \
                 too slow or too damped to compute; scale them toward stiffness 100.0, \
                 damping 10.0 and mass 1.0 (stiffness / mass sets the pace, and \
                 damping / (2 * sqrt(stiffness * mass)) the damping ratio)"
            ),
            Self::NotASpring {
                stiffness,
                damping,
                mass,
            } => write!(
                f,
                "no spring has stiffness {stiffness}, damping {damping} and mass {mass}; \
                 each must be finite and more than zero (with no damping a spring never stops), \
                 such as stiffness 100.0, damping 10.0 and mass 1.0"
            ),
        }
    }
}

impl core::error::Error for SpringError {}

/// Each of a stiffness, a damping and a mass is finite and more than zero.
fn each_given(stiffness: f32, damping: f32, mass: f32) -> bool {
    [stiffness, damping, mass]
        .iter()
        .all(|value| value.is_finite() && *value > 0.0)
}

impl Spring {
    /// Arrives in about 0.4 s without overshoot. For panels and surfaces.
    pub const SMOOTH: Self = Self::from_secs(0.4, 1.0);
    /// Arrives in about 0.25 s without overshoot. For what follows the pointer or a selection.
    pub const SNAPPY: Self = Self::from_secs(0.25, 1.0);
    /// Passes its target a little and comes back. For what has room to overshoot.
    pub const BOUNCY: Self = Self::from_secs(0.4, 0.7);

    const fn from_secs(response: f32, zeta: f32) -> Self {
        Self {
            omega: TAU / response,
            zeta,
            delay: Duration::ZERO,
        }
    }

    /// A spring that does not overshoot and feels about `response` long.
    ///
    /// `response` is the pace of the motion, not the moment it stops: the last
    /// fraction of the distance keeps settling a little after it. A zero
    /// `response` moves the value at once.
    #[must_use]
    pub fn new(response: Duration) -> Self {
        Self::from_secs(response.as_secs_f32(), 1.0)
    }

    /// Sets how far the spring passes its target: `0.0` not at all, `0.3` playfully.
    /// A negative bounce makes the arrival slower and flatter.
    ///
    /// # Errors
    ///
    /// [`SpringError::BounceOutOfRange`] when `bounce` is not strictly between
    /// `-1.0` and `1.0`: at `1.0` a spring would never stop.
    pub fn bounce(self, bounce: f32) -> Result<Self, SpringError> {
        if !(bounce > -1.0 && bounce < 1.0) {
            return Err(SpringError::BounceOutOfRange(bounce));
        }
        let zeta = if bounce >= 0.0 {
            1.0 - bounce
        } else {
            1.0 / (1.0 + bounce)
        };
        Ok(Self { zeta, ..self })
    }

    /// A spring given as a stiffness, a damping and a mass, the way Motion,
    /// react-spring (tension, friction and mass), `SwiftUI`'s
    /// `interpolatingSpring` and physics give it. It is the same spring as a
    /// response and a bounce, and costs the same: the response is
    /// `2π·√(mass / stiffness)`, and the damping ratio
    /// `damping / (2·√(stiffness·mass))` is `1 − bounce` up to one and
    /// `1 / (1 + bounce)` past it.
    ///
    /// The order is Motion's and react-spring's: `SwiftUI` names mass first.
    /// A damping far below `2·√(stiffness·mass)` rings for long, and a
    /// spring still ringing a minute after it was released is put on its
    /// target there, as any spring is.
    ///
    /// ```
    /// use std::time::Duration;
    /// use ginga::{Motion, Spring};
    ///
    /// let ms = Duration::from_millis;
    /// // Motion's default spring: a ratio of 0.5, so a bounce of 0.5.
    /// let spring = Spring::physical(100.0, 10.0, 1.0)?;
    /// let mut x = Motion::at(0.0);
    /// x.set_target(100.0, spring, ms(0));
    /// assert!(x.sample(ms(300)).value > 100.0); // past its target
    /// # Ok::<(), ginga::SpringError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`SpringError::NotASpring`] when a value is not finite or not more
    /// than zero, or when together they make a spring too fast, too slow or
    /// too damped to compute.
    pub fn physical(stiffness: f32, damping: f32, mass: f32) -> Result<Self, SpringError> {
        let positive = |value: f32| value.is_finite() && value > 0.0;
        let omega = (stiffness / mass).sqrt();
        // The roots apart, so their product does not overflow first.
        let zeta = 0.5 * damping / (stiffness.sqrt() * mass.sqrt());
        // How fast it rings and how fast it dies out must both be numbers
        // the closed form can compute with: neither zero nor infinite.
        let computable = positive(omega)
            && positive(zeta)
            && positive(omega * zeta)
            && (zeta * zeta).is_finite();
        if each_given(stiffness, damping, mass) && computable {
            Ok(Self {
                omega,
                zeta,
                delay: Duration::ZERO,
            })
        } else {
            Err(SpringError::NotASpring {
                stiffness,
                damping,
                mass,
            })
        }
    }

    /// The same spring, released `delay` after the target is set. Until then
    /// the value holds still where it was, and the spring starts from rest.
    ///
    /// ```
    /// use std::time::Duration;
    /// use ginga::{Motion, Spring};
    ///
    /// let ms = Duration::from_millis;
    /// let mut motion = Motion::at(0.0);
    /// motion.set_target(100.0, Spring::SNAPPY.delay(ms(80)), ms(0));
    /// assert_eq!(motion.sample(ms(79)).value, 0.0);
    /// assert!(motion.sample(ms(100)).value > 0.0);
    /// ```
    #[must_use]
    pub const fn delay(self, delay: Duration) -> Self {
        Self { delay, ..self }
    }

    /// The distance to the target and the velocity `seconds` after a channel
    /// was released `offset` away from it at `velocity`, worked out as a frame
    /// did before a motion kept the spring's shape: every constant from the
    /// spring, every time. Tests hold a motion to it, bit for bit, on the
    /// machine they run on.
    #[cfg(test)]
    pub(crate) fn unfolded(self, seconds: f32, offset: f32, velocity: f32) -> (f32, f32) {
        let (w, z, t) = (self.omega, self.zeta, seconds);
        if (z - 1.0).abs() < CRITICAL_BAND {
            let decay = (-w * t).exp();
            let b = velocity + w * offset;
            let reach = offset + b * t;
            (reach * decay, (b - w * reach) * decay)
        } else if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let (sin, cos) = (wd * t).sin_cos();
            let zw = z * w;
            let decay = (-z * w * t).exp();
            let b = (velocity + zw * offset) / wd;
            (
                decay * (offset * cos + b * sin),
                decay * ((b * wd - zw * offset) * cos - (offset * wd + zw * b) * sin),
            )
        } else {
            let root = w * (z * z - 1.0).sqrt();
            let (slow, fast) = overdamped_roots(w, z, root);
            let (slow_decay, fast_decay) = ((slow * t).exp(), (fast * t).exp());
            let c1 = (velocity - fast * offset) / (slow - fast);
            let c2 = offset - c1;
            (
                c1 * slow_decay + c2 * fast_decay,
                c1 * slow * slow_decay + c2 * fast * fast_decay,
            )
        }
    }

    pub(crate) fn is_instant(self) -> bool {
        !self.omega.is_finite()
    }

    /// What of the spring's closed form depends on the spring alone, worked
    /// out once when a target is set: its `sqrt` is not paid again each frame.
    pub(crate) fn shape(self) -> Shape {
        let (w, z) = (self.omega, self.zeta);
        if (z - 1.0).abs() < CRITICAL_BAND {
            Shape::Critical { w }
        } else if z < 1.0 {
            Shape::Under {
                zw: z * w,
                wd: w * (1.0 - z * z).sqrt(),
            }
        } else {
            let root = w * (z * z - 1.0).sqrt();
            let (slow, fast) = overdamped_roots(w, z, root);
            Shape::Over { slow, fast }
        }
    }
}

/// The two rates an overdamped spring dies out at. The slow one is
/// `-w / (z + sqrt(z² - 1))`, the same as `-z·w + root` but without
/// subtracting two numbers that are nearly equal: for a large damping ratio
/// that difference rounds to zero in an `f32`, and the spring would never move.
fn overdamped_roots(w: f32, z: f32, root: f32) -> (f32, f32) {
    let fast = -z * w - root;
    let slow = -w / (z + (z * z - 1.0).sqrt());
    (slow, fast)
}

/// A spring's constants: how fast it turns, rings and dies out. They hang on
/// the spring alone, so a motion keeps them from the change of course on.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Shape {
    Critical { w: f32 },
    Under { zw: f32, wd: f32 },
    Over { slow: f32, fast: f32 },
}

impl Shape {
    /// The one number a channel released `offset` away from its target at
    /// `velocity` adds to the shape. It hangs on the release alone, so it is
    /// worked out once, and [`Phase::left`] and [`Phase::apply`] take it.
    pub(crate) fn coefficient(self, offset: f32, velocity: f32) -> f32 {
        match self {
            Self::Critical { w } => velocity + w * offset,
            Self::Under { zw, wd } => (velocity + zw * offset) / wd,
            Self::Over { slow, fast } => (velocity - fast * offset) / (slow - fast),
        }
    }

    /// Seconds until a channel released `offset` away from its target, with
    /// the `coefficient` of that release, stays within `precision` of it.
    /// Never too early. It reads the same constants a frame does, so a spring
    /// says it has settled from the closed form that moves it.
    pub(crate) fn settle_secs(self, offset: f32, coefficient: f32, precision: f32) -> f32 {
        let after = |amplitude: f32, rate: f32| (amplitude / precision).max(1.0).ln() / rate;
        let seconds = match self {
            Self::Critical { w } => {
                let (a, b) = (offset.abs(), coefficient.abs());
                (0..4).fold(1.0 / w, |t, _| after(a + b * t, w))
            }
            Self::Under { zw, .. } => after(offset.hypot(coefficient), zw),
            Self::Over { slow, .. } => {
                after(coefficient.abs() + (offset - coefficient).abs(), -slow)
            }
        };
        if seconds.is_finite() {
            seconds.min(LONGEST_SETTLE)
        } else {
            LONGEST_SETTLE
        }
    }

    /// The spring `seconds` after it was released. The costly math happens
    /// once here, whatever the number of channels: an `exp`, and a `sin_cos`
    /// when it rings.
    pub(crate) fn phase(self, seconds: f32) -> Phase {
        let t = seconds;
        match self {
            Self::Critical { w } => Phase::Critical {
                w,
                t,
                decay: (-w * t).exp(),
            },
            Self::Under { zw, wd } => {
                let (sin, cos) = (wd * t).sin_cos();
                Phase::Under {
                    zw,
                    wd,
                    decay: (-zw * t).exp(),
                    sin,
                    cos,
                }
            }
            Self::Over { slow, fast } => Phase::Over {
                slow,
                fast,
                slow_decay: (slow * t).exp(),
                fast_decay: (fast * t).exp(),
            },
        }
    }
}

/// A spring at one instant, ready to be applied to any number of channels.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Phase {
    Critical {
        w: f32,
        t: f32,
        decay: f32,
    },
    Under {
        zw: f32,
        wd: f32,
        decay: f32,
        sin: f32,
        cos: f32,
    },
    Over {
        slow: f32,
        fast: f32,
        slow_decay: f32,
        fast_decay: f32,
    },
}

impl Phase {
    /// The distance to the target of a channel released `offset` away from
    /// its target, with the [`Shape::coefficient`] of its release. The first
    /// half of [`Phase::apply`], for a frame that only draws: the velocity
    /// costs as much again.
    ///
    /// It repeats `apply`'s arithmetic, operation for operation, so the two
    /// agree to the bit; a test checks it. Sharing the code through a helper
    /// cost a four-channel frame 252 instructions against 165 (valgrind), so
    /// the copy stays: change both together.
    pub(crate) fn left(&self, offset: f32, coefficient: f32) -> f32 {
        match *self {
            Self::Critical { t, decay, .. } => (offset + coefficient * t) * decay,
            Self::Under {
                decay, sin, cos, ..
            } => decay * (offset * cos + coefficient * sin),
            Self::Over {
                slow_decay,
                fast_decay,
                ..
            } => coefficient * slow_decay + (offset - coefficient) * fast_decay,
        }
    }

    /// The distance to the target and the velocity of a channel released
    /// `offset` away from its target, with the [`Shape::coefficient`] of its
    /// release.
    pub(crate) fn apply(&self, offset: f32, coefficient: f32) -> (f32, f32) {
        match *self {
            Self::Critical { w, t, decay } => {
                let b = coefficient;
                let reach = offset + b * t;
                (reach * decay, (b - w * reach) * decay)
            }
            Self::Under {
                zw,
                wd,
                decay,
                sin,
                cos,
            } => {
                let b = coefficient;
                (
                    decay * (offset * cos + b * sin),
                    decay * ((b * wd - zw * offset) * cos - (offset * wd + zw * b) * sin),
                )
            }
            Self::Over {
                slow,
                fast,
                slow_decay,
                fast_decay,
            } => {
                let c1 = coefficient;
                let c2 = offset - c1;
                (
                    c1 * slow_decay + c2 * fast_decay,
                    c1 * slow * slow_decay + c2 * fast * fast_decay,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(spring: Spring, seconds: f32) -> (f32, f32) {
        released(spring, seconds, -100.0, 0.0)
    }

    /// The distance and the velocity `seconds` after a channel was released
    /// `offset` away from its target at `velocity`.
    fn released(spring: Spring, seconds: f32, offset: f32, velocity: f32) -> (f32, f32) {
        let shape = spring.shape();
        shape
            .phase(seconds)
            .apply(offset, shape.coefficient(offset, velocity))
    }

    fn settle_secs(spring: Spring, offset: f32, velocity: f32, precision: f32) -> f32 {
        let shape = spring.shape();
        shape.settle_secs(offset, shape.coefficient(offset, velocity), precision)
    }

    fn over() -> Spring {
        Spring::SMOOTH.bounce(-0.5).unwrap()
    }

    #[test]
    fn a_spring_physical_moves_as_the_same_response_and_bounce() {
        // (stiffness, damping, mass) and the response in seconds and bounce they make.
        let cases = [
            ((100.0, 10.0, 1.0), (TAU / 10.0, 0.5)),  // a ratio of 0.5
            ((400.0, 40.0, 1.0), (TAU / 20.0, 0.0)),  // critical
            ((100.0, 40.0, 1.0), (TAU / 10.0, -0.5)), // a ratio of 2
            ((200.0, 20.0, 2.0), (TAU / 10.0, 0.5)),  // a heavier mass, the same spring
        ];
        for ((stiffness, damping, mass), (response, bounce)) in cases {
            let given = Spring::physical(stiffness, damping, mass).unwrap();
            let same = Spring::new(Duration::from_secs_f32(response))
                .bounce(bounce)
                .unwrap();
            for step in 0..60 {
                let seconds = step as f32 / 40.0;
                let (a, b) = (at(given, seconds), at(same, seconds));
                assert!(
                    (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-2,
                    "{stiffness}, {damping}, {mass} at {seconds} s: {a:?} against {b:?}"
                );
            }
        }
    }

    #[test]
    fn values_that_make_no_spring_do_not_build() {
        let not = [
            (0.0, 10.0, 1.0),
            (-100.0, 10.0, 1.0),
            (100.0, 0.0, 1.0), // no damping: it would never stop
            (100.0, -10.0, 1.0),
            (100.0, 10.0, 0.0),
            (f32::NAN, 10.0, 1.0),
            (100.0, f32::INFINITY, 1.0),
            (-100.0, 10.0, -1.0), // the ratio of two negatives is a number
        ];
        for (stiffness, damping, mass) in not {
            let error = Spring::physical(stiffness, damping, mass).unwrap_err();
            assert!(matches!(error, SpringError::NotASpring { .. }), "{error:?}");
            let message = error.to_string();
            assert!(
                message.contains("each must be finite and more than zero"),
                "{message}"
            );
        }
    }

    #[test]
    fn values_that_together_cannot_be_computed_do_not_build() {
        let not = [
            (1e38, 10.0, 1e-38),  // rings too fast
            (1e20, 1e38, 1e-18),  // dies out too fast
            (1.0, 1e20, 1.0),     // damped past what an f32 squares
            (1e-25, 1e-38, 1e10), // never dies out in an f32
        ];
        for (stiffness, damping, mass) in not {
            let message = Spring::physical(stiffness, damping, mass)
                .unwrap_err()
                .to_string();
            assert!(
                message.contains("too fast, too slow or too damped"),
                "{message}"
            );
            assert!(
                message.contains("scale them toward stiffness 100.0"),
                "{message}"
            );
        }
    }

    #[test]
    fn a_heavily_damped_spring_creeps_and_settles_in_its_own_time() {
        // stiffness / damping = 1 s: it covers 1 - 1/e of the way in about a second.
        let spring = Spring::physical(100.0, 100.0, 1e-6).unwrap();
        let mut motion = crate::Motion::at(0.0);
        motion.set_target(100.0, spring, Duration::ZERO);
        let at_one = motion.sample(Duration::from_secs(1)).value;
        assert!((at_one - 63.2).abs() < 0.5, "at 1 s: {at_one}");
        // Within a thousandth of 100 after ln(100 / 0.001) time constants,
        // not at the 60 s cap.
        let settles = motion.settles_at().unwrap().as_secs_f32();
        assert!((settles - 11.5).abs() < 0.1, "settles at {settles} s");
    }

    #[test]
    fn large_values_that_make_an_ordinary_spring_build() {
        let plain = Spring::physical(1.0, 2.0, 1.0).unwrap();
        for spring in [
            Spring::physical(1e20, 2e20, 1e20),
            Spring::physical(1e-25, 2e-25, 1e-25),
        ] {
            let spring = spring.unwrap();
            for seconds in [0.1, 0.5, 2.0] {
                let (got, want) = (at(spring, seconds), at(plain, seconds));
                assert!(
                    (got.0 - want.0).abs() < 1e-3,
                    "{spring:?} at {seconds}: {got:?}"
                );
            }
        }
    }

    #[test]
    fn every_kind_of_spring_starts_where_it_was_released() {
        for spring in [Spring::SMOOTH, Spring::BOUNCY, over()] {
            let (offset, velocity) = released(spring, 0.0, -100.0, 30.0);
            assert!((offset + 100.0).abs() < 1e-3, "{spring:?}");
            assert!((velocity - 30.0).abs() < 1e-2, "{spring:?}");
        }
    }

    #[test]
    fn a_spring_without_bounce_never_passes_its_target() {
        for spring in [Spring::SMOOTH, Spring::SNAPPY, over()] {
            for step in 0..400 {
                let (offset, _) = at(spring, step as f32 / 200.0);
                assert!(
                    offset <= 1e-4,
                    "{spring:?} passed its target at step {step}"
                );
            }
        }
    }

    #[test]
    fn a_bouncy_spring_passes_its_target_and_comes_back() {
        let furthest = (0..400)
            .map(|step| at(Spring::BOUNCY, step as f32 / 200.0).0)
            .fold(f32::MIN, f32::max);
        assert!(furthest > 1.0, "it overshoots by {furthest}");
        assert!(at(Spring::BOUNCY, 2.0).0.abs() < 0.01);
    }

    #[test]
    fn the_distance_alone_is_the_distance_with_the_velocity() {
        for spring in [Spring::SMOOTH, Spring::BOUNCY, over()] {
            for seconds in [0.0, 0.05, 0.1, 0.2, 0.7] {
                let shape = spring.shape();
                let phase = shape.phase(seconds);
                for (offset, velocity) in [(-100.0, 0.0), (0.0, 900.0), (40.0, -2000.0)] {
                    let coefficient = shape.coefficient(offset, velocity);
                    assert_eq!(
                        phase.left(offset, coefficient),
                        phase.apply(offset, coefficient).0,
                        "{spring:?} at {seconds}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_velocity_is_the_slope_of_the_position() {
        const STEP: f32 = 1e-3;
        for spring in [Spring::SMOOTH, Spring::BOUNCY, over()] {
            for seconds in [0.05, 0.1, 0.2] {
                let (before, _) = at(spring, seconds - STEP);
                let (after, _) = at(spring, seconds + STEP);
                let (_, velocity) = at(spring, seconds);
                let slope = (after - before) / (2.0 * STEP);
                assert!(
                    (velocity - slope).abs() < slope.abs() * 0.02 + 0.5,
                    "{spring:?} at {seconds}: {velocity} against {slope}"
                );
            }
        }
    }

    #[test]
    fn a_spring_has_settled_by_the_time_it_says() {
        for spring in [Spring::SMOOTH, Spring::SNAPPY, Spring::BOUNCY, over()] {
            for (offset, velocity) in [(-100.0, 0.0), (0.0, 900.0), (40.0, -2000.0)] {
                let settle = settle_secs(spring, offset, velocity, 0.1);
                assert!(settle < 10.0, "{spring:?} takes {settle}s");
                for step in 0..200 {
                    let later = settle + step as f32 / 100.0;
                    let (left, _) = released(spring, later, offset, velocity);
                    assert!(
                        left.abs() <= 0.1 + 1e-3,
                        "{spring:?}: {left} left at {later}s"
                    );
                }
            }
        }
    }

    #[test]
    fn a_spring_at_rest_on_its_target_needs_no_time() {
        assert_eq!(settle_secs(Spring::SMOOTH, 0.0, 0.0, 0.1), 0.0);
        assert_eq!(settle_secs(Spring::BOUNCY, 0.01, 0.0, 0.1), 0.0);
    }

    #[test]
    fn a_bounce_out_of_range_says_what_to_use() {
        for bounce in [1.0, -1.0, 1.5, f32::NAN] {
            let error = Spring::SMOOTH.bounce(bounce).unwrap_err();
            assert!(error.to_string().contains("use 0.0 for no overshoot"));
        }
        assert!(Spring::SMOOTH.bounce(0.3).is_ok());
    }

    #[test]
    fn a_zero_response_is_instant() {
        assert!(Spring::new(Duration::ZERO).is_instant());
        assert!(!Spring::new(Duration::from_millis(1)).is_instant());
    }
}
