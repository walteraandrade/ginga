use core::fmt::Debug;

/// A value the engine can move: a small, fixed set of `f32` channels.
///
/// The engine moves each channel on its own and keeps a velocity for each, so
/// a spring retargeted mid-flight keeps its momentum on every channel.
///
/// ```
/// use ginga::Animatable;
///
/// #[derive(Clone, Copy)]
/// struct Size {
///     width: f32,
///     height: f32,
/// }
///
/// impl Animatable for Size {
///     type Channels = [f32; 2];
///
///     fn to_channels(self) -> [f32; 2] {
///         [self.width, self.height]
///     }
///
///     fn from_channels([width, height]: [f32; 2]) -> Self {
///         Self { width, height }
///     }
/// }
/// ```
pub trait Animatable: Copy {
    /// The value as numbers, normally `[f32; N]`.
    type Channels: Copy + Debug + Default + PartialEq + AsRef<[f32]> + AsMut<[f32]>;

    /// How close to its target a channel must be for the motion to stop.
    ///
    /// It is in the value's own units. The default suits values in `0.0..=1.0`;
    /// a value in pixels stops sooner, and asks for fewer frames, with `0.1`.
    ///
    /// It must be a finite number more than zero. Any other does not build:
    /// at zero a motion would never come close enough to stop, and below
    /// zero it would stop before it moved. The check is made where a motion
    /// of the type is first built, so `cargo build` and `cargo test` report
    /// it, and `cargo check` does not.
    ///
    /// ```compile_fail,E0080
    /// use ginga::{Animatable, Motion};
    ///
    /// #[derive(Clone, Copy)]
    /// struct Exact(f32);
    ///
    /// impl Animatable for Exact {
    ///     type Channels = [f32; 1];
    ///     const PRECISION: f32 = 0.0; // never close enough to stop
    ///
    ///     fn to_channels(self) -> [f32; 1] {
    ///         [self.0]
    ///     }
    ///
    ///     fn from_channels([value]: [f32; 1]) -> Self {
    ///         Self(value)
    ///     }
    /// }
    ///
    /// let _ = Motion::at(Exact(0.0)); // error: PRECISION must be more than zero
    /// ```
    const PRECISION: f32 = 0.001;

    /// Splits the value into its channels.
    fn to_channels(self) -> Self::Channels;

    /// Builds the value back from its channels.
    fn from_channels(channels: Self::Channels) -> Self;

    /// Whether `self`, given as a target, is the target `goal` already is,
    /// with `goal_channels` its channels: a motion changes course only when
    /// it is not. It answers `true` exactly when `self`'s channels equal
    /// `goal_channels`: a cheaper check can only short-cut the `true` case,
    /// and a `false` for equal channels would restart a motion on its way,
    /// as a `true` for others would keep it on its old target.
    ///
    /// Not part of the API: a type whose own comparison is cheaper than its
    /// channels, as a [`Color`](crate::Color)'s is, answers with it first.
    #[doc(hidden)]
    #[must_use]
    #[inline]
    fn is_same_target(self, _goal: Self, goal_channels: &Self::Channels) -> bool {
        self.to_channels() == *goal_channels
    }
}

impl Animatable for f32 {
    type Channels = [f32; 1];

    fn to_channels(self) -> [f32; 1] {
        [self]
    }

    fn from_channels([value]: [f32; 1]) -> Self {
        value
    }
}

impl Animatable for (f32, f32) {
    type Channels = [f32; 2];

    fn to_channels(self) -> [f32; 2] {
        [self.0, self.1]
    }

    fn from_channels([a, b]: [f32; 2]) -> Self {
        (a, b)
    }
}

impl Animatable for (f32, f32, f32) {
    type Channels = [f32; 3];

    fn to_channels(self) -> [f32; 3] {
        [self.0, self.1, self.2]
    }

    fn from_channels([a, b, c]: [f32; 3]) -> Self {
        (a, b, c)
    }
}

impl Animatable for (f32, f32, f32, f32) {
    type Channels = [f32; 4];

    fn to_channels(self) -> [f32; 4] {
        [self.0, self.1, self.2, self.3]
    }

    fn from_channels([a, b, c, d]: [f32; 4]) -> Self {
        (a, b, c, d)
    }
}

impl<const N: usize> Animatable for [f32; N]
where
    [f32; N]: Default,
{
    type Channels = [f32; N];

    fn to_channels(self) -> [f32; N] {
        self
    }

    fn from_channels(channels: [f32; N]) -> Self {
        channels
    }
}

/// The built-in types build a motion, and a precision below zero, infinite
/// or not a number does not.
///
/// ```
/// use ginga::{Color, Motion};
///
/// let _ = Motion::at(0.0);
/// let _ = Motion::at((0.0, 0.0));
/// let _ = Motion::at((0.0, 0.0, 0.0));
/// let _ = Motion::at((0.0, 0.0, 0.0, 0.0));
/// let _ = Motion::at([0.0; 5]);
/// let _ = Motion::at(Color::hex(0x00_00_00));
/// ```
///
/// ```compile_fail,E0080
/// # use ginga::{Animatable, Motion};
/// # #[derive(Clone, Copy)]
/// # struct Bad(f32);
/// # impl Animatable for Bad {
/// #     type Channels = [f32; 1];
/// const PRECISION: f32 = -1.0;
/// #     fn to_channels(self) -> [f32; 1] { [self.0] }
/// #     fn from_channels([value]: [f32; 1]) -> Self { Self(value) }
/// # }
/// # let _ = Motion::at(Bad(0.0));
/// ```
///
/// ```compile_fail,E0080
/// # use ginga::{Animatable, Motion};
/// # #[derive(Clone, Copy)]
/// # struct Bad(f32);
/// # impl Animatable for Bad {
/// #     type Channels = [f32; 1];
/// const PRECISION: f32 = f32::INFINITY;
/// #     fn to_channels(self) -> [f32; 1] { [self.0] }
/// #     fn from_channels([value]: [f32; 1]) -> Self { Self(value) }
/// # }
/// # let _ = Motion::at(Bad(0.0));
/// ```
///
/// ```compile_fail,E0080
/// # use ginga::{Animatable, Motion};
/// # #[derive(Clone, Copy)]
/// # struct Bad(f32);
/// # impl Animatable for Bad {
/// #     type Channels = [f32; 1];
/// const PRECISION: f32 = f32::NAN;
/// #     fn to_channels(self) -> [f32; 1] { [self.0] }
/// #     fn from_channels([value]: [f32; 1]) -> Self { Self(value) }
/// # }
/// # let _ = Motion::at(Bad(0.0));
/// ```
#[cfg(doctest)]
struct PrecisionChecks;
