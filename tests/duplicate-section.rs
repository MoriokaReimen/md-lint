//! Integration tests for spec `duplicate-section`: one test per acceptance criterion.

mod common;

use common::{Sandbox, out};

const ARGS: [&str; 3] = ["--rule", "duplicate-section", "a.md"];
const SMALL: &str = "[rules.duplicate-section]\nmin_chars = 5\n";
const AC_6_FILE: &str = "# A\nabcdef\n# B\nabcdeg\n";

/// `first`, `count` times `fill`, then `last`.
fn filled(first: &str, fill: &str, last: &str) -> String {
    format!("{first}{}{last}", fill.repeat(120))
}

#[test]
fn ac_1_reports_similar_section_in_an_earlier_file() {
    let sandbox = Sandbox::new("duplicate_section_ac_1");
    sandbox.write("a.md", filled("# Setup\n\n", "x", "\n"));
    sandbox.write("b.md", filled("# Install\n\n", "x", "\n"));
    assert_eq!(
        sandbox.run(&["--rule", "duplicate-section", "a.md", "b.md"]),
        out(
            "b.md:1:1: warning: section is 100% similar to a.md:1 [duplicate-section]\n",
            0
        )
    );
}

#[test]
fn ac_2_reports_similar_section_in_the_same_file() {
    let sandbox = Sandbox::new("duplicate_section_ac_2");
    let second = filled("\n\n# B\n\n", "x", "\n");
    sandbox.write("a.md", filled("# A\n\n", "x", &second));
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:5:1: warning: section is 100% similar to a.md:1 [duplicate-section]\n",
            0
        )
    );
}

#[test]
fn ac_3_different_bodies_are_not_reported() {
    let sandbox = Sandbox::new("duplicate_section_ac_3");
    let second = filled("\n\n# B\n\n", "y", "\n");
    sandbox.write("a.md", filled("# A\n\n", "x", &second));
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_4_bodies_below_min_chars_are_not_compared() {
    let sandbox = Sandbox::new("duplicate_section_ac_4");
    sandbox.write("a.md", "# A\n\nshort text\n\n# B\n\nshort text\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_5_min_chars_option_and_normalized_body() {
    let sandbox = Sandbox::new("duplicate_section_ac_5");
    sandbox.write_config(SMALL);
    sandbox.write("a.md", "# A\n\nShort  text\n\n# B\n\nshort text\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:5:1: warning: section is 100% similar to a.md:1 [duplicate-section]\n",
            0
        )
    );
}

#[test]
fn ac_6_similarity_option_lowers_the_limit() {
    let sandbox = Sandbox::new("duplicate_section_ac_6");
    sandbox.write_config(format!("{SMALL}similarity = 0.5\n"));
    sandbox.write("a.md", AC_6_FILE);
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:3:1: warning: section is 60% similar to a.md:1 [duplicate-section]\n",
            0
        )
    );
}

#[test]
fn ac_7_below_default_similarity_is_not_reported() {
    let sandbox = Sandbox::new("duplicate_section_ac_7");
    sandbox.write_config(SMALL);
    sandbox.write("a.md", AC_6_FILE);
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_8_reports_duplicate_sibling_heading() {
    let sandbox = Sandbox::new("duplicate_section_ac_8");
    sandbox.write("a.md", "# Doc\n## Setup\nx\n## setup\ny\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:4:1: warning: duplicate heading 'setup' (first at line 2) [duplicate-section]\n",
            0
        )
    );
}

#[test]
fn ac_9_same_heading_under_different_parents_is_not_reported() {
    let sandbox = Sandbox::new("duplicate_section_ac_9");
    sandbox.write("a.md", "# A\n## Example\nx\n# B\n## Example\ny\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

/// The files of the C-17 order test: FR-3 and FR-7 findings in a directory and in a file.
fn c_17_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox.write_config(format!("{SMALL}similarity = 0.5\n"));
    sandbox.write("a.md", "# S\nabcdef\n# S\nabcdef\n");
    sandbox.write("docs/b.md", "# T\nabcdeg\n## U\nuvwxyz\n## U\nabcdef\n");
    sandbox.write("docs/c.md", "# V\nabcdeg\n");
    sandbox
}

#[test]
fn fr_3_fr_7_c_17_findings_of_several_files_are_ordered() {
    let sandbox = c_17_sandbox("duplicate_section_c_17_rule");
    assert_eq!(
        sandbox.run(&["--rule", "duplicate-section", "docs", "a.md"]),
        out(
            "docs/b.md:5:1: warning: duplicate heading 'U' (first at line 3) [duplicate-section]\n\
             docs/b.md:5:1: warning: section is 60% similar to docs/b.md:1 [duplicate-section]\n\
             docs/c.md:1:1: warning: section is 100% similar to docs/b.md:1 [duplicate-section]\n\
             a.md:1:1: warning: section is 100% similar to docs/b.md:5 [duplicate-section]\n\
             a.md:3:1: warning: duplicate heading 'S' (first at line 1) [duplicate-section]\n\
             a.md:3:1: warning: section is 100% similar to docs/b.md:5 [duplicate-section]\n",
            0
        )
    );
}

#[test]
fn fr_3_fr_7_c_17_findings_are_ordered_among_the_default_rules() {
    let sandbox = c_17_sandbox("duplicate_section_c_17_default");
    assert_eq!(
        sandbox.run(&["docs", "a.md"]),
        out(
            "docs/b.md:3:1: warning: section too short (1 lines < 3) [section-size]\n\
             docs/b.md:5:1: warning: duplicate heading 'U' (first at line 3) [duplicate-section]\n\
             docs/b.md:5:1: warning: section is 60% similar to docs/b.md:1 [duplicate-section]\n\
             docs/b.md:5:1: warning: section too short (1 lines < 3) [section-size]\n\
             docs/c.md:1:1: warning: section is 100% similar to docs/b.md:1 [duplicate-section]\n\
             docs/c.md:1:1: warning: section too short (1 lines < 3) [section-size]\n\
             a.md:1:1: warning: section is 100% similar to docs/b.md:5 [duplicate-section]\n\
             a.md:1:1: warning: section too short (1 lines < 3) [section-size]\n\
             a.md:3:1: warning: duplicate heading 'S' (first at line 1) [duplicate-section]\n\
             a.md:3:1: warning: section is 100% similar to docs/b.md:5 [duplicate-section]\n\
             a.md:3:1: warning: multiple level-1 headings (first at line 1) [heading-hierarchy]\n\
             a.md:3:1: warning: section too short (1 lines < 3) [section-size]\n",
            0
        )
    );
}
