"""Writes the book for language models, next to the built site, and checks what it wrote.

Run after `mdbook build book`: python3 book/llms.py book/book

- `llms.txt`: what ginga is and a link to each page, with what the page answers (https://llmstxt.org).
- `llms-full.txt`: every page, in the order of `SUMMARY.md`, as one Markdown file.
- `<page>.md` beside each `<page>.html`: the page's Markdown, so the links in `llms.txt` stay Markdown.

What it writes is the page as mdBook shows it: `{{#include ..}}` is expanded, and in Rust
examples the lines rustdoc hides (`# ` at the start) are shown. It exits with an error when a page
of `SUMMARY.md` has no line in `ABOUT_PAGE`, when a line names what its page does not show, when a
root item is named in no line of `ABOUT_PAGE` but `API_PAGE`'s and is not in `UNSHOWN`, when
`API_PAGE` and the items at the root of a crate differ, when a `pub fn` signature on `API_PAGE` is
not one of its type's in its crate's source, when a link it wrote does not reach the built site,
or when the app's `gpui` and `gpui_platform` lines in `PIN_PLACES` do not hold the workspace's
pin. `self_test()` first checks its readers on small inputs.
"""

import json
import re
import sys
import tomllib
from pathlib import Path

SITE = "https://walteraandrade.github.io/ginga/"
BOOK = Path(__file__).parent
SRC = BOOK / "src"
ROOT = BOOK.parent
OUT = Path(sys.argv[1] if len(sys.argv) > 1 else BOOK / "book")

# What each page answers, for `llms.txt`, naming the types the page documents. Every page of `SUMMARY.md`
# has a line, and every root item is named in a line other than the API page's; the run fails otherwise.
ABOUT_PAGE = {
    "introduction.md": "What ginga is, its two crates, and its two goals: performance first, then ease of use for AI agents.",
    "getting-started.md": "The lines to add to Cargo.toml, for the engine and for a GPUI app: the adapter, the GPUI it pins, and GPUI's platform, which opens the window.",
    "when-to-use.md": "When ginga fits and when it does not: what it does, its non-goals, its limits in GPUI, and the alternatives.",
    "recipes.md": "A table from what you want to do to the call that does it, and whole programs that compile.",
    "engine/motion.md": "`Motion` and its `Sample`: a value toward a target with a `Transition`, a `Spring` (`SpringError`) or a `Tween` with an `Easing`; `Animatable` and `Color`; delays and staggers; `Keyframes`, `Stop` and `KeyframesError`; coasting after a throw with `Coast` (`CoastError`) and a `Trail`; derived values with `Map` (`MapError`); a `Sequence` of `Step`s over anything `Retarget`, `ginga_gpui::sequence` for one in a view, and `SettledOnce`.",
    "engine/presence.md": "`Presence`, `PresenceList` and `Slot` with its `Swap`: things that come and go and are drawn while they leave, as a `Shown` or a `ShownItem` in a `Phase`, with an `InOut`; lists that reorder; a leaving look mixed with `Look::mix`.",
    "engine/trace.md": "`Trace`: a `Traceable` (`Motion`, `LookMotion`, `Keyframes`, `Mapped`) written down as a table of times and values, a `Row` each, for tests and logs.",
    "gpui/view.md": "`ginga_gpui::Motion` in a GPUI view and the types it moves (`Animate`), each through a stand-in such as `InPixels`; `ginga_gpui::Presence` and the `Drawn` its frame gives, read through methods, where the engine's `Shown` and `ShownItem` are read through fields; `CoverExt::cover`; `ginga_gpui::PresenceList`; `Clock` and `unless_reduced` for an engine motion: the frame's clock, frame requests and reduced motion, which the app turns on; the trait to import for each call (`LookExt`, `GlideExt`, `OpenExt`, `SharedExt`, `DragExt`, `CoverExt`); how unique an id must be.",
    "gpui/look.md": "`LookExt::look`: declare a GPUI element's `Look` (offset, opacity, size, radius, colors as `Color` or `ginga_gpui::color`) and let it get there, with `Transitions` and `set_default_look_transitions`; `look_with` and a `LookState` the view owns; `with_look` for a look with no motion; `LookMotion` underneath.",
    "gpui/look-moment.md": "`.hover`, `.pressed`, `.focused`: a look while the pointer is over an element, while it is pressed, or while it has focus.",
    "gpui/ways-in-and-out.md": "`present(..)` (`arrive_from`, `leave_to`, `swap` with a `Swap`, `on_gone`), with an `InOut`: an element that arrives and leaves, drawn on its way out, with no field in the view.",
    "gpui/glide.md": "`GlideExt::glides`: an element travels to where layout puts it instead of jumping.",
    "gpui/opened.md": "`OpenExt::opened` and `.height_glides`: an element opens to its own height, as an accordion.",
    "gpui/shared.md": "`SharedExt::shared`: one thing in two places; it flies from one to the other.",
    "gpui/variants.md": "`ginga_gpui::Variant` with an `Order`, `.leads`, `.follows`, and the engine's `Variant`, the schedule alone: a parent's state that its children follow one after another.",
    "gpui/drag.md": "`DragExt::draggable` with a `Drag` and a `DragState`: drag an element, throw it with a `Coast`, keep it inside limits or on snap points.",
    "gpui/loop.md": "`ginga_gpui::Keyframes` with its `Stop`s: a loop in a view, and a cap on how often it draws (`at_most_every`).",
    "gpui/island.md": "`Island`: keep a motion in a small view so the heavy views beside it are not rendered again.",
    "gallery.md": "The gallery app: a page for each feature, and how to record one.",
    "api.md": "Every item at the root of `ginga` and `ginga_gpui`, one line each with its signature, and the calls of each with their arguments in order.",
    "cost.md": "What a frame of motion costs, measured, and why the engine never allocates while it runs.",
    "coming-from.md": "From Motion (Framer Motion), SwiftUI and Jetpack Compose to ginga: a table and recipes.",
    "not-yet.md": "What ginga does not do yet, and the limits that come from GPUI.",
    "inspirations.md": "The libraries ginga learned from, the idea taken from each, and where it lives.",
    "contributing.md": "How to contribute, where the checks to run are, the minimum Rust versions and the license.",
}

