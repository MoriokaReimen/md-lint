//! Rule `word-lint` (spec: `specs/word-lint/requirement.md`).

use aho_corasick::AhoCorasick;

use super::Rule;
use crate::config::{Config, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// One `[[terms]]` entry of the configuration (config-dictionary FR-1): a preferred
/// spelling and the variants that should be rewritten to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    /// The spelling to use.
    pub preferred: String,
    /// The spellings reported as `'<variant>' should be '<preferred>'` (FR-4).
    pub variants: Vec<String>,
}

/// One `[[acronyms]]` entry of the configuration (config-dictionary FR-2). `word-lint`
/// reports nothing for it; rule `acronym-definition` reads it (acronym-definition FR-4, FR-6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acronym {
    /// The acronym, e.g. `RAG` (acronym-definition FR-1).
    pub name: String,
    /// What the acronym stands for; not empty after trimming whitespace (config-dictionary FR-5).
    pub expansion: String,
}

/// A string to look for, and the preferred term to report when it is a variant.
struct Candidate<'a> {
    text: &'a str,
    preferred: Option<&'a str>,
}

/// Every non-empty preferred term and variant of `terms` (FR-3).
fn candidates(terms: &[Term]) -> Vec<Candidate<'_>> {
    terms
        .iter()
        .flat_map(|term| {
            let preferred = std::iter::once(Candidate {
                text: &term.preferred,
                preferred: None,
            });
            preferred.chain(term.variants.iter().map(|variant| Candidate {
                text: variant,
                preferred: Some(&term.preferred),
            }))
        })
        // An empty string would match everywhere.
        .filter(|candidate| !candidate.text.is_empty())
        .collect()
}

/// True when `text[start..end]` is not glued to an ASCII letter or digit on either side.
/// Choice: any other neighbour, Japanese text included, is a word boundary (FR-3).
fn at_word_boundaries(text: &str, start: usize, end: usize) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric();
    !text[..start].chars().next_back().is_some_and(word)
        && !text[end..].chars().next().is_some_and(word)
}

