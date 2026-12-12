//! Rule `heading-content-alignment` (spec: `specs/heading-content-alignment/requirement.md`).

use pulldown_cmark::{Event, Tag, TagEnd};

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `heading-content-alignment` rule: reports headings with an empty body (FR-1) and
/// level-1 or level-2 sections with more than `max_paragraphs` paragraphs and no
/// subheadings (FR-3).
pub struct HeadingContentAlignment;

impl Rule for HeadingContentAlignment {
    fn id(&self) -> &'static str {
        "heading-content-alignment"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[OptionSpec {
            name: "max_paragraphs",
            kind: OptionKind::Integer,
            default: "5",
        }]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let max = config.limit("max_paragraphs");
        let mut findings = Vec::new();
        for (index, heading) in doc.headings.iter().enumerate() {
            let mut report =
                |message| findings.push(doc.finding(heading.line, 1, Severity::Warning, message));
            if is_empty_section(doc, index) {
                report(format!("empty section '{}'", heading.text));
            }
            let count = paragraph_count(doc, index);
            if heading.level <= 2 && count > max && !has_subheadings(doc, index) {
                report(format!("section has {count} paragraphs but no subheadings"));
            }
        }
        findings
    }
}

/// Whether the body (contract C-32) of the `index`-th heading of `doc` has no non-blank
/// line and the next heading, if any, is not of a deeper level (FR-1). A line of only
/// whitespace is blank.
fn is_empty_section(doc: &Document, index: usize) -> bool {
    // Spec choice: "directly followed" = the next heading, with only blank lines between.
    let deeper_next = has_subheadings(doc, index);
    let (start, end) = doc.section_body(index);
    !deeper_next && (start..=end).all(|line| doc.line(line).trim().is_empty())
}

/// Whether a heading of a deeper level appears after the `index`-th heading of `doc` and
/// before the next heading of the same or a lower level (FR-2).
fn has_subheadings(doc: &Document, index: usize) -> bool {
    // The first later heading is either deeper (a subheading) or ends the section.
    let level = doc.headings[index].level;
    (doc.headings.get(index + 1)).is_some_and(|next| next.level > level)
}

