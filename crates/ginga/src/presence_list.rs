use core::ops::Range;
use core::time::Duration;

use crate::{Animatable, InOut, Motion, Phase, Transition};

/// A list whose items arrive and leave, and stay to be drawn while they leave.
///
/// Tell it what the list holds now with [`PresenceList::sync`]. An item whose
/// key is new arrives; an item whose key is gone starts its way out and keeps
/// its place, with the content it had, until that is over. Keys must be unique.
///
/// The first `sync` only fills the list: nothing arrives.
///
/// An item whose place changes can travel there instead of jumping: tell the
/// list where its items are laid out with [`PresenceList::place_all`], and
/// draw each one [`ShownItem::offset`] away from its place.
///
/// ```
/// use std::time::Duration;
/// use ginga::{Easing, InOut, Phase, PresenceList, Tween};
///
/// let ms = Duration::from_millis;
/// let fade = Tween::new(ms(100), Easing::Linear);
/// let in_out = InOut::new(fade, fade);
/// let mut rows = PresenceList::new();
///
/// rows.sync([(1, "one"), (2, "two"), (3, "three")], in_out, ms(0));
/// rows.sync([(1, "one"), (3, "three"), (4, "four")], in_out, ms(1_000));
///
/// let drawn: Vec<_> = rows
///     .frame(ms(1_050))
///     .map(|row| (*row.content, row.phase))
///     .collect();
/// assert_eq!(
///     drawn,
///     [
///         ("one", Phase::Present),
///         ("two", Phase::Exiting),
///         ("three", Phase::Present),
///         ("four", Phase::Entering),
///     ]
/// );
/// ```
#[derive(Debug, Clone)]
pub struct PresenceList<K, T> {
    entries: Vec<Entry<K, T>>,
    filled: bool,
    /// The places last told follow the order the items are in: no `sync`
    /// has moved them since. A sweep reads told places only then.
    placed_in_order: bool,
}

#[derive(Debug, Clone)]
struct Entry<K, T> {
    key: K,
    content: T,
    wanted: bool,
    /// How much of the item is here, from zero to one.
    amount: Motion<f32>,
    /// Where the item is drawn along the list, heading for its place, less
    /// `shift`. `None` until its place is first told.
    position: Option<Motion<Place>>,
    /// How far the layout moved the item, told since its motion was set:
    /// added to `position` to compare with a place told now.
    shift: f32,
    /// How far the item may have moved since its place was last told,
    /// because items before it were let go: the next place told settles it.
    swept: f32,
}

impl<K, T> Entry<K, T> {
    /// The place last told for the item, or `None` before the first.
    fn told(&self) -> Option<f32> {
        self.position
            .as_ref()
            .map(|position| position.target().0 + self.shift)
    }

    /// Where the item is laid out now if the layout moved it up when items
    /// before it were let go, or `None` before its first place.
    fn expected(&self) -> Option<f32> {
        self.told().map(|told| told + self.swept)
    }

    /// The item as drawn at `now`, or `None` once its way out is over.
    fn shown(&self, now: Duration) -> Option<ShownItem<'_, K, T>> {
        let amount = self.amount.sample(now);
        let phase = match (self.wanted, amount.settled) {
            (true, true) => Phase::Present,
            (true, false) => Phase::Entering,
            (false, false) => Phase::Exiting,
            (false, true) => return None,
        };
        let (offset, travelling) = self.position.as_ref().map_or((0.0, false), |position| {
            let drawn = position.sample(now);
            (drawn.value.0 - position.target().0, !drawn.settled)
        });
        Some(ShownItem {
            key: &self.key,
            content: &self.content,
            phase,
            progress: amount.value,
            offset,
            travelling,
        })
    }
}

/// A place along a list, in pixels or any unit where a tenth is too small to see.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place(f32);

impl Animatable for Place {
    type Channels = [f32; 1];

    const PRECISION: f32 = 0.1;

    fn to_channels(self) -> [f32; 1] {
        [self.0]
    }

    fn from_channels([place]: [f32; 1]) -> Self {
        Self(place)
    }
}

/// An item of a [`PresenceList`] to draw this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownItem<'a, K, T> {
    /// The item's key.
    pub key: &'a K,
    /// What to draw. While it leaves, this is what it was when it left the list.
    pub content: &'a T,
    /// Where it is in its life.
    pub phase: Phase,
    /// How much of it is here: `0.0` gone, `1.0` fully here.
    pub progress: f32,
    /// How far from its place to draw it, along the list: where it is drawn
    /// minus where it is laid out. `0.0` unless its place changed with
    /// [`PresenceList::place_all`]; after that it heads for `0.0`.
    pub offset: f32,
    /// It is on its way to its place: its offset is not settled yet. The
    /// offset can pass `0.0` while it travels, so [`ShownItem::moving`]
    /// checks this, not the offset.
    travelling: bool,
}

impl<K, T> ShownItem<'_, K, T> {
    /// It is still arriving, leaving or travelling to its place: draw another frame.
    #[must_use]
    pub fn moving(&self) -> bool {
        self.phase != Phase::Present || self.travelling
    }
}

