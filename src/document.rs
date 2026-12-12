//! The document model shared by every rule (contract C-29 to C-32).
//!
//! A [`Document`] is one input file, parsed once: its lines, its frontmatter, the
//! CommonMark events of its body with offsets into the whole file, its prose blocks
//! and its headings. Everything here is pure: no file or process I/O.

use std::ops::Range;

use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::finding::{Finding, Severity};

/// Returns the CommonMark parser every rule uses: `pulldown-cmark` with no extension
/// enabled, so the input is read strictly by CommonMark.
pub fn parser(markdown: &str) -> Parser<'_> {
    Parser::new(markdown)
}

/// The syntax of a frontmatter block (contract C-29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontmatterKind {
    /// Delimited by `---`.
    Yaml,
    /// Delimited by `+++`.
    Toml,
}

/// A frontmatter block that starts on line 1 (contract C-29).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frontmatter {
    /// YAML or TOML, from the delimiter on line 1.
    pub kind: FrontmatterKind,
    /// The lines between the delimiters, line endings included. Its first line is line 2
    /// of the file. Empty when the block is not closed.
    pub text: String,
    /// `false` when no later line repeats the delimiter. The whole file is then the body.
    pub closed: bool,
}

/// A heading of the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// Level 1 to 6.
    pub level: u8,
    /// 1-based line of the heading's first line.
    pub line: usize,
    /// 1-based line of its last line (the underline of a setext heading).
    pub end_line: usize,
    /// Its plain text: the text and code spans, without markup.
    pub text: String,
    /// `true` for a setext heading (underlined with `=` or `-`), `false` for ATX (`#`).
    pub setext: bool,
    /// Byte range of the heading in the file.
    pub range: Range<usize>,
}

/// The prose of one paragraph, heading or list item (contract C-30): its text events
/// joined, with soft and hard line breaks as `\n`. Code spans, inline HTML and link
/// destinations are left out. A table (a row with `|` followed by a delimiter row such as
/// `|---|---|`) gives one block per cell, since CommonMark itself has no tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProseBlock {
    /// The heading level when the block is a heading.
    pub heading: Option<u8>,
    /// The prose text.
    pub text: String,
    /// For each byte of `text`, the file offset of the character it belongs to.
    offsets: Vec<usize>,
}

impl ProseBlock {
    /// The file offset of the character at byte `index` of [`ProseBlock::text`]. An index
    /// at or past the end gives the offset of the last character.
    pub fn offset(&self, index: usize) -> usize {
        let last = self.offsets.last().copied().unwrap_or(0);
        self.offsets.get(index).copied().unwrap_or(last)
    }

    /// The sentences of the block (contract C-31) as byte ranges of [`ProseBlock::text`].
    ///
    /// A sentence ends at `。`, `！`, `？`, `!`, `?`, at `.` followed by whitespace, or at the
    /// end of the block. Each range starts at the sentence's first non-whitespace character
    /// and includes its terminal punctuation. Whitespace-only pieces are dropped.
    pub fn sentences(&self) -> Vec<Range<usize>> {
        let mut sentences = Vec::new();
        let mut start = 0;
        let mut chars = self.text.char_indices().peekable();
        while let Some((index, ch)) = chars.next() {
            let next = chars.peek().map(|&(_, next)| next);
            if ends_sentence(ch, next) {
                let end = index + ch.len_utf8();
                push_sentence(&self.text, start..end, &mut sentences);
                start = end;
            }
        }
        push_sentence(&self.text, start..self.text.len(), &mut sentences);
        sentences
    }
}

/// Whether `ch` ends a sentence, given the character after it. A run of terminators
/// (`!?`) ends the sentence only at its last character.
fn ends_sentence(ch: char, next: Option<char>) -> bool {
    let terminal = |c: char| matches!(c, '。' | '！' | '？' | '!' | '?');
    match ch {
        '.' => next.is_none_or(char::is_whitespace),
        _ if terminal(ch) => !next.is_some_and(terminal),
        _ => false,
    }
}

