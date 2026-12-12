//! Rule `sentence-lint` (spec: `specs/sentence-lint/requirement.md`).

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `sentence-lint` rule: reports sentences over `max_chars` characters (Japanese) or
/// `max_words` words (English), as a warning at the sentence's first character.
pub struct SentenceLint;

impl Rule for SentenceLint {
    fn id(&self) -> &'static str {
        "sentence-lint"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[
            OptionSpec {
                name: "max_chars",
                kind: OptionKind::Integer,
                default: "100",
            },
            OptionSpec {
                name: "max_words",
                kind: OptionKind::Integer,
                default: "30",
            },
        ]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let max_chars = config.limit("max_chars");
        let max_words = config.limit("max_words");
        let mut findings = Vec::new();
        for block in &doc.prose {
            for range in block.sentences() {
                let start = block.offset(range.start);
                let text = sentence_text(&block.text[range]);
                if let Some(message) = too_long(&text, max_chars, max_words) {
                    findings.push(doc.finding_at(start, Severity::Warning, message));
                }
            }
        }
        findings
    }
}

/// The text of a sentence as FR-1 measures it: `raw` (a sentence range of a prose block's
/// text) with its line breaks removed and its leading and trailing whitespace trimmed.
fn sentence_text(raw: &str) -> String {
    // Spec choice (literal FR-1): a line break is removed, not turned into a space, in
    // English too, so the words around it count as one.
    raw.replace(['\n', '\r'], "").trim().to_string()
}

/// Whether `text` is a Japanese sentence (FR-2): it holds at least one hiragana, katakana
/// or CJK ideograph. Anything else, the empty string included, is English.
fn is_japanese(text: &str) -> bool {
    // Spec choice: "hiragana, katakana" are the Unicode blocks (plus half-width katakana),
    // "CJK ideograph" the unified, extension and compatibility ideograph blocks.
    text.chars().any(|c| {
        matches!(c,
            '\u{3040}'..='\u{30FF}'
            | '\u{FF66}'..='\u{FF9F}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{323AF}')
    })
}

