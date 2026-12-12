//! Rule `sentence-complexity` (spec: `specs/sentence-complexity/requirement.md`).
//!
//! Heuristics on prose (contract C-30): too many commas, a distant subject marker and
//! chained passives per sentence (contract C-31); double negation and chained `の` per
//! prose block.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::{Document, ProseBlock};
use crate::finding::{Finding, Severity};

/// The `sentence-complexity` rule: reports sentences that are hard to read (FR-1 to FR-9).
/// Every finding has severity `warning`.
pub struct SentenceComplexity;

/// Builds one integer option of the rule.
const fn option(name: &'static str, default: &'static str) -> OptionSpec {
    OptionSpec {
        name,
        kind: OptionKind::Integer,
        default,
    }
}

/// The options of the rule (FR-2, FR-5, FR-7, FR-9), in spec order.
const OPTIONS: [OptionSpec; 4] = [
    option("max_commas", "3"),
    option("max_subject_distance", "50"),
    option("max_passives", "2"),
    option("min_no_chain", "4"),
];

impl Rule for SentenceComplexity {
    fn id(&self) -> &'static str {
        "sentence-complexity"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &OPTIONS
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let mut findings = Vec::new();
        for block in &doc.prose {
            for sentence in block.sentences() {
                check_sentence(doc, block, sentence, config, &mut findings);
            }
            check_block(doc, block, config, &mut findings);
        }
        findings
    }
}

/// Pushes a warning at byte `index` of the text of `block`.
fn warn(doc: &Document, block: &ProseBlock, index: usize, message: String, out: &mut Vec<Finding>) {
    out.push(doc.finding_at(block.offset(index), Severity::Warning, message));
}

/// Reports the per-sentence findings (FR-1, FR-4, FR-6) of the sentence at `range` of `block`.
fn check_sentence(
    doc: &Document,
    block: &ProseBlock,
    range: Range<usize>,
    config: &RuleConfig,
    out: &mut Vec<Finding>,
) {
    let start = range.start;
    let sentence = &block.text[range];
    let commas = sentence.matches(['、', '，', ',']).count();
    let max = config.limit("max_commas");
    if commas > max {
        let message = format!("too many commas in sentence ({commas} > {max})");
        warn(doc, block, start, message, out);
    }
    if let Some((index, distance)) = subject_marker(sentence)
        && distance > config.limit("max_subject_distance")
    {
        let message = format!("subject and predicate are far apart ({distance} chars)");
        warn(doc, block, start + index, message, out);
    }
    let passives = passive_count(sentence);
    let max = config.limit("max_passives");
    if passives > max {
        let message = format!("too many passive forms in sentence ({passives} > {max})");
        warn(doc, block, start, message, out);
    }
}

/// Reports the findings that do not depend on sentence boundaries (FR-3, FR-8).
// Literal reading of FR-3 and FR-8: neither names a sentence, so both scan the whole prose block.
fn check_block(doc: &Document, block: &ProseBlock, config: &RuleConfig, out: &mut Vec<Finding>) {
    for range in double_negations(&block.text) {
        let message = format!("double negation '{}'", &block.text[range.clone()]);
        warn(doc, block, range.start, message, out);
    }
    for (index, count) in no_chains(&block.text, config.limit("min_no_chain")) {
        warn(
            doc,
            block,
            index,
            format!("long chain of 'の' ({count})"),
            out,
        );
    }
}

/// FR-3 phrases. `(?-u:\b)` is the ASCII word boundary, so an English phrase next to
/// Japanese text still matches. Literal reading: the two English words are joined by one space.
static DOUBLE_NEGATION: LazyLock<Regex> = LazyLock::new(|| {
    // Invariant: the pattern is a literal that is valid regex syntax (covered by unit tests).
    Regex::new(concat!(
        "ないわけではない|ないわけではありません|ないことはない|ないこともない|なくはない|なくもない",
        "|ないとは言えない|ないとはいえない|ないでもない",
        r"|(?i:(?-u:\b)not (?:uncommon|unlike|unusual|unimportant|impossible|infrequent|without)(?-u:\b))",
    ))
    .expect("literal pattern is valid")
});

