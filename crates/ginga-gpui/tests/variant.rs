//! A parent's named look that its children follow, checked on GPUI's test
//! platform: each element's laid-out width, frame by frame.

use std::{
    cell::{Cell, RefCell},
    fmt::Write,
    rc::Rc,
    time::Duration,
};

use ginga_gpui::{Easing, Look, LookExt, LookState, OpenExt, Order, Transition, Tween, Variant};
use gpui::{
    AnyView, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render,
    StyleRefinement, Styled, TestAppContext, Window, WindowHandle, canvas, div, px, size,
};

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Closed,
    Open,
}

/// A linear tween, so the widths are exact.
fn glide() -> Tween {
    Tween::new(ms(100), Easing::Linear)
}

/// Each element's look for the name, widened by `extra` for a change of
/// look that has nothing to do with the name.
fn width(menu: Menu, extra: f32) -> Look {
    match menu {
        Menu::Closed => Look::new().width(extra),
        Menu::Open => Look::new().width(100. + extra),
    }
}

/// The width each element was laid out at in the last frame: the parent,
/// then the children.
type Widths = Rc<RefCell<[Pixels; 4]>>;

/// An element of `widths` at `slot`.
fn measured(slot: usize, widths: &Widths) -> gpui::Div {
    let widths = widths.clone();
    div().h(px(10.)).child(
        canvas(
            move |bounds: Bounds<Pixels>, _, _| widths.borrow_mut()[slot] = bounds.size.width,
            |_, (), _, _| {},
        )
        .size_full(),
    )
}

/// The three rows, each following `menu`, with its motion kept with its id
/// or in `states`.
fn rows(
    menu: &Variant<Menu>,
    widths: &Widths,
    extra: f32,
    states: Option<&[LookState; 3]>,
) -> gpui::Div {
    let name = menu.name();
    div().children((0..3u32).map(|n| {
        let row = measured(n as usize + 1, widths);
        let row = match states {
            Some(states) => row.look_with(&states[n as usize], width(name, extra), glide()),
            None => row.look(("row", n), width(name, extra), glide()),
        };
        row.follows(menu, n)
    }))
}

/// The children, in a view of their own.
struct Rows {
    menu: Variant<Menu>,
    widths: Widths,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        rows(&self.menu, &self.widths, 0., None)
    }
}

/// How the rows are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    /// By the panel's view, their motion kept with their ids.
    Inside,
    /// By the panel's view, their motion kept in a `LookState` each.
    Owned,
    /// By a cached view of their own.
    Cached,
}

/// A parent and three children inside it.
struct Panel {
    menu: Variant<Menu>,
    widths: Widths,
    cached: Option<Entity<Rows>>,
    states: Option<[LookState; 3]>,
    /// Widens every element, for a change of look that is not a change of name.
    extra: f32,
    /// How far open a box around the panel is, when there is one.
    opened: Option<f32>,
    /// The panel changes at once, with no motion.
    instant: bool,
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let children = match &self.cached {
            Some(view) => AnyView::from(view.clone())
                .cached(StyleRefinement::default())
                .into_any_element(),
            None => {
                rows(&self.menu, &self.widths, self.extra, self.states.as_ref()).into_any_element()
            }
        };
        // The rows are laid out inside the panel, so a panel that goes after
        // them hears when they end before it changes course.
        let panel = measured(0, &self.widths)
            .look(
                "panel",
                width(self.menu.name(), self.extra),
                if self.instant {
                    Transition::Instant
                } else {
                    glide().into()
                },
            )
            .leads(&self.menu)
            .child(children);
        match self.opened {
            Some(progress) => div()
                .child(panel)
                .opened("box", progress)
                .into_any_element(),
            None => panel.into_any_element(),
        }
    }
}

struct Opened<V: 'static = Panel> {
    window: WindowHandle<V>,
    menu: Variant<Menu>,
    widths: Widths,
}

fn open(cx: &mut TestAppContext, order: Order, drawn: Drawn) -> Opened {
    let menu = Variant::new(Menu::Closed).stagger(ms(50)).order(order);
    let widths = Widths::default();
    let window = cx.open_window(size(px(400.), px(300.)), {
        let (menu, widths) = (menu.clone(), widths.clone());
        move |_, cx: &mut Context<Panel>| Panel {
            cached: (drawn == Drawn::Cached).then(|| {
                cx.new(|_| Rows {
                    menu: menu.clone(),
                    widths: widths.clone(),
                })
            }),
            states: (drawn == Drawn::Owned).then(Default::default),
            menu,
            widths,
            extra: 0.,
            opened: None,
            instant: false,
        }
    });
    cx.run_until_parked();
    Opened {
        window,
        menu,
        widths,
    }
}

