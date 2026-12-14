//! The rule registry and the [`Rule`] trait every rule implements.
//!
//! # Writing a rule
//! Each rule lives in its own module `src/rules/<rule_id>.rs` and touches no other file.
//! - Declare its options in [`Rule::options`]; the configuration loader validates them
//!   (unknown key, wrong type) and fills in defaults, so a rule only reads them through
//!   the [`RuleConfig`] accessors (`limit`, `integer`, `float`, `string`, `strings`, `string_table`).
//! - Implement [`Rule::check`] for findings that need one file. For findings that need every
//!   file of the run (contract C-37), return true from [`Rule::uses_all`], store what is
//!   needed of each file in its [`Summary`] with [`Rule::summarize`], and report from
//!   [`Rule::check_all`]. A [`Document`] is dropped as soon as its file is linted; only
//!   the summaries live until the end of the run.
//! - Build findings with [`Document::finding`] / [`Document::finding_at`], or
//!   [`Summary::finding`] in `check_all`. Leave the rule ID alone: the runner sets it and
//!   applies a configured severity.
//! - Use the document model instead of re-parsing: [`Document::events`] (CommonMark events with
//!   file offsets), [`Document::prose`] (prose blocks and sentences, contract C-30 and C-31),
//!   [`Document::headings`] and [`Document::section_body`] (contract C-32).

use std::collections::HashSet;

