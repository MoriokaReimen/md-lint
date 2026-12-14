//! Rule `markup-noise` (spec: `specs/markup-noise/requirement.md`).

use std::ops::Range;
use std::sync::LazyLock;

use pulldown_cmark::{CodeBlockKind, Event, Tag, TagEnd};
use regex::Regex;

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `markup-noise` rule: reports blank-line runs, repeated symbols, HTML tags, empty
/// links and images, and large HTML comments. Every finding is a warning.
pub struct MarkupNoise;

/// The characters whose repetition FR-3 reports.
const SYMBOLS: &str = "!?*~=-_#+★☆■□◆◇●○◎※！？♪";

/// An HTML comment (group 1; it runs to the end of the text when unclosed) or a start tag
/// (group 2 is its name). Quoted attribute values may hold `>`.
static HTML_ITEM: LazyLock<Regex> = LazyLock::new(|| {
    // Invariant: the pattern is a literal that the regex crate accepts (covered by tests).
    Regex::new(
        r#"(?s)(<!--.*?(?:-->|\z))|<([A-Za-z][A-Za-z0-9-]*)(?:[\s/](?:[^>"']|"[^"]*"|'[^']*')*)?>"#,
    )
    .expect("literal pattern is valid")
});

impl Rule for MarkupNoise {
    fn id(&self) -> &'static str {
        "markup-noise"
    }

    fn options(&self) -> &'static [OptionSpec] {
        const fn integer(name: &'static str, default: &'static str) -> OptionSpec {
            let kind = OptionKind::Integer;
            OptionSpec {
                name,
                kind,
                default,
            }
        }
        const OPTIONS: [OptionSpec; 3] = [
            integer("max_blank_lines", "2"),
            integer("min_symbol_run", "4"),
            integer("max_comment_lines", "3"),
        ];
        &OPTIONS
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let mut findings = blank_runs(doc, config.limit("max_blank_lines"));
        let min = config.limit("min_symbol_run");
        for block in &doc.prose {
            for (index, symbol, count) in symbol_runs(&block.text, min) {
                let message = format!("repeated symbol '{symbol}' ({count} times)");
                findings.push(doc.finding_at(block.offset(index), Severity::Warning, message));
            }
        }
        let max_comment = config.limit("max_comment_lines");
        for (index, (event, range)) in doc.events.iter().enumerate() {
            match event {
                Event::Start(Tag::HtmlBlock) | Event::InlineHtml(_) => {
                    findings.extend(html_findings(doc, range, max_comment));
                }
                Event::Start(Tag::Link { dest_url, .. }) => {
                    findings.extend(link_findings(doc, index, dest_url.is_empty()));
                }
                Event::Start(Tag::Image { dest_url, .. }) if dest_url.is_empty() => {
                    findings.push(warning(doc, range.start, "image with empty source"));
                }
                _ => {}
            }
        }
        findings
    }
}

/// A warning at byte `offset` of the file.
fn warning(doc: &Document, offset: usize, message: &str) -> Finding {
    doc.finding_at(offset, Severity::Warning, message)
}

/// FR-1: the runs of more than `max` blank body lines outside fenced code blocks.
fn blank_runs(doc: &Document, max: usize) -> Vec<Finding> {
    let fences: Vec<&Range<usize>> = doc
        .events
        .iter()
        .filter(|(event, _)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_)))
            )
        })
        .map(|(_, range)| range)
        .collect();
    let mut findings = Vec::new();
    let mut run = 0;
    // One line past the end closes a run that reaches the end of the file.
    for number in doc.body_first_line()..=doc.line_count() + 1 {
        let start = doc.line_start(number);
        // Choice: a blank line is read as in CommonMark (only spaces and tabs).
        let blank = (doc.body_start..doc.text.len()).contains(&start)
            && doc.line(number).trim_matches([' ', '\t']).is_empty()
            && !fences.iter().any(|fence| fence.contains(&start));
        if blank {
            run += 1;
            continue;
        }
        if run > max {
            let message = format!("too many consecutive blank lines ({run})");
            findings.push(doc.finding(number - run, 1, Severity::Warning, message));
        }
        run = 0;
    }
    findings
}

