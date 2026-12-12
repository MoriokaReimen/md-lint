//! In-place edits of the configuration and dictionary documents, so that saving keeps
//! comments, key order and untouched keys (spec `tui` FR-34).

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

use crate::rules::word_lint::Term;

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

/// Writes the two keys of a `[[terms]]` table.
fn fill(table: &mut Table, term: &Term) {
    table.insert("preferred", Item::Value(term.preferred.as_str().into()));
    let variants: Array = term.variants.iter().collect();
    table.insert("variants", Item::Value(variants.into()));
}

/// The `[[terms]]` tables of the dictionary, one per entry of `terms`.
fn tables<'a>(doc: &'a mut DocumentMut, terms: &[Term]) -> Option<&'a mut ArrayOfTables> {
    if !doc.get("terms").is_some_and(Item::is_array_of_tables) {
        // shortcut: a missing or inline `terms = [...]` is rewritten as `[[terms]]`
        // tables, dropping comments inside an inline array; edit it in place if needed.
        let rebuilt = terms.iter().map(|term| {
            let mut table = Table::new();
            fill(&mut table, term);
            table
        });
        doc.insert("terms", Item::ArrayOfTables(rebuilt.collect()));
    }
    doc.get_mut("terms")?.as_array_of_tables_mut()
}

/// Replaces term `index` of the dictionary with `term`, or appends `term` when `index`
/// is `None`. `terms` is the dictionary before the edit.
pub(super) fn put_term(doc: &mut DocumentMut, terms: &[Term], index: Option<usize>, term: &Term) {
    let Some(tables) = tables(doc, terms) else {
        return;
    };
    match index.and_then(|index| tables.get_mut(index)) {
        Some(table) => fill(table, term),
        None => {
            let mut table = Table::new();
            fill(&mut table, term);
            tables.push(table);
        }
    }
}

/// Removes term `index` from the dictionary. `terms` is the dictionary before the edit.
pub(super) fn remove_term(doc: &mut DocumentMut, terms: &[Term], index: usize) {
    if let Some(tables) = tables(doc, terms).filter(|tables| index < tables.len()) {
        tables.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::word_lint::parse_dictionary;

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
        put_term(&mut doc, &terms, Some(1), &term("B", &["b"]));
        terms[1] = term("B", &["b"]);
        assert_eq!(
            doc.to_string(),
            text.replace("variants = []", "variants = [\"b\"]")
        );
        remove_term(&mut doc, &terms, 1);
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
        put_term(&mut doc, &terms, None, &term("B", &[]));
        assert_eq!(
            parse_dictionary(&doc.to_string()).unwrap(),
            [term("A", &["a"]), term("B", &[])]
        );
    }
}
