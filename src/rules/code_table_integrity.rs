//! Rule `code-table-integrity` (spec: `specs/code-table-integrity/requirement.md`).

use super::Rule;

/// The `code-table-integrity` rule. Not implemented yet: it reports nothing.
pub struct CodeTableIntegrity;

impl Rule for CodeTableIntegrity {
    fn id(&self) -> &'static str {
        "code-table-integrity"
    }
}
