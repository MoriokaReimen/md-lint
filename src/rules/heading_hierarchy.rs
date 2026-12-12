//! Rule `heading-hierarchy` (spec: `specs/heading-hierarchy/requirement.md`).

use super::Rule;
use crate::config::RuleConfig;
use crate::document::{Document, Heading};
use crate::finding::{Finding, Severity};

/// The `heading-hierarchy` rule: reports headings that break the heading tree.
pub struct HeadingHierarchy;

impl Rule for HeadingHierarchy {
    fn id(&self) -> &'static str {
        "heading-hierarchy"
    }

    fn check(&self, doc: &Document, _config: &RuleConfig) -> Vec<Finding> {
        findings(doc)
    }
}

/// Returns the findings of the rule for `doc`: skipped heading levels (FR-1, FR-2),
/// level-1 headings after the first (FR-3) and empty ATX headings (FR-4). Every finding
/// is at its heading's first line, column 1, with an empty rule ID. The order of the
/// returned findings is not specified; the runner sorts them (contract C-17).
fn findings(doc: &Document) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut previous = None;
    let mut first_h1 = None;
    for heading in &doc.headings {
        // Literal FR-1: "previous heading" is the one just before, reported or not.
        if let Some(level) = previous.filter(|&level| heading.level > level + 1) {
            let message = format!("heading level skipped ({level} -> {})", heading.level);
            found.push(doc.finding(heading.line, 1, Severity::Error, message));
        }
        previous = Some(heading.level);
        if let Some(first) = first_h1.filter(|_| heading.level == 1) {
            let message = format!("multiple level-1 headings (first at line {first})");
            found.push(doc.finding(heading.line, 1, Severity::Warning, message));
        } else if heading.level == 1 {
            first_h1 = Some(heading.line);
        }
        if is_empty_atx(doc, heading) {
            found.push(doc.finding(heading.line, 1, Severity::Error, "empty heading"));
        }
    }
    found
}

