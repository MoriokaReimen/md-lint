//! Rule `word-lint` (spec: `specs/word-lint/requirement.md`).

use super::Rule;

/// The `word-lint` rule. Not implemented yet: it reports nothing.
pub struct WordLint;

impl Rule for WordLint {
    fn id(&self) -> &'static str {
        "word-lint"
    }
}
