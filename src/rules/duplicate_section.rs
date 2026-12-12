//! Rule `duplicate-section` (spec: `specs/duplicate-section/requirement.md`).

use std::collections::{HashMap, HashSet};

use unicode_normalization::UnicodeNormalization;

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `duplicate-section` rule: duplicate sibling headings and near-duplicate section
/// bodies across every file of a run.
pub struct DuplicateSection;

/// The set of 3-character substrings of a normalized body.
type Trigrams = HashSet<[char; 3]>;

/// A section that takes part in the FR-6 comparison.
struct Section<'a> {
    /// The file of the section's heading.
    doc: &'a Document,
    /// The line of the section's heading.
    line: usize,
    /// The trigrams of its normalized body.
    trigrams: Trigrams,
}

impl Rule for DuplicateSection {
    fn id(&self) -> &'static str {
        "duplicate-section"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[
            OptionSpec {
                name: "min_chars",
                kind: OptionKind::Integer,
                default: "100",
            },
            OptionSpec {
                name: "similarity",
                kind: OptionKind::Float,
                default: "0.9",
            },
        ]
    }

    /// Reports duplicate sibling headings (FR-3, per file) and near-duplicate section
    /// bodies (FR-7, across `docs` in lint order). Every finding is a warning at the
    /// later heading's line, column 1.
    fn check_all(&self, docs: &[Document], config: &RuleConfig) -> Vec<Finding> {
        let mut findings: Vec<Finding> = docs.iter().flat_map(duplicate_headings).collect();
        let limit = config.float("similarity");
        let sections = sections(docs, config.limit("min_chars"));
        for (index, section) in sections.iter().enumerate() {
            findings.extend(similar_section(section, &sections[..index], limit));
        }
        findings
    }
}

/// FR-3: one finding for every heading of `doc` whose normalized text equals that of an
/// earlier sibling (FR-1).
// Choice: the message names only a line, so siblings are headings of one file.
fn duplicate_headings(doc: &Document) -> Vec<Finding> {
    let mut first_lines = HashMap::new();
    let mut findings = Vec::new();
    for (index, heading) in doc.headings.iter().enumerate() {
        let earlier = &doc.headings[..index];
        let parent = earlier.iter().rposition(|h| h.level < heading.level);
        let key = (parent, heading.level, normalize_heading(&heading.text));
        let first = *first_lines.entry(key).or_insert(heading.line);
        if first != heading.line {
            let text = &heading.text;
            let message = format!("duplicate heading '{text}' (first at line {first})");
            findings.push(doc.finding(heading.line, 1, Severity::Warning, message));
        }
    }
    findings
}

/// FR-6: the sections of `docs`, in lint order, whose normalized body has at least
/// `min_chars` characters.
fn sections(docs: &[Document], min_chars: usize) -> Vec<Section<'_>> {
    let mut sections = Vec::new();
    for doc in docs {
        for (index, heading) in doc.headings.iter().enumerate() {
            let (start, end) = doc.section_body(index);
            let body: String = (start..=end).map(|line| doc.line(line)).collect();
            let body: Vec<char> = normalize_body(&body).chars().collect();
            if body.len() >= min_chars {
                let line = heading.line;
                let trigrams = trigrams(&body);
                sections.push(Section {
                    doc,
                    line,
                    trigrams,
                });
            }
        }
    }
    sections
}

/// FR-7: the finding for `section` when its highest similarity to a section of `earlier`
/// is at least `limit`. A tie names the first such section.
fn similar_section(section: &Section, earlier: &[Section], limit: f64) -> Option<Finding> {
    let mut best: Option<(&Section, (usize, usize))> = None;
    for other in earlier {
        let counts = overlap(&section.trigrams, &other.trigrams);
        if best.is_none_or(|(_, highest)| ratio(counts) > ratio(highest)) {
            best = Some((other, counts));
        }
    }
    let (other, (shared, total)) = best.filter(|(_, counts)| ratio(*counts) >= limit)?;
    // Integer arithmetic, so that e.g. 29/100 is 29% and not 28.999...%.
    let percent = (shared * 100).checked_div(total).unwrap_or(0);
    let message = format!(
        "section is {percent}% similar to {}:{}",
        other.doc.path, other.line
    );
    let doc = section.doc;
    Some(doc.finding(section.line, 1, Severity::Warning, message))
}