/// The number of paragraphs in the body (contract C-32) of the `index`-th heading of `doc`
/// that are not inside a list or block quote (FR-3).
fn paragraph_count(doc: &Document, index: usize) -> usize {
    let start = doc.headings[index].range.end;
    let end = (doc.headings.get(index + 1)).map_or(doc.text.len(), |next| next.range.start);
    let mut depth = 0usize; // open lists and block quotes
    let mut count = 0;
    for (event, range) in &doc.events {
        // Depth follows every event: a list or block quote may open before the heading.
        match event {
            Event::Start(Tag::List(_) | Tag::BlockQuote(_)) => depth += 1,
            Event::End(TagEnd::List(_) | TagEnd::BlockQuote(_)) => depth -= 1,
            Event::Start(Tag::Paragraph) if depth == 0 && (start..end).contains(&range.start) => {
                count += 1;
            }
            _ => {}
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OptionKind, OptionSpec, RuleConfig};
    use crate::finding::Severity;

    const SIX: &str = "p1\n\np2\n\np3\n\np4\n\np5\n\np6\n";

    fn doc(text: &str) -> Document {
        Document::new(0, "a.md", text)
    }

    /// Runs the rule with `max_paragraphs = max`; returns `(line, column, message)` per finding.
    fn check(text: &str, max: i64) -> Vec<(usize, usize, String)> {
        let mut config = RuleConfig::defaults(&HeadingContentAlignment);
        config
            .values
            .insert("max_paragraphs".to_string(), toml::Value::Integer(max));
        let mut findings = HeadingContentAlignment.check(&doc(text), &config);
        crate::finding::sort(&mut findings);
        findings
            .into_iter()
            .map(|f| {
                assert_eq!(f.severity, Severity::Warning);
                (f.line, f.column, f.message)
            })
            .collect()
    }

    fn empty(line: usize, text: &str) -> (usize, usize, String) {
        (line, 1, format!("empty section '{text}'"))
    }

    fn long(line: usize, count: usize) -> (usize, usize, String) {
        (
            line,
            1,
            format!("section has {count} paragraphs but no subheadings"),
        )
    }

    // FR-1: is_empty_section

    #[test]
    fn fr_1_blank_body_before_same_level_heading_is_empty() {
        let d = doc("# A\n## B\n\n## C\ntext\n");
        assert!(is_empty_section(&d, 1));
        assert!(!is_empty_section(&d, 2));
    }

    #[test]
    fn fr_1_heading_directly_followed_by_deeper_heading_is_not_empty() {
        let d = doc("# A\n## B\ntext\n");
        assert!(!is_empty_section(&d, 0));
    }

    #[test]
    fn fr_1_blank_lines_before_deeper_heading_are_not_empty() {
        // Literal reading: "directly followed" = the next heading, with only blank lines between.
        let d = doc("# A\n\n\n## B\ntext\n");
        assert!(!is_empty_section(&d, 0));
    }

    #[test]
    fn fr_1_blank_body_before_lower_level_heading_is_empty() {
        let d = doc("## A\n# B\ntext\n");
        assert!(is_empty_section(&d, 0));
    }

    #[test]
    fn fr_1_last_heading_without_body_is_empty() {
        assert!(is_empty_section(&doc("# A\ntext\n## B\n"), 1));
        assert!(is_empty_section(&doc("# A"), 0));
        assert!(is_empty_section(&doc("# A\n\n\n"), 0));
    }

    #[test]
    fn fr_1_whitespace_only_and_crlf_lines_are_blank() {
        assert!(is_empty_section(&doc("# A\n  \n\t\n"), 0));
        assert!(is_empty_section(
            &doc("# A\r\n## B\r\n\r\n## C\r\ntext\r\n"),
            1
        ));
        assert!(!is_empty_section(&doc("# A\r\ntext\r\n"), 0));
    }

    #[test]
    fn fr_1_non_prose_body_is_not_empty() {
        assert!(!is_empty_section(&doc("# A\n```\ncode\n```\n"), 0));
        assert!(!is_empty_section(&doc("# A\n<!-- note -->\n"), 0));
        assert!(!is_empty_section(&doc("# A\n- item\n"), 0));
    }

    #[test]
    fn fr_1_setext_underline_is_not_body() {
        assert!(is_empty_section(&doc("A\n===\n"), 0));
        assert!(!is_empty_section(&doc("A\n===\ntext\n"), 0));
    }

    // FR-2: has_subheadings

    #[test]
    fn fr_2_deeper_heading_before_next_same_level_is_a_subheading() {
        let d = doc("# A\ntext\n## B\nx\n# C\ny\n");
        assert!(has_subheadings(&d, 0));
        assert!(!has_subheadings(&d, 1));
        assert!(!has_subheadings(&d, 2));
    }

    #[test]
    fn fr_2_skipped_level_counts_as_subheading() {
        assert!(has_subheadings(&doc("# A\nintro\n### B\nx\n"), 0));
    }

    #[test]
    fn fr_2_deeper_heading_after_same_or_lower_level_does_not_count() {
        let d = doc("## A\nx\n## B\ny\n### C\nz\n");
        assert!(!has_subheadings(&d, 0));
        assert!(has_subheadings(&d, 1));
        assert!(!has_subheadings(&doc("## A\nx\n# B\ny\n### C\nz\n"), 0));
    }

    #[test]
    fn fr_2_heading_like_line_in_code_block_is_not_a_subheading() {
        assert!(!has_subheadings(&doc("# A\n```\n## B\n```\n"), 0));
    }

    // FR-3: paragraph_count

    #[test]
    fn fr_3_counts_paragraphs_of_the_body() {
        assert_eq!(paragraph_count(&doc(&format!("# A\n\n{SIX}")), 0), 6);
        assert_eq!(paragraph_count(&doc("# A\n"), 0), 0);
        assert_eq!(paragraph_count(&doc("# A\n\np1\n\np2"), 0), 2);
        assert_eq!(paragraph_count(&doc("# A\r\n\r\np1\r\n\r\np2\r\n"), 0), 2);
    }

    #[test]
    fn fr_3_soft_wrapped_lines_are_one_paragraph() {
        assert_eq!(paragraph_count(&doc("# A\nl1\nl2\nl3\n"), 0), 1);
    }

    #[test]
    fn fr_3_stops_at_the_next_heading() {
        let d = doc("# A\n\np1\n\n# B\n\np2\n\np3\n");
        assert_eq!(paragraph_count(&d, 0), 1);
        assert_eq!(paragraph_count(&d, 1), 2);
    }

    #[test]
    fn fr_3_skips_paragraphs_in_lists_and_block_quotes() {
        let d = doc("# A\n\np1\n\n- a\n\n- b\n\n  nested\n\n> q1\n>\n> q2\n\n> - x\n\np2\n");
        assert_eq!(paragraph_count(&d, 0), 2);
    }

    #[test]
    fn fr_3_skips_code_blocks_that_look_like_paragraphs() {
        let d = doc(&format!("# A\n\np1\n\n```\n{SIX}```\n\n    i1\n\n    i2\n"));
        assert_eq!(paragraph_count(&d, 0), 1);
    }

    #[test]
    fn fr_3_heading_inside_block_quote_has_no_counted_paragraphs() {
        assert_eq!(paragraph_count(&doc("> # A\n>\n> p1\n>\n> p2\n"), 0), 0);
        assert_eq!(check("> # A\n>\n> p1\n>\n> p2\n", 1), []);
    }

    #[test]
    fn fr_3_heading_inside_list_item_skips_paragraphs_of_that_list() {
        let text = "# A\n\n- x\n\n  ## B\n\n  p1\n\np2\n\np3\n";
        assert_eq!(paragraph_count(&doc(text), 1), 2);
        assert_eq!(check(text, 1), [long(5, 2)]);
    }

    // check

    #[test]
    fn fr_1_check_reports_empty_sections() {
        assert_eq!(check("# A\n## B\n\n## C\ntext\n", 5), [empty(2, "B")]);
        assert_eq!(check("# A\ntext\n## B\n", 5), [empty(3, "B")]);
        assert_eq!(
            check("# A\n\n## B\n### C\n## D\n", 5),
            [empty(4, "C"), empty(5, "D")]
        );
    }

    #[test]
    fn fr_1_check_uses_plain_heading_text_and_file_lines() {
        assert_eq!(
            check("---\ntitle: x\n---\n# A\ntext\n## *B* `c`\n", 5),
            [empty(6, "B c")]
        );
    }

    #[test]
    fn fr_3_check_reports_more_than_max_paragraphs() {
        assert_eq!(check(&format!("# A\n\n{SIX}"), 5), [long(1, 6)]);
        assert_eq!(check(&format!("# A\n\n{SIX}"), 6), []);
        assert_eq!(check(&format!("# A\nx\n\n## B\n\n{SIX}"), 5), [long(4, 6)]);
        assert_eq!(check(&format!("## A\n\n{SIX}"), 5), [long(1, 6)]);
    }

    #[test]
    fn fr_3_check_ignores_sections_with_subheadings_and_deep_headings() {
        assert_eq!(check(&format!("# A\n\n{SIX}\n## B\nx\n"), 5), []);
        assert_eq!(check(&format!("# A\nintro\n### B\n\n{SIX}"), 5), []);
    }

    #[test]
    fn fr_4_check_applies_max_paragraphs() {
        assert_eq!(check("# A\n\np1\n\np2\n", 1), [long(1, 2)]);
        assert_eq!(check("# A\n\np1\n", 1), []);
    }

    #[test]
    fn check_reports_nothing_without_headings() {
        assert_eq!(check("", 0), []);
        assert_eq!(check(" \n\n", 0), []);
        assert_eq!(check(&format!("```\n# A\n```\n\n{SIX}"), 0), []);
    }

    #[test]
    fn fr_4_max_paragraphs_is_an_integer_option_defaulting_to_5() {
        assert_eq!(
            HeadingContentAlignment.options(),
            [OptionSpec {
                name: "max_paragraphs",
                kind: OptionKind::Integer,
                default: "5",
            }]
        );
        assert_eq!(
            RuleConfig::defaults(&HeadingContentAlignment).limit("max_paragraphs"),
            5
        );
    }
}
