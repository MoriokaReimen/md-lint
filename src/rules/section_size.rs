//! Rule `section-size` (spec: `specs/section-size/requirement.md`).

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `section-size` rule: reports a section whose body has more estimated tokens than
/// `max_tokens` (FR-2) or fewer non-blank lines than `min_lines` (FR-4).
pub struct SectionSize;

impl Rule for SectionSize {
    fn id(&self) -> &'static str {
        "section-size"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[
            OptionSpec {
                name: "max_tokens",
                kind: OptionKind::Integer,
                default: "1000",
            },
            OptionSpec {
                name: "min_lines",
                kind: OptionKind::Integer,
                default: "3",
            },
        ]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let (max_tokens, min_lines) = (config.limit("max_tokens"), config.limit("min_lines"));
        (0..doc.headings.len())
            .filter_map(|index| section_finding(doc, index, max_tokens, min_lines))
            .collect()
    }
}

/// The finding for the `index`-th heading's section, if any. A section reported as too
/// long is not also reported as too short (AC-1, AC-2).
fn section_finding(
    doc: &Document,
    index: usize,
    max_tokens: usize,
    min_lines: usize,
) -> Option<Finding> {
    let heading = &doc.headings[index];
    let (start, end) = doc.section_body(index);
    let lines: Vec<&str> = (start..=end).map(|line| doc.line(line)).collect();
    let body = lines.join("\n");
    let tokens = estimate_tokens(&body);
    let count = non_blank_lines(&body);
    let next = doc.headings.get(index + 1);
    let intro = next.is_some_and(|next| next.level > heading.level); // FR-5
    let message = if tokens > max_tokens {
        format!("section too long ({tokens} tokens > {max_tokens})")
    } else if count >= 1 && count < min_lines && !intro {
        format!("section too short ({count} lines < {min_lines})")
    } else {
        return None;
    };
    Some(doc.finding(heading.line, 1, Severity::Warning, message))
}

/// The estimated token count of a section body (FR-1): `ceil(A / 4) + N`, where `A` is the
/// number of ASCII characters and `N` the number of non-ASCII characters of `body`.
/// Line breaks (`\n` and the `\r` of a CRLF ending, contract C-9) are not counted; every
/// other character is, spaces and code block lines included. `A` is summed over the whole
/// body before rounding up, not per line.
fn estimate_tokens(body: &str) -> usize {
    let chars = || body.lines().flat_map(str::chars);
    let ascii = chars().filter(char::is_ascii).count();
    ascii.div_ceil(4) + chars().filter(|c| !c.is_ascii()).count()
}

