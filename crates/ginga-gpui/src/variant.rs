//! A parent's named look that its children follow: the handle a view keeps
//! and passes down to each element.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use ginga::Order;
use gpui::{App, EntityId};

use crate::Clock;

/// Which named look a parent shows, kept by the view and handed by hand to
/// the parent and to each child that follows it. A [`ginga::Variant`] read
/// on the frame's clock.
///
/// The parent declares its look with [`Looked::leads`](crate::Looked::leads)
/// and each child with [`Looked::follows`](crate::Looked::follows), giving
/// its place. Each one picks its own look for [`name`](Self::name). When the
/// name changes with [`set`](Self::set), each starts toward its new look at
/// its place in the schedule, and the views that drew them are rendered
/// again, cached ones too.
///
/// ```
/// # use std::time::Duration;
/// # use ginga_gpui::{Look, LookExt, Order, Spring, Variant};
/// # use gpui::{Context, IntoElement, ParentElement, Render, Window, div};
/// #[derive(Clone, Copy, PartialEq)]
/// enum Menu { Hidden, Shown }
///
/// # struct Menus { menu: Variant<Menu> }
/// # impl Menus {
/// # fn new() -> Self {
/// # let ms = Duration::from_millis;
/// // In the view's state:
/// let menu = Variant::new(Menu::Hidden).stagger(ms(40)).order(Order::ParentFirst);
/// # Self { menu }
/// # }
/// # }
/// # impl Render for Menus {
/// # fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
///
/// // While rendering:
/// let shown = self.menu.name() == Menu::Shown;
/// div()
///     .look("menu", Look::new().opacity(if shown { 1. } else { 0. }), Spring::SNAPPY)
///     .leads(&self.menu)
///     .children((0..3).map(|n| {
///         let row = if shown { Look::new().offset(0., 0.).opacity(1.) } else { Look::new().offset(0., 8.).opacity(0.) };
///         div().look(("row", n), row, Spring::SNAPPY).follows(&self.menu, n)
///     }))
/// # }
/// # }
/// # impl Menus {
/// # fn open(&mut self, cx: &mut Context<Self>) {
///
/// // On a click:
/// self.menu.set(Menu::Shown, cx);
/// # }
/// # }
/// ```
///
/// Clones share one variant. Under reduced motion the schedule is dropped:
/// each element keeps only its fades, as any look does, after only its own
/// transition's delay.
#[derive(Debug)]
pub struct Variant<N>(Rc<RefCell<State<N>>>);

impl<N> Clone for Variant<N> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

#[derive(Debug)]
struct State<N> {
    variant: ginga::Variant<N>,
    /// How many times the name has changed: an element changes course on
    /// the schedule only for the first change of look after a new name.
    changes: u64,
    clock: Clock,
    /// The views that drew an element of this variant since the name last
    /// changed: they are rendered again when it changes.
    views: Vec<EntityId>,
}

