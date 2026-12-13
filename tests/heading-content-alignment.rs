//! Integration tests for spec `heading-content-alignment`.

mod common;

use common::{Run, Sandbox, out};

const RULE: &[&str] = &["--rule", "heading-content-alignment", "a.md"];

/// Lints `a.md` = `content` with only this rule, in a directory unique to `name`.
fn lint(name: &str, content: &str) -> Run {
    Sandbox::new(name).write("a.md", content).run(RULE)
}

#[test]
fn ac_1_reports_empty_section_before_same_level_heading() {
    assert_eq!(
        lint("hca_ac_1", "# A\n## B\n\n## C\ntext\n"),
        out(
            "a.md:2:1: warning: empty section 'B' [heading-content-alignment]\n",
            0
        )
    );
}

#[test]
fn ac_2_reports_empty_section_at_end_of_file() {
    assert_eq!(
        lint("hca_ac_2", "# A\ntext\n## B\n"),
        out(
            "a.md:3:1: warning: empty section 'B' [heading-content-alignment]\n",
            0
        )
    );
}

#[test]
fn ac_3_reports_six_paragraphs_without_subheadings() {
    assert_eq!(
        lint("hca_ac_3", "# A\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n"),
        out(
            "a.md:1:1: warning: section has 6 paragraphs but no subheadings [heading-content-alignment]\n",
            0
        )
    );
}

#[test]
fn ac_4_section_with_subheading_is_not_reported() {
    assert_eq!(
        lint(
            "hca_ac_4",
            "# A\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n\n## B\nx\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_5_level_3_heading_is_not_checked_for_paragraphs() {
    assert_eq!(
        lint(
            "hca_ac_5",
            "# A\nintro\n### B\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_6_list_item_paragraphs_are_not_counted() {
    assert_eq!(
        lint(
            "hca_ac_6",
            "# A\n\n- a\n\n- b\n\n- c\n\n- d\n\n- e\n\n- f\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_7_max_paragraphs_sets_the_limit() {
    let sandbox = Sandbox::new("hca_ac_7");
    sandbox
        .write(
            ".md-lint.toml",
            "[rules.heading-content-alignment]\nmax_paragraphs = 1\n",
        )
        .write("a.md", "# A\n\np1\n\np2\n");
    assert_eq!(
        sandbox.run(RULE),
        out(
            "a.md:1:1: warning: section has 2 paragraphs but no subheadings [heading-content-alignment]\n",
            0
        )
    );
}
