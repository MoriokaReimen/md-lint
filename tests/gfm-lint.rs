//! Integration tests for spec `gfm-lint` (`specs/gfm-lint/requirement.md`). AC-15 and
//! AC-16 need the TUI screen and are unit-tested in `src/tui/mod.rs`
//! (`gfm_lint_ac_15_...`, `gfm_lint_ac_16_...`).

mod common;

use common::{Run, Sandbox, out};

const MALFORMED: &str = "a.md:1:3: warning: malformed task list marker '[]' [gfm-lint]\n";

/// Runs `md-lint --rule gfm-lint a.md` on `content` in a directory unique to `name`.
fn lint(name: &str, content: &str) -> Run {
    let sandbox = Sandbox::new(name);
    sandbox.write("a.md", content);
    sandbox.run(&["--rule", "gfm-lint", "a.md"])
}

/// A sandbox with `.md-lint.toml` = `config` (contract C-43) and `a.md` = `"- [] a\n"`.
fn configured(name: &str, config: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox.write_config(config).write("a.md", "- [] a\n");
    sandbox
}

#[test]
fn ac_1_reports_malformed_task_list_markers() {
    assert_eq!(
        lint(
            "gfm_lint_ac_1",
            "- [] a\n- [ x ] b\n1. [  ] c\n- [ ] d\n- [X] e\n"
        ),
        out(
            "a.md:1:3: warning: malformed task list marker '[]' [gfm-lint]\n\
             a.md:2:3: warning: malformed task list marker '[ x ]' [gfm-lint]\n\
             a.md:3:4: warning: malformed task list marker '[  ]' [gfm-lint]\n",
            0
        )
    );
}

#[test]
fn ac_2_ignores_brackets_that_are_not_task_list_markers() {
    assert_eq!(
        lint("gfm_lint_ac_2", "- [ x ]y\n\n[] a\n\n- text [] a\n"),
        out("", 0)
    );
}

#[test]
fn ac_3_reports_markers_not_followed_by_a_space() {
    assert_eq!(
        lint(
            "gfm_lint_ac_3",
            "- [x]done\n- [ ]todo\n- [x](u.md)\n- [x] ok\n- [x]\n"
        ),
        out(
            "a.md:1:3: warning: task list marker '[x]' not followed by a space [gfm-lint]\n\
             a.md:2:3: warning: task list marker '[ ]' not followed by a space [gfm-lint]\n",
            0
        )
    );
}

#[test]
fn ac_4_reports_unmatched_strikethrough_delimiters() {
    assert_eq!(
        lint(
            "gfm_lint_ac_4",
            "This ~~has a\n\nnew ~~ok~~ and ~~~not~~~ here.\n"
        ),
        out(
            "a.md:1:6: warning: unmatched strikethrough delimiter '~~' [gfm-lint]\n\
             a.md:3:16: warning: unmatched strikethrough delimiter '~~~' [gfm-lint]\n\
             a.md:3:22: warning: unmatched strikethrough delimiter '~~~' [gfm-lint]\n",
            0
        )
    );
}

