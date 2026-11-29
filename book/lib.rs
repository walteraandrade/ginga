//! The book's examples, run as tests.
//!
//! `build.rs` reads `src/SUMMARY.md` and writes one item for each page it links, with the page as
//! its doc comment, so `cargo test` runs every example of every page in the book, and a new page
//! needs nothing more than its line in `SUMMARY.md`. This crate is not published: the engine's
//! package ships only its README, whose examples `crates/ginga` runs.

#[cfg(doctest)]
include!(concat!(env!("OUT_DIR"), "/pages.rs"));

#[cfg(test)]
mod adapter_blocks {
    include!("adapter_blocks.rs");

    const LOOK: &str = "{{#include ../../crates/ginga-gpui/tests/book/look.rs:card}}";

    #[test]
    fn a_block_that_only_includes_the_adapters_files_is_left_as_empty_lines() {
        let page = format!("before\n```rust\n{LOOK}\n\n{LOOK}\n```\nafter\n");
        assert_eq!(
            without_adapter_blocks("look.md", &page),
            "before\n\n\n\n\n\nafter\n"
        );
    }

    #[test]
    fn an_indented_block_that_only_includes_the_adapters_files_is_left_out() {
        let page = format!("- a step:\n  ```rust\n  {LOOK}\n  ```\n");
        assert_eq!(
            without_adapter_blocks("look.md", &page),
            "- a step:\n\n\n\n"
        );
    }

    #[test]
    fn a_block_that_includes_the_gallery_is_left_out() {
        let page = "```rust\n{{#include ../../crates/ginga-gpui/examples/gallery/look.rs}}\n```\n";
        assert_eq!(without_adapter_blocks("recipes.md", page), "\n\n\n");
    }

    #[test]
    fn an_include_with_code_after_it_on_its_line_is_kept() {
        let page = format!("```rust\n{LOOK} broken();\n```\n");
        assert_eq!(without_adapter_blocks("look.md", &page), page);
    }

    #[test]
    fn an_include_from_a_folder_the_adapter_does_not_compile_is_kept() {
        let page = "```rust\n{{#include ../../crates/ginga-gpui/src/lib.rs}}\n```\n";
        assert_eq!(without_adapter_blocks("look.md", page), page);
    }

    #[test]
    fn a_block_that_mixes_an_include_with_code_is_kept() {
        let page = format!("```rust\n{LOOK}\nlet more = 1;\n```\n");
        assert_eq!(without_adapter_blocks("look.md", &page), page);
    }

    #[test]
    fn an_engine_block_and_an_include_from_elsewhere_are_kept() {
        let page = "```rust\nlet x = 1;\n```\ntext\n```rust\n{{#include ../examples/a.rs}}\n```\n";
        assert_eq!(without_adapter_blocks("engine.md", page), page);
    }

    #[test]
    fn an_empty_block_and_a_plain_block_are_kept() {
        let page = "```rust\n```\n```\n{{#include ../../crates/ginga-gpui/x.rs}}\n```\n";
        assert_eq!(without_adapter_blocks("look.md", page), page);
    }

    #[test]
    #[should_panic(expected = "look.md has an `ignore` block")]
    fn a_block_marked_ignore_after_a_comma_fails() {
        let _ = without_adapter_blocks("look.md", "```rust,ignore\nlet x = 1;\n```\n");
    }

    #[test]
    #[should_panic(expected = "look.md has an `ignore` block")]
    fn a_block_marked_ignore_after_a_space_fails() {
        let _ = without_adapter_blocks("look.md", "```rust ignore\nlet x = 1;\n```\n");
    }

    #[test]
    #[should_panic(expected = "look.md has an `ignore` block")]
    fn an_indented_block_marked_ignore_fails() {
        let _ = without_adapter_blocks("look.md", "1. step\n   ```ignore\n   let x = 1;\n   ```\n");
    }

    #[test]
    #[should_panic(expected = "look.md has a code block that is never closed")]
    fn a_block_at_the_end_of_a_page_that_is_never_closed_fails() {
        let _ = without_adapter_blocks("look.md", "text\n```rust\n");
    }

    #[test]
    #[should_panic(expected = "look.md has a code block that is never closed")]
    fn a_block_with_code_that_is_never_closed_fails() {
        let _ = without_adapter_blocks("look.md", "```rust\nlet x = 1;\nlet y = 2;\n");
    }

    #[test]
    fn a_longer_fence_holds_a_shorter_one() {
        let page = format!("````md\n```rust\n{LOOK}\n```\n````\ntext\n");
        assert_eq!(without_adapter_blocks("look.md", &page), page);
    }

    #[test]
    fn a_tilde_block_that_only_includes_the_adapters_files_is_left_out() {
        let page = format!("~~~rust\n{LOOK}\n```\n~~~\n");
        assert_eq!(without_adapter_blocks("look.md", &page), page);
        let page = format!("~~~rust\n{LOOK}\n~~~~\n");
        assert_eq!(without_adapter_blocks("look.md", &page), "\n\n\n");
    }

    #[test]
    fn a_plain_fence_opens_a_block() {
        let page = format!("```\n{LOOK}\n```\n");
        assert_eq!(without_adapter_blocks("look.md", &page), "\n\n\n");
    }

    #[test]
    #[should_panic(expected = "look.md has an `ignore` block")]
    fn a_block_ignored_on_one_target_fails() {
        let _ = without_adapter_blocks("look.md", "```rust,ignore-linux\nlet x = 1;\n```\n");
    }

    #[test]
    #[should_panic(expected = "look.md has an `ignore` block")]
    fn a_long_fence_marked_ignore_fails() {
        let _ = without_adapter_blocks("look.md", "````ignore\nlet x = 1;\n````\n");
    }

    #[test]
    #[should_panic(expected = "look.md has an `ignore` block")]
    fn a_tilde_fence_marked_ignore_fails() {
        let _ = without_adapter_blocks("look.md", "~~~rust,ignore\nlet x = 1;\n~~~\n");
    }

    #[test]
    #[should_panic(
        expected = "look.md has a code block that is never closed: end it with a line of ````"
    )]
    fn a_shorter_fence_does_not_close_a_longer_one() {
        let _ = without_adapter_blocks("look.md", "````rust\nlet x = 1;\n```\n");
    }
}
