//! In-place edits of the configuration document, so that saving keeps
//! comments, key order and untouched keys (spec `tui` FR-34).

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

use crate::rules::word_lint::{Acronym, Term};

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
    let rule = rules.entry(id).or_insert(Item::Table(Table::new()));
    if let Some(table) = rule.as_table_like_mut() {
        put(table, key, value);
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
    match table.get(key).and_then(Item::as_value) {
        Some(old) => *value.decor_mut() = old.decor().clone(),
        None => value.decor_mut().clear(),
    }
    table.insert(key, Item::Value(value));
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
}

/// Removes entry `index` from the dictionary. `entries` is the list of that kind before
/// the edit.
pub(super) fn remove_entry<T: Entry>(doc: &mut DocumentMut, entries: &[T], index: usize) {
    if let Some(tables) = tables(doc, entries).filter(|tables| index < tables.len()) {
        tables.remove(index);
    }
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
}
