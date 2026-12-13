//! In-place edits of the configuration and dictionary documents, so that saving keeps
//! comments, key order and untouched keys (spec `tui` FR-34).

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

use super::help;
use crate::rules::word_lint::{Acronym, Term};

/// The header of a saved configuration file (FR-66), ending with its empty line.
pub(super) const CONFIG_HEADER: &str = "# md-lint configuration file, written by md-lint --tui.\n# Each [rules.<rule-id>] table configures one rule. A key that is not set uses its default.\n\n";
/// The header of a saved dictionary file (FR-67), ending with its empty line.
pub(super) const DICT_HEADER: &str = "# md-lint dictionary file, written by md-lint --tui.\n# [[terms]]: word-lint reports each variant and suggests the preferred term.\n# [[acronyms]]: acronym-definition treats each name as defined, with its expansion.\n\n";

/// Whether `rules.<id>.<key>` is set in the configuration (FR-18).
pub(super) fn is_set(doc: &DocumentMut, id: &str, key: &str) -> bool {
    let rule = doc.get("rules").and_then(|rules| rules.get(id));
    rule.and_then(|rule| rule.get(key)).is_some()
}

/// Sets `rules.<id>.<key>` to `value`, or removes the key when `value` is `None` (a
/// setting at its default). A rule table left empty is removed (FR-34).
pub(super) fn set_key(doc: &mut DocumentMut, id: &str, key: &str, value: Option<Value>) {
    let implicit = || {
        let mut table = Table::new();
        // Implicit: written as `[rules.<id>]` without a `[rules]` header of its own.
        table.set_implicit(true);
        Item::Table(table)
    };
    let Some(rules) = doc
        .entry("rules")
        .or_insert_with(implicit)
        .as_table_like_mut()
    else {
        return;
    };
    let rule = rules.entry(id).or_insert_with(|| {
        // FR-69: an empty line and the rule's description above a new table.
        let mut table = Table::new();
        let description = help::rule_description(id);
        table.decor_mut().set_prefix(format!("\n# {description}\n"));
        Item::Table(table)
    });
    let added = value.is_some() && rule.get(key).is_none();
    if let Some(table) = rule.as_table_like_mut() {
        put(table, key, value);
    }
    if added {
        decorate_added(rule, id, key);
    }
    if rule.as_table_like().is_some_and(TableLike::is_empty) {
        rules.remove(id);
    }
    if rules.is_empty() {
        doc.remove("rules");
    }
}

/// Replaces or removes one key. A replaced value keeps its whitespace and comment.
fn put(table: &mut dyn TableLike, key: &str, value: Option<Value>) {
    let Some(mut value) = value else {
        table.remove(key);
        return;
    };
    // Replace the item in place: `insert` would also replace the key and its comments.
    match table.get_mut(key) {
        Some(item) => {
            let old = item.as_value().map(|old| old.decor().clone());
            *value.decor_mut() = old.unwrap_or_default();
            *item = Item::Value(value);
        }
        None => {
            value.decor_mut().clear();
            table.insert(key, Item::Value(value));
        }
    }
}

/// Formats key `key` just added to `rule`: a comment line above it in a `[rules.<id>]`
/// table (FR-70); in an inline table, the space before `}` moves after the new value.
fn decorate_added(rule: &mut Item, id: &str, key: &str) {
    match rule {
        Item::Table(table) if !table.is_dotted() => {
            if let Some(mut key_mut) = table.key_mut(key) {
                let description = key_description(id, key);
                key_mut
                    .leaf_decor_mut()
                    .set_prefix(format!("# {description}\n"));
            }
        }
        Item::Value(Value::InlineTable(table)) => {
            let mut values: Vec<&mut Value> = table.iter_mut().map(|(_, value)| value).collect();
            if let [.., previous, added] = values.as_mut_slice()
                && let Some(suffix) = previous.decor().suffix().cloned()
            {
                added.decor_mut().set_suffix(suffix);
                previous.decor_mut().set_suffix("");
            }
        }
        _ => {}
    }
}

/// A dictionary entry kind stored as an array of tables `[[<KEY>]]` (FR-23, FR-56, FR-60).
pub(super) trait Entry {
    /// The key of the array of tables.
    const KEY: &'static str;
    /// Writes the keys of one table.
    fn fill(&self, table: &mut Table);
}

impl Entry for Term {
    const KEY: &'static str = "terms";