# The page that lists every item at the root of each crate, under a heading of the crate's name
# (`## `ginga``), each item on a line `- `pub ..``; the run fails when a page and a crate differ.
API_PAGE = "api.md"
CRATE_ROOTS = {"ginga": ROOT / "crates/ginga/src/lib.rs", "ginga_gpui": ROOT / "crates/ginga-gpui/src/lib.rs"}
DOCS_RS = {"ginga": "https://docs.rs/ginga", "ginga_gpui": "https://docs.rs/ginga-gpui"}

# The app's `gpui_platform` features are fixed text, not read from a manifest: the adapter's own
# dev-dependency has other features (it builds on Linux only, without default features).
APP_PLATFORM_FEATURES = ["x11", "wayland", "font-kit"]

# Where the app's lines are written out by hand, as TOML (in the crate docs, after `//! `).
PIN_PLACES = [SRC / "getting-started.md", ROOT / "crates/ginga-gpui/src/lib.rs"]


def pin():
    """The workspace's `gpui` and the adapter's `gpui_platform`, as an app writes them."""
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
    adapter = tomllib.loads((ROOT / "crates/ginga-gpui/Cargo.toml").read_text())
    tables = [workspace, adapter] + list(adapter.get("target", {}).values())
    found = [
        table[kind]["gpui_platform"]
        for table in tables
        for kind in ("dependencies", "dev-dependencies")
        if isinstance(table.get(kind, {}).get("gpui_platform"), dict)
    ]
    if not found:
        sys.exit("No `gpui_platform = { package = .., version = .. }` in the workspace's or the adapter's dependencies")
    platform = found[0]
    gpui = workspace["dependencies"]["gpui"]
    return (
        {"package": gpui["package"], "version": gpui["version"]},
        {"package": platform["package"], "version": platform["version"], "features": APP_PLATFORM_FEATURES},
    )