impl<K, T> Default for PresenceList<K, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, T> PresenceList<K, T> {
    /// An empty list that has not been filled yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            filled: false,
            placed_in_order: true,
        }
    }

    /// The items to draw at `now`, in order, without changing anything.
    pub fn sample(&self, now: Duration) -> impl Iterator<Item = ShownItem<'_, K, T>> {
        self.entries
            .iter()
            .filter_map(move |entry| entry.shown(now))
    }

    /// The items to draw at `now`, in order. This is the one call a frame
    /// needs: it also lets go of the items whose way out is over.
    pub fn frame(&mut self, now: Duration) -> impl Iterator<Item = ShownItem<'_, K, T>> {
        self.sweep(now);
        self.sample(now)
    }

    /// Tells the list where its items are laid out now. `place` is asked, for
    /// each item [`PresenceList::frame`] gives at `now` and in that order,
    /// leaving ones included, its index and the item, and answers its place
    /// along the list, such as its top in pixels. Places are told apart to a
    /// tenth: a move smaller than that is no motion, so use a unit where a
    /// tenth is too small to see.
    ///
    /// When an item's place changes, it travels there with `transition` from
    /// where it is drawn, keeping its speed, and [`ShownItem::offset`] says how
    /// far it still is. The first place told for an item is where it is: it
    /// does not travel. A place that is not a finite number is ignored.
    ///
    /// When an item's way out is over and it is let go, the items after it
    /// may move up by the room it took, from its place to the next item's as
    /// last told. For an item at rest, when the next place told for it is
    /// that, or the place it had, the move is the layout's, not travel: it
    /// takes its new place at once. An item on its way somewhere, such as one
    /// that follows a folding row with a spring, goes on from where it is
    /// drawn to its new place.
    ///
    /// A place can follow the items before it, such as below a row whose
    /// height follows its progress: `place` can keep a running total. A place
    /// that changes on every frame makes the item chase it: a tween starts
    /// over at each change, a spring follows it smoothly, keeping its speed.
    ///
    /// ```
    /// use std::time::Duration;
    /// use ginga::{Easing, InOut, PresenceList, Tween};
    ///
    /// let ms = Duration::from_millis;
    /// let glide = Tween::new(ms(100), Easing::Linear);
    /// let mut rows = PresenceList::new();
    ///
    /// rows.sync([("a", ()), ("b", ())], InOut::INSTANT, ms(0));
    /// rows.place_all(|index, _| index as f32 * 40.0, glide, ms(0));
    ///
    /// // "b" moves to the top.
    /// rows.sync([("b", ()), ("a", ())], InOut::INSTANT, ms(1_000));
    /// rows.place_all(|index, _| index as f32 * 40.0, glide, ms(1_000));
    ///
    /// let offsets: Vec<_> = rows.frame(ms(1_050)).map(|row| (*row.key, row.offset)).collect();
    /// assert_eq!(offsets, [("b", 20.0), ("a", -20.0)]);
    /// ```
    pub fn place_all(
        &mut self,
        mut place: impl FnMut(usize, &ShownItem<'_, K, T>) -> f32,
        transition: impl Into<Transition>,
        now: Duration,
    ) {
        let transition = transition.into();
        self.sweep(now);
        self.placed_in_order = true;
        for (index, entry) in self.entries.iter_mut().enumerate() {
            let Some(at) = entry.shown(now).map(|item| place(index, &item)) else {
                continue;
            };
            if !at.is_finite() {
                continue;
            }
            let (told, expected) = (entry.told(), entry.expected());
            let swept = core::mem::take(&mut entry.swept);
            let near = |place: Option<f32>| {
                place.is_some_and(|place| (at - place).abs() < Place::PRECISION)
            };
            if let Some(position) = &mut entry.position {
                if near(expected) {
                    // The layout moved it as the sweep did: not travel.
                    entry.shift += swept;
                } else if !near(told) {
                    position.toward(Place(at - entry.shift), transition, now);
                }
                // At rest, the shift folds into the place, so it never grows.
                if entry.shift != 0.0 && position.has_settled(now) {
                    *position = Motion::at(Place(position.target().0 + entry.shift));
                    entry.shift = 0.0;
                }
            } else {
                entry.position = Some(Motion::at(Place(at)));
                entry.shift = 0.0;
            }
        }
    }

    /// Lets go of the items whose way out is over. The items after one may
    /// move up in the layout by the room it took, from its place to the next
    /// item's, as last told. For an item at rest, when the next place told for
    /// it is that, the move is the layout's and it does not travel; a place
    /// that stays put is no move either. An item on its way somewhere takes
    /// the move into its travel, from where it is drawn. While the told places
    /// are from an order the list no longer has, nothing is measured.
    fn sweep(&mut self, now: Duration) {
        // How far the items from here on may have moved up, and the place of
        // the first item of the run being let go.
        let mut moved = 0.0;
        let mut swept_from: Option<f32> = None;
        let in_order = self.placed_in_order;
        // Kept inside `retain_mut`'s loop: left to LLVM, the closure became a
        // call of its own for each row, about ten instructions a row more.
        self.entries.retain_mut(
            #[inline(always)]
            |entry| {
                let place = entry
                    .expected()
                    .filter(|_| in_order)
                    .map(|place| place - moved);
                if !entry.wanted && entry.amount.has_settled(now) {
                    swept_from = swept_from.or(place);
                    return false;
                }
                if let (Some(from), Some(place)) = (swept_from.take(), place) {
                    moved += place - from;
                }
                // Nothing before it was let go: it has no move to take, and its
                // position is not read.
                let at_rest = moved != 0.0
                    && entry
                        .position
                        .as_ref()
                        .is_some_and(|position| position.has_settled(now));
                if at_rest {
                    entry.swept -= moved;
                }
                true
            },
        );
    }
}

impl<K: PartialEq, T> PresenceList<K, T> {
    /// Makes the list hold `items`, in that order. A list with nothing on its
    /// way out, given what it already holds, only takes the new contents and
    /// allocates nothing.
    ///
    /// Keys are compared a number of times linear in the length while the
    /// order is kept, with keys added anywhere, a few taken, or the end cut
    /// off, and when it changes but each key lands near the one before it, as
    /// in a reversal or neighbors swapped. Many keys missing from `items`
    /// before its end, such as the first half or every other key, can cost
    /// comparisons quadratic in it, and so can a shuffle. Keys still on their
    /// way out count as missing on each sync until they are gone.
    pub fn sync(&mut self, items: impl IntoIterator<Item = (K, T)>, in_out: InOut, now: Duration) {
        self.sweep(now);
        let mut items = items.into_iter();
        let mut same = 0;
        let first_change = loop {
            match (items.next(), self.entries.get_mut(same)) {
                (Some((key, content)), Some(entry)) if entry.wanted && entry.key == key => {
                    entry.content = content;
                    same += 1;
                }
                (Some(item), _) => break Some(item),
                (None, Some(_)) => break None,
                (None, None) => {
                    self.filled = true;
                    return;
                }
            }
        };
        let incoming: Vec<(K, T)> = first_change.into_iter().chain(items).collect();
        // The places told so far may no longer follow the order.
        self.placed_in_order = false;
        let (stays, known) = match_keys(&self.entries[same..], &incoming);
        let mut old = Old {
            entries: self.entries.drain(same..).map(Some).collect(),
            stays,
            released: 0,
            staying: 0,
        };
        for ((key, content), known) in incoming.into_iter().zip(known) {
            let Some(index) = known else {
                let next_staying = old.next_staying();
                old.release(next_staying, &mut self.entries, in_out, now);
                let amount = self.arriving(in_out, now);
                self.entries.push(Entry {
                    key,
                    content,
                    wanted: true,
                    amount,
                    position: None,
                    shift: 0.0,
                    swept: 0.0,
                });
                continue;
            };
            old.release(index, &mut self.entries, in_out, now);
            debug_assert!(
                old.entries[index].is_some(),
                "match_keys gives each old entry to one item at most, and only here is it taken"
            );
            let Some(mut entry) = old.entries[index].take() else {
                // Not reached, as asserted above; in a release build the item
                // is dropped rather than the list panicking.
                continue;
            };
            entry.content = content;
            if !entry.wanted {
                entry.wanted = true;
                entry.amount.set_target(1.0, in_out.enter, now);
            }
            self.entries.push(entry);
        }
        old.release(old.entries.len(), &mut self.entries, in_out, now);
        self.filled = true;
    }

