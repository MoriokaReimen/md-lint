//! Integration tests for spec `acronym-definition`.

mod common;

use common::{Run, Sandbox, out};

const AC_1_FILE: &str = "RAGを使う。RAGは便利。\n";

/// A run with empty stdout, the given stderr line and exit code 2.
fn err(stderr: &str) -> Run {
    Run {
        stdout: String::new(),
        stderr: format!("{stderr}\n"),
        code: Some(2),
    }
}

/// Runs `md-lint --rule acronym-definition a.md` on `content` in a sandbox of its own.
fn lint(name: &str, content: &str) -> Run {
    let sandbox = Sandbox::new(name);
    sandbox.write("a.md", content);
    sandbox.run(&["--rule", "acronym-definition", "a.md"])
}

#[test]
fn ac_1_reports_acronym_not_defined_at_first_use() {
    assert_eq!(
        lint("acronym_ac_1", AC_1_FILE),
        out(
            "a.md:1:1: warning: acronym 'RAG' is not defined at first use [acronym-definition]\n",
            0
        )
    );
}

#[test]
fn ac_2_accepts_full_width_parenthesis_after_acronym() {
    assert_eq!(
        lint("acronym_ac_2", "RAG（検索拡張生成）を使う。RAGは便利。\n"),
        out("", 0)
    );
}

#[test]
fn ac_3_accepts_acronym_enclosed_in_parentheses() {
    assert_eq!(
        lint(
            "acronym_ac_3",
            "Retrieval-Augmented Generation (RAG) is used. RAG helps.\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_4_skips_built_in_acronyms() {
    assert_eq!(lint("acronym_ac_4", "Use the API and JSON.\n"), out("", 0));
}

#[test]
fn ac_5_skips_acronyms_of_the_config_file() {
    let sandbox = Sandbox::new("acronym_ac_5");
    sandbox
        .write(
            ".md-lint.toml",
            "[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n",
        )
        .write("a.md", AC_1_FILE);
    assert_eq!(
        sandbox.run(&["--rule", "acronym-definition", "a.md"]),
        out("", 0)
    );
}

#[test]
fn ac_6_does_not_inspect_headings() {
    assert_eq!(
        lint(
            "acronym_ac_6",
            "# RAG\n\nRAG (Retrieval-Augmented Generation) is used.\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_7_ignores_code_spans_and_words_that_are_not_acronyms() {
    assert_eq!(
        lint("acronym_ac_7", "`AST` and I use Go and X11.\n"),
        out("", 0)
    );
}

#[test]
fn ac_8_reports_inconsistent_forms() {
    assert_eq!(
        lint(
            "acronym_ac_8",
            "RAG (retrieval) is used. Rag and ＲＡＧ differ. rag is cloth.\n"
        ),
        out(
            "a.md:1:26: warning: inconsistent acronym 'Rag' (first written 'RAG' at line 1) [acronym-definition]\n\
             a.md:1:34: warning: inconsistent acronym 'ＲＡＧ' (first written 'RAG' at line 1) [acronym-definition]\n",
            0
        )
    );
}

#[test]
fn ac_9_option_known_is_an_unknown_key() {
    let sandbox = Sandbox::new("acronym_ac_9");
    sandbox
        .write(
            ".md-lint.toml",
            "[rules.acronym-definition]\nknown = [\"RAG\"]\n",
        )
        .write("a.md", AC_1_FILE);
    assert_eq!(
        sandbox.run(&["--rule", "acronym-definition", "a.md"]),
        err("md-lint: .md-lint.toml: invalid config: unknown key 'rules.acronym-definition.known'")
    );
}