/// FR-5 and FR-9 for the HTML block or inline HTML at `range` of the file.
fn html_findings(doc: &Document, range: &Range<usize>, max_comment: usize) -> Vec<Finding> {
    let html = &doc.text[range.clone()];
    let tags = start_tags(html).into_iter().map(|(index, name)| {
        let message = format!("HTML tag '<{name}>'");
        warning(doc, range.start + index, &message)
    });
    let large = comments(html)
        .into_iter()
        .filter(|&(_, lines)| lines > max_comment);
    let large = large.map(|(index, lines)| {
        let message = format!("large HTML comment ({lines} lines)");
        warning(doc, range.start + index, &message)
    });
    tags.chain(large).collect()
}

/// FR-6 and FR-7 for the link whose start event is `doc.events[index]`.
fn link_findings(doc: &Document, index: usize, empty_destination: bool) -> Vec<Finding> {
    let start = doc.events[index].1.start;
    let inside = doc.events[index + 1..]
        .iter()
        .map(|(event, _)| event)
        .take_while(|event| !matches!(event, Event::End(TagEnd::Link)));
    // Choice: link text is its text and code spans; inline HTML is not text.
    let mut has_text = false;
    for event in inside {
        has_text |= match event {
            Event::Text(text) | Event::Code(text) => !text.trim().is_empty(),
            Event::Start(Tag::Image { .. }) => true,
            _ => false,
        };
    }
    let mut findings = Vec::new();
    if empty_destination {
        findings.push(warning(doc, start, "link with empty destination"));
    }
    if !has_text {
        findings.push(warning(doc, start, "link with empty text"));
    }
    findings
}

/// Finds the runs of FR-3 in one prose text: at least `min` consecutive identical
/// characters from the FR-3 symbol set. A line break ends a run.
///
/// Returns `(byte index of the run's first character in text, the character, run length
/// in characters)` for each run, in text order.
fn symbol_runs(text: &str, min: usize) -> Vec<(usize, char, usize)> {
    let mut runs: Vec<(usize, char, usize)> = Vec::new();
    let mut previous = None;
    for (index, ch) in text.char_indices() {
        let symbol = SYMBOLS.contains(ch);
        match runs.last_mut() {
            // A symbol equal to the character before it continues the last run pushed.
            Some(run) if symbol && previous == Some(ch) => run.2 += 1,
            _ if symbol => runs.push((index, ch, 1)),
            _ => {}
        }
        previous = Some(ch);
    }
    runs.retain(|run| run.2 >= min);
    runs
}

/// Finds the HTML start tags of FR-5 in the raw text of an HTML block or inline HTML.
/// End tags, comments (and anything inside them) and declarations are skipped.
///
/// Returns `(byte index of the tag's '<' in html, tag name in lower case)` in text order.
pub(super) fn start_tags(html: &str) -> Vec<(usize, String)> {
    let names = HTML_ITEM.captures_iter(html).filter_map(|item| item.get(2));
    names
        .map(|name| (name.start() - 1, name.as_str().to_ascii_lowercase()))
        .collect()
}

