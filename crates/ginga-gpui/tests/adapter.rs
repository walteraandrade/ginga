//! What the adapter promises, checked on GPUI's test platform: a clock the
//! test moves, frames the test delivers, and no display.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use ginga_gpui::{Animate, Easing, Island, Motion, Phase, Presence, Spring, Tween};
use gpui::{
    AnyElement, AppContext, Context, IntoElement, ParentElement, Pixels, Render, StyleRefinement,
    Styled, TestAppContext, Window, WindowHandle, div, point, px, size,
};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A linear tween, so the values are exact.
fn glide() -> Tween {
    Tween::new(ms(200), Easing::Linear)
}

/// Delivers the next frame to `window`, as the platform would, and returns how
/// many frame requests it answered.
fn next_frame<V: Render>(window: &WindowHandle<V>, cx: &mut TestAppContext) -> usize {
    let requests = window
        .update(cx, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap();
    cx.run_until_parked();
    requests
}

/// A view that moves a width toward its target and writes down each value it drew.
struct Panel {
    width: Motion<Pixels>,
    target: Pixels,
    /// How long the glide waits before it starts.
    delay: Duration,
    drawn: Rc<RefCell<Vec<Pixels>>>,
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self
            .width
            .toward(self.target, glide().delay(self.delay), window, cx);
        self.drawn.borrow_mut().push(width);
        div().w(width)
    }
}

fn open_panel(cx: &mut TestAppContext) -> (WindowHandle<Panel>, Rc<RefCell<Vec<Pixels>>>) {
    let drawn = Rc::new(RefCell::new(Vec::new()));
    let window = cx.open_window(size(px(400.), px(300.)), {
        let drawn = drawn.clone();
        move |_, _| Panel {
            width: Motion::at(px(0.)),
            target: px(0.),
            delay: Duration::ZERO,
            drawn,
        }
    });
    cx.run_until_parked();
    (window, drawn)
}

fn set_target(window: &WindowHandle<Panel>, target: Pixels, cx: &mut TestAppContext) {
    window
        .update(cx, |panel, _, cx| {
            panel.target = target;
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
}

#[gpui::test]
fn toward_draws_the_engines_value_for_the_frames_time(cx: &mut TestAppContext) {
    let (window, drawn) = open_panel(cx);
    set_target(&window, px(100.), cx);
    assert_eq!(*drawn.borrow().last().unwrap(), px(0.));

    cx.executor().advance_clock(ms(50));
    assert_eq!(
        next_frame(&window, cx),
        1,
        "a moving value asks for a frame"
    );
    assert_eq!(*drawn.borrow().last().unwrap(), px(25.), "at 50 ms");

    cx.executor().advance_clock(ms(100));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(*drawn.borrow().last().unwrap(), px(75.), "at 150 ms");

    cx.executor().advance_clock(ms(50));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(
        *drawn.borrow().last().unwrap(),
        px(100.),
        "settled exactly on the target, at 200 ms"
    );

    let frames = drawn.borrow().len();
    assert_eq!(
        next_frame(&window, cx),
        0,
        "a settled value asks for no frame"
    );
    assert_eq!(drawn.borrow().len(), frames, "and nothing is drawn again");
}

#[gpui::test]
fn inspecting_before_the_first_frame_leaves_the_clock_unstarted(cx: &mut TestAppContext) {
    let mut width = Motion::at(0.);
    // Held mutably, as a view's own field is, it is read the same way.
    let held = &mut width;
    assert_eq!(cx.update(|cx| held.inspect(cx).1), Duration::ZERO);
    cx.executor().advance_clock(ms(100));
    assert_eq!(
        cx.update(|cx| width.inspect(cx).1),
        Duration::ZERO,
        "no frame drew it, so its clock has not started"
    );
}

#[gpui::test]
fn inspecting_after_a_frame_gives_the_time_on_its_clock(cx: &mut TestAppContext) {
    let (window, _) = open_panel(cx);
    cx.executor().advance_clock(ms(30));
    let now = window
        .update(cx, |panel, _, cx| panel.width.inspect(cx).1)
        .unwrap();
    assert_eq!(now, ms(30), "counted from the first frame that drew it");
}

#[gpui::test]
fn toward_moves_at_once_under_reduced_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, drawn) = open_panel(cx);
    set_target(&window, px(100.), cx);
    assert_eq!(*drawn.borrow().last().unwrap(), px(100.));
    assert_eq!(next_frame(&window, cx), 0);
}

