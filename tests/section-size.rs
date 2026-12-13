//! Integration tests for spec `section-size` (`specs/section-size/requirement.md`).

mod common;

use common::{Sandbox, out};

const ARGS: [&str; 3] = ["--rule", "section-size", "a.md"];

#[test]
fn ac_1_reports_ascii_body_over_max_tokens() {
    let sandbox = Sandbox::new("section_size_ac_1");
    sandbox.write("a.md", format!("# A\n{}\n", "x".repeat(4004)));
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: section too long (1001 tokens > 1000) [section-size]\n",
            0
        )
    );
}

#[test]
fn ac_2_reports_non_ascii_body_over_max_tokens() {
    let sandbox = Sandbox::new("section_size_ac_2");
    sandbox.write("a.md", format!("# A\n{}\n", "あ".repeat(1001)));
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: section too long (1001 tokens > 1000) [section-size]\n",
            0
        )
    );
}

#[test]
fn ac_3_body_of_exactly_max_tokens_is_not_reported() {
    let sandbox = Sandbox::new("section_size_ac_3");
    sandbox.write("a.md", format!("# A\n{}\nb\nc\n", "x".repeat(3998)));
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_4_max_tokens_option_sets_the_limit() {
    let sandbox = Sandbox::new("section_size_ac_4");
    sandbox.write(".md-lint.toml", "[rules.section-size]\nmax_tokens = 2\n");
    sandbox.write("a.md", "# A\nabcdefghijkl\nb\nc\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: section too long (4 tokens > 2) [section-size]\n",
            0
        )
    );
}

#[test]
fn ac_5_reports_section_with_fewer_lines_than_min_lines() {
    let sandbox = Sandbox::new("section_size_ac_5");
    sandbox.write("a.md", "# A\nline one\n\nline two\n# B\n1\n2\n3\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: section too short (2 lines < 3) [section-size]\n",
            0
        )
    );
}

#[test]
fn ac_6_empty_body_is_not_reported() {
    let sandbox = Sandbox::new("section_size_ac_6");
    sandbox.write("a.md", "# A\n# B\n1\n2\n3\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_7_introduction_before_deeper_heading_is_not_reported() {
    let sandbox = Sandbox::new("section_size_ac_7");
    sandbox.write("a.md", "# A\nintro\n## B\n1\n2\n3\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_8_min_lines_option_sets_the_limit() {
    let sandbox = Sandbox::new("section_size_ac_8");
    sandbox.write(".md-lint.toml", "[rules.section-size]\nmin_lines = 1\n");
    sandbox.write("a.md", "# A\nonly\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_9_text_before_first_heading_is_not_a_section() {
    let sandbox = Sandbox::new("section_size_ac_9");
    sandbox.write("a.md", "preamble\n# A\n1\n2\n3\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}
