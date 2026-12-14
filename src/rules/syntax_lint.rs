//! Rule `syntax-lint` (spec: `specs/syntax-lint/requirement.md`).

use std::ops::Range;
use std::sync::LazyLock;

use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd, html};
use regex::Regex;

use super::Rule;
use crate::config::RuleConfig;
use crate::document::{Document, parser};
use crate::finding::{Finding, Severity};

/// Builds a regex from a literal pattern of this file.
fn regex(pattern: &str) -> Regex {
    // Invariant: every caller passes a literal pattern that the unit tests exercise.
    Regex::new(pattern).expect("literal regex is valid")
}

/// FR-2: up to three spaces, then 1 to 6 `#` followed by something other than space, tab or `#`.
static HASHES: LazyLock<Regex> = LazyLock::new(|| regex(r"^ {0,3}(#{1,6})[^ \t#]"));
/// FR-6: an ordered list marker and a space. Any leading indentation is allowed, since
/// CommonMark strips it from a paragraph continuation line.
static MARKER: LazyLock<Regex> = LazyLock::new(|| regex(r"^[ \t]*(([0-9]{1,9})[.)]) "));
/// FR-3: a whole run of `*` or of `_` in the mask of [`literal_mask`].
static RUN: LazyLock<Regex> = LazyLock::new(|| regex(r"\*+|_+"));
/// FR-4: `[text][label]` or `[label][]` in the mask; the text may hold inline markup,
/// but nothing from outside the inline content (mask byte 0).
static REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\[([^\[\]\x00]*)\]\[([^\[\]\x00]*)\]"));
/// FR-7: `[text](destination)` in the mask, with a destination that does not start with `<`.
static INLINE_LINK: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\[[^\[\]\x00]*\]\(([^<()\x00][^()\x00]*)\)"));

/// Mask byte of inline markup (delimiters, code spans, inline HTML, escapes, entities).
pub(super) const MARKUP: u8 = 1;

/// The `syntax-lint` rule: reports constructs that CommonMark reads differently from what
/// the writer most likely meant (FR-2 to FR-7). Every finding is a warning.
pub struct SyntaxLint;

impl Rule for SyntaxLint {
    fn id(&self) -> &'static str {
        "syntax-lint"
    }

    fn check(&self, doc: &Document, _config: &RuleConfig) -> Vec<Finding> {
        let mut found: Vec<(usize, String)> = Vec::new();
        paragraph_lines(doc, &mut found);
        setext_dashes(doc, &mut found);
        literal_findings(doc, &literal_mask(doc, &doc.events), &mut found);
        found.sort();
        found
            .into_iter()
            .map(|(offset, message)| doc.finding_at(offset, Severity::Warning, message))
            .collect()
    }
}

/// FR-2 and FR-6: checks every line of every paragraph, including the text of a tight
/// list item. Only the first line starts where the text does; a later line is the whole
/// file line, so inside a block quote its `>` prefix keeps it from matching (literal
/// reading of "line").
fn paragraph_lines(doc: &Document, found: &mut Vec<(usize, String)>) {
    let paragraphs = doc.events.iter();
    let paragraphs = paragraphs.filter(|(event, _)| matches!(event, Event::Start(Tag::Paragraph)));
    let paragraphs = paragraphs.map(|(_, range)| range.clone());
    for range in paragraphs.chain(tight_item_texts(doc)) {
        let mut offset = range.start;
        for (index, line) in doc.text[range].split('\n').enumerate() {
            paragraph_line(line, offset, index > 0, found);
            offset += line.len() + 1;
        }
    }
}

/// The file ranges of text that sits directly in a list item: a tight item has no
/// paragraph event, so its inline events follow the item start or the end of a block.
fn tight_item_texts(doc: &Document) -> Vec<Range<usize>> {
    let mut ranges = Vec::new();
    let mut open: Option<Range<usize>> = None;
    // True when an inline event coming next would be text directly in a list item.
    let mut direct = false;
    for (event, range) in &doc.events {
        let edge = is_block_edge(event);
        if edge {
            ranges.extend(open.take());
        } else if let Some(text) = &mut open {
            text.end = text.end.max(range.end);
        } else if direct {
            open = Some(range.clone());
        }
        direct = edge && !matches!(event, Event::Start(tag) if !matches!(tag, Tag::Item));
    }
    ranges
}

/// Whether `event` starts or ends a block (anything but inline content).
fn is_block_edge(event: &Event<'_>) -> bool {
    match event {
        Event::Start(tag) => !is_inline(tag),
        Event::End(tag) => !matches!(
            tag,
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Link | TagEnd::Image
        ),
        Event::Rule => true,
        _ => false,
    }
}

