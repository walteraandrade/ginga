//! The book's GPUI examples. Each page includes its snippets from these files,
//! the lines between `// ANCHOR: name` and `// ANCHOR_END: name`, with mdBook's
//! `{{#include file:name}}`: so `cargo test -p ginga-gpui` compiles every one,
//! and the book's own crate, which runs the engine's examples, needs no GPUI.
//! They are built, not run: most need a window and a frame.
//!
//! A snippet in a function is written from the line's start, as the book shows
//! it, so the function is kept from `rustfmt`.
#![expect(
    dead_code,
    reason = "the examples are compiled for the book, and no test calls them"
)]
#![expect(
    clippy::unreadable_literal,
    clippy::items_after_statements,
    reason = "the examples read as the book shows them: colors as CSS writes them, and imports where they are used"
)]

mod coming_from;
mod drag;
mod glide;
mod island;
mod look;
mod look_moment;
mod r#loop;
mod opened;
mod presence;
mod shared;
mod variants;
mod view;
mod ways_in_and_out;

/// A file here that no `mod` reaches is compiled by nothing, though the book's
/// own crate leaves its snippets out: so each file is declared in its parent,
/// `main.rs` for this folder and `name.rs` for the folder `name/`.
#[test]
fn every_file_of_the_books_examples_is_a_module() {
    fn declared(parent: &std::path::Path, name: &str) -> bool {
        let source = std::fs::read_to_string(parent).expect("a parent module is readable");
        source.lines().any(|line| {
            let line = line.trim();
            line == format!("mod {name};") || line == format!("mod r#{name};")
        })
    }
    fn walk(dir: &std::path::Path, parent: &std::path::Path, missing: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("the folder is readable") {
            let path = entry.expect("an entry is readable").path();
            if path.is_dir() {
                walk(&path, &path.with_extension("rs"), missing);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .expect("a UTF-8 name");
                if path != parent && name != "main" && !declared(parent, name) {
                    missing.push(format!(
                        "{} has no `mod {name};` in {}",
                        path.display(),
                        parent.display()
                    ));
                }
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/book");
    let mut missing = Vec::new();
    walk(&root, &root.join("main.rs"), &mut missing);
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}
