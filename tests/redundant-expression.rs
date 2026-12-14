//! Integration tests for spec `redundant-expression`.

mod common;

use common::{Run, Sandbox, out};

/// Writes `files` into a sandbox named `name` and runs `md-lint --rule redundant-expression a.md`.
fn lint(name: &str, files: &[(&str, &str)]) -> Run {
    let sandbox = Sandbox::new(name);
    for (file, content) in files {
        match *file {
            ".md-lint.toml" => sandbox.write_config(content),
            _ => sandbox.write(file, content),
        };
    }
    sandbox.run(&["--rule", "redundant-expression", "a.md"])
}

const NADO: &str = "りんごなど、みかんなどを買う。\n";

#[test]
fn ac_1_reports_redundant_phrase_with_replacement() {
    assert_eq!(
        lint(
            "redundant_expression_ac_1",
            &[("a.md", "設定を変更することができる。\n")]
        ),
        out(
            "a.md:1:6: warning: redundant expression 'することができる' (use 'できる') [redundant-expression]\n",
            0
        )
    );
}

#[test]
fn ac_2_longest_match_wins_at_same_start() {
    assert_eq!(
        lint(
            "redundant_expression_ac_2",
            &[("a.md", "変更することが可能です。\n")]
        ),
        out(
            "a.md:1:3: warning: redundant expression 'することが可能です' (use 'できます') [redundant-expression]\n",
            0
        )
    );
}

#[test]
fn ac_3_english_phrases_as_written_and_remove_it() {
    assert_eq!(
        lint(
            "redundant_expression_ac_3",
            &[(
                "a.md",
                "Run it in order to test. It should be noted that X.\n"
            )]
        ),
        out(
            "a.md:1:8: warning: redundant expression 'in order to' (use 'to') [redundant-expression]\n\
             a.md:1:26: warning: redundant expression 'It should be noted that' (remove it) [redundant-expression]\n",
            0
        )
    );
}

#[test]
fn ac_4_code_span_is_not_checked() {
    assert_eq!(
        lint("redundant_expression_ac_4", &[("a.md", "`in order to`\n")]),
        out("", 0)
    );
}

#[test]
fn ac_5_phrases_option_adds_entry() {
    assert_eq!(
        lint(
            "redundant_expression_ac_5",
            &[
                (
                    ".md-lint.toml",
                    "[rules.redundant-expression.phrases]\n\"利用する\" = \"使う\"\n"
                ),
                ("a.md", "ツールを利用する。\n")
            ]
        ),
        out(
            "a.md:1:5: warning: redundant expression '利用する' (use '使う') [redundant-expression]\n",
            0
        )
    );
}

#[test]
fn ac_6_too_many_nado_in_sentence() {
    assert_eq!(
        lint("redundant_expression_ac_6", &[("a.md", NADO)]),
        out(
            "a.md:1:1: warning: too many 'など' in sentence (2 > 1) [redundant-expression]\n",
            0
        )
    );
}

// AC-7 and AC-4 expect empty output, which the unimplemented rule also gives; the unit tests
// `fr_5_*` and `c_30_*` pair them with positive cases.
#[test]
fn ac_7_nado_is_counted_per_sentence() {
    assert_eq!(
        lint(
            "redundant_expression_ac_7",
            &[("a.md", "りんごなどを買う。みかんなどもある。\n")]
        ),
        out("", 0)
    );
}

#[test]
fn ac_8_max_nado_option_raises_limit() {
    assert_eq!(
        lint(
            "redundant_expression_ac_8",
            &[
                (
                    ".md-lint.toml",
                    "[rules.redundant-expression]\nmax_nado = 2\n"
                ),
                ("a.md", NADO)
            ]
        ),
        out("", 0)
    );
}

#[test]
fn ac_9_vague_words_japanese_and_english() {
    assert_eq!(
        lint(
            "redundant_expression_ac_9",
            &[("a.md", "なるべく早く、Probably today.\n")]
        ),
        out(
            "a.md:1:1: warning: vague expression 'なるべく' [redundant-expression]\n\
             a.md:1:8: warning: vague expression 'Probably' [redundant-expression]\n",
            0
        )
    );
}

#[test]
fn ac_10_vague_words_option_adds_word() {
    assert_eq!(
        lint(
            "redundant_expression_ac_10",
            &[
                (
                    ".md-lint.toml",
                    "[rules.redundant-expression]\nvague_words = [\"適度\"]\n"
                ),
                ("a.md", "適度に休む。\n")
            ]
        ),
        out(
            "a.md:1:1: warning: vague expression '適度' [redundant-expression]\n",
            0
        )
    );
}