/// FR-4 subject marker and the character before it. `ー` is listed because Unicode gives
/// the long-vowel mark of katakana words (`サーバーが`) the script Common, not Katakana.
static SUBJECT_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    // Invariant: the pattern is a literal that is valid regex syntax (covered by unit tests).
    Regex::new(r"[\p{Han}\p{Katakana}ーA-Za-z0-9][はが]").expect("literal pattern is valid")
});

/// FR-6 passive forms. English is case-insensitive (contract C-33); literal reading: one
/// space separates the verb from the word ending in "ed".
static PASSIVE: LazyLock<Regex> = LazyLock::new(|| {
    // Invariant: the pattern is a literal that is valid regex syntax (covered by unit tests).
    Regex::new(r"され|られ|(?i:(?-u:\b)(?:am|is|are|was|were|be|been|being) [a-z]*ed(?-u:\b))")
        .expect("literal pattern is valid")
});

/// The double-negation phrases of FR-3 found in `text`, as byte ranges in text order.
///
/// Matching follows contract C-33: ASCII letters match case-insensitively, an English
/// phrase matches only at word boundaries and a Japanese phrase matches anywhere.
fn double_negations(text: &str) -> Vec<Range<usize>> {
    DOUBLE_NEGATION
        .find_iter(text)
        .map(|found| found.range())
        .collect()
}

/// The subject marker of `sentence` (FR-4): the byte index of the first `は` or `が` whose
/// preceding character is a kanji, a katakana or an ASCII letter or digit, and the number
/// of characters after it up to the end of the sentence, terminal punctuation excluded.
/// `None` when the sentence has no such marker.
fn subject_marker(sentence: &str) -> Option<(usize, usize)> {
    let found = SUBJECT_MARKER.find(sentence)?;
    let rest = sentence[found.end()..].trim_end_matches(['。', '！', '？', '!', '?', '.']);
    // `は` and `が` are 3 bytes each in UTF-8.
    Some((found.end() - 3, rest.chars().count()))
}

/// The passive count of `sentence` (FR-6): occurrences of `され` and `られ` plus matches of
/// `(am|is|are|was|were|be|been|being) <word ending in "ed">`.
fn passive_count(sentence: &str) -> usize {
    PASSIVE.find_iter(sentence).count()
}

/// The `の` chains of `text` (FR-8) that have at least `min` `の`, in text order, each as
/// the byte index of its first `の` and its number of `の`.
///
/// A chain continues while 1 to 10 characters, none of them `、`, `，`, `,` or `・`, lie
/// between one `の` and the next.
fn no_chains(text: &str, min: usize) -> Vec<(usize, usize)> {
    const BROKEN: usize = 11; // a gap no chain can continue over
    let mut chains = vec![(0, 0)];
    let mut gap = BROKEN;
    for (index, ch) in text.char_indices() {
        match ch {
            'の' if (1..BROKEN).contains(&gap) => chains.last_mut().map_or((), |c| c.1 += 1),
            'の' => chains.push((index, 1)),
            '、' | '，' | ',' | '・' => gap = BROKEN,
            _ => gap = gap.saturating_add(1),
        }
        if ch == 'の' {
            gap = 0;
        }
    }
    chains.retain(|chain| chain.1 >= min.max(1));
    chains
}

#[cfg(test)]
#[expect(clippy::single_range_in_vec_init)] // a list of one byte range is what the tests mean
mod tests {
    use super::*;
    use crate::config::{Config, OptionKind, OptionSpec};
    use crate::document::Document;
    use crate::finding::Severity;

