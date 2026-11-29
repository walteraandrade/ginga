//! How long one frame of motion takes, in nanoseconds.
//!
//! ```sh
//! cargo run --release --example bench
//! ```
//!
//! A frame costs one thing while the value moves and another once it is
//! settled, so each case is timed twice: on the frames of its way to the
//! target, and on frames after it settled. A mix of the two would hide a cost
//! behind the share of frames spent at rest.
//!
//! Every number includes the timing loop's own cost, which the first row
//! shows on its own.
//!
//! Time on a shared machine is noisy, and the brain note on the bouncy spring
//! (`brain/codebase/bouncy-spring-bench-and-code-layout.md`) says instructions
//! per frame are the measure to compare. `examples/bench-ir` gives them for one
//! case under valgrind's cachegrind:
//!
//! ```sh
//! crates/ginga/examples/bench-ir "keyframes, 3 stops, color" moving
//! ```
//!
//! It runs `bench --ir <case> <moving|settled>`, which plays that one round of
//! the case once and times nothing, and `bench --ir none`, which builds the
//! cases and plays none, and divides the difference by the frames of a round.
//!
//! The rounds of all the cases are interleaved and each keeps its best: the
//! machine's other work only ever adds time, and a slow spell of the machine
//! then falls on every case alike.

use std::{
    hint::black_box,
    time::{Duration, Instant},
};

use ginga::{
    Animatable, Coast, Color, Easing, InOut, Keyframes, Look, LookMotion, Map, Motion,
    PresenceList, Sequence, Spring, Stop, Transition, Tween,
};

/// Frames timed in each round of each case.
const FRAMES: usize = 200_000;
const ROUNDS: u32 = 31;
/// One frame at 60 Hz.
const FRAME: Duration = Duration::from_nanos(16_666_667);

/// A round of a case: times its frames and returns nanoseconds per frame.
type Round = Box<dyn FnMut() -> f64>;

struct Case {
    name: &'static str,
    /// Frames from the target being set until the value is settled.
    frames: Option<u32>,
    moving: Option<Round>,
    settled: Option<Round>,
}

/// Times `frame` over `times`, again and again, for one round.
fn round(times: Vec<Duration>, frame: impl FnMut(Duration) + 'static) -> Round {
    round_of(FRAMES, times, frame)
}

/// Times `frame` over `times` for a round of `frames` frames: fewer than
/// [`FRAMES`] for a case whose frame costs far more than a motion's.
fn round_of(
    frames: usize,
    times: Vec<Duration>,
    mut frame: impl FnMut(Duration) + 'static,
) -> Round {
    Box::new(move || {
        let started = Instant::now();
        for &now in times.iter().cycle().take(frames) {
            frame(black_box(now));
        }
        started.elapsed().as_nanos() as f64 / frames as f64
    })
}

/// A motion from `from` to `to`, timed on the frames of its way there and on
/// frames after it settled.
fn motion<T: Animatable + 'static>(
    name: &'static str,
    from: T,
    to: T,
    transition: impl Into<Transition>,
) -> Case {
    let transition = transition.into();
    let mut motion = Motion::at(from);
    motion.set_target(to, transition, Duration::ZERO);
    let settle = motion.settles_at().unwrap_or_default();
    let frames = settle.as_nanos().div_ceil(FRAME.as_nanos()) as u32;
    // The motion is hidden from the optimizer, as an app's would be: what it
    // knows of one case's motion would otherwise make that case alone cheaper.
    let frame = move |mut motion: Motion<T>| {
        move |now| {
            black_box(black_box(&mut motion).toward(black_box(to), transition, now));
        }
    };
    Case {
        name,
        frames: Some(frames),
        moving: (frames > 0)
            .then(|| round((0..frames).map(|n| FRAME * n).collect(), frame(motion))),
        settled: Some(round(
            (0..60).map(|n| settle + FRAME * n).collect(),
            frame(motion),
        )),
    }
}

