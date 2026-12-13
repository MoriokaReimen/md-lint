//! In-place edits of the configuration document, so that saving keeps
//! comments, key order and untouched keys (spec `tui` FR-34).

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

use super::help;
use crate::rules::word_lint::{Acronym, Term};

/// The header of a saved configuration file (FR-70), ending with its empty line.
pub(super) const CONFIG_HEADER: &str = "# md-lint configuration file, written by md-lint --tui.\n# Each [rules.<rule-id>] table configures one rule. A key that is not set uses its default.\n# [[terms]]: word-lint reports each variant and suggests the preferred term.\n# [[acronyms]]: acronym-definition treats each name as defined, with its expansion.\n\n";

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
        // FR-72: an empty line and the rule's description above a new table.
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

/// The comment line above an `exclude` key added by saving (FR-82).
const EXCLUDE_COMMENT: &str = "# Files that md-lint does not lint (paths as shown in the TUI).\n";

/// Sets the top-level `exclude` array to `exclude`, or removes the key when it is empty
/// (FR-77, FR-82). An existing key is replaced in place, keeping its comments.
///
/// A new key goes after the top-level values, before the first table. When it is the first
/// line of the file, the text above the first table (the header of FR-70, a user's
/// comments) moves above the key's FR-82 comment, so it stays at the top. The first table
/// then starts with one empty line. Removing the key gives that text back.
pub(super) fn set_exclude(doc: &mut DocumentMut, exclude: &[String]) {
    if exclude.is_empty() {
        if let Some((key, _)) = doc.remove_entry("exclude") {
            let prefix = raw_prefix(key.leaf_decor().prefix());
            restore_leading(doc, &prefix.replacen(EXCLUDE_COMMENT, "", 1));
        }
        return;
    }
    let added = doc.get("exclude").is_none();
    let leading = if added {
        take_leading(doc)
    } else {
        String::new()
    };
    put(
        doc.as_table_mut(),
        "exclude",
        Some(exclude.iter().collect()),
    );
    if added {
        if let Some(mut key) = doc.key_mut("exclude") {
            key.leaf_decor_mut()
                .set_prefix(format!("{leading}{EXCLUDE_COMMENT}"));
        }
        space_first_table(doc);
    }
}

/// The text of a decor prefix; empty when unset.
fn raw_prefix(prefix: Option<&toml_edit::RawString>) -> String {
    prefix
        .and_then(|prefix| prefix.as_str())
        .unwrap_or_default()
        .to_string()
}

/// True for a top-level item written under a `[...]` or `[[...]]` header.
fn is_header(item: &Item) -> bool {
    item.is_array_of_tables() || item.as_table().is_some_and(|table| !table.is_dotted())
}

/// The name of the first top-level key written as `key = value`, if any.
fn first_value_key(doc: &DocumentMut) -> Option<String> {
    let mut values = doc.iter().filter(|(_, item)| !is_header(item));
    values.next().map(|(key, _)| key.to_string())
}

/// Removes and returns the text at the top of a file without top-level values: the part of
/// the first table's prefix up to its last empty line (comments directly above the table
/// stay on it), or the trailing text of a file without tables. Empty when the file
/// has top-level values, as a new key then goes below them.
fn take_leading(doc: &mut DocumentMut) -> String {
    if first_value_key(doc).is_some() {
        return String::new();
    }
    if let Some(table) = first_table(doc) {
        let prefix = raw_prefix(table.decor().prefix());
        let (detached, attached) = split_detached(&prefix);
        table.decor_mut().set_prefix(attached);
        return detached.to_string();
    }
    let trailing = doc.trailing().as_str().unwrap_or_default().to_string();
    doc.set_trailing("");
    trailing
}

/// Splits a table prefix after its last empty line: the text up to and including that line
/// (the header of FR-70, detached comments), and the comments directly above the table.
fn split_detached(prefix: &str) -> (&str, &str) {
    let mut end = 0;
    let mut start = 0;
    for line in prefix.split_inclusive('\n') {
        start += line.len();
        if line.trim().is_empty() {
            end = start;
        }
    }
    prefix.split_at(end)
}

/// Puts `text` back at the top of the file: above the first top-level value, else in place
/// of the empty line above the first table, else before the trailing text.
fn restore_leading(doc: &mut DocumentMut, text: &str) {
    if let Some(name) = first_value_key(doc) {
        if let Some(mut key) = doc.key_mut(&name) {
            let prefix = raw_prefix(key.leaf_decor().prefix());
            key.leaf_decor_mut().set_prefix(format!("{text}{prefix}"));
        }
    } else if let Some(table) = first_table(doc) {
        let prefix = raw_prefix(table.decor().prefix());
        let rest = prefix.strip_prefix('\n').unwrap_or(&prefix);
        table.decor_mut().set_prefix(format!("{text}{rest}"));
    } else {
        let trailing = doc.trailing().as_str().unwrap_or_default().to_string();
        doc.set_trailing(format!("{text}{trailing}"));
    }
}

