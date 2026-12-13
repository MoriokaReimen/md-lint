//! Integration tests for spec `sentence-lint` (`specs/sentence-lint/requirement.md`).

mod common;

use common::{Run, Sandbox, out};

const TOO_LONG: &str = "a.md:1:1: warning: sentence too long (101 chars > 100) [sentence-lint]\n";

/// Runs `md-lint --rule sentence-lint a.md` on `markdown`, with `config` as `.md-lint.toml`
/// when given.
fn lint(name: &str, config: Option<&str>, markdown: &str) -> Run {
    let sandbox = Sandbox::new(name);
    if let Some(config) = config {
        sandbox.write(".md-lint.toml", config);
    }
    sandbox.write("a.md", markdown);
    sandbox.run(&["--rule", "sentence-lint", "a.md"])
}

#[test]
fn ac_1_reports_japanese_sentence_over_100_chars() {
    let markdown = format!("{}。\n", "あ".repeat(100));
    assert_eq!(
        lint("sentence_lint_ac_1", None, &markdown),
        out(TOO_LONG, 0)
    );
}

#[test]
fn ac_2_accepts_japanese_sentence_of_100_chars() {
    let markdown = format!("{}。\n", "あ".repeat(99));
    assert_eq!(lint("sentence_lint_ac_2", None, &markdown), out("", 0));
}

#[test]
fn ac_3_line_break_inside_paragraph_is_not_counted() {
    let markdown = format!("{}\n{}。\n", "あ".repeat(60), "い".repeat(40));
    assert_eq!(
        lint("sentence_lint_ac_3", None, &markdown),
        out(TOO_LONG, 0)
    );
}

#[test]
fn ac_4_measures_each_sentence_separately() {
    let markdown = format!("{}。{}。\n", "あ".repeat(60), "い".repeat(60));
    assert_eq!(lint("sentence_lint_ac_4", None, &markdown), out("", 0));
}

#[test]
fn ac_5_counts_link_text_but_not_destination() {
    let run = lint(
        "sentence_lint_ac_5",
        Some("[rules.sentence-lint]\nmax_chars = 8\n"),
        "詳細は[こちら](https://example.com/a/b/c)です。\n",
    );
    assert_eq!(
        run,
        out(
            "a.md:1:1: warning: sentence too long (9 chars > 8) [sentence-lint]\n",
            0
        )
    );
}

#[test]
fn ac_6_does_not_count_code_span() {
    let run = lint(
        "sentence_lint_ac_6",
        Some("[rules.sentence-lint]\nmax_chars = 8\n"),
        "値は`abcdefghijklmnop`です。\n",
    );
    assert_eq!(run, out("", 0));
}

#[test]
fn ac_7_max_chars_applies_to_heading_at_its_text_position() {
    let run = lint(
        "sentence_lint_ac_7",
        Some("[rules.sentence-lint]\nmax_chars = 3\n"),
        "# あいうえ\n",
    );
    assert_eq!(
        run,
        out(
            "a.md:1:3: warning: sentence too long (4 chars > 3) [sentence-lint]\n",
            0
        )
    );
}

#[test]
fn ac_8_reports_english_sentence_over_30_words() {
    let markdown = format!("{}end.\n", "word ".repeat(30));
    assert_eq!(
        lint("sentence_lint_ac_8", None, &markdown),
        out(
            "a.md:1:1: warning: sentence too long (31 words > 30) [sentence-lint]\n",
            0
        )
    );
}

#[test]
fn ac_9_max_words_applies_and_finding_is_at_second_sentence() {
    let run = lint(
        "sentence_lint_ac_9",
        Some("[rules.sentence-lint]\nmax_words = 3\n"),
        "Short. This one is long.\n",
    );
    assert_eq!(
        run,
        out(
            "a.md:1:8: warning: sentence too long (4 words > 3) [sentence-lint]\n",
            0
        )
    );
}

#[test]
fn ac_10_ignores_fenced_code_block() {
    let markdown = format!("```\n{}\n```\n", "あ".repeat(200));
    assert_eq!(lint("sentence_lint_ac_10", None, &markdown), out("", 0));
}