#[gpui::test]
fn toward_keeps_the_delay_under_reduced_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, drawn) = open_panel(cx);
    window
        .update(cx, |panel, _, _| panel.delay = ms(160))
        .unwrap();
    set_target(&window, px(100.), cx);
    assert_eq!(*drawn.borrow().last().unwrap(), px(0.), "it holds still");
    cx.executor().advance_clock(ms(150));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(*drawn.borrow().last().unwrap(), px(0.));
    cx.executor().advance_clock(ms(10));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(*drawn.borrow().last().unwrap(), px(100.), "then at once");
    assert_eq!(next_frame(&window, cx), 0, "and settled");
}

#[gpui::test]
fn show_keeps_its_delay_under_reduced_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, drawn) = open_toaster(cx);
    window
        .update(cx, |toaster, _, cx| {
            toaster.toast.show(Rc::new(()), glide().delay(ms(100)), cx);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(last(&drawn), Some((Phase::Entering, 0.0)));
    cx.executor().advance_clock(ms(100));
    next_frame(&window, cx);
    assert_eq!(last(&drawn), Some((Phase::Present, 1.0)));
}

/// Each frame of a presence: its phase and progress, or nothing drawn.
type Drawn = Rc<RefCell<Vec<Option<(Phase, f32)>>>>;

/// A view that shows a toast through a presence and writes down each frame of it.
struct Toaster {
    /// The content counts how many of it are alive.
    toast: Presence<Rc<()>>,
    drawn: Drawn,
}

impl Render for Toaster {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self
            .toast
            .frame(window, cx)
            .map(|shown| (shown.phase(), shown.progress()));
        self.drawn.borrow_mut().push(shown);
        div()
    }
}

fn open_toaster(cx: &mut TestAppContext) -> (WindowHandle<Toaster>, Drawn) {
    let drawn = Rc::new(RefCell::new(Vec::new()));
    let window = cx.open_window(size(px(400.), px(300.)), {
        let drawn = drawn.clone();
        move |_, _| Toaster {
            toast: Presence::absent(),
            drawn,
        }
    });
    cx.run_until_parked();
    (window, drawn)
}