impl<V: 'static> Opened<V> {
    /// Moves the clock by `millis` and delivers the next frame; returns how
    /// many frame requests it answered.
    fn after(&self, millis: u64, cx: &mut TestAppContext) -> usize {
        cx.executor().advance_clock(ms(millis));
        let requests = self
            .window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap();
        cx.run_until_parked();
        requests
    }

    fn set(&self, name: Menu, cx: &mut TestAppContext) {
        cx.update(|cx| self.menu.set(name, cx));
        cx.run_until_parked();
    }
}

impl<V: 'static> Opened<V> {
    fn row(&self, t: u64) -> String {
        let mut row = format!("{t:>4}");
        for w in *self.widths.borrow() {
            write!(row, "  {:>4}", f32::from(w)).unwrap();
        }
        row + "\n"
    }

    /// Each element's width now and every 50 ms after, up to `until`.
    fn table(&self, until: u64, cx: &mut TestAppContext) -> String {
        let mut table = String::from("  ms  panel  row0  row1  row2\n") + &self.row(0);
        for t in (50..=until).step_by(50) {
            self.after(50, cx);
            table += &self.row(t);
        }
        table
    }

    /// Opens the menu and writes down the next 300 ms.
    fn schedule(&self, cx: &mut TestAppContext) -> String {
        self.set(Menu::Open, cx);
        self.table(300, cx)
    }
}

impl Opened {
    /// Opens the box around the panel to `progress`, and draws it.
    fn open_box(&self, progress: f32, cx: &mut TestAppContext) {
        self.window
            .update(cx, |panel, _, cx| {
                panel.opened = Some(progress);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
    }
}

const ROWS_AFTER_THE_PANEL: &str = "  ms  panel  row0  row1  row2
   0     0     0     0     0
  50    50     0     0     0
 100   100     0     0     0
 150   100    50     0     0
 200   100   100    50     0
 250   100   100   100    50
 300   100   100   100   100
";

const THE_PANEL_AFTER_ITS_ROWS: &str = "  ms  panel  row0  row1  row2
   0     0     0     0     0
  50     0    50     0     0
 100     0   100    50     0
 150     0   100   100    50
 200     0   100   100   100
 250    50   100   100   100
 300   100   100   100   100
";

#[gpui::test]
fn a_panel_laid_out_closed_on_its_change_waits_for_its_rows_once_open(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ChildrenFirst, Drawn::Inside);
    // Closed, the panel is laid out, to be measured, and never prepainted,
    // on the frame its name changes.
    menu.open_box(0., cx);
    menu.set(Menu::Open, cx);
    menu.after(50, cx);
    menu.open_box(1., cx);
    // Open 50 ms after the change, the panel still waits for its rows, as
    // it does when drawn all along: the table's 0 is the change's 50.
    assert_eq!(
        menu.table(250, cx),
        "  ms  panel  row0  row1  row2
   0     0    50     0     0
  50     0   100    50     0
 100     0   100   100    50
 150     0   100   100   100
 200    50   100   100   100
 250   100   100   100   100
"
    );
    // And it told the schedule when it ends: 300 ms after the change. The
    // handle's `Debug` is the one place that shows it: nothing public reads
    // a `ChildrenFirst` parent's end, and an accessor for one test would
    // grow the API. So this check is tied to the engine's `Debug` text, and
    // a rename of its field breaks it with no change in behavior.
    let variant = format!("{:?}", menu.menu);
    assert!(
        variant.contains("parent_ends: Some(300ms)"),
        "the panel's end is not on the schedule: {variant}"
    );
}

#[gpui::test]
fn a_panel_held_in_a_closed_box_asks_for_no_frame(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ChildrenFirst, Drawn::Inside);
    menu.open_box(0., cx);
    menu.set(Menu::Open, cx);
    // The rows move, measured and never drawn, until they settle.
    let frames: Vec<usize> = (0..10).map(|_| menu.after(50, cx)).collect();
    // Then nothing moves while the box stays closed, and nothing asks.
    assert_eq!(&frames[6..], [0, 0, 0, 0], "frames asked: {frames:?}");
    // Open, the panel goes at once: its rows ended long ago.
    menu.open_box(1., cx);
    assert_eq!(
        menu.table(150, cx),
        "  ms  panel  row0  row1  row2
   0     0   100   100   100
  50    50   100   100   100
 100   100   100   100   100
 150   100   100   100   100
"
    );
    assert_eq!(menu.after(16, cx), 0, "settled: no more frames");
}

