//! Rule `sentence-complexity` (spec: `specs/sentence-complexity/requirement.md`).

use super::Rule;

/// The `sentence-complexity` rule. Not implemented yet: it reports nothing.
pub struct SentenceComplexity;

impl Rule for SentenceComplexity {
    fn id(&self) -> &'static str {
        "sentence-complexity"
    }
}
