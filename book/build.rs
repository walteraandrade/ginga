//! Writes one item for each page that `src/SUMMARY.md` links, with the page as its doc comment.
//!
//! A GPUI example is not in the page: the page includes it from a file in
//! `crates/ginga-gpui`, whose tests compile it (`{{#include file:anchor}}`).
//! Such a block is left out of the doc comment, so this crate needs no GPUI.

use std::{env, fmt::Write as _, fs, path::Path};

/// Where the GPUI examples are compiled: a block that only includes files from here is the adapter's.
const ADAPTER_DIR: &str = "crates/ginga-gpui/";

fn main() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let out = Path::new(&env::var("OUT_DIR").expect("cargo sets OUT_DIR")).to_path_buf();
    let summary = src.join("SUMMARY.md");
    println!("cargo::rerun-if-changed={}", summary.display());
    let summary = fs::read_to_string(&summary).expect("book/src/SUMMARY.md is readable");

    let mut items = String::new();
    for (n, page) in summary
        .split("](")
        .skip(1)
        .filter_map(|rest| rest.split_once(')'))
        .map(|(link, _)| link)
        .enumerate()
    {
        let path = src.join(page);
        assert!(
            path.is_file(),
            "SUMMARY.md links {page}, which is not a file in book/src"
        );
        println!("cargo::rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path).expect("a page of the book is readable");
        // Written at the page's own path, so rustdoc names a failing example by its page.
        let doc = out.join(page);
        fs::create_dir_all(doc.parent().expect("a page is a file in a folder"))
            .expect("OUT_DIR is writable");
        fs::write(&doc, without_adapter_blocks(page, &text)).expect("OUT_DIR is writable");
        writeln!(
            items,
            "#[doc = include_str!({:?})]\npub struct Page{n};",
            doc.display().to_string()
        )
        .expect("writing to a String cannot fail");
    }

    fs::write(out.join("pages.rs"), items).expect("OUT_DIR is writable");
}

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