/// Shows the toast with `content`, and lets the window catch up.
fn show_toast(window: &WindowHandle<Toaster>, content: Rc<()>, cx: &mut TestAppContext) {
    window
        .update(cx, |toaster, _, cx| {
            toaster.toast.show(content, glide(), cx);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
}

/// Hides the toast, and lets the window catch up.
fn hide_toast(window: &WindowHandle<Toaster>, cx: &mut TestAppContext) {
    window
        .update(cx, |toaster, _, cx| {
            toaster.toast.hide(glide(), cx);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
}

fn last(drawn: &Drawn) -> Option<(Phase, f32)> {
    *drawn.borrow().last().unwrap()
}

#[gpui::test]
fn a_presence_lets_go_of_its_content_once_the_way_out_is_over(cx: &mut TestAppContext) {
    let (window, drawn) = open_toaster(cx);
    let alive = Rc::new(());
    show_toast(&window, alive.clone(), cx);
    assert_eq!(last(&drawn), Some((Phase::Entering, 0.0)));
    cx.executor().advance_clock(ms(100));
    assert_eq!(
        next_frame(&window, cx),
        1,
        "an arriving toast asks for a frame"
    );
    assert_eq!(last(&drawn), Some((Phase::Entering, 0.5)));
    cx.executor().advance_clock(ms(100));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(last(&drawn), Some((Phase::Present, 1.0)));
    assert_eq!(
        next_frame(&window, cx),
        0,
        "a present toast asks for no frame"
    );

    hide_toast(&window, cx);
    cx.executor().advance_clock(ms(100));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(last(&drawn), Some((Phase::Exiting, 0.5)));
    assert_eq!(Rc::strong_count(&alive), 2, "kept while it leaves");

    cx.executor().advance_clock(ms(100));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(
        last(&drawn),
        None,
        "nothing to draw once the way out is over"
    );
    assert_eq!(Rc::strong_count(&alive), 1, "the content is dropped");
    assert_eq!(next_frame(&window, cx), 0);
}

std::thread_local! {
    static EASED: Cell<usize> = const { Cell::new(0) };
}

/// A linear easing that counts, on this thread, each time it is asked: once
/// for each read of a moving tween.
fn counted(progress: f32) -> f32 {
    EASED.set(EASED.get() + 1);
    progress
}

#[gpui::test]
fn a_presence_reads_its_amount_once_a_frame(cx: &mut TestAppContext) {
    let fade = Tween::new(ms(200), Easing::Custom(counted));
    let (window, drawn) = open_toaster(cx);
    window
        .update(cx, |toaster, _, cx| {
            toaster.toast.show(Rc::new(()), fade, cx);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(ms(100));
    EASED.take();
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(last(&drawn), Some((Phase::Entering, 0.5)));
    assert_eq!(EASED.take(), 1, "arriving");

    window
        .update(cx, |toaster, _, cx| {
            toaster.toast.hide(fade, cx);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    cx.executor().advance_clock(ms(50));
    EASED.take();
    next_frame(&window, cx);
    assert_eq!(last(&drawn), Some((Phase::Exiting, 0.375)));
    assert_eq!(EASED.take(), 1, "leaving");
}

#[gpui::test]
fn show_and_hide_move_at_once_under_reduced_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (window, drawn) = open_toaster(cx);
    let alive = Rc::new(());
    show_toast(&window, alive.clone(), cx);
    assert_eq!(last(&drawn), Some((Phase::Present, 1.0)));
    assert_eq!(next_frame(&window, cx), 0);

    hide_toast(&window, cx);
    assert_eq!(last(&drawn), None);
    assert_eq!(Rc::strong_count(&alive), 1);
    assert_eq!(next_frame(&window, cx), 0);
}

/// The toast's sample and wanted content, read from `&self` with no window.
fn read_toast(
    window: &WindowHandle<Toaster>,
    cx: &mut TestAppContext,
) -> (Option<(Phase, f32)>, bool) {
    window
        .update(cx, |toaster, _, cx| {
            let sample = toaster
                .toast
                .sample(cx)
                .map(|shown| (shown.phase, shown.progress));
            (sample, toaster.toast.wanted().is_some())
        })
        .unwrap()
}

#[gpui::test]
fn a_presence_is_read_without_a_window_as_its_frame_would_be(cx: &mut TestAppContext) {
    let (window, drawn) = open_toaster(cx);
    assert_eq!(read_toast(&window, cx), (None, false));
    show_toast(&window, Rc::new(()), cx);
    cx.executor().advance_clock(ms(100));
    assert_eq!(
        read_toast(&window, cx),
        (Some((Phase::Entering, 0.5)), true),
        "halfway in, between frames"
    );
    assert_eq!(
        next_frame(&window, cx),
        1,
        "the arriving toast asked for its one frame"
    );
    assert_eq!(
        last(&drawn),
        Some((Phase::Entering, 0.5)),
        "the frame agrees"
    );

    hide_toast(&window, cx);
    assert_eq!(
        read_toast(&window, cx),
        (Some((Phase::Exiting, 0.5)), false),
        "not wanted from the moment it is hidden, though still drawn, from halfway"
    );
}

#[gpui::test]
fn a_presence_made_leaving_starts_fully_here_on_its_way_out(cx: &mut TestAppContext) {
    let (window, drawn) = open_toaster(cx);
    let alive = Rc::new(());
    make_leaving(&window, alive.clone(), cx);
    cx.run_until_parked();
    assert_eq!(last(&drawn), Some((Phase::Exiting, 1.0)));
    assert_eq!(
        read_toast(&window, cx),
        (Some((Phase::Exiting, 1.0)), false),
        "sampled as drawn, and never wanted"
    );
    cx.executor().advance_clock(ms(200));
    assert_eq!(next_frame(&window, cx), 1);
    assert_eq!(last(&drawn), None, "gone once its way out is over");
    assert_eq!(Rc::strong_count(&alive), 1, "the content is dropped");
    assert_eq!(next_frame(&window, cx), 0, "and no frame is asked for");
}

#[gpui::test]
fn a_presence_made_leaving_counts_its_way_out_from_when_it_was_made(cx: &mut TestAppContext) {
    let (window, drawn) = open_toaster(cx);
    make_leaving(&window, Rc::new(()), cx);
    cx.executor().advance_clock(ms(100));
    assert_eq!(read_toast(&window, cx).0, Some((Phase::Exiting, 0.5)));
    next_frame(&window, cx);
    assert_eq!(
        last(&drawn),
        Some((Phase::Exiting, 0.5)),
        "drawn first halfway out"
    );
}

/// Replaces the toast with one that only leaves, without drawing it.
fn make_leaving(window: &WindowHandle<Toaster>, content: Rc<()>, cx: &mut TestAppContext) {
    window
        .update(cx, |toaster, _, cx| {
            toaster.toast = Presence::leaving(content, glide(), cx);
            cx.notify();
        })
        .unwrap();
}

#[gpui::test]
fn a_presence_made_leaving_under_reduced_motion_is_gone_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let gone = cx.update(|cx| Presence::leaving((), glide(), cx).sample(cx).is_none());
    assert!(gone);
}

/// A view that is expensive to draw, and counts how often it is.
struct Heavy {
    renders: Rc<Cell<usize>>,
}

impl Render for Heavy {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div()
    }
}

struct Dot {
    x: Motion<Pixels>,
    target: Pixels,
    renders: Rc<Cell<usize>>,
}

/// A heavy view, cached, with an island beside it. It counts its own renders.
struct Page {
    heavy: gpui::Entity<Heavy>,
    dot: gpui::Entity<Island<Dot>>,
    renders: Rc<Cell<usize>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div()
            .child(self.heavy.clone().cached(StyleRefinement::default()))
            .child(self.dot.clone())
    }
}

#[gpui::test]
fn an_island_is_drawn_on_the_next_frame_and_the_cached_view_beside_it_is_not(
    cx: &mut TestAppContext,
) {
    let heavy_renders = Rc::new(Cell::new(0));
    let dot_renders = Rc::new(Cell::new(0));
    let page_renders = Rc::new(Cell::new(0));
    let window = cx.open_window(size(px(400.), px(300.)), {
        let heavy_renders = heavy_renders.clone();
        let dot_renders = dot_renders.clone();
        let page_renders = page_renders.clone();
        move |_, cx| Page {
            renders: page_renders,
            heavy: cx.new(|_| Heavy {
                renders: heavy_renders,
            }),
            dot: cx.new(|_| {
                let dot = Dot {
                    x: Motion::at(px(0.)),
                    target: px(0.),
                    renders: dot_renders,
                };
                Island::new(dot, |dot, window, cx| -> AnyElement {
                    dot.renders.set(dot.renders.get() + 1);
                    let x = dot.x.toward(dot.target, glide(), window, cx);
                    div().w(x).into_any_element()
                })
            }),
        }
    });
    cx.run_until_parked();
    assert_eq!((heavy_renders.get(), dot_renders.get()), (1, 1));

    let dot = window.update(cx, |page, _, _| page.dot.clone()).unwrap();
    dot.update(cx, |island, cx| {
        island.state_mut().target = px(100.);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(dot_renders.get(), 2);
    let page_before = page_renders.get();

    for _ in 0..3 {
        cx.executor().advance_clock(ms(16));
        assert_eq!(next_frame(&window, cx), 1);
    }
    assert_eq!(dot_renders.get(), 5, "the island is drawn on each frame");
    assert_eq!(
        page_renders.get(),
        page_before + 3,
        "the view above it is drawn on each frame too"
    );
    assert_eq!(heavy_renders.get(), 1, "the cached view beside it is not");
}

/// The same heavy view, drawing the moving dot itself: no island.
struct HeavyWithDot {
    renders: Rc<Cell<usize>>,
    x: Motion<Pixels>,
    target: Pixels,
}

impl Render for HeavyWithDot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        let x = self.x.toward(self.target, glide(), window, cx);
        div().child(div().w(x))
    }
}

#[gpui::test]
fn without_an_island_the_heavy_view_is_drawn_on_every_frame_of_its_motion(cx: &mut TestAppContext) {
    let renders = Rc::new(Cell::new(0));
    let window = cx.open_window(size(px(400.), px(300.)), {
        let renders = renders.clone();
        move |_, _| HeavyWithDot {
            renders,
            x: Motion::at(px(0.)),
            target: px(0.),
        }
    });
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            view.target = px(100.);
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    let before = renders.get();

    for _ in 0..3 {
        cx.executor().advance_clock(ms(16));
        assert_eq!(next_frame(&window, cx), 1);
    }
    assert_eq!(
        renders.get(),
        before + 3,
        "the heavy view is drawn again on each frame: what the island saves"
    );
}

#[test]
fn stand_ins_keep_each_axis_and_stop_a_tenth_of_a_pixel_away() {
    let at = point(px(3.), px(7.));
    assert_eq!(gpui::Point::from_repr(at.to_repr()), at);
    let area = size(px(30.), px(70.));
    assert_eq!(gpui::Size::from_repr(area.to_repr()), area);

    // The same spring over the same distance: in pixels it is done when it is
    // a tenth of a pixel away, sooner than a plain number that counts thousandths.
    let mut pixels = ginga::Motion::at(px(0.).to_repr());
    pixels.set_target(px(100.).to_repr(), Spring::SMOOTH, ms(0));
    let mut number = ginga::Motion::at(0.0_f32);
    number.set_target(100.0, Spring::SMOOTH, ms(0));
    let (in_pixels, as_number) = (pixels.settles_at().unwrap(), number.settles_at().unwrap());
    assert!(in_pixels < as_number, "{in_pixels:?} against {as_number:?}");
    assert_eq!(Pixels::from_repr(pixels.sample(in_pixels).value), px(100.));
}

#[test]
fn a_gpui_color_moves_through_the_colors_between() {
    use gpui::{Hsla, Rgba, rgb};
    let red: Rgba = rgb(0x00ff_0000);
    let blue: Hsla = rgb(0x0000_00ff).into();
    let mut motion = ginga::Motion::at(Animate::to_repr(red));
    motion.set_target(blue.to_repr(), glide(), ms(0));
    let middle = Rgba::from_repr(motion.sample(ms(100)).value);
    assert_eq!(middle.g, 0.0, "red to blue never turns green");
    assert!((middle.r - 0.735).abs() < 1e-3 && (middle.b - 0.735).abs() < 1e-3);
    assert_eq!(
        Hsla::from_repr(motion.sample(ms(200)).value),
        Hsla::from_repr(blue.to_repr())
    );
}
