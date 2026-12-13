//! Integration tests for spec `paragraph-nesting` (one test per acceptance criterion).

mod common;

use common::{Run, Sandbox, out};

const ARGS: &[&str] = &["--rule", "paragraph-nesting", "a.md"];

/// Runs `md-lint --rule paragraph-nesting a.md` on `markdown`, with `config` as
/// `.md-lint.toml` when it is not empty.
fn lint(name: &str, config: &str, markdown: &str) -> Run {
    let sandbox = Sandbox::new(name);
    sandbox.write("a.md", markdown);
    if !config.is_empty() {
        sandbox.write(".md-lint.toml", config);
    }
    sandbox.run(ARGS)
}

#[test]
fn ac_1_reports_paragraph_of_401_chars() {
    let markdown = format!("{}\n", "a".repeat(401));
    assert_eq!(
        lint("paragraph_nesting_ac_1", "", &markdown),
        out(
            "a.md:1:1: warning: paragraph too long (401 chars > 400) [paragraph-nesting]\n",
            0
        )
    );
}

#[test]
fn ac_2_counts_characters_not_bytes_and_skips_line_breaks() {
    let markdown = format!("{}\n{}\n", "a".repeat(200), "い".repeat(200));
    assert_eq!(lint("paragraph_nesting_ac_2", "", &markdown), out("", 0));
}

#[test]
fn ac_3_reports_long_paragraph_in_list_item_after_marker() {
    let markdown = format!("- {}\n", "x".repeat(401));
    assert_eq!(
        lint("paragraph_nesting_ac_3", "", &markdown),
        out(
            "a.md:1:3: warning: paragraph too long (401 chars > 400) [paragraph-nesting]\n",
            0
        )
    );
}

#[test]
fn ac_4_max_paragraph_chars_option_excludes_leading_indentation() {
    assert_eq!(
        lint(
            "paragraph_nesting_ac_4",
            "[rules.paragraph-nesting]\nmax_paragraph_chars = 5\n",
            "abc\n  def\n"
        ),
        out(
            "a.md:1:1: warning: paragraph too long (6 chars > 5) [paragraph-nesting]\n",
            0
        )
    );
}

#[test]
fn ac_5_reports_depth_4_list_once_at_first_marker() {
    assert_eq!(
        lint(
            "paragraph_nesting_ac_5",
            "",
            "- a\n  - b\n    - c\n      - d\n      - e\n"
        ),
        out(
            "a.md:4:7: warning: list nested too deeply (depth 4 > 3) [paragraph-nesting]\n",
            0
        )
    );
}

#[test]
fn ac_6_depth_3_list_is_not_reported() {
    assert_eq!(
        lint("paragraph_nesting_ac_6", "", "- a\n  - b\n    - c\n"),
        out("", 0)
    );
}

#[test]
fn ac_7_ordered_and_bullet_lists_count_alike() {
    assert_eq!(
        lint(
            "paragraph_nesting_ac_7",
            "",
            "1. a\n   - b\n     1. c\n        - d\n"
        ),
        out(
            "a.md:4:9: warning: list nested too deeply (depth 4 > 3) [paragraph-nesting]\n",
            0
        )
    );
}

#[test]
fn ac_8_reports_every_list_deeper_than_the_limit() {
    assert_eq!(
        lint(
            "paragraph_nesting_ac_8",
            "",
            "- a\n  - b\n    - c\n      - d\n        - e\n"
        ),
        out(
            "a.md:4:7: warning: list nested too deeply (depth 4 > 3) [paragraph-nesting]\n\
             a.md:5:9: warning: list nested too deeply (depth 5 > 3) [paragraph-nesting]\n",
            0
        )
    );
}

#[test]
fn ac_9_max_list_depth_option_sets_the_limit() {
    assert_eq!(
        lint(
            "paragraph_nesting_ac_9",
            "[rules.paragraph-nesting]\nmax_list_depth = 1\n",
            "- a\n  - b\n"
        ),
        out(
            "a.md:2:3: warning: list nested too deeply (depth 2 > 1) [paragraph-nesting]\n",
            0
        )
    );
}
