---
paths:
  - "**/src/**/*.rs"
  - "**/Cargo.toml"
---

# Coding

Also follow `CLAUDE.md` → Scope and Completion Checklist.

- **Doc comments:** Every public item gets a doc comment: `///` for items and `//!` for modules. Public items are modules, structs and enums, plus traits, functions and methods. Explain the purpose, the arguments and the return value. Also explain error conditions and non-obvious invariants or edge cases. Add a `# Examples` block for public APIs where it helps. Don't just restate the name.
- **Errors:** Return `Result` for recoverable failures; do not use `unwrap()`/`expect()` outside tests unless the invariant is documented in a comment.
- **Crates:** Prefer well-maintained crates over hand-written equivalents. Remove any crate that becomes unused (`cargo machete`).
- **Readability:** Keep functions small with shallow nesting. Stay within the complexity limits in `CLAUDE.md` → Completion Checklist; when a function nears them, extract match arms or loop bodies into named functions.

- **Let the compiler enforce the rules:** put `#![warn(missing_docs)]` and `#![forbid(unsafe_code)]` in the crate root (`lib.rs`, or `main.rs` if there is no library), so `cargo clippy -- -D warnings` catches a missing doc comment.
- **Keep lint logic pure:** a check takes the Markdown text (`&str`) and returns its findings. Reading files, printing and choosing the exit code happen only in the CLI layer (`main.rs`). This keeps unit tests free of I/O.
- **Parse, don't regex:** use a CommonMark parser crate for Markdown structure (headings, lists, code blocks). Regex on raw lines breaks on code blocks and nested syntax.
- **One place for output:** format findings in one function, so output stays the same across features and matches `contract.md`.
- **Use what exists:** before adding a helper, type or crate, look for one already in `src/` or `Cargo.toml`.