def stale_pins():
    """The app's `gpui` and `gpui_platform` lines in `PIN_PLACES` that differ from `pin()`."""
    want = dict(zip(["gpui", "gpui_platform"], pin()))
    stale = []
    for path in PIN_PLACES:
        found = set()
        for number, line in enumerate(path.read_text().splitlines(), 1):
            line = line.removeprefix("//!").strip()
            name = line.split("=")[0].strip()
            if name in want and line.startswith(name + " = {"):
                found.add(name)
                if tomllib.loads(line)[name] != want[name]:
                    stale.append(f"{path.relative_to(ROOT)}:{number}: {line} (want {want[name]})")
        for name in sorted(set(want) - found):
            stale.append(f"{path.relative_to(ROOT)}: no `{name} = {{ .. }}` line")
    return stale


def use_leaves(tree):
    """What a `use` tree such as `a::{B, c::{D as E, self}}` brings in: each leaf's path and name."""
    tokens = re.findall(r"::|[{},*]|\w+", tree)
    pos = 0

    def leaves(prefix):
        nonlocal pos
        path = list(prefix)
        while True:
            token = tokens[pos]
            if token == "{":
                pos += 1
                found = []
                while tokens[pos] != "}":
                    found += leaves(path)
                    if tokens[pos] == ",":
                        pos += 1
                pos += 1
                return found
            if token == "*":
                sys.exit(f"`pub use {tree}` brings in a glob: name each item, so the API page can be checked")
            pos += 1
            if pos < len(tokens) and tokens[pos] == "::":  # `self`, `crate` and `super` heading a path too
                path.append(token)
                pos += 1
                continue
            name = path[-1] if token == "self" else token
            path = path if token == "self" else path + [token]
            if pos < len(tokens) and tokens[pos] == "as":
                name = tokens[pos + 1]
                pos += 2
            return [] if name == "_" else [(path, name)]

    return leaves([])


DECLARATION = re.compile(
    r"^pub\s+(?:(?:const|async|unsafe|extern\s+\"[^\"]*\")\s+)*"
    r"(?:struct|enum|union|trait|fn|type|const|static|mod)\s+(\w+)"
)


def declared(items):
    """The names Rust items declare, each item starting a line with `pub`: a re-export from
    another crate as `ginga::Name`, anything else by its name."""
    names = []
    for item in items:
        use = re.match(r"^pub\s+use\s+([^;]+);", item, re.S)
        if use:
            names += [f"{path[0]}::{name}" if len(path) > 1 and path[0] in CRATE_ROOTS else name
                      for path, name in use_leaves(use.group(1))]
        elif declaration := DECLARATION.match(item):
            names.append(declaration.group(1))
    return names


RUST_NOISE = re.compile(r'//[^\n]*|/\*.*?\*/|r(#*)".*?"\1|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\\n])\'', re.S)


def code_only(source):
    """Rust source with its comments gone, its string and character literals empty, and its
    `#[cfg(test)]` items left out, so what is read is code that ships; lines are kept."""
    def blank(match):
        text = match.group(0)
        keep = "\n" * text.count("\n")
        return keep if text.startswith("/") else text[0] + keep + text[-1] if text[0] in "\"'" else '""' + keep
    source = RUST_NOISE.sub(blank, source)
    while test := re.search(r"#\[cfg\(test\)\]", source):
        end = scan_to(source, test.end(), "{;")
        if end < len(source) and source[end] == "{":
            end = scan_to(source, end + 1, "}")
        source = source[:test.start()] + "\n" * source.count("\n", test.start(), end) + source[end + 1:]
    return source


def scan_to(source, start, stops):
    """Where the first of `stops` after `start` is, outside brackets and braces opened after
    `start`; the source's length when there is none."""
    depth = 0
    for end in range(start, len(source)):
        char = source[end]
        if not depth and char in stops:
            return end
        depth += {"(": 1, "[": 1, "{": 1, ")": -1, "]": -1, "}": -1}.get(char, 0)
    return len(source)