/// The finding message for the sentence `text` (already passed through [`sentence_text`]),
/// or `None` when it is within its limit. A Japanese sentence is measured in characters
/// against `max_chars` (FR-3), an English one in whitespace-separated words against
/// `max_words` (FR-5); only a count strictly over the limit is reported.
fn too_long(text: &str, max_chars: usize, max_words: usize) -> Option<String> {
    let (count, unit, max) = if is_japanese(text) {
        (text.chars().count(), "chars", max_chars)
    } else {
        (text.split_whitespace().count(), "words", max_words)
    };
    (count > max).then(|| format!("sentence too long ({count} {unit} > {max})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OptionKind, RuleConfig};
    use crate::document::Document;
    use crate::finding::Severity;

    /// Runs the rule on `markdown` with `options` set over the defaults and returns each
    /// finding as (line, column, severity, message).
    fn check(markdown: &str, options: &[(&str, i64)]) -> Vec<(usize, usize, Severity, String)> {
        let mut config = RuleConfig::defaults(&SentenceLint);
        for &(name, value) in options {
            config
                .values
                .insert(name.to_string(), toml::Value::Integer(value));
        }
        SentenceLint
            .check(&Document::new(0, "a.md", markdown), &config)
            .into_iter()
            .map(|f| (f.line, f.column, f.severity, f.message))
            .collect()
    }

    fn warning(line: usize, column: usize, message: &str) -> (usize, usize, Severity, String) {
        (line, column, Severity::Warning, message.to_string())
    }

    // --- sentence_text (FR-1) ---

    #[test]
    fn fr_1_sentence_text_removes_line_breaks() {
        assert_eq!(sentence_text("ああ\nいい。"), "ああいい。");
    }

    #[test]
    fn fr_1_sentence_text_trims_whitespace_and_keeps_terminal_punctuation() {
        assert_eq!(sentence_text("  This is it.  "), "This is it.");
        assert_eq!(sentence_text("\n"), "");
        assert_eq!(sentence_text(""), "");
    }

    #[test]
    fn fr_1_sentence_text_removes_english_line_breaks_too() {
        // Spec choice (most literal reading of FR-1): a line break is removed, not replaced
        // by a space, in English as well, so the words around it join.
        assert_eq!(sentence_text("one two\nthree."), "one twothree.");
    }

    // --- is_japanese (FR-2) ---

    #[test]
    fn fr_2_hiragana_katakana_and_ideographs_are_japanese() {
        assert!(is_japanese("あ"));
        assert!(is_japanese("ア"));
        assert!(is_japanese("漢"));
        assert!(is_japanese("Rust は速い。"));
    }

    #[test]
    fn fr_2_everything_else_is_english() {
        assert!(!is_japanese("Hello, world."));
        assert!(!is_japanese(""));
        assert!(!is_japanese("123 !?"));
        // Spec choice: `。` is punctuation, not a hiragana, katakana or ideograph.
        assert!(!is_japanese("Hello。"));
    }

    // --- too_long (FR-3, FR-5) ---

    #[test]
    fn fr_3_japanese_over_max_chars_is_reported_in_chars() {
        assert_eq!(
            too_long("あいうえ。", 4, 30),
            Some("sentence too long (5 chars > 4)".to_string())
        );
    }

    #[test]
    fn fr_3_japanese_at_max_chars_is_not_reported() {
        assert_eq!(too_long("あいうえ。", 5, 30), None);
    }

    #[test]
    fn fr_3_japanese_ignores_max_words() {
        assert_eq!(too_long("あ い う え", 100, 1), None);
    }

    #[test]
    fn fr_5_english_over_max_words_is_reported_in_words() {
        assert_eq!(
            too_long("This one is long.", 100, 3),
            Some("sentence too long (4 words > 3)".to_string())
        );
    }

    #[test]
    fn fr_5_english_at_max_words_is_not_reported() {
        assert_eq!(too_long("This one is long.", 100, 4), None);
    }

    #[test]
    fn fr_5_english_ignores_max_chars_and_counts_runs_of_non_whitespace() {
        assert_eq!(too_long("a  b\tc", 1, 3), None);
        assert_eq!(
            too_long("a  b\tc", 1, 2),
            Some("sentence too long (3 words > 2)".to_string())
        );
    }

    #[test]
    fn fr_5_empty_text_is_not_reported() {
        assert_eq!(too_long("", 0, 0), None);
    }

    // --- options (FR-4, FR-6) ---

    #[test]
    fn fr_4_fr_6_options_and_defaults() {
        let options: Vec<_> = SentenceLint
            .options()
            .iter()
            .map(|spec| (spec.name, spec.kind, spec.default))
            .collect();
        assert_eq!(
            options,
            [
                ("max_chars", OptionKind::Integer, "100"),
                ("max_words", OptionKind::Integer, "30"),
            ]
        );
    }

    // --- check ---

    #[test]
    fn check_empty_and_whitespace_only_input_report_nothing() {
        assert_eq!(check("", &[]), []);
        assert_eq!(check(" \n\n\t\n", &[]), []);
    }

    #[test]
    fn fr_3_check_reports_long_japanese_sentence_without_trailing_newline() {
        let text = format!("{}。", "あ".repeat(100));
        assert_eq!(
            check(&text, &[]),
            [warning(1, 1, "sentence too long (101 chars > 100)")]
        );
    }

    #[test]
    fn fr_3_check_default_limit_allows_100_chars() {
        let text = format!("{}。\n", "あ".repeat(99));
        assert_eq!(check(&text, &[]), []);
    }

    #[test]
    fn fr_1_check_joins_crlf_wrapped_lines() {
        let text = format!("{}\r\n{}。\r\n", "あ".repeat(60), "い".repeat(40));
        assert_eq!(
            check(&text, &[]),
            [warning(1, 1, "sentence too long (101 chars > 100)")]
        );
    }

    #[test]
    fn fr_1_check_keeps_link_text_and_drops_destination_and_code_span() {
        let options = [("max_chars", 8)];
        assert_eq!(
            check(
                "詳細は[こちら](https://example.com/a/b/c)です。\n",
                &options
            ),
            [warning(1, 1, "sentence too long (9 chars > 8)")]
        );
        assert_eq!(check("値は`abcdefghijklmnop`です。\n", &options), []);
    }

    #[test]
    fn fr_1_check_removes_emphasis_markup() {
        assert_eq!(check("**あい**う。\n", &[("max_chars", 4)]), []);
        assert_eq!(
            check("**あい**う。\n", &[("max_chars", 3)]),
            // Column 3: markup is not prose, so the sentence starts at `あ` (C-31, as AC-7).
            [warning(1, 3, "sentence too long (4 chars > 3)")]
        );
    }

    #[test]
    fn fr_1_check_ignores_code_blocks() {
        let fenced = format!("```\n{}\n```\n", "あ".repeat(200));
        assert_eq!(check(&fenced, &[]), []);
        let indented = format!("    {}\n", "word ".repeat(40));
        assert_eq!(check(&indented, &[]), []);
    }

    #[test]
    fn fr_3_check_measures_each_sentence_and_positions_the_second() {
        // Line 2, column 4: the first non-whitespace character of the second sentence.
        assert_eq!(
            check("# T\nあい。うえおか。\n", &[("max_chars", 4)]),
            [warning(2, 4, "sentence too long (5 chars > 4)")]
        );
    }

    #[test]
    fn fr_3_check_measures_headings_and_list_items() {
        assert_eq!(
            check("# あいうえ\n\n- かきくけ\n", &[("max_chars", 3)]),
            [
                warning(1, 3, "sentence too long (4 chars > 3)"),
                warning(3, 3, "sentence too long (4 chars > 3)"),
            ]
        );
    }

    #[test]
    fn fr_5_check_reports_long_english_sentence() {
        let text = format!("{}end.\n", "word ".repeat(30));
        assert_eq!(
            check(&text, &[]),
            [warning(1, 1, "sentence too long (31 words > 30)")]
        );
    }

    #[test]
    fn fr_5_check_default_limit_allows_30_words() {
        let text = format!("{}end.\n", "word ".repeat(29));
        assert_eq!(check(&text, &[]), []);
    }

    #[test]
    fn fr_6_check_uses_max_words_and_positions_the_second_sentence() {
        assert_eq!(
            check("Short. This one is long.\n", &[("max_words", 3)]),
            [warning(1, 8, "sentence too long (4 words > 3)")]
        );
    }

    #[test]
    fn fr_2_check_classifies_each_sentence_on_its_own() {
        // English sentence (2 words > 1), then a Japanese one (3 chars <= 100).
        assert_eq!(
            check("Too long. あい。\n", &[("max_words", 1)]),
            [warning(1, 1, "sentence too long (2 words > 1)")]
        );
    }
}