/// Whether `tag` is inline markup.
fn is_inline(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Emphasis | Tag::Strong | Tag::Link { .. } | Tag::Image { .. }
    )
}

/// Checks one paragraph line that starts at file offset `offset`.
fn paragraph_line(line: &str, offset: usize, continuation: bool, found: &mut Vec<(usize, String)>) {
    if let Some(hashes) = HASHES.captures(line).and_then(|c| c.get(1)) {
        let message = format!(
            "'{}' not followed by a space: not a heading",
            hashes.as_str()
        );
        found.push((offset + hashes.start(), message));
    }
    if !continuation {
        return;
    }
    let Some(captures) = MARKER.captures(line) else {
        return;
    };
    // The number has at most 9 digits, so it fits; "01" counts as 1.
    if captures[2].parse() != Ok(1u32) {
        let message = format!("'{}' cannot start a list inside a paragraph", &captures[1]);
        found.push((offset + line.len() - line.trim_start().len(), message));
    }
}

/// FR-5: a setext heading whose source ends in a run of `-`.
fn setext_dashes(doc: &Document, found: &mut Vec<(usize, String)>) {
    for heading in doc.headings.iter().filter(|heading| heading.setext) {
        let source = doc.text[heading.range.clone()].trim_end();
        let text = source.trim_end_matches('-');
        if text.len() < source.len() {
            let message = "'---' under a paragraph makes a setext heading".to_string();
            found.push((heading.range.start + text.len(), message));
        }
    }
}