/// Pushes `range` of `text` without its leading whitespace, unless nothing is left.
fn push_sentence(text: &str, range: Range<usize>, sentences: &mut Vec<Range<usize>>) {
    let piece = &text[range.clone()];
    let trimmed = piece.trim_start();
    if !trimmed.is_empty() {
        sentences.push(range.end - trimmed.len()..range.end);
    }
}

/// One input file, parsed.
#[derive(Debug, Clone)]
pub struct Document {
    /// Index of the file in lint order (contract C-7).
    pub index: usize,
    /// Displayed path (contract C-6). It also locates the file on disk, relative to the
    /// current directory.
    pub path: String,
    /// The whole file.
    pub text: String,
    /// The frontmatter block, if line 1 opens one.
    pub frontmatter: Option<Frontmatter>,
    /// Byte offset where the Markdown body starts (after closed frontmatter, else 0).
    pub body_start: usize,
    /// The CommonMark events of the body. Ranges are byte offsets into [`Document::text`].
    pub events: Vec<(Event<'static>, Range<usize>)>,
    /// The prose blocks of the body, in document order.
    pub prose: Vec<ProseBlock>,
    /// The headings of the body, in document order.
    pub headings: Vec<Heading>,
    line_starts: Vec<usize>,
}

impl Document {
    /// Parses `text` as the file shown as `path`, the `index`-th file of the run.
    ///
    /// # Examples
    /// ```
    /// let doc = md_lint::document::Document::new(0, "a.md", "# A\n\ntext\n");
    /// assert_eq!(doc.headings[0].text, "A");
    /// assert_eq!(doc.position(5), (3, 1));
    /// ```
    pub fn new(index: usize, path: &str, text: &str) -> Document {
        let line_starts = line_starts(text);
        let (frontmatter, body_start) = split_frontmatter(text);
        let events: Vec<_> = parser(&text[body_start..])
            .into_offset_iter()
            .map(|(event, range)| {
                let range = range.start + body_start..range.end + body_start;
                (event.into_static(), range)
            })
            .collect();
        let mut doc = Document {
            index,
            path: path.to_string(),
            text: text.to_string(),
            frontmatter,
            body_start,
            prose: prose_blocks(&events),
            headings: Vec::new(),
            events,
            line_starts,
        };
        doc.headings = headings(&doc);
        doc
    }

    /// Number of lines in the file. A final line feed does not start another line.
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// The text of the 1-based line `number` without its line ending (LF or CRLF,
    /// contract C-9). A number out of range gives `""`.
    pub fn line(&self, number: usize) -> &str {
        let Some(&start) = number.checked_sub(1).and_then(|i| self.line_starts.get(i)) else {
            return "";
        };
        let end = self
            .line_starts
            .get(number)
            .copied()
            .unwrap_or(self.text.len());
        let line = &self.text[start..end];
        let line = line.strip_suffix('\n').unwrap_or(line);
        line.strip_suffix('\r').unwrap_or(line)
    }

    /// Byte offset of the start of the 1-based line `number`; the file length when the
    /// number is out of range.
    pub fn line_start(&self, number: usize) -> usize {
        let start = number.checked_sub(1).and_then(|i| self.line_starts.get(i));
        start.copied().unwrap_or(self.text.len())
    }

    /// The 1-based line of the first body line (1 without frontmatter).
    pub fn body_first_line(&self) -> usize {
        self.position(self.body_start).0
    }

    /// Converts a byte offset into a 1-based `(line, column)`, the column counted in
    /// characters (contract C-15, C-16). An offset inside a character counts as that character.
    pub fn position(&self, offset: usize) -> (usize, usize) {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self
            .line_starts
            .partition_point(|&start| start <= offset)
            .max(1);
        let start = self.line_starts.get(line - 1).copied().unwrap_or(0);
        let column = self.text[start..offset].chars().count();
        (line, column + 1)
    }

