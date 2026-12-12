//! Rule `paragraph-nesting` (spec: `specs/paragraph-nesting/requirement.md`).

use std::ops::Range;

use pulldown_cmark::{Event, Tag};

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `paragraph-nesting` rule: reports paragraphs longer than `max_paragraph_chars` and
/// lists nested deeper than `max_list_depth`.
pub struct ParagraphNesting;

impl Rule for ParagraphNesting {
    fn id(&self) -> &'static str {
        "paragraph-nesting"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[
            OptionSpec {
                name: "max_paragraph_chars",
                kind: OptionKind::Integer,
                default: "400",
            },
            OptionSpec {
                name: "max_list_depth",
                kind: OptionKind::Integer,
                default: "3",
            },
        ]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let mut findings = long_paragraphs(doc, config.limit("max_paragraph_chars"));
        findings.extend(deep_lists(doc, config.limit("max_list_depth")));
        findings
    }
}

/// Returns one `paragraph too long (<n> chars > <max>)` warning for every paragraph of
/// `doc` whose length is greater than `max` (FR-1, FR-2), each at the paragraph's first
/// character.
///
/// The length counts the characters of the paragraph's source lines without line breaks,
/// leading indentation, block quote markers and list markers. Paragraphs inside list items
/// and block quotes count; headings, code blocks and other non-paragraph blocks do not.
fn long_paragraphs(doc: &Document, max: usize) -> Vec<Finding> {
    paragraph_ranges(doc)
        .into_iter()
        .filter_map(|(range, quotes)| {
            let source = &doc.text[range.clone()];
            let chars = paragraph_chars(source, quotes);
            let message = format!("paragraph too long ({chars} chars > {max})");
            let start = range.start + source.len() - indent_stripped(source).len();
            (chars > max).then(|| doc.finding_at(start, Severity::Warning, message))
        })
        .collect()
}

/// The source range of every paragraph of `doc`, each with the number of block quotes
/// around it.
///
/// The bare text of a tight list item has no `Paragraph` event; the run of inline events
/// directly inside the item is its paragraph.
fn paragraph_ranges(doc: &Document) -> Vec<(Range<usize>, usize)> {
    let mut found = Vec::new();
    let mut stack: Vec<&Tag> = Vec::new();
    let mut run: Option<Range<usize>> = None;
    for (event, range) in &doc.events {
        let quotes = quote_depth(&stack);
        match item_text(event, stack.last()) {
            // An inline tag's range covers its content, so the run only grows here.
            Some(true) => run = Some(run.map_or(range.start, |r| r.start)..range.end),
            Some(false) => found.extend(run.take().map(|r| (r, quotes))),
            None => {}
        }
        if matches!(event, Event::Start(Tag::Paragraph)) {
            found.push((range.clone(), quotes));
        }
        track(&mut stack, event);
    }
    found
}

/// Keeps `stack`, the open tags from outermost to innermost, up to date with `event`.
fn track<'a>(stack: &mut Vec<&'a Tag<'static>>, event: &'a Event<'static>) {
    match event {
        Event::Start(tag) => stack.push(tag),
        Event::End(_) => drop(stack.pop()),
        _ => {}
    }
}

/// The number of block quotes among the open tags.
fn quote_depth(stack: &[&Tag]) -> usize {
    let quotes = stack.iter().filter(|tag| matches!(tag, Tag::BlockQuote(_)));
    quotes.count()
}

/// How `event` relates to the bare text of a tight list item, given the innermost open tag:
/// `Some(true)` when it is part of that text, `Some(false)` when it ends it (a block starts
/// or the item ends), and `None` when the event is not directly inside a list item.
fn item_text(event: &Event, parent: Option<&&Tag>) -> Option<bool> {
    if !matches!(parent, Some(Tag::Item)) {
        return None;
    }
    match event {
        Event::Start(tag) => Some(is_inline(tag)),
        // A thematic break is the only block that is a single event; it ends the text too.
        Event::End(_) | Event::Rule => Some(false),
        // Literal FR-1: the parser enables no extension, so a task list marker (`[ ]`) is
        // plain text and counts.
        _ => Some(true),
    }
}

/// Whether a tag is inline markup, which does not end a paragraph.
fn is_inline(tag: &Tag) -> bool {
    matches!(
        tag,
        Tag::Emphasis
            | Tag::Strong
            | Tag::Strikethrough
            | Tag::Superscript
            | Tag::Subscript
            | Tag::Link { .. }
            | Tag::Image { .. }
    )
}

/// The FR-1 length of a paragraph's `source`: its characters without line breaks, leading
/// indentation and, on continuation lines, up to `quotes` block quote markers.
fn paragraph_chars(source: &str, quotes: usize) -> usize {
    let first = source.lines().take(1).map(indent_stripped);
    let rest = source.lines().skip(1).map(|line| {
        let mut line = indent_stripped(line);
        for _ in 0..quotes {
            line = line.strip_prefix('>').map_or(line, indent_stripped);
        }
        line
    });
    first.chain(rest).map(|line| line.chars().count()).sum()
}