    fn arriving(&self, in_out: InOut, now: Duration) -> Motion<f32> {
        if !self.filled {
            return Motion::at(1.0);
        }
        let mut amount = Motion::at(0.0);
        amount.set_target(1.0, in_out.enter, now);
        amount
    }
}

/// Matches each entry of `old` with the item of `incoming` that has its key.
/// Gives, for each entry, whether it stays, and for each item, where its
/// entry is in `old`, if it has one. Each search starts at the last match and
/// looks a few items ahead of it, then a few behind, then on ahead, wrapping
/// around, and none starts once every item is claimed. So a list whose keys each land
/// near the last one found costs comparisons linear in its length: one that
/// keeps its order, with keys added anywhere, a few taken, or the end cut off,
/// and one that is reversed or has neighbors swapped. Each entry missing from
/// `incoming` before every item is claimed searches all of it in vain, so many
/// of them cost comparisons quadratic in the length, as does a shuffle that
/// sends keys far from their neighbors.
fn match_keys<K: PartialEq, T>(
    old: &[Entry<K, T>],
    incoming: &[(K, T)],
) -> (Vec<bool>, Vec<Option<usize>>) {
    let mut known = vec![None; incoming.len()];
    let mut from = Start::all(incoming.len());
    // Items no entry has claimed yet: once there are none, the entries left
    // all leave, and searching for them would only compare keys in vain.
    let mut unclaimed = incoming.len();
    let stays = old
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            if unclaimed == 0 {
                return false;
            }
            let found = search(incoming, &known, &entry.key, from);
            if let Some(at) = found {
                known[at] = Some(index);
                from = Start::around(at, incoming.len());
                unclaimed -= 1;
            }
            found.is_some()
        })
        .collect();
    (stays, known)
}

/// The unclaimed item of `incoming` whose key is `key`. The search looks
/// ahead first, [`NEAR`] items from `start.ahead`, then behind, [`NEAR`]
/// items back from `start.behind`, then goes on ahead from where it stopped,
/// wrapping around, until `start.left` items have been compared. A key that
/// moved a few places from its neighbor, ahead or behind, is found near it in
/// a few comparisons, and a key a few places ahead, as after keys added in
/// the order, costs what it did when the search only went ahead.
///
/// The loops that run n² times on a shuffle or on keys on their way out keep
/// each step to one key comparison and check the claim only on a match: a
/// division to wrap, or a claim checked first, made such a search cost half
/// as much again or double. Going on ahead in [`scan`] keeps a search that
/// finds nothing as cheap as before the search looked behind: looking both
/// ways all along cost such a search about a third more.
#[inline]
fn search<K: PartialEq, T>(
    incoming: &[(K, T)],
    known: &[Option<usize>],
    key: &K,
    start: Start,
) -> Option<usize> {
    let len = incoming.len();
    let Start {
        mut ahead,
        mut behind,
        mut left,
    } = start;
    let unclaimed = |at: usize| incoming[at].0 == *key && known[at].is_none();
    for _ in 0..NEAR {
        if left == 0 {
            return None;
        }
        if unclaimed(ahead) {
            return Some(ahead);
        }
        left -= 1;
        ahead = if ahead + 1 == len { 0 } else { ahead + 1 };
    }
    for _ in 0..NEAR {
        if left == 0 {
            return None;
        }
        if unclaimed(behind) {
            return Some(behind);
        }
        left -= 1;
        behind = if behind == 0 { len - 1 } else { behind - 1 };
    }
    // The items not yet compared run from `ahead` to `behind`, wrapping.
    let end = ahead + left;
    scan(
        incoming,
        known,
        key,
        ahead..end.min(len),
        end.saturating_sub(len),
    )
}

/// The unclaimed item of `incoming` whose key is `key`, in `first`, then in
/// the items before `wrapped`. Out of line, so its loop has registers of its
/// own: inlined into [`search`], it kept a pointer on the stack and loaded it
/// on each step, which made a search that finds nothing cost a sixth more.
#[inline(never)]
fn scan<K: PartialEq, T>(
    incoming: &[(K, T)],
    known: &[Option<usize>],
    key: &K,
    first: Range<usize>,
    wrapped: usize,
) -> Option<usize> {
    // Slices, so the loop checks no bounds.
    let find = |range: Range<usize>| {
        incoming[range.clone()]
            .iter()
            .zip(&known[range.clone()])
            .position(|(item, claim)| item.0 == *key && claim.is_none())
            .map(|at| range.start + at)
    };
    find(first).or_else(|| find(0..wrapped))
}

/// How many items a [`search`] compares ahead, then behind, before it goes on
/// ahead: enough for a reversal, which finds each key one place behind, and
/// for neighbors swapped, two places away.
const NEAR: usize = 4;

/// Where a [`search`] starts: the first item it compares ahead, the first it
/// compares behind, and how many items it compares at most.
#[derive(Clone, Copy)]
struct Start {
    ahead: usize,
    behind: usize,
    left: usize,
}

impl Start {
    /// The first search: from the front ahead and from the back behind,
    /// every item.
    fn all(len: usize) -> Self {
        Start {
            ahead: 0,
            behind: len.saturating_sub(1),
            left: len,
        }
    }

    /// A search after a match at `at` of `len` items: from the items on
    /// either side of it, every item but the match, which is claimed.
    fn around(at: usize, len: usize) -> Self {
        Start {
            ahead: if at + 1 == len { 0 } else { at + 1 },
            behind: if at == 0 { len - 1 } else { at - 1 },
            left: len - 1,
        }
    }
}