def items_at_root(source):
    """The names at the root of a crate whose `lib.rs` is `source`: its `pub use` leaves and its
    own `pub` items. rustfmt (`cargo fmt --check` in CI) starts every root item at the line's
    start, and indents everything nested in one."""
    source = code_only(source)
    return declared(m.group(0) for m in re.finditer(r"^pub\s+use\b[^;]*;|^pub\b.*", source, re.M))


def root_items(crate):
    """The names at a crate's root, read from its `lib.rs`."""
    return items_at_root(CRATE_ROOTS[crate].read_text())


def signature(text):
    """A function's signature as one line: whitespace collapsed, no trailing commas, no `mut`
    on a binding, which is not part of what a caller sees, and a type of `std` or of the crate
    itself by its name."""
    text = re.sub(r"\b(?:std|crate)::(?:[a-z_]\w*::)*", "", " ".join(text.split()))
    text = re.sub(r"([(<])\s", r"\1", text)
    text = re.sub(r",?\s([)>])", r"\1", text)
    text = re.sub(r"([(,]\s?)mut\s", r"\1", text)
    return text.rstrip(", ")


def block_owner(header):
    """The type an `impl` block's header (what lies between `impl` and `{`) is for."""
    header = header.strip()
    if header.startswith("<"):  # the block's own generics
        depth = 0
        for end, char in enumerate(header):
            depth += {"<": 1, ">": -1}.get(char, 0)
            if not depth:
                header = header[end + 1:]
                break
    own = re.split(r"\bwhere\b", re.split(r"\bfor\b", header)[-1])[0].split("<")[0]
    names = re.findall(r"\w+", own)
    return names[-1] if names else own.strip()


def signatures_in(source):
    """A source's `pub fn` and `pub const fn` signatures, up to their bodies, each under the type
    of the `impl` or `trait` block it is in (`None` outside one). A `$field` in a macro stands for
    each name the macro's invocations in the same source start a line with, as `values!` does."""
    source = code_only(source)
    blocks = []
    item = r"(?:\A|(?<=[{};\]]))\s*"  # where an item starts: not `impl Trait` in an argument
    for header in re.finditer(item + r"(?:unsafe\s+)?impl\b|" + item + r"(?:pub(?:\([^)]*\))?\s+)?(?:unsafe\s+)?trait\s+(\w+)", source):
        brace = scan_to(source, header.end(), "{;")
        if brace < len(source) and source[brace] == "{":
            owner = header.group(1) or block_owner(source[header.end():brace])
            blocks.append((header.start(), scan_to(source, brace + 1, "}"), owner))
    fields = [field for call in re.finditer(r"^\w+! \{", source, re.M)
              for field in re.findall(r"^\s*(\w+)\s*:", source[call.end():scan_to(source, call.end(), "}")], re.M)]
    found = {}
    for match in re.finditer(r"\bpub\s+(?:const\s+)?fn\b", source):
        end = scan_to(source, match.end(), "{;")  # a `;` in `[T; N]` is not the end
        inside = [(start, owner) for start, close, owner in blocks if start < match.start() < close]
        owner = max(inside)[1] if inside else None
        sig = signature(source[match.start():end])
        names = fields if "fn $field(" in sig else [None]
        found.setdefault(owner, set()).update(sig.replace("$field", name) if name else sig for name in names)
    return found


def source_signatures():
    """Every `pub fn` and `pub const fn` of each crate's sources, by `(crate, type)`."""
    found = {}
    for crate, lib in CRATE_ROOTS.items():
        for path in sorted(lib.parent.glob("**/*.rs")):
            for owner, sigs in signatures_in(path.read_text()).items():
                found.setdefault((crate, owner), set()).update(sigs)
    return found


