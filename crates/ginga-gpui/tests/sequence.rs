//! A sequence in a view, on the view's clock, checked on GPUI's test platform.

use std::time::Duration;

use ginga_gpui::{Clock, Easing, Look, LookMotion, Transitions, Tween, ginga::Motion, sequence};
use gpui::TestAppContext;

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn linear(millis: u64) -> Tween {
    Tween::new(ms(millis), Easing::Linear)
}

/// A card that rises 16 px and fades in after 20 ms, then a count to 10
/// after 40 ms more, started 300 ms after the clock's first frame. Returns
/// the card's opacity, its offset down and the count at each of `times`,
/// counted from the start.
fn entrance(cx: &mut TestAppContext, times: &[u64]) -> Vec<(f32, f32, f32)> {
    let mut clock = Clock::default();
    cx.update(|cx| clock.now(cx));
    cx.executor().advance_clock(ms(300));
    let mut card = LookMotion::at(Look::new().offset(0.0, 16.0).opacity(0.0));
    let mut count = Motion::at(0.0_f32);
    let start = cx.update(|cx| {
        let now = clock.now(cx);
        let mut entrance = sequence(now, cx);
        let rise = Transitions::new().all(linear(100).delay(ms(20)));
        entrance.then(&mut card, Look::new().offset(0.0, 0.0).opacity(1.0), rise);
        entrance.then(&mut count, 10.0, linear(200).delay(ms(40)));
        now
    });
    assert_eq!(start, ms(300));
    let mut at = 0;
    times
        .iter()
        .map(|&t| {
            cx.executor().advance_clock(ms(t - at));
            at = t;
            let now = cx.update(|cx| clock.now(cx));
            let look = card.sample(now).value;
            (
                look.opacity.unwrap(),
                look.offset.unwrap().1,
                count.sample(now).value,
            )
        })
        .collect()
}

#[gpui::test]
fn a_look_then_a_value_follow_each_other_on_the_views_clock(cx: &mut TestAppContext) {
    assert_eq!(
        entrance(cx, &[0, 20, 70, 120, 160, 260, 360]),
        [
            (0.0, 16.0, 0.0),
            (0.0, 16.0, 0.0),
            (0.5, 8.0, 0.0),
            (1.0, 0.0, 0.0),
            (1.0, 0.0, 0.0),
            (1.0, 0.0, 5.0),
            (1.0, 0.0, 10.0)
        ]
    );
}

#[gpui::test]
fn under_reduced_motion_each_step_waits_its_own_delay_and_the_look_keeps_its_fade(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| cx.set_reduce_motion(true));
    assert_eq!(
        entrance(cx, &[0, 19, 20, 39, 40, 70, 120, 340])
            .into_iter()
            // To hundredths: 19 ms into a 100 ms fade is not exact in f32.
            .map(|(opacity, down, count)| ((opacity * 100.0).round() / 100.0, down, count))
            .collect::<Vec<_>>(),
        [
            (0.0, 16.0, 0.0),
            (0.0, 16.0, 0.0),
            (0.0, 0.0, 0.0),
            (0.19, 0.0, 0.0),
            (0.2, 0.0, 10.0),
            (0.5, 0.0, 10.0),
            (1.0, 0.0, 10.0),
            (1.0, 0.0, 10.0)
        ],
        "no schedule: the rise is there after its own 20 ms, the count after its 40 ms, and the fade runs from 20 ms to 120 ms"
    );
}
