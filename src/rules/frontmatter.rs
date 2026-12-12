//! Rule `frontmatter` (spec: `specs/frontmatter/requirement.md`).

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::{self, Document, FrontmatterKind};
use crate::finding::{Finding, Severity};

/// The `frontmatter` rule: reports frontmatter that does not parse, is not closed, is not
/// a mapping, or lacks a key of option `required_keys`.
pub struct Frontmatter;

impl Rule for Frontmatter {
    fn id(&self) -> &'static str {
        "frontmatter"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[OptionSpec {
            name: "required_keys",
            kind: OptionKind::StringArray,
            default: "[]",
        }]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        problems(doc.frontmatter.as_ref(), &config.strings("required_keys"))
            .into_iter()
            .map(|message| doc.finding(1, 1, Severity::Error, message))
            .collect()
    }
}

/// Returns the message of every finding for one file (FR-1 to FR-8), without position
/// or severity: every finding of this rule is an `error` at line 1, column 1.
///
/// `block` is the file's frontmatter ([`Document::frontmatter`]), `None` when line 1 opens
/// none. `required_keys` is the option of FR-5. Missing keys are listed in the order of
/// `required_keys`; a syntax, unclosed or not-a-mapping problem is the only message (FR-8).
fn problems(block: Option<&document::Frontmatter>, required_keys: &[String]) -> Vec<String> {
    let Some(block) = block else {
        let missing = (!required_keys.is_empty()).then(|| "missing frontmatter".to_string());
        return missing.into_iter().collect();
    };
    if !block.closed {
        return vec!["unclosed frontmatter".to_string()];
    }
    let has_key = match block.kind {
        FrontmatterKind::Yaml => yaml_keys(&block.text),
        FrontmatterKind::Toml => toml_keys(&block.text),
    };
    match has_key {
        Ok(has_key) => required_keys
            .iter()
            .filter(|key| !has_key(key))
            .map(|key| format!("missing frontmatter key '{key}'"))
            .collect(),
        Err(message) => vec![message.to_string()],
    }
}

/// Tells whether the frontmatter mapping has a top-level key, or the message of FR-1, FR-2 or FR-4.
type Keys = Result<Box<dyn Fn(&str) -> bool>, &'static str>;

/// Parses YAML frontmatter (FR-1, FR-4).
fn yaml_keys(text: &str) -> Keys {
    // FR-4 read literally: "empty" is no content at all (blank lines only). A lone `null`
    // or a comment-only block parses to null and is reported as not a mapping.
    if text.trim().is_empty() {
        return Ok(Box::new(|_| false));
    }
    // Deserializing into `Value` rejects a duplicate mapping key (FR-1).
    match serde_yaml_ng::from_str(text) {
        Ok(serde_yaml_ng::Value::Mapping(map)) => Ok(Box::new(move |key| map.contains_key(key))),
        Ok(_) => Err("frontmatter is not a mapping"),
        Err(_) => Err("invalid YAML frontmatter"),
    }
}

/// Parses TOML frontmatter (FR-2). A TOML document is always a table.
fn toml_keys(text: &str) -> Keys {
    match text.parse::<toml::Table>() {
        Ok(table) => Ok(Box::new(move |key| table.contains_key(key))),
        Err(_) => Err("invalid TOML frontmatter"),
    }
}

#[cfg(test)]
mod tests {
    use toml::Value;

    use super::*;
    use crate::config::{OptionKind, RuleConfig};
    use crate::document::Document;
    use crate::finding::Severity;

    /// The messages `problems` gives for the file `text` with the given required keys.
    fn messages(text: &str, keys: &[&str]) -> Vec<String> {
        let doc = Document::new(0, "a.md", text);
        let keys: Vec<String> = keys.iter().map(|key| key.to_string()).collect();
        problems(doc.frontmatter.as_ref(), &keys)
    }

