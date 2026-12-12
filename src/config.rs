//! The configuration model (contract C-24 to C-28): one [`RuleConfig`] per rule,
//! parsed from TOML and validated against each rule's [`OptionSpec`] list.

use std::any::Any;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use toml::{Table, Value};

use crate::finding::Severity;
use crate::rules::{self, Rule};

/// The type of a rule option, as named in the specs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    /// A TOML integer.
    Integer,
    /// A TOML float.
    Float,
    /// A TOML boolean.
    Boolean,
    /// A TOML string.
    String,
    /// A TOML array whose items are all strings.
    StringArray,
    /// A TOML table whose values are all strings.
    StringTable,
}

impl OptionKind {
    /// The type name used in messages: `integer`, `float`, `boolean`, `string`,
    /// `array of strings` or `table of strings`.
    pub fn name(self) -> &'static str {
        match self {
            OptionKind::Integer => "integer",
            OptionKind::Float => "float",
            OptionKind::Boolean => "boolean",
            OptionKind::String => "string",
            OptionKind::StringArray => "array of strings",
            OptionKind::StringTable => "table of strings",
        }
    }

    /// Whether `value` has this type.
    pub fn accepts(self, value: &Value) -> bool {
        match self {
            OptionKind::Integer => value.is_integer(),
            OptionKind::Float => value.is_float(),
            OptionKind::Boolean => value.is_bool(),
            OptionKind::String => value.is_str(),
            OptionKind::StringArray => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_str)),
            OptionKind::StringTable => value
                .as_table()
                .is_some_and(|table| table.values().all(Value::is_str)),
        }
    }
}

/// One rule-specific option: its key, type and default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionSpec {
    /// The key inside `[rules.<rule-id>]`.
    pub name: &'static str,
    /// The type a configured value must have.
    pub kind: OptionKind,
    /// The default as a TOML value, e.g. `"1000"`, `"0.9"`, `"[]"`, `"{}"` or `"\"\""`.
    /// It must parse as a value of `kind`.
    pub default: &'static str,
}

impl OptionSpec {
    /// The default parsed into a TOML value. A default that does not parse (a bug in the
    /// rule's option list) gives an empty string value.
    pub fn default_value(&self) -> Value {
        format!("v = {}", self.default)
            .parse::<Table>()
            .ok()
            .and_then(|mut table| table.remove("v"))
            .unwrap_or_else(|| Value::String(String::new()))
    }
}

/// The settings of one rule: the common keys of contract C-26 plus its own options.
#[derive(Clone, Default)]
pub struct RuleConfig {
    /// `enabled` (default `true`).
    pub enabled: bool,
    /// `severity`; `None` keeps each finding's default severity.
    pub severity: Option<Severity>,
    /// Every option of the rule by name: the configured value, or its default.
    pub values: Table,
    data: Option<Arc<dyn Any + Send + Sync>>,
}

impl RuleConfig {
    /// The defaults of `rule`: enabled, no severity override, every option at its default.
    pub fn defaults(rule: &dyn Rule) -> RuleConfig {
        let values = rule
            .options()
            .iter()
            .map(|spec| (spec.name.to_string(), spec.default_value()))
            .collect();
        RuleConfig {
            enabled: true,
            severity: None,
            values,
            data: None,
        }
    }

    /// An integer option; 0 when `name` is not an integer option of the rule.
    pub fn integer(&self, name: &str) -> i64 {
        self.values
            .get(name)
            .and_then(Value::as_integer)
            .unwrap_or(0)
    }

    /// An integer option used as a count or limit; negative values give 0.
    pub fn limit(&self, name: &str) -> usize {
        usize::try_from(self.integer(name)).unwrap_or(0)
    }

    /// A float option; 0.0 when `name` is not a float option of the rule.
    pub fn float(&self, name: &str) -> f64 {
        self.values
            .get(name)
            .and_then(Value::as_float)
            .unwrap_or(0.0)
    }

