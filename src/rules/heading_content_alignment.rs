//! Rule `heading-content-alignment` (spec: `specs/heading-content-alignment/requirement.md`).

use super::Rule;

/// The `heading-content-alignment` rule. Not implemented yet: it reports nothing.
pub struct HeadingContentAlignment;

impl Rule for HeadingContentAlignment {
    fn id(&self) -> &'static str {
        "heading-content-alignment"
    }
}