/// The entries a `sync` takes out of the list, to put back in the new order.
struct Old<K, T> {
    entries: Vec<Option<Entry<K, T>>>,
    /// Whether each entry has a key in the new list.
    stays: Vec<bool>,
    /// No entry before this one leaves and is still here.
    released: usize,
    /// No entry before this one stays and is still here.
    staying: usize,
}

impl<K, T> Old<K, T> {
    /// The index of the first entry that stays and is still here, or the
    /// number of entries.
    fn next_staying(&mut self) -> usize {
        while self.staying < self.entries.len()
            && !(self.stays[self.staying] && self.entries[self.staying].is_some())
        {
            #[cfg(test)]
            tests::visit();
            self.staying += 1;
        }
        self.staying
    }

    /// Moves the entries before `until` that are not in the new list into
    /// `list`, on their way out, so they keep their place.
    fn release(&mut self, until: usize, list: &mut Vec<Entry<K, T>>, in_out: InOut, now: Duration) {
        let from = self.released.min(until);
        for (entry, stays) in self.entries[from..until]
            .iter_mut()
            .zip(&self.stays[from..until])
        {
            #[cfg(test)]
            tests::visit();
            if *stays {
                continue;
            }
            let Some(mut entry) = entry.take() else {
                continue;
            };
            if entry.wanted {
                entry.wanted = false;
                entry.amount.set_target(0.0, in_out.exit, now);
            }
            list.push(entry);
        }
        self.released = self.released.max(until);
    }
}

#[cfg(test)]
mod tests {
    use core::fmt::Write;

    use super::*;
    use crate::{Easing, Spring, Tween};

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn in_out() -> InOut {
        let fade = Tween::new(ms(100), Easing::Linear);
        InOut::new(fade, fade)
    }

    fn list(keys: &[u32], now: u64, rows: &mut PresenceList<u32, String>) {
        rows.sync(
            keys.iter().map(|key| (*key, format!("row {key}"))),
            in_out(),
            ms(now),
        );
    }