def page_signatures(text):
    """The `pub fn` signatures on the API page's `text`, each with its `(crate, type)`: the crate
    of its `## ` heading, and the root item whose line it is under (`None` for a root `fn`)."""
    crate = owner = None
    for line in text.splitlines():
        if heading := re.match(r"^## `(\w+)`\s*$", line):
            crate, owner = heading.group(1), None
        elif item := re.match(r"^- `pub\s+(?:struct|enum|union|trait)\s+(\w+)", line):
            owner = item.group(1)
        elif line.startswith("- "):
            owner = None
        for sig in re.findall(r"`(pub (?:const )?fn [^`]+)`", line):
            yield (crate, owner), signature(sig)


def stale_signatures(text, source):
    """The `pub fn` signatures on the API page's `text` that its type in `source` does not have."""
    return [f"{crate}::{owner or ''} {sig}" for (crate, owner), sig in page_signatures(text)
            if sig not in source.get((crate, owner), set())]


def api_differences(text, roots):
    """The root items of each crate in `roots` (its name: its root items) that the API page's
    `text` leaves out, names wrongly or lists twice."""
    sections = re.split(r"^## `(\w+)`\s*$", text, flags=re.M)
    on_page = dict(zip(sections[1::2], sections[2::2]))
    differences = []
    for crate, source in roots.items():
        if crate not in on_page:
            differences.append(f"{API_PAGE} has no `## `{crate}`` section")
            continue
        page = declared(re.findall(r"^- `(pub [^`]+)`", on_page[crate], re.M))
        twice = sorted({name for name in page if page.count(name) > 1})
        missing, extra = sorted(set(source) - set(page)), sorted(set(page) - set(source))
        if missing or extra or twice:
            differences.append(f"`{crate}`: missing {missing}, extra {extra}, listed twice {twice}")
    return differences


# Root items that no page shows, so no `ABOUT_PAGE` line names them; the API page lists them.
UNSHOWN = {
    **dict.fromkeys(
        ["Looked", "Opened", "Present", "Covered", "Glides", "Shared", "Dragged", "WithLook"],
        "an element a call hands back: a view chains calls on it, and never writes its type",
    ),
    "Coverable": "the bound `cover` takes, which every element it can cover meets",
}


def unshown_names():
    """The names in backticks on each `ABOUT_PAGE` line that its page, as shown, never uses."""
    unshown = []
    for page, about in ABOUT_PAGE.items():
        text = as_shown(page)
        for span in re.findall(r"`([^`]+)`", about):
            for word in re.findall(r"[A-Za-z_]\w*", span):
                if word not in CRATE_ROOTS and not re.search(rf"\b{word}\b", text):
                    unshown.append(f"{page}: {word}")
    return unshown


def unnamed_items():
    """The root items that no `ABOUT_PAGE` line but the API page's names in backticks, leaving
    out `UNSHOWN`. An adapter item with the name of an engine item is named `ginga_gpui::Name`;
    a re-export of the engine is the engine's item."""
    lines = [about for page, about in ABOUT_PAGE.items() if page != API_PAGE]
    spans = [span for about in lines for span in re.findall(r"`([^`]+)`", about)]
    engine = set(root_items("ginga"))
    unnamed = []
    for crate in CRATE_ROOTS:
        for name in root_items(crate):
            if "::" in name or name in CRATE_ROOTS or name in UNSHOWN:
                continue
            named = f"{crate}::{name}" if crate == "ginga_gpui" and name in engine else name
            ways = {named, f"{crate}::{name}"}
            if not any(re.search(rf"(?<![\w:]){re.escape(way)}\b", span) for span in spans for way in ways):
                unnamed.append(named)
    return unnamed


def pages():
    """The pages `SUMMARY.md` links, in order, with the section each is under."""
    section = "Start here"
    for line in (SRC / "SUMMARY.md").read_text().splitlines():
        if line.startswith("# ") and line != "# Summary":
            section = line[2:].strip()
        link = re.search(r"\[([^\]]+)\]\(([^)]+\.md)\)", line)
        if link:
            yield section, link.group(1), link.group(2)


ANCHOR_LINE = re.compile(r"ANCHOR(?:_END)?:\s*([\w-]+)")


