//! Rule `sentence-lint` (spec: `specs/sentence-lint/requirement.md`).

use super::Rule;

/// The `sentence-lint` rule. Not implemented yet: it reports nothing.
pub struct SentenceLint;

impl Rule for SentenceLint {
    fn id(&self) -> &'static str {
        "sentence-lint"
    }
}