    /// The list at `now` as text: each key, with `+` while it arrives and `-` while it leaves.
    fn drawn(rows: &mut PresenceList<u32, String>, now: u64) -> String {
        rows.frame(ms(now))
            .map(|row| match row.phase {
                Phase::Entering => format!("+{}", row.key),
                Phase::Present => row.key.to_string(),
                Phase::Exiting => format!("-{}", row.key),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn glide() -> Tween {
        Tween::new(ms(100), Easing::Linear)
    }

    /// Tells `rows` that its items are laid out 40 apart, in their order now.
    fn lay_out(rows: &mut PresenceList<u32, String>, transition: impl Into<Transition>, now: u64) {
        rows.place_all(|index, _| index as f32 * 40.0, transition, ms(now));
    }

    /// Where each item is drawn at `now`, by key: its place, 40 times its index
    /// as [`lay_out`] told it, plus its offset.
    fn drawn_at(rows: &PresenceList<u32, String>, now: u64) -> Vec<(u32, f32)> {
        let mut drawn: Vec<(u32, f32)> = rows
            .sample(ms(now))
            .enumerate()
            .map(|(index, row)| (*row.key, index as f32 * 40.0 + row.offset))
            .collect();
        drawn.sort_by_key(|(key, _)| *key);
        drawn
    }

    /// The offsets at `now`, as text: each key and how far from its place it is drawn.
    fn offsets(rows: &mut PresenceList<u32, String>, now: u64) -> String {
        rows.frame(ms(now))
            .map(|row| format!("{}:{}", row.key, row.offset))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn a_moved_item_starts_its_old_place_minus_its_new_one_away_and_reaches_it() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[3, 1, 2], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_000);
        let mut trace = String::from("ms        3       1       2\n");
        for now in (1_000..=1_100).step_by(25) {
            let offsets: Vec<String> = rows
                .frame(ms(now))
                .map(|row| format!("{:>6.1}", row.offset))
                .collect();
            writeln!(trace, "{:<6}{}", now - 1_000, offsets.join("  ")).unwrap();
        }
        assert_eq!(
            trace,
            "\
ms        3       1       2
0       80.0   -40.0   -40.0
25      60.0   -30.0   -30.0
50      40.0   -20.0   -20.0
75      20.0   -10.0   -10.0
100      0.0     0.0     0.0
"
        );
        assert!(rows.frame(ms(1_100)).all(|row| !row.moving()));
    }

    #[test]
    fn an_item_on_its_way_to_its_place_is_moving_though_present() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 1], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_000);
        assert!(
            rows.frame(ms(1_050))
                .all(|row| row.phase == Phase::Present && row.travelling && row.moving())
        );
    }

    #[test]
    fn an_item_at_its_place_before_its_motion_ends_is_still_travelling() {
        // Reaches its place halfway through, and stays there until the end.
        let early = Tween::new(ms(100), Easing::Custom(|t| (2.0 * t).min(1.0)));
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, early, 0);
        list(&[2, 1], 1_000, &mut rows);
        lay_out(&mut rows, early, 1_000);
        let row = rows.sample(ms(1_050)).next().unwrap();
        assert_eq!(row.offset, 0.0);
        assert!(
            row.travelling && row.moving(),
            "an offset of zero is not the end"
        );
        assert!(rows.sample(ms(1_100)).all(|row| !row.moving()));
    }

    #[test]
    fn a_first_place_is_not_a_move() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        assert!(
            rows.frame(ms(0))
                .all(|row| row.offset == 0.0 && !row.moving())
        );
    }

    #[test]
    fn a_second_reorder_during_a_move_does_not_jump_and_keeps_its_speed() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        lay_out(&mut rows, Spring::SMOOTH, 0);
        list(&[3, 1, 2], 1_000, &mut rows);
        lay_out(&mut rows, Spring::SMOOTH, 1_000);
        let before = drawn_at(&rows, 1_119);
        let at = drawn_at(&rows, 1_120);
        list(&[2, 3, 1], 1_120, &mut rows);
        lay_out(&mut rows, Spring::SMOOTH, 1_120);
        let after = drawn_at(&rows, 1_120);
        let next = drawn_at(&rows, 1_121);
        for (((key, was), (_, is)), ((_, earlier), (_, later))) in
            at.iter().zip(&after).zip(before.iter().zip(&next))
        {
            assert!(
                (was - is).abs() < 1e-3,
                "item {key} jumped from {was} to {is}"
            );
            let (speed_before, speed_after) = (was - earlier, later - is);
            assert!(
                (speed_after - speed_before).abs() < speed_before.abs() * 0.1 + 0.01,
                "item {key} moved {speed_before} in the millisecond before and {speed_after} after"
            );
        }
        assert!(rows.frame(ms(1_121)).all(|row| row.travelling));
        let settle = ms(1_120 + 2_000);
        assert!(
            rows.frame(settle)
                .all(|row| row.offset == 0.0 && !row.moving())
        );
    }

    #[test]
    fn items_that_arrive_and_leave_during_a_move_keep_their_order_and_their_offsets() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3, 4], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[4, 1, 2, 3], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_000);
        list(&[4, 1, 9, 3], 1_030, &mut rows);
        lay_out(&mut rows, glide(), 1_030);
        assert_eq!(drawn(&mut rows, 1_050), "4 1 -2 +9 3");
        // 4, 1 and 2 keep their places at 1_030 and go on with their glides,
        // halfway at 1_050. 9 arrives where 3 was, and 3 is pushed a place down:
        // from -28 at 1_030 it starts a new glide from -68, a fifth done at 1_050.
        assert_eq!(offsets(&mut rows, 1_050), "4:60 1:-20 2:-20 9:0 3:-54.4");
        assert_eq!(drawn(&mut rows, 1_200), "4 1 9 3");
        assert_eq!(offsets(&mut rows, 1_200), "4:0 1:0 9:0 3:0");
    }

    #[test]
    fn a_leaving_item_travels_and_is_let_go_when_its_way_out_ends() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2], 1_000, &mut rows);
        // 1 is leaving, still drawn first; 2 moves up to the top, 1 is placed below it.
        rows.place_all(
            |_, row| if *row.key == 1 { 40.0 } else { 0.0 },
            glide(),
            ms(1_000),
        );
        assert_eq!(offsets(&mut rows, 1_050), "1:-20 2:20");
        assert_eq!(drawn(&mut rows, 1_100), "2");
        // 2 was already at the top: letting go of 1 below it moves nothing.
        rows.place_all(|_, _| 0.0, glide(), ms(1_100));
        assert_eq!(offsets(&mut rows, 1_100), "2:0");
    }

    #[test]
    fn an_item_that_comes_back_mid_move_keeps_where_it_is_drawn() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 1], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_000);
        list(&[2], 1_020, &mut rows);
        list(&[2, 1], 1_040, &mut rows);
        assert_eq!(offsets(&mut rows, 1_040), "2:24 1:-24");
    }

    #[test]
    fn places_that_are_not_finite_are_ignored() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        rows.place_all(
            |index, _| [f32::NAN, f32::INFINITY][index],
            glide(),
            ms(1_000),
        );
        assert_eq!(offsets(&mut rows, 1_000), "1:0 2:0");
        assert!(rows.frame(ms(1_000)).all(|row| !row.moving()));
    }

    #[test]
    fn the_first_fill_does_not_arrive() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        assert_eq!(drawn(&mut rows, 0), "1 2 3");
    }

    #[test]
    fn a_new_key_arrives_and_a_missing_one_leaves_in_its_place() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        list(&[1, 3, 4], 1_000, &mut rows);
        assert_eq!(drawn(&mut rows, 1_050), "1 -2 3 +4");
        assert_eq!(drawn(&mut rows, 1_100), "1 3 4");
    }

    #[test]
    fn an_item_that_leaves_keeps_the_content_it_had() {
        let mut rows = PresenceList::new();
        rows.sync([(1, "before")], in_out(), ms(0));
        rows.sync(core::iter::empty(), in_out(), ms(10));
        let kept: Vec<_> = rows.frame(ms(50)).map(|row| *row.content).collect();
        assert_eq!(kept, ["before"]);
    }

    #[test]
    fn items_that_leave_stay_before_the_neighbor_that_followed_them() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3, 4, 5], 0, &mut rows);
        list(&[1, 4, 9], 1_000, &mut rows);
        assert_eq!(drawn(&mut rows, 1_050), "1 -2 -3 4 -5 +9");
    }

    #[test]
    fn a_reorder_moves_the_items_and_nothing_arrives_or_leaves() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        list(&[3, 1, 2], 1_000, &mut rows);
        assert_eq!(drawn(&mut rows, 1_050), "3 1 2");
    }

    #[test]
    fn an_item_that_comes_back_on_its_way_out_turns_around() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        list(&[1], 1_000, &mut rows);
        list(&[1, 2], 1_040, &mut rows);
        assert_eq!(drawn(&mut rows, 1_040), "1 +2");
        let back = rows.frame(ms(1_040)).nth(1).unwrap();
        assert!((back.progress - 0.6).abs() < 1e-3);
        assert_eq!(drawn(&mut rows, 1_140), "1 2");
    }

    #[test]
    fn the_same_list_again_only_takes_the_new_contents() {
        let mut rows = PresenceList::new();
        rows.sync([(1, "a"), (2, "b")], in_out(), ms(0));
        rows.sync([(1, "A"), (2, "B")], in_out(), ms(10));
        let contents: Vec<_> = rows.frame(ms(10)).map(|row| *row.content).collect();
        assert_eq!(contents, ["A", "B"]);
        assert!(rows.frame(ms(10)).all(|row| !row.moving()));
    }

    #[test]
    fn items_added_after_an_empty_first_fill_arrive() {
        let mut rows = PresenceList::new();
        list(&[], 0, &mut rows);
        list(&[7], 1_000, &mut rows);
        assert_eq!(drawn(&mut rows, 1_050), "+7");
    }

    #[test]
    fn a_list_emptied_draws_its_items_out_and_then_nothing() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        list(&[], 1_000, &mut rows);
        assert_eq!(drawn(&mut rows, 1_050), "-1 -2");
        assert_eq!(drawn(&mut rows, 1_100), "");
    }

    #[test]
    fn the_items_after_a_swept_one_move_up_with_the_layout_and_do_not_glide() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 3], 1_000, &mut rows);
        // 1 leaves in its place, a full row high, until 1_100.
        for now in [1_000, 1_050, 1_099] {
            lay_out(&mut rows, glide(), now);
            assert_eq!(offsets(&mut rows, now), "1:0 2:0 3:0");
        }
        // At 1_100 it is swept, and 2 and 3 are laid out a row higher.
        for now in [1_100, 1_116, 1_150, 1_250] {
            lay_out(&mut rows, glide(), now);
            assert_eq!(offsets(&mut rows, now), "2:0 3:0", "at {now}");
            assert!(rows.sample(ms(now)).all(|row| !row.moving()), "at {now}");
        }
    }

    #[test]
    fn a_glide_under_way_when_an_item_before_it_is_swept_keeps_going() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 3], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_000);
        // 3 and 2 swap at 1_050, while 1 still leaves.
        list(&[3, 2], 1_050, &mut rows);
        lay_out(&mut rows, glide(), 1_050);
        let mut before = drawn_at(&rows, 1_099);
        before.retain(|(key, _)| *key != 1);
        // 1 is let go at 1_100 and 3 and 2 are laid out a row higher. They
        // are on their way, so that move joins their travel: drawn where
        // they were, with no snap, they go on to their new places.
        lay_out(&mut rows, glide(), 1_100);
        let after = drawn_at(&rows, 1_100);
        for ((key, was), (_, is)) in before.iter().zip(&after) {
            assert!((was - is).abs() < 0.5, "{key}: {was} then {is}");
        }
        assert_eq!(offsets(&mut rows, 1_100), "3:60 2:20");
        assert_eq!(offsets(&mut rows, 1_150), "3:30 2:10");
        assert_eq!(offsets(&mut rows, 1_200), "3:0 2:0");
    }

    #[test]
    fn a_sweep_inside_sync_is_not_travel_either() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 3], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_050);
        // No frame ran after 1's way out ended: `sync` sweeps it, and adds 4.
        list(&[2, 3, 4], 1_200, &mut rows);
        lay_out(&mut rows, glide(), 1_200);
        assert_eq!(offsets(&mut rows, 1_200), "2:0 3:0 4:0");
        assert_eq!(drawn(&mut rows, 1_200), "2 3 +4");
    }

    #[test]
    fn a_reorder_in_the_sync_that_sweeps_still_travels() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 3], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_050);
        // 1 is let go by this sync, which also moves 3 to the top. 2 stays
        // where it was drawn, at 40, so it does not move; 3 travels from
        // where it was drawn, at 80.
        list(&[3, 2], 1_200, &mut rows);
        lay_out(&mut rows, glide(), 1_200);
        assert_eq!(offsets(&mut rows, 1_200), "3:80 2:0");
        assert_eq!(offsets(&mut rows, 1_250), "3:40 2:0");
    }

    #[test]
    fn a_row_that_folds_as_it_leaves_moves_nothing_when_it_is_swept() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2], 1_000, &mut rows);
        // 1's height follows its progress, so 2 is laid out just below what is left of it.
        let fold = |rows: &mut PresenceList<u32, String>, now: u64| {
            let mut top = 0.0;
            rows.place_all(
                |_, row| {
                    let place = top;
                    top += 40.0 * row.progress;
                    place
                },
                Transition::Instant,
                ms(now),
            );
        };
        for now in [1_000, 1_050, 1_100, 1_150] {
            fold(&mut rows, now);
        }
        assert_eq!(drawn_at(&rows, 1_150), [(2, 0.0)]);
        lay_out(&mut rows, glide(), 1_150);
        assert_eq!(offsets(&mut rows, 1_150), "2:0");
    }

    #[test]
    fn places_told_by_key_do_not_move_when_an_item_is_let_go() {
        let mut rows = PresenceList::new();
        let by_key = |rows: &mut PresenceList<u32, String>, now: u64| {
            rows.place_all(|_, row| *row.key as f32 * 40.0, glide(), ms(now));
        };
        list(&[1, 2, 3], 0, &mut rows);
        by_key(&mut rows, 0);
        list(&[2, 3], 1_000, &mut rows);
        for now in [1_000, 1_050, 1_100, 1_150] {
            by_key(&mut rows, now);
        }
        assert_eq!(offsets(&mut rows, 1_150), "2:0 3:0");
        assert!(rows.sample(ms(1_150)).all(|row| !row.moving()));
    }

    #[test]
    fn rows_a_fraction_apart_settle_after_items_are_let_go() {
        let mut rows = PresenceList::new();
        let rows_of = |rows: &mut PresenceList<u32, String>, now: u64| {
            rows.place_all(|index, _| index as f32 * 33.3, glide(), ms(now));
        };
        list(&[1, 2, 3, 4, 5], 0, &mut rows);
        rows_of(&mut rows, 0);
        list(&[2, 4, 5], 1_000, &mut rows);
        list(&[4, 5], 1_050, &mut rows);
        for now in [1_000, 1_050, 1_100, 1_150, 1_200] {
            rows_of(&mut rows, now);
        }
        assert_eq!(offsets(&mut rows, 1_200), "4:0 5:0");
        assert!(rows.sample(ms(1_200)).all(|row| !row.moving()));
    }

    #[test]
    fn rows_held_at_the_bottom_do_not_move_when_one_above_is_let_go() {
        let mut rows = PresenceList::new();
        // Toasts that stack up from a bottom edge at 400.
        let from_bottom = |rows: &mut PresenceList<u32, String>, now: u64| {
            let count = rows.sample(ms(now)).count() as f32;
            rows.place_all(
                |index, _| 400.0 - (count - index as f32) * 40.0,
                glide(),
                ms(now),
            );
        };
        list(&[1, 2, 3], 0, &mut rows);
        from_bottom(&mut rows, 0);
        list(&[2, 3], 1_000, &mut rows);
        for now in [1_000, 1_084, 1_100, 1_150] {
            from_bottom(&mut rows, now);
        }
        assert_eq!(offsets(&mut rows, 1_150), "2:0 3:0");
    }

    #[test]
    fn places_from_before_a_reorder_measure_nothing_when_an_item_is_let_go() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 3], 1_000, &mut rows);
        lay_out(&mut rows, glide(), 1_000);
        // 3 moves to the top while 1 still leaves, and no place is told
        // before 1 is let go at 1_106.
        list(&[3, 2], 1_090, &mut rows);
        lay_out(&mut rows, glide(), 1_106);
        assert_eq!(offsets(&mut rows, 1_106), "3:80 2:0");
        assert_eq!(offsets(&mut rows, 1_206), "3:0 2:0");
    }

    #[test]
    fn runs_of_items_let_go_together_move_the_rest_by_all_their_room() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3, 4, 5, 6], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[3, 5, 6], 1_000, &mut rows);
        for now in [1_000, 1_050, 1_100] {
            lay_out(&mut rows, glide(), now);
        }
        assert_eq!(drawn(&mut rows, 1_100), "3 5 6");
        assert_eq!(offsets(&mut rows, 1_100), "3:0 5:0 6:0");
        assert!(rows.sample(ms(1_100)).all(|row| !row.moving()));
    }

    #[test]
    fn a_row_chasing_a_folding_row_with_a_spring_is_not_jolted_when_it_is_let_go() {
        let mut rows = PresenceList::new();
        list(&[1, 2], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2], 1_000, &mut rows);
        // 2 sits below what is left of 1, and follows it with a spring.
        let mut last: Option<f32> = None;
        for now in (1_000..1_300).step_by(16) {
            let mut top = 0.0;
            let mut told = 0.0;
            rows.place_all(
                |_, row| {
                    let place = top;
                    top += 40.0 * row.progress;
                    if *row.key == 2 {
                        told = place;
                    }
                    place
                },
                Spring::SMOOTH,
                ms(now),
            );
            let offset = rows
                .frame(ms(now))
                .find(|row| *row.key == 2)
                .map_or(0.0, |row| row.offset);
            let drawn = told + offset;
            if let Some(last) = last {
                assert!((drawn - last).abs() < 7.0, "at {now}: {last} then {drawn}");
            }
            last = Some(drawn);
        }
    }

    #[test]
    fn a_frame_with_nothing_let_go_reads_each_motion_once_as_a_sample_does() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3, 4], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        rows.place_all(|index, _| index as f32 * 40.0 + 40.0, glide(), ms(0));
        for (now, what) in [(50, "travelling"), (1_000, "at rest")] {
            crate::motion::samples();
            drop(rows.frame(ms(now)));
            assert_eq!(
                crate::motion::samples(),
                0,
                "{what}: the sweep reads nothing"
            );
            let framed: Vec<_> = rows
                .frame(ms(now))
                .map(|row| (*row.key, row.phase, row.progress, row.offset, row.moving()))
                .collect();
            let by_frame = crate::motion::samples();
            let sampled: Vec<_> = rows
                .sample(ms(now))
                .map(|row| (*row.key, row.phase, row.progress, row.offset, row.moving()))
                .collect();
            assert_eq!(framed, sampled, "{what}");
            assert_eq!(by_frame, crate::motion::samples(), "{what}");
            assert_eq!(
                by_frame,
                2 * framed.len(),
                "{what}: an amount and a position each"
            );
        }
    }

    #[test]
    fn a_frame_reads_a_leaving_row_once() {
        let mut rows = PresenceList::new();
        list(&[1, 2, 3, 4], 0, &mut rows);
        lay_out(&mut rows, glide(), 0);
        list(&[2, 3, 4], 1_000, &mut rows);
        crate::motion::samples();
        drop(rows.frame(ms(1_050)));
        assert_eq!(crate::motion::samples(), 0, "the sweep reads nothing");
        let framed: Vec<_> = rows
            .frame(ms(1_050))
            .map(|row| (*row.key, row.phase, row.progress))
            .collect();
        assert_eq!(
            framed,
            [
                (1, Phase::Exiting, 0.5),
                (2, Phase::Present, 1.0),
                (3, Phase::Present, 1.0),
                (4, Phase::Present, 1.0),
            ]
        );
        assert_eq!(crate::motion::samples(), 8, "an amount and a position each");
    }

    std::thread_local! {
        static COMPARISONS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
        static VISITS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    }

    /// Counts, on this thread, one old entry that `Old::release` or
    /// `Old::next_staying` looked at, so a test sees the marks move forward
    /// only: going back would look at entries again.
    pub(super) fn visit() {
        VISITS.set(VISITS.get() + 1);
    }

    /// A key that counts, on this thread, how many times it is compared.
    #[derive(Debug, Clone, Copy)]
    struct Counted(u32);

    impl PartialEq for Counted {
        fn eq(&self, other: &Self) -> bool {
            COMPARISONS.set(COMPARISONS.get() + 1);
            self.0 == other.0
        }
    }

    /// What one `sync` of a list holding `0..len` to `keys` costs, and the
    /// keys drawn just after it.
    struct Cost {
        /// Key comparisons.
        comparisons: usize,
        /// Old entries `Old::release` and `Old::next_staying` looked at.
        visits: usize,
        drawn: Vec<(u32, Phase)>,
    }

    fn cost(len: u32, keys: impl IntoIterator<Item = u32>) -> Cost {
        let mut rows = PresenceList::new();
        rows.sync((0..len).map(|key| (Counted(key), ())), in_out(), ms(0));
        COMPARISONS.set(0);
        VISITS.set(0);
        rows.sync(
            keys.into_iter().map(|key| (Counted(key), ())),
            in_out(),
            ms(1_000),
        );
        let comparisons = COMPARISONS.get();
        let visits = VISITS.get();
        let drawn = rows
            .frame(ms(1_050))
            .map(|row| (row.key.0, row.phase))
            .collect();
        Cost {
            comparisons,
            visits,
            drawn,
        }
    }

    #[test]
    fn a_change_in_one_place_compares_keys_a_number_of_times_linear_in_the_length() {
        for len in [1_000, 4_000] {
            let size = len as usize;
            let present = |key| (key, Phase::Present);

            let Cost {
                comparisons: count,
                drawn,
                ..
            } = cost(len, (len..=len).chain(0..len));
            // The front walk fails on the first key; the first old key then
            // misses the new one before finding itself, and the rest find
            // themselves at once.
            assert_eq!(count, size + 2, "insert at the front of {len}");
            let expected: Vec<_> = [(len, Phase::Entering)]
                .into_iter()
                .chain((0..len).map(present))
                .collect();
            assert_eq!(drawn, expected);

            let middle = len / 2;
            let Cost {
                comparisons: count,
                drawn,
                ..
            } = cost(len, (0..len).filter(|key| *key != middle));
            // The front walk takes the first half and fails on the removed
            // key, which then searches all of the second half in vain; each
            // key after it finds itself at once.
            assert_eq!(count, 3 * size / 2 - 1, "remove from the middle of {len}");
            let expected: Vec<_> = (0..len)
                .map(|key| {
                    if key == middle {
                        (key, Phase::Exiting)
                    } else {
                        present(key)
                    }
                })
                .collect();
            assert_eq!(drawn, expected);

            let Cost {
                comparisons: count,
                drawn,
                ..
            } = cost(len, 0..=len);
            // The front walk takes every old key; the new one is compared
            // with none.
            assert_eq!(count, size, "append to {len}");
            let expected: Vec<_> = (0..len)
                .map(present)
                .chain([(len, Phase::Entering)])
                .collect();
            assert_eq!(drawn, expected);

            // The front walk fails on the first key, which then misses the
            // four items at the front ahead and finds itself behind, at the
            // back. The next search starts after it, wraps to the front, and
            // each key after finds itself at once.
            let moved = cost(len, (1..len).chain([0]));
            assert_eq!(
                moved.comparisons,
                size + 5,
                "move the front of {len} to the back"
            );
            assert_eq!(moved.visits, size, "move the front of {len} to the back");
            let expected: Vec<_> = (1..len).chain([0]).map(present).collect();
            assert_eq!(moved.drawn, expected);

            // The front walk fails on the first key, which then searches the
            // items in vain; the keys after it each find themselves at once,
            // and once every item is claimed the cut tail is not searched.
            let half = len / 2;
            let cut = cost(len, 1..half);
            assert_eq!(
                cut.comparisons,
                1 + 2 * (size / 2 - 1),
                "cut {len} to 1..{half}"
            );
            let expected: Vec<_> = (0..len)
                .map(|key| {
                    if key == 0 || key >= half {
                        (key, Phase::Exiting)
                    } else {
                        present(key)
                    }
                })
                .collect();
            assert_eq!(cut.drawn, expected);
        }
    }

    #[test]
    fn a_reorder_that_keeps_neighbors_near_compares_keys_a_number_of_times_linear_in_the_length() {
        for len in [1_000, 4_000] {
            let size = len as usize;
            let present = |key| (key, Phase::Present);

            // The front walk fails on the first key, which misses the four
            // items at the front ahead and finds itself at the back, behind.
            // Each key after misses four ahead, the one just claimed first,
            // and finds itself the next place behind.
            let reversed = cost(len, (0..len).rev());
            assert_eq!(reversed.comparisons, 5 * size + 1, "reverse {len}");
            let expected: Vec<_> = (0..len).rev().map(present).collect();
            assert_eq!(reversed.drawn, expected);

            // Every pair of neighbors swapped: the front walk fails on the
            // first key. The first of each pair finds itself the third place
            // ahead, the first pair's one sooner; the second misses four
            // ahead and finds itself just behind.
            let swapped: Vec<u32> = (0..len).map(|key| key ^ 1).collect();
            let pairs = cost(len, swapped.iter().copied());
            assert_eq!(pairs.comparisons, 4 * size, "swap every pair of {len}");
            let expected: Vec<_> = swapped.into_iter().map(present).collect();
            assert_eq!(pairs.drawn, expected);

            // One pair of neighbors swapped in the middle: the front walk
            // takes the keys before it and fails on the pair. The first of
            // the pair finds itself after a miss ahead, the second just
            // behind after four misses ahead, the key after the pair after
            // one miss ahead, and the rest at once.
            let mut one: Vec<u32> = (0..len).collect();
            one.swap(size / 2, size / 2 + 1);
            let swap = cost(len, one.iter().copied());
            assert_eq!(swap.comparisons, size + 7, "swap one pair of {len}");
            let expected: Vec<_> = one.into_iter().map(present).collect();
            assert_eq!(swap.drawn, expected);

            // Reversed with the middle key gone: the front walk fails, each
            // key left finds itself after five comparisons as in a reversal,
            // and the missing key, searched after a match, compares every
            // item but the one just claimed, once.
            let middle = len / 2;
            let gone = cost(len, (0..len).rev().filter(|key| *key != middle));
            assert_eq!(
                gone.comparisons,
                1 + 5 * (size - 1) + (size - 2),
                "reverse {len} without {middle}"
            );
            // A key that leaves is put back once a key that came after it
            // is placed: here, the first.
            let expected: Vec<_> = [(middle, Phase::Exiting)]
                .into_iter()
                .chain((0..len).rev().filter(|key| *key != middle).map(present))
                .collect();
            assert_eq!(gone.drawn, expected);
        }
    }

    #[test]
    fn a_sync_to_any_order_of_a_short_list_keeps_every_row_and_draws_that_order() {
        fn orders(keys: &[u32]) -> Vec<Vec<u32>> {
            if keys.is_empty() {
                return vec![Vec::new()];
            }
            let mut all = Vec::new();
            for (index, first) in keys.iter().enumerate() {
                let mut rest = keys.to_vec();
                rest.remove(index);
                for mut order in orders(&rest) {
                    order.insert(0, *first);
                    all.push(order);
                }
            }
            all
        }
        for len in 0..=6 {
            let keys: Vec<u32> = (0..len).collect();
            for order in orders(&keys) {
                let synced = cost(len, order.iter().copied());
                let expected: Vec<_> = order.iter().map(|key| (*key, Phase::Present)).collect();
                assert_eq!(synced.drawn, expected, "{keys:?} to {order:?}");
                // Each old key is compared with each item once at most, and
                // the front walk once more.
                let bound = (len * len + len) as usize;
                assert!(synced.comparisons <= bound, "{keys:?} to {order:?}");
            }
        }
    }

    #[test]
    fn the_marks_of_a_sync_look_at_each_old_entry_once_or_twice() {
        for len in [1_000, 4_000] {
            let size = len as usize;

            // Each item puts back the entries before its own, from where the
            // last one stopped: one look at each entry, the last by the end.
            let insert = cost(len, (len..=len).chain(0..len));
            assert_eq!(insert.visits, size, "insert at the front of {len}");

            // The front walk takes the first half; the rest is looked at once.
            let middle = len / 2;
            let remove = cost(len, (0..len).filter(|key| *key != middle));
            assert_eq!(remove.visits, size / 2, "remove from the middle of {len}");

            // A new key before each old one: each new key steps the next
            // staying entry over the one just taken, and each old key puts
            // that one back, so two looks at each entry but the last, which
            // only the end looks at.
            let interleaved = cost(len, (0..len).flat_map(|key| [len + key, key]));
            assert_eq!(
                interleaved.visits,
                2 * size - 1,
                "a new key before each of {len}"
            );
            // Each old key misses the new one ahead of it and finds itself
            // next, as when the search only went ahead; the front walk fails
            // once.
            assert_eq!(
                interleaved.comparisons,
                2 * size + 1,
                "a new key before each of {len}"
            );
            let expected: Vec<_> = (0..len)
                .flat_map(|key| [(len + key, Phase::Entering), (key, Phase::Present)])
                .collect();
            assert_eq!(interleaved.drawn, expected);
        }
    }
}
