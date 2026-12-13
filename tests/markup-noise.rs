//! Integration tests for spec `markup-noise` (`specs/markup-noise/requirement.md`).

mod common;

use common::{Run, Sandbox, out};

/// Runs `md-lint --rule markup-noise a.md` with `a.md` = `text` and, when given,
/// `.md-lint.toml` = `config`.
fn lint(name: &str, config: Option<&str>, text: &str) -> Run {
    let sandbox = Sandbox::new(name);
    if let Some(config) = config {
        sandbox.write(".md-lint.toml", config);
    }
    sandbox.write("a.md", text);
    sandbox.run(&["--rule", "markup-noise", "a.md"])
}

#[test]
fn ac_1_reports_blank_line_run_over_default_limit() {
    assert_eq!(
        lint("markup_noise_ac_1", None, "a\n\n\n\nb\n"),
        out(
            "a.md:2:1: warning: too many consecutive blank lines (3) [markup-noise]\n",
            0
        )
    );
}

#[test]
fn ac_2_allows_blank_line_run_at_default_limit() {
    assert_eq!(lint("markup_noise_ac_2", None, "a\n\n\nb\n"), out("", 0));
}

#[test]
fn ac_3_ignores_blank_lines_in_fenced_code_block() {
    assert_eq!(
        lint("markup_noise_ac_3", None, "```\n\n\n\n\n```\n"),
        out("", 0)
    );
}

#[test]
fn ac_4_max_blank_lines_option_sets_limit() {
    assert_eq!(
        lint(
            "markup_noise_ac_4",
            Some("[rules.markup-noise]\nmax_blank_lines = 0\n"),
            "a\n\nb\n"
        ),
        out(
            "a.md:2:1: warning: too many consecutive blank lines (1) [markup-noise]\n",
            0
        )
    );
}

#[test]
fn ac_5_reports_repeated_symbol_in_prose() {
    assert_eq!(
        lint("markup_noise_ac_5", None, "Great★★★★★\n"),
        out(
            "a.md:1:6: warning: repeated symbol '★' (5 times) [markup-noise]\n",
            0
        )
    );
}

#[test]
fn ac_6_ignores_short_run_and_thematic_break() {
    assert_eq!(
        lint("markup_noise_ac_6", None, "Wow!!!\n\n----\n"),
        out("", 0)
    );
}

#[test]
fn ac_7_min_symbol_run_option_sets_limit() {
    assert_eq!(
        lint(
            "markup_noise_ac_7",
            Some("[rules.markup-noise]\nmin_symbol_run = 3\n"),
            "Wow!!!\n"
        ),
        out(
            "a.md:1:4: warning: repeated symbol '!' (3 times) [markup-noise]\n",
            0
        )
    );
}

#[test]
fn ac_8_reports_html_start_tags_inline_and_in_block() {
    assert_eq!(
        lint("markup_noise_ac_8", None, "a <BR> b\n\n<div>\nx\n</div>\n"),
        out(
            "a.md:1:3: warning: HTML tag '<br>' [markup-noise]\n\
             a.md:3:1: warning: HTML tag '<div>' [markup-noise]\n",
            0
        )
    );
}

#[test]
fn ac_9_reports_empty_link_destination_text_and_image_source() {
    assert_eq!(
        lint("markup_noise_ac_9", None, "[a]() [](b) ![c]()\n"),
        out(
            "a.md:1:1: warning: link with empty destination [markup-noise]\n\
             a.md:1:7: warning: link with empty text [markup-noise]\n\
             a.md:1:13: warning: image with empty source [markup-noise]\n",
            0
        )
    );
}

#[test]
fn ac_10_link_holding_only_an_image_has_text() {
    assert_eq!(
        lint(
            "markup_noise_ac_10",
            None,
            "[![logo](logo.png)](https://example.com)\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_11_reports_large_comment_but_not_small_one_or_tags() {
    assert_eq!(
        lint(
            "markup_noise_ac_11",
            None,
            "<!--\na\nb\n-->\n\n<!--\nc\n-->\n"
        ),
        out(
            "a.md:1:1: warning: large HTML comment (4 lines) [markup-noise]\n",
            0
        )
    );
}

#[test]
fn ac_12_max_comment_lines_option_sets_limit() {
    assert_eq!(
        lint(
            "markup_noise_ac_12",
            Some("[rules.markup-noise]\nmax_comment_lines = 4\n"),
            "<!--\na\nb\n-->\n"
        ),
        out("", 0)
    );
}
