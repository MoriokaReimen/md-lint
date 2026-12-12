//! Rule `paragraph-nesting` (spec: `specs/paragraph-nesting/requirement.md`).

use super::Rule;

/// The `paragraph-nesting` rule. Not implemented yet: it reports nothing.
pub struct ParagraphNesting;

impl Rule for ParagraphNesting {
    fn id(&self) -> &'static str {
        "paragraph-nesting"
    }
}