/// Whether `heading` is an ATX heading with nothing left in its source once the opening
/// and closing `#` markers and the surrounding whitespace are removed (FR-4).
fn is_empty_atx(doc: &Document, heading: &Heading) -> bool {
    // Literal FR-4: judged on the source text, so a heading holding only an image or inline HTML is not empty.
    let source = doc.text[heading.range.clone()].trim();
    // After the opening markers, an empty heading leaves nothing or only the closing `#` run.
    !heading.setext
        && source
            .trim_start_matches('#')
            .trim()
            .bytes()
            .all(|b| b == b'#')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Severity::{Error, Warning};

    /// Findings of `text` as `(line, column, severity, message)`, sorted like contract C-17.
    fn check(text: &str) -> Vec<(usize, usize, Severity, String)> {
        let mut found: Vec<_> = findings(&Document::new(0, "a.md", text))
            .into_iter()
            .map(|f| (f.line, f.column, f.severity, f.message))
            .collect();
        found.sort_by(|a, b| (a.0, a.1, &a.3).cmp(&(b.0, b.1, &b.3)));
        found
    }

    fn skipped(line: usize, from: u8, to: u8) -> (usize, usize, Severity, String) {
        let message = format!("heading level skipped ({from} -> {to})");
        (line, 1, Error, message)
    }

    fn multiple(line: usize, first: usize) -> (usize, usize, Severity, String) {
        let message = format!("multiple level-1 headings (first at line {first})");
        (line, 1, Warning, message)
    }

    fn empty(line: usize) -> (usize, usize, Severity, String) {
        (line, 1, Error, "empty heading".to_string())
    }

    #[test]
    fn no_headings_no_findings() {
        for text in ["", "\n", "  \n\t\n", "just text\n"] {
            assert_eq!(check(text), [], "{text:?}");
        }
    }

    #[test]
    fn findings_leave_rule_id_and_path_to_the_document() {
        let found = findings(&Document::new(3, "docs/b.md", "# A\n### B\n"));
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].file, found[0].path.as_str(), found[0].rule),
            (3, "docs/b.md", "")
        );
    }

    #[test]
    fn fr_1_reports_skipped_level() {
        assert_eq!(check("# A\n### B\n"), [skipped(2, 1, 3)]);
    }

    #[test]
    fn fr_1_step_down_and_same_level_are_fine() {
        assert_eq!(check("# A\n## B\n### C\n## D\n## E\n### F\n"), []);
    }

    #[test]
    fn fr_1_compares_with_previous_heading_not_parent() {
        assert_eq!(
            check("# A\n## B\n### C\n## D\n#### E\n"),
            [skipped(5, 2, 4)]
        );
    }

    #[test]
    fn fr_1_heading_after_a_skip_is_compared_with_the_skipping_heading() {
        // Literal FR-1: "previous heading" is the one just before, reported or not.
        assert_eq!(check("# A\n### B\n#### C\n"), [skipped(2, 1, 3)]);
        assert_eq!(
            check("# A\n### B\n###### C\n"),
            [skipped(2, 1, 3), skipped(3, 3, 6)]
        );
    }

    #[test]
    fn fr_1_setext_previous_heading() {
        assert_eq!(check("A\n===\n\n### B\n"), [skipped(4, 1, 3)]);
        assert_eq!(check("# A\n\nB\n---\n\n#### C\n"), [skipped(6, 2, 4)]);
    }

    #[test]
    fn fr_1_no_trailing_newline() {
        assert_eq!(check("# A\n### B"), [skipped(2, 1, 3)]);
    }

    #[test]
    fn fr_1_crlf() {
        assert_eq!(check("# A\r\n\r\n### B\r\n"), [skipped(3, 1, 3)]);
    }

    #[test]
    fn fr_1_line_counts_frontmatter() {
        assert_eq!(
            check("---\ntitle: T\n---\n# A\n### B\n"),
            [skipped(5, 1, 3)]
        );
    }

    #[test]
    fn fr_1_indented_heading_is_reported_at_column_1() {
        // Literal FR-1: "at the heading's line, column 1", even when the `#` is indented.
        assert_eq!(check("# A\n   ### B\n"), [skipped(2, 1, 3)]);
    }

    #[test]
    fn fr_1_japanese_headings() {
        assert_eq!(check("# 概要\n### 詳細\n"), [skipped(2, 1, 3)]);
    }

    #[test]
    fn fr_2_first_heading_is_never_a_skip() {
        assert_eq!(check("### A\n#### B\n"), []);
        assert_eq!(check("###### A\n"), []);
        assert_eq!(check("text\n\n#### A\n"), []);
    }

    #[test]
    fn fr_3_reports_every_later_level_1_heading() {
        assert_eq!(
            check("# A\n\nB\n===\n\n# C\n"),
            [multiple(3, 1), multiple(6, 1)]
        );
    }

    #[test]
    fn fr_3_first_level_1_need_not_be_the_first_heading() {
        assert_eq!(check("## A\n# B\n## C\n# D\n"), [multiple(4, 2)]);
    }

    #[test]
    fn fr_3_setext_first_level_1_and_level_2_setext_not_counted() {
        assert_eq!(check("A\n===\n\nB\n---\n\n# C\n"), [multiple(7, 1)]);
    }

    #[test]
    fn fr_3_first_line_counts_frontmatter() {
        assert_eq!(check("+++\nt = 1\n+++\n# A\n# B\n"), [multiple(5, 4)]);
    }

    #[test]
    fn fr_3_single_level_1_is_fine() {
        assert_eq!(check("# A\n## B\n## C\n"), []);
    }

    #[test]
    fn fr_4_reports_empty_atx_headings() {
        assert_eq!(check("# A\n##\n## ##\n"), [empty(2), empty(3)]);
    }

    #[test]
    fn fr_4_whitespace_only_and_no_trailing_newline() {
        assert_eq!(check("# A\n##   \t\n"), [empty(2)]);
        assert_eq!(check("# A\n##"), [empty(2)]);
        assert_eq!(check("#"), [empty(1)]);
    }

    #[test]
    fn fr_4_crlf() {
        assert_eq!(check("# A\r\n##\r\n## ##\r\n"), [empty(2), empty(3)]);
    }

    #[test]
    fn fr_4_heading_with_text_is_not_empty() {
        assert_eq!(check("# A\n## B ##\n## `c`\n## #\\#\n"), []);
    }

    #[test]
    fn fr_4_empty_heading_still_takes_part_in_fr_1_and_fr_3() {
        // Literal reading: FR-1, FR-3 and FR-4 are independent, so one heading can get several findings.
        assert_eq!(check("# A\n###\n"), [empty(2), skipped(2, 1, 3)]);
        assert_eq!(check("# A\n#\n"), [empty(2), multiple(2, 1)]);
        assert_eq!(check("# A\n##\n#### B\n"), [empty(2), skipped(3, 2, 4)]);
    }

    #[test]
    fn fr_5_fenced_code_block_lines_are_not_headings() {
        assert_eq!(check("# A\n```\n### B\n# C\n```\n"), []);
        assert_eq!(check("# A\n~~~md\n##\n# C\n~~~\n"), []);
    }

    #[test]
    fn fr_5_indented_code_block_lines_are_not_headings() {
        assert_eq!(check("# A\n\n    ### B\n    # C\n"), []);
    }

    #[test]
    fn fr_5_html_block_lines_are_not_headings() {
        assert_eq!(check("# A\n\n<div>\n### B\n# C\n</div>\n"), []);
    }

    #[test]
    fn fr_5_code_block_does_not_reset_previous_level() {
        assert_eq!(check("# A\n```\n## B\n```\n### C\n"), [skipped(5, 1, 3)]);
    }
}
