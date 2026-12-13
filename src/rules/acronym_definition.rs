//! Rule `acronym-definition` (spec: `specs/acronym-definition/requirement.md`).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;

use super::Rule;
use super::word_lint::Acronym;
use crate::config::{Config, RuleConfig};
use crate::document::{Document, ProseBlock};
use crate::finding::{Finding, Severity};

/// Acronyms that never need a definition (spec FR-4).
const BUILT_IN: [&str; 20] = [
    "AI", "API", "CPU", "CSS", "FAQ", "GPU", "HTML", "HTTP", "HTTPS", "ID", "JSON", "OK", "OS",
    "PDF", "TODO", "TOML", "UI", "URL", "USB", "YAML",
];

/// A maximal run of ASCII letters and digits (the word of spec FR-1).
static ASCII_WORD: LazyLock<Regex> = LazyLock::new(|| {
    // Invariant: the pattern is a literal, valid regex.
    Regex::new("[0-9A-Za-z]+").expect("literal pattern is valid")
});

/// A maximal run of ASCII or full-width letters and digits (the word of spec FR-5).
static WIDE_WORD: LazyLock<Regex> = LazyLock::new(|| {
    // Invariant: the pattern is a literal, valid regex.
    Regex::new("[0-9A-Za-z０-９Ａ-Ｚａ-ｚ]+").expect("literal pattern is valid")
});

/// The `acronym-definition` rule: reports acronyms that are not defined at their first use
/// (spec FR-3) and words that write an acronym of the file differently (spec FR-5).
pub struct AcronymDefinition;

impl Rule for AcronymDefinition {
    fn id(&self) -> &'static str {
        "acronym-definition"
    }

    /// Stores the `[[acronyms]]` of the configuration as `Vec<Acronym>` (spec FR-6).
    fn prepare(&self, config: &mut RuleConfig, all: &Config) -> Result<(), String> {
        config.set_data(all.acronyms.clone());
        Ok(())
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let known = config.data::<Vec<Acronym>>().map_or(&[][..], Vec::as_slice);
        let first = first_uses(doc);
        let mut findings: Vec<Finding> = first
            .iter()
            .filter(|(name, (_, defined))| !defined && !is_known(name, known))
            .map(|(name, (offset, _))| {
                let message = format!("acronym '{name}' is not defined at first use");
                doc.finding_at(*offset, Severity::Warning, message)
            })
            .collect();
        for block in body_blocks(doc) {
            for word in WIDE_WORD.find_iter(&block.text) {
                let offset = block.offset(word.start());
                findings.extend(inconsistent(doc, &first, word.as_str(), offset));
            }
        }
        findings
    }
}

/// Each acronym of the file with the file offset of its first occurrence and whether it
/// is defined there.
type FirstUses<'a> = HashMap<&'a str, (usize, bool)>;

/// The prose blocks the rule inspects: headings are left out, for FR-5 too (spec Summary).
fn body_blocks(doc: &Document) -> impl Iterator<Item = &ProseBlock> {
    doc.prose.iter().filter(|block| block.heading.is_none())
}

/// Collects the first occurrence of every acronym of `doc` (spec FR-1, FR-2).
fn first_uses(doc: &Document) -> FirstUses<'_> {
    let mut first = FirstUses::new();
    for block in body_blocks(doc) {
        for range in acronyms(&block.text) {
            let defined = is_defined(&block.text, range.clone());
            let entry = (block.offset(range.start), defined);
            first.entry(&block.text[range]).or_insert(entry);
        }
    }
    first
}

/// Whether `name` is in the built-in list or among the configured acronyms (spec FR-4).
fn is_known(name: &str, known: &[Acronym]) -> bool {
    BUILT_IN.contains(&name) || known.iter().any(|item| item.name == name)
}

/// The FR-5 finding for `word` at file `offset`, when it writes an acronym of `first`
/// differently and is not all lower-case.
fn inconsistent(doc: &Document, first: &FirstUses, word: &str, offset: usize) -> Option<Finding> {
    let key = word.nfkc().collect::<String>().to_uppercase();
    let (acronym, (first_offset, _)) = first.get_key_value(key.as_str())?;
    // The first occurrence of an acronym is always written as the acronym itself.
    if word == *acronym || word == word.to_lowercase() {
        return None;
    }
    let line = doc.position(*first_offset).0;
    let message =
        format!("inconsistent acronym '{word}' (first written '{acronym}' at line {line})");
    Some(doc.finding_at(offset, Severity::Warning, message))
}