/// A motion whose target changes every frame, so it is always moving.
fn retargeted<T: Animatable + 'static>(
    name: &'static str,
    from: T,
    to: T,
    transition: impl Into<Transition>,
) -> Case {
    let transition = transition.into();
    let mut motion = Motion::at(from);
    let mut flip = false;
    let frame = move |now| {
        flip = !flip;
        let target = if flip { to } else { from };
        black_box(black_box(&mut motion).toward(black_box(target), transition, now));
    };
    Case {
        name,
        frames: None,
        moving: Some(round((0..600).map(|n| FRAME * n).collect(), frame)),
        settled: None,
    }
}

/// A frame that does nothing: what the timing loop itself costs, in every
/// other case's numbers too.
fn harness() -> Case {
    Case {
        name: "harness alone (an empty frame)",
        frames: None,
        moving: Some(round((0..60).map(|n| FRAME * n).collect(), |now| {
            black_box(now);
        })),
        settled: None,
    }
}

/// A case that times `frame` over `times`, moving or settled: for the
/// calls that are not a `Motion` reached through `toward`.
fn case(
    name: &'static str,
    frames: Option<u32>,
    moving: Option<Round>,
    settled: Option<Round>,
) -> Case {
    Case {
        name,
        frames,
        moving,
        settled,
    }
}

/// The frames of 60 Hz from `from`, `n` of them.
fn frames_from(from: Duration, n: u32) -> Vec<Duration> {
    (0..n).map(|i| from + FRAME * i).collect()
}

/// A motion that is only sampled, as a view draws a value it does not
/// retarget, on the frames of its way and after it settled.
fn sampled<T: Animatable + 'static>(name: &'static str, motion: Motion<T>) -> Case {
    let settle = motion.settles_at().unwrap_or_default();
    let frames = settle.as_nanos().div_ceil(FRAME.as_nanos()) as u32;
    let frame = move |now| {
        black_box(black_box(&motion).sample(now));
    };
    case(
        name,
        Some(frames),
        (frames > 0).then(|| round(frames_from(Duration::ZERO, frames), frame)),
        Some(round(frames_from(settle, 60), frame)),
    )
}

/// Keyframes that repeat forever: always moving.
fn keyframes<T: Animatable + 'static>(name: &'static str, stops: [Stop<T>; 3]) -> Case {
    let keyframes = Keyframes::new(stops)
        .expect("the stops are in order")
        .forever();
    case(
        name,
        None,
        Some(round(frames_from(Duration::ZERO, 600), move |now| {
            black_box(black_box(&keyframes).sample(now));
        })),
        None,
    )
}

/// A look of five values, two of them colors, as an element with a declared
/// look asks for it on every render.
fn look() -> Case {
    let from = Look::new()
        .offset(0.0, 16.0)
        .opacity(0.0)
        .size(100.0, 40.0)
        .background(Color::hex(0x10_10_10))
        .text_color(Color::hex(0x80_80_80));
    let to = Look::new()
        .offset(0.0, 0.0)
        .opacity(1.0)
        .size(120.0, 48.0)
        .background(Color::hex(0x3b_6e_f5))
        .text_color(Color::hex(0xe8_ea_ed));
    let mut motion = LookMotion::at(from);
    motion.set_target(to, Spring::SNAPPY, Duration::ZERO);
    let settle = motion.settles_at().unwrap_or_default();
    let frames = settle.as_nanos().div_ceil(FRAME.as_nanos()) as u32;
    let frame = move |mut motion: LookMotion| {
        move |now| {
            black_box(black_box(&mut motion).toward(black_box(to), Spring::SNAPPY, now));
        }
    };
    case(
        "look of 5 values, toward",
        Some(frames),
        Some(round(frames_from(Duration::ZERO, frames), frame(motion))),
        Some(round(frames_from(settle, 60), frame(motion))),
    )
}