/// FR-2: the plain text of a heading after NFKC normalization, trimming, collapsing
/// whitespace runs to one space and lower-casing.
fn normalize_heading(text: &str) -> String {
    let text = text.nfkc().collect::<String>().to_lowercase();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// FR-4: the body text of a section after NFKC normalization, lower-casing and removing
/// all whitespace.
fn normalize_body(text: &str) -> String {
    let text = text.nfkc().collect::<String>().to_lowercase();
    text.split_whitespace().collect()
}

/// The set of 3-character substrings of `body`.
fn trigrams(body: &[char]) -> Trigrams {
    body.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
}

/// The sizes of the intersection and of the union of two trigram sets.
fn overlap(a: &Trigrams, b: &Trigrams) -> (usize, usize) {
    let shared = a.intersection(b).count();
    (shared, a.len() + b.len() - shared)
}

/// FR-5: the Jaccard index from the `(intersection, union)` sizes, from 0.0 to 1.0.
/// An empty union (no 3-character substring on either side) gives 0.0.
fn ratio((shared, total): (usize, usize)) -> f64 {
    if total == 0 {
        return 0.0;
    }
    shared as f64 / total as f64
}

/// FR-5: the Jaccard index of the sets of 3-character substrings of two normalized
/// bodies, from 0.0 to 1.0. Characters are Unicode scalar values, not bytes.
/// When neither body has a 3-character substring the result is 0.0.
#[cfg(test)]
fn similarity(a: &str, b: &str) -> f64 {
    let set = |text: &str| trigrams(&text.chars().collect::<Vec<_>>());
    ratio(overlap(&set(a), &set(b)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use toml::Value;

    /// The defaults with `min_chars` and `similarity` set.
    fn config(min_chars: i64, similarity: f64) -> RuleConfig {
        let mut config = RuleConfig::defaults(&DuplicateSection);
        let values = &mut config.values;
        values.insert("min_chars".to_string(), Value::Integer(min_chars));
        values.insert("similarity".to_string(), Value::Float(similarity));
        config
    }

    /// Lints `files` (path, text) in order and returns the findings in contract C-17
    /// order as `path:line:column: severity: message`.
    fn lint(files: &[(&str, &str)], config: &RuleConfig) -> Vec<String> {
        let docs: Vec<_> = files
            .iter()
            .enumerate()
            .map(|(index, (path, text))| Document::new(index, path, text))
            .collect();
        let mut findings = DuplicateSection.check_all(&docs, config);
        crate::finding::sort(&mut findings);
        let line = |f: &Finding| {
            let severity = f.severity.as_str();
            format!(
                "{}:{}:{}: {severity}: {}",
                f.path, f.line, f.column, f.message
            )
        };
        findings.iter().map(line).collect()
    }

    /// Lints one file `a.md` with `min_chars = 5` and the given `similarity`.
    fn small(text: &str, similarity: f64) -> Vec<String> {
        lint(&[("a.md", text)], &config(5, similarity))
    }

    /// Lints one file `a.md` with the default options.
    fn defaults(text: &str) -> Vec<String> {
        lint(&[("a.md", text)], &RuleConfig::defaults(&DuplicateSection))
    }

    /// Distinct CJK characters (stable under NFKC and lower-casing), one per number.
    fn unique(numbers: std::ops::Range<u32>) -> String {
        numbers.filter_map(|n| char::from_u32(0x4E00 + n)).collect()
    }

    /// Two sections of 102 distinct characters (100 trigrams each) whose last
    /// `changed` characters differ.
    fn drifted(changed: u32) -> String {
        let first = unique(0..102);
        let second = unique(0..102 - changed) + &unique(200..200 + changed);
        format!("# A\n{first}\n# B\n{second}\n")
    }

    #[test]
    fn fr_2_normalize_heading() {
        assert_eq!(normalize_heading("Setup"), "setup");
        assert_eq!(normalize_heading("  Set \t  Up  "), "set up");
        assert_eq!(normalize_heading("ＳＥＴ　ＵＰ"), "set up");
        assert_eq!(normalize_heading("ﬁle É"), "file é");
        assert_eq!(normalize_heading(""), "");
        assert_eq!(normalize_heading(" \t "), "");
    }

    #[test]
    fn fr_4_normalize_body() {
        assert_eq!(normalize_body("Short  text\n"), "shorttext");
        assert_eq!(normalize_body("\nＡ B\r\n\tc　d\r\n"), "abcd");
        assert_eq!(normalize_body("㎏"), "kg");
        assert_eq!(normalize_body(""), "");
        assert_eq!(normalize_body(" \r\n\t\n"), "");
    }

    #[test]
    fn fr_5_similarity_is_jaccard_of_trigrams() {
        assert_eq!(similarity("abcdef", "abcdef"), 1.0);
        assert_eq!(similarity("abcdef", "abcdeg"), 0.6);
        assert_eq!(similarity("abcdef", "uvwxyz"), 0.0);
        assert_eq!(similarity("abcd", "abcde"), 2.0 / 3.0);
        // A set, not a multiset: repeated trigrams count once.
        assert_eq!(similarity(&"x".repeat(120), "xxx"), 1.0);
        assert_eq!(similarity("abcabcabc", "abca"), 2.0 / 3.0);
    }

    #[test]
    fn fr_5_similarity_counts_characters_not_bytes() {
        assert_eq!(similarity("あいうえ", "あいうお"), 1.0 / 3.0);
    }

    #[test]
    fn fr_5_similarity_without_trigrams_is_zero() {
        // Choice: 0/0 (no 3-character substring on either side) is 0.0, never NaN.
        assert_eq!(similarity("", ""), 0.0);
        assert_eq!(similarity("ab", "ab"), 0.0);
        assert_eq!(similarity("ab", "abc"), 0.0);
    }

    #[test]
    fn fr_3_reports_duplicate_sibling_heading() {
        assert_eq!(
            small("# Doc\n## Setup\nx\n## setup\ny\n", 0.9),
            ["a.md:4:1: warning: duplicate heading 'setup' (first at line 2)"]
        );
    }

    #[test]
    fn fr_3_reports_text_as_written_and_first_sibling_line() {
        assert_eq!(
            small("## Set Up\n## set   up\n## ＳＥＴ ＵＰ\n", 0.9),
            [
                "a.md:2:1: warning: duplicate heading 'set   up' (first at line 1)",
                "a.md:3:1: warning: duplicate heading 'ＳＥＴ ＵＰ' (first at line 1)"
            ]
        );
    }

    #[test]
    fn fr_1_siblings_need_the_same_parent() {
        assert_eq!(
            small("# A\n## Example\nx\n# B\n## Example\ny\n", 0.9),
            [""; 0]
        );
        assert_eq!(small("# A\n### X\n## B\n### X\n", 0.9), [""; 0]);
        // The first `### X` has no parent, the second has `# A`.
        assert_eq!(small("### X\n# A\n### X\n", 0.9), [""; 0]);
    }

    #[test]
    fn fr_1_siblings_need_the_same_level() {
        assert_eq!(small("# X\n## X\n### X\n", 0.9), [""; 0]);
    }

    #[test]
    fn fr_1_deeper_headings_between_siblings_do_not_separate_them() {
        assert_eq!(
            small("# A\n## S\n### Deep\n## S\n", 0.9),
            ["a.md:4:1: warning: duplicate heading 'S' (first at line 2)"]
        );
    }

    #[test]
    fn fr_3_headings_of_different_files_are_not_siblings() {
        // Choice: the message names only a line, so siblings are headings of one file.
        let files = [("a.md", "# Setup\n"), ("b.md", "# Setup\n")];
        assert_eq!(lint(&files, &config(5, 0.9)), [""; 0]);
    }

    #[test]
    fn fr_3_setext_crlf_indent_and_no_trailing_newline() {
        assert_eq!(
            small("Setup\n=====\n\nSetup\n=====\n", 0.9),
            ["a.md:4:1: warning: duplicate heading 'Setup' (first at line 1)"]
        );
        assert_eq!(
            small("# A\r\n## S\r\nx\r\n  ## S", 0.9),
            ["a.md:4:1: warning: duplicate heading 'S' (first at line 2)"]
        );
    }

    #[test]
    fn fr_3_lines_count_frontmatter() {
        assert_eq!(
            small("---\ntitle: x\n---\n# A\n## S\n## S\n", 0.9),
            ["a.md:6:1: warning: duplicate heading 'S' (first at line 5)"]
        );
    }

    #[test]
    fn fr_3_heading_like_line_in_code_block_is_not_a_heading() {
        assert_eq!(small("# A\n\n```\n# A\n```\n", 0.9), [""; 0]);
    }

    #[test]
    fn no_headings_gives_no_findings() {
        let config = config(0, 0.0);
        assert_eq!(lint(&[], &config), [""; 0]);
        for text in ["", " \n\t\n", "text without a heading\n"] {
            assert_eq!(lint(&[("a.md", text)], &config), [""; 0]);
        }
    }

    #[test]
    fn fr_7_reports_similar_section_across_files() {
        let a = format!("# Setup\n\n{}\n", "x".repeat(120));
        let b = format!("# Install\n\n{}\n", "x".repeat(120));
        let files = [("a.md", a.as_str()), ("docs/b.md", b.as_str())];
        let config = RuleConfig::defaults(&DuplicateSection);
        assert_eq!(
            lint(&files, &config),
            ["docs/b.md:1:1: warning: section is 100% similar to a.md:1"]
        );
    }

    #[test]
    fn fr_7_percent_is_rounded_down() {
        // 2 of 3 trigrams: 66.67%.
        assert_eq!(
            lint(&[("a.md", "# A\nabcd\n# B\nabcde\n")], &config(4, 0.5)),
            ["a.md:3:1: warning: section is 66% similar to a.md:1"]
        );
    }

    #[test]
    fn fr_7_similarity_equal_to_the_limit_is_reported() {
        let text = "# A\nabcdef\n# B\nabcdeg\n";
        let expected = ["a.md:3:1: warning: section is 60% similar to a.md:1"];
        assert_eq!(small(text, 0.6), expected);
        assert_eq!(small(text, 0.61), [""; 0]);
    }

    #[test]
    fn fr_7_names_the_most_similar_earlier_section() {
        assert_eq!(
            small("# A\nabcdef\n# B\nabcdeg\n# C\nabcdeg\n", 0.5),
            [
                "a.md:3:1: warning: section is 60% similar to a.md:1",
                "a.md:5:1: warning: section is 100% similar to a.md:3"
            ]
        );
    }

    #[test]
    fn fr_7_tie_names_the_first_section_and_reports_once() {
        assert_eq!(
            small("# A\nabcdef\n# B\nabcdef\n# C\nabcdef\n", 0.9),
            [
                "a.md:3:1: warning: section is 100% similar to a.md:1",
                "a.md:5:1: warning: section is 100% similar to a.md:1"
            ]
        );
    }

    #[test]
    fn fr_3_fr_7_one_heading_can_get_both_findings() {
        assert_eq!(
            small("# S\nabcdef\n# S\nabcdef\n", 0.9),
            [
                "a.md:3:1: warning: duplicate heading 'S' (first at line 1)",
                "a.md:3:1: warning: section is 100% similar to a.md:1"
            ]
        );
    }

    #[test]
    fn fr_6_min_chars_counts_normalized_characters() {
        let config = |min_chars| config(min_chars, 0.9);
        for text in [
            "# A\nabcde\n# B\nabcde\n",
            "# A\na b c d e\n# B\nA B C D E\n",
        ] {
            let expected = ["a.md:3:1: warning: section is 100% similar to a.md:1"];
            assert_eq!(lint(&[("a.md", text)], &config(5)), expected);
            assert_eq!(lint(&[("a.md", text)], &config(6)), [""; 0]);
        }
        // Five characters, fifteen bytes.
        let text = "# A\nあいうえお\n# B\nあいうえお\n";
        assert_eq!(lint(&[("a.md", text)], &config(6)), [""; 0]);
        assert_eq!(lint(&[("a.md", text)], &config(5)).len(), 1);
    }

    #[test]
    fn fr_6_both_sections_need_min_chars() {
        // 3 of 4 trigrams (75%), but the second body has only 5 characters.
        let text = "# A\nabcdef\n# B\nabcde\n";
        assert_eq!(lint(&[("a.md", text)], &config(6, 0.5)), [""; 0]);
        assert_eq!(lint(&[("a.md", text)], &config(5, 0.5)).len(), 1);
    }

    #[test]
    fn fr_6_crlf_bodies_are_compared() {
        assert_eq!(
            small("# A\r\nabcdef\r\n# B\r\nabc\r\ndef\r\n", 0.9),
            ["a.md:3:1: warning: section is 100% similar to a.md:1"]
        );
    }

    #[test]
    fn fr_8_min_chars_defaults_to_100() {
        assert_eq!(
            RuleConfig::defaults(&DuplicateSection).limit("min_chars"),
            100
        );
        let text = |n| format!("# A\n{0}\n# B\n{0}\n", "x".repeat(n));
        assert_eq!(defaults(&text(99)), [""; 0]);
        assert_eq!(
            defaults(&text(100)),
            ["a.md:3:1: warning: section is 100% similar to a.md:1"]
        );
    }

    #[test]
    fn fr_9_similarity_defaults_to_0_9() {
        assert_eq!(
            RuleConfig::defaults(&DuplicateSection).float("similarity"),
            0.9
        );
        // 95 of 105 trigrams (90.47%) against 94 of 106 (88.67%).
        assert_eq!(
            defaults(&drifted(5)),
            ["a.md:3:1: warning: section is 90% similar to a.md:1"]
        );
        assert_eq!(defaults(&drifted(6)), [""; 0]);
    }
}