/// A copy of the file text that keeps only prose text the parser left literal: text
/// events outside code blocks whose text equals their source, and soft breaks. Inline
/// markup (delimiters, code spans, inline HTML, `\` escapes, entities) is [`MARKUP`] and
/// everything else is 0. Byte offsets equal file offsets. `events` are events of `doc` with
/// file offsets: its own, or those of another parse of its body (rule `gfm-lint`).
pub(super) fn literal_mask(doc: &Document, events: &[(Event<'_>, Range<usize>)]) -> String {
    let mut mask = vec![0u8; doc.text.len()];
    let mut hidden = false;
    let mut text_end = 0;
    for (event, range) in events {
        hidden = hides_text(event, hidden);
        match event {
            Event::SoftBreak => keep(&mut mask, doc, range),
            Event::Text(text) if !hidden => {
                mask_text(&mut mask, doc, range, text, text_end == range.start);
                text_end = range.end;
            }
            // A code span, inline HTML, or the start of emphasis, a link or an image.
            Event::Start(_) | Event::Code(_) | Event::InlineHtml(_) if !is_block_edge(event) => {
                mask[range.clone()].fill(MARKUP);
            }
            _ => {}
        }
    }
    // Only whole characters are kept and the fill bytes are ASCII, so this is valid UTF-8
    // and the lossy conversion changes nothing.
    String::from_utf8_lossy(&mask).into_owned()
}

/// Whether text events after `event` are not prose: inside a code block, or inside an
/// autolink, whose text is its destination (contract C-30). `hidden` is the state before.
pub(super) fn hides_text(event: &Event<'_>, hidden: bool) -> bool {
    match event {
        Event::Start(Tag::CodeBlock(_)) => true,
        Event::Start(Tag::Link { link_type, .. }) => {
            matches!(link_type, LinkType::Autolink | LinkType::Email)
        }
        Event::End(TagEnd::CodeBlock | TagEnd::Link) => false,
        _ => hidden,
    }
}

/// Copies the source bytes of `range` into the mask.
fn keep(mask: &mut [u8], doc: &Document, range: &Range<usize>) {
    mask[range.clone()].copy_from_slice(&doc.text.as_bytes()[range.clone()]);
}

/// Masks one text event. `touches` says that the previous text event ends where this one
/// starts; otherwise a `\` right before it escapes its first character, and both are markup.
fn mask_text(mask: &mut [u8], doc: &Document, range: &Range<usize>, text: &str, touches: bool) {
    if doc.text[range.clone()] != *text {
        mask[range.clone()].fill(MARKUP);
        return;
    }
    keep(mask, doc, range);
    if !touches && doc.text[..range.start].ends_with('\\') {
        // An escaped character is ASCII punctuation: one byte.
        mask[range.start - 1..=range.start].fill(MARKUP);
    }
}

/// FR-3, FR-4 and FR-7 on the mask of [`literal_mask`].
fn literal_findings(doc: &Document, mask: &str, found: &mut Vec<(usize, String)>) {
    for run in RUN.find_iter(mask).filter(|run| matches!(run.len(), 2 | 3)) {
        let message = format!("unmatched emphasis delimiter '{}'", run.as_str());
        found.push((run.start(), message));
    }
    for captures in REFERENCE.captures_iter(mask) {
        // The parser left the brackets as text, so no definition matches the label.
        // The label is read from the file, since the mask hides inline markup.
        let label = captures.get(2).filter(|label| !label.is_empty());
        if let (Some(whole), Some(label)) = (captures.get(0), label.or(captures.get(1))) {
            let message = format!("undefined link reference '{}'", &doc.text[label.range()]);
            found.push((whole.start(), message));
        }
    }
    let links = INLINE_LINK.captures_iter(mask);
    for whole in links
        .filter(|c| c[1].contains(' '))
        .filter_map(|c| c.get(0))
    {
        let message = "not a link: destination contains a space".to_string();
        found.push((whole.start(), message));
    }
}

/// Renders `markdown` to HTML with the parser every rule uses
/// ([`crate::document::parser`]), so a test can compare md-lint's reading with the
/// CommonMark 0.31.2 examples (FR-1).
///
/// The events go through `pulldown_cmark::html::push_html`, adjusted to the reference
/// renderer in two details: `"` in text and code is written as `&quot;`, and an HTML
/// block that opens a list item starts on its own line.
///
/// Returns the HTML of the whole input; empty input gives an empty string.
pub fn render_html(markdown: &str) -> String {
    let mut images = 0usize;
    let mut item_open = false;
    let events = parser(markdown).map(|event| {
        let after_item =
            std::mem::replace(&mut item_open, matches!(event, Event::Start(Tag::Item)));
        match event {
            Event::Start(Tag::Image { .. }) => images += 1,
            Event::End(TagEnd::Image) => images -= 1,
            _ => {}
        }
        reference_event(event, images > 0, after_item)
    });
    let mut out = String::new();
    html::push_html(&mut out, events);
    out
}

/// Rewrites one event for [`render_html`]. Inside an image (`in_image`) text becomes the
/// `alt` attribute, where the renderer already escapes `"`.
fn reference_event(event: Event<'_>, in_image: bool, after_item: bool) -> Event<'_> {
    match event {
        Event::Start(Tag::HtmlBlock) if after_item => Event::Html("\n".into()),
        Event::Text(text) if !in_image && text.contains('"') => Event::InlineHtml(escape(&text)),
        Event::Code(text) if !in_image && text.contains('"') => {
            Event::InlineHtml(format!("<code>{}</code>", escape(&text)).into())
        }
        other => other,
    }
}

/// Escapes text for an HTML body the way the CommonMark reference renderer does.
fn escape(text: &str) -> CowStr<'static> {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    text.replace('>', "&gt;").replace('"', "&quot;").into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleConfig;
    use crate::document::Document;
    use crate::finding::Severity;

    /// Findings of the rule for `text` as `(line, column, message)`; every one is a warning.
    fn check(text: &str) -> Vec<(usize, usize, String)> {
        let doc = Document::new(0, "a.md", text);
        let findings = SyntaxLint.check(&doc, &RuleConfig::defaults(&SyntaxLint));
        assert!(findings.iter().all(|f| f.severity == Severity::Warning));
        findings
            .into_iter()
            .map(|f| (f.line, f.column, f.message))
            .collect()
    }

    fn none(text: &str) {
        assert_eq!(check(text), [], "input {text:?}");
    }

    fn hashes(line: usize, column: usize, run: &str) -> (usize, usize, String) {
        let message = format!("'{run}' not followed by a space: not a heading");
        (line, column, message)
    }

    fn emphasis(line: usize, column: usize, run: &str) -> (usize, usize, String) {
        let message = format!("unmatched emphasis delimiter '{run}'");
        (line, column, message)
    }

    fn reference(line: usize, column: usize, label: &str) -> (usize, usize, String) {
        (line, column, format!("undefined link reference '{label}'"))
    }

    fn setext(line: usize, column: usize) -> (usize, usize, String) {
        let message = "'---' under a paragraph makes a setext heading".to_string();
        (line, column, message)
    }

    fn marker(line: usize, column: usize, marker: &str) -> (usize, usize, String) {
        let message = format!("'{marker}' cannot start a list inside a paragraph");
        (line, column, message)
    }

    fn not_a_link(line: usize, column: usize) -> (usize, usize, String) {
        let message = "not a link: destination contains a space".to_string();
        (line, column, message)
    }

    #[test]
    fn fr_1_render_html_basic_blocks() {
        assert_eq!(render_html(""), "");
        assert_eq!(render_html("# a\n"), "<h1>a</h1>\n");
        assert_eq!(render_html("*a* `b`"), "<p><em>a</em> <code>b</code></p>\n");
    }

    #[test]
    fn fr_1_render_html_has_no_extensions() {
        assert_eq!(render_html("~~a~~\n"), "<p>~~a~~</p>\n");
        assert_eq!(render_html("- [ ] a\n"), "<ul>\n<li>[ ] a</li>\n</ul>\n");
    }

    #[test]
    fn no_findings_for_empty_or_blank_input() {
        none("");
        none("\n");
        none("  \n\t\n");
    }

    #[test]
    fn fr_2_hashes_without_space() {
        assert_eq!(
            check("#Title\n\n######x\n"),
            [hashes(1, 1, "#"), hashes(3, 1, "######")]
        );
    }

    #[test]
    fn fr_2_indent_continuation_and_line_endings() {
        assert_eq!(check("   ##Sub\n"), [hashes(1, 4, "##")]);
        assert_eq!(check("text\n#Title\n"), [hashes(2, 1, "#")]);
        assert_eq!(check("#Title"), [hashes(1, 1, "#")]);
        assert_eq!(
            check("#Title\r\n\r\n##Sub\r\n"),
            [hashes(1, 1, "#"), hashes(3, 1, "##")]
        );
    }

    #[test]
    fn fr_2_counts_lines_from_the_start_of_the_file() {
        // The YAML comment in the frontmatter is not a paragraph line (contract C-29, C-15).
        assert_eq!(check("---\n#c\n---\n#Title\n"), [hashes(4, 1, "#")]);
    }

    #[test]
    fn fr_2_not_reported() {
        none("# ok\n\n#\n\n#\tTab\n\n## \n");
        // Seven hashes: no run of 1 to 6 is followed by a character other than `#`.
        none("#######x\n");
        none("\\#Title\n");
        none("text #tag\n");
        none("```\n#Title\n```\n`#tag`\n");
        none("    #Title\n");
        none("<div>\n#Title\n</div>\n");
    }

    #[test]
    fn fr_3_unmatched_runs() {
        assert_eq!(
            check("**「強調」**の例\n"),
            [emphasis(1, 1, "**"), emphasis(1, 7, "**")]
        );
        assert_eq!(check("a ** b\n"), [emphasis(1, 3, "**")]);
        assert_eq!(check("a *** b"), [emphasis(1, 3, "***")]);
        assert_eq!(
            check("snake__case__name\n"),
            [emphasis(1, 6, "__"), emphasis(1, 12, "__")]
        );
        assert_eq!(check("ok\n\n# a ** b\r\n"), [emphasis(3, 5, "**")]);
    }

    #[test]
    fn fr_3_not_reported() {
        none("**強調**の例。5 * 3 = 15。\\*\\*literal\\*\\*\n");
        none("**bold** __bold__ ***both*** *em* _em_\n");
        none("a * b _ c\n");
        none("`a ** b` and `__`\n");
        none("```\na ** b\n```\n\n    a __ b\n");
    }

    #[test]
    fn fr_4_undefined_references() {
        assert_eq!(
            check("See [docs][ref] and [x][] and [api][].\n\n[api]: https://example.com\n"),
            [reference(1, 5, "ref"), reference(1, 21, "x")]
        );
        assert_eq!(check("参照 [文書][ref]"), [reference(1, 4, "ref")]);
        assert_eq!(check("a\r\n\r\n[b][c]\r\n"), [reference(3, 1, "c")]);
    }

    #[test]
    fn fr_4_not_reported() {
        // Labels match case-insensitively (CommonMark).
        none("[a][REF] and [Ref][]\n\n[ref]: /u\n");
        // A shortcut reference `[label]` is not in FR-4.
        none("[todo] and [x]\n");
        none("`[a][b]`\n\n```\n[a][b]\n```\n");
        // The first `[` is escaped, so this is not a full reference link.
        none("\\[a][b]\n");
        none("[a](/u) [b](<my file.md>)\n");
    }

    #[test]
    fn fr_5_dash_setext_heading() {
        assert_eq!(check("Intro text\n---\n"), [setext(2, 1)]);
        assert_eq!(check("a\nb\n  ---"), [setext(3, 3)]);
        assert_eq!(check("Title\n-\n"), [setext(2, 1)]);
        assert_eq!(check("Intro\r\n---\r\n"), [setext(2, 1)]);
    }

    #[test]
    fn fr_5_frontmatter_delimiters_are_not_underlines() {
        assert_eq!(check("---\ntitle: x\n---\nText\n---\n"), [setext(5, 1)]);
        none("---\ntitle: x\n---\nText\n");
    }

    #[test]
    fn fr_5_not_reported() {
        none("Intro text\n\n---\n\nTitle\n===\n");
        none("# Title\n---\n");
        none("```\nText\n---\n```\n");
    }

    #[test]
    fn fr_6_list_marker_in_paragraph() {
        assert_eq!(
            check("Steps:\n2. second\n3) third\n"),
            [marker(2, 1, "2."), marker(3, 1, "3)")]
        );
        assert_eq!(check("Steps:\n  10. ten"), [marker(2, 3, "10.")]);
        assert_eq!(check("a\r\n123456789) b\r\n"), [marker(2, 1, "123456789)")]);
        assert_eq!(check("a\n0. zero\n"), [marker(2, 1, "0.")]);
    }

    #[test]
    fn fr_6_not_reported() {
        none("Steps:\n1. first\n2. second\n");
        // A list at the start of a block is a list, not a paragraph continuation.
        none("2. second\n3. third\n");
        none("Steps:\n\n2. second\n");
        none("a\n2.x\n");
        // FR-6 needs a space after the marker.
        none("a\n2.\n");
        // Ten digits are not a list marker.
        none("a\n1234567890. b\n");
        none("in 2. place\n");
        none("```\nSteps:\n2. second\n```\n");
    }

    #[test]
    fn fr_2_fr_6_tight_list_item_equals_loose() {
        let expected = [hashes(1, 3, "#"), marker(3, 3, "2.")];
        assert_eq!(check("- #Title\n- item\n  2. two\n"), expected);
        let loose = [hashes(1, 3, "#"), marker(4, 3, "2.")];
        assert_eq!(check("- #Title\n\n- item\n  2. two\n"), loose);
        assert_eq!(
            check("> #Title\n\n1. #Sub\n"),
            [hashes(1, 3, "#"), hashes(3, 4, "#")]
        );
        // Text after a nested block of a tight item, and items that hold no bare text.
        assert_eq!(check("- a\n  > q\n\n  #b\n- c\n"), [hashes(4, 3, "#")]);
        none("- # ok\n- item\n  1. one\n\n---\n\n- ```\n  #x\n  ```\n");
    }

    #[test]
    fn fr_4_link_text_with_inline_markup() {
        assert_eq!(check("[`code`][ref]\n"), [reference(1, 1, "ref")]);
        assert_eq!(check("a [**b**][ref2]\n"), [reference(1, 3, "ref2")]);
        assert_eq!(check("[*x*][]\n"), [reference(1, 1, "*x*")]);
        assert_eq!(check("[a \\* &amp; b][ref]\n"), [reference(1, 1, "ref")]);
        // A reference never spans two blocks, and defined ones stay links.
        none("[a\n\nb][]\n");
        none("[`code`][ref] [*x*][]\n\n[ref]: /u\n[*x*]: /v\n");
        none("\\\\[a][b]\n\n[b]: /u\n");
        assert_eq!(check("\\\\[a][b]\n"), [reference(1, 3, "b")]);
    }

    #[test]
    fn fr_7_link_text_with_inline_markup() {
        assert_eq!(check("[`a`](my file.md)\n"), [not_a_link(1, 1)]);
        none("[`a`](<my file.md>) [*a*](file.md)\n");
    }

    #[test]
    fn autolink_destination_is_not_prose() {
        none("<https://example.com/?f[a][b]=1> <https://example.com/a__b>\n");
        none("<a__b@example.com>\n");
        // Text after an autolink is prose again.
        assert_eq!(
            check("<https://e.com/a__b> a__b\n"),
            [emphasis(1, 23, "__")]
        );
    }

    #[test]
    fn fr_7_destination_with_space() {
        assert_eq!(
            check("[a](my file.md) and [b](<my file.md>)\n"),
            [not_a_link(1, 1)]
        );
        assert_eq!(check("x\n\nリンク [a](b c)"), [not_a_link(3, 5)]);
    }

    #[test]
    fn fr_7_not_reported() {
        none("[a](file.md) [b](<my file.md>) [c](/u \"my title\")\n");
        none("[a] (b c) and (b c)\n");
        none("`[a](my file.md)`\n\n```\n[a](my file.md)\n```\n");
    }
}