/// The number of non-blank lines of a section body (FR-4). A line that is empty or holds
/// only whitespace is blank. Lines end with LF or CRLF; a missing final line break still
/// ends a line.
fn non_blank_lines(body: &str) -> usize {
    body.lines().filter(|line| !line.trim().is_empty()).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OptionKind, OptionSpec, RuleConfig};
    use crate::document::Document;

    /// Lints `text` as `a.md` with the given options and returns each finding as its
    /// output line (the rule ID is empty before the runner sets it).
    fn lint_with(text: &str, max_tokens: i64, min_lines: i64) -> Vec<String> {
        let mut config = RuleConfig::defaults(&SectionSize);
        for (name, value) in [("max_tokens", max_tokens), ("min_lines", min_lines)] {
            config
                .values
                .insert(name.to_string(), toml::Value::Integer(value));
        }
        let doc = Document::new(0, "a.md", text);
        let findings = SectionSize.check(&doc, &config);
        findings.iter().map(ToString::to_string).collect()
    }

    /// Lints `text` with the spec defaults (`max_tokens = 1000`, `min_lines = 3`).
    fn lint(text: &str) -> Vec<String> {
        let doc = Document::new(0, "a.md", text);
        let findings = SectionSize.check(&doc, &RuleConfig::defaults(&SectionSize));
        findings.iter().map(ToString::to_string).collect()
    }

    fn long(line: usize, tokens: usize, max: usize) -> String {
        format!("a.md:{line}:1: warning: section too long ({tokens} tokens > {max}) []")
    }

    fn short(line: usize, lines: usize, min: usize) -> String {
        format!("a.md:{line}:1: warning: section too short ({lines} lines < {min}) []")
    }

    const NONE: [&str; 0] = [];

    // --- FR-1: estimate_tokens ---

    #[test]
    fn fr_1_empty_body_has_no_tokens() {
        assert_eq!(estimate_tokens(""), 0);
    }

    #[test]
    fn fr_1_ascii_is_a_quarter_rounded_up() {
        assert_eq!(estimate_tokens("a"), 1);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
        assert_eq!(estimate_tokens(&"x".repeat(4004)), 1001);
    }

    #[test]
    fn fr_1_non_ascii_counts_one_each() {
        assert_eq!(estimate_tokens("あ"), 1);
        assert_eq!(estimate_tokens(&"あ".repeat(1001)), 1001);
    }

    #[test]
    fn fr_1_mixed_adds_both_parts() {
        // 5 ASCII -> 2, plus 2 non-ASCII.
        assert_eq!(estimate_tokens("abcdeあい"), 4);
    }

    #[test]
    fn fr_1_line_breaks_are_excluded() {
        assert_eq!(estimate_tokens("ab\ncd\n"), 1);
        assert_eq!(estimate_tokens("ab\n\n\ncd"), 1);
    }

    #[test]
    fn fr_1_crlf_line_breaks_are_excluded() {
        assert_eq!(estimate_tokens("ab\r\ncd\r\n"), 1);
    }

    #[test]
    fn fr_1_ascii_is_rounded_once_for_the_whole_body() {
        // 3 lines of 1 character: ceil(3 / 4) = 1, not 3.
        assert_eq!(estimate_tokens("a\nb\nc\n"), 1);
    }

    #[test]
    fn fr_1_spaces_count_as_ascii() {
        assert_eq!(estimate_tokens("a b c"), 2);
    }

    // --- FR-4: non_blank_lines ---

    #[test]
    fn fr_4_non_blank_lines_of_empty_body_is_zero() {
        assert_eq!(non_blank_lines(""), 0);
        assert_eq!(non_blank_lines("\n\n"), 0);
    }

    #[test]
    fn fr_4_non_blank_lines_skips_blank_lines() {
        assert_eq!(non_blank_lines("line one\n\nline two\n"), 2);
    }

    #[test]
    fn fr_4_non_blank_lines_treats_whitespace_only_as_blank() {
        assert_eq!(non_blank_lines("  \n\t\na\n"), 1);
    }

    #[test]
    fn fr_4_non_blank_lines_without_trailing_newline() {
        assert_eq!(non_blank_lines("a\nb"), 2);
    }

    #[test]
    fn fr_4_non_blank_lines_with_crlf() {
        assert_eq!(non_blank_lines("a\r\n\r\nb\r\n"), 2);
    }

    // --- FR-3, FR-6: options ---

    #[test]
    fn fr_3_fr_6_options_and_defaults() {
        let expected = [
            OptionSpec {
                name: "max_tokens",
                kind: OptionKind::Integer,
                default: "1000",
            },
            OptionSpec {
                name: "min_lines",
                kind: OptionKind::Integer,
                default: "3",
            },
        ];
        assert_eq!(SectionSize.options(), expected);
    }

    // --- FR-2: too long ---

    #[test]
    fn fr_2_reports_body_over_default_limit() {
        let text = format!("# A\n{}\nb\nc\n", "x".repeat(4000));
        // 4002 ASCII characters -> 1001 tokens.
        assert_eq!(lint(&text), [long(1, 1001, 1000)]);
    }

    #[test]
    fn fr_2_body_equal_to_limit_is_not_reported() {
        let text = format!("# A\n{}\nb\nc\n", "x".repeat(3998));
        assert_eq!(lint(&text), NONE);
    }

    #[test]
    fn fr_2_reports_at_the_heading_line_of_a_later_section() {
        let text = "# A\n1\n2\n3\n## B\nabcdefghi\nb\nc\n";
        // B: 11 characters -> 3 tokens.
        assert_eq!(lint_with(text, 2, 3), [long(5, 3, 2)]);
    }

    #[test]
    fn fr_2_too_long_section_is_not_also_reported_too_short() {
        // AC-1 and AC-2 expect only the "too long" finding for a one-line body.
        assert_eq!(lint_with("# A\nabcdefghijkl\n", 2, 3), [long(1, 3, 2)]);
    }

    #[test]
    fn fr_2_section_before_a_deeper_heading_can_be_too_long() {
        // FR-5 exempts only the FR-4 finding.
        let text = "# A\nabcdefghijkl\n## B\n1\n2\n3\n";
        assert_eq!(lint_with(text, 2, 3), [long(1, 3, 2)]);
    }

    #[test]
    fn fr_1_code_block_lines_count() {
        // 3 + 20 + 3 + 4 = 30 characters -> 8 tokens.
        let text = "# A\n```\nxxxxxxxxxxxxxxxxxxxx\n```\ntext\n";
        assert_eq!(lint_with(text, 5, 3), [long(1, 8, 5)]);
    }

    #[test]
    fn fr_1_crlf_carriage_returns_are_not_counted() {
        // 6 characters -> 2 tokens; counting the CRs would give 3.
        assert_eq!(
            lint_with("# A\r\nabcd\r\nb\r\nc\r\n", 1, 3),
            [long(1, 2, 1)]
        );
    }

    #[test]
    fn fr_3_max_tokens_sets_the_limit() {
        assert_eq!(lint_with("# A\nabc\ndef\ngh\n", 2, 3), NONE);
        assert_eq!(lint_with("# A\nabc\ndef\nghi\n", 2, 3), [long(1, 3, 2)]);
    }

    // --- FR-4: too short ---

    #[test]
    fn fr_4_reports_fewer_non_blank_lines_than_min_lines() {
        let text = "# A\nline one\n\nline two\n# B\n1\n2\n3\n";
        assert_eq!(lint(text), [short(1, 2, 3)]);
    }

    #[test]
    fn fr_4_empty_body_is_not_reported() {
        assert_eq!(lint("# A\n# B\n1\n2\n3\n"), NONE);
        assert_eq!(lint("# A\n"), NONE);
        assert_eq!(lint("# A"), NONE);
    }

    #[test]
    fn fr_4_blank_only_body_is_not_reported() {
        assert_eq!(lint("# A\n\n  \n\n"), NONE);
    }

    #[test]
    fn fr_4_last_section_without_trailing_newline() {
        assert_eq!(lint("# A\none"), [short(1, 1, 3)]);
    }

    #[test]
    fn fr_4_crlf_blank_lines_are_blank() {
        assert_eq!(lint("# A\r\none\r\n\r\ntwo\r\n"), [short(1, 2, 3)]);
    }

    #[test]
    fn fr_4_every_short_section_is_reported() {
        assert_eq!(
            lint("# A\none\n# B\ntwo\n"),
            [short(1, 1, 3), short(3, 1, 3)]
        );
    }

    #[test]
    fn fr_4_line_counts_frontmatter() {
        assert_eq!(lint("---\ntitle: x\n---\n# A\none\n"), [short(4, 1, 3)]);
    }

    #[test]
    fn fr_4_setext_underline_is_not_part_of_the_body() {
        assert_eq!(lint("A\n=\none\n"), [short(1, 1, 3)]);
    }

    #[test]
    fn fr_4_heading_like_line_in_code_block_does_not_split_the_section() {
        // "# not a heading" is code: A has 4 body lines, and no section starts at line 3.
        assert_eq!(lint("# A\n```\n# not a heading\n```\nx\n"), NONE);
    }

    #[test]
    fn fr_6_min_lines_sets_the_limit() {
        assert_eq!(lint_with("# A\n1\n2\n3\n4\n", 1000, 5), [short(1, 4, 5)]);
        assert_eq!(lint_with("# A\n1\n2\n3\n4\n5\n", 1000, 5), NONE);
        assert_eq!(lint_with("# A\nonly\n", 1000, 1), NONE);
    }

    // --- FR-5: introduction to subsections ---

    #[test]
    fn fr_5_short_section_before_deeper_heading_is_not_reported() {
        assert_eq!(lint("# A\nintro\n## B\n1\n2\n3\n"), NONE);
        assert_eq!(lint("# A\nintro\n### B\n1\n2\n3\n"), NONE);
    }

    #[test]
    fn fr_5_short_section_before_same_level_heading_is_reported() {
        assert_eq!(lint("# A\nintro\n# B\n1\n2\n3\n"), [short(1, 1, 3)]);
    }

    #[test]
    fn fr_5_short_section_before_shallower_heading_is_reported() {
        assert_eq!(lint("## A\nintro\n# B\n1\n2\n3\n"), [short(1, 1, 3)]);
    }

    // --- FR-7: text before the first heading ---

    #[test]
    fn fr_7_preamble_is_not_a_section() {
        assert_eq!(lint("preamble\n# A\n1\n2\n3\n"), NONE);
        assert_eq!(lint_with("abcdefghijkl\n# A\n1\n2\n3\n", 2, 3), NONE);
    }

    #[test]
    fn fr_7_document_without_headings_reports_nothing() {
        assert_eq!(lint(""), NONE);
        assert_eq!(lint("  \n\n"), NONE);
        assert_eq!(lint("just text\n"), NONE);
    }
}