    /// Lints `text` with the rule configured by `options` (the body of
    /// `[rules.sentence-complexity]`), and returns `(line, column, message)` in position order.
    fn lint(text: &str, options: &str) -> Vec<(usize, usize, String)> {
        let toml = format!("[rules.sentence-complexity]\n{options}");
        let config = Config::parse(&toml).unwrap().rules["sentence-complexity"].clone();
        let findings = SentenceComplexity.check(&Document::new(0, "a.md", text), &config);
        assert!(findings.iter().all(|f| f.severity == Severity::Warning));
        assert!(findings.iter().all(|f| f.rule.is_empty()));
        let mut found: Vec<_> = findings
            .into_iter()
            .map(|f| (f.line, f.column, f.message))
            .collect();
        found.sort();
        found
    }

    fn one(line: usize, column: usize, message: &str) -> Vec<(usize, usize, String)> {
        vec![(line, column, message.to_string())]
    }

    /// No match. Typed, because `regex` adds `PartialEq` impls for `Range<usize>` that
    /// make a bare `[]` ambiguous.
    const NONE: [Range<usize>; 0] = [];

    const COMMAS: &str = "too many commas in sentence (4 > 3)";

    #[test]
    fn fr_2_5_7_9_options_and_defaults() {
        let option = |name, default| OptionSpec {
            name,
            kind: OptionKind::Integer,
            default,
        };
        assert_eq!(
            SentenceComplexity.options(),
            [
                option("max_commas", "3"),
                option("max_subject_distance", "50"),
                option("max_passives", "2"),
                option("min_no_chain", "4"),
            ]
        );
    }

    #[test]
    fn fr_1_counts_all_three_comma_characters() {
        assert_eq!(lint("a、b，c,d,e。\n", ""), one(1, 1, COMMAS));
    }

    #[test]
    fn fr_1_limit_itself_is_not_reported() {
        assert_eq!(lint("a、b，c,d。\n", ""), []);
    }

    #[test]
    fn fr_1_reports_at_the_position_of_a_later_sentence() {
        assert_eq!(lint("短い。A、B、C、D、Eです。\n", ""), one(1, 4, COMMAS));
        assert_eq!(lint("Short. A, b, c, d, e.\n", ""), one(1, 8, COMMAS));
    }

    #[test]
    fn fr_1_empty_and_whitespace_only_input() {
        assert_eq!(lint("", ""), []);
        assert_eq!(lint(" \n\t\n\n", ""), []);
    }

    #[test]
    fn fr_1_no_trailing_newline() {
        assert_eq!(lint("A、B、C、D、E", ""), one(1, 1, COMMAS));
    }

    #[test]
    fn fr_1_crlf_line_endings() {
        assert_eq!(lint("x\r\n\r\nA、B、C、D、E。\r\n", ""), one(3, 1, COMMAS));
    }

    #[test]
    fn fr_1_lines_count_frontmatter() {
        assert_eq!(
            lint("---\ntitle: a, b, c, d, e\n---\nA、B、C、D、E。\n", ""),
            one(4, 1, COMMAS)
        );
    }

    #[test]
    fn fr_1_code_blocks_are_ignored() {
        assert_eq!(lint("```\nA、B、C、D、Eです。\n```\n", ""), []);
        assert_eq!(lint("    A、B、C、D、Eです。\n", ""), []);
    }

    #[test]
    fn fr_2_max_commas() {
        assert_eq!(
            lint("A、Bです。\n", "max_commas = 0\n"),
            one(1, 1, "too many commas in sentence (1 > 0)")
        );
        assert_eq!(lint("A、B、C、D、Eです。\n", "max_commas = 4\n"), []);
    }

    #[test]
    fn fr_3_every_phrase_matches() {
        for phrase in [
            "ないわけではない",
            "ないわけではありません",
            "ないことはない",
            "ないこともない",
            "なくはない",
            "なくもない",
            "ないとは言えない",
            "ないとはいえない",
            "ないでもない",
            "not uncommon",
            "not unlike",
            "not unusual",
            "not unimportant",
            "not impossible",
            "not infrequent",
            "not without",
        ] {
            assert_eq!(double_negations(phrase), [0..phrase.len()], "{phrase}");
        }
    }

