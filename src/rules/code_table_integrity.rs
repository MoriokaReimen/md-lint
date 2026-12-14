//! Rule `code-table-integrity` (spec: `specs/code-table-integrity/requirement.md`).

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Tag};

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `code-table-integrity` rule: unclosed or language-less code fences, table rows whose
/// cell count differs from the header, and runs of empty table cells.
pub struct CodeTableIntegrity;

impl Rule for CodeTableIntegrity {
    fn id(&self) -> &'static str {
        "code-table-integrity"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[OptionSpec {
            name: "max_empty_run",
            kind: OptionKind::Integer,
            default: "1",
        }]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let mut findings = Vec::new();
        for (index, (event, range)) in doc.events.iter().enumerate() {
            if let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) = event {
                check_fence(doc, index, range, info, &mut findings);
            }
        }
        check_tables(doc, config.limit("max_empty_run"), &mut findings);
        findings
    }
}

/// Reports FR-1 and FR-2 for the fenced code block that starts at `doc.events[index]`, whose
/// range is `range` and info string is `info`.
fn check_fence(
    doc: &Document,
    index: usize,
    range: &Range<usize>,
    info: &str,
    findings: &mut Vec<Finding>,
) {
    // Choice: FR-1 and FR-2 are independent, so an unclosed fence without language gets both.
    if info.trim().is_empty() {
        let message = "code block without language";
        findings.push(doc.finding_at(range.start, Severity::Warning, message));
    }
    // The block's range runs past its opening line and its content only for a closing fence.
    let block = &doc.text[range.clone()];
    let opening_end = range.start + block.find('\n').unwrap_or(block.len());
    let content_end = doc.events[index + 1..]
        .iter()
        .take_while(|(event, _)| matches!(event, Event::Text(_)))
        .last()
        .map_or(opening_end, |(_, text)| text.end.max(opening_end));
    let fence = &block[..1];
    if !doc.text[content_end.min(range.end)..range.end].contains(fence) {
        findings.push(doc.finding_at(range.start, Severity::Error, "unclosed code fence"));
    }
}

/// The candidate tables of the body (FR-3), in file order, each as the 1-based lines from
/// its header row up to, but not including, the line after its last row. The delimiter row
/// is the second line of the range. Lines inside code blocks are never part of a table.
pub(super) fn candidate_tables(doc: &Document) -> Vec<Range<usize>> {
    let in_code = code_lines(doc);
    let is_row = |line: usize| !in_code[line] && has_unescaped_pipe(doc.line(line));
    let mut tables = Vec::new();
    let mut line = doc.body_first_line();
    while line < doc.line_count() {
        let header = line;
        line += 1;
        if !is_row(header) || in_code[line] || !is_delimiter_row(doc.line(line)) {
            continue;
        }
        line += 1;
        while line <= doc.line_count() && is_row(line) {
            line += 1;
        }
        tables.push(header..line);
    }
    tables
}

/// Whether each 1-based line (the index) is inside a code block.
fn code_lines(doc: &Document) -> Vec<bool> {
    // Choice: "code blocks" in FR-3 includes indented code blocks.
    let mut in_code = vec![false; doc.line_count() + 2];
    for (event, range) in &doc.events {
        if matches!(event, Event::Start(Tag::CodeBlock(_))) {
            let last = doc.position(range.end.max(range.start + 1) - 1).0;
            in_code[doc.position(range.start).0..=last].fill(true);
        }
    }
    in_code
}

/// Reports FR-5 to FR-7 for every candidate table, with the FR-7 limit `max_empty_run`.
fn check_tables(doc: &Document, max_empty_run: usize, out: &mut Vec<Finding>) {
    for table in candidate_tables(doc) {
        let columns = split_cells(doc.line(table.start)).len();
        check_row(doc, table.start, None, max_empty_run, out);
        check_row(
            doc,
            table.start + 1,
            Some(("delimiter row cell", columns)),
            0,
            out,
        );
        for line in table.start + 2..table.end {
            check_row(doc, line, Some(("cell", columns)), max_empty_run, out);
        }
    }
}