/// The variant matches in `text` as `(byte index, message)`, left to right without
/// overlap; at each position the longest candidate that may match there wins (FR-3, FR-4).
///
/// Every occurrence is found with an overlapping search, so that an ASCII candidate that
/// fails its word boundaries leaves room for a shorter candidate at the same position.
fn variant_matches(
    text: &str,
    matcher: &AhoCorasick,
    candidates: &[Candidate<'_>],
) -> Vec<(usize, String)> {
    let mut hits: Vec<(usize, usize, &Candidate<'_>)> = matcher
        .find_overlapping_iter(text)
        .map(|hit| {
            (
                hit.start(),
                hit.end(),
                &candidates[hit.pattern().as_usize()],
            )
        })
        .filter(|&(start, end, candidate)| {
            !candidate.text.is_ascii() || at_word_boundaries(text, start, end)
        })
        .collect();
    hits.sort_by_key(|&(start, end, _)| (start, std::cmp::Reverse(end)));
    let mut found = Vec::new();
    let mut next = 0;
    for (start, end, candidate) in hits {
        if start < next {
            continue;
        }
        next = end;
        if let Some(preferred) = candidate.preferred {
            found.push((
                start,
                format!("'{}' should be '{preferred}'", candidate.text),
            ));
        }
    }
    found
}

/// The `word-lint` rule: reports variants of the configuration's terms found in prose as
/// warnings.
pub struct WordLint;

impl Rule for WordLint {
    fn id(&self) -> &'static str {
        "word-lint"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// Stores the `[[terms]]` of the configuration as `Vec<Term>` (FR-1).
    fn prepare(&self, config: &mut RuleConfig, all: &Config) -> Result<(), String> {
        config.set_data(all.terms.clone());
        Ok(())
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let Some(terms) = config.data::<Vec<Term>>() else {
            return Vec::new();
        };
        let candidates = candidates(terms);
        // The default `Standard` match kind is the one that allows overlapping search.
        // Building fails only past the crate's size limits; then nothing is reported.
        let Ok(matcher) = AhoCorasick::new(candidates.iter().map(|candidate| candidate.text))
        else {
            return Vec::new();
        };
        let mut findings = Vec::new();
        for block in &doc.prose {
            for (index, message) in variant_matches(&block.text, &matcher, &candidates) {
                findings.push(doc.finding_at(block.offset(index), Severity::Warning, message));
            }
        }
        findings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleConfig;
    use crate::document::Document;
    use crate::finding::Severity;

    fn term(preferred: &str, variants: &[&str]) -> Term {
        Term {
            preferred: preferred.to_string(),
            variants: variants.iter().map(|v| v.to_string()).collect(),
        }
    }

    /// Runs the rule on `markdown` with `terms` injected the way `prepare` stores them, and
    /// returns `(line, column, message)` sorted by position.
    fn check(terms: Vec<Term>, markdown: &str) -> Vec<(usize, usize, String)> {
        let mut config = RuleConfig::defaults(&WordLint);
        config.set_data(terms);
        let doc = Document::new(0, "a.md", markdown);
        let findings = WordLint.check(&doc, &config);
        assert!(findings.iter().all(|f| f.severity == Severity::Warning));
        assert!(findings.iter().all(|f| f.rule.is_empty()));
        let mut found: Vec<_> = findings
            .into_iter()
            .map(|f| (f.line, f.column, f.message))
            .collect();
        found.sort();
        found
    }

    fn server() -> Vec<Term> {
        vec![term("サーバー", &["サーバ"])]
    }

    fn github() -> Vec<Term> {
        vec![term("GitHub", &["Github", "github"])]
    }

    const SERVER: &str = "'サーバ' should be 'サーバー'";

    // ---- terms of the configuration file (FR-1) ----

    #[test]
    fn fr_1_rule_has_no_options() {
        assert!(WordLint.options().is_empty());
    }

    #[test]
    fn fr_1_without_terms_data_reports_nothing_but_with_it_reports() {
        let doc = Document::new(0, "a.md", "サーバ\n");
        let config = RuleConfig::defaults(&WordLint);
        assert!(WordLint.check(&doc, &config).is_empty());
        assert_eq!(check(server(), "サーバ\n"), [(1, 1, SERVER.to_string())]);
    }

    /// Runs `prepare` with `all` and then `check` on `markdown`.
    fn prepare_and_check(all: &Config, markdown: &str) -> Vec<Finding> {
        let mut config = RuleConfig::defaults(&WordLint);
        WordLint.prepare(&mut config, all).unwrap();
        WordLint.check(&Document::new(0, "a.md", markdown), &config)
    }

    #[test]
    fn fr_1_prepare_reads_the_terms_of_the_configuration() {
        let all = Config {
            terms: server(),
            ..Config::default()
        };
        let found = prepare_and_check(&all, "サーバ\n");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].message, SERVER);
        assert_eq!((found[0].line, found[0].column), (1, 1));
    }

    #[test]
    fn fr_1_prepare_without_terms_reports_nothing() {
        assert!(prepare_and_check(&Config::default(), "サーバ\n").is_empty());
    }

    #[test]
    fn fr_1_acronyms_of_the_configuration_are_not_reported() {
        let all = Config {
            acronyms: vec![Acronym {
                name: "RAG".to_string(),
                expansion: "x".to_string(),
            }],
            ..Config::default()
        };
        assert!(prepare_and_check(&all, "RAGを使う。\n").is_empty());
    }

    // ---- check (FR-3, FR-4) ----

    #[test]
    fn fr_4_reports_variant_but_not_preferred() {
        assert_eq!(
            check(server(), "サーバを起動し、サーバーを止める。\n"),
            [(1, 1, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_reports_every_match_at_its_first_character() {
        assert_eq!(
            check(server(), "このサーバとあのサーバ\n"),
            [(1, 3, SERVER.to_string()), (1, 9, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_3_english_term_is_case_sensitive_and_needs_word_boundaries() {
        assert_eq!(
            check(
                github(),
                "Use Github, github, GITHUB and GitHub. Githubber.\n"
            ),
            [
                (1, 5, "'Github' should be 'GitHub'".to_string()),
                (1, 13, "'github' should be 'GitHub'".to_string()),
            ]
        );
    }

    #[test]
    fn fr_3_english_term_inside_a_longer_word_does_not_match() {
        let message = "'Github' should be 'GitHub'".to_string();
        assert_eq!(
            check(github(), "MyGithub Github2 Github\n"),
            [(1, 18, message)]
        );
    }

    #[test]
    fn fr_3_english_term_matches_next_to_punctuation_and_at_block_edges() {
        let message = "'Github' should be 'GitHub'".to_string();
        assert_eq!(
            check(github(), "Github\n\n(Github)\n"),
            [(1, 1, message.clone()), (3, 2, message)]
        );
    }

    // Choice: a Japanese character next to an English term is a word boundary (the "word" of an
    // ASCII-only term is made of ASCII letters and digits), so `Githubを使う` is reported.
    #[test]
    fn fr_3_english_term_matches_next_to_japanese_text() {
        assert_eq!(
            check(github(), "今日はGithubを使う。\n"),
            [(1, 4, "'Github' should be 'GitHub'".to_string())]
        );
    }

    #[test]
    fn fr_3_non_ascii_term_matches_anywhere() {
        assert_eq!(
            check(
                vec![term("Webサーバー", &["Webサーバ"])],
                "MyWebサーバ管理\n"
            ),
            [(1, 3, "'Webサーバ' should be 'Webサーバー'".to_string())]
        );
    }

    #[test]
    fn fr_3_longest_match_wins_and_matches_do_not_overlap() {
        let terms = vec![
            term("データ", &["データー"]),
            term("データベース", &["データーベース"]),
        ];
        assert_eq!(
            check(terms, "データーベースとデーター\n"),
            [
                (
                    1,
                    1,
                    "'データーベース' should be 'データベース'".to_string()
                ),
                (1, 9, "'データー' should be 'データ'".to_string()),
            ]
        );
    }

    #[test]
    fn fr_3_scan_resumes_after_a_match() {
        assert_eq!(
            check(vec![term("ア", &["ああ"])], "あああ\n"),
            [(1, 1, "'ああ' should be 'ア'".to_string())]
        );
    }

    #[test]
    fn fr_3_longer_preferred_term_hides_a_variant_of_another_term() {
        let terms = vec![term("Java", &["java"]), term("java script", &[])];
        assert_eq!(
            check(terms, "java script and java\n"),
            [(1, 17, "'java' should be 'Java'".to_string())]
        );
    }

    #[test]
    fn fr_3_checks_headings_list_items_and_block_quotes() {
        assert_eq!(
            check(server(), "# サーバ\n\n- サーバ\n\n> サーバ\n"),
            [
                (1, 3, SERVER.to_string()),
                (3, 3, SERVER.to_string()),
                (5, 3, SERVER.to_string()),
            ]
        );
    }

    #[test]
    fn fr_3_skips_code_html_and_link_destinations() {
        let markdown = "`サーバ`\n\n```\nサーバ\n```\n\n    サーバ\n\n<div>サーバ</div>\n\n[サーバ管理](サーバ.md)\n";
        assert_eq!(check(server(), markdown), [(11, 2, SERVER.to_string())]);
    }

    #[test]
    fn fr_3_skips_frontmatter_and_counts_its_lines() {
        assert_eq!(
            check(server(), "---\ntitle: サーバ\n---\nサーバ\n"),
            [(4, 1, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_position_on_a_later_line_of_a_paragraph() {
        assert_eq!(
            check(server(), "一行目\nここでサーバ\n"),
            [(2, 4, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_crlf_line_endings() {
        assert_eq!(
            check(server(), "ok\r\n\r\nサーバ管理\r\n"),
            [(3, 1, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_empty_whitespace_and_no_trailing_newline() {
        assert!(check(server(), "").is_empty());
        assert!(check(server(), " \n\n\t\n").is_empty());
        assert_eq!(check(server(), "サーバ"), [(1, 1, SERVER.to_string())]);
    }

    #[test]
    fn fr_4_empty_dictionary_reports_nothing_and_filled_one_reports() {
        assert!(check(Vec::new(), "サーバ\n").is_empty());
        assert_eq!(check(server(), "サーバ\n"), [(1, 1, SERVER.to_string())]);
    }
}
