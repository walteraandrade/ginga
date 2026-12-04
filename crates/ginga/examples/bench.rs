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
//! No case allocates while it is timed but the syncs of a list, which
//! allocate whenever what the list holds changes, as `PresenceList` may.
//!
//! The rounds of all the cases are interleaved and each keeps its best: the
//! machine's other work only ever adds time, and a slow spell of the machine
//! then falls on every case alike.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

use ginga::{
    Animatable, Coast, Color, Easing, InOut, Keyframes, Look, LookMotion, Map, Motion, Presence,
    PresenceList, Sequence, Slot, Spring, Stop, Swap, Transition, Tween,
};

/// The system's allocator, counting: `--ir` checks that a round allocates
/// nothing unless its case says it does.
struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

#[expect(
    unsafe_code,
    reason = "a counting global allocator can only be written with unsafe"
)]
// SAFETY: every call is forwarded unchanged to the system allocator.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller upholds `GlobalAlloc::alloc_zeroed`'s contract.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller upholds `GlobalAlloc::realloc`'s contract.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller upholds `GlobalAlloc::dealloc`'s contract.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// Frames timed in each round of each case.
const FRAMES: usize = 200_000;
const ROUNDS: u32 = 31;
/// One frame at 60 Hz.
const FRAME: Duration = Duration::from_nanos(16_666_667);

/// A round of a case: the frames it plays, and what times them and returns
/// nanoseconds per frame.
struct Round {
    frames: usize,
    run: Box<dyn FnMut() -> f64>,
}

struct Case {
    name: &'static str,
    /// Frames from the target being set until the value is settled.
    frames: Option<u32>,
    moving: Option<Round>,
    settled: Option<Round>,
    /// Whether its frames allocate, as a sync of a list does.
    allocates: bool,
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
    Round {
        frames,
        run: Box::new(move || {
            let started = Instant::now();
            for &now in times.iter().cycle().take(frames) {
                frame(black_box(now));
            }
            started.elapsed().as_nanos() as f64 / frames as f64
        }),
    }
}

/// A case that times `frame`. With the time its value settles at, it is timed
/// on the frames of its way there and on frames after it settled; without,
/// the value never settles and it is timed on frames from the start.
fn case(
    name: &'static str,
    settle: Option<Duration>,
    frame: impl FnMut(Duration) + Clone + 'static,
) -> Case {
    let Some(settle) = settle else {
        return Case {
            name,
            frames: None,
            moving: Some(round(frames_from(Duration::ZERO, 600), frame)),
            settled: None,
            allocates: false,
        };
    };
    let frames = settle.as_nanos().div_ceil(FRAME.as_nanos()) as u32;
    Case {
        name,
        frames: Some(frames),
        moving: (frames > 0).then(|| round(frames_from(Duration::ZERO, frames), frame.clone())),
        settled: Some(round(frames_from(settle, 60), frame)),
        allocates: false,
    }
}

/// The frames of 60 Hz from `from`, `n` of them.
fn frames_from(from: Duration, n: u32) -> Vec<Duration> {
    (0..n).map(|i| from + FRAME * i).collect()
}

/// A motion from `from` to `to`, reached through `toward` on every frame.
fn motion<T: Animatable + 'static>(
    name: &'static str,
    from: T,
    to: T,
    transition: impl Into<Transition>,
) -> Case {
    let transition = transition.into();
    let mut motion = Motion::at(from);
    motion.set_target(to, transition, Duration::ZERO);
    // The motion is hidden from the optimizer, as an app's would be: what it
    // knows of one case's motion would otherwise make that case alone cheaper.
    case(
        name,
        Some(motion.settles_at().unwrap_or_default()),
        move |now| {
            black_box(black_box(&mut motion).toward(black_box(to), transition, now));
        },
    )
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
    case(name, None, move |now| {
        flip = !flip;
        let target = if flip { to } else { from };
        black_box(black_box(&mut motion).toward(black_box(target), transition, now));
    })
}

/// A frame that does nothing: what the timing loop itself costs, in every
/// other case's numbers too.
fn harness() -> Case {
    case("harness alone (an empty frame)", None, |now| {
        black_box(now);
    })
}

/// A fling that coasts to rest, only sampled, as a view draws a value it does
/// not retarget.
fn coast() -> Case {
    let mut coast = Motion::at((0.0, 0.0, 0.0, 0.0));
    coast.coast(
        (3000.0, -2000.0, 1000.0, 500.0),
        Coast::SLOW,
        Duration::ZERO,
    );
    case(
        "coast, 4 channels, sample",
        Some(coast.settles_at().unwrap_or_default()),
        move |now| {
            black_box(black_box(&coast).sample(now));
        },
    )
}

