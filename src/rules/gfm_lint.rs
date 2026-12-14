//! Rule `gfm-lint` (spec `gfm-lint`): GitHub Flavored Markdown constructs that GFM reads
//! differently from what the writer most likely meant, in task lists, strikethrough,
//! autolinks, raw HTML and tables.

use std::ops::Range;
use std::sync::LazyLock;

use pulldown_cmark::{Event, Options, Parser, Tag};
use regex::Regex;

use crate::config::RuleConfig;
use crate::document::Document;
use crate::finding::{Finding, Severity};
use crate::rules::Rule;
use crate::rules::code_table_integrity::{candidate_tables, split_cells};
use crate::rules::markup_noise::start_tags;
use crate::rules::syntax_lint::{MARKUP, hides_text, literal_mask};

/// Builds a regex from a literal pattern of this file.
fn regex(pattern: &str) -> Regex {
    // Invariant: every caller passes a literal pattern that the unit tests exercise.
    Regex::new(pattern).expect("literal regex is valid")
}

/// FR-1, FR-2: a task list marker, well-formed or not, at the start of the text.
static MARKER: LazyLock<Regex> = LazyLock::new(|| regex(r"^\[ *[xX]? *\]"));
/// FR-3: a whole run of `~` in the mask of [`literal_mask`].
static TILDES: LazyLock<Regex> = LazyLock::new(|| regex("~+"));
/// FR-4: the scheme and the domain of a URL.
const DOMAIN: &str = r"https?://[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)+";
/// FR-4: a URL in the mask of [`url_mask`], before its end is trimmed. Mask bytes 0 and 1
/// are not text.
static URL: LazyLock<Regex> = LazyLock::new(|| regex(&format!(r"{DOMAIN}[^\s<\x00\x01]*")));
/// FR-4: a URL whose domain has two or more segments.
static HAS_DOMAIN: LazyLock<Regex> = LazyLock::new(|| regex(&format!("^{DOMAIN}")));
/// FR-4: an entity reference at the end of a URL.
static ENTITY: LazyLock<Regex> = LazyLock::new(|| regex("&[A-Za-z0-9]+;$"));
/// FR-6: a well-formed delimiter row cell, trimmed.
static CELL: LazyLock<Regex> = LazyLock::new(|| regex("^:?-+:?$"));

/// FR-5: the tag names that GFM filters.
const DISALLOWED: [&str; 9] = [
    "title",
    "textarea",
    "style",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "script",
    "plaintext",
];

/// The message of a bare URL finding (FR-4), which `--fix` repairs.
pub const BARE_URL: &str = "bare URL is a link only in GFM";

/// The `gfm-lint` rule: reports malformed task list markers (FR-1, FR-2), unmatched
/// strikethrough delimiters (FR-3), bare URLs (FR-4), HTML tags that GFM disallows (FR-5)
/// and malformed table delimiter rows (FR-6). Every finding is a warning; the rule has no
/// options (FR-7).
pub struct GfmLint;

impl Rule for GfmLint {
    fn id(&self) -> &'static str {
        "gfm-lint"
    }

    /// Returns the findings of FR-1 to FR-6 for `doc`, each at the position its FR names.
    fn check(&self, doc: &Document, _config: &RuleConfig) -> Vec<Finding> {
        let events = gfm_events(doc);
        let mask = literal_mask(doc, &events);
        let mut found: Vec<(usize, String)> = Vec::new();
        task_markers(doc, &mut found);
        let runs = TILDES.find_iter(&mask);
        for run in runs.filter(|run| matches!(run.len(), 2 | 3)) {
            let message = format!("unmatched strikethrough delimiter '{}'", run.as_str());
            found.push((run.start(), message));
        }
        let urls = urls(doc, &events, &url_mask(doc, &events, mask));
        found.extend(urls.iter().map(|url| (url.start, BARE_URL.to_string())));
        html_tags(doc, &mut found);
        delimiter_rows(doc, &mut found);
        found.sort();
        found
            .into_iter()
            .map(|(offset, message)| doc.finding_at(offset, Severity::Warning, message))
            .collect()
    }
}

