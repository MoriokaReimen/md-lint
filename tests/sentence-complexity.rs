//! Integration tests for spec `sentence-complexity` (`specs/sentence-complexity/requirement.md`).

mod common;

use common::{Sandbox, out};

/// Runs `md-lint --rule sentence-complexity a.md` on `content`, with an optional
/// `.md-lint.toml`, and asserts the whole stdout, an empty stderr and exit code 0.
fn assert_lint(name: &str, config: Option<&str>, content: &str, stdout: &str) {
    let sandbox = Sandbox::new(name);
    sandbox.write("a.md", content);
    if let Some(config) = config {
        sandbox.write(".md-lint.toml", config);
    }
    assert_eq!(
        sandbox.run(&["--rule", "sentence-complexity", "a.md"]),
        out(stdout, 0)
    );
}

#[test]
fn ac_1_reports_too_many_japanese_commas() {
    assert_lint(
        "sentence_complexity_ac_1",
        None,
        "A、B、C、D、Eです。\n",
        "a.md:1:1: warning: too many commas in sentence (4 > 3) [sentence-complexity]\n",
    );
}

#[test]
fn ac_2_commas_are_counted_per_sentence() {
    assert_lint(
        "sentence_complexity_ac_2",
        None,
        "A、B、C、Dです。E、F。\n",
        "",
    );
}

#[test]
fn ac_3_reports_too_many_ascii_commas_at_sentence_position() {
    assert_lint(
        "sentence_complexity_ac_3",
        None,
        "x\n\nWe need a, b, c, d, and e.\n",
        "a.md:3:1: warning: too many commas in sentence (4 > 3) [sentence-complexity]\n",
    );
}

#[test]
fn ac_4_max_commas_option_sets_the_limit() {
    assert_lint(
        "sentence_complexity_ac_4",
        Some("[rules.sentence-complexity]\nmax_commas = 1\n"),
        "A、B、Cです。\n",
        "a.md:1:1: warning: too many commas in sentence (2 > 1) [sentence-complexity]\n",
    );
}

#[test]
fn ac_5_commas_in_a_code_span_are_ignored() {
    assert_lint("sentence_complexity_ac_5", None, "`A、B、C、D、E`\n", "");
}

#[test]
fn ac_6_reports_japanese_double_negation() {
    assert_lint(
        "sentence_complexity_ac_6",
        None,
        "それは正しくないわけではない。\n",
        "a.md:1:7: warning: double negation 'ないわけではない' [sentence-complexity]\n",
    );
}

#[test]
fn ac_7_reports_english_double_negation_as_written() {
    assert_lint(
        "sentence_complexity_ac_7",
        None,
        "This is Not Uncommon.\n",
        "a.md:1:9: warning: double negation 'Not Uncommon' [sentence-complexity]\n",
    );
}

#[test]
fn ac_8_reports_distant_subject_and_predicate() {
    assert_lint(
        "sentence_complexity_ac_8",
        None,
        &format!("私は{}。\n", "あ".repeat(51)),
        "a.md:1:2: warning: subject and predicate are far apart (51 chars) [sentence-complexity]\n",
    );
}

#[test]
fn ac_9_marker_after_hiragana_is_not_a_subject_marker() {
    assert_lint(
        "sentence_complexity_ac_9",
        None,
        &format!("あが{}。\n", "い".repeat(60)),
        "",
    );
}

#[test]
fn ac_10_max_subject_distance_option_sets_the_limit() {
    assert_lint(
        "sentence_complexity_ac_10",
        Some("[rules.sentence-complexity]\nmax_subject_distance = 5\n"),
        "私は東京に行きました。\n",
        "a.md:1:2: warning: subject and predicate are far apart (8 chars) [sentence-complexity]\n",
    );
}

#[test]
fn ac_11_reports_too_many_japanese_passives() {
    assert_lint(
        "sentence_complexity_ac_11",
        None,
        "データは送信され、保存され、削除された。\n",
        "a.md:1:1: warning: too many passive forms in sentence (3 > 2) [sentence-complexity]\n",
    );
}

#[test]
fn ac_12_reports_too_many_english_passives() {
    assert_lint(
        "sentence_complexity_ac_12",
        None,
        "It was created, was tested and was deployed.\n",
        "a.md:1:1: warning: too many passive forms in sentence (3 > 2) [sentence-complexity]\n",
    );
}

#[test]
fn ac_13_max_passives_option_sets_the_limit() {
    assert_lint(
        "sentence_complexity_ac_13",
        Some("[rules.sentence-complexity]\nmax_passives = 3\n"),
        "データは送信され、保存され、削除された。\n",
        "",
    );
}

#[test]
fn ac_14_reports_long_no_chain() {
    assert_lint(
        "sentence_complexity_ac_14",
        None,
        "東京の会社の部署の課長の机。\n",
        "a.md:1:3: warning: long chain of 'の' (4) [sentence-complexity]\n",
    );
}

#[test]
fn ac_15_comma_breaks_a_no_chain() {
    assert_lint(
        "sentence_complexity_ac_15",
        None,
        "東京の会社の部署の、課長の机。\n",
        "",
    );
}

#[test]
fn ac_16_min_no_chain_option_sets_the_limit() {
    assert_lint(
        "sentence_complexity_ac_16",
        Some("[rules.sentence-complexity]\nmin_no_chain = 3\n"),
        "東京の会社の部署の、課長の机。\n",
        "a.md:1:3: warning: long chain of 'の' (3) [sentence-complexity]\n",
    );
}