/// A list of 100 placed rows, drawn once each frame.
fn list_frame() -> Case {
    let fade = Tween::new(Duration::from_millis(100), Easing::Linear);
    let in_out = InOut::new(fade, fade);
    let mut rows: PresenceList<u32, ()> = PresenceList::new();
    rows.sync((0..100).map(|key| (key, ())), in_out, Duration::ZERO);
    rows.place_all(|n, _| n as f32 * 40.0, Spring::SNAPPY, Duration::ZERO);
    let settle = Duration::from_secs(5);
    case(
        "list of 100 placed rows, frame",
        None,
        None,
        Some(round(frames_from(settle, 60), move |now| {
            for row in black_box(&mut rows).frame(now) {
                black_box(row);
            }
        })),
    )
}

/// Frames in a round of [`list_sync`], whose frame costs a thousand times a
/// motion's.
const SYNC_FRAMES: usize = 2_000;

/// A list of 1,000 rows given one more key at the front, then the same list
/// without it, one sync each frame. A sync allocates when what the list holds
/// changes, so this case allocates; the others do not.
fn list_sync() -> Case {
    let fade = Tween::new(Duration::from_millis(100), Easing::Linear);
    let in_out = InOut::new(fade, fade);
    let mut rows: PresenceList<u32, ()> = PresenceList::new();
    rows.sync((1..=1_000).map(|key| (key, ())), in_out, Duration::ZERO);
    let mut front = false;
    case(
        "list of 1,000 rows, sync at front",
        None,
        Some(round_of(
            SYNC_FRAMES,
            frames_from(Duration::ZERO, 60),
            move |now| {
                front = !front;
                let first = u32::from(!front);
                black_box(&mut rows).sync((first..=1_000).map(|key| (key, ())), in_out, now);
            },
        )),
        None,
    )
}

/// Three steps of a sequence set on three motions, as an app does when a
/// sequence starts: the cost is at the start, not per frame.
fn sequence() -> Case {
    let mut motions = [Motion::at(0.0_f32); 3];
    let tween = Tween::new(Duration::from_millis(200), Easing::Out);
    let mut flip = false;
    case(
        "sequence of 3 tweens, set",
        None,
        Some(round(frames_from(Duration::ZERO, 60), move |now| {
            flip = !flip;
            let to = if flip { 100.0 } else { 0.0 };
            let mut sequence = Sequence::starting_at(now);
            for motion in black_box(&mut motions) {
                sequence.then(motion, to, tween);
            }
            black_box(sequence.settles_at());
        })),
        None,
    )
}

/// A motion read through a map of three stops' worth: from a number to a
/// color.
fn mapped() -> Case {
    let map = Map::new(0.0, 1.0, Color::hex(0x10_10_10), Color::hex(0x3b_6e_f5))
        .expect("the ends differ");
    let mut motion = Motion::at(0.0_f32);
    let tween = Tween::new(Duration::from_millis(560), Easing::Out);
    motion.set_target(1.0, tween, Duration::ZERO);
    let frames = 560_000_000_u128.div_ceil(FRAME.as_nanos()) as u32;
    case(
        "map to a color, sample",
        Some(frames),
        Some(round(frames_from(Duration::ZERO, frames), move |now| {
            black_box(map.of(black_box(&motion)).sample(now));
        })),
        None,
    )
}

