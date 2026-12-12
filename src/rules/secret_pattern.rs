//! Rule `secret-pattern` (spec: `specs/secret-pattern/requirement.md`).

use super::Rule;

/// The `secret-pattern` rule. Not implemented yet: it reports nothing.
pub struct SecretPattern;

impl Rule for SecretPattern {
    fn id(&self) -> &'static str {
        "secret-pattern"
    }
}