def included(page, target):
    """What `{{#include target}}` puts in the page, as mdBook does: the whole file, or with
    `file:anchor` the lines between `ANCHOR: anchor` and `ANCHOR_END: anchor`, without the
    lines that mark an anchor."""
    file, colon, anchor = target.partition(":")
    text = (SRC / page).parent.joinpath(file).read_text()
    if not colon:
        return text.rstrip("\n")
    if not re.fullmatch(r"[\w-]+", anchor):
        sys.exit(f"{page}: {{{{#include {target}}}}} is not a file or a file and an anchor")
    lines, opened, closed = [], False, False
    for line in text.splitlines():
        mark = ANCHOR_LINE.search(line)
        if mark and mark.group(1) == anchor:
            if "ANCHOR_END" not in line:
                opened = True
                continue
            # An end met before its start is no anchor: mdBook would include nothing.
            closed = opened
            break
        if opened and not mark:
            lines.append(line)
    if not closed:
        sys.exit(f"{page}: {file} has no `ANCHOR: {anchor}` closed by `ANCHOR_END: {anchor}`")
    if not any(line.strip() for line in lines):
        sys.exit(f"{page}: `ANCHOR: {anchor}` in {file} holds no lines")
    return "\n".join(lines)


def as_shown(page):
    """The page as mdBook shows it: includes expanded, the lines rustdoc hides shown."""
    text = re.sub(
        r"\{\{#include ([^}\s]+)\}\}",
        lambda m: included(page, m.group(1)),
        (SRC / page).read_text(),
    )
    out, rust = [], False
    for line in text.splitlines():
        if line.startswith("```"):
            opening = not rust and line.strip() != "```"
            rust = opening and line[3:].split(",")[0].strip() == "rust"
        elif rust and (line.startswith("# ") or line == "#"):
            line = line[2:]
        out.append(line)
    return "\n".join(out) + "\n"


def plain(text):
    """Markdown links and bold as plain text."""
    return re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text).replace("**", "")


def about():
    """What ginga is: the introduction's first paragraph, and the versions from the manifests."""
    intro = (SRC / "introduction.md").read_text().split("\n\n")
    first = next(block for block in intro if block.strip() and not block.startswith("#"))
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
    major, minor, _ = workspace["package"]["version"].split(".")
    gpui, platform = pin()
    version = f"{major}.{minor}"
    api_title = next(title for _, title, page in pages() if page == API_PAGE)
    notes = [
        f"Start with [{api_title}]({SITE}{API_PAGE}): every public item of both crates with its signature. Each item's doc comment is on docs.rs: [ginga]({DOCS_RS['ginga']}) and [ginga-gpui]({DOCS_RS['ginga_gpui']}).",
        f'Add the engine with `ginga = "{version}"`.',
        f'A GPUI app\'s `[dependencies]`: `ginga-gpui = "{version}"`, `gpui = {{ package = "{gpui["package"]}", version = "{gpui["version"]}" }}` (the code says `gpui::`; the crate named `gpui` is another), and, to open a window with `gpui_platform::application()`, `gpui_platform = {{ package = "{platform["package"]}", version = "{platform["version"]}", features = {json.dumps(platform["features"])} }}`. The adapter pins this GPUI: an app must use the same one, or the compiler says "expected `Pixels`, found `Pixels`".',
        f'GPUI {gpui["version"].lstrip("=")} starts its reduced-motion flag off and never reads the desktop\'s setting: the app turns it on with `cx.set_reduce_motion(true)`, and the adapter follows it.',
        "Engine examples on these pages run as tests on every change; each engine recipe is a whole `main.rs`. GPUI recipes are whole gallery views that CI compiles.",
        "Check motion without a screen: `sample(now)` returns the value at any time, and `Trace::of(&motion, start, step)` writes it down as text.",
        "Until 1.0, a new minor version can change the API.",
        f"Every page below in one file: {SITE}llms-full.txt",
    ]
    sentences = re.split(r"(?<=[.:])\s+", " ".join(plain(first).split()))
    return " ".join(s for s in sentences if not s.endswith(":")), notes  # without the sentence that leads into a list


