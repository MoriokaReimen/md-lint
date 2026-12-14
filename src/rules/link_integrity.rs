//! Rule `link-integrity` (spec: `specs/link-integrity/requirement.md`).
//!
//! Unlike the other rules it reads the file system: it tests whether a link target exists
//! and reads a linked `.md` file that is not an input of the run to learn its headings.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, LinkType, Tag};

use super::{Rule, Summary};
use crate::config::RuleConfig;
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `link-integrity` rule: reports relative links and images whose local target does
/// not exist, and heading anchors that match no heading.
pub struct LinkIntegrity;

impl Rule for LinkIntegrity {
    fn id(&self) -> &'static str {
        "link-integrity"
    }

    fn uses_all(&self) -> bool {
        true
    }

    /// Stores the heading slugs of `doc` and its links as line, column and destination.
    fn summarize(&self, doc: &Document, _config: &RuleConfig, summary: &mut Summary) {
        summary.slugs = slugs(doc);
        let located = |(offset, destination)| {
            let (line, column) = doc.position(offset);
            (line, column, destination)
        };
        summary.links = links(doc).into_iter().map(located).collect();
    }

    fn check_all(&self, summaries: &[Summary], _config: &RuleConfig) -> Vec<Finding> {
        // Slugs of linked files, by resolved path, so each file is read and slugged once.
        let mut cache = HashMap::new();
        let mut findings = Vec::new();
        for summary in summaries {
            for (line, column, destination) in &summary.links {
                if let Some(message) = problem(summaries, summary, destination, &mut cache) {
                    findings.push(summary.finding(*line, *column, Severity::Error, message));
                }
            }
        }
        findings
    }
}

/// The slugs of linked files by resolved path; `None` for a file that cannot be read.
type Cache = HashMap<PathBuf, Option<HashSet<String>>>;

/// The message for `destination` written in the file of `doc`, or `None` when it is fine
/// or not checked (FR-3).
fn problem(
    summaries: &[Summary],
    doc: &Summary,
    destination: &str,
    cache: &mut Cache,
) -> Option<String> {
    if let Some(fragment) = destination.strip_prefix('#') {
        return (!has_anchor(&doc.slugs, fragment))
            .then(|| format!("anchor not found: {destination}"));
    }
    if !is_relative(destination) {
        return None;
    }
    let (path, fragment) = split_destination(destination);
    let target = target_path(&doc.path, path);
    if !exists(&target) {
        return Some(format!("link target not found: {destination}"));
    }
    let fragment = fragment.filter(|_| target.to_string_lossy().ends_with(".md"))?;
    let slugs = cache
        .entry(target)
        .or_insert_with_key(|target| file_slugs(summaries, target))
        .as_ref()?;
    (!has_anchor(slugs, fragment)).then(|| format!("anchor not found: {path}#{fragment}"))
}

/// Whether a file or directory exists at `target` (FR-2). An empty path (`?x` in a file of
/// the current directory) names the directory itself.
fn exists(target: &Path) -> bool {
    target.as_os_str().is_empty() || target.exists()
}

/// The slugs of the file at `target`: taken from the summary of the input file with that
/// path, else read from disk. `None` when it is not a readable UTF-8 file; its anchors are then not
/// checked.
fn file_slugs(summaries: &[Summary], target: &Path) -> Option<HashSet<String>> {
    if let Some(summary) = summaries.iter().find(|s| Path::new(&s.path) == target) {
        return Some(summary.slugs.clone());
    }
    let text = std::fs::read_to_string(target).ok()?;
    Some(slugs(&Document::new(0, "", &text)))
}

/// Whether `destination` is relative (FR-1): it does not start with a URI scheme
/// (`[A-Za-z][A-Za-z0-9+.-]*:`), with `/`, or with `#`.
fn is_relative(destination: &str) -> bool {
    !destination.starts_with(['/', '#']) && !has_scheme(destination)
}

/// Whether `destination` starts with a URI scheme (`[A-Za-z][A-Za-z0-9+.-]*:`).
fn has_scheme(destination: &str) -> bool {
    let Some((scheme, _)) = destination.split_once(':') else {
        return false;
    };
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
}

/// Splits `destination` into its path part and its fragment (FR-2, FR-4, FR-5), both as
/// written. The path ends before the first `#` or `?`; the fragment is everything after
/// the first `#`, `None` when there is no `#`.
fn split_destination(destination: &str) -> (&str, Option<&str>) {
    let path_end = destination.find(['#', '?']).unwrap_or(destination.len());
    let fragment = destination.split_once('#').map(|(_, fragment)| fragment);
    (&destination[..path_end], fragment)
}

