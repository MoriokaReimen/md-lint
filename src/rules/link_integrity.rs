//! Rule `link-integrity` (spec: `specs/link-integrity/requirement.md`).

use super::Rule;

/// The `link-integrity` rule. Not implemented yet: it reports nothing.
pub struct LinkIntegrity;

impl Rule for LinkIntegrity {
    fn id(&self) -> &'static str {
        "link-integrity"
    }
}