#[test]
fn ac_5_ignores_matched_single_escaped_and_code_tildes() {
    assert_eq!(
        lint(
            "gfm_lint_ac_5",
            "~~done~~ and ~5 and \\~\\~x and `~~`\n\n~~~text\n~~\n~~~\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_6_reports_bare_urls() {
    assert_eq!(
        lint(
            "gfm_lint_ac_6",
            "See https://example.com/a. And (https://example.com/b) too.\n"
        ),
        out(
            "a.md:1:5: warning: bare URL is a link only in GFM [gfm-lint]\n\
             a.md:1:33: warning: bare URL is a link only in GFM [gfm-lint]\n",
            0
        )
    );
}

#[test]
fn ac_7_ignores_urls_that_are_not_bare() {
    assert_eq!(
        lint(
            "gfm_lint_ac_7",
            "<https://example.com/c> and [d](https://example.com/d) and [https://example.com/e](e.md) and `https://example.com/f` and xhttps://example.com/g and http://localhost/h\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_17_url_without_a_domain_after_removal_is_not_bare_and_markup_ends_a_url() {
    assert_eq!(
        lint(
            "gfm_lint_ac_17",
            "See https://a.__ and https://example.com/*a* here.\n"
        ),
        out(
            "a.md:1:22: warning: bare URL is a link only in GFM [gfm-lint]\n",
            0
        )
    );
}

#[test]
fn ac_8_reports_disallowed_html_tags() {
    assert_eq!(
        lint(
            "gfm_lint_ac_8",
            "<script>alert(1)</script>\n\nA <XMP> and <em>b</em>.\n"
        ),
        out(
            "a.md:1:1: warning: HTML tag '<script>' is disallowed in GFM [gfm-lint]\n\
             a.md:3:3: warning: HTML tag '<xmp>' is disallowed in GFM [gfm-lint]\n",
            0
        )
    );
}

#[test]
fn ac_9_reports_a_malformed_delimiter_row() {
    assert_eq!(
        lint(
            "gfm_lint_ac_9",
            "| a | b |\n| - - | :-: |\n| 1 | 2 |\n\n| c | d |\n|:--|--:|\n| 1 | 2 |\n"
        ),
        out(
            "a.md:2:1: warning: malformed delimiter row: not a table in GFM [gfm-lint]\n",
            0
        )
    );
}

#[test]
fn ac_10_ignores_a_delimiter_row_in_a_code_block() {
    assert_eq!(
        lint("gfm_lint_ac_10", "```text\n| a | b |\n|---|::|\n```\n"),
        out("", 0)
    );
}

#[test]
fn ac_11_runs_by_default() {
    let run = configured("gfm_lint_ac_11", "").run(&["a.md"]);
    assert!(
        run.stdout.lines().any(|line| line == MALFORMED.trim_end()),
        "{}",
        run.stdout
    );
}

#[test]
fn ac_12_disabled_rule_reports_nothing() {
    let sandbox = configured("gfm_lint_ac_12_lint", "[rules.gfm-lint]\nenabled = false\n");
    let run = sandbox.run(&["a.md"]);
    assert_eq!(run.stderr, "");
    assert!(
        !run.stdout.lines().any(|line| line.ends_with("[gfm-lint]")),
        "{}",
        run.stdout
    );
}

#[test]
fn ac_12_list_rules_marks_the_rule_disabled() {
    let sandbox = configured("gfm_lint_ac_12_list", "[rules.gfm-lint]\nenabled = false\n");
    let run = sandbox.run(&["--list-rules"]);
    assert!(
        run.stdout.lines().any(|line| line == "gfm-lint (disabled)"),
        "{}",
        run.stdout
    );
}

#[test]
fn ac_12_rule_option_runs_the_disabled_rule() {
    let sandbox = configured("gfm_lint_ac_12_rule", "[rules.gfm-lint]\nenabled = false\n");
    assert_eq!(
        sandbox.run(&["--rule", "gfm-lint", "a.md"]),
        out(MALFORMED, 0)
    );
}

#[test]
fn ac_13_configured_severity_error() {
    let sandbox = configured("gfm_lint_ac_13", "[rules.gfm-lint]\nseverity = \"error\"\n");
    assert_eq!(
        sandbox.run(&["--rule", "gfm-lint", "a.md"]),
        out(
            "a.md:1:3: error: malformed task list marker '[]' [gfm-lint]\n",
            1
        )
    );
}

#[test]
fn ac_14_unknown_option_is_a_config_error() {
    let sandbox = configured("gfm_lint_ac_14", "[rules.gfm-lint]\nstrict = true\n");
    assert_eq!(
        sandbox.run(&["a.md"]),
        Run {
            stdout: String::new(),
            stderr: "md-lint: .md-lint.toml: invalid config: unknown key 'rules.gfm-lint.strict'\n"
                .to_string(),
            code: Some(2),
        }
    );
}