    /// A boolean option; `false` when `name` is not a boolean option of the rule.
    pub fn boolean(&self, name: &str) -> bool {
        self.values
            .get(name)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    /// A string option; `""` when `name` is not a string option of the rule.
    pub fn string(&self, name: &str) -> &str {
        self.values.get(name).and_then(Value::as_str).unwrap_or("")
    }

    /// An array-of-strings option, in configured order.
    pub fn strings(&self, name: &str) -> Vec<String> {
        let items = self.values.get(name).and_then(Value::as_array);
        items
            .into_iter()
            .flatten()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect()
    }

    /// A table-of-strings option as `(key, value)` pairs in key order.
    pub fn string_table(&self, name: &str) -> Vec<(String, String)> {
        let table = self.values.get(name).and_then(Value::as_table);
        table
            .into_iter()
            .flatten()
            .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
            .collect()
    }

    /// Stores what [`Rule::prepare`] loaded (a dictionary, today's date) for `check` to read.
    pub fn set_data<T: Any + Send + Sync>(&mut self, data: T) {
        self.data = Some(Arc::new(data));
    }

    /// The value stored by [`RuleConfig::set_data`], if it has type `T`.
    pub fn data<T: Any>(&self) -> Option<&T> {
        self.data.as_deref()?.downcast_ref()
    }

    /// Applies a rule-specific option after checking its name and type.
    fn set_option(
        &mut self,
        rule: &dyn Rule,
        key: &str,
        value: &Value,
        dotted: &str,
    ) -> Result<(), String> {
        let spec = rule.options().iter().find(|spec| spec.name == key);
        let spec = spec.ok_or_else(|| format!("unknown key '{dotted}'"))?;
        if !spec.kind.accepts(value) {
            return Err(wrong_type(dotted, spec.kind.name()));
        }
        self.values.insert(key.to_string(), value.clone());
        Ok(())
    }

    /// Applies one `key = value` of the rule's table. `dotted` is the full key for messages.
    fn set(
        &mut self,
        rule: &dyn Rule,
        key: &str,
        value: &Value,
        dotted: &str,
    ) -> Result<(), String> {
        match key {
            "enabled" => {
                self.enabled = value
                    .as_bool()
                    .ok_or_else(|| wrong_type(dotted, "boolean"))?;
            }
            "severity" => {
                let severity = value.as_str().and_then(Severity::parse);
                self.severity =
                    Some(severity.ok_or_else(|| wrong_type(dotted, "\"error\" or \"warning\""))?);
            }
            _ => self.set_option(rule, key, value, dotted)?,
        }
        Ok(())
    }
}

/// The `<detail>` of contract C-27 for a value of the wrong type.
fn wrong_type(dotted: &str, expected: &str) -> String {
    format!("invalid value for '{dotted}': expected {expected}")
}

/// The whole configuration: a [`RuleConfig`] for every rule.
#[derive(Clone)]
pub struct Config {
    /// Settings by rule ID; every rule of [`rules::all`] has an entry.
    pub rules: BTreeMap<&'static str, RuleConfig>,
    /// Directory of the configuration file; empty when it is the current directory.
    pub dir: PathBuf,
}

impl Default for Config {
    /// Every rule at its defaults (contract C-10).
    fn default() -> Config {
        let rules = rules::all()
            .iter()
            .map(|rule| (rule.id(), RuleConfig::defaults(*rule)))
            .collect();
        Config {
            rules,
            dir: PathBuf::new(),
        }
    }
}

impl Config {
    /// Parses and validates configuration text.
    ///
    /// # Errors
    /// Returns the `<detail>` of contract C-27: the TOML parser's message,
    /// `unknown rule '<rule-id>'`, `unknown key '<dotted.key>'`, or
    /// `invalid value for '<dotted.key>': expected <type>`.
    ///
    /// # Examples
    /// ```
    /// let config = md_lint::config::Config::parse("[rules.word-lint]\nenabled = false\n").unwrap();
    /// assert!(!config.rules["word-lint"].enabled);
    /// assert!(md_lint::config::Config::parse("[rules.nope]\n").is_err());
    /// ```
    pub fn parse(text: &str) -> Result<Config, String> {
        let table: Table = text
            .parse()
            .map_err(|error: toml::de::Error| error.message().to_string())?;
        let mut config = Config::default();
        for (key, value) in &table {
            if key != "rules" {
                return Err(format!("unknown key '{key}'"));
            }
            let rules = value
                .as_table()
                .ok_or_else(|| wrong_type("rules", "table"))?;
            for (id, value) in rules {
                config.apply_rule(id, value)?;
            }
        }
        Ok(config)
    }

