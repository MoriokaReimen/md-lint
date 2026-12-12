//! Rule `markup-noise` (spec: `specs/markup-noise/requirement.md`).

use super::Rule;

/// The `markup-noise` rule. Not implemented yet: it reports nothing.
pub struct MarkupNoise;

impl Rule for MarkupNoise {
    fn id(&self) -> &'static str {
        "markup-noise"
    }
}
