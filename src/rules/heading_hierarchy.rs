//! Rule `heading-hierarchy` (spec: `specs/heading-hierarchy/requirement.md`).

use super::Rule;

/// The `heading-hierarchy` rule. Not implemented yet: it reports nothing.
pub struct HeadingHierarchy;

impl Rule for HeadingHierarchy {
    fn id(&self) -> &'static str {
        "heading-hierarchy"
    }
}