    /// The findings of `Rule::check` as `(line, column, severity, rule, message)`.
    fn checked(text: &str, keys: &[&str]) -> Vec<(usize, usize, Severity, &'static str, String)> {
        let mut config = RuleConfig::defaults(&Frontmatter);
        let keys = keys.iter().map(|key| Value::String(key.to_string()));
        config
            .values
            .insert("required_keys".to_string(), Value::Array(keys.collect()));
        let doc = Document::new(0, "a.md", text);
        let findings = Frontmatter.check(&doc, &config);
        let fields = |f: crate::finding::Finding| (f.line, f.column, f.severity, f.rule, f.message);
        findings.into_iter().map(fields).collect()
    }

    const NONE: [&str; 0] = [];

    #[test]
    fn fr_1_valid_yaml_mapping_is_not_reported() {
        assert_eq!(
            messages("---\ntitle: a\ntags: [x, y]\n---\n# A\n", &[]),
            NONE
        );
    }

    #[test]
    fn fr_1_yaml_syntax_error() {
        assert_eq!(
            messages("---\ntitle: [a\n---\n# A\n", &[]),
            ["invalid YAML frontmatter"]
        );
    }

    #[test]
    fn fr_1_duplicate_yaml_key() {
        assert_eq!(
            messages("---\ntitle: a\ntitle: b\n---\n", &[]),
            ["invalid YAML frontmatter"]
        );
    }

    #[test]
    fn fr_1_crlf_and_no_trailing_newline() {
        assert_eq!(
            messages("---\r\ntitle: a\r\n---\r\n# A\r\n", &["title"]),
            NONE
        );
        assert_eq!(messages("---\ntitle: a\n---", &["title"]), NONE);
        assert_eq!(
            messages("---\r\ntitle: [a\r\n---\r\n", &[]),
            ["invalid YAML frontmatter"]
        );
    }

    #[test]
    fn fr_2_valid_toml_is_not_reported() {
        assert_eq!(messages("+++\ntitle = \"a\"\n+++\n# A\n", &[]), NONE);
        assert_eq!(messages("+++\n+++\n", &[]), NONE);
    }

    #[test]
    fn fr_2_toml_syntax_error() {
        assert_eq!(
            messages("+++\ntitle = \n+++\n", &[]),
            ["invalid TOML frontmatter"]
        );
    }

    #[test]
    fn fr_2_duplicate_toml_key_does_not_parse() {
        assert_eq!(
            messages("+++\na = 1\na = 2\n+++\n", &[]),
            ["invalid TOML frontmatter"]
        );
    }

    #[test]
    fn fr_2_yaml_text_between_toml_delimiters() {
        assert_eq!(
            messages("+++\ntitle: a\n+++\n", &[]),
            ["invalid TOML frontmatter"]
        );
    }

    #[test]
    fn fr_3_unclosed_yaml_and_toml() {
        assert_eq!(
            messages("---\ntitle: a\n# A\n", &[]),
            ["unclosed frontmatter"]
        );
        assert_eq!(
            messages("+++\ntitle = \"a\"\n", &[]),
            ["unclosed frontmatter"]
        );
        assert_eq!(messages("---", &[]), ["unclosed frontmatter"]);
    }

    #[test]
    fn fr_3_other_delimiter_does_not_close() {
        assert_eq!(
            messages("---\ntitle: a\n+++\n", &[]),
            ["unclosed frontmatter"]
        );
    }

    #[test]
    fn fr_4_sequence_and_scalar_are_not_mappings() {
        assert_eq!(
            messages("---\n- a\n- b\n---\n", &[]),
            ["frontmatter is not a mapping"]
        );
        assert_eq!(
            messages("---\njust text\n---\n", &[]),
            ["frontmatter is not a mapping"]
        );
    }

