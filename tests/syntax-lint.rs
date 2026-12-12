//! Integration tests for spec `syntax-lint` (`specs/syntax-lint/requirement.md`).

mod common;

use common::{Run, Sandbox, out};

/// Runs `md-lint --rule syntax-lint a.md` on `content` in a directory unique to `name`.
fn lint(name: &str, content: &str) -> Run {
    let sandbox = Sandbox::new(name);
    sandbox.write("a.md", content);
    sandbox.run(&["--rule", "syntax-lint", "a.md"])
}

#[test]
fn ac_1_renders_all_652_commonmark_examples() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/specs/syntax-lint/spec.json");
    let json = std::fs::read_to_string(path).unwrap();
    let examples: Vec<serde_json::Value> = serde_json::from_str(&json).unwrap();
    assert_eq!(examples.len(), 652);
    let failed: Vec<u64> = examples
        .iter()
        .filter(|example| {
            let markdown = example["markdown"].as_str().unwrap();
            md_lint::rules::syntax_lint::render_html(markdown) != example["html"].as_str().unwrap()
        })
        .map(|example| example["example"].as_u64().unwrap())
        .collect();
    assert!(failed.is_empty(), "failed examples: {failed:?}");
}

#[test]
fn ac_2_reports_hashes_not_followed_by_a_space() {
    assert_eq!(
        lint("syntax_lint_ac_2", "#Title\n\n##Sub\n\n# ok\n\n#\n"),
        out(
            "a.md:1:1: warning: '#' not followed by a space: not a heading [syntax-lint]\n\
             a.md:3:1: warning: '##' not followed by a space: not a heading [syntax-lint]\n",
            0
        )
    );
}

#[test]
fn ac_3_ignores_hashes_in_code() {
    assert_eq!(
        lint("syntax_lint_ac_3", "```\n#Title\n```\n`#tag`\n"),
        out("", 0)
    );
}

#[test]
fn ac_4_reports_unmatched_emphasis_delimiters() {
    assert_eq!(
        lint("syntax_lint_ac_4", "**「強調」**の例\n"),
        out(
            "a.md:1:1: warning: unmatched emphasis delimiter '**' [syntax-lint]\n\
             a.md:1:7: warning: unmatched emphasis delimiter '**' [syntax-lint]\n",
            0
        )
    );
}

#[test]
fn ac_5_ignores_matched_single_and_escaped_delimiters() {
    assert_eq!(
        lint(
            "syntax_lint_ac_5",
            "**強調**の例。5 * 3 = 15。\\*\\*literal\\*\\*\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_6_reports_undefined_link_references() {
    assert_eq!(
        lint(
            "syntax_lint_ac_6",
            "See [docs][ref] and [x][] and [api][].\n\n[api]: https://example.com\n"
        ),
        out(
            "a.md:1:5: warning: undefined link reference 'ref' [syntax-lint]\n\
             a.md:1:21: warning: undefined link reference 'x' [syntax-lint]\n",
            0
        )
    );
}

#[test]
fn ac_7_reports_dash_setext_heading() {
    assert_eq!(
        lint("syntax_lint_ac_7", "Intro text\n---\n"),
        out(
            "a.md:2:1: warning: '---' under a paragraph makes a setext heading [syntax-lint]\n",
            0
        )
    );
}

#[test]
fn ac_8_ignores_thematic_break_and_equals_setext_heading() {
    assert_eq!(
        lint("syntax_lint_ac_8", "Intro text\n\n---\n\nTitle\n===\n"),
        out("", 0)
    );
}

#[test]
fn ac_9_reports_list_markers_inside_a_paragraph() {
    assert_eq!(
        lint("syntax_lint_ac_9", "Steps:\n2. second\n3) third\n"),
        out(
            "a.md:2:1: warning: '2.' cannot start a list inside a paragraph [syntax-lint]\n\
             a.md:3:1: warning: '3)' cannot start a list inside a paragraph [syntax-lint]\n",
            0
        )
    );
}

#[test]
fn ac_10_ignores_a_list_that_starts_at_1() {
    assert_eq!(
        lint("syntax_lint_ac_10", "Steps:\n1. first\n2. second\n"),
        out("", 0)
    );
}

#[test]
fn ac_11_reports_destination_with_a_space() {
    assert_eq!(
        lint(
            "syntax_lint_ac_11",
            "[a](my file.md) and [b](<my file.md>)\n"
        ),
        out(
            "a.md:1:1: warning: not a link: destination contains a space [syntax-lint]\n",
            0
        )
    );
}
