//! Rule `acronym-definition` (spec: `specs/acronym-definition/requirement.md`).

use super::Rule;

/// The `acronym-definition` rule. Not implemented yet: it reports nothing.
pub struct AcronymDefinition;

impl Rule for AcronymDefinition {
    fn id(&self) -> &'static str {
        "acronym-definition"
    }
}