/// Reports one table row at 1-based `line`: its cell count against `count` (a message prefix
/// and the header's cell count; FR-5, FR-6) and, for header and body rows (prefix not
/// starting with `delimiter`), its longest run of empty cells against `max_empty_run` (FR-7).
fn check_row(
    doc: &Document,
    line: usize,
    count: Option<(&str, usize)>,
    max_empty_run: usize,
    out: &mut Vec<Finding>,
) {
    let row = doc.line(line);
    let column = row.chars().take_while(|c| *c == ' ').count() + 1;
    let cells = split_cells(row);
    let delimiter = count.is_some_and(|(what, _)| what.starts_with("delimiter"));
    let run = longest_empty_run(&cells);
    if !delimiter && run > max_empty_run {
        let message = format!("{run} consecutive empty table cells");
        out.push(doc.finding(line, column, Severity::Warning, message));
    }
    if let Some((what, header)) = count.filter(|(_, header)| *header != cells.len()) {
        let message = format!(
            "{what} count {} differs from header ({header})",
            cells.len()
        );
        out.push(doc.finding(line, column, Severity::Error, message));
    }
}

/// Byte offsets of every unescaped `|` of `row`.
// shortcut: a pipe after any backslash counts as escaped, also after `\\`; count the
// backslashes if that ever matters.
fn unescaped_pipes(row: &str) -> impl Iterator<Item = usize> + '_ {
    row.match_indices('|')
        .map(|(index, _)| index)
        .filter(|&index| !row[..index].ends_with('\\'))
}

/// Whether `line` contains a `|` that is not escaped as `\|` (FR-3).
fn has_unescaped_pipe(line: &str) -> bool {
    unescaped_pipes(line).next().is_some()
}

/// Splits one table row into its cells (FR-4).
///
/// `row` is one line without its line ending. The row is split at every `|` that is not
/// escaped as `\|`; an empty first part (leading pipe) and an empty last part (trailing
/// pipe) are dropped. Spaces around the row are ignored, so an indented row counts the same
/// as an unindented one. The cells are returned untrimmed, in order; the cell count of the
/// row is the length of the result.
pub(super) fn split_cells(row: &str) -> Vec<&str> {
    let row = row.trim_matches(' ');
    let mut cells = Vec::new();
    let mut start = 0;
    for pipe in unescaped_pipes(row) {
        cells.push(&row[start..pipe]);
        start = pipe + 1;
    }
    cells.push(&row[start..]);
    if cells.first().is_some_and(|cell| cell.is_empty()) {
        cells.remove(0);
    }
    if cells.last().is_some_and(|cell| cell.is_empty()) {
        cells.pop();
    }
    cells
}

/// Whether `line` is a table delimiter row (FR-3): made only of `|`, `-`, `:` and spaces,
/// with at least one `-` and at least one `|`.
fn is_delimiter_row(line: &str) -> bool {
    line.chars().all(|c| "|-: ".contains(c)) && line.contains('-') && line.contains('|')
}

