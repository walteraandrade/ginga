//! A look declared on an element, checked on GPUI's test platform: the
//! element's laid-out bounds, frame by frame.

use std::{cell::RefCell, rc::Rc, time::Duration};

use ginga_gpui::{Easing, Look, LookExt, LookState, Trace, Transitions, Tween};
use gpui::{
    AppContext, Bounds, Context, IntoElement, ParentElement, Pixels, Render, Styled,
    TestAppContext, Window, WindowHandle, canvas, div, point, px, size,
};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A linear tween, so the values are exact.
fn glide() -> Tween {
    Tween::new(ms(200), Easing::Linear)
}

/// The bounds the card was laid out at, one entry per frame drawn.
type Drawn = Rc<RefCell<Vec<Bounds<Pixels>>>>;

/// A view with one card whose look is declared on it.
struct Cards {
    look: Look,
    from: Option<Look>,
    /// Keep the motion in the view instead of with the card's id.
    owned: Option<LookState>,
    shown: bool,
    transitions: Transitions,
    drawn: Drawn,
}

impl Render for Cards {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let drawn = self.drawn.clone();
        let card = div().w(px(10.)).h(px(30.)).child(
            canvas(
                move |bounds, _, _| drawn.borrow_mut().push(bounds),
                |_, (), _, _| {},
            )
            .size_full(),
        );
        let card = match &self.owned {
            Some(state) => card.look_with(state, self.look, self.transitions),
            None => card.look("card", self.look, self.transitions),
        };
        let card = match self.from {
            Some(from) => card.from(from),
            None => card,
        };
        div().children(self.shown.then_some(card))
    }
}

fn open(
    cx: &mut TestAppContext,
    look: Look,
    from: Option<Look>,
    owned: bool,
) -> (WindowHandle<Cards>, Drawn) {
    let drawn = Drawn::default();
    let window = cx.open_window(size(px(400.), px(300.)), {
        let drawn = drawn.clone();
        move |_, _| Cards {
            look,
            from,
            owned: owned.then(LookState::default),
            shown: true,
            transitions: glide().into(),
            drawn,
        }
    });
    cx.run_until_parked();
    (window, drawn)
}

