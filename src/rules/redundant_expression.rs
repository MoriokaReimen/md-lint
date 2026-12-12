//! Rule `redundant-expression` (spec: `specs/redundant-expression/requirement.md`).
//!
//! Reports wordy phrases with a shorter replacement, sentences that overuse `など`, and
//! vague hedging words. Every finding is a warning.

use std::ops::Range;

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::{Document, ProseBlock};
use crate::finding::{Finding, Severity};

/// The built-in redundant phrases and their replacements (spec FR-2).
const PHRASES: &[(&str, &str)] = &[
    ("することができる", "できる"),
    ("することができます", "できます"),
    ("することが可能", "できる"),
    ("することが可能です", "できます"),
    ("という点において", "で"),
    ("という観点から", "から"),
    ("を行う", "する"),
    ("を行います", "します"),
    ("を実施する", "する"),
    ("を実施します", "します"),
    ("であると言える", "である"),
    ("一番最初", "最初"),
    ("一番最後", "最後"),
    ("まず最初に", "まず"),
    ("後で後悔", "後悔"),
    ("in order to", "to"),
    ("is able to", "can"),
    ("are able to", "can"),
    ("due to the fact that", "because"),
    ("at this point in time", "now"),
    ("it should be noted that", ""),
];

/// The built-in vague words (spec FR-7).
const VAGUE_WORDS: &[&str] = &[
    "なるべく",
    "できるだけ",
    "ある程度",
    "おそらく",
    "多分",
    "基本的に",
    "ほぼ",
    "かなり",
    "若干",
    "probably",
    "maybe",
    "perhaps",
    "fairly",
    "quite",
    "somewhat",
    "various",
    "several",
];

/// The `redundant-expression` rule: redundant phrases (FR-1 to FR-4), overused `など`
/// (FR-5, FR-6) and vague words (FR-7, FR-8) in prose.
pub struct RedundantExpression;

impl Rule for RedundantExpression {
    fn id(&self) -> &'static str {
        "redundant-expression"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[
            OptionSpec {
                name: "phrases",
                kind: OptionKind::StringTable,
                default: "{}",
            },
            OptionSpec {
                name: "max_nado",
                kind: OptionKind::Integer,
                default: "1",
            },
            OptionSpec {
                name: "vague_words",
                kind: OptionKind::StringArray,
                default: "[]",
            },
        ]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let table = phrase_table(config);
        let phrases: Vec<&str> = table.iter().map(|(phrase, _)| phrase.as_str()).collect();
        let extra = config.strings("vague_words");
        let vague: Vec<&str> = VAGUE_WORDS
            .iter()
            .copied()
            .chain(extra.iter().map(String::as_str))
            .collect();
        let max_nado = config.limit("max_nado");

        let mut found = Vec::new();
        for block in &doc.prose {
            // Redundant phrases and vague words are matched separately: FR-3 is read as
            // resolving overlaps inside the redundant-phrase table only.
            for (range, index) in find_matches(&block.text, &phrases) {
                let message = redundant_message(&block.text[range.clone()], &table[index].1);
                found.push((block.offset(range.start), message));
            }
            for (range, _) in find_matches(&block.text, &vague) {
                let message = format!("vague expression '{}'", &block.text[range.clone()]);
                found.push((block.offset(range.start), message));
            }
            found.extend(nado_findings(block, max_nado));
        }
        found
            .into_iter()
            .map(|(offset, message)| doc.finding_at(offset, Severity::Warning, message))
            .collect()
    }
}

/// The redundant-phrase table: the built-in entries, with the `phrases` option adding
/// entries and replacing built-in ones that have exactly the same phrase (spec FR-4).
fn phrase_table(config: &RuleConfig) -> Vec<(String, String)> {
    let mut table: Vec<(String, String)> = PHRASES
        .iter()
        .map(|&(phrase, replacement)| (phrase.to_string(), replacement.to_string()))
        .collect();
    for (phrase, replacement) in config.string_table("phrases") {
        match table.iter_mut().find(|entry| entry.0 == phrase) {
            Some(entry) => entry.1 = replacement,
            None => table.push((phrase, replacement)),
        }
    }
    table
}

