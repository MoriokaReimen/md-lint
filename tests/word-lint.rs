//! Integration tests for spec `word-lint`.

mod common;

use common::{Sandbox, out};

const SERVER_CONFIG: &str = "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n";
const ARGS: [&str; 3] = ["--rule", "word-lint", "a.md"];

/// A sandbox with the given `.md-lint.toml` and `a.md`.
fn sandbox(name: &str, config: &str, markdown: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox
        .write(".md-lint.toml", config)
        .write("a.md", markdown);
    sandbox
}

#[test]
fn ac_1_reports_variant_and_not_preferred_term() {
    let sandbox = sandbox(
        "word_lint_ac_1",
        SERVER_CONFIG,
        "サーバを起動し、サーバーを止める。\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]\n",
            0
        )
    );
}

#[test]
fn ac_2_english_terms_are_case_sensitive_whole_words() {
    let sandbox = sandbox(
        "word_lint_ac_2",
        "[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\", \"github\"]\n",
        "Use Github, github, GITHUB and GitHub. Githubber.\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:5: warning: 'Github' should be 'GitHub' [word-lint]\n\
             a.md:1:13: warning: 'github' should be 'GitHub' [word-lint]\n",
            0
        )
    );
}

#[test]
fn ac_3_code_span_and_code_block_are_not_checked() {
    let sandbox = sandbox(
        "word_lint_ac_3",
        SERVER_CONFIG,
        "`サーバ`\n\n```\nサーバ\n```\n",
    );
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_4_reports_headings_and_several_files() {
    let sandbox = sandbox("word_lint_ac_4", SERVER_CONFIG, "# サーバ\n");
    sandbox.write("b.md", "ok\n\nサーバ管理\n");
    assert_eq!(
        sandbox.run(&["--rule", "word-lint", "a.md", "b.md"]),
        out(
            "a.md:1:3: warning: 'サーバ' should be 'サーバー' [word-lint]\n\
             b.md:3:1: warning: 'サーバ' should be 'サーバー' [word-lint]\n",
            0
        )
    );
}

// Passes against the empty stub too: the expected output is empty.
#[test]
fn ac_5_without_configuration_reports_nothing() {
    let sandbox = Sandbox::new("word_lint_ac_5");
    sandbox.write("a.md", "サーバ\n");
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_6_terms_come_from_the_config_file_named_by_config() {
    let sandbox = Sandbox::new("word_lint_ac_6");
    sandbox
        .write("conf/md-lint.toml", SERVER_CONFIG)
        .write("a.md", "サーバ\n");
    assert_eq!(
        sandbox.run(&[
            "--config",
            "conf/md-lint.toml",
            "--rule",
            "word-lint",
            "a.md"
        ]),
        out(
            "a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]\n",
            0
        )
    );
}

#[test]
fn ac_11_fr_1_acronyms_in_the_config_are_not_reported() {
    let sandbox = sandbox(
        "word_lint_ac_11",
        "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"検索拡張生成\"\n",
        "サーバでRAGを使う。\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]\n",
            0
        )
    );
}