    /// Applies one `[rules.<id>]` table.
    fn apply_rule(&mut self, id: &str, value: &Value) -> Result<(), String> {
        let rule = rules::find(id).ok_or_else(|| format!("unknown rule '{id}'"))?;
        let table = value
            .as_table()
            .ok_or_else(|| wrong_type(&format!("rules.{id}"), "table"))?;
        let config = self.rules.entry(rule.id()).or_default();
        for (key, value) in table {
            config.set(rule, key, value, &format!("rules.{id}.{key}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sample;

    impl Rule for Sample {
        fn id(&self) -> &'static str {
            "sample"
        }

        fn options(&self) -> &'static [OptionSpec] {
            &[
                OptionSpec {
                    name: "max",
                    kind: OptionKind::Integer,
                    default: "3",
                },
                OptionSpec {
                    name: "ratio",
                    kind: OptionKind::Float,
                    default: "0.9",
                },
                OptionSpec {
                    name: "words",
                    kind: OptionKind::StringArray,
                    default: "[]",
                },
                OptionSpec {
                    name: "map",
                    kind: OptionKind::StringTable,
                    default: "{}",
                },
                OptionSpec {
                    name: "file",
                    kind: OptionKind::String,
                    default: "\"\"",
                },
            ]
        }
    }

    fn value(text: &str) -> Value {
        let mut table: Table = format!("v = {text}").parse().unwrap();
        table.remove("v").unwrap()
    }

    #[test]
    fn c_26_defaults_come_from_option_specs() {
        let config = RuleConfig::defaults(&Sample);
        assert!(config.enabled);
        assert_eq!(config.severity, None);
        assert_eq!(config.limit("max"), 3);
        assert_eq!(config.float("ratio"), 0.9);
        assert!(config.strings("words").is_empty());
        assert!(config.string_table("map").is_empty());
        assert_eq!(config.string("file"), "");
    }

    #[test]
    fn c_26_set_reads_common_and_rule_keys() {
        let mut config = RuleConfig::defaults(&Sample);
        config
            .set(&Sample, "enabled", &value("false"), "k")
            .unwrap();
        config
            .set(&Sample, "severity", &value("\"error\""), "k")
            .unwrap();
        config.set(&Sample, "max", &value("-7"), "k").unwrap();
        config
            .set(&Sample, "words", &value("[\"a\", \"b\"]"), "k")
            .unwrap();
        config
            .set(&Sample, "map", &value("{ x = \"y\" }"), "k")
            .unwrap();
        assert!(!config.enabled);
        assert_eq!(config.severity, Some(Severity::Error));
        assert_eq!(config.integer("max"), -7);
        assert_eq!(config.limit("max"), 0);
        assert_eq!(config.strings("words"), ["a", "b"]);
        assert_eq!(
            config.string_table("map"),
            [("x".to_string(), "y".to_string())]
        );
    }

    #[test]
    fn c_27_set_rejects_unknown_key_and_wrong_type() {
        let mut config = RuleConfig::defaults(&Sample);
        assert_eq!(
            config.set(&Sample, "nope", &value("1"), "rules.sample.nope"),
            Err("unknown key 'rules.sample.nope'".to_string())
        );
        assert_eq!(
            config.set(&Sample, "max", &value("\"1\""), "rules.sample.max"),
            Err("invalid value for 'rules.sample.max': expected integer".to_string())
        );
        assert_eq!(
            config.set(&Sample, "ratio", &value("1"), "r"),
            Err("invalid value for 'r': expected float".to_string())
        );
        assert_eq!(
            config.set(&Sample, "words", &value("[1]"), "w"),
            Err("invalid value for 'w': expected array of strings".to_string())
        );
        assert!(
            config
                .set(&Sample, "severity", &value("\"info\""), "s")
                .is_err()
        );
        assert!(config.set(&Sample, "enabled", &value("1"), "e").is_err());
    }

    #[test]
    fn c_27_parse_reports_unknown_rule_and_top_level_key() {
        assert_eq!(
            Config::parse("[rules.nope]\n").err(),
            Some("unknown rule 'nope'".to_string())
        );
        assert_eq!(
            Config::parse("x = 1\n").err(),
            Some("unknown key 'x'".to_string())
        );
        assert_eq!(
            Config::parse("[rules.word-lint]\nbogus = 1\n").err(),
            Some("unknown key 'rules.word-lint.bogus'".to_string())
        );
        assert!(Config::parse("[rules\n").is_err());
        assert!(Config::parse("rules = 1\n").is_err());
    }

    #[test]
    fn c_10_empty_text_is_all_defaults() {
        let config = Config::parse("").unwrap();
        assert_eq!(config.rules.len(), rules::all().len());
        assert!(config.rules.values().all(|rule| rule.enabled));
    }

    #[test]
    fn data_round_trip() {
        let mut config = RuleConfig::defaults(&Sample);
        assert_eq!(config.data::<u32>(), None);
        config.set_data(7_u32);
        assert_eq!(config.data::<u32>(), Some(&7));
        assert_eq!(config.data::<String>(), None);
    }
}