    #[test]
    fn fr_3_no_phrase() {
        assert_eq!(double_negations(""), NONE);
        assert_eq!(
            double_negations("それは正しくない。It is not common."),
            NONE
        );
    }

    #[test]
    fn fr_3_japanese_phrase_matches_anywhere_and_every_time() {
        // な(0) い(3) こ と は な い し 、(24) な(27) く も な い 。
        assert_eq!(
            double_negations("ないことはないし、なくもない。"),
            [0..21, 27..42]
        );
    }

    #[test]
    fn fr_3_english_phrase_is_case_insensitive() {
        assert_eq!(double_negations("It is NOT wIthout merit."), [6..17]);
    }

    #[test]
    fn fr_3_english_phrase_needs_word_boundaries() {
        // Contract C-33.
        assert_eq!(double_negations("It is not uncommonly seen."), NONE);
        assert_eq!(double_negations("A knot unlike others."), NONE);
        assert_eq!(double_negations("(not unlike)"), [1..11]);
    }

    #[test]
    fn fr_3_reports_each_occurrence_as_written() {
        assert_eq!(
            lint("ないことはないし、なくもない。\n", ""),
            [
                (1, 1, "double negation 'ないことはない'".to_string()),
                (1, 10, "double negation 'なくもない'".to_string()),
            ]
        );
        assert_eq!(
            lint("x\n\nIt is NOT without merit.\n", ""),
            one(3, 7, "double negation 'NOT without'")
        );
    }

    #[test]
    fn fr_3_code_is_ignored() {
        assert_eq!(lint("`not uncommon`\n\n```\nなくはない\n```\n", ""), []);
    }

    #[test]
    fn fr_4_marker_after_kanji_katakana_letter_or_digit() {
        assert_eq!(subject_marker("私は行く。"), Some((3, 2)));
        assert_eq!(subject_marker("データが届く。"), Some((9, 2)));
        assert_eq!(subject_marker("APIは速い。"), Some((3, 2)));
        assert_eq!(subject_marker("3が正解。"), Some((1, 2)));
    }

    #[test]
    fn fr_4_first_qualifying_marker_wins() {
        assert_eq!(subject_marker("私は彼が好きだ。"), Some((3, 5)));
        // The `は` after hiragana is skipped; the `が` after a kanji is the marker.
        assert_eq!(subject_marker("これは私が書いた。"), Some((12, 3)));
    }

    #[test]
    fn fr_4_no_marker() {
        assert_eq!(subject_marker(""), None);
        assert_eq!(subject_marker("は行く。"), None);
        assert_eq!(subject_marker("あが行く。"), None);
        assert_eq!(subject_marker("This is it."), None);
    }

    #[test]
    fn fr_4_terminal_punctuation_is_not_counted() {
        assert_eq!(subject_marker("私は行く"), Some((3, 2)));
        assert_eq!(subject_marker("私は行く！"), Some((3, 2)));
        assert_eq!(subject_marker("私は行く？"), Some((3, 2)));
        assert_eq!(subject_marker("私は行く。"), Some((3, 2)));
    }

    #[test]
    fn fr_4_reports_only_above_the_limit() {
        assert_eq!(lint(&format!("私は{}。\n", "あ".repeat(50)), ""), []);
        assert_eq!(
            lint(&format!("短い。データが{}", "あ".repeat(51)), ""),
            one(1, 7, "subject and predicate are far apart (51 chars)")
        );
    }

    #[test]
    fn fr_5_max_subject_distance() {
        assert_eq!(
            lint("私は行く。\n", "max_subject_distance = 1\n"),
            one(1, 2, "subject and predicate are far apart (2 chars)")
        );
        assert_eq!(
            lint(
                &format!("私は{}。\n", "あ".repeat(51)),
                "max_subject_distance = 51\n"
            ),
            []
        );
    }

