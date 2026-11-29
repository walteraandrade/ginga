// Which blocks of a page `build.rs` leaves out. Included by `build.rs`, and by
// `lib.rs`, whose tests check it.

/// The folders whose files the adapter compiles: its book examples, which
/// `tests/book/main.rs` declares, and its gallery, which `examples/gallery/main.rs`
/// declares; a test there fails on a file no `mod` reaches. A block made only of
/// includes from these is the adapter's.
const COMPILED_DIRS: [&str; 2] = [
    "crates/ginga-gpui/tests/book/",
    "crates/ginga-gpui/examples/gallery/",
];

/// A fence that opens or closes a code block: its character, its length and
/// its info string. Three or more backticks or tildes, as `CommonMark` says;
/// a backtick fence's info string has no backtick.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let line = line.trim_start();
    let mark = line.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let length = line.chars().take_while(|c| *c == mark).count();
    let info = &line[length..];
    (length >= 3 && !(mark == '`' && info.contains('`'))).then_some((mark, length, info))
}

/// Whether `line` closes a block opened by `length` of `mark`: the same
/// character, at least as many, and nothing after but whitespace.
fn closes(line: &str, mark: char, length: usize) -> bool {
    fence(line).is_some_and(|(m, n, info)| m == mark && n >= length && info.trim().is_empty())
}

/// Whether rustdoc skips a block with this info string: it splits the string
/// on commas and whitespace, and `ignore-<target>` skips it on that target.
fn ignored(info: &str) -> bool {
    info.split(|c: char| c == ',' || c.is_whitespace())
        .any(|word| word == "ignore" || word.starts_with("ignore-"))
}

/// Whether `line` is one `{{#include path}}` of a file the adapter compiles,
/// with nothing else on the line.
fn includes_a_compiled_file(line: &str) -> bool {
    line.trim()
        .strip_prefix("{{#include ")
        .and_then(|rest| rest.strip_suffix("}}"))
        .is_some_and(|target| {
            !target.contains(|c: char| c.is_whitespace() || c == '}' || c == '{')
                && COMPILED_DIRS.iter().any(|dir| target.contains(dir))
        })
}

/// The page without its blocks that only include files the adapter compiles,
/// each left as as many empty lines, so an example keeps its line. A block
/// marked `ignore` fails the build: it would never be compiled.
fn without_adapter_blocks(page: &str, text: &str) -> String {
    let mut kept = String::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some((mark, length, info)) = fence(line) else {
            kept.push_str(line);
            kept.push('\n');
            continue;
        };
        assert!(
            !ignored(info),
            "{page} has an `ignore` block, which no test compiles: write an engine example \
             as a `rust` block, or include a GPUI one from a file in {} with \
             `{{{{#include file:anchor}}}}`",
            COMPILED_DIRS[0]
        );
        let mut block = vec![line];
        let mut closed = false;
        for line in lines.by_ref() {
            block.push(line);
            if closes(line, mark, length) {
                closed = true;
                break;
            }
        }
        assert!(
            closed,
            "{page} has a code block that is never closed: end it with a line of {}",
            mark.to_string().repeat(length)
        );
        let body = &block[1..block.len() - 1];
        let dropped = body.iter().any(|line| !line.trim().is_empty())
            && body
                .iter()
                .filter(|line| !line.trim().is_empty())
                .all(|line| includes_a_compiled_file(line));
        for line in block {
            if !dropped {
                kept.push_str(line);
            }
            kept.push('\n');
        }
    }
    kept
}