/// Keyframes that repeat forever: always moving.
fn keyframes<T: Animatable + 'static>(name: &'static str, stops: [Stop<T>; 3]) -> Case {
    let keyframes = Keyframes::new(stops)
        .expect("the stops are in order")
        .forever();
    case(name, None, move |now| {
        black_box(black_box(&keyframes).sample(now));
    })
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
    case(
        "look of 5 values, toward",
        motion.settles_at(),
        move |now| {
            black_box(black_box(&mut motion).toward(black_box(to), Spring::SNAPPY, now));
        },
    )
}

/// A list of 100 placed rows, drawn once each frame, on their way to places
/// one row further down and after they got there.
fn list_frame() -> Case {
    let fade = Tween::new(Duration::from_millis(100), Easing::Linear);
    let mut rows: PresenceList<u32, ()> = PresenceList::new();
    rows.sync(
        (0..100).map(|key| (key, ())),
        InOut::new(fade, fade),
        Duration::ZERO,
    );
    rows.place_all(|n, _| n as f32 * 40.0, Spring::SNAPPY, Duration::ZERO);
    rows.place_all(
        |n, _| n as f32 * 40.0 + 40.0,
        Spring::SNAPPY,
        Duration::ZERO,
    );
    // The first frame on which no row is moving: a row's place settles at its
    // own precision, not at an `f32` motion's.
    let settle = (0..600)
        .map(|n| FRAME * n)
        .find(|&at| rows.sample(at).all(|row| !row.moving()))
        .expect("the rows settle within 10 s");
    case("list of 100 placed rows, frame", Some(settle), move |now| {
        for row in black_box(&mut rows).frame(now) {
            black_box(row);
        }
    })
}

/// Frames in a round of [`list_sync`], whose frame costs tens of thousands of
/// times a motion's. Even, so each round ends with the key it started with.
const SYNC_FRAMES: usize = 200;

/// A list of 1,000 rows given a new key at the front, then the same list
/// without it, one sync each frame. The frames are far enough apart that the
/// key is let go before it comes back, so each key at the front is new to the
/// list. A sync allocates when what the list holds changes, so this case
/// allocates; the others do not.
fn list_sync() -> Case {
    let fade = Tween::new(Duration::from_millis(100), Easing::Linear);
    let in_out = InOut::new(fade, fade);
    let mut rows: PresenceList<u32, ()> = PresenceList::new();
    rows.sync((1..=1_000).map(|key| (key, ())), in_out, Duration::ZERO);
    let mut front = false;
    // The list's own clock, which only goes forward, unlike a round's times
    // that start over.
    let mut clock = Duration::ZERO;
    Case {
        name: "list of 1,000 rows, sync at front",
        frames: None,
        moving: Some(round_of(
            SYNC_FRAMES,
            frames_from(Duration::ZERO, 60),
            move |now| {
                black_box(now);
                clock += Duration::from_millis(200);
                front = !front;
                let first = u32::from(!front);
                black_box(&mut rows).sync((first..=1_000).map(|key| (key, ())), in_out, clock);
            },
        )),
        settled: None,
        allocates: true,
    }
}

/// A list of 1,000 rows in order, then the same rows reversed, one sync each
/// frame. No row arrives or leaves; every key moves, and most move back,
/// which is the costly case of matching keys.
fn list_sync_reversed() -> Case {
    let fade = Tween::new(Duration::from_millis(100), Easing::Linear);
    let in_out = InOut::new(fade, fade);
    let mut rows: PresenceList<u32, ()> = PresenceList::new();
    rows.sync((1..=1_000).map(|key| (key, ())), in_out, Duration::ZERO);
    let mut reversed = false;
    let mut clock = Duration::ZERO;
    Case {
        name: "list of 1,000 rows, sync reversed",
        frames: None,
        moving: Some(round_of(
            SYNC_FRAMES,
            frames_from(Duration::ZERO, 60),
            move |now| {
                black_box(now);
                clock += Duration::from_millis(200);
                reversed = !reversed;
                let rows = black_box(&mut rows);
                if reversed {
                    rows.sync((1..=1_000).rev().map(|key| (key, ())), in_out, clock);
                } else {
                    rows.sync((1..=1_000).map(|key| (key, ())), in_out, clock);
                }
            },
        )),
        settled: None,
        allocates: true,
    }
}

/// A list of 1,000 rows filtered to every other one, then synced to that
/// half again while the other half leaves, then given back all its rows: one
/// frame. The second sync is what an app that syncs every frame pays on each
/// frame of a way out: every key still leaving searches all the items in
/// vain, the costly case that stays quadratic.
fn list_sync_half_leaving() -> Case {
    let fade = Tween::new(Duration::from_millis(100), Easing::Linear);
    let in_out = InOut::new(fade, fade);
    let mut rows: PresenceList<u32, ()> = PresenceList::new();
    rows.sync((1..=1_000).map(|key| (key, ())), in_out, Duration::ZERO);
    let mut clock = Duration::ZERO;
    Case {
        name: "list of 1,000 rows, sync to half",
        frames: None,
        moving: Some(round_of(
            SYNC_FRAMES,
            frames_from(Duration::ZERO, 60),
            move |now| {
                black_box(now);
                let rows = black_box(&mut rows);
                for _ in 0..2 {
                    clock += Duration::from_millis(1);
                    rows.sync((1..=1_000).step_by(2).map(|key| (key, ())), in_out, clock);
                }
                clock += Duration::from_millis(1);
                rows.sync((1..=1_000).map(|key| (key, ())), in_out, clock);
            },
        )),
        settled: None,
        allocates: true,
    }
}

