# A hidden method compares targets

**Chosen.** `Motion::toward` asks the target whether it is the one the motion is already going to through `Animatable::is_same_target(self, goal, goal_channels)`, a provided method marked `#[doc(hidden)]`. Its default compares `self.to_channels()` with the channels the motion keeps, as `toward` did before. `Color` compares its own fields first and its channels only when they differ, so two colors with the same channels (two with no alpha, say) are still the same target. Issue #104.

**Options.**

- A `#[doc(hidden)]` provided method: no visible call, and no published impl breaks.
- `PartialEq` as a supertrait of `Animatable`: a breaking change to a published trait.
- A visible provided method: one more call in the book for a speed-up no app asks for.

**Why.** At rest a `Motion<Color>` spent most of its frame on three `powf` for a value it only compared; the adapter's `Rgba` and `Hsla` motions pay it on every render. The default takes the motion's own channels, not the goal's, so a type that keeps the default converts once per frame, as before, not twice. The review of the 2026-11-29 sweep asked that no visible API be added.

**What follows from it.**

- A type whose own comparison is cheaper than its channels can override the method too, but it must answer `true` exactly when the channels are equal: a `false` for equal channels would restart a motion that is already on its way, and a `true` for channels that differ would leave it on its old target. A cheaper check can only short-cut the `true` case.
- A `LookMotion` compares looks with `PartialEq` and its values one by one, so it does not go through this method.
