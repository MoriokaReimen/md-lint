//! Integration tests for spec `word-lint`.

mod common;

use common::{Run, Sandbox, out};

const CONFIG: &str = "[rules.word-lint]\ndictionary = \"dict.toml\"\n";
const SERVER_DICT: &str = "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n";
const ARGS: [&str; 3] = ["--rule", "word-lint", "a.md"];

fn err(stderr: &str) -> Run {
    Run {
        stdout: String::new(),
        stderr: stderr.to_string(),
        code: Some(2),
    }
}

/// A sandbox with the default `md-lint.toml`, the given `dict.toml` and `a.md`.
fn sandbox(name: &str, dict: &str, markdown: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox
        .write("md-lint.toml", CONFIG)
        .write("dict.toml", dict)
        .write("a.md", markdown);
    sandbox
}

#[test]
fn ac_1_reports_variant_and_not_preferred_term() {
    let sandbox = sandbox(
        "word_lint_ac_1",
        SERVER_DICT,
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
        SERVER_DICT,
        "`サーバ`\n\n```\nサーバ\n```\n",
    );
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}

#[test]
fn ac_4_reports_headings_and_several_files() {
    let sandbox = sandbox("word_lint_ac_4", SERVER_DICT, "# サーバ\n");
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
fn ac_6_dictionary_path_is_relative_to_the_config_file() {
    let sandbox = Sandbox::new("word_lint_ac_6");
    sandbox
        .write("conf/md-lint.toml", CONFIG)
        .write("conf/dict.toml", SERVER_DICT)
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
fn ac_7_missing_dictionary_is_a_runtime_error() {
    let sandbox = Sandbox::new("word_lint_ac_7");
    sandbox
        .write("md-lint.toml", CONFIG)
        .write("a.md", "サーバ\n");
    assert_eq!(
        sandbox.run(&ARGS),
        err("md-lint: dict.toml: No such file or directory\n")
    );
}

/// Asserts empty stdout, exit code 2 and one stderr line `<PREFIX><non-empty detail>`.
fn assert_invalid_dictionary(run: &Run) {
    const PREFIX: &str = "md-lint: dict.toml: invalid dictionary: ";
    assert!(run.stderr.starts_with(PREFIX), "stderr: {}", run.stderr);
    assert!(
        !run.stderr[PREFIX.len()..].trim().is_empty(),
        "stderr: {}",
        run.stderr
    );
    assert!(run.stderr.ends_with('\n'), "stderr: {}", run.stderr);
    assert_eq!((run.stdout.as_str(), run.code), ("", Some(2)));
}

#[test]
fn ac_8_invalid_toml_dictionary_is_a_runtime_error() {
    let sandbox = sandbox("word_lint_ac_8", "[[terms]\n", "サーバ\n");
    assert_invalid_dictionary(&sandbox.run(&ARGS));
}

#[test]
fn ac_9_unknown_dictionary_key_is_a_runtime_error() {
    let sandbox = sandbox(
        "word_lint_ac_9",
        "[[terms]]\npreferred = \"A\"\nvariant = [\"a\"]\n",
        "x\n",
    );
    assert_invalid_dictionary(&sandbox.run(&ARGS));
}

#[test]
fn ac_10_duplicate_term_is_a_runtime_error() {
    let sandbox = sandbox(
        "word_lint_ac_10",
        "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[terms]]\npreferred = \"サーバ\"\nvariants = []\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        err("md-lint: dict.toml: invalid dictionary: duplicate term 'サーバ'\n")
    );
}

#[test]
fn ac_11_acronyms_are_allowed_and_not_reported() {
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

#[test]
fn ac_12_acronym_without_expansion_is_invalid() {
    let sandbox = sandbox("word_lint_ac_12", "[[acronyms]]\nname = \"RAG\"\n", "x\n");
    assert_invalid_dictionary(&sandbox.run(&ARGS));
}

#[test]
fn ac_13_name_that_is_not_an_acronym_is_invalid() {
    let sandbox = sandbox(
        "word_lint_ac_13",
        "[[acronyms]]\nname = \"R\"\nexpansion = \"x\"\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        err("md-lint: dict.toml: invalid dictionary: invalid acronym 'R'\n")
    );
}

#[test]
fn ac_14_blank_expansion_is_invalid() {
    let sandbox = sandbox(
        "word_lint_ac_14",
        "[[acronyms]]\nname = \"RAG\"\nexpansion = \" \"\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        err("md-lint: dict.toml: invalid dictionary: empty expansion for 'RAG'\n")
    );
}

#[test]
fn ac_15_duplicate_acronym_is_invalid() {
    let sandbox = sandbox(
        "word_lint_ac_15",
        "[[acronyms]]\nname = \"RAG\"\nexpansion = \"a\"\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"b\"\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        err("md-lint: dict.toml: invalid dictionary: duplicate acronym 'RAG'\n")
    );
}