def absolute(text, page):
    """Turns the page's relative links into links on the site, for a file read on its own."""
    folder = str(Path(page).parent)
    base = SITE + ("" if folder == "." else folder + "/")

    def link(match):
        label, target = match.group(1), match.group(2)
        if re.match(r"^[a-z]+:", target) or target.startswith("#"):
            return match.group(0)
        path, _, anchor = target.partition("#")
        url = base + re.sub(r"\.md$", ".html", path)  # an image keeps its path
        while re.search(r"/[^/.]+/\.\./", url):
            url = re.sub(r"/[^/.]+/\.\./", "/", url, count=1)
        return f"[{label}]({url}{'#' + anchor if anchor else ''})"

    return re.sub(r"\[([^\]]*)\]\(([^)]+)\)", link, text)


def broken_links(files):
    """Links to the site in `files` that do not reach a built file, or an id on a page."""
    broken = []
    for name in files:
        for url in re.findall(re.escape(SITE) + r"[^)\s>]*", (OUT / name).read_text()):
            path, _, anchor = url[len(SITE):].partition("#")
            target = OUT / (path or "index.html")
            if not target.is_file():
                broken.append(f"{name}: {url} (no such file)")
            elif anchor and f'id="{anchor}"' not in target.read_text():
                broken.append(f"{name}: {url} (no such anchor)")
    return broken


def self_test():
    """What each reader of `llms.py` gives for small inputs, so a reader that breaks fails here
    even when the page and the source break alike."""
    assert absolute("[x](../gpui/look.md#y)", "engine/motion.md") == f"[x]({SITE}gpui/look.html#y)"
    assert absolute("[x](#y) [z](https://a.b/c.md)", "cost.md") == "[x](#y) [z](https://a.b/c.md)"

    assert use_leaves("a::{B, c::{D as E, self}, F as _}") == [(["a", "B"], "B"), (["a", "c", "D"], "E"), (["a", "c"], "c")]
    assert use_leaves("self::x::Y") == [(["self", "x", "Y"], "Y")]
    assert declared(["pub use ginga::{A};", "pub use self::b::B;", "pub use ginga;", "pub(crate) fn x()", "pub const fn y()", "pub struct Z"]) == ["ginga::A", "B", "ginga", "y", "Z"]
    lib = "//! pub struct Doc;\npub use ginga::{Look, Order};\npub use crate::m::{A as B};\npub struct C<T>(T);\n/* pub enum D */\npub(crate) fn e() {}\nmod m {\n    pub struct A;\n}\n"
    assert items_at_root(lib) == ["ginga::Look", "ginga::Order", "B", "C"]

    assert code_only('a("x { // y") /* pub fn z( */ \'{\' // c\n#[cfg(test)]\nmod t {\n    fn u() {}\n}\nb') == 'a("")  \'\' \n\n\n\n\nb'
    assert signature("pub fn f(\n    mut a: &mut std::rc::Rc<T>,\n    b: impl Fn(\n        crate::X,\n    ),\n) -> X\nwhere\n    T: Copy,\n") == "pub fn f(a: &mut Rc<T>, b: impl Fn(X)) -> X where T: Copy"
    source = """
pub fn free(n: [u8; 2]) -> u8 { n[0] }
impl<T: Copy> Holder<T> {
    pub const fn new(value: T) -> Self { Self(value) }
    /// pub fn hidden(&self)
    pub fn take(&mut self, label: &str) { let _ = "}"; }
}
impl<T> From<T> for Other where T: Copy {
    fn from(_: T) -> Self { Other }
}
pub trait Moves: Copy {
    fn moves(self);
}
macro_rules! each {
    ($($field:ident: $kind:ty;)*) => { impl Other { $(pub fn $field(self) -> Self { self })* } };
}
each! {
    left: f32;
    right: f32;
}
#[cfg(test)]
mod tests {
    impl Holder<u8> { pub fn helper(&self) {} }
}
"""
    assert signatures_in(source) == {
        None: {"pub fn free(n: [u8; 2]) -> u8"},
        "Holder": {"pub const fn new(value: T) -> Self", "pub fn take(&mut self, label: &str)"},
        "Other": {"pub fn left(self) -> Self", "pub fn right(self) -> Self"},
    }, signatures_in(source)

    page = """## `a`

- `pub fn free(n: [u8; 2]) -> u8`
- `pub struct Holder<T>`
  - `pub const fn new(value: T) -> Self`, `pub fn take(&mut self, label: &str)`
- `pub struct Other`
  - `pub fn left(self) -> Self`, `pub fn take(&mut self, label: &str)`
- `pub struct Holder<T>`

## `b`

- `pub fn free(n: [u8; 2]) -> u8`
"""
    known = {("a", owner): sigs for owner, sigs in signatures_in(source).items()}
    assert stale_signatures(page, known) == ["a::Other pub fn take(&mut self, label: &str)", "b:: pub fn free(n: [u8; 2]) -> u8"]
    assert api_differences(page, {"a": ["free", "Holder", "Moves"], "b": ["free"], "c": []}) == [
        "`a`: missing ['Moves'], extra ['Other'], listed twice ['Holder']",
        f"{API_PAGE} has no `## `c`` section",
    ]


