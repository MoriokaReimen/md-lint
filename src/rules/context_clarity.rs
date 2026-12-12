//! Rule `context-clarity` (spec: `specs/context-clarity/requirement.md`).
//!
//! Reports positional references ("see above", `上記`) and deferred-judgment instructions
//! ("as needed", `適宜`) in prose, which lose their meaning when a chunk is read alone.

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The built-in context-dependent references (FR-1).
const REFERENCES: [&str; 20] = [
    "上記",
    "下記",
    "前述",
    "後述",
    "以下の通り",
    "以下のとおり",
    "次の通り",
    "次のとおり",
    "先ほど",
    "前項",
    "see above",
    "see below",
    "the above",
    "the following",
    "mentioned above",
    "described above",
    "shown below",
    "described below",
    "aforementioned",
    "as mentioned earlier",
];

/// The built-in ambiguous instructions (FR-2).
const INSTRUCTIONS: [&str; 10] = [
    "適当に",
    "必要に応じて",
    "適宜",
    "臨機応変に",
    "よしなに",
    "いい感じに",
    "as needed",
    "as appropriate",
    "if necessary",
    "when appropriate",
];

/// The rule-specific options (FR-4, FR-5).
const OPTIONS: [OptionSpec; 2] = [
    OptionSpec {
        name: "extra_references",
        kind: OptionKind::StringArray,
        default: "[]",
    },
    OptionSpec {
        name: "extra_instructions",
        kind: OptionKind::StringArray,
        default: "[]",
    },
];

/// The `context-clarity` rule: reports context-dependent references (FR-1) and ambiguous
/// instructions (FR-2) in prose, each as a warning at the phrase's first character.
pub struct ContextClarity;

impl Rule for ContextClarity {
    fn id(&self) -> &'static str {
        "context-clarity"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &OPTIONS
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let references = config.strings("extra_references");
        let instructions = config.strings("extra_instructions");
        let mut findings = Vec::new();
        for block in &doc.prose {
            for (start, end, kind) in find_phrases(&block.text, &references, &instructions) {
                let label = match kind {
                    Kind::Reference => "context-dependent reference",
                    Kind::Instruction => "ambiguous instruction",
                };
                let message = format!("{label} '{}'", &block.text[start..end]);
                findings.push(doc.finding_at(block.offset(start), Severity::Warning, message));
            }
        }
        findings
    }
}

/// The list a matched phrase belongs to; it selects the finding's message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A context-dependent reference (FR-1, FR-4).
    Reference,
    /// An ambiguous instruction (FR-2, FR-5).
    Instruction,
}

/// Finds the phrases of the built-in lists plus `extra_references` and `extra_instructions`
/// in `text` (one prose block).
///
/// Matching follows contract C-33: ASCII letters match case-insensitively, an English phrase
/// matches only at word boundaries and a Japanese phrase matches anywhere. Overlaps are
/// resolved as FR-3 says: the match that starts first wins, the longest among matches with
/// the same start; overlapped matches are dropped.
///
/// Returns `(start, end, kind)` byte ranges of `text`, ordered by `start`.
fn find_phrases(
    text: &str,
    extra_references: &[String],
    extra_instructions: &[String],
) -> Vec<(usize, usize, Kind)> {
    let references = REFERENCES
        .into_iter()
        .chain(extra_references.iter().map(String::as_str));
    let instructions = INSTRUCTIONS
        .into_iter()
        .chain(extra_instructions.iter().map(String::as_str));
    // An empty extra phrase matches nothing. References come first, so a phrase in both
    // lists is reported as a reference.
    let phrases: Vec<(&str, Kind)> = references
        .map(|phrase| (phrase, Kind::Reference))
        .chain(instructions.map(|phrase| (phrase, Kind::Instruction)))
        .filter(|(phrase, _)| !phrase.is_empty())
        .collect();
    let mut found = Vec::new();
    let mut next = 0;
    for (start, _) in text.char_indices() {
        if start < next {
            continue;
        }
        if let Some((end, kind)) = longest_at(text, start, &phrases) {
            found.push((start, end, kind));
            next = end;
        }
    }
    found
}

/// The longest phrase of `phrases` that matches `text` at byte `start`, as its end byte and
/// kind. Among phrases of the same length the first one wins.
fn longest_at(text: &str, start: usize, phrases: &[(&str, Kind)]) -> Option<(usize, Kind)> {
    let mut best: Option<(usize, Kind)> = None;
    for &(phrase, kind) in phrases {
        let end = start + phrase.len();
        if best.is_none_or(|(longest, _)| end > longest) && matches_at(text, start, phrase) {
            best = Some((end, kind));
        }
    }
    best
}