/// The FR-1 message for `written` (the phrase as it appears in the text) and its replacement.
fn redundant_message(written: &str, replacement: &str) -> String {
    if replacement.is_empty() {
        format!("redundant expression '{written}' (remove it)")
    } else {
        format!("redundant expression '{written}' (use '{replacement}')")
    }
}

/// The FR-5 findings of `block` as `(file offset, message)`: one for each sentence with
/// more than `max_nado` occurrences of `など`, at the sentence's position.
fn nado_findings(block: &ProseBlock, max_nado: usize) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for sentence in block.sentences() {
        let count = block.text[sentence.clone()].matches("など").count();
        if count > max_nado {
            let message = format!("too many 'など' in sentence ({count} > {max_nado})");
            found.push((block.offset(sentence.start), message));
        }
    }
    found
}

/// Finds the phrases of `phrases` in `text` (contract C-33, spec FR-3).
///
/// Matching ignores ASCII case. A phrase made of ASCII characters matches only at word
/// boundaries; any other phrase matches anywhere. When matches overlap, the one that starts
/// first wins, and among matches with the same start the longest wins. An empty phrase
/// never matches.
///
/// Returns `(byte range in text, index into phrases)` for each kept match, in text order.
fn find_matches(text: &str, phrases: &[&str]) -> Vec<(Range<usize>, usize)> {
    let mut matches = Vec::new();
    let mut start = 0;
    while let Some(ch) = text[start..].chars().next() {
        let longest = phrases
            .iter()
            .enumerate()
            .filter_map(|(index, phrase)| Some((match_end(text, start, phrase)?, index)))
            .max_by_key(|&(end, _)| end);
        match longest {
            Some((end, index)) => {
                matches.push((start..end, index));
                start = end;
            }
            None => start += ch.len_utf8(),
        }
    }
    matches
}

/// The end of the match of `phrase` at byte `start` of `text`, or `None` when it does not
/// match there (contract C-33).
fn match_end(text: &str, start: usize, phrase: &str) -> Option<usize> {
    let end = start + phrase.len();
    let written = text.get(start..end)?;
    let matched = !phrase.is_empty()
        && written.eq_ignore_ascii_case(phrase)
        && (!phrase.is_ascii() || at_word_boundaries(text, start..end));
    matched.then_some(end)
}

