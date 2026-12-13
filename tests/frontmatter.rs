//! Integration tests for spec `frontmatter` (`specs/frontmatter/requirement.md`).

mod common;

use common::{Sandbox, out};

const ARGS: [&str; 3] = ["--rule", "frontmatter", "a.md"];
const KEYS_3: &str = "[rules.frontmatter]\nrequired_keys = [\"title\", \"tags\", \"updated\"]\n";
const KEYS_1: &str = "[rules.frontmatter]\nrequired_keys = [\"title\"]\n";

#[test]
fn ac_1_reports_yaml_syntax_error() {
    let sandbox = Sandbox::new("frontmatter_ac_1");
    sandbox.write("a.md", "---\ntitle: [a\n---\n# A\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: invalid YAML frontmatter [frontmatter]\n",
            1
        )
    );
}

#[test]
fn ac_2_reports_duplicate_yaml_key() {
    let sandbox = Sandbox::new("frontmatter_ac_2");
    sandbox.write("a.md", "---\ntitle: a\ntitle: b\n---\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: invalid YAML frontmatter [frontmatter]\n",
            1
        )
    );
}

#[test]
fn ac_3_reports_toml_syntax_error() {
    let sandbox = Sandbox::new("frontmatter_ac_3");
    sandbox.write("a.md", "+++\ntitle = \n+++\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: invalid TOML frontmatter [frontmatter]\n",
            1
        )
    );
}

#[test]
fn ac_4_reports_unclosed_frontmatter() {
    let sandbox = Sandbox::new("frontmatter_ac_4");
    sandbox.write("a.md", "---\ntitle: a\n# A\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out("a.md:1:1: error: unclosed frontmatter [frontmatter]\n", 1)
    );
}

#[test]
fn ac_5_reports_yaml_that_is_not_a_mapping() {
    let sandbox = Sandbox::new("frontmatter_ac_5");
    sandbox.write("a.md", "---\n- a\n- b\n---\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: frontmatter is not a mapping [frontmatter]\n",
            1
        )
    );
}

#[test]
fn ac_6_valid_or_absent_frontmatter_is_not_reported() {
    let sandbox = Sandbox::new("frontmatter_ac_6");
    sandbox.write("a.md", "---\ntitle: a\n---\n# A\n");
    sandbox.write("b.md", "# B\n");
    assert_eq!(
        sandbox.run(&["--rule", "frontmatter", "a.md", "b.md"]),
        out("", 0)
    );
}

#[test]
fn ac_7_reports_each_missing_required_key() {
    let sandbox = Sandbox::new("frontmatter_ac_7");
    sandbox.write(".md-lint.toml", KEYS_3);
    sandbox.write("a.md", "---\ntitle: a\n---\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: missing frontmatter key 'tags' [frontmatter]\n\
             a.md:1:1: error: missing frontmatter key 'updated' [frontmatter]\n",
            1
        )
    );
}

#[test]
fn ac_8_toml_frontmatter_with_every_required_key_passes() {
    let sandbox = Sandbox::new("frontmatter_ac_8");
    sandbox.write(".md-lint.toml", KEYS_3);
    sandbox.write(
        "a.md",
        "+++\ntitle = \"a\"\ntags = []\nupdated = 2026-01-01\n+++\n",
    );
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_9_empty_frontmatter_is_an_empty_mapping() {
    let sandbox = Sandbox::new("frontmatter_ac_9");
    sandbox.write(".md-lint.toml", KEYS_1);
    sandbox.write("a.md", "---\n---\n# A\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: missing frontmatter key 'title' [frontmatter]\n",
            1
        )
    );
}

#[test]
fn ac_10_reports_missing_frontmatter_when_keys_are_required() {
    let sandbox = Sandbox::new("frontmatter_ac_10");
    sandbox.write(".md-lint.toml", KEYS_1);
    sandbox.write("a.md", "# A\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out("a.md:1:1: error: missing frontmatter [frontmatter]\n", 1)
    );
}

#[test]
fn ac_11_syntax_error_suppresses_missing_key_findings() {
    let sandbox = Sandbox::new("frontmatter_ac_11");
    sandbox.write(".md-lint.toml", KEYS_1);
    sandbox.write("a.md", "---\ntitle: [a\n---\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: invalid YAML frontmatter [frontmatter]\n",
            1
        )
    );
}
