//! Rule `context-clarity` (spec: `specs/context-clarity/requirement.md`).

use super::Rule;

/// The `context-clarity` rule. Not implemented yet: it reports nothing.
pub struct ContextClarity;

impl Rule for ContextClarity {
    fn id(&self) -> &'static str {
        "context-clarity"
    }
}