/// Whether `phrase` matches `text` at byte `start` under contract C-33.
///
/// Bytes are compared ignoring ASCII case; since every non-ASCII byte must be identical, a
/// match always ends on a character boundary of `text`.
fn matches_at(text: &str, start: usize, phrase: &str) -> bool {
    let end = start + phrase.len();
    let same = text
        .as_bytes()
        .get(start..end)
        .is_some_and(|bytes| bytes.eq_ignore_ascii_case(phrase.as_bytes()));
    // C-33 "word boundary", read literally per edge: where the phrase starts or ends with an
    // ASCII letter or digit, the neighbouring character must not be an ASCII word character.
    // Japanese text next to an English phrase is therefore a boundary.
    same && !(starts_with_word(phrase) && ends_with_word(&text[..start]))
        && !(ends_with_word(phrase) && starts_with_word(&text[end..]))
}

/// Whether `text` starts with an ASCII word character (letter, digit or `_`).
fn starts_with_word(text: &str) -> bool {
    text.bytes().next().is_some_and(is_word)
}

/// Whether `text` ends with an ASCII word character (letter, digit or `_`).
fn ends_with_word(text: &str) -> bool {
    text.bytes().next_back().is_some_and(is_word)
}

/// Whether `byte` is an ASCII letter, digit or `_`.
fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

#[cfg(test)]
mod tests {
    use super::Kind::{Instruction, Reference};
    use super::*;
    use crate::config::RuleConfig;
    use crate::document::Document;
    use crate::finding::Severity;

    const REFERENCES: [&str; 20] = [
        "上記",
        "下記",
        "前述",
        "後述",
        "以下の通り",
        "以下のとおり",
        "次の通り",
        "次のとおり",
        "先ほど",
        "前項",
        "see above",
        "see below",
        "the above",
        "the following",
        "mentioned above",
        "described above",
        "shown below",
        "described below",
        "aforementioned",
        "as mentioned earlier",
    ];

    const INSTRUCTIONS: [&str; 10] = [
        "適当に",
        "必要に応じて",
        "適宜",
        "臨機応変に",
        "よしなに",
        "いい感じに",
        "as needed",
        "as appropriate",
        "if necessary",
        "when appropriate",
    ];

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    /// `find_phrases` with the built-in lists only.
    fn builtin(text: &str) -> Vec<(usize, usize, Kind)> {
        find_phrases(text, &[], &[])
    }

    /// Runs the rule on `text` and returns `(line, column, message)` of every finding.
    fn lint(text: &str, references: &[&str], instructions: &[&str]) -> Vec<(usize, usize, String)> {
        let mut config = RuleConfig::defaults(&ContextClarity);
        config
            .values
            .insert("extra_references".into(), strings(references).into());
        config
            .values
            .insert("extra_instructions".into(), strings(instructions).into());
        let doc = Document::new(0, "a.md", text);
        let findings = ContextClarity.check(&doc, &config);
        assert!(
            findings
                .iter()
                .all(|finding| finding.severity == Severity::Warning),
            "{findings:?}"
        );
        findings
            .into_iter()
            .map(|finding| (finding.line, finding.column, finding.message))
            .collect()
    }

    fn reference(line: usize, column: usize, phrase: &str) -> (usize, usize, String) {
        let message = format!("context-dependent reference '{phrase}'");
        (line, column, message)
    }

    fn instruction(line: usize, column: usize, phrase: &str) -> (usize, usize, String) {
        (line, column, format!("ambiguous instruction '{phrase}'"))
    }

    #[test]
    fn fr_4_fr_5_options_are_declared_with_empty_defaults() {
        let options: Vec<_> = ContextClarity
            .options()
            .iter()
            .map(|spec| (spec.name, spec.default))
            .collect();
        assert_eq!(
            options,
            [("extra_references", "[]"), ("extra_instructions", "[]")]
        );
        let config = RuleConfig::defaults(&ContextClarity);
        assert!(config.strings("extra_references").is_empty());
        assert!(config.strings("extra_instructions").is_empty());
    }

    #[test]
    fn find_phrases_empty_and_whitespace_only() {
        assert_eq!(builtin(""), []);
        assert_eq!(builtin(" \n\t "), []);
        assert_eq!(builtin("Nothing to report here. 問題なし。"), []);
    }

    #[test]
    fn fr_1_every_builtin_reference_matches() {
        for phrase in REFERENCES {
            assert_eq!(builtin(phrase), [(0, phrase.len(), Reference)], "{phrase}");
        }
    }

    #[test]
    fn fr_2_every_builtin_instruction_matches() {
        for phrase in INSTRUCTIONS {
            assert_eq!(
                builtin(phrase),
                [(0, phrase.len(), Instruction)],
                "{phrase}"
            );
        }
    }

    #[test]
    fn c_33_ascii_letters_match_case_insensitively() {
        assert_eq!(builtin("SEE ABOVE"), [(0, 9, Reference)]);
        assert_eq!(builtin("Do it As Needed"), [(6, 15, Instruction)]);
    }

