//! Rule `redundant-expression` (spec: `specs/redundant-expression/requirement.md`).

use super::Rule;

/// The `redundant-expression` rule. Not implemented yet: it reports nothing.
pub struct RedundantExpression;

impl Rule for RedundantExpression {
    fn id(&self) -> &'static str {
        "redundant-expression"
    }
}