/// The bare URLs of `doc` (FR-4) as byte ranges of its text, in file order. Each range
/// ends where FR-4 ends the URL, so `--fix` can wrap exactly that text in `<` and `>`.
pub fn bare_urls(doc: &Document) -> Vec<Range<usize>> {
    let events = gfm_events(doc);
    urls(
        doc,
        &events,
        &url_mask(doc, &events, literal_mask(doc, &events)),
    )
}

/// FR-4: `mask`, the [`literal_mask`] of `events`, with every character reference and
/// backslash escape of the prose copied back from the file, since both are part of a URL.
fn url_mask(doc: &Document, events: &[(Event<'_>, Range<usize>)], mask: String) -> String {
    let mut mask = mask.into_bytes();
    let mut hidden = false;
    for (event, range) in events {
        hidden = hides_text(event, hidden);
        // The mask starts with MARKUP only for prose text it did not keep as written: a
        // reference, or a character escaped by the `\` before it.
        if matches!(event, Event::Text(_)) && !hidden && mask[range.start] == MARKUP {
            let start = range.start - usize::from(doc.text[..range.start].ends_with('\\'));
            mask[start..range.end].copy_from_slice(&doc.text.as_bytes()[start..range.end]);
        }
    }
    // Whole characters of the file replace ASCII fill bytes, so this stays valid UTF-8.
    String::from_utf8_lossy(&mask).into_owned()
}

/// The events of the body read with GFM strikethrough, with file offsets. Only this rule
/// reads a GFM extension; `doc.events` stays strict CommonMark.
fn gfm_events(doc: &Document) -> Vec<(Event<'_>, Range<usize>)> {
    let start = doc.body_start;
    Parser::new_ext(&doc.text[start..], Options::ENABLE_STRIKETHROUGH)
        .into_offset_iter()
        .map(|(event, range)| (event, range.start + start..range.end + start))
        .collect()
}

/// FR-1, FR-2: checks the text that opens each list item. A marker that is part of a link
/// opens the item with a link event, not with text.
fn task_markers(doc: &Document, found: &mut Vec<(usize, String)>) {
    let mut events = doc.events.iter().peekable();
    while let Some((event, _)) = events.next() {
        if !matches!(event, Event::Start(Tag::Item)) {
            continue;
        }
        events.next_if(|(event, _)| matches!(event, Event::Start(Tag::Paragraph)));
        if let Some((Event::Text(_), range)) = events.peek() {
            found.extend(task_marker(&doc.text, range.start));
        }
    }
}

/// The FR-1 or FR-2 finding for the item text that starts at offset `at` of `text`.
fn task_marker(text: &str, at: usize) -> Option<(usize, String)> {
    // A `\` before the first text escapes it: `\[` is not a marker.
    if text[..at].ends_with('\\') {
        return None;
    }
    let marker = MARKER.find(&text[at..])?.as_str();
    let next = text[at + marker.len()..].chars().next();
    let spaced = next.is_none_or(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
    // Of the markers the pattern matches, only `[ ]`, `[x]` and `[X]` are three bytes long.
    match (marker.len() == 3, spaced) {
        (false, true) => Some((at, format!("malformed task list marker '{marker}'"))),
        (true, false) => {
            let message = format!("task list marker '{marker}' not followed by a space");
            Some((at, message))
        }
        _ => None,
    }
}

/// FR-4: the bare URLs in `mask`, the [`url_mask`] of `events`, as file ranges.
// shortcut: every URL is compared with every link, fine for the few links of a file; sort
// and merge the two lists if a file with thousands of both is ever slow.
fn urls(doc: &Document, events: &[(Event<'_>, Range<usize>)], mask: &str) -> Vec<Range<usize>> {
    let links: Vec<&Range<usize>> = events
        .iter()
        .filter(|(event, _)| is_link(event))
        .map(|(_, range)| range)
        .collect();
    URL.find_iter(mask)
        .filter(|url| after_boundary(&doc.text[..url.start()]))
        .filter(|url| !links.iter().any(|link| link.contains(&url.start())))
        .map(|url| (url.start(), trimmed(url.as_str())))
        .filter(|(_, url)| HAS_DOMAIN.is_match(url))
        .map(|(start, url)| start..start + url.len())
        .collect()
}

/// Whether `event` starts a link or an image, whose text GFM does not autolink.
fn is_link(event: &Event<'_>) -> bool {
    matches!(event, Event::Start(Tag::Link { .. } | Tag::Image { .. }))
}

/// FR-4: whether a URL may start after `before`, the file text up to it.
fn after_boundary(before: &str) -> bool {
    let last = before.chars().next_back();
    last.is_none_or(|c| c.is_whitespace() || "*_~(".contains(c))
}

/// FR-4: `url` without the characters that GFM removes from its end.
fn trimmed(mut url: &str) -> &str {
    loop {
        let extra_paren = url.matches(')').count() > url.matches('(').count();
        let shorter = url
            .strip_suffix(['?', '!', '.', ',', ':', '*', '_', '~'])
            .or_else(|| url.strip_suffix(')').filter(|_| extra_paren))
            .or_else(|| ENTITY.find(url).map(|entity| &url[..entity.start()]));
        match shorter {
            Some(shorter) => url = shorter,
            None => return url,
        }
    }
}

/// FR-5: the disallowed start tags of every HTML block and inline HTML.
fn html_tags(doc: &Document, found: &mut Vec<(usize, String)>) {
    for (event, range) in &doc.events {
        if !matches!(event, Event::Start(Tag::HtmlBlock) | Event::InlineHtml(_)) {
            continue;
        }
        let tags = start_tags(&doc.text[range.clone()]).into_iter();
        for (index, name) in tags.filter(|(_, name)| DISALLOWED.contains(&name.as_str())) {
            let message = format!("HTML tag '<{name}>' is disallowed in GFM");
            found.push((range.start + index, message));
        }
    }
}

/// FR-6: the delimiter rows of candidate tables that have a cell GFM does not accept.
fn delimiter_rows(doc: &Document, found: &mut Vec<(usize, String)>) {
    for table in candidate_tables(doc) {
        let line = table.start + 1;
        let row = doc.line(line);
        let cells = split_cells(row);
        if cells
            .iter()
            .any(|cell| !CELL.is_match(cell.trim_matches(' ')))
        {
            let indent = row.len() - row.trim_start_matches(' ').len();
            let message = "malformed delimiter row: not a table in GFM".to_string();
            found.push((doc.line_start(line) + indent, message));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Severity;

    const BARE: &str = "bare URL is a link only in GFM";
    const DELIMITER: &str = "malformed delimiter row: not a table in GFM";

    /// Findings of the rule for `text` as `(line, column, message)`, in contract C-17
    /// order; every one is a warning.
    fn check(text: &str) -> Vec<(usize, usize, String)> {
        let doc = Document::new(0, "a.md", text);
        let findings = GfmLint.check(&doc, &RuleConfig::defaults(&GfmLint));
        assert!(findings.iter().all(|f| f.severity == Severity::Warning));
        let mut found: Vec<_> = findings
            .into_iter()
            .map(|f| (f.line, f.column, f.message))
            .collect();
        found.sort();
        found
    }

    #[track_caller]
    fn none(text: &str) {
        assert_eq!(check(text), [], "input {text:?}");
    }

    fn f(line: usize, column: usize, message: &str) -> (usize, usize, String) {
        (line, column, message.to_string())
    }

    fn malformed(line: usize, column: usize, marker: &str) -> (usize, usize, String) {
        let message = format!("malformed task list marker '{marker}'");
        (line, column, message)
    }

    fn no_space(line: usize, column: usize, marker: &str) -> (usize, usize, String) {
        let message = format!("task list marker '{marker}' not followed by a space");
        (line, column, message)
    }

    fn strike(line: usize, column: usize, run: &str) -> (usize, usize, String) {
        let message = format!("unmatched strikethrough delimiter '{run}'");
        (line, column, message)
    }

    fn tag(line: usize, column: usize, name: &str) -> (usize, usize, String) {
        let message = format!("HTML tag '<{name}>' is disallowed in GFM");
        (line, column, message)
    }

    #[test]
    fn fr_7_has_no_options() {
        assert_eq!(GfmLint.id(), "gfm-lint");
        assert!(GfmLint.options().is_empty());
    }

    #[test]
    fn no_findings_for_empty_or_blank_input() {
        for text in ["", " ", "\n", " \n\t\n", "\r\n"] {
            none(text);
        }
    }

    #[test]
    fn code_that_looks_like_gfm_mistakes_is_not_reported() {
        let inner = "- [] a\n- [x]done\na ~~ b\nhttps://example.com/a\n<script>\n| a |\n| - - |\n";
        none(&format!("```text\n{inner}```\n"));
        none(&format!("~~~text\n{inner}~~~\n"));
        none("    - [] a\n    https://example.com/a\n    <script>\n");
        none("`- [] a` and `~~` and `https://example.com/a` and `<script>`\n");
    }

    // --- FR-1 ---

    #[test]
    fn fr_1_malformed_markers() {
        assert_eq!(
            check("- [] a\n- [ x ] b\n1. [  ] c\n- [ ] d\n- [X] e\n"),
            [
                malformed(1, 3, "[]"),
                malformed(2, 3, "[ x ]"),
                malformed(3, 4, "[  ]"),
            ]
        );
        assert_eq!(
            check("* [ X] a\n+ [x ] b\n1) [  X  ] c\n"),
            [
                malformed(1, 3, "[ X]"),
                malformed(2, 3, "[x ]"),
                malformed(3, 4, "[  X  ]"),
            ]
        );
    }

    #[test]
    fn fr_1_marker_followed_by_tab_or_end_of_line() {
        assert_eq!(check("- []\ta\n"), [malformed(1, 3, "[]")]);
        assert_eq!(check("- []\n"), [malformed(1, 3, "[]")]);
    }

    #[test]
    fn fr_1_line_endings() {
        assert_eq!(check("- [] a"), [malformed(1, 3, "[]")]);
        assert_eq!(
            check("- [] a\r\n- [ x ]\r\n"),
            [malformed(1, 3, "[]"), malformed(2, 3, "[ x ]")]
        );
    }

    #[test]
    fn fr_1_nested_and_quoted_list_items() {
        assert_eq!(check("- a\n  - [] b\n"), [malformed(2, 5, "[]")]);
        assert_eq!(check("> - [] a\n"), [malformed(1, 5, "[]")]);
    }

    #[test]
    fn fr_1_line_counts_frontmatter() {
        assert_eq!(check("---\nt: 1\n---\n- [] a\n"), [malformed(4, 3, "[]")]);
    }

    #[test]
    fn fr_1_not_reported() {
        for text in [
            // Followed by another character.
            "- [ x ]y\n",
            "- [](u.md)\n",
            // Not in a list item, or not at the start of its first paragraph.
            "[] a\n",
            "- text [] a\n",
            "- a\n\n  [] b\n",
            // Not a marker: more than one x, or another character.
            "- [xx] a\n",
            "- [xX] a\n",
            "- [y] a\n",
            "- [-] a\n",
            // Well-formed markers.
            "- [ ] a\n- [x] b\n- [X] c\n",
            // Part of a link: a shortcut reference.
            "- [ x ] a\n\n[x]: u.md\n",
            // Out of scope: no space after the list marker.
            "-[] a\n",
        ] {
            none(text);
        }
    }

    // --- FR-2 ---

    #[test]
    fn fr_2_marker_not_followed_by_a_space() {
        assert_eq!(
            check("- [x]done\n- [ ]todo\n- [x](u.md)\n- [x] ok\n- [x]\n"),
            [no_space(1, 3, "[x]"), no_space(2, 3, "[ ]")]
        );
        assert_eq!(check("1. [X]done"), [no_space(1, 4, "[X]")]);
        assert_eq!(check("- [x]完了\r\n"), [no_space(1, 3, "[x]")]);
    }

    #[test]
    fn fr_2_not_reported() {
        for text in [
            "- [x]\tok\n",
            "- [ ]\n",
            "- [ ](u.md)\n",
            "- [x][ref]\n\n[ref]: u.md\n",
            "[x]done\n",
            "- a [x]done\n",
        ] {
            none(text);
        }
    }

    // --- FR-3 ---

    #[test]
    fn fr_3_unmatched_delimiters() {
        assert_eq!(
            check("This ~~has a\n\nnew ~~ok~~ and ~~~not~~~ here.\n"),
            [
                strike(1, 6, "~~"),
                strike(3, 16, "~~~"),
                strike(3, 22, "~~~")
            ]
        );
        // Whitespace on both sides: opens and closes nothing.
        assert_eq!(check("a ~~ b\n"), [strike(1, 3, "~~")]);
        // A closer without an opener, and an opener after a matched pair.
        assert_eq!(check("a~~ b"), [strike(1, 2, "~~")]);
        assert_eq!(check("~~a~~ ~~b\r\n"), [strike(1, 7, "~~")]);
    }

    #[test]
    fn fr_3_column_is_counted_in_characters() {
        assert_eq!(check("日本 ~~語\n"), [strike(1, 4, "~~")]);
    }

    #[test]
    fn fr_3_not_reported() {
        for text in [
            "~~done~~ and ~5 and \\~\\~x and `~~`\n\n~~~text\n~~\n~~~\n",
            "~~取り消し~~\n",
            // Not a run of two or three.
            "a ~ b\n",
            "a ~~~~ b\n",
        ] {
            none(text);
        }
    }

    // --- FR-4 ---

    #[test]
    fn fr_4_bare_urls() {
        assert_eq!(
            check("See https://example.com/a. And (https://example.com/b) too.\n"),
            [f(1, 5, BARE), f(1, 33, BARE)]
        );
        assert_eq!(check("http://example.com"), [f(1, 1, BARE)]);
        assert_eq!(
            check("a\r\nhttps://a_b.example-1.com/x\r\n"),
            [f(2, 1, BARE)]
        );
        assert_eq!(check("日本語 https://example.com/a\n"), [f(1, 5, BARE)]);
    }

    #[test]
    fn fr_4_after_emphasis_or_strikethrough_delimiters() {
        assert_eq!(check("*https://example.com/a*\n"), [f(1, 2, BARE)]);
        assert_eq!(check("_https://example.com/a_\n"), [f(1, 2, BARE)]);
        // The trailing `~~` is not part of the URL, so the strikethrough is matched.
        assert_eq!(check("~~https://example.com/a~~\n"), [f(1, 3, BARE)]);
    }

    #[test]
    fn fr_4_not_reported() {
        for text in [
            "<https://example.com/c> and [d](https://example.com/d) and [https://example.com/e](e.md) and `https://example.com/f` and xhttps://example.com/g and http://localhost/h\n",
            // Other schemes and `www.` are out of scope.
            "ftp://example.com/a and www.example.com\n",
            // Not after whitespace, `*`, `_`, `~` or `(`.
            "see:https://example.com/a\n",
        ] {
            none(text);
        }
    }

    #[test]
    fn fr_4_references_and_escapes_are_part_of_the_url() {
        let text = "See https://example.com/a?b=1&amp;c=2 and https://example.com/a\\_b and https://example.com/a>b here\n";
        assert_eq!(check(text), [f(1, 5, BARE), f(1, 43, BARE), f(1, 72, BARE)]);
        let doc = Document::new(0, "a.md", text);
        let urls: Vec<_> = bare_urls(&doc).into_iter().map(|u| &text[u]).collect();
        assert_eq!(
            urls,
            [
                "https://example.com/a?b=1&amp;c=2",
                "https://example.com/a\\_b",
                "https://example.com/a>b"
            ]
        );
    }

    #[test]
    fn fr_4_url_in_a_table_cell_runs_over_the_pipe() {
        let text = "| a | b |\n|---|---|\n| https://example.com/a| x |\n";
        assert_eq!(check(text), [f(3, 3, BARE)]);
        let doc = Document::new(0, "a.md", text);
        assert_eq!(&text[bare_urls(&doc)[0].clone()], "https://example.com/a|");
    }

    #[test]
    fn fr_4_domain_must_keep_two_segments_after_the_removal() {
        none("https://a.__\n");
        none("See https://a._ here\r\n");
        assert_eq!(
            check("See https://a.__ and https://example.com/*a* here.\n"),
            [f(1, 22, BARE)]
        );
        assert_eq!(check("https://a.b_"), [f(1, 1, BARE)]);
    }

    // --- FR-5 ---

    #[test]
    fn fr_5_disallowed_tags() {
        assert_eq!(
            check("<script>alert(1)</script>\n\nA <XMP> and <em>b</em>.\n"),
            [tag(1, 1, "script"), tag(3, 3, "xmp")]
        );
        assert_eq!(check("<iframe src=\"x\"></iframe>"), [tag(1, 1, "iframe")]);
        assert_eq!(
            check("<div>\r\n<Title>t</Title>\r\n</div>\r\n"),
            [tag(2, 1, "title")]
        );
    }

    #[test]
    fn fr_5_every_disallowed_name() {
        for name in [
            "title",
            "textarea",
            "style",
            "xmp",
            "iframe",
            "noembed",
            "noframes",
            "script",
            "plaintext",
        ] {
            assert_eq!(check(&format!("a <{name}> b\n")), [tag(1, 3, name)]);
        }
    }

    #[test]
    fn fr_5_not_reported() {
        for text in [
            // End tags and other tags.
            "a </script> b\n",
            "<div>\n</style>\n</div>\n",
            "a <em>b</em> <scripts> <titles>\n",
            // Not HTML: escaped.
            "a \\<script> b\n",
        ] {
            none(text);
        }
    }

    // --- FR-6 ---

    #[test]
    fn fr_6_malformed_delimiter_row() {
        assert_eq!(
            check("| a | b |\n| - - | :-: |\n| 1 | 2 |\n\n| c | d |\n|:--|--:|\n| 1 | 2 |\n"),
            [f(2, 1, DELIMITER)]
        );
        assert_eq!(check("| a | b |\n|---|::|"), [f(2, 1, DELIMITER)]);
        assert_eq!(check("a | b\r\n-- | :\r\n"), [f(2, 1, DELIMITER)]);
    }

    #[test]
    fn fr_6_reported_once_at_the_first_non_space_character() {
        assert_eq!(check("  | a | b |\n  | - - | : |\n"), [f(2, 3, DELIMITER)]);
    }

    #[test]
    fn fr_6_not_reported() {
        for text in [
            "| a | b |\n|---|---|\n",
            "| a | b | c | d |\n| - | :- | -: | :-: |\n| 1 | 2 | 3 | 4 |\n",
            "a | b\n--|--\n",
            // Not a candidate table: no delimiter row directly after the header.
            "| a | b |\n\n| - - | : |\n",
            "```text\n| a | b |\n|---|::|\n```\n",
        ] {
            none(text);
        }
    }
}