#[gpui::test]
fn a_panel_held_in_a_closed_box_that_changes_at_once_is_drawn_changed(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ChildrenFirst, Drawn::Inside);
    menu.window
        .update(cx, |panel, _, _| panel.instant = true)
        .unwrap();
    menu.open_box(0., cx);
    menu.set(Menu::Open, cx);
    for _ in 0..10 {
        menu.after(50, cx);
    }
    // The frame that opens the box lays the panel out at its old look and
    // changes its course in prepaint, where it is settled at once: one more
    // frame draws it there.
    menu.open_box(1., cx);
    assert_eq!(menu.after(16, cx), 1, "a frame to draw the new look");
    assert_eq!(f32::from(menu.widths.borrow()[0]), 100., "drawn open");
    assert_eq!(menu.after(16, cx), 0, "settled: no more frames");
}

#[gpui::test]
fn the_rows_follow_the_panel_one_step_apart(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ParentFirst, Drawn::Inside);
    assert_eq!(menu.schedule(cx), ROWS_AFTER_THE_PANEL);
    assert_eq!(menu.after(16, cx), 0, "settled: no more frames");
}

#[gpui::test]
fn the_panel_goes_after_its_rows(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ChildrenFirst, Drawn::Inside);
    assert_eq!(menu.schedule(cx), THE_PANEL_AFTER_ITS_ROWS);
    assert_eq!(menu.after(16, cx), 0, "settled: no more frames");
}

#[gpui::test]
fn together_the_panel_moves_with_the_first_row(cx: &mut TestAppContext) {
    let menu = open(cx, Order::Together, Drawn::Inside);
    assert_eq!(
        menu.schedule(cx),
        "  ms  panel  row0  row1  row2
   0     0     0     0     0
  50    50    50     0     0
 100   100   100    50     0
 150   100   100   100    50
 200   100   100   100   100
 250   100   100   100   100
 300   100   100   100   100
"
    );
}

#[gpui::test]
fn rows_kept_in_look_states_follow_the_same_way(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ParentFirst, Drawn::Owned);
    assert_eq!(menu.schedule(cx), ROWS_AFTER_THE_PANEL);
}

#[gpui::test]
fn rows_in_a_cached_view_of_their_own_follow_too(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ParentFirst, Drawn::Cached);
    assert_eq!(menu.schedule(cx), ROWS_AFTER_THE_PANEL);
}

#[gpui::test]
fn a_panel_waits_for_rows_in_a_cached_view(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ChildrenFirst, Drawn::Cached);
    assert_eq!(menu.schedule(cx), THE_PANEL_AFTER_ITS_ROWS);
}

#[gpui::test]
fn a_change_of_look_without_a_new_name_goes_at_once(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ParentFirst, Drawn::Inside);
    menu.schedule(cx);
    menu.window
        .update(cx, |panel, _, cx| {
            panel.extra = 50.;
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        menu.table(100, cx),
        "  ms  panel  row0  row1  row2
   0   100   100   100   100
  50   125   125   125   125
 100   150   150   150   150
"
    );
}

#[gpui::test]
fn a_change_of_look_right_after_a_waiting_change_of_name_goes_at_once(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ChildrenFirst, Drawn::Inside);
    menu.set(Menu::Open, cx);
    // On the very next frame the look changes again, with the same name:
    // the panel has heard its name, so this change does not wait.
    menu.window
        .update(cx, |panel, _, cx| {
            panel.extra = 50.;
            cx.notify();
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        menu.table(150, cx),
        "  ms  panel  row0  row1  row2
   0     0     0     0     0
  50    75    75    75    75
 100   150   150   150   150
 150   150   150   150   150
"
    );
}

#[gpui::test]
fn a_name_set_back_midway_starts_the_schedule_again(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ParentFirst, Drawn::Inside);
    menu.set(Menu::Open, cx);
    menu.after(50, cx);
    // Halfway through the panel, the menu closes: the panel turns back at
    // once, and the rows, which had not moved, are told to stay closed.
    menu.set(Menu::Closed, cx);
    assert_eq!(
        menu.table(250, cx),
        "  ms  panel  row0  row1  row2
   0    50     0     0     0
  50    25     0     0     0
 100     0     0     0     0
 150     0     0     0     0
 200     0     0     0     0
 250     0     0     0     0
"
    );
}

