//! Rule `frontmatter` (spec: `specs/frontmatter/requirement.md`).

use super::Rule;

/// The `frontmatter` rule. Not implemented yet: it reports nothing.
pub struct Frontmatter;

impl Rule for Frontmatter {
    fn id(&self) -> &'static str {
        "frontmatter"
    }
}