/// Starts the first table of the file with one empty line, unless its prefix already
/// starts with one (FR-82).
fn space_first_table(doc: &mut DocumentMut) {
    if let Some(table) = first_table(doc) {
        let prefix = raw_prefix(table.decor().prefix());
        if !prefix.starts_with(['\n', '\r']) {
            table.decor_mut().set_prefix(format!("\n{prefix}"));
        }
    }
}

/// One step from a table to a child table: the key, and for an array of tables the index.
type Step = (String, Option<usize>);

/// The first table written with a header, in the order `toml_edit` writes tables: by
/// position, a table without one taking the position of the table before it.
fn first_table(doc: &mut DocumentMut) -> Option<&mut Table> {
    let mut found = Vec::new();
    collect_tables(doc.as_table(), &mut Vec::new(), &mut 0, &mut found);
    // `min_by_key` keeps the first of equal positions, as the stable sort when writing.
    let (_, path) = found.into_iter().min_by_key(|(position, _)| *position)?;
    let mut table = doc.as_table_mut();
    for (key, index) in path {
        let item = table.get_mut(&key)?;
        table = match index {
            None => item.as_table_mut()?,
            Some(index) => item.as_array_of_tables_mut()?.get_mut(index)?,
        };
    }
    Some(table)
}

/// Adds the path and position of every table below `table` that is written with a header.
fn collect_tables(
    table: &Table,
    path: &mut Vec<Step>,
    last: &mut isize,
    found: &mut Vec<(isize, Vec<Step>)>,
) {
    for (key, item) in table.iter() {
        let children: Vec<(Option<usize>, &Table)> = match item {
            Item::Table(child) => vec![(None, child)],
            Item::ArrayOfTables(array) => array
                .iter()
                .enumerate()
                .map(|(i, t)| (Some(i), t))
                .collect(),
            _ => continue,
        };
        for (index, child) in children {
            path.push((key.to_string(), index));
            if !child.is_dotted() {
                *last = child.position().unwrap_or(*last);
                if !child.is_implicit() {
                    found.push((*last, path.clone()));
                }
            }
            collect_tables(child, path, last, found);
            path.pop();
        }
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
/// table (FR-73); in an inline table, the space before `}` moves after the new value.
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

/// Puts, in a file the TUI creates, the `[rules.<rule-id>]` tables first, then the
/// `[[terms]]`, then the `[[acronyms]]` (FR-60). `terms` are written when `doc` does not
/// hold them yet: the untouched preset terms of FR-66.
///
/// Tables built by `toml_edit` have no position and are written in key order, so moving
/// a key to the end moves its tables to the end.
pub(super) fn order_created(doc: &mut DocumentMut, terms: &[Term]) {
    if doc.get(Term::KEY).is_none() && !terms.is_empty() {
        let tables = terms.iter().map(table_of).collect();
        doc.insert(Term::KEY, Item::ArrayOfTables(tables));
    }
    for key in [Term::KEY, Acronym::KEY] {
        if let Some(item) = doc.remove(key) {
            doc.insert(key, item);
        }
    }
    // The preset terms may be the first table after an added `exclude` (FR-82).
    if doc.contains_key("exclude") {
        space_first_table(doc);
    }
}

/// Removes entry `index` from the dictionary. `entries` is the list of that kind before
/// the edit.
pub(super) fn remove_entry<T: Entry>(doc: &mut DocumentMut, entries: &[T], index: usize) {
    if let Some(tables) = tables(doc, entries).filter(|tables| index < tables.len()) {
        tables.remove(index);
    }
}

/// The comment text of key `key` of rule `id` (FR-73): the fixed texts for `enabled` and
/// `severity`, otherwise the option's description from FR-64 (empty for an unknown key).
pub(super) fn key_description(id: &str, key: &str) -> &'static str {
    match key {
        "enabled" => "Whether the rule runs (true or false).",
        "severity" => "Severity of every finding of this rule (\"error\" or \"warning\").",
        _ => help::option_help(id, key).0,
    }
}

/// `text` starting with the configuration header (FR-70, FR-71): unchanged when it
/// already starts with the header's first line, otherwise the header followed by `text`
/// without its leading empty lines.
pub(super) fn with_header(text: &str) -> String {
    if text.lines().next() == CONFIG_HEADER.lines().next() {
        return text.to_owned();
    }
    format!("{CONFIG_HEADER}{}", text.trim_start_matches(['\r', '\n']))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    /// The `[[terms]]` of `text` read as a configuration (config-dictionary FR-1).
    fn parse_terms(text: &str) -> Vec<Term> {
        Config::parse(text).unwrap().terms
    }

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
        let mut terms = parse_terms(text);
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
        let terms = parse_terms(text);
        put_entry(&mut doc, &terms, None, &term("B", &[]));
        assert_eq!(
            parse_terms(&doc.to_string()),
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
        assert_eq!(parse_terms(&saved), [term("A", &[])]);
        assert_eq!(Config::parse(&saved).unwrap().acronyms.len(), 1);
    }
    const ACRONYM_DESCRIPTION: &str = "# Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.\n";
    const ENABLED_COMMENT: &str = "# Whether the rule runs (true or false).\n";
    const SEVERITY_COMMENT: &str =
        "# Severity of every finding of this rule (\"error\" or \"warning\").\n";

    #[test]
    fn fr_70_fr_71_with_header_adds_the_header() {
        assert_eq!(with_header(""), CONFIG_HEADER);
        assert_eq!(
            with_header("# mine\n[rules.a]\n"),
            format!("{CONFIG_HEADER}# mine\n[rules.a]\n")
        );
        assert!(CONFIG_HEADER.contains("\n# [[terms]]: "));
        assert!(CONFIG_HEADER.ends_with("with its expansion.\n\n"));
    }

    #[test]
    fn fr_71_with_header_drops_leading_empty_lines() {
        assert_eq!(
            with_header("\n\n[rules.a]\n"),
            format!("{CONFIG_HEADER}[rules.a]\n")
        );
        assert_eq!(
            with_header("\r\n\r\n[rules.a]\r\n"),
            format!("{CONFIG_HEADER}[rules.a]\r\n")
        );
        assert_eq!(with_header("\n\n"), CONFIG_HEADER);
    }

    #[test]
    fn fr_71_with_header_keeps_text_that_starts_with_the_first_header_line() {
        assert_eq!(with_header(CONFIG_HEADER), CONFIG_HEADER);
        let text = "# md-lint configuration file, written by md-lint --tui.\nx = 1\n";
        assert_eq!(with_header(text), text);
    }

    #[test]
    fn fr_73_key_description() {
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
    fn fr_72_fr_73_first_rule_table_gets_comments() {
        let mut doc = DocumentMut::new();
        set_key(
            &mut doc,
            "acronym-definition",
            "enabled",
            Some(false.into()),
        );
        assert_eq!(
            with_header(&doc.to_string()),
            format!(
                "{CONFIG_HEADER}{ACRONYM_DESCRIPTION}[rules.acronym-definition]\n{ENABLED_COMMENT}enabled = false\n"
            )
        );
    }

    #[test]
    fn fr_72_new_table_after_others_gets_an_empty_line_and_a_comment() {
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
    fn fr_73_new_key_in_an_existing_table_gets_a_comment() {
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
    fn fr_73_option_key_comment_is_the_option_description() {
        let mut doc = DocumentMut::new();
        set_key(&mut doc, "section-size", "max_tokens", Some(2000.into()));
        assert_eq!(
            with_header(&doc.to_string()),
            format!(
                "{CONFIG_HEADER}# Sections that are too long or too short.\n[rules.section-size]\n# Most estimated tokens allowed in a section body.\nmax_tokens = 2000\n"
            )
        );
    }

    #[test]
    fn fr_73_fr_34_replaced_key_keeps_its_own_comments() {
        let text = "[rules.section-size]\n# mine\nmax_tokens = 5 # keep\n";
        let mut doc: DocumentMut = text.parse().unwrap();
        set_key(&mut doc, "section-size", "max_tokens", Some(7.into()));
        assert_eq!(
            doc.to_string(),
            "[rules.section-size]\n# mine\nmax_tokens = 7 # keep\n"
        );
    }

    #[test]
    fn fr_73_key_added_to_an_inline_table_gets_no_comment() {
        let mut doc: DocumentMut = "rules.word-lint = { enabled = false }\n".parse().unwrap();
        set_key(&mut doc, "word-lint", "severity", Some("error".into()));
        assert_eq!(
            doc.to_string(),
            "rules.word-lint = { enabled = false, severity = \"error\" }\n"
        );
    }

    #[test]
    fn fr_73_dotted_key_gets_no_comment() {
        let mut doc: DocumentMut = "[rules]\nword-lint.enabled = false\n".parse().unwrap();
        set_key(&mut doc, "word-lint", "severity", Some("error".into()));
        let saved = doc.to_string();
        assert!(!saved.contains('#'), "{saved}");
        assert!(is_set(&doc, "word-lint", "severity"), "{saved}");
        assert!(is_set(&doc, "word-lint", "enabled"), "{saved}");
    }
}