/// Finds the acronyms of one prose block's text (spec FR-1).
///
/// Returns the byte range of every acronym in `text`, in order: a run of 2 to 10 ASCII
/// uppercase letters and digits that starts with a letter, holds at least two uppercase
/// letters, and has no ASCII letter or digit directly before or after it.
fn acronyms(text: &str) -> Vec<Range<usize>> {
    ASCII_WORD
        .find_iter(text)
        .filter(|word| is_acronym(word.as_str()))
        .map(|word| word.range())
        .collect()
}

/// Whether `word` is an acronym (spec FR-1): 2 to 10 ASCII uppercase letters and digits,
/// starting with a letter, with at least two uppercase letters. Also validates the
/// `[[acronyms]]` names of the configuration (config-dictionary FR-5).
pub(crate) fn is_acronym(word: &str) -> bool {
    let upper = word.bytes().filter(u8::is_ascii_uppercase).count();
    (2..=10).contains(&word.len())
        && upper >= 2
        && word.starts_with(|c: char| c.is_ascii_uppercase())
        && word
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// Whether the acronym at byte `range` of `text` is defined there (spec FR-2): it is
/// followed, after at most one space, by `(` or `（` enclosing at least one character, or
/// it is itself enclosed as `(<acronym>)` or `（<acronym>）`.
fn is_defined(text: &str, range: Range<usize>) -> bool {
    let (before, after) = (&text[..range.start], &text[range.end..]);
    let rest = after.strip_prefix(' ').unwrap_or(after);
    // Literal reading: a parenthesis is closed by the next one of its own width.
    [('(', ')'), ('（', '）')].iter().any(|&(open, close)| {
        let expansion = rest.strip_prefix(open).and_then(|inner| inner.find(close));
        expansion.is_some_and(|length| length > 0)
            || (before.ends_with(open) && after.starts_with(close))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, RuleConfig};
    use crate::document::Document;
    use crate::finding::Severity;
    use crate::rules::word_lint::Acronym;

    /// Runs the rule on `markdown`; findings as `(line, column, message)` in position order.
    fn lint_with(markdown: &str, config: &RuleConfig) -> Vec<(usize, usize, String)> {
        let doc = Document::new(0, "a.md", markdown);
        let mut found: Vec<_> = AcronymDefinition
            .check(&doc, config)
            .into_iter()
            .map(|f| {
                assert_eq!(f.severity, Severity::Warning);
                (f.line, f.column, f.message)
            })
            .collect();
        found.sort();
        found
    }

    fn lint(markdown: &str) -> Vec<(usize, usize, String)> {
        lint_with(markdown, &RuleConfig::defaults(&AcronymDefinition))
    }

    fn undefined(line: usize, column: usize, acronym: &str) -> (usize, usize, String) {
        let message = format!("acronym '{acronym}' is not defined at first use");
        (line, column, message)
    }

    fn inconsistent(
        (line, column): (usize, usize),
        word: &str,
        first: &str,
        first_line: usize,
    ) -> (usize, usize, String) {
        let message =
            format!("inconsistent acronym '{word}' (first written '{first}' at line {first_line})");
        (line, column, message)
    }

    fn found(text: &str) -> Vec<&str> {
        acronyms(text).into_iter().map(|r| &text[r]).collect()
    }

    fn defined(text: &str, acronym: &str) -> bool {
        let start = text.find(acronym).unwrap();
        is_defined(text, start..start + acronym.len())
    }

    #[test]
    fn fr_1_acronyms_finds_uppercase_words() {
        assert_eq!(
            found("RAG and AST, H2O; RAG-based"),
            ["RAG", "AST", "H2O", "RAG"]
        );
        assert_eq!(found("RAGを使う。ASTは木。"), ["RAG", "AST"]);
        assert_eq!(acronyms("x RAG"), [Range { start: 2, end: 5 }]);
    }

    #[test]
    fn fr_1_acronyms_length_is_2_to_10() {
        assert_eq!(found("A AB ABCDEFGHIJ ABCDEFGHIJK"), ["AB", "ABCDEFGHIJ"]);
    }

    #[test]
    fn fr_1_acronyms_needs_leading_letter_and_two_uppercase() {
        // 2FA: starts with a digit, and FA is preceded by a digit. X11, I, Go: one uppercase.
        assert_eq!(found("2FA X11 I Go A1 11"), Vec::<&str>::new());
    }

    #[test]
    fn fr_1_acronyms_not_adjacent_to_ascii_letter_or_digit() {
        assert_eq!(found("gRPC RAGs xRAG RAGx U.S."), Vec::<&str>::new());
    }

    #[test]
    fn fr_1_acronyms_ignores_full_width_and_empty() {
        assert_eq!(found("ＲＡＧ"), Vec::<&str>::new());
        assert_eq!(found(""), Vec::<&str>::new());
        assert_eq!(found("  \n"), Vec::<&str>::new());
    }

    #[test]
    fn fr_2_defined_by_following_parenthesis() {
        assert!(defined("RAG (retrieval) is", "RAG"));
        assert!(defined("RAG(retrieval)", "RAG"));
        assert!(defined("RAG（検索拡張生成）を使う", "RAG"));
        assert!(defined("RAG （検索）", "RAG"));
    }

    #[test]
    fn fr_2_defined_when_enclosed() {
        assert!(defined("Retrieval-Augmented Generation (RAG) is", "RAG"));
        assert!(defined("検索拡張生成（RAG）を使う", "RAG"));
    }

    #[test]
    fn fr_2_not_defined() {
        assert!(!defined("RAG", "RAG"));
        assert!(!defined("RAG is (very) good", "RAG"));
        assert!(!defined("RAG  (two spaces)", "RAG"));
        assert!(!defined("RAG ()", "RAG"));
        assert!(!defined("RAG（）", "RAG"));
        assert!(!defined("(the RAG) is", "RAG"));
        assert!(!defined("(RAG is", "RAG"));
    }

    #[test]
    fn fr_3_reports_once_at_first_occurrence() {
        assert_eq!(lint("RAGを使う。RAGは便利。\n"), [undefined(1, 1, "RAG")]);
        assert_eq!(
            lint("We use RAG here.\n\nRAG helps. AST too.\n"),
            [undefined(1, 8, "RAG"), undefined(3, 12, "AST")]
        );
    }

    #[test]
    fn fr_3_definition_after_first_use_is_too_late() {
        assert_eq!(
            lint("RAG helps.\n\nRAG (retrieval) is used.\n"),
            [undefined(1, 1, "RAG")]
        );
    }

    #[test]
    fn fr_3_defined_at_first_use_reports_nothing() {
        assert_eq!(lint("RAG（検索拡張生成）を使う。RAGは便利。\n"), []);
        assert_eq!(
            lint("Retrieval-Augmented Generation (RAG) is used. RAG helps.\n"),
            []
        );
        assert_eq!(lint("- RAG (retrieval)\n- RAG again\n"), []);
    }

    #[test]
    fn fr_3_edge_inputs() {
        assert_eq!(lint(""), []);
        assert_eq!(lint(" \n\n"), []);
        assert_eq!(lint("RAG"), [undefined(1, 1, "RAG")]);
        assert_eq!(
            lint("Text.\r\nUse RAG.\r\nAST (tree) is.\r\n"),
            [undefined(2, 5, "RAG")]
        );
        assert_eq!(
            lint("---\ntitle: RAG\n---\nuse RAG\n"),
            [undefined(4, 5, "RAG")]
        );
    }

    #[test]
    fn fr_1_headings_and_code_are_not_inspected() {
        assert_eq!(
            lint("# RAG\n\nRAG (Retrieval-Augmented Generation) is used.\n"),
            []
        );
        assert_eq!(lint("# RAG\n"), []);
        assert_eq!(lint("`AST` and I use Go and X11.\n"), []);
        assert_eq!(lint("```\nRAG\n```\n\n    AST\n"), []);
        assert_eq!(lint("# Rag\n\nRAG (retrieval) is used.\n"), []);
    }

    #[test]
    fn fr_4_built_in_list_is_not_reported() {
        assert_eq!(
            lint(
                "AI API CPU CSS FAQ GPU HTML HTTP HTTPS ID JSON OK OS PDF TODO TOML UI URL USB YAML\n"
            ),
            []
        );
    }

    /// The rule's configuration with the dictionary acronyms `names` stored the way
    /// `prepare` stores them (FR-6): a `Vec<Acronym>` of word-lint's dictionary.
    fn with_dictionary(names: &[&str]) -> RuleConfig {
        let mut config = RuleConfig::defaults(&AcronymDefinition);
        let acronyms: Vec<Acronym> = names
            .iter()
            .map(|name| Acronym {
                name: name.to_string(),
                expansion: "x".to_string(),
            })
            .collect();
        config.set_data(acronyms);
        config
    }

    #[test]
    fn fr_4_dictionary_acronyms_add_to_built_in_list() {
        assert_eq!(
            lint_with("RAG and API and AST.\n", &with_dictionary(&["RAG"])),
            [undefined(1, 17, "AST")]
        );
    }

    #[test]
    fn fr_4_empty_dictionary_keeps_only_the_built_in_list() {
        assert_eq!(
            lint_with("RAG and API.\n", &with_dictionary(&[])),
            [undefined(1, 1, "RAG")]
        );
    }

    #[test]
    fn fr_4_dictionary_names_match_exactly() {
        // A dictionary entry `AST` does not cover `ASTS`.
        assert_eq!(
            lint_with("AST and ASTS.\n", &with_dictionary(&["AST"])),
            [undefined(1, 9, "ASTS")]
        );
    }

    #[test]
    fn fr_5_applies_to_dictionary_acronyms() {
        // Literal reading: FR-4 exempts only FR-3, as for the built-in list.
        assert_eq!(
            lint_with("RAG is used. Rag too.\n", &with_dictionary(&["RAG"])),
            [inconsistent((1, 14), "Rag", "RAG", 1)]
        );
    }

    /// Runs `prepare` with `all` and then `check` on `markdown`.
    fn prepare_and_lint(all: &Config, markdown: &str) -> Vec<(usize, usize, String)> {
        let mut config = RuleConfig::defaults(&AcronymDefinition);
        AcronymDefinition.prepare(&mut config, all).unwrap();
        lint_with(markdown, &config)
    }

    #[test]
    fn fr_6_prepare_reads_the_acronyms_of_the_configuration() {
        let all = Config {
            acronyms: vec![Acronym {
                name: "RAG".to_string(),
                expansion: "x".to_string(),
            }],
            ..Config::default()
        };
        assert_eq!(
            prepare_and_lint(&all, "RAG and AST.\n"),
            [undefined(1, 9, "AST")]
        );
    }

    #[test]
    fn fr_6_prepare_without_acronyms_keeps_only_the_built_in_list() {
        assert_eq!(
            prepare_and_lint(&Config::default(), "RAG and API.\n"),
            [undefined(1, 1, "RAG")]
        );
    }

    #[test]
    fn fr_6_rule_has_no_options_and_known_is_an_unknown_key() {
        assert!(AcronymDefinition.options().is_empty());
        assert!(RuleConfig::defaults(&AcronymDefinition).values.is_empty());
        assert_eq!(
            Config::parse("[rules.acronym-definition]\nknown = [\"RAG\"]\n").err(),
            Some("unknown key 'rules.acronym-definition.known'".to_string())
        );
    }

    #[test]
    fn fr_5_reports_differently_written_forms() {
        assert_eq!(
            lint("RAG (retrieval) is used. Rag and ＲＡＧ differ. rag is cloth.\n"),
            [
                inconsistent((1, 26), "Rag", "RAG", 1),
                inconsistent((1, 34), "ＲＡＧ", "RAG", 1)
            ]
        );
    }

    #[test]
    fn fr_5_names_line_of_first_occurrence() {
        assert_eq!(
            lint("Intro.\n\nRAG (retrieval) is used.\n\nThe rAG and RAG.\n"),
            [inconsistent((5, 5), "rAG", "RAG", 3)]
        );
    }

    #[test]
    fn fr_5_whole_words_only_and_lower_case_is_allowed() {
        assert_eq!(lint("RAG (retrieval). Ragged rags, a rag, ｒａｇ.\n"), []);
    }

    #[test]
    fn fr_5_needs_the_acronym_in_the_file() {
        assert_eq!(lint("Rag and ＲＡＧ differ.\n"), []);
    }

    #[test]
    fn fr_5_applies_to_known_acronyms() {
        // Literal reading: FR-4 exempts only FR-3, so a listed acronym is still "found in the file".
        assert_eq!(
            lint("Use the API. The Api is here.\n"),
            [inconsistent((1, 18), "Api", "API", 1)]
        );
    }

    #[test]
    fn fr_5_variant_before_the_first_occurrence_is_reported() {
        // Literal reading: FR-5 compares with the acronym's first occurrence wherever the word is.
        assert_eq!(
            lint("Rag first.\n\nRAG (retrieval) later.\n"),
            [inconsistent((1, 1), "Rag", "RAG", 3)]
        );
    }

    #[test]
    fn fr_3_and_fr_5_together() {
        assert_eq!(
            lint("RAG is used. Rag too.\n"),
            [
                undefined(1, 1, "RAG"),
                inconsistent((1, 14), "Rag", "RAG", 1)
            ]
        );
    }
}
