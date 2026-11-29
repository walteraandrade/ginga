//! The book's GPUI examples. Each page includes its snippets from these files,
//! the lines between `// ANCHOR: name` and `// ANCHOR_END: name`, with mdBook's
//! `{{#include file:name}}`: so `cargo test -p ginga-gpui` compiles every one,
//! and the book's own crate, which runs the engine's examples, needs no GPUI.
//! They are built, not run: most need a window and a frame. The tests below
//! check that each file is declared as a module, and that no doc example of
//! the adapter is `ignore`.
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

/// A file here or in the gallery that no `mod` reaches is compiled by nothing,
/// though the book's own crate leaves out a block that includes it: so each
/// file is declared in its parent, `main.rs` for the folder and `name.rs` or
/// `name/mod.rs` for the folder `name/`.
#[test]
fn every_file_the_book_includes_from_is_a_module() {
    fn declared(parent: &std::path::Path, name: &str) -> bool {
        // A folder with neither `name.rs` nor `name/mod.rs` declares nothing.
        std::fs::read_to_string(parent).is_ok_and(|source| {
            source.lines().any(|line| {
                let line = line.trim();
                line == format!("mod {name};") || line == format!("mod r#{name};")
            })
        })
    }
    fn walk(dir: &std::path::Path, parent: &std::path::Path, missing: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("the folder is readable") {
            let path = entry.expect("an entry is readable").path();
            if path.is_dir() {
                let file = path.with_extension("rs");
                if file.is_file() {
                    walk(&path, &file, missing);
                } else {
                    // A folder with a `mod.rs` is itself a module of the folder above.
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .expect("a UTF-8 name");
                    if !declared(parent, name) {
                        missing.push(format!(
                            "{} has no `mod {name};` in {}",
                            path.display(),
                            parent.display()
                        ));
                    }
                    walk(&path, &path.join("mod.rs"), missing);
                }
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .expect("a UTF-8 name");
                if path != parent && !declared(parent, name) {
                    missing.push(format!(
                        "{} has no `mod {name};` in {}",
                        path.display(),
                        parent.display()
                    ));
                }
            }
        }
    }
    let mut missing = Vec::new();
    for folder in ["tests/book", "examples/gallery"] {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
        walk(&root, &root.join("main.rs"), &mut missing);
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

/// The adapter's doc examples are compiled by `cargo test`, unless one is
/// marked `ignore`, which rustdoc builds into nothing.
#[test]
fn no_doc_example_of_the_adapter_is_ignored() {
    fn walk(dir: &std::path::Path, ignored: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("the folder is readable") {
            let path = entry.expect("an entry is readable").path();
            if path.is_dir() {
                walk(&path, ignored);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let source = std::fs::read_to_string(&path).expect("a source file is readable");
                for (n, line) in source.lines().enumerate() {
                    let doc = line.trim_start();
                    let Some(doc) = doc.strip_prefix("///").or_else(|| doc.strip_prefix("//!"))
                    else {
                        continue;
                    };
                    // rustdoc splits an info string on commas and whitespace.
                    let ignore = doc.trim_start().strip_prefix("```").is_some_and(|info| {
                        info.split(|c: char| c == ',' || c.is_whitespace())
                            .any(|word| word == "ignore")
                    });
                    if ignore {
                        ignored.push(format!("{}:{}", path.display(), n + 1));
                    }
                }
            }
        }
    }
    let mut ignored = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut ignored,
    );
    assert!(
        ignored.is_empty(),
        "an `ignore` block, which no test compiles, at {}: write the example so it compiles, \
         hiding its scaffolding behind `# ` lines",
        ignored.join(", ")
    );
}