    #[test]
    fn c_33_english_phrase_needs_word_boundaries() {
        assert_eq!(builtin("it was needed"), []);
        assert_eq!(builtin("as neededx"), []);
        assert_eq!(builtin("foresee above"), []);
        assert_eq!(builtin("unaforementioned"), []);
        assert_eq!(builtin("(see above)"), [(1, 10, Reference)]);
        assert_eq!(builtin("restart if necessary."), [(8, 20, Instruction)]);
    }

    #[test]
    fn c_33_japanese_phrase_matches_anywhere() {
        // Each kana or kanji is 3 bytes.
        assert_eq!(builtin("これは上記である"), [(9, 15, Reference)]);
        assert_eq!(builtin("値を適宜変える"), [(6, 12, Instruction)]);
    }

    #[test]
    fn find_phrases_reports_every_occurrence_in_start_order() {
        assert_eq!(
            builtin("上記と上記"),
            [(0, 6, Reference), (9, 15, Reference)]
        );
        assert_eq!(
            builtin("as needed, see below"),
            [(0, 9, Instruction), (11, 20, Reference)]
        );
    }

    #[test]
    fn fr_3_longest_match_wins_at_the_same_start() {
        assert_eq!(
            find_phrases("上記の値", &strings(&["上記の"]), &[]),
            [(0, 9, Reference)]
        );
        // The longer phrase wins whichever list it comes from.
        assert_eq!(
            find_phrases("上記のように", &[], &strings(&["上記のように"])),
            [(0, 18, Instruction)]
        );
        assert_eq!(
            find_phrases("as needed by you", &strings(&["as needed by"]), &[]),
            [(0, 12, Reference)]
        );
    }

    #[test]
    fn fr_3_earlier_start_wins_over_a_longer_overlapping_match() {
        assert_eq!(
            find_phrases("上記の値", &[], &strings(&["記の値"])),
            [(0, 6, Reference)]
        );
        assert_eq!(
            find_phrases("see above ground", &[], &strings(&["above ground"])),
            [(0, 9, Reference)]
        );
    }

    #[test]
    fn fr_4_fr_5_extra_phrases_follow_c_33() {
        let references = strings(&["earlier section", "前出"]);
        let instructions = strings(&["at your discretion", "状況次第で"]);
        let find = |text| find_phrases(text, &references, &instructions);
        assert_eq!(find("The Earlier Section"), [(4, 19, Reference)]);
        assert_eq!(find("the earlier sections"), []);
        assert_eq!(find("Act At Your Discretion."), [(4, 22, Instruction)]);
        assert_eq!(
            find("前出の値を状況次第で変える"),
            [(0, 6, Reference), (15, 30, Instruction)]
        );
    }

    #[test]
    fn fr_4_fr_5_extra_phrases_do_not_match_without_the_option() {
        assert_eq!(builtin("前出の値を状況次第で変える"), []);
    }

    #[test]
    fn check_empty_and_whitespace_only_input() {
        assert_eq!(lint("", &[], &[]), []);
        assert_eq!(lint("\n  \n", &[], &[]), []);
    }

    #[test]
    fn fr_1_fr_2_check_reports_phrase_as_written_at_its_first_character() {
        assert_eq!(
            lint("値は上記。Restart AS NEEDED.\n", &[], &[]),
            [reference(1, 3, "上記"), instruction(1, 14, "AS NEEDED")]
        );
    }

    #[test]
    fn check_no_trailing_newline() {
        assert_eq!(lint("see above", &[], &[]), [reference(1, 1, "see above")]);
    }

    #[test]
    fn check_crlf_line_endings() {
        assert_eq!(
            lint("first\r\n\r\nRestart as needed.\r\n", &[], &[]),
            [instruction(3, 9, "as needed")]
        );
    }

    #[test]
    fn check_counts_frontmatter_lines() {
        assert_eq!(
            lint("---\ntitle: 上記\n---\n\n後述する。\n", &[], &[]),
            [reference(5, 1, "後述")]
        );
    }

    #[test]
    fn check_skips_code_and_link_destinations() {
        let text = "`上記` and `as needed`\n\n```\nsee above\n```\n\n    the following\n\n[guide](下記.md)\n";
        assert_eq!(lint(text, &[], &[]), []);
    }

    #[test]
    fn check_inspects_headings_list_items_and_block_quotes() {
        assert_eq!(
            lint("## See below\n\n- 適宜変更する\n\n> 前述の値\n", &[], &[]),
            [
                reference(1, 4, "See below"),
                instruction(3, 3, "適宜"),
                reference(5, 3, "前述")
            ]
        );
    }

    #[test]
    fn fr_4_fr_5_check_reads_the_extra_options() {
        assert_eq!(
            lint("前出の値を状況次第で変える。\n", &["前出"], &["状況次第で"]),
            [reference(1, 1, "前出"), instruction(1, 6, "状況次第で")]
        );
    }
}
