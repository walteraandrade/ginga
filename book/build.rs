//! Writes one item for each page that `src/SUMMARY.md` links, with the page as its doc comment.
//!
//! A GPUI example is not in the page: the page includes it from a file in
//! `crates/ginga-gpui`, whose tests compile it (`{{#include file:anchor}}`).
//! Such a block is left out of the doc comment, so this crate needs no GPUI.
//! What is left out is decided in `adapter_blocks.rs`, which `lib.rs` tests.

use std::{env, fmt::Write as _, fs, path::Path};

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

include!("adapter_blocks.rs");