fn change(window: &WindowHandle<Cards>, cx: &mut TestAppContext, f: impl FnOnce(&mut Cards)) {
    window
        .update(cx, |cards, _, cx| {
            f(cards);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
}

/// Moves the clock by `millis`, delivers the next frame, and returns how many
/// frame requests it answered.
fn after(millis: u64, window: &WindowHandle<Cards>, cx: &mut TestAppContext) -> usize {
    cx.executor().advance_clock(ms(millis));
    let requests = window
        .update(cx, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap();
    cx.run_until_parked();
    requests
}

fn last(drawn: &Drawn) -> Bounds<Pixels> {
    *drawn.borrow().last().unwrap()
}

#[gpui::test]
fn a_change_of_look_animates_and_settles_on_it(cx: &mut TestAppContext) {
    let (window, drawn) = open(cx, Look::new().width(100.), None, false);
    assert_eq!(
        last(&drawn).size.width,
        px(100.),
        "the look replaces the element's own width"
    );

    change(&window, cx, |cards| cards.look = Look::new().width(200.));
    assert_eq!(after(50, &window, cx), 1, "a moving look asks for a frame");
    assert_eq!(last(&drawn).size.width, px(125.), "at 50 ms");
    assert_eq!(after(150, &window, cx), 1);
    assert_eq!(
        last(&drawn).size.width,
        px(200.),
        "settled on the look, at 200 ms"
    );

    let frames = drawn.borrow().len();
    assert_eq!(
        after(16, &window, cx),
        0,
        "a settled look asks for no frame"
    );
    assert_eq!(drawn.borrow().len(), frames, "and nothing is drawn again");
}

#[gpui::test]
fn a_value_the_look_does_not_name_is_the_elements_own(cx: &mut TestAppContext) {
    let (window, drawn) = open(cx, Look::new().width(100.).offset(0., 0.), None, false);
    change(&window, cx, |cards| {
        cards.look = Look::new().width(100.).offset(40., 20.);
    });
    after(100, &window, cx);
    let bounds = last(&drawn);
    assert_eq!(
        bounds.origin,
        point(px(20.), px(10.)),
        "moved halfway from its own place"
    );
    assert_eq!(
        bounds.size,
        size(px(100.), px(30.)),
        "the height is the element's own 30"
    );
}

#[gpui::test]
fn a_change_in_the_middle_does_not_jump(cx: &mut TestAppContext) {
    let (window, drawn) = open(cx, Look::new().width(100.), None, false);
    change(&window, cx, |cards| cards.look = Look::new().width(200.));
    after(100, &window, cx);
    assert_eq!(last(&drawn).size.width, px(150.));
    change(&window, cx, |cards| cards.look = Look::new().width(0.));
    assert_eq!(
        last(&drawn).size.width,
        px(150.),
        "it turns around from where it is"
    );
    after(100, &window, cx);
    assert_eq!(last(&drawn).size.width, px(75.), "and heads for 0 from 150");
}

#[gpui::test]
fn on_first_appearance_it_takes_its_look_unless_it_starts_from_one(cx: &mut TestAppContext) {
    let (window, drawn) = open(cx, Look::new().width(200.), None, false);
    assert_eq!(last(&drawn).size.width, px(200.));
    assert_eq!(after(16, &window, cx), 0, "nothing to animate");

    let (window, drawn) = open(
        cx,
        Look::new().width(200.),
        Some(Look::new().width(0.)),
        false,
    );
    assert_eq!(
        last(&drawn).size.width,
        px(0.),
        "it starts from the given look"
    );
    after(100, &window, cx);
    assert_eq!(last(&drawn).size.width, px(100.), "and animates in");
}

#[gpui::test]
fn the_apps_default_transitions_fill_in_what_the_element_leaves_out(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ginga_gpui::set_default_look_transitions(Tween::new(ms(100), Easing::Linear), cx);
    });
    let (window, drawn) = open(cx, Look::new().size(100., 100.), None, false);
    change(&window, cx, |cards| {
        cards.transitions = Transitions::new().height(glide());
        cards.look = Look::new().size(200., 200.);
    });
    after(50, &window, cx);
    assert_eq!(
        last(&drawn).size,
        size(px(150.), px(125.)),
        "the width on the app's 100 ms, the height on its own 200 ms"
    );
}

#[gpui::test]
fn under_reduced_motion_it_takes_each_look_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, drawn) = open(cx, Look::new().width(100.), None, false);
    change(&window, cx, |cards| cards.look = Look::new().width(200.));
    assert_eq!(last(&drawn).size.width, px(200.));
    assert_eq!(after(16, &window, cx), 0);
}

#[gpui::test]
fn under_reduced_motion_a_values_own_transition_moves_at_once_too(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        ginga_gpui::set_default_look_transitions(Tween::new(ms(100), Easing::Linear), cx);
    });
    let (window, drawn) = open(cx, Look::new().size(100., 100.), None, false);
    change(&window, cx, |cards| {
        cards.transitions = Transitions::new().height(glide());
        cards.look = Look::new().size(200., 200.);
    });
    assert_eq!(last(&drawn).size, size(px(200.), px(200.)));
    assert_eq!(after(16, &window, cx), 0);
}

#[gpui::test]
fn a_motion_the_view_owns_outlasts_a_frame_without_the_element(cx: &mut TestAppContext) {
    let (window, drawn) = open(cx, Look::new().width(100.), None, true);
    change(&window, cx, |cards| cards.look = Look::new().width(200.));
    after(50, &window, cx);
    change(&window, cx, |cards| cards.shown = false);
    after(50, &window, cx);
    change(&window, cx, |cards| cards.shown = true);
    assert_eq!(
        last(&drawn).size.width,
        px(150.),
        "back where the motion is at 100 ms, not at its look at once"
    );
}

#[gpui::test]
fn a_motion_kept_with_the_id_ends_when_the_element_is_not_drawn(cx: &mut TestAppContext) {
    let (window, drawn) = open(cx, Look::new().width(100.), None, false);
    change(&window, cx, |cards| cards.look = Look::new().width(200.));
    after(50, &window, cx);
    change(&window, cx, |cards| cards.shown = false);
    after(50, &window, cx);
    change(&window, cx, |cards| cards.shown = true);
    assert_eq!(
        last(&drawn).size.width,
        px(200.),
        "it appears again, taking its look at once"
    );
}

