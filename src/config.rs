//! The configuration model (contract C-24 to C-28): one [`RuleConfig`] per rule,
//! parsed from TOML and validated against each rule's [`OptionSpec`] list.

use std::any::Any;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use globset::{GlobBuilder, GlobMatcher};
use toml::{Table, Value};

use crate::finding::Severity;
use crate::rules::acronym_definition::is_acronym;
use crate::rules::word_lint::{Acronym, Term};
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
    /// The top-level `[[terms]]` entries in file order (spec config-dictionary FR-1).
    pub terms: Vec<Term>,
    /// The top-level `[[acronyms]]` entries in file order (spec config-dictionary FR-2).
    pub acronyms: Vec<Acronym>,
    /// The top-level `target` entries in file order, as written (contract C-39).
    pub target: Vec<String>,
    /// The compiled matcher of each [`Config::target`] entry, in the same order; set by
    /// [`Config::parse`].
    pub(crate) target_globs: Vec<TargetGlob>,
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
            terms: Vec::new(),
            acronyms: Vec::new(),
            target: Vec::new(),
            target_globs: Vec::new(),
        }
    }
}

impl Config {
    /// Parses and validates configuration text.
    ///
    /// # Errors
    /// Returns the `<detail>` of contract C-27: the TOML parser's message,
    /// `unknown rule '<rule-id>'`, `unknown key '<dotted.key>'`, or
    /// `invalid value for '<dotted.key>': expected <type>`, and for the `[[terms]]` and
    /// `[[acronyms]]` tables the details of spec config-dictionary FR-3 to FR-5.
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
            config.apply_top(key, value)?;
        }
        check_terms(&config.terms)?;
        check_acronyms(&config.acronyms)?;
        Ok(config)
    }

    /// True when [`Config::target`] selects the file displayed as `path` (contract C-6,
    /// C-39). With `<p>` = `path` with every leading `./` removed and `<e>` = an entry with
    /// every leading `./` and then every trailing `/` removed, an entry selects the file when
    /// `<p>` matches the glob `<e>`, or matches the glob `<e>/**` (a directory entry selects
    /// every file below it), or `<e>` is `.` or empty. No entry selects nothing.
    pub fn selects(&self, path: &str) -> bool {
        let path = trim_dot_slash(path);
        self.target_globs.iter().any(|glob| glob.is_match(path))
    }

    /// The first [`Config::target`] entry that selects the file displayed as `path` and,
    /// with every leading `./` removed, differs from the file's own entry
    /// ([`target_entry`]) and from every entry of `besides`, or `None` (spec tui FR-85,
    /// FR-87). `besides` holds the directory entries ([`target_dir_entry`]) that do not
    /// count.
    pub fn selecting_pattern(&self, path: &str, besides: &[String]) -> Option<&str> {
        let own = target_entry(path);
        let path = trim_dot_slash(path);
        let counts = |entry: &str| entry != own && !besides.iter().any(|skip| skip == entry);
        self.target
            .iter()
            .zip(&self.target_globs)
            .find(|(entry, glob)| counts(trim_dot_slash(entry)) && glob.is_match(path))
            .map(|(entry, _)| entry.as_str())
    }

    /// Applies one top-level key: `rules`, `terms`, `acronyms` or `target` (contract C-26).
    fn apply_top(&mut self, key: &str, value: &Value) -> Result<(), String> {
        match key {
            "rules" => self.apply_rules(value)?,
            "terms" => self.terms = entries(value, "terms", parse_term)?,
            "acronyms" => self.acronyms = entries(value, "acronyms", parse_acronym)?,
            "target" => self.apply_target(value)?,
            _ => return Err(format!("unknown key '{key}'")),
        }
        Ok(())
    }

    /// Applies the top-level `target` array and compiles its patterns (contract C-39 to
    /// C-41).
    fn apply_target(&mut self, value: &Value) -> Result<(), String> {
        self.target = parse_target(value)?;
        self.target_globs = self
            .target
            .iter()
            .map(|entry| TargetGlob::new(entry))
            .collect::<Result<_, _>>()?;
        Ok(())
    }

    /// Applies the `[rules]` table: one `[rules.<id>]` table per rule.
    fn apply_rules(&mut self, value: &Value) -> Result<(), String> {
        let rules = value
            .as_table()
            .ok_or_else(|| wrong_type("rules", "table"))?;
        for (id, value) in rules {
            self.apply_rule(id, value)?;
        }
        Ok(())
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

/// `path` with every leading `./` removed, as `target` entries and displayed paths are
/// compared (contract C-39). `"././a.md"` gives `"a.md"`; a lone `/` or `.` stays.
pub fn trim_dot_slash(mut path: &str) -> &str {
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path
}

/// The `target` entry that selects only the file displayed as `path` (spec tui FR-77):
/// `path` with every leading `./` removed and a `\` before each of `*`, `?`, `[`, `]`,
/// `{`, `}` and `\`. `"./[x].md"` gives `"\[x\].md"`.
pub fn target_entry(path: &str) -> String {
    let mut entry = String::new();
    for c in trim_dot_slash(path).chars() {
        if matches!(c, '*' | '?' | '[' | ']' | '{' | '}' | '\\') {
            entry.push('\\');
        }
        entry.push(c);
    }
    entry
}

/// The `target` entry of a directory (spec tui FR-87): `<prefix>**`, which selects every
/// file inside the directory and no other file (contract C-39). `prefix` is the displayed
/// path of the files inside up to and including the `/` after the directory; every leading
/// `./` is removed and the rest is escaped as in [`target_entry`]. `"./docs/"` gives
/// `"docs/**"`, `"./"` gives `"**"` and `"d[1]/"` gives `"d\[1\]/**"`.
pub fn target_dir_entry(prefix: &str) -> String {
    target_entry(prefix) + "**"
}

/// The compiled form of one `target` entry (contract C-39).
#[derive(Clone)]
pub(crate) enum TargetGlob {
    /// The entry is `.` or empty after trimming: it selects every file.
    All,
    /// The glob `<e>` and the glob `<e>/**` of the trimmed entry `<e>`.
    Pattern(GlobMatcher, GlobMatcher),
}

impl TargetGlob {
    /// Compiles `entry`: every leading `./` and then every trailing `/` is removed.
    ///
    /// # Errors
    /// Returns `invalid pattern in 'target': '<entry>'` for an invalid pattern (contract
    /// C-41).
    fn new(entry: &str) -> Result<TargetGlob, String> {
        let trimmed = trim_dot_slash(entry).trim_end_matches('/');
        if trimmed.is_empty() || trimmed == "." {
            return Ok(TargetGlob::All);
        }
        let invalid = |_| format!("invalid pattern in 'target': '{entry}'");
        let file = compile_glob(trimmed).map_err(invalid)?;
        let below = compile_glob(&format!("{trimmed}/**")).map_err(invalid)?;
        Ok(TargetGlob::Pattern(file, below))
    }

    /// True when `path`, leading `./` already removed, is selected by this entry.
    fn is_match(&self, path: &str) -> bool {
        match self {
            TargetGlob::All => true,
            TargetGlob::Pattern(file, below) => file.is_match(path) || below.is_match(path),
        }
    }
}

/// Compiles one glob pattern (contract C-39): `*` and `?` stay within one path segment
/// and `\` escapes on every platform.
fn compile_glob(pattern: &str) -> Result<GlobMatcher, globset::Error> {
    GlobBuilder::new(pattern)
        .literal_separator(true)
        .backslash_escape(true)
        .build()
        .map(|glob| glob.compile_matcher())
}

/// Parses the top-level `target` value: an array of strings (contract C-39, C-40).
fn parse_target(value: &Value) -> Result<Vec<String>, String> {
    let not_strings = || wrong_type("target", "array of strings");
    let items = value.as_array().ok_or_else(not_strings)?;
    items
        .iter()
        .map(|item| item.as_str().map(str::to_string).ok_or_else(not_strings))
        .collect()
}

/// The text of the preset dictionary compiled into the binary: `[[terms]]` tables only
/// (spec config-dictionary FR-7 to FR-10).
pub const PRESETS: &str = include_str!("presets.toml");

/// The preset terms in preset order (spec config-dictionary FR-7), parsed from [`PRESETS`].
/// Written into a new configuration by the TUI (spec tui FR-66 to FR-69).
pub fn preset_terms() -> Vec<Term> {
    // The test `ac_12_fr_7_fr_8_fr_10_preset_dictionary_is_a_valid_config_of_3000_terms`
    // keeps PRESETS valid, so the fallback to no terms never happens in a release.
    Config::parse(PRESETS)
        .map(|config| config.terms)
        .unwrap_or_default()
}

/// The array of tables `value` (top-level key `key`), each entry parsed by `parse_one`.
fn entries<T>(
    value: &Value,
    key: &str,
    parse_one: fn(&Table) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let not_tables = || wrong_type(key, "array of tables");
    let items = value.as_array().ok_or_else(not_tables)?;
    items
        .iter()
        .map(|item| parse_one(item.as_table().ok_or_else(not_tables)?))
        .collect()
}

/// Rejects a key of the `[[<table>]]` entry `entry` that is not in `allowed` (FR-3).
fn only_keys(entry: &Table, table: &str, allowed: &[&str]) -> Result<(), String> {
    match entry.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(key) => Err(format!("unknown key '{table}.{key}'")),
        None => Ok(()),
    }
}