impl<N: Copy + PartialEq + 'static> Variant<N> {
    /// A parent showing `name`, with its children all together and the
    /// parent with them.
    #[must_use]
    pub fn new(name: N) -> Self {
        Self(Rc::new(RefCell::new(State {
            variant: ginga::Variant::new(name),
            changes: 0,
            clock: Clock::default(),
            views: Vec::new(),
        })))
    }

    /// The same variant, with each child starting `step` after the one before.
    #[must_use]
    pub fn stagger(self, step: Duration) -> Self {
        self.change(|variant| variant.stagger(step));
        self
    }

    /// The same variant, with the parent and its children in `order`.
    #[must_use]
    pub fn order(self, order: Order) -> Self {
        self.change(|variant| variant.order(order));
        self
    }

    fn change(&self, f: impl FnOnce(ginga::Variant<N>) -> ginga::Variant<N>) {
        let mut state = self.0.borrow_mut();
        state.variant = f(state.variant);
    }

    /// The name the parent shows.
    #[must_use]
    pub fn name(&self) -> N {
        self.0.borrow().variant.name()
    }

    /// Shows `name` from this frame. A new name renders again every view that
    /// drew an element of this variant; the same name changes nothing.
    pub fn set(&self, name: N, cx: &mut App) {
        self.show(cx, |variant, now| variant.set(name, now));
    }

    /// Shows `name` from this frame, as [`set`](Self::set) does, with the
    /// parent and its children in `order` for this change only: a menu that
    /// opens with [`Order::ParentFirst`] and closes with
    /// [`Order::ChildrenFirst`]. The order given to [`order`](Self::order)
    /// stays the one for `set`.
    ///
    /// ```
    /// # use ginga_gpui::{Order, Variant};
    /// # use gpui::Context;
    /// # #[derive(Clone, Copy, PartialEq)]
    /// # enum Menu { Hidden, Shown }
    /// # struct Menus { menu: Variant<Menu> }
    /// # impl Menus {
    /// # fn toggle(&mut self, cx: &mut Context<Self>) {
    /// // On a click:
    /// let (name, order) = match self.menu.name() {
    ///     Menu::Hidden => (Menu::Shown, Order::ParentFirst),
    ///     Menu::Shown => (Menu::Hidden, Order::ChildrenFirst),
    /// };
    /// self.menu.set_in_order(name, order, cx);
    /// # }
    /// # }
    /// ```
    pub fn set_in_order(&self, name: N, order: Order, cx: &mut App) {
        self.show(cx, |variant, now| variant.set_in_order(name, order, now));
    }

    /// Changes the name with `set` at this frame's time and, if it changed,
    /// renders again every view that drew an element of this variant.
    fn show(&self, cx: &mut App, set: impl FnOnce(&mut ginga::Variant<N>, Duration) -> bool) {
        let mut views = {
            let mut state = self.0.borrow_mut();
            let now = state.clock.now(cx);
            if !set(&mut state.variant, now) {
                return;
            }
            state.changes += 1;
            std::mem::take(&mut state.views)
        };
        // Notifying renders nothing yet, so no view registers meanwhile.
        for view in views.drain(..) {
            cx.notify(view);
        }
        // The buffer is kept for the views to register in again.
        self.0.borrow_mut().views = views;
    }

    /// The schedule an element of this variant reads.
    pub(crate) fn schedule(&self) -> Rc<dyn Schedule> {
        self.0.clone()
    }
}

/// Where an element stands in a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Leads,
    Follows(u32),
}

/// A variant as an element reads it, whatever its names are.
pub(crate) trait Schedule {
    /// The time on the variant's clock at `instant`: the frame's time, read
    /// once by the element and handed to [`delay`](Self::delay) and
    /// [`ends`](Self::ends).
    fn time_at(&self, instant: Instant) -> Duration;
    /// How long from `now`, a time on the variant's clock, the element
    /// should wait before it starts.
    fn delay(&self, role: Role, now: Duration) -> Duration;
    /// The element will be settled at `at`, a time on the variant's clock.
    fn ends(&self, role: Role, at: Duration);
    /// The element starts only once its children said when they end, so it
    /// changes course after they are laid out.
    fn waits_for_children(&self, role: Role) -> bool;
    /// `view` drew an element of this variant.
    fn drawn_by(&self, view: EntityId);
    /// How many times the name has changed.
    fn changes(&self) -> u64;
}

impl<N: Copy + PartialEq> Schedule for RefCell<State<N>> {
    fn time_at(&self, instant: Instant) -> Duration {
        self.borrow_mut().clock.at(instant)
    }

    fn delay(&self, role: Role, now: Duration) -> Duration {
        let state = self.borrow();
        match role {
            Role::Leads => state.variant.parent_delay(now),
            Role::Follows(index) => state.variant.child_delay(index, now),
        }
    }

    fn ends(&self, role: Role, at: Duration) {
        let mut state = self.borrow_mut();
        match role {
            Role::Leads => state.variant.parent_ends(at),
            Role::Follows(_) => state.variant.child_ends(at),
        }
    }

    fn waits_for_children(&self, role: Role) -> bool {
        role == Role::Leads && self.borrow().variant.parent_waits_for_children()
    }

    fn drawn_by(&self, view: EntityId) {
        let mut state = self.borrow_mut();
        // Elements of one view come in a row: the last is checked first.
        if state.views.last() != Some(&view) && !state.views.contains(&view) {
            state.views.push(view);
        }
    }

    fn changes(&self) -> u64 {
        self.borrow().changes
    }
}
