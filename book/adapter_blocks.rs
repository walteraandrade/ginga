// Which blocks of a page `build.rs` leaves out. Included by `build.rs`, and by
// `lib.rs`, whose tests check it.

/// Where the GPUI examples are compiled: a block that only includes files from here is the adapter's.
const ADAPTER_DIR: &str = "crates/ginga-gpui/";

/// The page without its blocks that only include the adapter's files, each
/// left as as many empty lines, so an example keeps its line. A block marked
/// `ignore` fails the build: it would never be compiled.
fn without_adapter_blocks(page: &str, text: &str) -> String {
    let mut kept = String::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some(info) = line
            .trim_start()
            .strip_prefix("```")
            .filter(|info| !info.trim().is_empty())
        else {
            kept.push_str(line);
            kept.push('\n');
            continue;
        };
        // rustdoc splits an info string on commas and whitespace.
        assert!(
            !info
                .split(|c: char| c == ',' || c.is_whitespace())
                .any(|word| word == "ignore"),
            "{page} has an `ignore` block, which no test compiles: write an engine example \
             as a `rust` block, or include a GPUI one from a file in {ADAPTER_DIR} with \
             `{{{{#include file:anchor}}}}`"
        );
        let mut block = vec![line];
        let mut closed = false;
        for line in lines.by_ref() {
            block.push(line);
            if line.trim_start().starts_with("```") {
                closed = true;
                break;
            }
        }
        assert!(
            closed,
            "{page} has a code block that is never closed: end it with a line of ```"
        );
        let body = &block[1..block.len() - 1];
        let adapters = body
            .iter()
            .filter(|line| !line.trim().is_empty())
            .all(|line| line.trim_start().starts_with("{{#include ") && line.contains(ADAPTER_DIR));
        let dropped = adapters && body.iter().any(|line| !line.trim().is_empty());
        for line in block {
            if !dropped {
                kept.push_str(line);
            }
            kept.push('\n');
        }
    }
    kept
}