/// Whether `range` of `text` is not directly preceded or followed by an ASCII letter or digit.
// Only ASCII letters and digits count as word characters, so an English phrase also
// matches next to Japanese text, which is written without spaces.
fn at_word_boundaries(text: &str, range: Range<usize>) -> bool {
    let word = |ch: char| ch.is_ascii_alphanumeric();
    let before = text[..range.start].chars().next_back();
    let after = text[range.end..].chars().next();
    !before.is_some_and(word) && !after.is_some_and(word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, OptionKind, RuleConfig};
    use crate::document::Document;
    use crate::finding::Severity;

    /// Runs the rule; returns `(line, column, message)` sorted, asserting every severity is `warning`.
    fn run(text: &str, config: &RuleConfig) -> Vec<(usize, usize, String)> {
        let findings = RedundantExpression.check(&Document::new(0, "a.md", text), config);
        let mut found: Vec<_> = findings
            .into_iter()
            .map(|f| {
                assert_eq!(f.severity, Severity::Warning);
                (f.line, f.column, f.message)
            })
            .collect();
        found.sort();
        found
    }

    fn check(text: &str) -> Vec<(usize, usize, String)> {
        run(text, &RuleConfig::defaults(&RedundantExpression))
    }

    /// Runs with the body of `[rules.redundant-expression]` given as TOML.
    fn check_with(options: &str, text: &str) -> Vec<(usize, usize, String)> {
        let config = Config::parse(&format!("[rules.redundant-expression]\n{options}\n"))
            .expect("options are declared in Rule::options()");
        run(text, &config.rules["redundant-expression"])
    }

    fn f(line: usize, column: usize, message: &str) -> (usize, usize, String) {
        (line, column, message.to_string())
    }

    #[test]
    fn fr_4_6_8_options_are_declared_with_defaults() {
        let options: Vec<_> = RedundantExpression
            .options()
            .iter()
            .map(|o| (o.name, o.kind, o.default))
            .collect();
        assert_eq!(
            options,
            [
                ("phrases", OptionKind::StringTable, "{}"),
                ("max_nado", OptionKind::Integer, "1"),
                ("vague_words", OptionKind::StringArray, "[]"),
            ]
        );
    }

    #[test]
    fn fr_1_reports_each_occurrence_at_first_character() {
        assert_eq!(
            check("まず最初に確認を実施します。作業を行う。\n"),
            [
                f(1, 1, "redundant expression 'まず最初に' (use 'まず')"),
                f(1, 8, "redundant expression 'を実施します' (use 'します')"),
                f(1, 17, "redundant expression 'を行う' (use 'する')"),
            ]
        );
    }

    #[test]
    fn fr_1_empty_replacement_says_remove_it() {
        assert_eq!(
            check("it should be noted that X.\n"),
            [f(
                1,
                1,
                "redundant expression 'it should be noted that' (remove it)"
            )]
        );
    }

    #[test]
    fn fr_2_every_built_in_phrase_is_reported() {
        let table = [
            ("することができる", "できる"),
            ("することができます", "できます"),
            ("することが可能", "できる"),
            ("することが可能です", "できます"),
            ("という点において", "で"),
            ("という観点から", "から"),
            ("を行う", "する"),
            ("を行います", "します"),
            ("を実施する", "する"),
            ("を実施します", "します"),
            ("であると言える", "である"),
            ("一番最初", "最初"),
            ("一番最後", "最後"),
            ("まず最初に", "まず"),
            ("後で後悔", "後悔"),
            ("in order to", "to"),
            ("is able to", "can"),
            ("are able to", "can"),
            ("due to the fact that", "because"),
            ("at this point in time", "now"),
        ];
        for (phrase, replacement) in table {
            assert_eq!(
                check(phrase),
                [f(
                    1,
                    1,
                    &format!("redundant expression '{phrase}' (use '{replacement}')")
                )]
            );
        }
    }

    #[test]
    fn fr_1_c_33_ascii_case_is_ignored_and_phrase_is_quoted_as_written() {
        assert_eq!(
            check("We ARE ABLE TO go.\n"),
            [f(1, 4, "redundant expression 'ARE ABLE TO' (use 'can')")]
        );
    }

    #[test]
    fn fr_1_c_33_english_phrase_needs_word_boundaries() {
        assert_eq!(check("The win order total is fine.\n"), []);
    }

    #[test]
    fn fr_3_longest_wins_at_same_start() {
        assert_eq!(
            check("変更することが可能です。\n"),
            [f(
                1,
                3,
                "redundant expression 'することが可能です' (use 'できます')"
            )]
        );
    }

    #[test]
    fn fr_3_first_start_wins_over_overlapped_match() {
        assert_eq!(
            check_with(
                "phrases = { \"ab cd\" = \"x\", \"cd ef\" = \"y\" }",
                "ab cd ef\n"
            ),
            [f(1, 1, "redundant expression 'ab cd' (use 'x')")]
        );
    }

    #[test]
    fn fr_4_phrases_adds_and_replaces_built_in_entries() {
        assert_eq!(
            check_with(
                "phrases = { \"を行う\" = \"やる\", \"basically\" = \"\" }",
                "Basically, 作業を行う。\n"
            ),
            [
                f(1, 1, "redundant expression 'Basically' (remove it)"),
                f(1, 14, "redundant expression 'を行う' (use 'やる')"),
            ]
        );
    }

    #[test]
    fn fr_5_sentence_over_limit_is_reported_at_sentence_position() {
        assert_eq!(
            check("猫がいる。りんごなど、みかんなどを買う。\n"),
            [f(1, 6, "too many 'など' in sentence (2 > 1)")]
        );
        assert_eq!(
            check("AなどBなどCなど"),
            [f(1, 1, "too many 'など' in sentence (3 > 1)")]
        );
    }

    #[test]
    fn fr_5_counts_per_sentence_and_per_block() {
        assert_eq!(check("りんごなどを買う。みかんなどもある。\n"), []);
        assert_eq!(check("- りんごなど\n- みかんなど\n"), []);
    }

    #[test]
    fn fr_6_max_nado_sets_the_limit() {
        assert_eq!(
            check_with("max_nado = 2", "りんごなど、みかんなどを買う。\n"),
            []
        );
        assert_eq!(
            check_with("max_nado = 0", "りんごなどを買う。\n"),
            [f(1, 1, "too many 'など' in sentence (1 > 0)")]
        );
    }

    #[test]
    fn fr_7_every_built_in_vague_word_is_reported() {
        for word in [
            "なるべく",
            "できるだけ",
            "ある程度",
            "おそらく",
            "多分",
            "基本的に",
            "ほぼ",
            "かなり",
            "若干",
            "probably",
            "maybe",
            "perhaps",
            "fairly",
            "quite",
            "somewhat",
            "various",
            "several",
        ] {
            assert_eq!(
                check(word),
                [f(1, 1, &format!("vague expression '{word}'"))]
            );
        }
    }

    #[test]
    fn fr_7_c_33_case_and_word_boundaries() {
        assert_eq!(
            check("なるべく早く、Probably today.\n"),
            [
                f(1, 1, "vague expression 'なるべく'"),
                f(1, 8, "vague expression 'Probably'"),
            ]
        );
        assert_eq!(check("maybes and variously\n"), []);
    }

    #[test]
    fn fr_8_vague_words_adds_to_the_built_in_list() {
        assert_eq!(
            check_with("vague_words = [\"roughly\"]", "Roughly ten, maybe.\n"),
            [
                f(1, 1, "vague expression 'Roughly'"),
                f(1, 14, "vague expression 'maybe'"),
            ]
        );
    }

    #[test]
    fn c_30_headings_are_prose_but_code_and_frontmatter_are_not() {
        assert_eq!(
            check("# かなり速い\n"),
            [f(1, 3, "vague expression 'かなり'")]
        );
        assert_eq!(
            check("```\nを行う\nmaybe\n```\n\n    in order to\n\n`など` と `など` と `quite`\n"),
            []
        );
        assert_eq!(
            check("---\ntitle: maybe\n---\n多分そう。\n"),
            [f(4, 1, "vague expression '多分'")]
        );
    }

    #[test]
    fn edge_empty_whitespace_crlf_and_no_trailing_newline() {
        assert_eq!(check(""), []);
        assert_eq!(check(" \n\t\n"), []);
        assert_eq!(
            check("作業を行う。\r\nmaybe later.\r\n"),
            [
                f(1, 3, "redundant expression 'を行う' (use 'する')"),
                f(2, 1, "vague expression 'maybe'"),
            ]
        );
        assert_eq!(check("ほぼ完了"), [f(1, 1, "vague expression 'ほぼ'")]);
    }

    #[test]
    fn fr_3_find_matches_leftmost_then_longest() {
        assert_eq!(
            find_matches(
                "することが可能です",
                &["することが可能", "することが可能です"]
            ),
            [(0..27, 1)]
        );
        assert_eq!(find_matches("ab cd ef", &["cd ef", "ab cd"]), [(0..5, 1)]);
        assert_eq!(
            find_matches("ab cd, cd ef", &["cd ef", "ab cd"]),
            [(0..5, 1), (7..12, 0)]
        );
    }

    #[test]
    fn c_33_find_matches_case_and_boundaries() {
        assert_eq!(
            find_matches("We Are Able To go", &["are able to"]),
            [(3..14, 0)]
        );
        assert_eq!(find_matches("win order total", &["in order to"]), []);
        assert_eq!(find_matches("in order to", &["in order to"]), [(0..11, 0)]);
        // A Japanese phrase matches anywhere, also next to letters.
        assert_eq!(find_matches("abcを行うdef", &["を行う"]), [(3..12, 0)]);
    }

    #[test]
    fn find_matches_empty_inputs() {
        assert_eq!(find_matches("", &["maybe"]), []);
        assert_eq!(find_matches("maybe", &[]), []);
    }
}