use crate::config::{Config, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

pub mod acronym_definition;
pub mod code_table_integrity;
pub mod context_clarity;
pub mod duplicate_section;
pub mod freshness;
pub mod frontmatter;
pub mod gfm_lint;
pub mod heading_content_alignment;
pub mod heading_hierarchy;
pub mod link_integrity;
pub mod markup_noise;
pub mod paragraph_nesting;
pub mod redundant_expression;
pub mod secret_pattern;
pub mod section_size;
pub mod sentence_complexity;
pub mod sentence_lint;
pub mod syntax_lint;
pub mod word_lint;

/// What a multi-file rule keeps of one file after its [`Document`] is dropped
/// (contract C-37). Each part is filled by [`Rule::summarize`] of the rule that reads it
/// and stays empty when that rule is not active.
pub struct Summary {
    /// Place of the file among the readable files, in lint order (contract C-7).
    pub index: usize,
    /// Displayed path of the file (contract C-6).
    pub path: String,
    /// The heading slugs of the file; filled by `link-integrity`.
    pub slugs: HashSet<String>,
    /// The links of the file as 1-based line, 1-based column and destination as written;
    /// filled by `link-integrity`.
    pub links: Vec<(usize, usize, String)>,
    /// The compared sections of the file as heading line and normalized body;
    /// filled by `duplicate-section`.
    pub sections: Vec<(usize, String)>,
}

impl Summary {
    /// An empty summary of the file with place `index` and displayed path `path`.
    pub fn new(index: usize, path: &str) -> Summary {
        Summary {
            index,
            path: path.to_string(),
            slugs: HashSet::new(),
            links: Vec::new(),
            sections: Vec::new(),
        }
    }

    /// Builds a finding at a 1-based line and column of this file, exactly as
    /// [`Document::finding`] does for a document with the same index and path. The rule
    /// ID is left empty for the runner.
    pub fn finding(
        &self,
        line: usize,
        column: usize,
        severity: Severity,
        message: String,
    ) -> Finding {
        Finding {
            file: self.index,
            path: self.path.clone(),
            line,
            column,
            severity,
            rule: "",
            message,
        }
    }
}

/// A lint rule. Its ID is its feature name (contract summary).
pub trait Rule: Send + Sync {
    /// The rule ID used in output, `--rule` and `[rules.<rule-id>]`.
    fn id(&self) -> &'static str;

    /// The rule-specific options, in the order the spec defines them.
    fn options(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// Runs once before linting when the rule is active. A rule that needs something
    /// outside the Markdown (the configured terms, today's date) loads it here and stores it
    /// with [`RuleConfig::set_data`], which keeps `check` pure.
    ///
    /// `all` is the whole configuration, read-only: its `dir` is the directory of the
    /// configuration file (empty for the current directory), and its `rules` let a rule read
    /// another rule's options or the `[[terms]]` and `[[acronyms]]` of the configuration. An `Err`
    /// is printed as `md-lint: <message>` and ends the run with exit code 2 before any file
    /// is linted.
    fn prepare(&self, _config: &mut RuleConfig, _all: &Config) -> Result<(), String> {
        Ok(())
    }

    /// Returns the findings for one file.
    fn check(&self, _doc: &Document, _config: &RuleConfig) -> Vec<Finding> {
        Vec::new()
    }

    /// Whether the rule implements [`Rule::summarize`] and [`Rule::check_all`]. When no
    /// active rule does, the runner keeps nothing of a file after linting it.
    fn uses_all(&self) -> bool {
        false
    }

    /// Stores in `summary` what [`Rule::check_all`] needs of `doc`. Runs once per file
    /// when the rule is active; the default stores nothing.
    fn summarize(&self, _doc: &Document, _config: &RuleConfig, _summary: &mut Summary) {}

    /// Returns the findings that need every file of the run. `summaries` is in lint order
    /// (contract C-7) and holds only the files that could be read.
    /// `summaries[i].index == i`.
    fn check_all(&self, _summaries: &[Summary], _config: &RuleConfig) -> Vec<Finding> {
        Vec::new()
    }
}

/// Every rule, in byte-wise order of its ID.
pub fn all() -> &'static [&'static dyn Rule] {
    &[
        &acronym_definition::AcronymDefinition,
        &code_table_integrity::CodeTableIntegrity,
        &context_clarity::ContextClarity,
        &duplicate_section::DuplicateSection,
        &freshness::Freshness,
        &frontmatter::Frontmatter,
        &gfm_lint::GfmLint,
        &heading_content_alignment::HeadingContentAlignment,
        &heading_hierarchy::HeadingHierarchy,
        &link_integrity::LinkIntegrity,
        &markup_noise::MarkupNoise,
        &paragraph_nesting::ParagraphNesting,
        &redundant_expression::RedundantExpression,
        &secret_pattern::SecretPattern,
        &section_size::SectionSize,
        &sentence_complexity::SentenceComplexity,
        &sentence_lint::SentenceLint,
        &syntax_lint::SyntaxLint,
        &word_lint::WordLint,
    ]
}

/// Looks a rule up by ID.
pub fn find(id: &str) -> Option<&'static dyn Rule> {
    all().iter().copied().find(|rule| rule.id() == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_sorted_and_unique() {
        let ids: Vec<_> = all().iter().map(|rule| rule.id()).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids, sorted);
        assert_eq!(ids.len(), 19);
    }

    #[test]
    fn find_known_and_unknown() {
        assert_eq!(find("word-lint").map(|rule| rule.id()), Some("word-lint"));
        assert!(find("nope").is_none());
    }

    #[test]
    fn gfm_lint_is_registered_between_frontmatter_and_heading_content_alignment() {
        let ids: Vec<_> = all().iter().map(|rule| rule.id()).collect();
        assert_eq!(
            ids[5..8],
            ["frontmatter", "gfm-lint", "heading-content-alignment"]
        );
        assert_eq!(find("gfm-lint").map(|rule| rule.id()), Some("gfm-lint"));
    }

    #[test]
    fn c_37_only_the_multi_file_rules_use_all() {
        let ids: Vec<_> = all()
            .iter()
            .filter(|rule| rule.uses_all())
            .map(|rule| rule.id())
            .collect();
        assert_eq!(ids, ["duplicate-section", "link-integrity"]);
    }

    #[test]
    fn c_37_new_summary_is_empty() {
        let summary = Summary::new(3, "docs/a.md");
        assert_eq!((summary.index, summary.path.as_str()), (3, "docs/a.md"));
        assert!(summary.slugs.is_empty());
        assert!(summary.links.is_empty());
        assert!(summary.sections.is_empty());
    }
}