#[gpui::test]
fn under_reduced_motion_a_delay_is_kept_and_then_the_look_is_taken_at_once(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, drawn) = open(cx, Look::new().width(100.), None, false);
    change(&window, cx, |cards| {
        cards.transitions = Tween::new(ms(260), Easing::OutExpo).delay(ms(160)).into();
        cards.look = Look::new().width(200.);
    });
    assert_eq!(last(&drawn).size.width, px(100.), "it holds its start look");
    after(150, &window, cx);
    assert_eq!(last(&drawn).size.width, px(100.), "still holding at 150 ms");
    assert_eq!(after(10, &window, cx), 1, "a frame for the end of the wait");
    assert_eq!(
        last(&drawn).size.width,
        px(200.),
        "at rest at once at 160 ms"
    );
    assert_eq!(after(16, &window, cx), 0, "and settled");
}

#[gpui::test]
fn a_look_the_view_owns_can_be_written_down(cx: &mut TestAppContext) {
    let (window, drawn) = open(cx, Look::new().width(100.), None, true);
    let state = window
        .update(cx, |cards, _, _| cards.owned.clone().unwrap())
        .unwrap();
    let (motion, now) = cx.update(|cx| state.inspect(cx)).unwrap();
    assert_eq!(now, ms(0), "the first frame is the clock's start");
    assert_eq!(motion.target(), Look::new().width(100.));

    change(&window, cx, |cards| cards.look = Look::new().width(200.));
    after(50, &window, cx);
    let (motion, now) = cx.update(|cx| state.inspect(cx)).unwrap();
    assert_eq!(now, ms(50));
    assert_eq!(
        motion.sample(now).value.width,
        Some(last(&drawn).size.width.into()),
        "what it reads is what was drawn"
    );
    assert_eq!(
        Trace::of(&motion, now, ms(50)).to_string(),
        "ms           width\n\
         50         125.000\n\
         100        150.000\n\
         150        175.000\n\
         200        200.000  settled\n"
    );

    let again = cx.update(|cx| state.inspect(cx)).unwrap();
    assert_eq!(again.1, now, "a second read at the same time is the same");
    assert_eq!(
        Trace::of(&again.0, again.1, ms(50)).to_string(),
        Trace::of(&motion, now, ms(50)).to_string()
    );
    after(50, &window, cx);
    assert_eq!(
        last(&drawn).size.width,
        px(150.),
        "reading it changed nothing of the motion"
    );

    after(150, &window, cx);
    let (motion, now) = cx.update(|cx| state.inspect(cx)).unwrap();
    assert_eq!(now, ms(250), "the clock's time, not the motion's end");
    assert_eq!(
        Trace::of(&motion, now, ms(50)).to_string(),
        "ms           width\n\
         250        200.000  settled\n"
    );
    assert_eq!(
        after(16, &window, cx),
        0,
        "read once settled, it asks for no frame"
    );
}

#[gpui::test]
fn a_look_state_no_element_drew_has_nothing_to_write_down(cx: &mut TestAppContext) {
    let state = LookState::default();
    assert!(cx.update(|cx| state.inspect(cx)).is_none());
}

/// A child view that reads its parent's look while it is rendered, which
/// GPUI does while it lays the parent out.
struct Reader {
    state: LookState,
    read: Rc<RefCell<Vec<Option<Look>>>>,
}

impl Render for Reader {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let read = self.state.inspect(cx).map(|(motion, _)| motion.target());
        self.read.borrow_mut().push(read);
        div()
    }
}

struct Parent {
    state: LookState,
    reader: gpui::Entity<Reader>,
}

impl Render for Parent {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(self.reader.clone())
            .look_with(&self.state, Look::new().width(100.), glide())
    }
}

