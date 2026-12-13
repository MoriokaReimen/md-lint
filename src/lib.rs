//! md-lint: a Markdown linter for AI inputs and human readability.
//!
//! Layers, from pure to I/O:
//! - [`document`]: one parsed input file (lines, frontmatter, CommonMark events, prose, headings).
//! - [`rules`]: one module per rule; each implements [`rules::Rule`] and is pure unless it says otherwise.
//! - [`config`]: the `.md-lint.toml` model and its validation.
//! - [`runner`]: finds input files and lints them in parallel.
//! - [`fix`]: repairs the findings that have exactly one safe repair (`--fix`).
//! - [`cli`]: argument parsing, printing and exit codes.
//! - [`tui`]: the interactive terminal mode (`--tui`).
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod cli;
pub mod config;
pub mod document;
pub mod finding;
pub mod fix;
pub mod rules;
pub mod runner;
pub mod todo;
pub mod tui;
