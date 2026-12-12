//! Integration tests for spec `heading-hierarchy`.

mod common;

use common::{Run, Sandbox, out};

/// Writes `content` to `a.md` in a sandbox unique to `name` and runs the rule on it.
fn lint(name: &str, content: &str) -> Run {
    let sandbox = Sandbox::new(name);
    sandbox.write("a.md", content);
    sandbox.run(&["--rule", "heading-hierarchy", "a.md"])
}

#[test]
fn ac_1_reports_skipped_heading_level() {
    assert_eq!(
        lint("heading_hierarchy_ac_1", "# A\n### B\n"),
        out(
            "a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n",
            1
        )
    );
}

#[test]
fn ac_2_going_back_up_is_not_a_skip() {
    assert_eq!(
        lint("heading_hierarchy_ac_2", "# A\n## B\n### C\n## D\n"),
        out("", 0)
    );
}

#[test]
fn ac_3_skip_is_measured_from_previous_heading() {
    assert_eq!(
        lint("heading_hierarchy_ac_3", "# A\n## B\n### C\n## D\n#### E\n"),
        out(
            "a.md:5:1: error: heading level skipped (2 -> 4) [heading-hierarchy]\n",
            1
        )
    );
}

#[test]
fn ac_4_first_heading_may_have_any_level() {
    assert_eq!(
        lint("heading_hierarchy_ac_4", "### A\n#### B\n"),
        out("", 0)
    );
}

#[test]
fn ac_5_reports_multiple_level_1_headings() {
    assert_eq!(
        lint("heading_hierarchy_ac_5", "# A\n\nB\n===\n\n# C\n"),
        out(
            "a.md:3:1: warning: multiple level-1 headings (first at line 1) [heading-hierarchy]\n\
             a.md:6:1: warning: multiple level-1 headings (first at line 1) [heading-hierarchy]\n",
            0
        )
    );
}

#[test]
fn ac_6_reports_empty_headings() {
    assert_eq!(
        lint("heading_hierarchy_ac_6", "# A\n##\n## ##\n"),
        out(
            "a.md:2:1: error: empty heading [heading-hierarchy]\n\
             a.md:3:1: error: empty heading [heading-hierarchy]\n",
            1
        )
    );
}

#[test]
fn ac_7_code_block_lines_are_not_headings() {
    assert_eq!(
        lint("heading_hierarchy_ac_7", "# A\n```\n### B\n# C\n```\n"),
        out("", 0)
    );
}