    #[test]
    fn fr_4_empty_frontmatter_is_an_empty_mapping() {
        assert_eq!(messages("---\n---\n# A\n", &[]), NONE);
        // Only blank lines is read as empty too.
        assert_eq!(messages("---\n\n---\n", &[]), NONE);
        assert_eq!(
            messages("---\n---\n", &["title"]),
            ["missing frontmatter key 'title'"]
        );
    }

    #[test]
    fn fr_5_required_keys_option_defaults_to_empty_array() {
        let options = Frontmatter.options();
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].name, "required_keys");
        assert_eq!(options[0].kind, OptionKind::StringArray);
        assert_eq!(options[0].default_value(), Value::Array(Vec::new()));
    }

    #[test]
    fn fr_6_missing_keys_in_required_order() {
        assert_eq!(
            messages("---\ntitle: a\n---\n", &["title", "tags", "updated"]),
            [
                "missing frontmatter key 'tags'",
                "missing frontmatter key 'updated'"
            ]
        );
    }

    #[test]
    fn fr_6_toml_keys() {
        let text = "+++\ntitle = \"a\"\nupdated = 2026-01-01\n[tags]\nx = 1\n+++\n";
        assert_eq!(messages(text, &["title", "tags", "updated"]), NONE);
        assert_eq!(
            messages("+++\n+++\n", &["title"]),
            ["missing frontmatter key 'title'"]
        );
    }

    #[test]
    fn fr_6_nested_key_is_not_a_top_level_key() {
        assert_eq!(
            messages("---\nmeta:\n  title: a\n---\n", &["title"]),
            ["missing frontmatter key 'title'"]
        );
    }

    #[test]
    fn fr_6_key_with_null_value_is_present() {
        // FR-6 asks whether the mapping has the key; values are out of scope.
        assert_eq!(messages("---\ntitle:\n---\n", &["title"]), NONE);
    }

    #[test]
    fn fr_7_no_frontmatter() {
        assert_eq!(messages("# A\n", &[]), NONE);
        assert_eq!(messages("", &[]), NONE);
        assert_eq!(
            messages("# A\n", &["title", "tags"]),
            ["missing frontmatter"]
        );
        assert_eq!(messages("", &["title"]), ["missing frontmatter"]);
        assert_eq!(messages(" \n\n", &["title"]), ["missing frontmatter"]);
    }

    #[test]
    fn fr_7_frontmatter_must_start_on_line_1() {
        // Out of scope: a block below line 1, in a code block or with a padded delimiter.
        assert_eq!(messages("\n---\ntitle: [a\n---\n", &[]), NONE);
        assert_eq!(
            messages("# A\n\n```\n---\ntitle: [a\n---\n```\n", &[]),
            NONE
        );
        assert_eq!(
            messages("--- \ntitle: a\n---\n", &["title"]),
            ["missing frontmatter"]
        );
    }

    #[test]
    fn fr_8_missing_keys_are_not_checked_after_another_problem() {
        let keys = ["title"];
        assert_eq!(
            messages("---\ntitle: [a\n---\n", &keys),
            ["invalid YAML frontmatter"]
        );
        assert_eq!(
            messages("+++\nx = \n+++\n", &keys),
            ["invalid TOML frontmatter"]
        );
        assert_eq!(messages("---\nx: a\n", &keys), ["unclosed frontmatter"]);
        assert_eq!(
            messages("---\n- a\n---\n", &keys),
            ["frontmatter is not a mapping"]
        );
    }

    #[test]
    fn check_reports_errors_at_line_1_column_1() {
        assert_eq!(
            checked("---\ntitle: a\n---\n\n# A\n", &["title", "tags"]),
            [(
                1,
                1,
                Severity::Error,
                "",
                "missing frontmatter key 'tags'".to_string()
            )]
        );
        assert_eq!(
            checked("", &["title"]),
            [(1, 1, Severity::Error, "", "missing frontmatter".to_string())]
        );
        assert_eq!(checked("---\ntitle: a\n---\n", &["title"]), []);
    }
}