    #[test]
    fn fr_6_counts_japanese_passives() {
        assert_eq!(passive_count(""), 0);
        assert_eq!(passive_count("データを送信した。"), 0);
        assert_eq!(passive_count("送信され、保存された。"), 2);
        assert_eq!(passive_count("食べられる。"), 1);
    }

    #[test]
    fn fr_6_counts_english_passives() {
        assert_eq!(passive_count("It has created a file."), 0);
        assert_eq!(passive_count("It is a tested file."), 0);
        for verb in ["am", "is", "are", "was", "were", "be", "been", "being"] {
            assert_eq!(passive_count(&format!("it {verb} tested")), 1, "{verb}");
        }
        assert_eq!(passive_count("The files are deleted and were archived."), 2);
    }

    #[test]
    fn fr_6_adds_japanese_and_english_passives() {
        assert_eq!(passive_count("データは保存され、then it was deleted."), 2);
    }

    #[test]
    fn fr_6_reports_only_above_the_limit_at_the_sentence_position() {
        assert_eq!(lint("送信され、保存された。\n", ""), []);
        assert_eq!(
            lint("Ok. It was created, was tested and was deployed.\n", ""),
            one(1, 5, "too many passive forms in sentence (3 > 2)")
        );
    }

    #[test]
    fn fr_6_passives_are_counted_per_sentence() {
        assert_eq!(lint("送信された。保存された。削除された。\n", ""), []);
    }

    #[test]
    fn fr_7_max_passives() {
        assert_eq!(
            lint("送信された。\n", "max_passives = 0\n"),
            one(1, 1, "too many passive forms in sentence (1 > 0)")
        );
    }

    #[test]
    fn fr_8_chain_of_min_or_more() {
        assert_eq!(no_chains("", 4), []);
        assert_eq!(no_chains("東京の会社の部署の課長の机", 4), [(6, 4)]);
        assert_eq!(no_chains("東京の会社の部署の課長の机", 5), []);
        assert_eq!(no_chains("AのBのCのDのEのF", 4), [(1, 5)]);
    }

    #[test]
    fn fr_8_separators_break_a_chain() {
        for separator in ["、", "，", ",", "・"] {
            let text = format!("東京の会社の部署の{separator}課長の机");
            assert_eq!(no_chains(&text, 4), [], "{separator}");
            assert_eq!(no_chains(&text, 3), [(6, 3)], "{separator}");
        }
    }

    #[test]
    fn fr_8_gap_of_at_most_ten_characters() {
        // Literal reading: 1 to 10 characters lie between two `の` of a chain.
        assert_eq!(no_chains(&format!("の{}の", "あ".repeat(10)), 2), [(0, 2)]);
        assert_eq!(no_chains(&format!("の{}の", "あ".repeat(11)), 2), []);
    }

    #[test]
    fn fr_8_reports_every_chain() {
        let text = format!("AのBのCの{}DのEのFの", "あ".repeat(11));
        assert_eq!(no_chains(&text, 3), [(1, 3), (46, 3)]);
    }

    #[test]
    fn fr_8_reports_at_the_first_no() {
        assert_eq!(
            lint("x\n\n東京の会社の部署の課長の係の机。\n", ""),
            one(3, 3, "long chain of 'の' (5)")
        );
        assert_eq!(lint("```\n東京の会社の部署の課長の机。\n```\n", ""), []);
    }

    #[test]
    fn fr_9_min_no_chain() {
        assert_eq!(
            lint("私の本の表紙。\n", "min_no_chain = 2\n"),
            one(1, 2, "long chain of 'の' (2)")
        );
        assert_eq!(
            lint("東京の会社の部署の課長の机。\n", "min_no_chain = 5\n"),
            []
        );
    }
}