#[gpui::test]
fn reduced_motion_changes_every_element_at_once(cx: &mut TestAppContext) {
    let menu = open(cx, Order::ParentFirst, Drawn::Inside);
    cx.update(|cx| cx.set_reduce_motion(true));
    let table = menu.schedule(cx);
    assert!(
        table.contains("   0   100   100   100   100\n"),
        "no schedule under reduced motion:\n{table}"
    );
}

#[gpui::test]
fn it_opens_panel_first_and_closes_rows_first(cx: &mut TestAppContext) {
    // Built together: each change says its own order.
    let menu = open(cx, Order::Together, Drawn::Inside);
    cx.update(|cx| menu.menu.set_in_order(Menu::Open, Order::ParentFirst, cx));
    cx.run_until_parked();
    assert_eq!(menu.table(300, cx), ROWS_AFTER_THE_PANEL);
    cx.update(|cx| {
        menu.menu
            .set_in_order(Menu::Closed, Order::ChildrenFirst, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        menu.table(300, cx),
        "  ms  panel  row0  row1  row2
   0   100   100   100   100
  50   100    50   100   100
 100   100     0    50   100
 150   100     0     0    50
 200   100     0     0     0
 250    50     0     0     0
 300     0     0     0     0
"
    );
    // A plain set goes back to the order the variant was built with.
    menu.set(Menu::Open, cx);
    assert_eq!(
        menu.table(100, cx),
        "  ms  panel  row0  row1  row2
   0     0     0     0     0
  50    50    50     0     0
 100   100   100    50     0
"
    );
}

/// A panel that goes after its rows, with a probe inside it that moves the
/// clock once in its prepaint, as a heavy window's layout pass does between
/// the panel's layout and its prepaint.
struct Slow {
    menu: Variant<Menu>,
    widths: Widths,
    /// How far the probe moves the clock on the next frame.
    lag: Rc<Cell<Duration>>,
}

impl Render for Slow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let lag = self.lag.clone();
        let probe = canvas(
            move |_, _, cx| {
                let lag = lag.take();
                if !lag.is_zero() {
                    cx.background_executor().advance_clock(lag);
                }
            },
            |_, (), _, _| {},
        );
        measured(0, &self.widths)
            .look("panel", width(self.menu.name(), 0.), glide())
            .leads(&self.menu)
            .child(rows(&self.menu, &self.widths, 0., None))
            .child(probe)
    }
}

#[gpui::test]
fn a_panel_after_its_rows_counts_its_delay_from_its_layout(cx: &mut TestAppContext) {
    let menu = Variant::new(Menu::Closed)
        .stagger(ms(50))
        .order(Order::ChildrenFirst);
    let widths = Widths::default();
    let lag = Rc::new(Cell::new(Duration::ZERO));
    let window = cx.open_window(size(px(400.), px(300.)), {
        let (menu, widths, lag) = (menu.clone(), widths.clone(), lag.clone());
        move |_, _| Slow { menu, widths, lag }
    });
    cx.run_until_parked();
    // On the frame the name changes, 20 ms pass between the panel's layout
    // and its prepaint.
    lag.set(ms(20));
    cx.update(|cx| menu.set(Menu::Open, cx));
    cx.run_until_parked();
    assert!(lag.get().is_zero(), "the probe moved the clock");
    // The last row ends 200 ms after the change, so the panel starts then,
    // and is halfway 250 ms after it. Started from the time read in
    // prepaint, it would start 20 ms early, and be at 70.
    cx.executor().advance_clock(ms(230));
    window
        .update(cx, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(f32::from(widths.borrow()[0]), 50.);
}

#[gpui::test]
fn the_schedule_keeps_its_steps_when_its_clock_and_the_elements_differ(cx: &mut TestAppContext) {
    // The elements start their clocks when the window opens; the variant's
    // starts at its first change, 1 s later. Each delay and each end is moved
    // from one clock to the other, so the steps are the same as when both
    // clocks start together.
    let rows_first = open(cx, Order::ChildrenFirst, Drawn::Inside);
    rows_first.after(1000, cx);
    assert_eq!(rows_first.schedule(cx), THE_PANEL_AFTER_ITS_ROWS);
    let panel_first = open(cx, Order::ParentFirst, Drawn::Inside);
    panel_first.after(1000, cx);
    assert_eq!(panel_first.schedule(cx), ROWS_AFTER_THE_PANEL);
}

/// A panel whose rows are drawn only while it is open, each arriving from
/// the closed look; the panel and the rows are each drawn only once their
/// flag is up.
struct Mounted {
    menu: Variant<Menu>,
    widths: Widths,
    panel_shown: bool,
    rows_shown: bool,
    /// The panel comes in from the closed look too.
    panel_from: bool,
}

impl Render for Mounted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let name = self.menu.name();
        let shown = self.rows_shown && name == Menu::Open;
        let rows = div().children((0..3u32).filter(|_| shown).map(|n| {
            measured(n as usize + 1, &self.widths)
                .look(("row", n), width(name, 0.), glide())
                .from(width(Menu::Closed, 0.))
                .follows(&self.menu, n)
        }));
        let panel = measured(0, &self.widths).look("panel", width(name, 0.), glide());
        let panel = if self.panel_from {
            panel.from(width(Menu::Closed, 0.))
        } else {
            panel
        };
        div().children(
            self.panel_shown
                .then(|| panel.leads(&self.menu).child(rows)),
        )
    }
}

