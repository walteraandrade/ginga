//! What a presence draws, covered while it leaves: it takes no clicks, and
//! the keyboard focus leaves it.

use ginga::{Phase, Shown};

use std::{cell::RefCell, rc::Rc};

use crate::{Drawn, Marks};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, FocusHandle, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, Styled, Window, div,
};

/// Covers what a presence draws while it leaves; see [`CoverExt::cover`].
pub trait CoverExt {
    /// `element`, covered while the content leaves: a child over all of it
    /// takes the pointer, so it gets no clicks and no focus from one, and a
    /// keyboard focus inside it is taken away. While the content arrives or
    /// rests the element is as it is. Nothing wraps it, so its layout is the
    /// same in every phase: an element with no position of its own is made
    /// `relative` while it leaves, so that the cover lies over it, and an
    /// `absolute` one keeps its place.
    ///
    /// A way out that takes no time, such as an undelayed one under reduced
    /// motion, is over before a frame draws it leaving. Covered from a
    /// [`Drawn`], what [`Presence::frame`](crate::Presence::frame) returns,
    /// the focus is taken away all the same, on the first frame without it.
    /// From a [`Shown`], such as the one
    /// [`Presence::sample`](crate::Presence::sample) returns or one the
    /// engine's [`ginga::Presence`] hands out, there is nothing to cover
    /// then: take the focus away where you hide it.
    ///
    /// ```
    /// # use ginga_gpui::{CoverExt, Presence};
    /// # use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div};
    /// # struct Page { panel: Presence<&'static str> }
    /// # impl Render for Page {
    /// # fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    /// # let mut page = div();
    /// if let Some(drawn) = self.panel.frame(window, cx) {
    ///     let panel = div().child(*drawn.content()).opacity(drawn.progress());
    ///     page = page.child(drawn.cover(panel));
    /// }
    /// # page
    /// # }
    /// # }
    /// ```
    fn cover<E: Coverable>(&self, element: E) -> Covered<E>;
}

impl<T> CoverExt for Shown<'_, T> {
    fn cover<E: Coverable>(&self, element: E) -> Covered<E> {
        Covered {
            element: Some(element),
            leaving: self.phase == Phase::Exiting,
            marks: None,
            mark: None,
            focus_may_be_inside: true,
        }
    }
}

impl<T> CoverExt for Drawn<'_, T> {
    fn cover<E: Coverable>(&self, element: E) -> Covered<E> {
        Covered {
            element: Some(element),
            leaving: self.phase() == Phase::Exiting,
            marks: Some(self.marks.clone()),
            mark: None,
            focus_may_be_inside: true,
        }
    }
}

/// An element that can be covered: one that takes children, a style and a
/// focus handle, such as a `div`.
pub trait Coverable: IntoElement + ParentElement + Styled + InteractiveElement + 'static {}

impl<E: IntoElement + ParentElement + Styled + InteractiveElement + 'static> Coverable for E {}

/// An element covered while it leaves. Made by [`CoverExt::cover`].
#[must_use = "an element is drawn only when the view returns it or puts it in a parent"]
pub struct Covered<E> {
    element: Option<E>,
    leaving: bool,
    /// The presence's marks, when covered from a [`Drawn`]: this cover takes
    /// one and sets it on what it covers, so the presence can tell, on the
    /// frame after, whether the focus was inside.
    marks: Option<Rc<RefCell<Marks>>>,
    /// The mark this cover took, set as it is prepainted.
    mark: Option<FocusHandle>,
    /// Whether the focus may be inside, so that the cover must check it.
    focus_may_be_inside: bool,
}

impl<E> Covered<E> {
    /// Says the focus is not inside, so the cover makes no handle and defers
    /// no check while it leaves. Only for a caller that knows: `present`,
    /// whose mark around every content tells it from the last frame.
    pub(crate) fn focus_outside(mut self) -> Self {
        self.focus_may_be_inside = false;
        self
    }
}

/// The element's own style, so a covered element can still be styled, such
/// as with [`LookExt::with_look`](crate::LookExt::with_look).
impl<E: Coverable> Styled for Covered<E> {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.element
            .as_mut()
            .expect("an element is styled before it is laid out")
            .style()
    }
}

impl<E: Coverable> IntoElement for Covered<E> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<E: Coverable> Element for Covered<E> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let mut covered = self.element.take().expect("an element is laid out once");
        self.mark = self.marks.as_ref().map(|marks| marks.borrow_mut().take(cx));
        if self.leaving {
            if covered.style().position.is_none() {
                covered = covered.relative();
            }
            covered = covered.child(div().absolute().inset_0().occlude());
            // With nothing focused in the window there is nothing to take.
            if self.focus_may_be_inside && window.focused(cx).is_some() {
                // A handle of this frame's, tracked only while leaving:
                // tracked always, a click on the content would focus it.
                // The check waits until the frame is drawn, so it reads the
                // focus tree this frame built.
                let focus = cx.focus_handle();
                covered = covered.track_focus(&focus);
                window.defer(cx, move |window, cx| {
                    if focus.contains_focused(window, cx) {
                        window.blur(cx);
                    }
                });
            }
        }
        let mut element = covered.into_any_element();
        (element.request_layout(window, cx), element)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Without `track_focus`, so a click on the content does not focus
        // it: the handle only marks what lies inside.
        if let Some(mark) = &self.mark {
            window.set_focus_handle(mark, cx);
        }
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        element: &mut AnyElement,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}
