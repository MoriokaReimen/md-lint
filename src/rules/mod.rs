//! The rule registry and the [`Rule`] trait every rule implements.
//!
//! # Writing a rule
//! Each rule lives in its own module `src/rules/<rule_id>.rs` and touches no other file.
//! - Declare its options in [`Rule::options`]; the configuration loader validates them
//!   (unknown key, wrong type) and fills in defaults, so a rule only reads them through
//!   the [`RuleConfig`] accessors (`limit`, `integer`, `float`, `string`, `strings`, `string_table`).
//! - Implement [`Rule::check`] for findings that need one file, [`Rule::check_all`] for
//!   findings that need every file of the run (contract C-37).
//! - Build findings with [`Document::finding`] / [`Document::finding_at`]. Leave the rule ID
//!   alone: the runner sets it and applies a configured severity.
//! - Use the document model instead of re-parsing: [`Document::events`] (CommonMark events with
//!   file offsets), [`Document::prose`] (prose blocks and sentences, contract C-30 and C-31),
//!   [`Document::headings`] and [`Document::section_body`] (contract C-32).

use crate::config::{Config, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::Finding;

pub mod acronym_definition;
pub mod code_table_integrity;
pub mod context_clarity;
pub mod duplicate_section;
pub mod freshness;
pub mod frontmatter;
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

    /// Returns the findings that need every file of the run. `docs` is in lint order
    /// (contract C-7) and holds only the files that could be read. `docs[i].index == i`.
    fn check_all(&self, _docs: &[Document], _config: &RuleConfig) -> Vec<Finding> {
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
        assert_eq!(ids.len(), 18);
    }

    #[test]
    fn find_known_and_unknown() {
        assert_eq!(find("word-lint").map(|rule| rule.id()), Some("word-lint"));
        assert!(find("nope").is_none());
    }
}
