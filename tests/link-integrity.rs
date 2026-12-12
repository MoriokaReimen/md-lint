//! Integration tests for spec `link-integrity`.

mod common;

use common::{Sandbox, out};

const ARGS: [&str; 3] = ["--rule", "link-integrity", "a.md"];

#[test]
fn ac_1_reports_missing_link_target() {
    let sandbox = Sandbox::new("link_integrity_ac_1");
    sandbox.write("a.md", "[x](b.md)\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: link target not found: b.md [link-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_2_existing_target_is_not_reported() {
    let sandbox = Sandbox::new("link_integrity_ac_2");
    sandbox.write("a.md", "[x](b.md)\n").write("b.md", "b\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_3_resolves_against_the_directory_of_the_file() {
    let sandbox = Sandbox::new("link_integrity_ac_3");
    sandbox
        .write("docs/a.md", "[x](../b.md) ![i](img/p.png)\n")
        .write("b.md", "b\n");
    assert_eq!(
        sandbox.run(&["--rule", "link-integrity", "docs/a.md"]),
        out(
            "docs/a.md:1:14: error: link target not found: img/p.png [link-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_4_percent_decodes_the_path() {
    let sandbox = Sandbox::new("link_integrity_ac_4");
    sandbox
        .write("a.md", "[x](my%20file.md)\n")
        .write("my file.md", "m\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_5_scheme_and_rooted_destinations_are_not_checked() {
    let sandbox = Sandbox::new("link_integrity_ac_5");
    sandbox.write(
        "a.md",
        "[x](https://example.com/none) [y](/abs.md) [z](mailto:a@example.com)\n",
    );
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_6_reports_missing_anchor_in_the_same_file() {
    let sandbox = Sandbox::new("link_integrity_ac_6");
    sandbox.write(
        "a.md",
        "# Getting Started\n[x](#getting-started) [y](#missing)\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:2:23: error: anchor not found: #missing [link-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_7_reports_missing_anchor_in_another_markdown_file() {
    let sandbox = Sandbox::new("link_integrity_ac_7");
    sandbox
        .write("a.md", "[x](b.md#setup) [y](b.md#nope)\n")
        .write("b.md", "## Setup\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:17: error: anchor not found: b.md#nope [link-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_8_slug_keeps_japanese_and_drops_punctuation() {
    let sandbox = Sandbox::new("link_integrity_ac_8");
    sandbox.write("a.md", "# はじめに: 概要 (v2)\n[x](#はじめに-概要-v2)\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_9_repeated_slugs_get_numeric_suffixes() {
    let sandbox = Sandbox::new("link_integrity_ac_9");
    sandbox.write("a.md", "# A\n## A\n[x](#a-1) [y](#a-2)\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:3:11: error: anchor not found: #a-2 [link-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_10_percent_decodes_the_fragment() {
    let sandbox = Sandbox::new("link_integrity_ac_10");
    sandbox.write("a.md", "# Café\n[x](#caf%C3%A9)\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_11_checks_used_reference_definitions_only() {
    let sandbox = Sandbox::new("link_integrity_ac_11");
    sandbox.write("a.md", "[x][r]\n\n[r]: missing.md\n[u]: unused.md\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: error: link target not found: missing.md [link-integrity]\n",
            1
        )
    );
}

#[test]
fn fr_2_existing_directory_and_query_string_are_accepted() {
    let sandbox = Sandbox::new("link_integrity_fr_2_dir");
    sandbox
        .write("a.md", "[d](sub) [q](b.md?x=1) [e](sub/)\n")
        .write("sub/c.txt", "c\n")
        .write("b.md", "b\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn fr_2_missing_target_with_fragment_reports_destination_as_written() {
    let sandbox = Sandbox::new("link_integrity_fr_2_frag");
    sandbox.write("a.md", "# S\n\ntext [x](no%20file.md#s)\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:3:6: error: link target not found: no%20file.md#s [link-integrity]\n",
            1
        )
    );
}

#[test]
fn fr_5_fragment_of_a_non_markdown_target_is_not_checked() {
    let sandbox = Sandbox::new("link_integrity_fr_5_txt");
    sandbox
        .write("a.md", "[x](p.txt#nope)\n")
        .write("p.txt", "p\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn fr_5_linked_file_that_is_also_an_input() {
    let sandbox = Sandbox::new("link_integrity_fr_5_input");
    sandbox
        .write("a.md", "[x](b.md#setup) [y](b.md#nope)\n")
        .write("b.md", "## Setup\n[z](a.md#gone)\n");
    assert_eq!(
        sandbox.run(&["--rule", "link-integrity", "a.md", "b.md"]),
        out(
            "a.md:1:17: error: anchor not found: b.md#nope [link-integrity]\n\
             b.md:2:1: error: anchor not found: a.md#gone [link-integrity]\n",
            1
        )
    );
}

#[test]
fn fr_9_reference_definition_with_a_missing_anchor() {
    let sandbox = Sandbox::new("link_integrity_fr_9_anchor");
    sandbox.write("a.md", "# A\n\n![i][r] [ok][s]\n\n[r]: #nope\n[s]: #a\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:3:1: error: anchor not found: #nope [link-integrity]\n",
            1
        )
    );
}