fn mounted(cx: &mut TestAppContext, name: Menu, order: Order) -> Opened<Mounted> {
    let menu = Variant::new(name).stagger(ms(50)).order(order);
    let widths = Widths::default();
    let window = cx.open_window(size(px(400.), px(300.)), {
        let (menu, widths) = (menu.clone(), widths.clone());
        move |_, _| Mounted {
            menu,
            widths,
            panel_shown: true,
            rows_shown: true,
            panel_from: false,
        }
    });
    cx.run_until_parked();
    Opened {
        window,
        menu,
        widths,
    }
}

impl Opened<Mounted> {
    /// Changes what is drawn, and draws it.
    fn draw(&self, change: impl FnOnce(&mut Mounted), cx: &mut TestAppContext) {
        self.window
            .update(cx, |view, _, cx| {
                change(view);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
    }
}

#[gpui::test]
fn rows_that_appear_with_the_change_follow_its_schedule(cx: &mut TestAppContext) {
    let menu = mounted(cx, Menu::Closed, Order::ParentFirst);
    assert_eq!(menu.schedule(cx), ROWS_AFTER_THE_PANEL);
    assert_eq!(menu.after(16, cx), 0, "settled: no more frames");
}

#[gpui::test]
fn a_panel_waits_for_rows_that_appear_with_the_change(cx: &mut TestAppContext) {
    let menu = mounted(cx, Menu::Closed, Order::ChildrenFirst);
    assert_eq!(menu.schedule(cx), THE_PANEL_AFTER_ITS_ROWS);
}

#[gpui::test]
fn rows_that_appear_after_their_place_come_in_at_once(cx: &mut TestAppContext) {
    let menu = mounted(cx, Menu::Closed, Order::ParentFirst);
    menu.draw(|view| view.rows_shown = false, cx);
    menu.set(Menu::Open, cx);
    for _ in 0..20 {
        menu.after(50, cx);
    }
    // A second after the change, every place has passed.
    menu.draw(|view| view.rows_shown = true, cx);
    assert_eq!(
        menu.table(150, cx),
        "  ms  panel  row0  row1  row2
   0   100     0     0     0
  50   100    50    50    50
 100   100   100   100   100
 150   100   100   100   100
"
    );
}

#[gpui::test]
fn a_panel_that_appears_late_with_its_rows_plays_the_schedule_again(cx: &mut TestAppContext) {
    let menu = mounted(cx, Menu::Closed, Order::ParentFirst);
    menu.draw(|view| view.panel_shown = false, cx);
    menu.set(Menu::Open, cx);
    for _ in 0..20 {
        menu.after(50, cx);
    }
    // Drawn a second after the change, the panel comes in from `.from` at
    // once and tells the schedule when it ends: its rows follow it.
    menu.draw(
        |view| {
            view.panel_shown = true;
            view.panel_from = true;
        },
        cx,
    );
    assert_eq!(menu.table(300, cx), ROWS_AFTER_THE_PANEL);
}

#[gpui::test]
fn rows_on_a_variant_that_never_changed_are_there_at_once(cx: &mut TestAppContext) {
    // Drawn open from the start, the rows come in from `.from` together,
    // with no place in a schedule that never ran.
    let menu = mounted(cx, Menu::Open, Order::ParentFirst);
    assert_eq!(
        menu.table(150, cx),
        "  ms  panel  row0  row1  row2
   0   100     0     0     0
  50   100    50    50    50
 100   100   100   100   100
 150   100   100   100   100
"
    );
}
