# brain

ginga's memory, for agents and people: what earlier sessions decided and found, written down so a session that starts cold does not have to ask again. `AGENTS.md` is the short list of rules; this folder holds the reasons behind them and what a later task would need to know. GitHub issues stay the backlog and the plans.

## Read first

- [[principles]]: the ideas the rules in `AGENTS.md` come from, one per file.
- [[glossary]]: the words of ginga, and what each one means here.

## Principles

- [[principles/time-is-an-argument]]
- [[principles/closed-form-math]]
- [[principles/settled-is-exact]]
- [[principles/no-allocation-while-running]]
- [[principles/the-engine-knows-no-framework]]
- [[principles/an-invalid-value-does-not-build]]
- [[principles/a-small-api]]

## Decisions

- [[decisions/2026-11-27-license]]: MIT OR Apache-2.0 (#1).
- [[decisions/2026-11-27-crate-names]]: `ginga` and `ginga-gpui` (#2).
- [[decisions/2026-11-27-publish-on-crates-io]]: published as 0.1.0 under the same names; how to release (#2).
- [[decisions/2026-11-27-minimum-rust-versions]]: 1.87 for the engine, 1.95 for the adapter (#3).
- [[decisions/2026-11-27-stagger-is-a-delay-on-the-transition]]: stagger is a delay on the transition (#8).
- [[decisions/2026-11-27-a-brain-folder-for-memory]]: this folder, and why not a memory server (#36).
- [[decisions/2026-11-27-colors-mix-in-linear-light-premultiplied]]: how two colors are mixed (#26).
- [[decisions/2026-11-27-keyframes-are-an-array-of-stops]]: keyframes keep their stops in an array (#30).
- [[decisions/2026-11-27-a-transition-for-each-value]]: each value of a look has its own transition, over defaults (#27).
- [[decisions/2026-11-27-a-sequence-is-a-schedule]]: a sequence is a schedule of delays, and an end is reported once by the app (#34).
- [[decisions/2026-11-28-a-step-is-anything-retargeted]]: a sequence step is a `Motion` or a `LookMotion`, through a sealed `Retarget`; adapter motions are not steps; reduced motion drops the schedule (#84).
- [[decisions/2026-11-27-two-goals-performance-then-agents]]: performance first, then ease of use for AI agents (#51).
- [[decisions/2026-11-27-variants-are-a-handle-passed-by-hand]]: a parent's name reaches its children through a handle the view passes by hand (#31).
- [[decisions/2026-11-28-an-order-with-each-change]]: a variant's order can be given with one change, `set_in_order`; `set` keeps the built one (#83).
- [[decisions/2026-11-28-reduced-motion-keeps-fades]]: under reduced motion a look's opacity and colors keep their transitions, and a `present` way that fades does so in place (#85).
- [[decisions/2026-11-27-reduced-motion-keeps-delays]]: reduced motion keeps a transition's delay, then goes at once (#62).
- [[decisions/2026-11-27-a-frame-cap-is-per-set-of-keyframes]]: `at_most_every` caps one set of keyframes, not a view (#65).
- [[decisions/2026-11-27-behind-is-a-lag-in-time]]: copies of one loop play a lag behind, partway through a round; a count of rounds waits (#64).
- [[decisions/2026-11-27-files-for-contributors]]: CONTRIBUTING, code of conduct, security policy and issue forms, pointing at `AGENTS.md` and this folder (#48).
- [[decisions/2026-11-28-a-book-for-the-docs]]: the docs are an mdBook on GitHub Pages, and the README is one screen that links to it.
- [[decisions/2026-11-29-a-hidden-method-compares-targets]]: `toward` compares targets through a `#[doc(hidden)]` method on `Animatable`; a `Color` compares its fields first (#104).

## Codebase

- [[codebase/gpui-pin-and-the-orphan-rule]]: one GPUI version, and why GPUI types move through stand-ins.
- [[codebase/testing-the-adapter]]: GPUI's test platform: no display, a clock the test moves, exact values.
- [[codebase/no-alloc-counts-one-thread]]: the allocation test counts the test's own thread only.
- [[codebase/bouncy-spring-bench-and-code-layout]]: why the bouncy one-channel spring benchmarks slow (#6).
- [[codebase/what-a-motion-frame-costs]]: what a spring keeps from its change of course, why a settled frame returns first, which delayed paths now start from rest, the counts after #129, and how to measure without a shared target (#103).
- [[codebase/what-a-cached-view-saves]]: render, layout and paint, not the scene's trip to the GPU.
- [[codebase/recording-a-gallery-page]]: how a recording drives the gallery, and why it must never block the main thread.
- [[codebase/a-look-on-an-element]]: where an element's look motion lives, and how each value is applied.
- [[codebase/a-drag-on-an-element]]: how a dragged element hears the pointer anywhere in the window, and measures its speed.
- [[codebase/ways-in-and-out-on-an-element]]: how `present` keeps drawing a thing on its way out, and swaps content in a slot.
- [[codebase/a-variant-on-an-element]]: how `.leads` and `.follows` delay a look, and how a parent waits for its children.
- [[codebase/a-shared-element]]: how two elements of one key hand a motion over, and why the first frame only measures.
- [[codebase/a-glide-on-an-element]]: where a gliding element's place comes from, so a scroll is not a move, and why a glide inside a glide does not move twice.
- [[codebase/an-opened-element]]: how `.opened` lays out in a box at every progress and measures its own height a frame behind.
- [[codebase/must-use-on-results-and-elements]]: which values warn when dropped, why a builder returning an element has no `#[must_use]` of its own, and the test that keeps each.
- [[codebase/matching-keys-in-a-presence-list]]: how `sync` matches old and new keys with `PartialEq` alone, in comparisons linear in the length, searching both ways from the last match, and which changes stay quadratic.
- [[codebase/a-frame-reads-each-motion-once]]: why letting go asks `has_settled` and not a sample, why a sweep reads no position when nothing was let go, why its closure is `#[inline(always)]`, and how a test counts reads (#105).

## Measurements

They stay in `docs/measurements/`, with their scripts and patches:

- [The AI caret of Desafinado](../docs/measurements/2026-11-26-ai-caret/README.md): the engine costs nothing next to a frame.
- [The AI caret in an island](../docs/measurements/2026-11-26-ai-caret-island/README.md): an island keeps the heavy pane from rendering.
- [The island on its own](../docs/measurements/2026-11-27-island-alone/README.md): a synthetic heavy view, measured in a virtual display: the island more than halves the main thread's frame.
- [The tray's marks in an island](../docs/measurements/2026-11-27-tray-marks/README.md): most frames of a Review skip the pane; a Refine still renders it, and two loops on their own beats draw more frames. The workspace above the islands renders on every frame.
- [The accordion](../docs/measurements/2026-11-28-accordion/README.md): what renders again while an element opens, and what `.opened` adds to a frame.

## How to write here

- One topic per file, about 50 lines at most; the glossary is the one exception. File names in lowercase with hyphens.
- Links are `[[folder/file]]`, so the folder opens as an Obsidian vault.
- Every file is reachable from this index: a new file gets a line here, or in [[principles]].
- A decision is named by its date, `decisions/YYYY-MM-DD-what-was-chosen.md`: what was chosen, the options, why, and the issue or pull request.
- An issue that asks for a choice to be written down (#26, #30, #31) adds its decision file here in its pull request.
- A principle says the rule, why it holds, and how to apply it in a review.
- A note that is wrong or replaced is deleted; git keeps its history.
- What a test, a lint or `AGENTS.md` already enforces is not repeated here.