def main():
    self_test()

    stale = stale_pins()
    if stale:
        sys.exit("The app's GPUI lines differ from the workspace's pin:\n" + "\n".join(stale))

    summary = list(pages())
    named = {page for _, _, page in summary}
    if named != set(ABOUT_PAGE):
        sys.exit(f"ABOUT_PAGE and SUMMARY.md differ: missing {sorted(named - set(ABOUT_PAGE))}, extra {sorted(set(ABOUT_PAGE) - named)}")

    api_page = (SRC / API_PAGE).read_text()
    differences = api_differences(api_page, {crate: root_items(crate) for crate in CRATE_ROOTS})
    if differences:
        sys.exit(f"{API_PAGE} and the crates' roots differ; give each root item a line `- `pub ..`` under its crate:\n" + "\n".join(differences))
    source = source_signatures()
    stale = stale_signatures(api_page, source)
    if stale:
        sys.exit(f"{API_PAGE} gives calls that the type they are under has no such `pub fn` for in its crate's source; copy each one's signature:\n" + "\n".join(stale))

    unshown = unshown_names()
    if unshown:
        sys.exit("These ABOUT_PAGE lines name what their page does not show; name only what it does:\n" + "\n".join(unshown))
    every_item = {name for crate in CRATE_ROOTS for name in root_items(crate)}
    if not set(UNSHOWN) <= every_item:
        sys.exit(f"UNSHOWN names what is no root item: {sorted(set(UNSHOWN) - every_item)}")
    unnamed = unnamed_items()
    if unnamed:
        sys.exit(f"No ABOUT_PAGE line but {API_PAGE}'s names these root items; name each in the line of the page that shows it, or say in UNSHOWN why no page does: {unnamed}")

    pitch, notes = about()
    index = [f"# ginga\n\n> {pitch}\n"] + [f"- {note}" for note in notes]
    full = [f"# ginga\n\n> {pitch}\n\nSource: {SITE}\n"]
    section = None
    for part, title, page in summary:
        text = as_shown(page)
        if not text.startswith("# "):
            sys.exit(f"{page} does not start with its title")
        (OUT / page).write_text(text)
        if part != section:
            section = part
            index.append(f"\n## {part}\n")
        index.append(f"- [{title}]({SITE}{page}): {ABOUT_PAGE[page]}")
        full.append(f"\n---\n\n<!-- {SITE}{page.replace('.md', '.html')} -->\n\n{absolute(text, page)}")
    (OUT / "llms.txt").write_text("\n".join(index) + "\n")
    (OUT / "llms-full.txt").write_text("\n".join(full))

    broken = broken_links(["llms.txt", "llms-full.txt"])
    for line in broken:
        print(line)
    if broken:
        sys.exit(f"{len(broken)} broken links in llms.txt and llms-full.txt")
    print(f"{len(summary)} pages written to llms.txt, llms-full.txt and .md files in {OUT}")


main()