/// Every case of the bench, in the order they print.
fn cases() -> Vec<Case> {
    let tween = Tween::new(Duration::from_millis(560), Easing::OutExpo);
    let bezier = Tween::new(
        Duration::from_millis(560),
        Easing::Bezier(0.16, 1.0, 0.3, 1.0),
    );
    let four = ((0.0, 0.0, 0.0, 1.0), (300.0, 80.0, 12.0, 0.0));
    vec![
        harness(),
        motion("at rest, 1 channel", 0.0, 0.0, Spring::SNAPPY),
        motion("spring, 1 channel", 0.0, 300.0, Spring::SNAPPY),
        motion("spring, 4 channels", four.0, four.1, Spring::SNAPPY),
        motion("bouncy spring, 1 channel", 0.0, 300.0, Spring::BOUNCY),
        motion("bouncy spring, 4 channels", four.0, four.1, Spring::BOUNCY),
        motion(
            "tween out-expo, 2 channels",
            (0.0, 0.0),
            (300.0, 80.0),
            tween,
        ),
        motion(
            "tween bezier, 2 channels",
            (0.0, 0.0),
            (300.0, 80.0),
            bezier,
        ),
        retargeted(
            "spring, 4 channels, new target",
            four.0,
            four.1,
            Spring::SNAPPY,
        ),
        motion(
            "over-damped spring, 4 channels",
            four.0,
            four.1,
            Spring::SMOOTH.bounce(-0.5).expect("a bounce in -1..1"),
        ),
        sampled("coast, 4 channels, sample", {
            let mut coast = Motion::at((0.0, 0.0, 0.0, 0.0));
            coast.coast(
                (3000.0, -2000.0, 1000.0, 500.0),
                Coast::SLOW,
                Duration::ZERO,
            );
            coast
        }),
        motion(
            "color, tween",
            Color::hex(0x10_10_10),
            Color::hex(0x3b_6e_f5),
            tween,
        ),
        keyframes(
            "keyframes, 3 stops, 1 channel",
            [
                Stop::new(Duration::ZERO, 0.0_f32, Easing::Linear),
                Stop::new(Duration::from_millis(300), 1.0, Easing::InOutSine),
                Stop::new(Duration::from_millis(600), 0.0, Easing::InOutSine),
            ],
        ),
        keyframes(
            "keyframes, 3 stops, color",
            [
                Stop::new(Duration::ZERO, Color::hex(0x10_10_10), Easing::Linear),
                Stop::new(
                    Duration::from_millis(300),
                    Color::hex(0x3b_6e_f5),
                    Easing::InOutSine,
                ),
                Stop::new(
                    Duration::from_millis(600),
                    Color::hex(0x10_10_10),
                    Easing::InOutSine,
                ),
            ],
        ),
        look(),
        list_frame(),
        list_sync(),
        sequence(),
        mapped(),
    ]
}

fn main() {
    let mut cases = cases();
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--ir") {
        // One round of one case, untimed, for cachegrind: see the doc above.
        let name = args.next().unwrap_or_default();
        let moving = args.next().as_deref() != Some("settled");
        if let Some(case) = cases.iter_mut().find(|case| case.name == name) {
            let round = if moving {
                &mut case.moving
            } else {
                &mut case.settled
            };
            let round = round.as_mut().expect("the case times that");
            black_box(round());
        } else if name != "none" {
            panic!("no case named {name:?}");
        }
        let frames = if name == "list of 1,000 rows, sync at front" {
            SYNC_FRAMES
        } else {
            FRAMES
        };
        println!("{frames}");
        return;
    }
    // Each case's best time, moving and settled; `None` for what it doesn't time.
    let mut best = vec![[None::<f64>; 2]; cases.len()];
    for _ in 0..ROUNDS {
        for (case, best) in cases.iter_mut().zip(&mut best) {
            for (round, best) in [&mut case.moving, &mut case.settled].into_iter().zip(best) {
                if let Some(round) = round {
                    let ns = round();
                    *best = Some(best.map_or(ns, |old| old.min(ns)));
                }
            }
        }
    }
    println!(
        "{:<36} {:>7} {:>9} {:>8}",
        "ns per frame of", "moving", "settled", "frames"
    );
    for (case, best) in cases.iter().zip(best) {
        let [moving, settled] =
            best.map(|ns| ns.map_or_else(|| "-".to_owned(), |ns| format!("{ns:.1}")));
        let frames = case
            .frames
            .map_or_else(|| "every".to_owned(), |n| n.to_string());
        println!("{:<36} {moving:>7} {settled:>9} {frames:>8}", case.name);
    }
}