    fn fill(&self, table: &mut Table) {
        table.insert("preferred", Item::Value(self.preferred.as_str().into()));
        let variants: Array = self.variants.iter().collect();
        table.insert("variants", Item::Value(variants.into()));
    }
}

impl Entry for Acronym {
    const KEY: &'static str = "acronyms";

    fn fill(&self, table: &mut Table) {
        table.insert("name", Item::Value(self.name.as_str().into()));
        table.insert("expansion", Item::Value(self.expansion.as_str().into()));
    }
}

/// A new table holding `entry`.
fn table_of<T: Entry>(entry: &T) -> Table {
    let mut table = Table::new();
    entry.fill(&mut table);
    table
}

/// The `[[<KEY>]]` tables of the dictionary, one per entry of `entries`.
fn tables<'a, T: Entry>(doc: &'a mut DocumentMut, entries: &[T]) -> Option<&'a mut ArrayOfTables> {
    if !doc.get(T::KEY).is_some_and(Item::is_array_of_tables) {
        // shortcut: a missing or inline `<KEY> = [...]` is rewritten as `[[<KEY>]]`
        // tables, dropping comments inside an inline array; edit it in place if needed.
        let rebuilt = entries.iter().map(table_of);
        doc.insert(T::KEY, Item::ArrayOfTables(rebuilt.collect()));
        // FR-60: acronyms stay after the terms, so a new `terms` key goes before them.
        if T::KEY == Term::KEY
            && let Some(acronyms) = doc.remove(Acronym::KEY)
        {
            doc.insert(Acronym::KEY, acronyms);
        }
    }
    doc.get_mut(T::KEY)?.as_array_of_tables_mut()
}

/// Replaces entry `index` of the dictionary with `entry`, or appends `entry` when `index`
/// is `None`. `entries` is the list of that kind before the edit.
pub(super) fn put_entry<T: Entry>(
    doc: &mut DocumentMut,
    entries: &[T],
    index: Option<usize>,
    entry: &T,
) {
    let Some(tables) = tables(doc, entries) else {
        return;
    };
    match index.and_then(|index| tables.get_mut(index)) {
        Some(table) => entry.fill(table),
        None => tables.push(table_of(entry)),
    }
}

/// Removes entry `index` from the dictionary. `entries` is the list of that kind before
/// the edit.
pub(super) fn remove_entry<T: Entry>(doc: &mut DocumentMut, entries: &[T], index: usize) {
    if let Some(tables) = tables(doc, entries).filter(|tables| index < tables.len()) {
        tables.remove(index);
    }
}

/// The comment text of key `key` of rule `id` (FR-70): the fixed texts for `enabled` and
/// `severity`, otherwise the option's description from FR-64 (empty for an unknown key).
pub(super) fn key_description(id: &str, key: &str) -> &'static str {
    match key {
        "enabled" => "Whether the rule runs (true or false).",
        "severity" => "Severity of every finding of this rule (\"error\" or \"warning\").",
        _ => help::option_help(id, key).0,
    }
}

