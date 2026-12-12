//! Rule `duplicate-section` (spec: `specs/duplicate-section/requirement.md`).

use super::Rule;

/// The `duplicate-section` rule. Not implemented yet: it reports nothing.
pub struct DuplicateSection;

impl Rule for DuplicateSection {
    fn id(&self) -> &'static str {
        "duplicate-section"
    }
}