/// The length of the longest run of consecutive cells that are empty after trimming spaces
/// (FR-7); 0 when no cell is empty or `cells` is empty.
fn longest_empty_run(cells: &[&str]) -> usize {
    cells
        .split(|cell| !cell.trim().is_empty())
        .map(<[&str]>::len)
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OptionKind, OptionSpec, RuleConfig};
    use crate::document::Document;
    use crate::finding::Severity::{self, Error, Warning};

    const UNCLOSED: &str = "unclosed code fence";
    const NO_LANGUAGE: &str = "code block without language";

    /// Findings of the rule for `text` as `(line, column, severity, message)`, in contract
    /// C-17 order, with `max_empty_run` set when given.
    fn check_with(text: &str, max_empty_run: Option<i64>) -> Vec<(usize, usize, Severity, String)> {
        let mut config = RuleConfig::defaults(&CodeTableIntegrity);
        if let Some(limit) = max_empty_run {
            config
                .values
                .insert("max_empty_run".to_string(), toml::Value::Integer(limit));
        }
        let doc = Document::new(0, "a.md", text);
        let mut found: Vec<_> = CodeTableIntegrity
            .check(&doc, &config)
            .into_iter()
            .map(|f| (f.line, f.column, f.severity, f.message))
            .collect();
        found.sort_by(|a, b| (a.0, a.1, &a.3).cmp(&(b.0, b.1, &b.3)));
        found
    }

    fn check(text: &str) -> Vec<(usize, usize, Severity, String)> {
        check_with(text, None)
    }

    fn f(
        line: usize,
        column: usize,
        severity: Severity,
        message: &str,
    ) -> (usize, usize, Severity, String) {
        (line, column, severity, message.to_string())
    }

    fn count(row: &str) -> usize {
        split_cells(row).len()
    }

    // ---- FR-8: option ----

    #[test]
    fn fr_8_declares_max_empty_run_with_default_1() {
        let expected = [OptionSpec {
            name: "max_empty_run",
            kind: OptionKind::Integer,
            default: "1",
        }];
        assert_eq!(CodeTableIntegrity.options(), expected);
    }

    // ---- FR-4: split_cells ----

    #[test]
    fn fr_4_drops_leading_and_trailing_pipe() {
        let cells: Vec<_> = split_cells("| a | b | c |")
            .into_iter()
            .map(str::trim)
            .collect();
        assert_eq!(cells, ["a", "b", "c"]);
    }

    #[test]
    fn fr_4_counts_rows_without_outer_pipes() {
        assert_eq!(count("a | b"), 2);
        assert_eq!(count("| a | b"), 2);
        assert_eq!(count("a | b |"), 2);
    }

    #[test]
    fn fr_4_escaped_pipe_does_not_split() {
        let cells: Vec<_> = split_cells(r"1 | c\|d")
            .into_iter()
            .map(str::trim)
            .collect();
        assert_eq!(cells, ["1", r"c\|d"]);
        assert_eq!(count(r"| a \| b |"), 1);
    }

    #[test]
    fn fr_4_keeps_empty_inner_cells() {
        assert_eq!(count("| 1 |  |  |"), 3);
        assert_eq!(count("| 1 || 3 |"), 3);
    }

    #[test]
    fn fr_4_counts_delimiter_rows() {
        assert_eq!(count("|---|"), 1);
        assert_eq!(count("--|--"), 2);
        assert_eq!(count("| :-- | --: | :-: |"), 3);
    }

    #[test]
    fn fr_4_only_pipes() {
        // Literal FR-4: "|" splits into two empty parts and both are dropped.
        assert_eq!(count("|"), 0);
        assert_eq!(count("||"), 1);
    }

    #[test]
    fn fr_4_ignores_indentation_and_trailing_spaces() {
        // Choice: spaces around the row are not a cell (findings sit at the first non-space character).
        assert_eq!(count("  | a | b |  "), 2);
    }

    #[test]
    fn fr_4_japanese_cells() {
        let cells: Vec<_> = split_cells("| あ | い |")
            .into_iter()
            .map(str::trim)
            .collect();
        assert_eq!(cells, ["あ", "い"]);
    }

    // ---- FR-3: is_delimiter_row ----

    #[test]
    fn fr_3_delimiter_rows() {
        for line in ["|---|---|", "--|--", "| :-- | --: |", "  |---|  ", "|-"] {
            assert!(is_delimiter_row(line), "{line:?}");
        }
    }

    #[test]
    fn fr_3_not_delimiter_rows() {
        // No pipe, no dash, other characters, empty, only spaces, escaped pipe.
        for line in [
            "---",
            "| | |",
            "|:|:|",
            "|---|a|",
            "",
            "   ",
            r"-\|-",
            "| a | b |",
        ] {
            assert!(!is_delimiter_row(line), "{line:?}");
        }
    }

    // ---- FR-7: longest_empty_run ----

    #[test]
    fn fr_7_longest_empty_run() {
        assert_eq!(longest_empty_run(&[]), 0);
        assert_eq!(longest_empty_run(&[" a ", " b "]), 0);
        assert_eq!(longest_empty_run(&[" 1 ", "  ", " 3 "]), 1);
        assert_eq!(longest_empty_run(&[" 1 ", "  ", "  "]), 2);
        assert_eq!(longest_empty_run(&["", " ", "x", "", "", "  "]), 3);
        assert_eq!(longest_empty_run(&["", ""]), 2);
    }

    // ---- FR-1 / FR-2: fences ----

    #[test]
    fn no_findings_for_empty_or_blank_input() {
        for text in ["", "\n", "  \n\t\n", "plain text\n"] {
            assert_eq!(check(text), [], "{text:?}");
        }
    }

    #[test]
    fn fr_1_unclosed_fence_at_end_of_document() {
        assert_eq!(
            check("# A\n```rust\nfn main() {}\n"),
            [f(2, 1, Error, UNCLOSED)]
        );
    }

    #[test]
    fn fr_1_unclosed_fence_without_trailing_newline() {
        assert_eq!(check("```rust\nx"), [f(1, 1, Error, UNCLOSED)]);
        assert_eq!(check("```rust"), [f(1, 1, Error, UNCLOSED)]);
        assert_eq!(check("```rust\n"), [f(1, 1, Error, UNCLOSED)]);
    }

    #[test]
    fn fr_1_unclosed_fence_ends_with_its_list_item() {
        assert_eq!(
            check("- a\n  ```sh\n  x\n- b\n"),
            [f(2, 3, Error, UNCLOSED)]
        );
    }

    #[test]
    fn fr_1_unclosed_fence_ends_with_its_block_quote() {
        assert_eq!(check("> ```sh\n> x\n\npara\n"), [f(1, 3, Error, UNCLOSED)]);
    }

    #[test]
    fn fr_1_unclosed_tilde_fence() {
        assert_eq!(check("~~~toml\ny\n"), [f(1, 1, Error, UNCLOSED)]);
    }

    #[test]
    fn fr_1_shorter_or_other_fence_does_not_close() {
        assert_eq!(check("````md\n```\nx\n"), [f(1, 1, Error, UNCLOSED)]);
        assert_eq!(check("```md\n~~~\n"), [f(1, 1, Error, UNCLOSED)]);
    }

    #[test]
    fn fr_1_closed_fences_are_not_reported() {
        for text in [
            "```rust\nx\n```\n~~~toml\ny\n~~~\n",
            "```rust\nx\n```",     // closing fence on the last line, no line feed
            "```rust\n```\n",      // empty block
            "```rust\nx\n`````\n", // longer closing fence
            "````md\n```\nx\n```\n````\n", // inner fence is content
            "- a\n  ```sh\n  x\n  ```\n- b\n",
            "> ```sh\n> x\n> ```\n",
            "```rust\r\nx\r\n```\r\n",
        ] {
            assert_eq!(check(text), [], "{text:?}");
        }
    }

    #[test]
    fn fr_1_line_counts_frontmatter() {
        assert_eq!(
            check("---\ntitle: a\n---\n\n```rust\nx\n"),
            [f(5, 1, Error, UNCLOSED)]
        );
    }

    #[test]
    fn fr_2_fence_without_language() {
        assert_eq!(check("```\nx\n```\n"), [f(1, 1, Warning, NO_LANGUAGE)]);
        assert_eq!(check("~~~\nx\n~~~\n"), [f(1, 1, Warning, NO_LANGUAGE)]);
    }

    #[test]
    fn fr_2_info_string_of_spaces_or_cr_is_empty() {
        assert_eq!(check("```   \nx\n```\n"), [f(1, 1, Warning, NO_LANGUAGE)]);
        assert_eq!(
            check("```\r\nx\r\n```\r\n"),
            [f(1, 1, Warning, NO_LANGUAGE)]
        );
    }

    #[test]
    fn fr_2_position_inside_a_list_item() {
        assert_eq!(
            check("- a\n\n  ```\n  x\n  ```\n"),
            [f(3, 3, Warning, NO_LANGUAGE)]
        );
    }

    #[test]
    fn fr_1_fr_2_unclosed_fence_without_language_reports_both() {
        // Choice: FR-1 and FR-2 are independent, so such a fence gets both findings.
        assert_eq!(
            check("```\nx\n"),
            [f(1, 1, Warning, NO_LANGUAGE), f(1, 1, Error, UNCLOSED)]
        );
    }

    #[test]
    fn fr_1_fr_2_reports_every_fence() {
        assert_eq!(
            check("```\na\n```\n\ntext\n\n```\nb\n```\n\n~~~sh\nc\n"),
            [
                f(1, 1, Warning, NO_LANGUAGE),
                f(7, 1, Warning, NO_LANGUAGE),
                f(11, 1, Error, UNCLOSED)
            ]
        );
    }

    #[test]
    fn fr_2_indented_code_block_is_out_of_scope() {
        assert_eq!(check("    ```\n    x\n"), []);
        assert_eq!(check("text\n\n    code\n"), []);
    }

    // ---- FR-3, FR-5, FR-6: tables ----

    #[test]
    fn fr_6_body_rows_with_other_cell_count() {
        assert_eq!(
            check("| a | b | c |\n|---|---|---|\n| 1 | 2 |\n| 1 | 2 | 3 | 4 |\n| 1 | 2 | 3 |\n"),
            [
                f(3, 1, Error, "cell count 2 differs from header (3)"),
                f(4, 1, Error, "cell count 4 differs from header (3)")
            ]
        );
    }

    #[test]
    fn fr_5_delimiter_row_with_other_cell_count() {
        assert_eq!(
            check("| a | b |\n|---|\n| 1 | 2 |\n"),
            [f(
                2,
                1,
                Error,
                "delimiter row cell count 1 differs from header (2)"
            )]
        );
        assert_eq!(
            check("a | b\n--|--|--\n"),
            [f(
                2,
                1,
                Error,
                "delimiter row cell count 3 differs from header (2)"
            )]
        );
    }

    #[test]
    fn fr_5_fr_6_delimiter_and_body_are_both_compared_with_the_header() {
        assert_eq!(
            check("| a | b |\n|---|\n| 1 |\n"),
            [
                f(
                    2,
                    1,
                    Error,
                    "delimiter row cell count 1 differs from header (2)"
                ),
                f(3, 1, Error, "cell count 1 differs from header (2)")
            ]
        );
    }

    #[test]
    fn fr_4_table_without_outer_pipes_and_escaped_pipe() {
        assert_eq!(check("a | b\n--|--\n1 | c\\|d\n"), []);
        assert_eq!(
            check("a | b\n--|--\n1 \\| c\n"),
            [],
            "a line without an unescaped pipe ends the table"
        );
    }

    #[test]
    fn fr_3_needs_a_delimiter_row_directly_after_the_header() {
        assert_eq!(check("a | b\nc | d | e\n"), []);
        assert_eq!(check("a | b\n\n--|--\n1\n"), []);
        assert_eq!(check("a | b\n---\n"), [], "no pipe in the second line");
    }

    #[test]
    fn fr_3_body_ends_at_blank_line() {
        assert_eq!(check("| a | b |\n|---|---|\n| 1 | 2 |\n\n| 1 |\n"), []);
    }

    #[test]
    fn fr_3_body_ends_at_line_without_pipe() {
        assert_eq!(check("| a | b |\n|---|---|\n| 1 | 2 |\ntext\n| 1 |\n"), []);
    }

    #[test]
    fn fr_3_table_without_body_or_trailing_newline() {
        assert_eq!(check("| a | b |\n|---|---|"), []);
        assert_eq!(
            check("| a | b |\n|---|---|\n| 1 |"),
            [f(3, 1, Error, "cell count 1 differs from header (2)")]
        );
    }

    #[test]
    fn fr_3_two_tables_in_one_document() {
        assert_eq!(
            check("| a | b |\n|---|---|\n| 1 |\n\ntext\n\n| a |\n|---|\n| 1 | 2 |\n"),
            [
                f(3, 1, Error, "cell count 1 differs from header (2)"),
                f(9, 1, Error, "cell count 2 differs from header (1)")
            ]
        );
    }

    #[test]
    fn fr_3_lines_in_fenced_code_are_not_a_table() {
        assert_eq!(check("```text\n| a | b |\n|---|---|\n| 1 |\n```\n"), []);
        assert_eq!(check("~~~text\n| a | b |\n|---|\n~~~\n"), []);
    }

    #[test]
    fn fr_3_lines_in_unclosed_fence_are_not_a_table() {
        assert_eq!(
            check("```text\n| a | b |\n|---|---|\n| 1 |\n"),
            [f(1, 1, Error, UNCLOSED)]
        );
    }

    #[test]
    fn fr_3_lines_in_indented_code_are_not_a_table() {
        // Choice: "code blocks" in FR-3 includes indented code blocks.
        assert_eq!(
            check("text\n\n    | a | b |\n    |---|---|\n    | 1 |\n"),
            []
        );
    }

    #[test]
    fn fr_3_table_after_a_code_block_is_checked() {
        assert_eq!(
            check("```text\n| a |\n```\n\n| a | b |\n|---|---|\n| 1 |\n"),
            [f(7, 1, Error, "cell count 1 differs from header (2)")]
        );
    }

    #[test]
    fn fr_6_crlf_line_endings() {
        assert_eq!(
            check("| a | b |\r\n|---|---|\r\n| 1 |\r\n| 1 | 2 |\r\n"),
            [f(3, 1, Error, "cell count 1 differs from header (2)")]
        );
    }

    #[test]
    fn fr_6_position_is_first_non_space_character() {
        assert_eq!(
            check("  | a | b |\n  |---|---|\n  | 1 |\n"),
            [f(3, 3, Error, "cell count 1 differs from header (2)")]
        );
    }

    #[test]
    fn fr_6_japanese_table() {
        assert_eq!(
            check("| 名前 | 値 |\n|---|---|\n| あ |\n| あ | い |\n"),
            [f(3, 1, Error, "cell count 1 differs from header (2)")]
        );
    }

    #[test]
    fn fr_6_line_counts_frontmatter() {
        assert_eq!(
            check("---\ntitle: a | b\n---\n| a | b |\n|---|---|\n| 1 |\n"),
            [f(6, 1, Error, "cell count 1 differs from header (2)")]
        );
    }

    // ---- FR-7, FR-8: empty cells ----

    #[test]
    fn fr_7_run_of_empty_cells_in_body_row() {
        assert_eq!(
            check("| a | b | c |\n|---|---|---|\n| 1 |  |  |\n| 1 |  | 3 |\n"),
            [f(3, 1, Warning, "2 consecutive empty table cells")]
        );
    }

    #[test]
    fn fr_7_run_of_empty_cells_in_header_row() {
        assert_eq!(
            check("| a |  |  |\n|---|---|---|\n| 1 | 2 | 3 |\n"),
            [f(1, 1, Warning, "2 consecutive empty table cells")]
        );
    }

    #[test]
    fn fr_7_reports_a_row_once_with_its_longest_run() {
        assert_eq!(
            check("|a|b|c|d|e|f|g|\n|-|-|-|-|-|-|-|\n| 1 |  |  | 2 |  ||  |\n"),
            [f(3, 1, Warning, "3 consecutive empty table cells")]
        );
    }

    #[test]
    fn fr_7_together_with_fr_6_on_one_row() {
        assert_eq!(
            check("| a | b | c |\n|---|---|---|\n| 1 |  |  |  |\n"),
            [
                f(3, 1, Warning, "3 consecutive empty table cells"),
                f(3, 1, Error, "cell count 4 differs from header (3)")
            ]
        );
    }

    #[test]
    fn fr_8_max_empty_run_raises_the_limit() {
        let text = "| a | b | c | d |\n|---|---|---|---|\n| 1 |  |  | 4 |\n|  |  |  | 4 |\n";
        assert_eq!(
            check_with(text, Some(2)),
            [f(4, 1, Warning, "3 consecutive empty table cells")]
        );
        assert_eq!(check_with(text, Some(3)), []);
    }

    #[test]
    fn fr_8_max_empty_run_zero_reports_single_empty_cells() {
        assert_eq!(
            check_with("| a | b |\n|---|---|\n| 1 |  |\n| 1 | 2 |\n", Some(0)),
            [f(3, 1, Warning, "1 consecutive empty table cells")]
        );
    }
}