/// The string key `key` of the `[[<table>]]` entry `entry` (FR-3).
fn string_key(entry: &Table, table: &str, key: &str) -> Result<String, String> {
    let value = entry
        .get(key)
        .ok_or_else(|| format!("missing key '{table}.{key}'"))?;
    let text = value
        .as_str()
        .ok_or_else(|| format!("'{table}.{key}' must be a string"))?;
    Ok(text.to_string())
}

/// Parses one `[[terms]]` table: exactly the keys `preferred` and `variants`
/// (config-dictionary FR-1, FR-3).
fn parse_term(entry: &Table) -> Result<Term, String> {
    only_keys(entry, "terms", &["preferred", "variants"])?;
    let preferred = string_key(entry, "terms", "preferred")?;
    let not_strings = || "'terms.variants' must be an array of strings".to_string();
    let variants = entry
        .get("variants")
        .ok_or("missing key 'terms.variants'")?
        .as_array()
        .ok_or_else(not_strings)?
        .iter()
        .map(|variant| variant.as_str().map(str::to_string))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(not_strings)?;
    Ok(Term {
        preferred,
        variants,
    })
}

/// Parses one `[[acronyms]]` table: exactly the string keys `name` and `expansion`
/// (config-dictionary FR-2, FR-3).
fn parse_acronym(entry: &Table) -> Result<Acronym, String> {
    only_keys(entry, "acronyms", &["name", "expansion"])?;
    Ok(Acronym {
        name: string_key(entry, "acronyms", "name")?,
        expansion: string_key(entry, "acronyms", "expansion")?,
    })
}