    /// Builds a finding at a 1-based line and column. The rule ID is left empty for the runner.
    pub fn finding(
        &self,
        line: usize,
        column: usize,
        severity: Severity,
        message: impl Into<String>,
    ) -> Finding {
        Finding {
            file: self.index,
            path: self.path.clone(),
            line,
            column,
            severity,
            rule: "",
            message: message.into(),
        }
    }

    /// Builds a finding at a byte offset of the file (see [`Document::position`]).
    pub fn finding_at(
        &self,
        offset: usize,
        severity: Severity,
        message: impl Into<String>,
    ) -> Finding {
        let (line, column) = self.position(offset);
        self.finding(line, column, severity, message)
    }

    /// The body of the `index`-th heading's section (contract C-32) as an inclusive range of
    /// 1-based lines: from the line after the heading to the line before the next heading of
    /// any level, or the last line of the file. The range is empty (`start > end`) when no
    /// line lies between them, and for an index out of range.
    pub fn section_body(&self, index: usize) -> (usize, usize) {
        let Some(heading) = self.headings.get(index) else {
            return (1, 0);
        };
        let next = self.headings.get(index + 1);
        let end = next.map_or(self.line_count(), |next| next.line - 1);
        (heading.end_line + 1, end)
    }
}

/// Byte offsets of the start of every line. A final line feed starts no extra line.
fn line_starts(text: &str) -> Vec<usize> {
    let after_feeds = text.match_indices('\n').map(|(index, _)| index + 1);
    std::iter::once(0)
        .chain(after_feeds)
        .filter(|&start| start < text.len() || start == 0)
        .collect()
}

/// Splits frontmatter from the body (contract C-29). Returns the frontmatter, if line 1
/// opens one, and the byte offset where the body starts.
fn split_frontmatter(text: &str) -> (Option<Frontmatter>, usize) {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next().unwrap_or("");
    let delimiter = first.trim_end_matches(['\n', '\r']);
    let kind = match delimiter {
        "---" => FrontmatterKind::Yaml,
        "+++" => FrontmatterKind::Toml,
        _ => return (None, 0),
    };
    let mut offset = first.len();
    for line in lines {
        if line.trim_end_matches(['\n', '\r']) == delimiter {
            let text = text[first.len()..offset].to_string();
            let frontmatter = Frontmatter {
                kind,
                text,
                closed: true,
            };
            return (Some(frontmatter), offset + line.len());
        }
        offset += line.len();
    }
    let frontmatter = Frontmatter {
        kind,
        text: String::new(),
        closed: false,
    };
    (Some(frontmatter), 0)
}

/// Whether a tag is inline markup, which does not end a prose block.
fn is_inline(tag: &Tag<'_>) -> bool {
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

/// Whether an end tag closes inline markup.
fn is_inline_end(tag: &TagEnd) -> bool {
    matches!(
        tag,
        TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::Link
            | TagEnd::Image
    )
}

/// Whether `line` is a table delimiter row: only `|`, `-`, `:` and spaces, with at least
/// one `-` and one `|`.
fn is_delimiter_row(line: &str) -> bool {
    let allowed = |ch: char| matches!(ch, '|' | '-' | ':' | ' ');
    line.chars().all(allowed) && line.contains('-') && line.contains('|')
}

/// The byte index of the header row when the block's lines hold a table: a line with a
/// `|` directly followed by a delimiter row. CommonMark has no tables, so a table reaches
/// the prose as an ordinary paragraph.
fn table_start(block: &ProseBlock) -> Option<usize> {
    let mut start = 0;
    let mut lines = block.text.split('\n').peekable();
    while let Some(line) = lines.next() {
        let next = lines.peek().copied().unwrap_or("");
        if line.contains('|') && is_delimiter_row(next) {
            return Some(start);
        }
        start += line.len() + 1;
    }
    None
}

/// Collects prose blocks while walking the events.
#[derive(Default)]
struct ProseBuilder {
    blocks: Vec<ProseBlock>,
    text: String,
    offsets: Vec<usize>,
    heading: Option<u8>,
    in_code: bool,
}

impl ProseBuilder {
    /// Ends the current block and keeps it when it has text.
    fn flush(&mut self) {
        let text = std::mem::take(&mut self.text);
        let offsets = std::mem::take(&mut self.offsets);
        if !text.is_empty() {
            let heading = self.heading;
            let block = ProseBlock {
                heading,
                text,
                offsets,
            };
            match table_start(&block) {
                Some(row) if heading.is_none() => self.push_table(&block, row),
                _ => self.blocks.push(block),
            }
        }
    }

    /// Pushes a paragraph that holds a table: the lines before the header row as one block,
    /// then every cell as its own block (contract C-30, C-31). The delimiter row is dropped.
    /// `row` is the byte index of the header row in the block's text.
    fn push_table(&mut self, block: &ProseBlock, row: usize) {
        self.push_slice(block, 0..row);
        let mut start = row;
        for (number, line) in block.text[row..].split('\n').enumerate() {
            if number != 1 {
                let mut cell = start;
                for part in line.split('|') {
                    self.push_slice(block, cell..cell + part.len());
                    cell += part.len() + 1;
                }
            }
            start += line.len() + 1;
        }
    }

    /// Pushes the part of `block` at `range` as a block of its own, trimmed; nothing when
    /// it is blank.
    fn push_slice(&mut self, block: &ProseBlock, range: Range<usize>) {
        let piece = &block.text[range.clone()];
        let trimmed = piece.trim();
        if trimmed.is_empty() {
            return;
        }
        let start = range.start + (piece.len() - piece.trim_start().len());
        let end = start + trimmed.len();
        self.blocks.push(ProseBlock {
            heading: None,
            text: trimmed.to_string(),
            offsets: block.offsets[start..end].to_vec(),
        });
    }

    /// Appends text found at `range`. When the text equals its source byte for byte, each
    /// character maps to its own offset; otherwise (an entity or escape) all map to the start.
    fn push(&mut self, text: &str, range: &Range<usize>) {
        let exact = text.len() == range.len();
        for (index, ch) in text.char_indices() {
            let offset = if exact {
                range.start + index
            } else {
                range.start
            };
            self.offsets
                .extend(std::iter::repeat_n(offset, ch.len_utf8()));
        }
        self.text.push_str(text);
    }

    /// Handles the start of a block-level tag.
    fn start(&mut self, tag: &Tag<'_>) {
        self.flush();
        self.in_code = matches!(tag, Tag::CodeBlock(_));
        self.heading = match tag {
            Tag::Heading { level, .. } => Some(*level as u8),
            _ => None,
        };
    }

    /// Handles one event.
    fn event(&mut self, event: &Event<'_>, range: &Range<usize>) {
        match event {
            Event::Start(tag) if !is_inline(tag) => self.start(tag),
            Event::End(tag) if !is_inline_end(tag) => {
                self.flush();
                self.in_code = false;
                self.heading = None;
            }
            Event::Text(text) if !self.in_code => self.push(text, range),
            Event::SoftBreak | Event::HardBreak => self.push("\n", &(range.start..range.start + 1)),
            _ => {}
        }
    }
}

/// Builds the prose blocks of a body from its events.
fn prose_blocks(events: &[(Event<'static>, Range<usize>)]) -> Vec<ProseBlock> {
    let mut builder = ProseBuilder::default();
    for (event, range) in events {
        builder.event(event, range);
    }
    builder.flush();
    builder.blocks
}

/// Builds the headings of a document from its events.
fn headings(doc: &Document) -> Vec<Heading> {
    let mut headings: Vec<Heading> = Vec::new();
    let mut open = false;
    for (event, range) in &doc.events {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                headings.push(new_heading(doc, *level as u8, range));
                open = true;
            }
            Event::End(TagEnd::Heading(_)) => open = false,
            Event::Text(text) | Event::Code(text) if open => push_heading_text(&mut headings, text),
            Event::SoftBreak | Event::HardBreak if open => push_heading_text(&mut headings, " "),
            _ => {}
        }
    }
    headings
}

/// Appends plain text to the heading being read.
fn push_heading_text(headings: &mut [Heading], text: &str) {
    if let Some(heading) = headings.last_mut() {
        heading.text.push_str(text);
    }
}

/// Creates a heading with empty text from the range of its start event.
fn new_heading(doc: &Document, level: u8, range: &Range<usize>) -> Heading {
    let source = doc.text[range.clone()].trim_end();
    let line = doc.position(range.start).0;
    let end_line = doc.position(range.start + source.len().saturating_sub(1)).0;
    Heading {
        level,
        line,
        end_line,
        text: String::new(),
        setext: source.contains('\n'),
        range: range.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Document {
        Document::new(0, "a.md", text)
    }

    fn sentences(text: &str) -> Vec<String> {
        let doc = doc(text);
        let block = &doc.prose[0];
        block
            .sentences()
            .into_iter()
            .map(|range| block.text[range].to_string())
            .collect()
    }

    #[test]
    fn c_9_lines_strip_lf_and_crlf() {
        let doc = doc("a\r\nb\nc");
        assert_eq!(doc.line_count(), 3);
        assert_eq!((doc.line(1), doc.line(2), doc.line(3)), ("a", "b", "c"));
        assert_eq!(doc.line(0), "");
        assert_eq!(doc.line(4), "");
    }

    #[test]
    fn empty_and_whitespace_documents() {
        let empty = doc("");
        assert_eq!(empty.line_count(), 1);
        assert_eq!(empty.position(0), (1, 1));
        assert!(empty.prose.is_empty() && empty.headings.is_empty());
        assert!(doc(" \n\n").prose.is_empty());
    }

    #[test]
    fn c_15_c_16_position_counts_lines_and_characters() {
        let doc = doc("あい\nうえお\n");
        assert_eq!(doc.position(0), (1, 1));
        assert_eq!(doc.position(3), (1, 2));
        assert_eq!(doc.position(7), (2, 1));
        assert_eq!(doc.position(13), (2, 3));
        assert_eq!(doc.line_start(2), 7);
    }

    #[test]
    fn c_29_yaml_frontmatter_is_split_from_the_body() {
        let doc = doc("---\ntitle: a\n---\n# A\n");
        let frontmatter = doc.frontmatter.clone().unwrap();
        assert_eq!(frontmatter.kind, FrontmatterKind::Yaml);
        assert_eq!(frontmatter.text, "title: a\n");
        assert!(frontmatter.closed);
        assert_eq!(doc.body_first_line(), 4);
        assert_eq!(doc.headings[0].line, 4);
    }

    #[test]
    fn c_29_toml_and_crlf_frontmatter() {
        let doc = doc("+++\r\na = 1\r\n+++\r\nx\r\n");
        let frontmatter = doc.frontmatter.clone().unwrap();
        assert_eq!(frontmatter.kind, FrontmatterKind::Toml);
        assert_eq!(frontmatter.text, "a = 1\r\n");
        assert_eq!(doc.prose[0].text, "x");
    }

    #[test]
    fn c_29_unclosed_frontmatter_leaves_the_whole_file_as_body() {
        let doc = doc("---\ntitle: a\n# A\n");
        let frontmatter = doc.frontmatter.clone().unwrap();
        assert!(!frontmatter.closed);
        assert_eq!(doc.body_start, 0);
    }

    #[test]
    fn c_29_delimiter_not_on_line_1_is_not_frontmatter() {
        assert!(doc("\n---\na: 1\n---\n").frontmatter.is_none());
        assert!(doc("--- \nx\n---\n").frontmatter.is_none());
    }

    #[test]
    fn c_30_prose_skips_code_html_and_destinations() {
        let doc =
            doc("a `code` [link](dest.md) <b>x</b>\n\n```\nfenced\n```\n\n<div>\nhtml\n</div>\n");
        let texts: Vec<_> = doc.prose.iter().map(|block| block.text.as_str()).collect();
        assert_eq!(texts, ["a  link x"]);
    }

    #[test]
    fn c_30_prose_blocks_cover_headings_items_and_quotes() {
        let doc = doc("# H\n\n- item\n\n> quote\n");
        let blocks: Vec<_> = doc
            .prose
            .iter()
            .map(|b| (b.heading, b.text.as_str()))
            .collect();
        assert_eq!(blocks, [(Some(1), "H"), (None, "item"), (None, "quote")]);
    }

    #[test]
    fn prose_offsets_map_back_to_the_file() {
        let doc = doc("- あ*い*\n  う\n");
        let block = &doc.prose[0];
        assert_eq!(block.text, "あい\nう");
        assert_eq!(doc.position(block.offset(0)), (1, 3));
        assert_eq!(doc.position(block.offset(3)), (1, 5));
        assert_eq!(doc.position(block.offset(7)), (2, 3));
        assert_eq!(doc.position(block.offset(99)), (2, 3));
    }

    #[test]
    fn c_31_sentences_end_at_terminators() {
        assert_eq!(
            sentences("これは。それは！ What? Yes. v1.2 ok"),
            ["これは。", "それは！", "What?", "Yes.", "v1.2 ok"]
        );
    }

    #[test]
    fn c_31_sentences_keep_terminator_runs_and_trim_start() {
        assert_eq!(sentences("Really?! Ok.\nNext"), ["Really?!", "Ok.", "Next"]);
        let doc = doc("A.  B.");
        assert_eq!(doc.prose[0].sentences(), [0..2, 4..6]);
    }

    #[test]
    fn headings_have_level_lines_text_and_style() {
        let doc = doc("# A `b`\n\nText\n===\n\n## *C*\n");
        let got: Vec<_> = doc
            .headings
            .iter()
            .map(|h| (h.level, h.line, h.end_line, h.text.as_str(), h.setext))
            .collect();
        assert_eq!(
            got,
            [
                (1, 1, 1, "A b", false),
                (1, 3, 4, "Text", true),
                (2, 6, 6, "C", false)
            ]
        );
    }

    #[test]
    fn headings_setext_text_starting_with_hash_and_line_breaks() {
        let doc = doc("#foo\n===\n\nA\nB\n---\n");
        let got: Vec<_> = doc
            .headings
            .iter()
            .map(|h| (h.text.as_str(), h.setext))
            .collect();
        assert_eq!(got, [("#foo", true), ("A B", true)]);
    }

    #[test]
    fn c_30_c_31_table_cells_are_separate_prose_blocks() {
        let doc = doc("intro\n| a | b |\n|---|---|\n| One. Two | x |\n");
        let texts: Vec<_> = doc.prose.iter().map(|block| block.text.as_str()).collect();
        assert_eq!(texts, ["intro", "a", "b", "One. Two", "x"]);
        assert_eq!(doc.position(doc.prose[3].offset(0)), (4, 3));
        assert_eq!(doc.position(doc.prose[4].offset(0)), (4, 14));
    }

    #[test]
    fn position_inside_a_character_floors_to_it() {
        let doc = doc("あい\n");
        assert_eq!(doc.position(1), (1, 1));
        assert_eq!(doc.position(4), (1, 2));
    }

    #[test]
    fn headings_ignore_code_blocks() {
        assert!(doc("```\n# A\n```\n").headings.is_empty());
    }

    #[test]
    fn c_32_section_body_is_the_lines_up_to_the_next_heading() {
        let doc = doc("pre\n# A\na\nb\n## B\n# C\nc");
        assert_eq!(doc.section_body(0), (3, 4));
        assert_eq!(doc.section_body(1), (6, 5));
        assert_eq!(doc.section_body(2), (7, 7));
        assert_eq!(doc.section_body(3), (1, 0));
    }

    #[test]
    fn finding_at_uses_position() {
        let doc = doc("a\nあb\n");
        let finding = doc.finding_at(5, Severity::Warning, "m");
        assert_eq!((finding.line, finding.column, finding.rule), (2, 2, ""));
        assert_eq!(finding.path, "a.md");
    }
}