/// `text` starting with `header` (FR-66 to FR-68): unchanged when it already starts with
/// the first line of `header`, otherwise `header` followed by `text` without its leading
/// empty lines. `header` ends with its empty line.
pub(super) fn with_header(text: &str, header: &str) -> String {
    if text.lines().next() == header.lines().next() {
        return text.to_owned();
    }
    format!("{header}{}", text.trim_start_matches(['\r', '\n']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::word_lint::{parse_acronyms, parse_dictionary};

    fn term(preferred: &str, variants: &[&str]) -> Term {
        Term {
            preferred: preferred.to_string(),
            variants: variants.iter().map(|variant| variant.to_string()).collect(),
        }
    }

    #[test]
    fn fr_34_set_key_keeps_the_comment_of_a_replaced_value() {
        let mut doc: DocumentMut = "[rules.section-size]\nmax_tokens = 5 # keep\n"
            .parse()
            .unwrap();
        set_key(&mut doc, "section-size", "max_tokens", Some(7.into()));
        assert_eq!(
            doc.to_string(),
            "[rules.section-size]\nmax_tokens = 7 # keep\n"
        );
        assert!(is_set(&doc, "section-size", "max_tokens"));
        set_key(&mut doc, "section-size", "max_tokens", None);
        assert_eq!(doc.to_string(), "");
        assert!(!is_set(&doc, "section-size", "max_tokens"));
    }

    #[test]
    fn fr_34_set_key_edits_dotted_and_inline_tables() {
        let mut doc: DocumentMut = "rules.word-lint = { enabled = false }\n".parse().unwrap();
        set_key(&mut doc, "word-lint", "severity", Some("error".into()));
        set_key(&mut doc, "word-lint", "enabled", None);
        assert_eq!(
            doc.to_string(),
            "rules.word-lint = { severity = \"error\" }\n"
        );
    }

    #[test]
    fn fr_34_term_edits_keep_comments_of_other_terms() {
        let text = "# top\n[[terms]]\npreferred = \"A\" # a\nvariants = [\"a\"]\n\n[[terms]]\npreferred = \"B\"\nvariants = []\n";
        let mut doc: DocumentMut = text.parse().unwrap();
        let mut terms = parse_dictionary(text).unwrap();
        put_entry(&mut doc, &terms, Some(1), &term("B", &["b"]));
        terms[1] = term("B", &["b"]);
        assert_eq!(
            doc.to_string(),
            text.replace("variants = []", "variants = [\"b\"]")
        );
        remove_entry(&mut doc, &terms, 1);
        assert_eq!(
            doc.to_string(),
            "# top\n[[terms]]\npreferred = \"A\" # a\nvariants = [\"a\"]\n"
        );
    }

    #[test]
    fn inline_terms_are_rewritten_as_tables() {
        let text = "terms = [{ preferred = \"A\", variants = [\"a\"] }]\n";
        let mut doc: DocumentMut = text.parse().unwrap();
        let terms = parse_dictionary(text).unwrap();
        put_entry(&mut doc, &terms, None, &term("B", &[]));
        assert_eq!(
            parse_dictionary(&doc.to_string()).unwrap(),
            [term("A", &["a"]), term("B", &[])]
        );
    }

    #[test]
    fn fr_60_a_new_terms_key_goes_before_the_acronyms() {
        let text = "[[acronyms]]\nname = \"RAG\" # r\nexpansion = \"x\"\n";
        let mut doc: DocumentMut = text.parse().unwrap();
        put_entry(&mut doc, &[], None, &term("A", &[]));
        let saved = doc.to_string();
        assert!(
            saved.find("[[terms]]") < saved.find("[[acronyms]]"),
            "{saved}"
        );
        assert!(saved.contains("name = \"RAG\" # r"), "{saved}");
        assert_eq!(parse_dictionary(&saved).unwrap(), [term("A", &[])]);
        assert_eq!(parse_acronyms(&saved).unwrap().len(), 1);
    }
    const CONFIG_HEADER: &str = "# md-lint configuration file, written by md-lint --tui.\n# Each [rules.<rule-id>] table configures one rule. A key that is not set uses its default.\n\n";
    const DICT_HEADER: &str = "# md-lint dictionary file, written by md-lint --tui.\n# [[terms]]: word-lint reports each variant and suggests the preferred term.\n# [[acronyms]]: acronym-definition treats each name as defined, with its expansion.\n\n";
    const ACRONYM_DESCRIPTION: &str = "# Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the dictionary.\n";
    const ENABLED_COMMENT: &str = "# Whether the rule runs (true or false).\n";
    const SEVERITY_COMMENT: &str =
        "# Severity of every finding of this rule (\"error\" or \"warning\").\n";

    #[test]
    fn fr_66_fr_67_fr_68_with_header_adds_the_header() {
        assert_eq!(with_header("", CONFIG_HEADER), CONFIG_HEADER);
        assert_eq!(
            with_header("# mine\n[rules.a]\n", CONFIG_HEADER),
            format!("{CONFIG_HEADER}# mine\n[rules.a]\n")
        );
        assert_eq!(
            with_header("[[terms]]\npreferred = \"A\"", DICT_HEADER),
            format!("{DICT_HEADER}[[terms]]\npreferred = \"A\"")
        );
    }

    #[test]
    fn fr_68_with_header_drops_leading_empty_lines() {
        assert_eq!(
            with_header("\n\n[rules.a]\n", CONFIG_HEADER),
            format!("{CONFIG_HEADER}[rules.a]\n")
        );
        assert_eq!(
            with_header("\r\n\r\n[rules.a]\r\n", CONFIG_HEADER),
            format!("{CONFIG_HEADER}[rules.a]\r\n")
        );
        assert_eq!(with_header("\n\n", DICT_HEADER), DICT_HEADER);
    }

    #[test]
    fn fr_68_with_header_keeps_text_that_starts_with_the_first_header_line() {
        assert_eq!(with_header(DICT_HEADER, DICT_HEADER), DICT_HEADER);
        let text = "# md-lint configuration file, written by md-lint --tui.\nx = 1\n";
        assert_eq!(with_header(text, CONFIG_HEADER), text);
        // The config header is not the dictionary header.
        assert_eq!(
            with_header(text, DICT_HEADER),
            format!("{DICT_HEADER}{text}")
        );
    }

    #[test]
    fn fr_70_key_description() {
        assert_eq!(
            key_description("section-size", "enabled"),
            "Whether the rule runs (true or false)."
        );
        assert_eq!(
            key_description("word-lint", "severity"),
            "Severity of every finding of this rule (\"error\" or \"warning\")."
        );
        assert_eq!(
            key_description("section-size", "max_tokens"),
            "Most estimated tokens allowed in a section body."
        );
    }

    #[test]
    fn fr_69_fr_70_first_rule_table_gets_comments() {
        let mut doc = DocumentMut::new();
        set_key(
            &mut doc,
            "acronym-definition",
            "enabled",
            Some(false.into()),
        );
        assert_eq!(
            with_header(&doc.to_string(), CONFIG_HEADER),
            format!(
                "{CONFIG_HEADER}{ACRONYM_DESCRIPTION}[rules.acronym-definition]\n{ENABLED_COMMENT}enabled = false\n"
            )
        );
    }

    #[test]
    fn fr_69_new_table_after_others_gets_an_empty_line_and_a_comment() {
        let text = "[rules.markup-noise]\nmax_blank_lines = 1\n";
        let mut doc: DocumentMut = text.parse().unwrap();
        set_key(
            &mut doc,
            "acronym-definition",
            "enabled",
            Some(false.into()),
        );
        assert_eq!(
            doc.to_string(),
            format!(
                "{text}\n{ACRONYM_DESCRIPTION}[rules.acronym-definition]\n{ENABLED_COMMENT}enabled = false\n"
            )
        );
        // Removing the table again removes its comment too.
        set_key(&mut doc, "acronym-definition", "enabled", None);
        assert_eq!(doc.to_string(), text);
    }

    #[test]
    fn fr_70_new_key_in_an_existing_table_gets_a_comment() {
        let text = "# mine\n[rules.section-size]\nmax_tokens = 5 # keep\n";
        let mut doc: DocumentMut = text.parse().unwrap();
        set_key(&mut doc, "section-size", "severity", Some("error".into()));
        assert_eq!(
            doc.to_string(),
            format!("{text}{SEVERITY_COMMENT}severity = \"error\"\n")
        );
        set_key(&mut doc, "section-size", "severity", None);
        assert_eq!(doc.to_string(), text);
    }

    #[test]
    fn fr_70_option_key_comment_is_the_option_description() {
        let mut doc = DocumentMut::new();
        set_key(&mut doc, "section-size", "max_tokens", Some(2000.into()));
        assert_eq!(
            with_header(&doc.to_string(), CONFIG_HEADER),
            format!(
                "{CONFIG_HEADER}# Sections that are too long or too short.\n[rules.section-size]\n# Most estimated tokens allowed in a section body.\nmax_tokens = 2000\n"
            )
        );
    }

    #[test]
    fn fr_70_fr_34_replaced_key_keeps_its_own_comments() {
        let text = "[rules.section-size]\n# mine\nmax_tokens = 5 # keep\n";
        let mut doc: DocumentMut = text.parse().unwrap();
        set_key(&mut doc, "section-size", "max_tokens", Some(7.into()));
        assert_eq!(
            doc.to_string(),
            "[rules.section-size]\n# mine\nmax_tokens = 7 # keep\n"
        );
    }

    #[test]
    fn fr_70_key_added_to_an_inline_table_gets_no_comment() {
        let mut doc: DocumentMut = "rules.word-lint = { enabled = false }\n".parse().unwrap();
        set_key(&mut doc, "word-lint", "severity", Some("error".into()));
        assert_eq!(
            doc.to_string(),
            "rules.word-lint = { enabled = false, severity = \"error\" }\n"
        );
    }

    #[test]
    fn fr_70_dotted_key_gets_no_comment() {
        let mut doc: DocumentMut = "[rules]\nword-lint.enabled = false\n".parse().unwrap();
        set_key(&mut doc, "word-lint", "severity", Some("error".into()));
        let saved = doc.to_string();
        assert!(!saved.contains('#'), "{saved}");
        assert!(is_set(&doc, "word-lint", "severity"), "{saved}");
        assert!(is_set(&doc, "word-lint", "enabled"), "{saved}");
    }
}