/// Percent-decodes `text` (FR-2, FR-8). A `%` that does not start a valid escape is kept.
fn percent_decode(text: &str) -> String {
    percent_encoding::percent_decode_str(text)
        .decode_utf8_lossy()
        .into_owned()
}

/// The slug of a heading's plain text (FR-6), without the suffix of FR-7.
fn slug(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|&c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The slugs of every heading of `doc`, repeated slugs suffixed `-1`, `-2`, ... (FR-7).
fn slugs(doc: &Document) -> HashSet<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut slugs = HashSet::new();
    for heading in &doc.headings {
        let slug = slug(&heading.text);
        let count = seen.entry(slug.clone()).or_default();
        slugs.insert(match *count {
            0 => slug,
            n => format!("{slug}-{n}"),
        });
        *count += 1;
    }
    slugs
}

/// Whether the percent-decoded `fragment` (as written, without `#`) is exactly one of
/// `slugs` (FR-8).
fn has_anchor(slugs: &HashSet<String>, fragment: &str) -> bool {
    slugs.contains(&percent_decode(fragment))
}

/// Where the path part `path` (as written) of a link in the file `doc_path` points
/// (FR-2): the percent-decoded path joined to the directory of `doc_path`. No I/O.
fn target_path(doc_path: &str, path: &str) -> PathBuf {
    let directory = Path::new(doc_path).parent().unwrap_or(Path::new(""));
    directory.join(percent_decode(path))
}