/// Rejects an empty string and a string used more than once across all terms
/// (config-dictionary FR-4).
fn check_terms(terms: &[Term]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for string in terms
        .iter()
        .flat_map(|term| std::iter::once(&term.preferred).chain(&term.variants))
    {
        if string.is_empty() {
            return Err("empty term".to_string());
        }
        if !seen.insert(string) {
            return Err(format!("duplicate term '{string}'"));
        }
    }
    Ok(())
}

/// Rejects, for the first problem in file order, a name that is not an acronym, an empty
/// expansion and a repeated name (config-dictionary FR-5).
fn check_acronyms(acronyms: &[Acronym]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for Acronym { name, expansion } in acronyms {
        if !is_acronym(name) {
            return Err(format!("invalid acronym '{name}'"));
        }
        if expansion.trim().is_empty() {
            return Err(format!("empty expansion for '{name}'"));
        }
        if !seen.insert(name) {
            return Err(format!("duplicate acronym '{name}'"));
        }
    }
    Ok(())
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
    fn c_39_parse_reads_target_in_file_order() {
        let config = Config::parse("target = [\"./a.md\", \"docs/\"]\n").unwrap();
        assert_eq!(config.target, ["./a.md", "docs/"]);
        assert!(Config::parse("").unwrap().target.is_empty());
        assert!(Config::parse("target = []\n").unwrap().target.is_empty());
        let both = Config::parse("target = [\"a.md\"]\n[rules.word-lint]\nenabled = false\n");
        assert_eq!(both.unwrap().target, ["a.md"]);
        let crlf = Config::parse("target = [\"a.md\"]\r\n").unwrap();
        assert_eq!(crlf.target, ["a.md"]);
        let no_newline = Config::parse("target = [\"a.md\"]").unwrap();
        assert_eq!(no_newline.target, ["a.md"]);
    }

    #[test]
    fn target_fr_4_exclude_is_an_unknown_key() {
        assert_eq!(
            Config::parse("exclude = [\"a.md\"]\n").err().as_deref(),
            Some("unknown key 'exclude'")
        );
        assert_eq!(
            Config::parse("target = [\"**\"]\nexclude = []\n")
                .err()
                .as_deref(),
            Some("unknown key 'exclude'")
        );
    }

    /// A configuration with `target` = `entries`, built through [`Config::parse`] so any
    /// compiled form of the patterns is set up as in a real run.
    fn targeting(entries: &[&str]) -> Config {
        let quoted: Vec<String> = entries
            .iter()
            .map(|entry| Value::String(entry.to_string()).to_string())
            .collect();
        let text = format!("target = [{}]\n", quoted.join(", "));
        Config::parse(&text).unwrap_or_else(|error| panic!("{text:?}: {error}"))
    }

    #[test]
    fn c_39_no_target_selects_nothing() {
        let none = Config::parse("").unwrap();
        assert!(!none.selects("a.md"));
        assert!(!none.selects("./a.md"));
        assert!(!none.selects("docs/b.md"));
        assert!(!Config::default().selects("a.md"));
        let empty = targeting(&[]);
        assert!(!empty.selects("a.md"));
        assert!(!empty.selects("./docs/b.md"));
    }

    #[test]
    fn c_39_selects_ignores_leading_dot_slashes_on_both_sides() {
        let config = targeting(&["./a.md", "docs/b.md", "././c.md"]);
        assert!(config.selects("a.md"));
        assert!(config.selects("./a.md"));
        assert!(config.selects("././a.md"));
        assert!(config.selects("docs/b.md"));
        assert!(config.selects("./docs/b.md"));
        assert!(config.selects("c.md"));
        assert!(!config.selects("b.md"));
        assert!(!config.selects("docs/a.md"));
    }

    #[test]
    fn c_39_file_entry_selects_only_the_identical_path() {
        let config = targeting(&["a.md", "x/../d.md"]);
        assert!(config.selects("a.md"));
        assert!(!config.selects("docs/a.md"));
        assert!(!config.selects("a.mdx"));
        // No other path normalization is done.
        assert!(config.selects("x/../d.md"));
        assert!(!config.selects("d.md"));
        // Only a leading `./` is removed, not a `/` or a `.` alone.
        assert!(!targeting(&["/a.md"]).selects("a.md"));
        assert!(!targeting(&[".a.md"]).selects("a.md"));
        // Matching is case-sensitive.
        assert!(!targeting(&["A.md"]).selects("a.md"));
    }

    #[test]
    fn target_fr_3_directory_entry_selects_every_file_below_it() {
        let config = targeting(&["docs"]);
        assert!(config.selects("docs/b.md"));
        assert!(config.selects("./docs/b.md"));
        assert!(config.selects("./docs/sub/c.md"));
        assert!(!config.selects("a.md"));
        assert!(!config.selects("docs.md"));
        assert!(!config.selects("docsx/b.md"));
        assert!(!config.selects("a/docs/b.md"));
        let nested = targeting(&["./docs/sub"]);
        assert!(nested.selects("./docs/sub/c.md"));
        assert!(!nested.selects("./docs/b.md"));
    }

    #[test]
    fn target_fr_3_trailing_slashes_are_removed_from_an_entry() {
        for entry in ["docs/", "docs//", "./docs/"] {
            let config = targeting(&[entry]);
            assert!(config.selects("./docs/b.md"), "{entry}");
            assert!(config.selects("docs/sub/c.md"), "{entry}");
            assert!(!config.selects("./a.md"), "{entry}");
            assert!(!config.selects("./docsx/b.md"), "{entry}");
        }
    }

    #[test]
    fn c_39_dot_or_empty_entry_selects_every_file() {
        for entry in [".", "./", "", "././"] {
            let config = targeting(&[entry]);
            assert!(config.selects("a.md"), "{entry:?}");
            assert!(config.selects("./a.md"), "{entry:?}");
            assert!(config.selects("./docs/sub/c.md"), "{entry:?}");
            assert!(config.selects("./.docs/b.md"), "{entry:?}");
        }
        // `..` is neither `.` nor empty.
        assert!(!targeting(&[".."]).selects("./a.md"));
    }

    #[test]
    fn c_39_braces_match_either_alternative() {
        let braces = targeting(&["{a,b}.md"]);
        assert!(braces.selects("a.md"));
        assert!(braces.selects("./b.md"));
        assert!(!braces.selects("c.md"));
        assert!(!braces.selects("{a,b}.md"));
    }

    #[test]
    fn c_39_star_matches_within_one_segment() {
        let config = targeting(&["*.md"]);
        assert!(config.selects("a.md"));
        assert!(config.selects("./a.md"));
        assert!(config.selects(".md"));
        assert!(!config.selects("docs/b.md"));
        assert!(!config.selects("./docs/b.md"));
        assert!(!config.selects("a.txt"));
        let docs = targeting(&["docs/*.md"]);
        assert!(docs.selects("docs/b.md"));
        assert!(docs.selects("./docs/b.md"));
        assert!(!docs.selects("docs/sub/c.md"));
        assert!(!docs.selects("b.md"));
        // `*` also matches a directory name, so `*/**` selects the files below it.
        let star = targeting(&["*"]);
        assert!(star.selects("a.md"));
        assert!(star.selects("./docs/sub/c.md"));
    }

    #[test]
    fn c_39_double_star_matches_across_directories() {
        let config = targeting(&["docs/**/c.md"]);
        assert!(config.selects("docs/c.md"));
        assert!(config.selects("docs/sub/c.md"));
        assert!(config.selects("./docs/a/b/c.md"));
        assert!(!config.selects("c.md"));
        assert!(!config.selects("other/sub/c.md"));
        assert!(!config.selects("docs/sub/d.md"));
        let any = targeting(&["**/c.md"]);
        assert!(any.selects("c.md"));
        assert!(any.selects("./c.md"));
        assert!(any.selects("a/b/c.md"));
        assert!(!any.selects("a/b/d.md"));
        let all = targeting(&["**"]);
        assert!(all.selects("a.md"));
        assert!(all.selects("./docs/sub/c.md"));
        let tree = targeting(&["docs/**"]);
        assert!(tree.selects("docs/b.md"));
        assert!(tree.selects("./docs/sub/c.md"));
        assert!(!tree.selects("a.md"));
    }

    #[test]
    fn c_39_question_mark_matches_one_character_within_a_segment() {
        let config = targeting(&["?.md", "a?b.md"]);
        assert!(config.selects("a.md"));
        assert!(config.selects("./b.md"));
        assert!(config.selects("axb.md"));
        assert!(!config.selects("ab.md"));
        assert!(!config.selects(".md"));
        assert!(!config.selects("a/b.md"));
        assert!(!config.selects("d/a.md"));
    }

    #[test]
    fn c_39_brackets_are_a_character_class() {
        let config = targeting(&["[ab].md", "n[0-9].md"]);
        assert!(config.selects("a.md"));
        assert!(config.selects("b.md"));
        assert!(config.selects("./n7.md"));
        assert!(!config.selects("c.md"));
        assert!(!config.selects("[ab].md"));
        assert!(!config.selects("nx.md"));
        assert!(!config.selects("n10.md"));
    }

    #[test]
    fn c_39_backslash_escapes_the_next_character() {
        let star = targeting(&["\\*.md"]);
        assert!(star.selects("*.md"));
        assert!(!star.selects("a.md"));
        let question = targeting(&["a\\?.md"]);
        assert!(question.selects("a?.md"));
        assert!(!question.selects("ab.md"));
        let bracket = targeting(&["\\[a].md"]);
        assert!(bracket.selects("[a].md"));
        assert!(!bracket.selects("a.md"));
    }

    #[test]
    fn c_39_any_matching_entry_selects_the_file() {
        let config = targeting(&["./*.md", "docs/**/c.md"]);
        assert!(config.selects("./a.md"));
        assert!(config.selects("./docs/sub/c.md"));
        assert!(!config.selects("./docs/b.md"));
    }

    #[test]
    fn c_41_invalid_pattern_makes_the_config_invalid() {
        for entry in ["[a.md", "docs/[b.md", "a\\"] {
            let text = format!("target = [\"a.md\", {}]\n", Value::String(entry.into()));
            assert_eq!(
                Config::parse(&text).err(),
                Some(format!("invalid pattern in 'target': '{entry}'")),
                "{text:?}"
            );
        }
        // The TOML text of spec target AC-9.
        assert_eq!(
            Config::parse("target = [\"[a.md\"]\n").err().as_deref(),
            Some("invalid pattern in 'target': '[a.md'")
        );
    }

    #[test]
    fn c_40_target_must_be_an_array_of_strings() {
        let detail = "invalid value for 'target': expected array of strings".to_string();
        for text in [
            "target = \"a.md\"\n",
            "target = [1]\n",
            "target = [\"a.md\", 1]\n",
            "target = [[\"a.md\"]]\n",
            "[target]\n",
        ] {
            assert_eq!(Config::parse(text).err(), Some(detail.clone()), "{text:?}");
        }
    }

    #[test]
    fn tui_fr_85_selecting_pattern_skips_the_own_entry_and_besides() {
        let config = targeting(&["b.md", "?.md", "*.md"]);
        assert_eq!(config.selecting_pattern("./a.md", &[]), Some("?.md"));
        assert_eq!(config.selecting_pattern("./b.md", &[]), Some("?.md"));
        assert_eq!(config.selecting_pattern("./c.txt", &[]), None);
        let own = targeting(&["./a.md", "a.md"]);
        assert_eq!(own.selecting_pattern("./a.md", &[]), None);
        let dirs = targeting(&["docs/**", "docs/*.md"]);
        let besides = ["docs/**".to_string()];
        assert_eq!(
            dirs.selecting_pattern("./docs/b.md", &besides),
            Some("docs/*.md")
        );
        assert_eq!(dirs.selecting_pattern("./docs/b.md", &[]), Some("docs/**"));
        // A directory entry selects the files below it (contract C-39).
        let dir = targeting(&["docs"]);
        assert_eq!(dir.selecting_pattern("./docs/sub/c.md", &[]), Some("docs"));
        assert_eq!(Config::default().selecting_pattern("a.md", &[]), None);
    }

    #[test]
    fn tui_fr_77_target_entry_escapes_glob_characters_and_drops_dot_slash() {
        assert_eq!(target_entry("a.md"), "a.md");
        assert_eq!(target_entry("././docs/b.md"), "docs/b.md");
        assert_eq!(target_entry("./[x].md"), r"\[x\].md");
        assert_eq!(target_entry(r"./a*?{}\b.md"), r"a\*\?\{\}\\b.md");
        let config = targeting(&[&target_entry("./[x].md")]);
        assert!(config.selects("./[x].md"));
        assert!(!config.selects("./x.md"));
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

    // ---- config-dictionary: [[terms]] and [[acronyms]] (FR-1 to FR-6) ----

    fn term(preferred: &str, variants: &[&str]) -> Term {
        Term {
            preferred: preferred.to_string(),
            variants: variants.iter().map(|v| v.to_string()).collect(),
        }
    }

    fn acronym(name: &str, expansion: &str) -> Acronym {
        Acronym {
            name: name.to_string(),
            expansion: expansion.to_string(),
        }
    }

    /// A configuration of one `[[acronyms]]` entry.
    fn one_acronym(name: &str, expansion: &str) -> String {
        format!("[[acronyms]]\nname = \"{name}\"\nexpansion = \"{expansion}\"\n")
    }

    /// The `<detail>` that [`Config::parse`] returns for `text`.
    #[track_caller]
    fn detail(text: &str) -> String {
        match Config::parse(text) {
            Ok(_) => panic!("accepted: {text:?}"),
            Err(detail) => detail,
        }
    }

    #[test]
    fn config_dictionary_fr_1_parses_terms_in_file_order_next_to_rules() {
        let text = "[rules.section-size]\nmax_tokens = 2000\n\n[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n\n[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\", \"github\"]\n";
        let config = Config::parse(text).unwrap();
        assert_eq!(
            config.terms,
            [
                term("サーバー", &["サーバ"]),
                term("GitHub", &["Github", "github"])
            ]
        );
        assert!(config.acronyms.is_empty());
        assert_eq!(config.rules["section-size"].limit("max_tokens"), 2000);
    }

    #[test]
    fn config_dictionary_fr_1_accepts_empty_variants_crlf_and_no_trailing_newline() {
        let config = Config::parse("[[terms]]\r\npreferred = \"A\"\r\nvariants = []").unwrap();
        assert_eq!(config.terms, [term("A", &[])]);
    }

    #[test]
    fn config_dictionary_fr_2_parses_acronyms_in_file_order() {
        let text = "[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n\n[[acronyms]]\nname = \"AST\"\nexpansion = \"抽象構文木\"\n";
        let config = Config::parse(text).unwrap();
        assert_eq!(
            config.acronyms,
            [
                acronym("RAG", "Retrieval-Augmented Generation"),
                acronym("AST", "抽象構文木")
            ]
        );
        assert!(config.terms.is_empty());
    }

    #[test]
    fn config_dictionary_fr_1_fr_2_terms_and_acronyms_in_one_file() {
        let text = "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"検索拡張生成\"\n";
        let config = Config::parse(text).unwrap();
        assert_eq!(config.terms, [term("サーバー", &["サーバ"])]);
        assert_eq!(config.acronyms, [acronym("RAG", "検索拡張生成")]);
    }

    #[test]
    fn config_dictionary_fr_1_fr_2_without_tables_there_are_none() {
        for text in ["", "[rules.word-lint]\nenabled = false\n"] {
            let config = Config::parse(text).unwrap();
            assert!(config.terms.is_empty(), "{text}");
            assert!(config.acronyms.is_empty(), "{text}");
        }
        assert!(Config::default().terms.is_empty());
        assert!(Config::default().acronyms.is_empty());
    }

    #[test]
    fn config_dictionary_fr_3_unknown_and_missing_keys() {
        let cases = [
            (
                "[[terms]]\npreferred = \"A\"\nvariant = [\"a\"]\n",
                "unknown key 'terms.variant'",
            ),
            (
                "[[terms]]\npreferred = \"A\"\nvariants = []\nnote = \"x\"\n",
                "unknown key 'terms.note'",
            ),
            (
                "[[terms]]\nvariants = [\"a\"]\n",
                "missing key 'terms.preferred'",
            ),
            (
                "[[terms]]\npreferred = \"A\"\n",
                "missing key 'terms.variants'",
            ),
            (
                "[[acronyms]]\nname = \"RAG\"\nexpansion = \"x\"\nnote = \"y\"\n",
                "unknown key 'acronyms.note'",
            ),
            (
                "[[acronyms]]\nname = \"RAG\"\n",
                "missing key 'acronyms.expansion'",
            ),
            (
                "[[acronyms]]\nexpansion = \"x\"\n",
                "missing key 'acronyms.name'",
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(detail(text), expected, "{text}");
        }
    }

    #[test]
    fn config_dictionary_fr_3_wrong_types() {
        let cases = [
            (
                "[[terms]]\npreferred = 1\nvariants = []\n",
                "'terms.preferred' must be a string",
            ),
            (
                "[[terms]]\npreferred = \"A\"\nvariants = \"a\"\n",
                "'terms.variants' must be an array of strings",
            ),
            (
                "[[terms]]\npreferred = \"A\"\nvariants = [1]\n",
                "'terms.variants' must be an array of strings",
            ),
            (
                "[[acronyms]]\nname = 1\nexpansion = \"x\"\n",
                "'acronyms.name' must be a string",
            ),
            (
                "[[acronyms]]\nname = \"RAG\"\nexpansion = [\"x\"]\n",
                "'acronyms.expansion' must be a string",
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(detail(text), expected, "{text}");
        }
    }

    // The spec gives no `<detail>` for `terms` or `acronyms` that are not arrays of tables;
    // only the rejection is checked.
    #[test]
    fn config_dictionary_fr_1_fr_2_tables_must_be_arrays_of_tables() {
        for text in [
            "terms = \"x\"\n",
            "[terms]\npreferred = \"A\"\nvariants = []\n",
            "acronyms = \"RAG\"\n",
            "[acronyms]\nname = \"RAG\"\nexpansion = \"x\"\n",
        ] {
            assert!(Config::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn config_dictionary_fr_4_duplicate_terms() {
        let cases = [
            (
                "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[terms]]\npreferred = \"サーバ\"\nvariants = []\n",
                "duplicate term 'サーバ'",
            ),
            (
                "[[terms]]\npreferred = \"A\"\nvariants = [\"a\", \"a\"]\n",
                "duplicate term 'a'",
            ),
            (
                "[[terms]]\npreferred = \"A\"\nvariants = [\"A\"]\n",
                "duplicate term 'A'",
            ),
            (
                "[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\n[[terms]]\npreferred = \"A\"\nvariants = [\"b\"]\n",
                "duplicate term 'A'",
            ),
            (
                "[[terms]]\npreferred = \"A\"\nvariants = [\"x\"]\n[[terms]]\npreferred = \"B\"\nvariants = [\"x\"]\n",
                "duplicate term 'x'",
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(detail(text), expected, "{text}");
        }
    }

    #[test]
    fn config_dictionary_fr_4_terms_differing_only_in_case_are_not_duplicates() {
        let config =
            Config::parse("[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\"]\n").unwrap();
        assert_eq!(config.terms, [term("GitHub", &["Github"])]);
    }

    #[test]
    fn config_dictionary_fr_4_empty_term() {
        assert_eq!(
            detail("[[terms]]\npreferred = \"A\"\nvariants = [\"\"]\n"),
            "empty term"
        );
        assert_eq!(
            detail("[[terms]]\npreferred = \"\"\nvariants = []\n"),
            "empty term"
        );
    }

    #[test]
    fn config_dictionary_fr_5_accepts_names_that_are_acronyms() {
        for name in ["AB", "RAG", "H2O", "AB12", "ABCDEFGHIJ"] {
            let config = Config::parse(&one_acronym(name, "x")).unwrap();
            assert_eq!(config.acronyms, [acronym(name, "x")], "{name}");
        }
    }

    #[test]
    fn config_dictionary_fr_5_rejects_names_that_are_not_acronyms() {
        for name in [
            "R",
            "Rag",
            "rag",
            "X11",
            "2FA",
            "ABCDEFGHIJK",
            "",
            "RA G",
            "ＲＡＧ",
            "U.S.",
        ] {
            assert_eq!(
                detail(&one_acronym(name, "x")),
                format!("invalid acronym '{name}'")
            );
        }
    }

    #[test]
    fn config_dictionary_fr_5_rejects_empty_expansion() {
        for expansion in ["", " ", "\\t \\n"] {
            assert_eq!(
                detail(&one_acronym("RAG", expansion)),
                "empty expansion for 'RAG'",
                "{expansion:?}"
            );
        }
    }

    #[test]
    fn config_dictionary_fr_5_rejects_duplicate_acronym() {
        let text = format!("{}{}", one_acronym("RAG", "a"), one_acronym("RAG", "b"));
        assert_eq!(detail(&text), "duplicate acronym 'RAG'");
    }

    #[test]
    fn config_dictionary_fr_5_reports_the_first_problem_in_file_order() {
        let cases = [
            (
                [("RAG", "a"), ("Rag", "b"), ("RAG", "c")],
                "invalid acronym 'Rag'",
            ),
            (
                [("AST", " "), ("R", "x"), ("AST", "y")],
                "empty expansion for 'AST'",
            ),
            (
                [("AST", "x"), ("AST", "y"), ("R", "z")],
                "duplicate acronym 'AST'",
            ),
        ];
        for (entries, expected) in cases {
            let text: String = entries
                .iter()
                .map(|(name, expansion)| one_acronym(name, expansion))
                .collect();
            assert_eq!(detail(&text), expected, "{text}");
        }
    }

    #[test]
    fn config_dictionary_fr_6_word_lint_dictionary_is_an_unknown_key() {
        assert_eq!(
            detail("[rules.word-lint]\ndictionary = \"dict.toml\"\n"),
            "unknown key 'rules.word-lint.dictionary'"
        );
    }

    #[test]
    fn c_26_other_top_level_keys_are_still_unknown() {
        assert_eq!(detail("x = 1\n"), "unknown key 'x'");
        assert_eq!(
            detail("[[dictionary]]\nx = 1\n"),
            "unknown key 'dictionary'"
        );
    }

    // ---- config-dictionary: preset dictionary (FR-7 to FR-10) ----

    #[test]
    fn ac_12_fr_7_fr_8_fr_10_preset_dictionary_is_a_valid_config_of_3000_terms() {
        let config = Config::parse(PRESETS).unwrap();
        assert!(config.acronyms.is_empty());
        assert!(
            config.terms.len() >= 3000,
            "only {} preset terms",
            config.terms.len()
        );
        let without_variant: Vec<&str> = config
            .terms
            .iter()
            .filter(|term| term.variants.is_empty())
            .map(|term| term.preferred.as_str())
            .collect();
        assert!(without_variant.is_empty(), "{without_variant:?}");
    }

    #[test]
    fn fr_7_preset_terms_are_the_terms_of_the_preset_text_in_order() {
        assert_eq!(preset_terms(), Config::parse(PRESETS).unwrap().terms);
    }

    #[test]
    fn ac_13_fr_9_preset_dictionary_covers_the_four_groups() {
        let terms = preset_terms();
        for (preferred, variant) in [
            ("サーバー", "サーバ"),
            ("できる", "出来る"),
            ("color", "colour"),
            ("GitHub", "Github"),
        ] {
            let term = terms.iter().find(|term| term.preferred == preferred);
            let term = term.unwrap_or_else(|| panic!("no preset term {preferred}"));
            assert!(
                term.variants.iter().any(|v| v == variant),
                "{preferred}: {:?}",
                term.variants
            );
        }
    }

    // --- spec tui FR-87: the `target` entry of a directory ---

    #[test]
    fn tui_fr_87_dir_entry_is_the_prefix_followed_by_two_stars() {
        assert_eq!(target_dir_entry("docs/"), "docs/**");
        assert_eq!(target_dir_entry("docs/sub/"), "docs/sub/**");
    }

    #[test]
    fn tui_fr_87_dir_entry_drops_every_leading_dot_slash() {
        assert_eq!(target_dir_entry("./"), "**");
        assert_eq!(target_dir_entry("././"), "**");
        assert_eq!(target_dir_entry("./docs/"), "docs/**");
        assert_eq!(target_dir_entry("././docs/"), "docs/**");
        // Only leading `./` is removed; a dot directory keeps its name.
        assert_eq!(target_dir_entry("./.docs/"), ".docs/**");
        assert_eq!(target_dir_entry("docs/./sub/"), "docs/./sub/**");
    }

    #[test]
    fn tui_fr_87_dir_entry_escapes_glob_characters() {
        assert_eq!(target_dir_entry("d[1]/"), r"d\[1\]/**");
        assert_eq!(target_dir_entry(r"./a*?{}\b/"), r"a\*\?\{\}\\b/**");
    }

    #[test]
    fn tui_fr_87_dir_entry_selects_only_the_files_inside_the_directory() {
        let entry = target_dir_entry("./d[1]/");
        let config = Config::parse(&format!("target = ['{entry}']\n")).unwrap();
        assert!(config.selects("./d[1]/a.md"));
        assert!(config.selects("d[1]/sub/b.md"));
        assert!(!config.selects("./d1/a.md"));
        assert!(!config.selects("./d[1].md"));
        assert!(!config.selects("./x/d[1]/a.md"));
    }

    #[test]
    fn tui_fr_87_dir_entry_of_the_dot_target_selects_every_file() {
        let entry = target_dir_entry("./");
        let config = Config::parse(&format!("target = ['{entry}']\n")).unwrap();
        assert!(config.selects("./a.md"));
        assert!(config.selects("./docs/sub/c.md"));
    }
}
