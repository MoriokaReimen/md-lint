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
    sandbox.write(".md-lint.toml", SMALL);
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
    sandbox.write(".md-lint.toml", format!("{SMALL}similarity = 0.5\n"));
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
    sandbox.write(".md-lint.toml", SMALL);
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
