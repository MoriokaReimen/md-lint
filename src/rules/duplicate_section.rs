//! Rule `duplicate-section` (spec: `specs/duplicate-section/requirement.md`).

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

use super::{Rule, Summary};
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `duplicate-section` rule: duplicate sibling headings and near-duplicate section
/// bodies across every file of a run.
pub struct DuplicateSection;

/// A section that takes part in the FR-6 comparison.
struct Section<'a> {
    /// The file of the section's heading.
    summary: &'a Summary,
    /// The line of the section's heading.
    line: usize,
    /// Its normalized body (FR-4).
    body: &'a str,
}

/// How many shared prefix trigrams the search asks of a pair at most (see [`Index`]).
const DEPTH: usize = 16;

/// An earlier section and the `(intersection, union)` sizes of the comparison with it.
type Match = (usize, (usize, usize));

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

    /// Reports duplicate sibling headings (FR-3): a warning at the later heading's line,
    /// column 1.
    fn check(&self, doc: &Document, _config: &RuleConfig) -> Vec<Finding> {
        duplicate_headings(doc)
    }

    fn uses_all(&self) -> bool {
        true
    }

    /// FR-6: stores the heading line and the normalized body of every section of `doc`
    /// whose normalized body has at least `min_chars` characters.
    fn summarize(&self, doc: &Document, config: &RuleConfig, summary: &mut Summary) {
        let min_chars = config.limit("min_chars");
        for (index, heading) in doc.headings.iter().enumerate() {
            let (start, end) = doc.section_body(index);
            let body: String = (start..=end).map(|line| doc.line(line)).collect();
            let body = normalize_body(&body);
            if body.chars().count() >= min_chars {
                summary.sections.push((heading.line, body));
            }
        }
    }

    /// Reports near-duplicate section bodies (FR-7) across `summaries` in lint order: a
    /// warning at the later heading's line, column 1.
    ///
    /// The result equals comparing every section with every earlier one; the search only
    /// skips pairs that cannot reach the `similarity` limit.
    fn check_all(&self, summaries: &[Summary], config: &RuleConfig) -> Vec<Finding> {
        let limit = config.float("similarity");
        let sections: Vec<Section> = summaries.iter().flat_map(sections).collect();
        let first = first_equal(&sections);
        let mut index = Index::new(&sections, &first, limit);
        // The best match of every section so far, by place.
        let mut matches: Vec<Option<Match>> = Vec::with_capacity(sections.len());
        let mut findings = Vec::new();
        for (place, section) in sections.iter().enumerate() {
            let best = match first[place] {
                earlier if earlier < place => equal_body(earlier, &matches, &index),
                _ => None,
            };
            let best = best.or_else(|| best_match(place, &sections, &mut index));
            findings.extend(best.and_then(|best| similar_section(section, &sections, best, limit)));
            matches.push(best);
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

/// The compared sections of one file, in document order.
fn sections(summary: &Summary) -> impl Iterator<Item = Section<'_>> {
    summary.sections.iter().map(move |(line, body)| Section {
        summary,
        line: *line,
        body,
    })
}

/// For every section, the place of the first section with the same body (its own place
/// when no earlier section has it). Equal bodies have equal trigram sets.
fn first_equal(sections: &[Section]) -> Vec<usize> {
    let mut places = HashMap::new();
    let mut first = Vec::with_capacity(sections.len());
    for (place, section) in sections.iter().enumerate() {
        first.push(*places.entry(section.body).or_insert(place));
    }
    first
}

/// The trigram set of a normalized body (see [`trigrams`]). Computed on demand, because
/// a set takes several times the memory of its body.
fn set(body: &str) -> Vec<u64> {
    trigrams(&body.chars().collect::<Vec<_>>())
}

/// Finds the pairs of sections that can reach the similarity limit, with a prefix filter.
///
/// Under one fixed order of all trigrams, the prefix of a set of `len` trigrams is its
/// first `len - needed + depth` ones, where `needed = floor(limit * len)` and `depth` is
/// `needed` held between 1 and [`DEPTH`]. If two sets have a Jaccard index of at least the
/// limit, they share at least `needed` trigrams, so the `depth` smallest common trigrams
/// lie in the prefix of each; the two prefixes therefore share at least the smaller of
/// the two depths. Pairs that share fewer are skipped without changing the result.
///
/// Only sections that are the first with their body are indexed; a later equal one ties
/// with it.
struct Index {
    /// How often the trigrams of each bucket occur in the indexed sections. Rare trigrams
    /// come first in the order, which keeps the candidate lists short; the fixed size
    /// bounds the memory, and any fixed order keeps the filter exact.
    counts: Vec<u32>,
    /// `(prefix trigram, section place)` of every indexed section, sorted.
    pairs: Vec<(u64, usize)>,
    /// The size of the trigram set of every indexed section, by place; 0 for the others.
    lens: Vec<usize>,
    /// The `similarity` option.
    limit: f64,
    /// Scratch of [`Index::candidates`]: shared prefix trigrams by place, all 0 between calls.
    shared: Vec<u32>,
    /// Scratch of [`Index::candidates`]: the places with a non-zero entry in `shared`.
    touched: Vec<usize>,
}

impl Index {
    /// Indexes the sections of `sections` whose place equals their entry in `first`.
    fn new(sections: &[Section], first: &[usize], limit: f64) -> Index {
        let indexed = || {
            let own = |(place, _): &(usize, &Section)| first[*place] == *place;
            sections.iter().enumerate().filter(own)
        };
        let mut index = Index {
            counts: vec![0; 1 << 22],
            pairs: Vec::new(),
            lens: vec![0; sections.len()],
            limit,
            shared: vec![0; sections.len()],
            touched: Vec::new(),
        };
        for trigram in indexed().flat_map(|(_, section)| set(section.body)) {
            let count = &mut index.counts[bucket(trigram)];
            *count = count.saturating_add(1);
        }
        for (place, section) in indexed() {
            let set = set(section.body);
            index.lens[place] = set.len();
            let prefix = index.prefix(&set);
            index.pairs.extend(prefix.into_iter().map(|t| (t, place)));
        }
        index.pairs.sort_unstable();
        index
    }

    /// How many trigrams a set of `len` trigrams shares at least with a set that reaches
    /// the limit: `floor(limit * len)`, 0 for a limit of 0 or less.
    fn needed(&self, len: usize) -> usize {
        (self.limit * len as f64).floor() as usize
    }

    /// How many prefix trigrams a set of `len` trigrams shares at least with a set that
    /// reaches the limit and has the same or a greater depth.
    fn depth(&self, len: usize) -> usize {
        self.needed(len).clamp(1, DEPTH)
    }

    /// The prefix of `set` (see [`Index`]) in the order of the index (rare buckets first,
    /// then by code); the trigrams come in no particular order. The whole set for a limit
    /// of 0 or less.
    fn prefix(&self, set: &[u64]) -> Vec<u64> {
        let len = set.len();
        let size = len.min(len - self.needed(len).min(len) + self.depth(len));
        let mut trigrams = set.to_vec();
        if 0 < size && size < len {
            trigrams.select_nth_unstable_by_key(size - 1, |&t| (self.counts[bucket(t)], t));
        }
        trigrams.truncate(size);
        trigrams
    }

    /// The indexed sections before `place` that share enough prefix trigrams with `set`
    /// to reach the limit, in lint order.
    fn candidates(&mut self, place: usize, set: &[u64]) -> Vec<usize> {
        for trigram in self.prefix(set) {
            let start = self.pairs.partition_point(|&(other, _)| other < trigram);
            let run = self.pairs[start..]
                .iter()
                .take_while(|&&(other, earlier)| other == trigram && earlier < place);
            for &(_, earlier) in run {
                if self.shared[earlier] == 0 {
                    self.touched.push(earlier);
                }
                self.shared[earlier] += 1;
            }
        }
        let depth = self.depth(set.len());
        let enough = |&earlier: &usize| {
            self.shared[earlier] as usize >= depth.min(self.depth(self.lens[earlier]))
        };
        let mut candidates: Vec<usize> = self.touched.iter().copied().filter(enough).collect();
        for earlier in self.touched.drain(..) {
            self.shared[earlier] = 0;
        }
        candidates.sort_unstable();
        candidates
    }
}

/// The bucket of a trigram in [`Index::counts`].
fn bucket(trigram: u64) -> usize {
    (trigram.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 42) as usize
}

/// FR-7: the best match of a section whose body equals that of the section at `earlier`,
/// the first with that body. `None` when the body has no trigram.
///
/// The sets are equal, so the similarity is 1.0, and the first section with that set
/// wins the tie. That is the best match of `earlier` when it is 1.0 too: the first section
/// with a set is the first with its body, so it is indexed and the search of `earlier`
/// found it. Otherwise it is `earlier` itself.
fn equal_body(earlier: usize, matches: &[Option<Match>], index: &Index) -> Option<Match> {
    let len = index.lens[earlier];
    let same_set = |&(_, (shared, total)): &Match| shared == total;
    (len > 0).then(|| {
        matches[earlier]
            .filter(same_set)
            .unwrap_or((earlier, (len, len)))
    })
}

/// FR-7: the earlier section with the highest similarity to the section at `place`; a tie
/// gives the first one. `None` when no earlier section can reach the limit of `index`.
fn best_match(place: usize, sections: &[Section], index: &mut Index) -> Option<Match> {
    let set = set(sections[place].body);
    // With a limit of 0 a section that shares nothing is 0% similar to the first section.
    let (limit, first_len) = (index.limit, index.lens[0]);
    let nothing = || (0, (0, set.len() + first_len));
    closest(place, &set, sections, index).or_else(|| (limit <= 0.0 && place > 0).then(nothing))
}

/// The candidate of `index` with the highest similarity to `set`, the trigram set of the
/// section at `place`; a tie gives the first one.
fn closest(place: usize, set: &[u64], sections: &[Section], index: &mut Index) -> Option<Match> {
    let mut best: Option<Match> = None;
    for other in index.candidates(place, set) {
        // The Jaccard index is at most the ratio of the sizes.
        let (small, large) = (
            set.len().min(index.lens[other]),
            set.len().max(index.lens[other]),
        );
        if (small as f64 / large as f64) < index.limit {
            continue;
        }
        let counts = overlap(set, &self::set(sections[other].body));
        if best.is_none_or(|(_, highest)| ratio(counts) > ratio(highest)) {
            best = Some((other, counts));
        }
    }
    best
}

/// FR-7: the finding for `section` when its similarity to the best earlier section is at
/// least `limit`.
fn similar_section(
    section: &Section,
    sections: &[Section],
    (other, counts): Match,
    limit: f64,
) -> Option<Finding> {
    let (shared, total) = Some(counts).filter(|counts| ratio(*counts) >= limit)?;
    let other = &sections[other];
    // Integer arithmetic, so that e.g. 29/100 is 29% and not 28.999...%.
    let percent = (shared * 100).checked_div(total).unwrap_or(0);
    let message = format!(
        "section is {percent}% similar to {}:{}",
        other.summary.path, other.line
    );
    let summary = section.summary;
    Some(summary.finding(section.line, 1, Severity::Warning, message))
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

/// Packs three characters into one number, 21 bits each. Reversible, so equal codes mean
/// equal trigrams.
fn encode(w: [char; 3]) -> u64 {
    (w[0] as u64) << 42 | (w[1] as u64) << 21 | w[2] as u64
}

/// The three characters of a code made by [`encode`].
#[cfg(test)]
fn decode(code: u64) -> [char; 3] {
    [42, 21, 0].map(|shift| char::from_u32((code >> shift) as u32 & 0x1F_FFFF).unwrap())
}

/// The set of 3-character substrings of `body`, encoded, sorted and without repeats.
fn trigrams(body: &[char]) -> Vec<u64> {
    let mut codes: Vec<u64> = body
        .windows(3)
        .map(|w| encode([w[0], w[1], w[2]]))
        .collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

/// The sizes of the intersection and of the union of two trigram sets (sorted, without
/// repeats).
fn overlap(a: &[u64], b: &[u64]) -> (usize, usize) {
    let (mut i, mut j, mut shared) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        shared += usize::from(a[i] == b[j]);
        let (left, right) = (a[i], b[j]);
        i += usize::from(left <= right);
        j += usize::from(right <= left);
    }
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
    use crate::rules::Summary;
    use toml::Value;

    /// The defaults with `min_chars` and `similarity` set.
    fn config(min_chars: i64, similarity: f64) -> RuleConfig {
        let mut config = RuleConfig::defaults(&DuplicateSection);
        let values = &mut config.values;
        values.insert("min_chars".to_string(), Value::Integer(min_chars));
        values.insert("similarity".to_string(), Value::Float(similarity));
        config
    }

    /// Lints `files` (path, text) in order and returns the FR-3 findings (`check`) and the
    /// FR-7 findings (`check_all` on the summaries) together, in contract C-17 order, as
    /// `path:line:column: severity: message`.
    fn lint(files: &[(&str, &str)], config: &RuleConfig) -> Vec<String> {
        let mut findings = Vec::new();
        let mut summaries = Vec::new();
        for (index, (path, text)) in files.iter().enumerate() {
            let doc = Document::new(index, path, text);
            findings.extend(DuplicateSection.check(&doc, config));
            let mut summary = Summary::new(index, path);
            DuplicateSection.summarize(&doc, config, &mut summary);
            summaries.push(summary);
        }
        findings.extend(DuplicateSection.check_all(&summaries, config));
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

    /// The characters of `text`.
    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    /// The trigrams of `text`, decoded, in the order `trigrams` returns them.
    fn decoded(text: &str) -> Vec<String> {
        let codes = trigrams(&chars(text));
        codes
            .iter()
            .map(|&code| decode(code).iter().collect())
            .collect()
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
    fn fr_5_encode_decode_round_trip() {
        for trigram in [
            ['a', 'b', 'c'],
            ['\0', '\0', '\0'],
            [char::MAX, char::MAX, char::MAX],
            ['\0', char::MAX, 'a'],
            [char::MAX, '\0', '\0'],
            ['日', '本', '語'],
            ['🎉', 'a', '語'],
        ] {
            assert_eq!(decode(encode(trigram)), trigram, "{trigram:?}");
        }
    }

    #[test]
    fn fr_5_encode_packs_21_bits_per_character() {
        assert_eq!(encode(['\0', '\0', '\0']), 0);
        assert_eq!(encode(['a', 'b', 'c']), (0x61 << 42) | (0x62 << 21) | 0x63);
        assert_eq!(
            encode([char::MAX, char::MAX, char::MAX]),
            (0x10FFFF << 42) | (0x10FFFF << 21) | 0x10FFFF
        );
    }

    #[test]
    fn fr_5_distinct_trigrams_have_distinct_codes() {
        let letters = ['\0', '\u{1}', 'a', 'b', '語', '🎉', '\u{FFFFF}', char::MAX];
        let mut codes = std::collections::HashSet::new();
        for a in letters {
            for b in letters {
                for c in letters {
                    codes.insert(encode([a, b, c]));
                }
            }
        }
        assert_eq!(codes.len(), letters.len().pow(3));
    }

    #[test]
    fn fr_5_trigrams_are_sorted_and_deduped() {
        assert_eq!(decoded("abcabcab"), ["abc", "bca", "cab"]);
        assert_eq!(decoded("cbacba"), ["acb", "bac", "cba"]);
        assert_eq!(decoded(&"x".repeat(120)), ["xxx"]);
        let codes = trigrams(&chars(
            "the quick brown fox jumps over the lazy dog the end",
        ));
        assert!(codes.windows(2).all(|pair| pair[0] < pair[1]), "{codes:?}");
    }

    #[test]
    fn fr_5_trigrams_of_a_short_body_are_empty() {
        for text in ["", "a", "ab", "あい"] {
            assert_eq!(trigrams(&chars(text)), [0u64; 0], "{text:?}");
        }
        assert_eq!(decoded("abc"), ["abc"]);
    }

    #[test]
    fn fr_5_trigrams_count_characters_not_bytes() {
        assert_eq!(decoded("あいうえ"), ["あいう", "いうえ"]);
        assert_eq!(decoded("a🎉語b"), ["a🎉語", "🎉語b"]);
    }

    #[test]
    fn fr_5_overlap_merges_sorted_sets() {
        assert_eq!(overlap(&[1, 3, 5, 7], &[3, 4, 7, 9]), (2, 6));
        assert_eq!(overlap(&[1, 2, 3], &[1, 2, 3]), (3, 3));
        assert_eq!(overlap(&[1, 2], &[3, 4, 5]), (0, 5));
        assert_eq!(overlap(&[3, 4, 5], &[1, 2]), (0, 5));
        assert_eq!(overlap(&[2], &[1, 2, 3]), (1, 3));
        assert_eq!(overlap(&[u64::MAX], &[0, u64::MAX]), (1, 2));
    }

    #[test]
    fn fr_5_overlap_of_empty_sets_is_zero() {
        assert_eq!(overlap(&[], &[]), (0, 0));
        assert_eq!(overlap(&[], &[1, 2]), (0, 2));
        assert_eq!(overlap(&[1, 2], &[]), (0, 2));
        assert_eq!(ratio(overlap(&[], &[])), 0.0);
        assert_eq!(similarity("", ""), 0.0);
    }

    #[test]
    fn fr_3_check_reports_duplicate_headings_per_file() {
        let doc = Document::new(2, "a.md", "# S\nabcdef\n# S\nabcdef\n");
        let message = "duplicate heading 'S' (first at line 1)";
        assert_eq!(
            DuplicateSection.check(&doc, &config(5, 0.9)),
            [doc.finding(3, 1, Severity::Warning, message)]
        );
    }

    #[test]
    fn fr_6_summarize_keeps_sections_with_min_chars() {
        let doc = Document::new(0, "a.md", "# A\nabcdef\n# B\nabcd\n# C\nab cd\r\nef gh\n");
        let mut summary = Summary::new(0, "a.md");
        DuplicateSection.summarize(&doc, &config(5, 0.9), &mut summary);
        assert_eq!(
            summary.sections,
            [(1, "abcdef".to_string()), (5, "abcdefgh".to_string())]
        );
        assert!(summary.slugs.is_empty());
        assert!(summary.links.is_empty());
    }

    #[test]
    fn fr_7_check_all_reports_in_the_file_of_the_later_section() {
        let config = config(5, 0.9);
        let docs = [
            Document::new(0, "a.md", "# A\nabcdef\n"),
            Document::new(1, "b.md", "text\n\n# B\nabcdef\n"),
        ];
        let summaries: Vec<_> = docs
            .iter()
            .map(|doc| {
                let mut summary = Summary::new(doc.index, &doc.path);
                DuplicateSection.summarize(doc, &config, &mut summary);
                summary
            })
            .collect();
        let message = "section is 100% similar to a.md:1";
        assert_eq!(
            DuplicateSection.check_all(&summaries, &config),
            [docs[1].finding(3, 1, Severity::Warning, message)]
        );
    }

    #[test]
    fn fr_7_similarity_zero_reports_a_section_sharing_nothing() {
        // Every ratio is 0, so the first earlier section wins the tie and 0 >= 0.
        assert_eq!(
            small("# A\nabcdef\n# B\nuvwxyz\n# C\nmnopqr\n", 0.0),
            [
                "a.md:3:1: warning: section is 0% similar to a.md:1",
                "a.md:5:1: warning: section is 0% similar to a.md:1"
            ]
        );
        let files = [("a.md", "# A\nabcdef\n"), ("b.md", "# B\nuvwxyz\n")];
        assert_eq!(
            lint(&files, &config(5, 0.0)),
            ["b.md:1:1: warning: section is 0% similar to a.md:1"]
        );
    }

    #[test]
    fn fr_7_similarity_zero_still_names_the_most_similar_section() {
        assert_eq!(
            small("# A\nabcdef\n# B\nuvwxyz\n# C\nabcdeg\n", 0.0),
            [
                "a.md:3:1: warning: section is 0% similar to a.md:1",
                "a.md:5:1: warning: section is 60% similar to a.md:1"
            ]
        );
        assert_eq!(
            small("# A\nuvwxyz\n# B\nabcdef\n# C\nabcdeg\n", 0.0),
            [
                "a.md:3:1: warning: section is 0% similar to a.md:1",
                "a.md:5:1: warning: section is 60% similar to a.md:3"
            ]
        );
    }

    #[test]
    fn fr_7_similarity_zero_reports_sections_without_trigrams() {
        // Choice: 0/0 is 0.0 (FR-5), and 0.0 >= 0.0.
        assert_eq!(
            lint(&[("a.md", "# A\n# B\nab\n")], &config(0, 0.0)),
            ["a.md:2:1: warning: section is 0% similar to a.md:1"]
        );
    }

    #[test]
    fn fr_7_identical_sections_and_a_near_duplicate_name_the_first() {
        assert_eq!(
            small("# A\nabcdef\n# B\nabcdef\n# C\nabcdef\n# D\nabcdeg\n", 0.5),
            [
                "a.md:3:1: warning: section is 100% similar to a.md:1",
                "a.md:5:1: warning: section is 100% similar to a.md:1",
                "a.md:7:1: warning: section is 60% similar to a.md:1"
            ]
        );
    }

    #[test]
    fn fr_7_best_match_is_not_the_first_candidate() {
        // C shares 5 of 15 trigrams with A (33%) and 9 of 11 with B (81%).
        assert_eq!(
            small(
                "# A\nabcdefgxyzuv\n# B\nabcdefghijkm\n# C\nabcdefghijkl\n",
                0.3
            ),
            [
                "a.md:3:1: warning: section is 33% similar to a.md:1",
                "a.md:5:1: warning: section is 81% similar to a.md:3"
            ]
        );
        // An earlier 60% match, a later 100% match.
        assert_eq!(
            small("# A\nabcdef\n# B\nuvwxyz\n# C\nabcdeg\n# D\nabcdeg\n", 0.5),
            [
                "a.md:5:1: warning: section is 60% similar to a.md:1",
                "a.md:7:1: warning: section is 100% similar to a.md:5"
            ]
        );
    }

    #[test]
    fn fr_7_sections_of_very_different_size_are_not_reported() {
        // 4 of 24 trigrams (16%).
        let long = "abcdefghijklmnopqrstuvwxyz";
        assert_eq!(small(&format!("# A\nabcdef\n# B\n{long}\n"), 0.5), [""; 0]);
        assert_eq!(small(&format!("# A\n{long}\n# B\nabcdef\n"), 0.5), [""; 0]);
    }

    #[test]
    fn fr_7_a_section_of_different_size_does_not_hide_a_later_match() {
        let long = "abcdefghijklmnopqrstuvwxyz";
        assert_eq!(
            small(
                &format!("# A\nabcdef\n# B\n{long}\n# C\nabcdef\n# D\n{long}\n"),
                0.5
            ),
            [
                "a.md:5:1: warning: section is 100% similar to a.md:1",
                "a.md:7:1: warning: section is 100% similar to a.md:3"
            ]
        );
        assert_eq!(
            small(&format!("# A\n{long}\n# B\nabcdef\n# C\nabcdeg\n"), 0.5),
            ["a.md:5:1: warning: section is 60% similar to a.md:3"]
        );
    }

    #[test]
    fn fr_7_tie_between_different_sections_names_the_earlier_one() {
        // `abcdeg` and `abcdeh` both share 3 of 5 trigrams with `abcdef` and with each other.
        assert_eq!(
            small("# Z\nuvwxyz\n# A\nabcdeg\n# B\nabcdeh\n# C\nabcdef\n", 0.6),
            [
                "a.md:5:1: warning: section is 60% similar to a.md:3",
                "a.md:7:1: warning: section is 60% similar to a.md:3"
            ]
        );
        let files = [
            ("a.md", "# A\nabcdeg\n"),
            ("b.md", "# B\nabcdeh\n"),
            ("c.md", "# C\nabcdef\n"),
        ];
        assert_eq!(
            lint(&files, &config(5, 0.6)),
            [
                "b.md:1:1: warning: section is 60% similar to a.md:1",
                "c.md:1:1: warning: section is 60% similar to a.md:1"
            ]
        );
    }

    #[test]
    fn fr_7_similarity_one_reports_only_identical_sets() {
        // `abcabcabc` and `abcabc` differ as text but have the same three trigrams.
        assert_eq!(
            small(
                "# A\nabcdef\n# B\nabcdeg\n# C\nabcdef\n# D\nabcabcabc\n# E\nabcabc\n",
                1.0
            ),
            [
                "a.md:5:1: warning: section is 100% similar to a.md:1",
                "a.md:9:1: warning: section is 100% similar to a.md:7"
            ]
        );
        // 99 of 101 trigrams (98.01%).
        let text = drifted(1);
        assert_eq!(lint(&[("a.md", text.as_str())], &config(100, 1.0)), [""; 0]);
    }

    /// FR-6, FR-7 as written: compares every section of `bodies` (section `k` has its
    /// heading on line `2k + 1` of `a.md`) with every earlier one.
    fn all_pairs(bodies: &[String], limit: f64) -> Vec<String> {
        let sets: Vec<_> = bodies.iter().map(|body| trigrams(&chars(body))).collect();
        let mut expected = Vec::new();
        for (index, set) in sets.iter().enumerate() {
            let mut best: Option<(usize, (usize, usize))> = None;
            for (other, earlier) in sets[..index].iter().enumerate() {
                let counts = overlap(set, earlier);
                if best.is_none_or(|(_, highest)| ratio(counts) > ratio(highest)) {
                    best = Some((other, counts));
                }
            }
            if let Some((other, (shared, total))) = best.filter(|(_, c)| ratio(*c) >= limit) {
                let percent = (shared * 100).checked_div(total).unwrap_or(0);
                expected.push(format!(
                    "a.md:{}:1: warning: section is {percent}% similar to a.md:{}",
                    2 * index + 1,
                    2 * other + 1
                ));
            }
        }
        expected
    }

    #[test]
    fn fr_6_fr_7_search_equals_comparing_every_pair() {
        // 300 bodies of 5 to 16 letters over `a`-`c` from a fixed generator: many shared
        // trigrams, identical sets, ties and sizes far apart.
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        let mut next = |bound: u64| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) % bound
        };
        let bodies: Vec<String> = (0..300)
            .map(|_| {
                let length = 5 + next(12);
                (0..length)
                    .map(|_| (b'a' + next(3) as u8) as char)
                    .collect()
            })
            .collect();
        let text: String = bodies
            .iter()
            .enumerate()
            .map(|(index, body)| format!("# H{index}\n{body}\n"))
            .collect();
        for limit in [0.0, 0.1, 0.34, 0.5, 0.75, 0.9, 1.0] {
            assert_eq!(small(&text, limit), all_pairs(&bodies, limit), "{limit}");
        }
    }

    #[test]
    fn fr_6_fr_7_search_equals_comparing_every_pair_of_long_sections() {
        // 150 bodies of 40 to 120 letters over `a`-`d`; every third one is an earlier body
        // with up to four letters changed. Long enough for the deepest prefix count.
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = |bound: u64| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) % bound
        };
        let mut bodies: Vec<String> = Vec::new();
        for index in 0..150 {
            let mut body: Vec<char> = if index % 3 == 2 {
                chars(&bodies[next(index) as usize])
            } else {
                Vec::new()
            };
            if body.is_empty() {
                let length = 40 + next(81);
                body = (0..length)
                    .map(|_| (b'a' + next(4) as u8) as char)
                    .collect();
            } else {
                for _ in 0..next(5) {
                    let at = next(body.len() as u64) as usize;
                    body[at] = (b'a' + next(4) as u8) as char;
                }
            }
            bodies.push(body.into_iter().collect());
        }
        let text: String = bodies
            .iter()
            .enumerate()
            .map(|(index, body)| format!("# H{index}\n{body}\n"))
            .collect();
        for limit in [0.0, 0.5, 0.9, 1.0] {
            let found = small(&text, limit);
            assert_eq!(found, all_pairs(&bodies, limit), "{limit}");
            // The reference must have something to find at every limit.
            assert!(!found.is_empty(), "{limit}");
        }
    }

    #[test]
    fn fr_7_equal_body_names_the_first_section_with_the_same_trigrams() {
        // `abcabc` and `abcabcabc` are different bodies with the same three trigrams.
        assert_eq!(
            small("# A\nabcabc\n# B\nabcabcabc\n# C\nabcabcabc\n", 0.9),
            [
                "a.md:3:1: warning: section is 100% similar to a.md:1",
                "a.md:5:1: warning: section is 100% similar to a.md:1"
            ]
        );
        let files = [
            ("a.md", "# A\nabcabc\n"),
            ("b.md", "# B\nabcabcabc\n"),
            ("c.md", "# C\nabcabcabc\n"),
        ];
        assert_eq!(
            lint(&files, &config(5, 0.9)),
            [
                "b.md:1:1: warning: section is 100% similar to a.md:1",
                "c.md:1:1: warning: section is 100% similar to a.md:1"
            ]
        );
    }

    #[test]
    fn fr_7_equal_body_names_its_first_section_when_that_has_no_match() {
        assert_eq!(
            small(
                "# A\nabcabc\n# B\nabcabcabc\n# C\nabcabcabc\n# D\nabcabc\n",
                0.9
            ),
            [
                "a.md:3:1: warning: section is 100% similar to a.md:1",
                "a.md:5:1: warning: section is 100% similar to a.md:1",
                "a.md:7:1: warning: section is 100% similar to a.md:1"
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
