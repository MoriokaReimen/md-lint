//! Rule `syntax-lint` (spec: `specs/syntax-lint/requirement.md`).

use super::Rule;

/// The `syntax-lint` rule. Not implemented yet: it reports nothing.
pub struct SyntaxLint;

impl Rule for SyntaxLint {
    fn id(&self) -> &'static str {
        "syntax-lint"
    }
}
