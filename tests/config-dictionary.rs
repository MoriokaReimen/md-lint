//! Integration tests for spec `config-dictionary`. AC-12 and AC-13 are unit tests in
//! `src/config.rs`.

mod common;

use common::{Run, Sandbox, out};

/// A sandbox with the given `.md-lint.toml` and `a.md`.
fn sandbox(name: &str, config: &str, markdown: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox
        .write(".md-lint.toml", config)
        .write("a.md", markdown);
    sandbox
}

/// A run with empty stdout, `md-lint: .md-lint.toml: invalid config: <detail>` on stderr
/// and exit code 2 (contract C-27).
fn invalid(detail: &str) -> Run {
    Run {
        stdout: String::new(),
        stderr: format!("md-lint: .md-lint.toml: invalid config: {detail}\n"),
        code: Some(2),
    }
}

#[test]
fn ac_1_terms_in_the_config_file_are_used_by_word_lint() {
    let sandbox = sandbox(
        "config_dictionary_ac_1",
        "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n",
        "サーバ\n",
    );
    assert_eq!(
        sandbox.run(&["--rule", "word-lint", "a.md"]),
        out(
            "a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]\n",
            0
        )
    );
}

#[test]
fn ac_2_acronyms_in_the_config_file_are_used_by_acronym_definition() {
    let sandbox = sandbox(
        "config_dictionary_ac_2",
        "[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n",
        "RAGを使う。\n",
    );
    assert_eq!(
        sandbox.run(&["--rule", "acronym-definition", "a.md"]),
        out("", 0)
    );
}

#[test]
fn ac_3_rules_terms_and_acronyms_in_one_config_file() {
    let sandbox = sandbox(
        "config_dictionary_ac_3",
        "[rules.section-size]\nmax_tokens = 2000\n\n[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"x\"\n",
        "RAGとサーバ\n",
    );
    assert_eq!(
        sandbox.run(&[
            "--rule",
            "word-lint",
            "--rule",
            "acronym-definition",
            "a.md"
        ]),
        out(
            "a.md:1:5: warning: 'サーバ' should be 'サーバー' [word-lint]\n",
            0
        )
    );
}

#[test]
fn ac_4_unknown_key_in_a_term() {
    let sandbox = sandbox(
        "config_dictionary_ac_4",
        "[[terms]]\npreferred = \"A\"\nvariant = [\"a\"]\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&["a.md"]),
        invalid("unknown key 'terms.variant'")
    );
}

#[test]
fn ac_5_missing_key_in_an_acronym() {
    let sandbox = sandbox(
        "config_dictionary_ac_5",
        "[[acronyms]]\nname = \"RAG\"\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&["a.md"]),
        invalid("missing key 'acronyms.expansion'")
    );
}

#[test]
fn ac_6_preferred_must_be_a_string() {
    let sandbox = sandbox(
        "config_dictionary_ac_6",
        "[[terms]]\npreferred = 1\nvariants = []\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&["a.md"]),
        invalid("'terms.preferred' must be a string")
    );
}

#[test]
fn ac_7_duplicate_term() {
    let sandbox = sandbox(
        "config_dictionary_ac_7",
        "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[terms]]\npreferred = \"サーバ\"\nvariants = []\n",
        "x\n",
    );
    assert_eq!(sandbox.run(&["a.md"]), invalid("duplicate term 'サーバ'"));
}

#[test]
fn ac_8_invalid_acronym_name() {
    let sandbox = sandbox(
        "config_dictionary_ac_8",
        "[[acronyms]]\nname = \"Rag\"\nexpansion = \"x\"\n",
        "x\n",
    );
    assert_eq!(sandbox.run(&["a.md"]), invalid("invalid acronym 'Rag'"));
}

#[test]
fn ac_9_blank_expansion() {
    let sandbox = sandbox(
        "config_dictionary_ac_9",
        "[[acronyms]]\nname = \"RAG\"\nexpansion = \" \"\n",
        "x\n",
    );
    assert_eq!(sandbox.run(&["a.md"]), invalid("empty expansion for 'RAG'"));
}

#[test]
fn ac_10_duplicate_acronym() {
    let sandbox = sandbox(
        "config_dictionary_ac_10",
        "[[acronyms]]\nname = \"RAG\"\nexpansion = \"a\"\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"b\"\n",
        "x\n",
    );
    assert_eq!(sandbox.run(&["a.md"]), invalid("duplicate acronym 'RAG'"));
}

#[test]
fn ac_11_word_lint_dictionary_option_is_an_unknown_key() {
    let sandbox = sandbox(
        "config_dictionary_ac_11",
        "[rules.word-lint]\ndictionary = \"dict.toml\"\n",
        "x\n",
    );
    assert_eq!(
        sandbox.run(&["a.md"]),
        invalid("unknown key 'rules.word-lint.dictionary'")
    );
}