#[gpui::test]
fn a_child_reads_the_look_while_it_is_laid_out(cx: &mut TestAppContext) {
    let state = LookState::default();
    let read = Rc::new(RefCell::new(Vec::new()));
    let window = cx.open_window(size(px(400.), px(300.)), {
        let (state, read) = (state.clone(), read.clone());
        move |_, cx| Parent {
            reader: cx.new(|_| Reader {
                state: state.clone(),
                read,
            }),
            state,
        }
    });
    cx.run_until_parked();
    window
        .update(cx, |parent, _, cx| {
            parent.reader.update(cx, |_, cx| cx.notify());
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        read.borrow().as_slice(),
        [Some(Look::new().width(100.)), Some(Look::new().width(100.))],
        "this frame's motion, from the first frame on"
    );
}

/// A child view that writes down, while it is rendered, where its parent's
/// look is going and where it is drawn this frame. It only reads the parent's state: one
/// `LookState` belongs to one element.
struct Follower {
    state: LookState,
    seen: Rc<RefCell<Vec<(Look, Look)>>>,
}

impl Render for Follower {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((motion, now)) = self.state.inspect(cx) {
            self.seen
                .borrow_mut()
                .push((motion.target(), motion.sample(now).value));
        }
        div()
    }
}

/// A parent whose look widens to `width`, with the follower inside it.
struct Widening {
    state: LookState,
    width: f32,
    follower: gpui::Entity<Follower>,
}

impl Render for Widening {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(self.follower.clone()).look_with(
            &self.state,
            Look::new().width(self.width),
            glide(),
        )
    }
}

#[gpui::test]
fn a_child_laid_out_inside_sees_the_parents_motion_of_this_frame_until_it_settles(
    cx: &mut TestAppContext,
) {
    let state = LookState::default();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let window = cx.open_window(size(px(400.), px(300.)), {
        let (state, seen) = (state.clone(), seen.clone());
        move |_, cx| Widening {
            follower: cx.new(|_| Follower {
                state: state.clone(),
                seen,
            }),
            state,
            width: 100.,
        }
    });
    cx.run_until_parked();
    window
        .update(cx, |parent, _, cx| {
            parent.width = 200.;
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    let mut asked = Vec::new();
    for _ in 0..3 {
        cx.executor().advance_clock(ms(100));
        asked.push(
            window
                .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                .unwrap(),
        );
        cx.run_until_parked();
    }
    assert_eq!(asked, [1, 1, 0], "frames asked until it settles");
    let width = |width| Look::new().width(width);
    assert_eq!(
        seen.borrow().as_slice(),
        [
            (width(100.), width(100.)),
            (width(200.), width(100.)),
            (width(200.), width(150.)),
            (width(200.), width(200.)),
        ],
        "this frame's motion, from the first frame on, and the change's frame"
    );
}

#[gpui::test]
fn under_reduced_motion_a_look_keeps_its_fade_and_drops_its_movement(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let from = Look::new().width(100.).offset(0., 16.).opacity(0.);
    let (window, drawn) = open(cx, from, None, true);
    let state = window
        .update(cx, |cards, _, _| cards.owned.clone().unwrap())
        .unwrap();
    change(&window, cx, |cards| {
        cards.look = Look::new().width(200.).offset(0., 0.).opacity(1.);
    });
    assert_eq!(last(&drawn).size.width, px(200.), "the size at once");
    assert_eq!(after(100, &window, cx), 1, "the fade asks for frames");
    let (motion, now) = cx.update(|cx| state.inspect(cx)).unwrap();
    let halfway = motion.sample(now).value;
    assert_eq!(halfway.offset, Some((0., 0.)), "the offset at once");
    assert_eq!(halfway.opacity, Some(0.5), "the opacity on its tween");
    after(100, &window, cx);
    assert_eq!(after(16, &window, cx), 0, "settled once the fade is over");
}

#[gpui::test]
#[deny(unfulfilled_lint_expectations)]
fn a_look_left_unused_must_warn_and_never_moves(cx: &mut TestAppContext) {
    let state = LookState::default();
    // `#[must_use]` on `Looked` warns here. The `#[expect]` is the guard: without
    // the warning, `deny` fails the build, under `cargo test` as under clippy. The
    // assert checks that a look never drawn leaves its state empty.
    #[expect(unused_must_use, reason = "an element that is never drawn must warn")]
    div().look_with(&state, Look::new().width(100.), glide());
    assert!(cx.update(|cx| state.inspect(cx)).is_none(), "never drawn");
}