/// Three steps of a sequence set on three motions, as an app does when a
/// sequence starts: the cost is at the start. The frames after it are the
/// tweens' own, timed above.
fn sequence() -> Case {
    let mut motions = [Motion::at(0.0_f32); 3];
    let tween = Tween::new(Duration::from_millis(200), Easing::Out);
    let mut flip = false;
    case("sequence of 3 tweens, set", None, move |now| {
        flip = !flip;
        // Neither target is where the motions start, so a step still in its
        // delay is given a real tween too, not a target it is already on.
        let to = if flip { 100.0 } else { 50.0 };
        let mut sequence = Sequence::starting_at(now);
        for motion in black_box(&mut motions) {
            sequence.then(motion, to, tween);
        }
        black_box(sequence.settles_at());
    })
}

/// A motion read through a map from a number to a color.
fn mapped() -> Case {
    let map = Map::new(0.0, 1.0, Color::hex(0x10_10_10), Color::hex(0x3b_6e_f5))
        .expect("the ends differ");
    let mut motion = Motion::at(0.0_f32);
    motion.set_target(
        1.0,
        Tween::new(Duration::from_millis(560), Easing::Out),
        Duration::ZERO,
    );
    case("map to a color, sample", motion.settles_at(), move |now| {
        black_box(black_box(&map).of(black_box(&motion)).sample(now));
    })
}

/// A way out longer than any round, so a round's frames all see it leave.
fn long_fade() -> Tween {
    Tween::new(Duration::from_secs(20), Easing::Linear)
}

/// A presence on its way out, drawn once each frame: never let go in a round.
fn presence_leaving() -> Case {
    let mut toast = Presence::leaving((), long_fade(), Duration::ZERO);
    case("presence leaving, frame", None, move |now| {
        black_box(black_box(&mut toast).frame(now));
    })
}

/// A slot whose content was swapped: the old, there from the start, leaves
/// while the new arrives, each slower than a round, drawn once each frame.
fn slot_swapping() -> Case {
    let ways = InOut::new(long_fade(), long_fade());
    let mut title = Slot::new(Swap::Sync);
    title.show(1_u32, InOut::INSTANT, Duration::ZERO);
    title.show(2, ways, Duration::ZERO);
    let [leaving, _, arriving] = title.sample(Duration::ZERO);
    assert!(
        leaving.is_some() && arriving.is_some(),
        "one leaves while two arrives"
    );
    case("slot swapping, frame", None, move |now| {
        black_box(black_box(&mut title).frame(now));
    })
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
        coast(),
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
        presence_leaving(),
        slot_swapping(),
        list_frame(),
        list_sync(),
        list_sync_reversed(),
        list_sync_half_leaving(),
        sequence(),
        mapped(),
    ]
}

/// Plays one round of the case `name` and gives its nanoseconds per frame.
/// It fails if the round allocated and the case does not say it does, in the
/// timed bench as under `--ir`.
fn play(name: &str, allocates: bool, round: &mut Round) -> f64 {
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    let ns = (round.run)();
    let allocations = ALLOCATIONS.load(Ordering::Relaxed) - before;
    assert!(
        allocates || allocations == 0,
        "{name:?} allocated {allocations} times while it was timed"
    );
    ns
}

fn main() {
    let mut cases = cases();
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--ir") {
        // One round of one case, untimed, for cachegrind: see the doc above.
        let name = args.next().unwrap_or_default();
        if name == "none" {
            println!("1");
            return;
        }
        let which = args.next().unwrap_or_default();
        let case = cases
            .iter_mut()
            .find(|case| case.name == name)
            .unwrap_or_else(|| panic!("no case named {name:?}"));
        let round = match which.as_str() {
            "moving" => &mut case.moving,
            "settled" => &mut case.settled,
            _ => panic!("{which:?} is not a round: use moving or settled"),
        };
        let round = round
            .as_mut()
            .unwrap_or_else(|| panic!("{name:?} has no {which} round"));
        black_box(play(case.name, case.allocates, round));
        println!("{}", round.frames);
        return;
    }
    // Each case's best time, moving and settled; `None` for what it doesn't time.
    let mut best = vec![[None::<f64>; 2]; cases.len()];
    for _ in 0..ROUNDS {
        for (case, best) in cases.iter_mut().zip(&mut best) {
            for (round, best) in [&mut case.moving, &mut case.settled].into_iter().zip(best) {
                if let Some(round) = round {
                    let ns = play(case.name, case.allocates, round);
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
