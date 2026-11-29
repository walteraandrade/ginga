# Matching keys in a presence list

`PresenceList::sync` has only `K: PartialEq` to go on, by choice: an app's keys need no `Hash` or `Ord`, and adding a bound breaks every app whose key lacks it. So it cannot look a key up; it searches.

How it stays fast without a lookup (#106):

- The unchanged front is walked first, one comparison per item. A sync of the same keys stops there and allocates nothing.
- From the first change, `match_keys` makes one pass over the old entries. Each searches the new items from just after the last match, wrapping around, and the answer serves both questions: does this entry stay, and where is this item's entry. The loop that puts items back compares no keys.
- `Old` keeps two marks that only move forward: where the next entry that stays is, and how far entries that leave have been put back. Neither rescans what it passed.

What that costs, in key comparisons, for 1,000 items: one key inserted at the front 1,002 (503,501 before), one removed from the middle 1,499 (126,250), one appended 1,000. The test `a_change_in_one_place_compares_keys_a_number_of_times_linear_in_the_length` counts them with a key that counts its own `eq`.

Still quadratic, and accepted: a reorder that moves keys backward, since each key that lands behind the last match, even one place behind, searches on through the whole list and wraps to find itself, a pass for each such key: one adjacent swap of 1,000 rows costs 2,001 comparisons, swapping every adjacent pair 501,000, and a reversal 999,002. Many small swaps are as slow as a reversal. And a sync where most old keys are gone, since each missing key searches all the new items before it gives up. That cost comes again on every sync until those entries are gone: the front walk stops at the first entry on its way out, so each one still leaving searches all the items each time. Filter 1,000 rows down to every other one and a second sync while the 500 leave costs 250,000 comparisons, so an app that syncs every frame pays that on each frame of the way out. Both were quadratic before too.

The search's inner loop runs n² times on those, so keep it to one key comparison: a first try that wrapped with `(cursor + step) % len` doubled the instructions of a reversal of 1,000 rows (a division per step), and checking that an item is unclaimed before comparing its key cost half as much again (11.9 M against 7.9 M). Two ranges, `(cursor..len).chain(0..cursor)`, and the claim checked only on a match, make it cheaper than before the cursor (7.9 M instructions a sync against 10.3 M). Bench such a change on a reversal too, not only on an insert.

Each new item claims one old entry at most, so with duplicate keys (which `sync` does not support) one copy keeps the entry and the rest arrive as new, rather than taking the same entry twice. Which copy keeps it depends on the cursor: old `[Y, X]` synced to `[X, Y, X]` gives the entry to the last `X`.
