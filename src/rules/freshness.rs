//! Rule `freshness` (spec: `specs/freshness/requirement.md`).

use super::Rule;

/// The `freshness` rule. Not implemented yet: it reports nothing.
pub struct Freshness;

impl Rule for Freshness {
    fn id(&self) -> &'static str {
        "freshness"
    }
}