/// `line` without its leading spaces and tabs.
///
/// Literal FR-1: only leading indentation is excluded, so trailing spaces count.
fn indent_stripped(line: &str) -> &str {
    line.trim_start_matches([' ', '\t'])
}

/// Returns one `list nested too deeply (depth <d> > <max>)` warning for every list of `doc`
/// whose depth is greater than `max` (FR-4, FR-5), each at the marker of the list's first item.
///
/// A list that is not inside another list item has depth 1; a list inside a list item is one
/// deeper than the list that holds that item. Bullet and ordered lists count alike.
fn deep_lists(doc: &Document, max: usize) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut depth = 0usize;
    for (event, range) in &doc.events {
        match event {
            Event::Start(Tag::List(_)) => {
                depth += 1;
                if depth > max {
                    let message = format!("list nested too deeply (depth {depth} > {max})");
                    findings.push(doc.finding_at(range.start, Severity::Warning, message));
                }
            }
            Event::End(pulldown_cmark::TagEnd::List(_)) => depth -= 1,
            _ => {}
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OptionKind, RuleConfig};
    use crate::finding::Severity;

    /// `(line, column, message)` of each finding in position order; every finding must be a
    /// warning with an empty rule ID (the runner sets it).
    fn summary(mut findings: Vec<Finding>) -> Vec<(usize, usize, String)> {
        findings.sort_by_key(|finding| (finding.line, finding.column));
        findings
            .into_iter()
            .map(|finding| {
                assert_eq!(finding.severity, Severity::Warning);
                assert_eq!(finding.rule, "");
                (finding.line, finding.column, finding.message)
            })
            .collect()
    }

    fn paragraphs(text: &str, max: usize) -> Vec<(usize, usize, String)> {
        summary(long_paragraphs(&Document::new(0, "a.md", text), max))
    }

    fn lists(text: &str, max: usize) -> Vec<(usize, usize, String)> {
        summary(deep_lists(&Document::new(0, "a.md", text), max))
    }

    fn long(line: usize, column: usize, chars: usize, max: usize) -> (usize, usize, String) {
        let message = format!("paragraph too long ({chars} chars > {max})");
        (line, column, message)
    }

    fn deep(line: usize, column: usize, depth: usize, max: usize) -> (usize, usize, String) {
        let message = format!("list nested too deeply (depth {depth} > {max})");
        (line, column, message)
    }

    #[test]
    fn fr_3_fr_6_options_and_defaults() {
        let options: Vec<_> = ParagraphNesting
            .options()
            .iter()
            .map(|spec| (spec.name, spec.kind, spec.default))
            .collect();
        assert_eq!(
            options,
            [
                ("max_paragraph_chars", OptionKind::Integer, "400"),
                ("max_list_depth", OptionKind::Integer, "3"),
            ]
        );
    }

    #[test]
    fn check_reports_both_kinds_with_default_limits() {
        let text = format!("{}\n\n- a\n  - b\n    - c\n      - d\n", "a".repeat(401));
        let doc = Document::new(0, "a.md", &text);
        let config = RuleConfig::defaults(&ParagraphNesting);
        assert_eq!(
            summary(ParagraphNesting.check(&doc, &config)),
            [long(1, 1, 401, 400), deep(6, 7, 4, 3)]
        );
    }

    #[test]
    fn fr_2_reports_only_paragraphs_longer_than_the_limit() {
        assert_eq!(paragraphs("abcde\n", 5), []);
        assert_eq!(paragraphs("abcdef\n", 5), [long(1, 1, 6, 5)]);
        assert_eq!(
            paragraphs("abcdef\n\nabc\n\nabcdefg\n", 5),
            [long(1, 1, 6, 5), long(5, 1, 7, 5)]
        );
    }

    #[test]
    fn fr_1_empty_whitespace_and_no_trailing_newline() {
        assert_eq!(paragraphs("", 0), []);
        assert_eq!(paragraphs(" \n\n", 0), []);
        assert_eq!(paragraphs("abcdef", 5), [long(1, 1, 6, 5)]);
    }

    #[test]
    fn fr_1_line_breaks_and_leading_indentation_are_not_counted() {
        assert_eq!(paragraphs("abc\n  de\n", 5), []);
        assert_eq!(paragraphs("abc\n  def\n", 5), [long(1, 1, 6, 5)]);
        // The first line's indentation is not part of the paragraph either.
        assert_eq!(paragraphs("  abcdef\n", 5), [long(1, 3, 6, 5)]);
    }

    #[test]
    fn fr_1_crlf_is_a_line_break() {
        assert_eq!(paragraphs("abc\r\nde\r\n", 5), []);
        assert_eq!(paragraphs("abc\r\ndef\r\n", 5), [long(1, 1, 6, 5)]);
    }

    #[test]
    fn fr_1_counts_characters_not_bytes() {
        assert_eq!(paragraphs("あいうえお\n", 5), []);
        assert_eq!(paragraphs("あいう\nえおか\n", 5), [long(1, 1, 6, 5)]);
    }

    #[test]
    fn fr_1_counts_source_characters_of_inline_markup() {
        // Literal reading of FR-1 ("characters in its source lines"): inline markup counts.
        assert_eq!(paragraphs("**ab**\n", 5), [long(1, 1, 6, 5)]);
    }

    #[test]
    fn fr_1_list_markers_are_not_part_of_the_paragraph() {
        assert_eq!(paragraphs("- abc\n  de\n", 5), []);
        assert_eq!(paragraphs("- abc\n  def\n", 5), [long(1, 3, 6, 5)]);
        assert_eq!(paragraphs("10. abcdef\n", 5), [long(1, 5, 6, 5)]);
        // A thematic break in a tight item separates two paragraphs and is not text.
        assert_eq!(paragraphs("- abc\n  ***\n  def\n", 5), []);
        assert_eq!(
            paragraphs("- abcdef\n  ***\n  ghijklm\n", 5),
            [long(1, 3, 6, 5), long(3, 3, 7, 5)]
        );
        // A loose item holds two paragraphs.
        assert_eq!(
            paragraphs("- abcdef\n\n  ghijklm\n", 5),
            [long(1, 3, 6, 5), long(3, 3, 7, 5)]
        );
    }

    #[test]
    fn fr_1_block_quote_markers_are_not_part_of_the_paragraph() {
        assert_eq!(paragraphs("> abc\n> de\n", 5), []);
        assert_eq!(paragraphs("> abc\n> def\n", 5), [long(1, 3, 6, 5)]);
        // Lazy continuation line.
        assert_eq!(paragraphs("> abc\ndef\n", 5), [long(1, 3, 6, 5)]);
    }

    #[test]
    fn fr_1_headings_and_code_blocks_are_not_paragraphs() {
        assert_eq!(paragraphs("# abcdefgh\n", 5), []);
        assert_eq!(paragraphs("```\nabcdefgh\n```\n", 5), []);
        assert_eq!(paragraphs("    abcdefgh\n", 5), []);
    }

    #[test]
    fn fr_2_line_counts_frontmatter() {
        assert_eq!(
            paragraphs("---\nt: 1\n---\nabcdef\n", 5),
            [long(4, 1, 6, 5)]
        );
    }

    #[test]
    fn fr_4_fr_5_reports_each_too_deep_list_once() {
        assert_eq!(lists("", 3), []);
        assert_eq!(lists("- a\n  - b\n    - c\n", 3), []);
        assert_eq!(
            lists("- a\n  - b\n    - c\n      - d\n      - e\n", 3),
            [deep(4, 7, 4, 3)]
        );
        assert_eq!(
            lists("- a\n  - b\n    - c\n      - d\n        - e\n", 3),
            [deep(4, 7, 4, 3), deep(5, 9, 5, 3)]
        );
    }

    #[test]
    fn fr_4_ordered_and_bullet_lists_count_alike() {
        assert_eq!(
            lists("1. a\n   - b\n     1. c\n        - d\n", 3),
            [deep(4, 9, 4, 3)]
        );
        // The nested list starts at 1: in CommonMark only such an ordered list can interrupt
        // the item's paragraph (`2. b` here would be a continuation line of `a`).
        assert_eq!(lists("1. a\n   1. b\n", 1), [deep(2, 4, 2, 1)]);
    }

    #[test]
    fn fr_5_sibling_nested_lists_are_separate_lists() {
        assert_eq!(
            lists("- a\n  - b\n  - c\n- d\n  - e\n", 1),
            [deep(2, 3, 2, 1), deep(5, 3, 2, 1)]
        );
    }

    #[test]
    fn fr_4_depth_starts_again_after_a_list_ends() {
        assert_eq!(lists("- a\n  - b\n\ntext\n\n- c\n", 1), [deep(2, 3, 2, 1)]);
        assert_eq!(lists("- a\n", 0), [deep(1, 1, 1, 0)]);
    }

    #[test]
    fn fr_4_block_quotes_do_not_add_depth() {
        assert_eq!(lists("> - a\n", 1), []);
        assert_eq!(lists("> - a\n>   - b\n", 1), [deep(2, 5, 2, 1)]);
        // A list in a block quote in a list item is still inside that list item.
        assert_eq!(lists("- a\n\n  > - b\n", 1), [deep(3, 5, 2, 1)]);
    }

    #[test]
    fn fr_5_crlf_and_no_trailing_newline() {
        assert_eq!(lists("- a\r\n  - b\r\n", 1), [deep(2, 3, 2, 1)]);
        assert_eq!(lists("- a\n  - b", 1), [deep(2, 3, 2, 1)]);
    }

    #[test]
    fn fr_5_list_syntax_in_code_blocks_is_ignored() {
        assert_eq!(lists("```\n- a\n  - b\n```\n", 0), []);
        assert_eq!(lists("    - a\n      - b\n", 0), []);
    }
}
