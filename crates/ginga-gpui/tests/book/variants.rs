//! `book/src/gpui/variants.md`.

// ANCHOR: uses
use ginga_gpui::{Look, LookExt, Order, Spring, Variant};
use gpui::{ParentElement, div};
use std::time::Duration;
// ANCHOR_END: uses

use gpui::{Context, IntoElement, Render, Window};

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Closed,
    Open,
}

struct Menus {
    menu: Variant<Menu>,
}

impl Menus {
    #[rustfmt::skip]
    fn new() -> Self {
// ANCHOR: state
// `Menu` is the app's own: `#[derive(Clone, Copy, PartialEq)] enum Menu { Closed, Open }`.
let ms = Duration::from_millis;

// In the view's state:
let menu = Variant::new(Menu::Closed).stagger(ms(40)).order(Order::ParentFirst);
// ANCHOR_END: state
        Self { menu }
    }

    #[rustfmt::skip]
    fn open(&mut self, cx: &mut Context<Self>) {
// ANCHOR: click
// On a click: every view that drew the menu renders again, cached ones too.
self.menu.set(Menu::Open, cx);
// ANCHOR_END: click
    }

    #[rustfmt::skip]
    fn toggle(&mut self, cx: &mut Context<Self>) {
// ANCHOR: in-order
use ginga_gpui::Order;

let (name, order) = match self.menu.name() {
    Menu::Closed => (Menu::Open, Order::ParentFirst),
    Menu::Open => (Menu::Closed, Order::ChildrenFirst),
};
self.menu.set_in_order(name, order, cx);
// ANCHOR_END: in-order
    }
}

impl Render for Menus {
    #[rustfmt::skip]
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
// ANCHOR: render
// While rendering:
let open = self.menu.name() == Menu::Open;
div()
    .look("menu", if open { Look::new().height(176.) } else { Look::new().height(32.) }, Spring::SNAPPY)
    .leads(&self.menu)
    .children((0..4).map(|n| {
        let row = if open { Look::new().offset(0., 0.).opacity(1.) } else { Look::new().offset(-12., 0.).opacity(0.) };
        div().look(("row", n), row, Spring::SNAPPY).follows(&self.menu, n)
    }))
// ANCHOR_END: render
    }
}
