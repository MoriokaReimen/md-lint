//! Rule `section-size` (spec: `specs/section-size/requirement.md`).

use super::Rule;

/// The `section-size` rule. Not implemented yet: it reports nothing.
pub struct SectionSize;

impl Rule for SectionSize {
    fn id(&self) -> &'static str {
        "section-size"
    }
}