/// Finds the HTML comments of FR-9 in the raw text of an HTML block or inline HTML.
///
/// Returns `(byte index of "<!--" in html, number of lines the comment spans from "<!--"
/// to "-->")` in text order; a comment on one line spans 1 line.
fn comments(html: &str) -> Vec<(usize, usize)> {
    let found = HTML_ITEM.captures_iter(html).filter_map(|item| item.get(1));
    // Choice: a comment without "-->" is not a comment "from <!-- to -->" and is skipped.
    found
        .filter(|comment| comment.as_str().ends_with("-->"))
        .map(|comment| (comment.start(), comment.as_str().matches('\n').count() + 1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, OptionKind, OptionSpec};
    use crate::document::Document;
    use crate::finding::Severity;

    /// Runs the rule on `text` with `[rules.markup-noise]` keys `options` and returns
    /// `(line, column, message)` in contract C-17 order.
    fn check_with(options: &str, text: &str) -> Vec<(usize, usize, String)> {
        let config = Config::parse(&format!("[rules.markup-noise]\n{options}")).unwrap();
        let doc = Document::new(0, "a.md", text);
        let findings = MarkupNoise.check(&doc, &config.rules["markup-noise"]);
        assert!(findings.iter().all(|f| f.severity == Severity::Warning));
        let mut found: Vec<_> = findings
            .into_iter()
            .map(|f| (f.line, f.column, f.message))
            .collect();
        found.sort();
        found
    }

    fn check(text: &str) -> Vec<(usize, usize, String)> {
        check_with("", text)
    }

    fn one(line: usize, column: usize, message: &str) -> Vec<(usize, usize, String)> {
        vec![(line, column, message.to_string())]
    }

    const NONE: Vec<(usize, usize, String)> = Vec::new();
    const BLANK_3: &str = "too many consecutive blank lines (3)";

    #[test]
    fn fr_2_fr_4_fr_10_options_and_defaults() {
        let integer = |name, default| OptionSpec {
            name,
            kind: OptionKind::Integer,
            default,
        };
        assert_eq!(
            MarkupNoise.options(),
            &[
                integer("max_blank_lines", "2"),
                integer("min_symbol_run", "4"),
                integer("max_comment_lines", "3"),
            ]
        );
    }

    #[test]
    fn fr_1_blank_run_over_limit_is_reported_at_first_blank_line() {
        assert_eq!(check("a\n\n\n\nb\n"), one(2, 1, BLANK_3));
        assert_eq!(check("a\n\n\nb\n"), NONE);
        assert_eq!(check("\n\n\na\n"), one(1, 1, BLANK_3));
    }

    #[test]
    fn fr_1_empty_and_single_line_documents() {
        assert_eq!(check(""), NONE);
        assert_eq!(check("\n"), NONE);
        assert_eq!(check("a"), NONE);
    }

    #[test]
    fn fr_1_whitespace_only_lines_are_blank() {
        // Choice: "blank line" is read as in CommonMark (only spaces and tabs).
        assert_eq!(check("a\n \n\t\n  \nb\n"), one(2, 1, BLANK_3));
    }

    #[test]
    fn fr_1_crlf_line_endings() {
        assert_eq!(check("a\r\n\r\n\r\n\r\nb\r\n"), one(2, 1, BLANK_3));
    }

    #[test]
    fn fr_1_fenced_code_blocks_are_skipped() {
        assert_eq!(check("```\n\n\n\n\n```\n"), NONE);
        assert_eq!(check("~~~\na\n\n\n\nb\n~~~\n"), NONE);
        assert_eq!(check("```\n\n\n\n```\n\n\n\nx\n"), one(6, 1, BLANK_3));
    }

    #[test]
    fn fr_2_max_blank_lines_sets_the_limit() {
        assert_eq!(
            check_with("max_blank_lines = 0\n", "a\n\nb\n"),
            one(2, 1, "too many consecutive blank lines (1)")
        );
        assert_eq!(check_with("max_blank_lines = 3\n", "a\n\n\n\nb\n"), NONE);
    }

    #[test]
    fn fr_3_symbol_runs_finds_runs_of_listed_symbols() {
        assert_eq!(symbol_runs("Great★★★★★", 4), [(5, '★', 5)]);
        assert_eq!(symbol_runs("あ♪♪♪♪", 4), [(3, '♪', 4)]);
        assert_eq!(symbol_runs("！！！！", 4), [(0, '！', 4)]);
        assert_eq!(symbol_runs("a!!!! b????", 4), [(1, '!', 4), (7, '?', 4)]);
        assert_eq!(symbol_runs("----====", 4), [(0, '-', 4), (4, '=', 4)]);
        for symbol in "!?*~=-_#+★☆■□◆◇●○◎※！？♪".chars() {
            let text = symbol.to_string().repeat(4);
            assert_eq!(symbol_runs(&text, 4), [(0, symbol, 4)]);
        }
    }

    #[test]
    fn fr_3_symbol_runs_ignores_short_mixed_and_other_characters() {
        assert_eq!(symbol_runs("", 4), []);
        assert_eq!(symbol_runs(" \n ", 4), []);
        assert_eq!(symbol_runs("Wow!!!", 4), []);
        assert_eq!(symbol_runs("!!??!!", 4), []);
        assert_eq!(symbol_runs("!?!?!?", 4), []);
        assert_eq!(symbol_runs("aaaa 。。。。 ....", 4), []);
        assert_eq!(symbol_runs("!!\n!!", 4), []);
    }

    #[test]
    fn fr_4_symbol_runs_uses_min() {
        assert_eq!(symbol_runs("Wow!!!", 3), [(3, '!', 3)]);
        assert_eq!(symbol_runs("Wow!!!!", 5), []);
    }

    #[test]
    fn fr_3_runs_in_prose_are_reported() {
        assert_eq!(
            check("Great★★★★★\n"),
            one(1, 6, "repeated symbol '★' (5 times)")
        );
        assert_eq!(
            check("# Wow!!!!\n"),
            one(1, 6, "repeated symbol '!' (4 times)")
        );
        assert_eq!(
            check("x\n\n- ok????\n"),
            one(3, 5, "repeated symbol '?' (4 times)")
        );
        assert_eq!(
            check("すごい！！！！\r\n"),
            one(1, 4, "repeated symbol '！' (4 times)")
        );
    }

    #[test]
    fn fr_3_markup_and_code_are_not_prose() {
        assert_eq!(check("Wow!!!\n\n----\n"), NONE);
        assert_eq!(check("Title\n====\n\n#### H\n"), NONE);
        assert_eq!(check("`!!!!` and **bold**\n"), NONE);
        assert_eq!(check("```\n!!!!\n★★★★\n```\n"), NONE);
        assert_eq!(check("[x](http://a/____b)\n"), NONE);
    }

    #[test]
    fn fr_4_min_symbol_run_sets_the_limit() {
        assert_eq!(
            check_with("min_symbol_run = 3\n", "Wow!!!\n"),
            one(1, 4, "repeated symbol '!' (3 times)")
        );
        assert_eq!(check_with("min_symbol_run = 6\n", "Great★★★★★\n"), NONE);
    }

    #[test]
    fn fr_5_start_tags_returns_lower_case_names() {
        let tags = |html| -> Vec<(usize, String)> { start_tags(html) };
        let tag = |at: usize, name: &str| (at, name.to_string());
        assert_eq!(tags("<BR>"), [tag(0, "br")]);
        assert_eq!(tags("<br/>"), [tag(0, "br")]);
        assert_eq!(tags("<br />"), [tag(0, "br")]);
        assert_eq!(tags("<a href=\"x\">"), [tag(0, "a")]);
        assert_eq!(tags("<h1>"), [tag(0, "h1")]);
        assert_eq!(tags("<my-tag>"), [tag(0, "my-tag")]);
        assert_eq!(tags("<div>\nx\n</div>\n"), [tag(0, "div")]);
        assert_eq!(
            tags("<div><span>x</span></div>"),
            [tag(0, "div"), tag(5, "span")]
        );
        assert_eq!(tags("<div>\r\n<p>\r\n"), [tag(0, "div"), tag(7, "p")]);
    }

    #[test]
    fn fr_5_start_tags_skips_end_tags_comments_and_declarations() {
        assert_eq!(start_tags(""), []);
        assert_eq!(start_tags("  \n"), []);
        assert_eq!(start_tags("</div>"), []);
        assert_eq!(start_tags("<!-- <b> -->"), []);
        assert_eq!(start_tags("<!--\n<b>\n-->\n"), []);
        assert_eq!(start_tags("<!DOCTYPE html>"), []);
        assert_eq!(start_tags("a < b"), []);
    }

    #[test]
    fn fr_5_tags_in_html_blocks_and_inline_html_are_reported() {
        assert_eq!(
            check("a <BR> b\n\n<div>\nx\n</div>\n"),
            [
                (1, 3, "HTML tag '<br>'".to_string()),
                (3, 1, "HTML tag '<div>'".to_string()),
            ]
        );
        assert_eq!(
            check("x <br/> <IMG src=\"a.png\">\n"),
            [
                (1, 3, "HTML tag '<br>'".to_string()),
                (1, 9, "HTML tag '<img>'".to_string()),
            ]
        );
        assert_eq!(check("あ <b>い</b>\n"), one(1, 3, "HTML tag '<b>'"));
    }

    #[test]
    fn fr_5_code_autolinks_end_tags_and_comments_are_not_reported() {
        assert_eq!(check("`<br>`\n\n```\n<div>\n```\n"), NONE);
        assert_eq!(check("<https://example.com>\n"), NONE);
        assert_eq!(check("a <!-- c --> b </span>\n"), NONE);
    }

    #[test]
    fn fr_6_fr_7_fr_8_empty_links_and_images() {
        assert_eq!(
            check("[a]() [](b) ![c]()\n"),
            [
                (1, 1, "link with empty destination".to_string()),
                (1, 7, "link with empty text".to_string()),
                (1, 13, "image with empty source".to_string()),
            ]
        );
        assert_eq!(
            check("あ [a]()\n"),
            one(1, 3, "link with empty destination")
        );
    }

    #[test]
    fn fr_6_fr_7_link_with_neither_text_nor_destination_gets_both() {
        assert_eq!(
            check("[]()\n"),
            [
                (1, 1, "link with empty destination".to_string()),
                (1, 1, "link with empty text".to_string()),
            ]
        );
    }

    #[test]
    fn fr_7_text_is_trimmed_and_an_image_counts_as_content() {
        assert_eq!(check("[ ](b)\n"), one(1, 1, "link with empty text"));
        assert_eq!(check("[![logo](logo.png)](https://example.com)\n"), NONE);
        assert_eq!(
            check("[![a](b.png)]()\n"),
            one(1, 1, "link with empty destination")
        );
    }

    #[test]
    fn fr_8_image_source_not_alt_text_is_checked() {
        assert_eq!(check("![]()\n"), one(1, 1, "image with empty source"));
        assert_eq!(check("![](x.png)\n"), NONE);
        assert_eq!(check("[![a]()](x)\n"), one(1, 2, "image with empty source"));
    }

    #[test]
    fn fr_6_fr_7_fr_8_filled_links_and_code_are_not_reported() {
        assert_eq!(check("[a](b) ![c](d.png)\n"), NONE);
        assert_eq!(check("`[a]()` `![c]()`\n\n```\n[](b)\n```\n"), NONE);
    }

    #[test]
    fn fr_9_comments_counts_spanned_lines() {
        assert_eq!(comments(""), []);
        assert_eq!(comments("<div>\n</div>\n"), []);
        assert_eq!(comments("<!-- a -->"), [(0, 1)]);
        assert_eq!(comments("<!--\na\nb\n-->\n"), [(0, 4)]);
        assert_eq!(comments("<!--\r\na\r\n-->\r\n"), [(0, 3)]);
        assert_eq!(comments("<div>\n<!--\na\n-->\n</div>"), [(6, 3)]);
        assert_eq!(comments("<!-- a --> <!--\nb -->"), [(0, 1), (11, 2)]);
    }

    #[test]
    fn fr_9_large_comment_is_reported_at_its_start() {
        assert_eq!(
            check("<!--\na\nb\n-->\n\n<!--\nc\n-->\n"),
            one(1, 1, "large HTML comment (4 lines)")
        );
        assert_eq!(
            check("x\r\n\r\n<!--\r\na\r\nb\r\n-->\r\n"),
            one(3, 1, "large HTML comment (4 lines)")
        );
        assert_eq!(
            check("a <!-- x\ny\nz\nw --> b\n"),
            one(1, 3, "large HTML comment (4 lines)")
        );
    }

    #[test]
    fn fr_9_small_comments_and_code_are_not_reported() {
        assert_eq!(check("<!-- a -->\n\n<!--\nc\n-->\n"), NONE);
        assert_eq!(check("```\n<!--\na\nb\nc\n-->\n```\n"), NONE);
    }

    #[test]
    fn fr_10_max_comment_lines_sets_the_limit() {
        assert_eq!(
            check_with("max_comment_lines = 4\n", "<!--\na\nb\n-->\n"),
            NONE
        );
        assert_eq!(
            check_with("max_comment_lines = 1\n", "<!--\nc -->\n"),
            one(1, 1, "large HTML comment (2 lines)")
        );
    }
}
