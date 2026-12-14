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

/// The version string of spec `version-info` FR-1: `<version> (<hash>)`, where `<hash>` is
/// the short git hash recorded by the build script (`-dirty` suffix, or `unknown`).
pub const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("MD_LINT_GIT_HASH"),
    ")"
);

// Runs the unit tests of the build script (spec `version-info` FR-1); `main` is unused here.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../build.rs"]
mod build_script;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_1_version_is_cargo_version_and_hash() {
        let shape = regex::Regex::new(r"^(\S+) \(([0-9a-f]{7}(-dirty)?|unknown)\)$").unwrap();
        let caps = shape
            .captures(VERSION)
            .unwrap_or_else(|| panic!("{VERSION:?}"));
        assert_eq!(&caps[1], env!("CARGO_PKG_VERSION"));
    }
}