/// Every link and image of `doc` in document order, reference-style ones included (FR-9):
/// the byte offset of its `[` or `!` and its destination as written.
fn links(doc: &Document) -> Vec<(usize, String)> {
    doc.events
        .iter()
        .filter_map(|(event, range)| match event {
            Event::Start(
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                }
                | Tag::Image {
                    link_type,
                    dest_url,
                    ..
                },
                // An autolink (`<https://x>`, `<a@b.c>`) is a URI or an e-mail address, never
                // a local path; the parser gives the address without `mailto:`.
            ) if !matches!(link_type, LinkType::Autolink | LinkType::Email) => {
                Some((range.start, dest_url.to_string()))
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Summary;

    fn doc(text: &str) -> Document {
        Document::new(0, "a.md", text)
    }

    fn found(text: &str) -> Vec<(usize, String)> {
        links(&doc(text))
    }

    fn link(offset: usize, destination: &str) -> (usize, String) {
        (offset, destination.to_string())
    }

    fn set(items: &[&str]) -> HashSet<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    /// The summary `LinkIntegrity` makes of the file `a.md` with content `text`.
    fn summary(text: &str) -> Summary {
        let mut summary = Summary::new(0, "a.md");
        let config = RuleConfig::defaults(&LinkIntegrity);
        LinkIntegrity.summarize(&doc(text), &config, &mut summary);
        summary
    }

    /// A summarized link: line, column and destination.
    fn at(line: usize, column: usize, destination: &str) -> (usize, usize, String) {
        (line, column, destination.to_string())
    }

    #[test]
    fn c_15_c_16_summarize_stores_links_as_line_and_column() {
        assert_eq!(
            summary("[x](../b.md) ![i](img/p.png)\n\ntext [y](#a)\n").links,
            [at(1, 1, "../b.md"), at(1, 14, "img/p.png"), at(3, 6, "#a")]
        );
        // No trailing newline.
        assert_eq!(summary("a\n\n  [x](b.md)").links, [at(3, 3, "b.md")]);
    }

    #[test]
    fn c_9_summarize_link_positions_with_crlf() {
        assert_eq!(
            summary("# A\r\n\r\nsee [x](b.md)\r\n").links,
            [at(3, 5, "b.md")]
        );
    }

    #[test]
    fn c_15_summarize_link_lines_count_frontmatter() {
        assert_eq!(
            summary("---\nt: 1\n---\n[x](b.md)\n").links,
            [at(4, 1, "b.md")]
        );
    }

    #[test]
    fn c_16_summarize_link_columns_count_characters() {
        // Three characters (nine bytes) and a space before the link.
        assert_eq!(summary("日本語 [x](b.md)\n").links, [at(1, 5, "b.md")]);
        assert_eq!(summary("🎉[x](b.md)\n").links, [at(1, 2, "b.md")]);
    }

    #[test]
    fn fr_7_summarize_stores_the_slugs() {
        let summary = summary("# A\n## A\n\n[x](#a)\n\n# B c\n");
        assert_eq!(summary.slugs, set(&["a", "a-1", "b-c"]));
        assert!(summary.sections.is_empty());
    }

    #[test]
    fn summarize_edge_cases() {
        for text in ["", " \n\t\n", "```\n# A\n[x](b.md)\n```\n"] {
            let summary = summary(text);
            assert!(summary.links.is_empty(), "{text:?}");
            assert!(summary.slugs.is_empty(), "{text:?}");
        }
    }

    #[test]
    fn fr_4_check_all_reports_a_missing_anchor_of_the_same_file() {
        let text = "# A\n\n日本 [x](#a) [y](#nope)\n";
        let expected = doc(text).finding(3, 12, Severity::Error, "anchor not found: #nope");
        let config = RuleConfig::defaults(&LinkIntegrity);
        assert_eq!(
            LinkIntegrity.check_all(&[summary(text)], &config),
            [expected]
        );
        assert_eq!(LinkIntegrity.check_all(&[], &config), []);
    }

    #[test]
    fn fr_1_plain_paths_are_relative() {
        for destination in [
            "b.md",
            "../b.md",
            "./img/p.png",
            "b.md#setup",
            "b.md?x=1",
            "?x",
        ] {
            assert!(is_relative(destination), "{destination}");
        }
    }

    #[test]
    fn fr_1_scheme_slash_and_hash_are_not_relative() {
        for destination in [
            "https://example.com/none",
            "mailto:a@example.com",
            "HTTP://x",
            "a+b.c-d:rest",
            "x:",
            "/abs.md",
            "//host/p",
            "#frag",
            "#",
        ] {
            assert!(!is_relative(destination), "{destination}");
        }
    }

    #[test]
    fn fr_1_scheme_must_start_with_a_letter_and_end_at_a_colon() {
        // `1a:` and `-a:` do not start with a letter; in `a/b:c` and `a b:c` the colon
        // does not directly follow scheme characters.
        for destination in ["1a:b", "-a:b", ":b", "a/b:c", "a b:c", "dir/file.md", ""] {
            assert!(is_relative(destination), "{destination:?}");
        }
    }

    #[test]
    fn fr_2_split_destination_path_only() {
        assert_eq!(split_destination("b.md"), ("b.md", None));
        assert_eq!(split_destination(""), ("", None));
    }

    #[test]
    fn fr_2_split_destination_path_ends_at_first_hash_or_query() {
        assert_eq!(split_destination("b.md?x=1"), ("b.md", None));
        assert_eq!(split_destination("b.md#setup"), ("b.md", Some("setup")));
        assert_eq!(split_destination("b.md?x=1#setup"), ("b.md", Some("setup")));
        assert_eq!(split_destination("b.md#s?x"), ("b.md", Some("s?x")));
        assert_eq!(split_destination("b.md#a#b"), ("b.md", Some("a#b")));
    }

    #[test]
    fn fr_4_split_destination_fragment_only() {
        assert_eq!(split_destination("#missing"), ("", Some("missing")));
        assert_eq!(split_destination("#"), ("", Some("")));
    }

    #[test]
    fn fr_8_percent_decode() {
        assert_eq!(percent_decode("my%20file.md"), "my file.md");
        assert_eq!(percent_decode("caf%C3%A9"), "café");
        assert_eq!(percent_decode("caf%c3%a9"), "café");
        assert_eq!(percent_decode("plain"), "plain");
        assert_eq!(percent_decode(""), "");
    }

    #[test]
    fn fr_8_percent_decode_keeps_an_invalid_escape() {
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("a%zzb"), "a%zzb");
    }

    #[test]
    fn fr_6_slug_lowercases_and_replaces_spaces() {
        assert_eq!(slug("Getting Started"), "getting-started");
        assert_eq!(slug("A"), "a");
        assert_eq!(slug(""), "");
    }

    #[test]
    fn fr_6_slug_removes_punctuation_but_keeps_hyphen_and_underscore() {
        assert_eq!(slug("はじめに: 概要 (v2)"), "はじめに-概要-v2");
        assert_eq!(slug("a-b_c"), "a-b_c");
        assert_eq!(slug("What's new? (v2.0)"), "whats-new-v20");
        assert_eq!(slug("Hi 🎉"), "hi-");
    }

    #[test]
    fn fr_6_slug_keeps_unicode_letters_and_numbers() {
        assert_eq!(slug("Café"), "café");
        assert_eq!(slug("第２章 ①"), "第２章-①");
    }

    #[test]
    fn fr_6_slug_each_space_becomes_one_hyphen() {
        assert_eq!(slug("A  B"), "a--b");
        assert_eq!(slug("A - B"), "a---b");
        // A tab is not a space: it is removed.
        assert_eq!(slug("a\tb"), "ab");
    }

    #[test]
    fn fr_7_slugs_suffix_repeated_headings() {
        assert_eq!(slugs(&doc("# A\n## A\n# A\n")), set(&["a", "a-1", "a-2"]));
    }

    #[test]
    fn fr_7_slugs_without_repeats_have_no_suffix() {
        assert_eq!(slugs(&doc("# A\n\n## B\n")), set(&["a", "b"]));
    }

    #[test]
    fn fr_6_slugs_use_the_heading_plain_text() {
        assert_eq!(
            slugs(&doc("# Use `foo_bar` *now*!\n\nSetext One\n===\n")),
            set(&["use-foo_bar-now", "setext-one"])
        );
    }

    #[test]
    fn fr_6_slugs_edge_cases() {
        assert_eq!(slugs(&doc("")), set(&[]));
        assert_eq!(slugs(&doc("  \n\n")), set(&[]));
        assert_eq!(slugs(&doc("# A\r\n## B c\r\n")), set(&["a", "b-c"]));
        assert_eq!(slugs(&doc("# A")), set(&["a"]));
        // A `#` line inside a code block is not a heading.
        assert_eq!(slugs(&doc("```\n# A\n```\n")), set(&[]));
        // Frontmatter is not part of the body.
        assert_eq!(slugs(&doc("---\ntitle: T\n---\n# A\n")), set(&["a"]));
    }

    #[test]
    fn fr_8_has_anchor_decodes_then_compares_exactly() {
        let slugs = set(&["café", "a", "a-1", "getting-started"]);
        assert!(has_anchor(&slugs, "caf%C3%A9"));
        assert!(has_anchor(&slugs, "café"));
        assert!(has_anchor(&slugs, "a-1"));
        assert!(has_anchor(&slugs, "getting%2Dstarted"));
        assert!(!has_anchor(&slugs, "Café"));
        assert!(!has_anchor(&slugs, "Getting-Started"));
        assert!(!has_anchor(&slugs, "a-2"));
        assert!(!has_anchor(&slugs, "getting"));
        assert!(!has_anchor(&slugs, ""));
        assert!(!has_anchor(&set(&[]), "a"));
    }

    #[test]
    fn fr_2_target_path_resolves_against_the_file_directory() {
        assert_eq!(target_path("a.md", "b.md"), PathBuf::from("b.md"));
        assert_eq!(
            target_path("docs/a.md", "img/p.png"),
            PathBuf::from("docs/img/p.png")
        );
        assert_eq!(
            target_path("docs/a.md", "../b.md"),
            PathBuf::from("docs/../b.md")
        );
    }

    #[test]
    fn fr_2_target_path_percent_decodes_the_path() {
        assert_eq!(
            target_path("a.md", "my%20file.md"),
            PathBuf::from("my file.md")
        );
        assert_eq!(
            target_path("d/a.md", "%E5%9B%B3.png"),
            PathBuf::from("d/図.png")
        );
    }

    #[test]
    fn fr_2_links_finds_inline_links_and_images() {
        assert_eq!(
            found("[x](../b.md) ![i](img/p.png)\n"),
            [link(0, "../b.md"), link(13, "img/p.png")]
        );
    }

    #[test]
    fn fr_2_links_keeps_the_destination_as_written() {
        assert_eq!(
            found("[x](my%20file.md) [y](b.md#nope \"title\")\n"),
            [link(0, "my%20file.md"), link(18, "b.md#nope")]
        );
    }

    #[test]
    fn fr_2_links_image_inside_a_link() {
        assert_eq!(
            found("[![i](p.png)](b.md)\n"),
            [link(0, "b.md"), link(1, "p.png")]
        );
    }

    #[test]
    fn fr_9_links_resolves_reference_definitions_and_skips_unused_ones() {
        assert_eq!(
            found("[x][r]\n\n[r]: missing.md\n[u]: unused.md\n"),
            [link(0, "missing.md")]
        );
    }

    #[test]
    fn fr_9_links_collapsed_and_shortcut_references() {
        assert_eq!(
            found("[r][] ![r] [r]\n\n[r]: m.md\n"),
            [link(0, "m.md"), link(6, "m.md"), link(11, "m.md")]
        );
    }

    #[test]
    fn fr_9_links_undefined_reference_is_not_a_link() {
        assert_eq!(found("[x][nope] [y]\n"), []);
    }

    #[test]
    fn fr_2_links_ignores_code() {
        assert_eq!(found("```\n[x](b.md)\n```\n"), []);
        assert_eq!(found("    [x](b.md)\n"), []);
        assert_eq!(found("`[x](b.md)` \\[y](c.md)\n"), []);
    }

    #[test]
    fn fr_2_links_edge_cases() {
        assert_eq!(found(""), []);
        assert_eq!(found(" \n\t\n"), []);
        assert_eq!(found("[x](b.md)"), [link(0, "b.md")]);
        assert_eq!(found("# A\r\n[x](b.md)\r\n"), [link(5, "b.md")]);
        // Offsets are file offsets, frontmatter included.
        assert_eq!(found("---\nt: 1\n---\n[x](b.md)\n"), [link(13, "b.md")]);
    }
}
