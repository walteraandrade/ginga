# Motion as text

`Trace::of(&motion, from, step)` reads a motion at regular times until it settles. `trace.rows()` hands back its steps, each a `Row` of a time (`at`), the values and whether it is `settled`. Printing it gives one row per step:

```text
ms           value
0            0.000
50          25.000
100         50.000
150         75.000
200        100.000  settled
```

The format is stable: put it in a test and a change in motion shows up as a diff.

A `LookMotion` ([A look on an element](../gpui/look.md)) is written down the same way, with a column for each value its look names. `Trace::of` takes anything `Traceable`: a `Motion`, a `LookMotion`, `Keyframes` and a `Mapped` value (what `Map::of` gives). Nothing else is: not a `Map`, and not a value `Map::at` gives.

```text
ms               x           y     opacity
0            0.000       0.000       0.000
50          20.000      10.000       0.500
100         40.000      20.000       1.000  settled
```

## Where a trace stops

A trace stops at the first row that is settled, after 2,000 rows, or when the next row would be past the end of time (`Duration::MAX`). A step shorter than a millisecond counts as a millisecond.

Keyframes that repeat forever, with a round longer than zero, never settle, so their trace is 2,000 rows long unless time runs out first. For a loop, read the times you care about with `sample`, or trace a count of rounds:

```rust
use std::time::Duration;
use ginga::{Easing, Keyframes, Stop, Trace};

let ms = Duration::from_millis;
let pulse = Keyframes::new([
    Stop::new(ms(0), 0.0, Easing::Linear),
    Stop::new(ms(100), 1.0, Easing::Linear),
])
.unwrap();

let forever = Trace::of(&pulse.forever(), ms(0), ms(50));
assert_eq!(forever.rows().len(), 2_000);
assert!(forever.rows().iter().all(|row| !row.settled));
assert_eq!(pulse.forever().sample(ms(150)).value, 0.5);

let twice = Trace::of(&pulse.times(2), ms(0), ms(50));
assert_eq!(twice.rows().len(), 5);
let last = twice.rows().last().unwrap();
assert_eq!((last.at, last.settled), (ms(200), true));

// A step shorter than a millisecond counts as one.
assert_eq!(Trace::of(&pulse.times(1), ms(0), Duration::ZERO).rows()[1].at, ms(1));

// Near the end of time, the trace ends on the last row before it.
let late = Trace::of(&pulse.forever(), Duration::MAX - ms(120), ms(50));
assert_eq!(late.rows().len(), 3);
```
