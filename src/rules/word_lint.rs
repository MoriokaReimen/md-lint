//! Rule `word-lint` (spec: `specs/word-lint/requirement.md`).

use std::collections::HashSet;

use toml::{Table, Value};

use super::Rule;
use super::acronym_definition::is_acronym;
use crate::config::{Config, OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};
use crate::runner::io_reason;

/// One dictionary entry (FR-2): a preferred spelling and the variants that should be
/// rewritten to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    /// The spelling to use.
    pub preferred: String,
    /// The spellings reported as `'<variant>' should be '<preferred>'` (FR-4).
    pub variants: Vec<String>,
}

/// Parses the text of a dictionary file (FR-2) into its terms, in file order. Pure: no I/O.
///
/// A dictionary without a `terms` key is valid and empty.
///
/// # Errors
/// Returns the `<detail>` of `invalid dictionary: <detail>` when `text` is not valid TOML or
/// breaks FR-2 (FR-6), `empty term` when a `preferred` or `variants` value is the empty
/// string, and `duplicate term '<string>'` when a string appears more than once across all
/// `preferred` and `variants` values (FR-7). The `[[acronyms]]` entries are validated too
/// (FR-8, FR-9), see [`parse_acronyms`].
///
/// # Examples
/// ```
/// use md_lint::rules::word_lint::parse_dictionary;
/// let terms = parse_dictionary("[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\"]\n").unwrap();
/// assert_eq!(terms[0].preferred, "GitHub");
/// assert!(parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = [\"A\"]\n").is_err());
/// ```
pub fn parse_dictionary(text: &str) -> Result<Vec<Term>, String> {
    parse(text).map(|(terms, _)| terms)
}

/// Parses and validates a whole dictionary (FR-2, FR-6 to FR-9): terms first, then acronyms.
fn parse(text: &str) -> Result<(Vec<Term>, Vec<Acronym>), String> {
    let table: Table = text
        .parse()
        .map_err(|error: toml::de::Error| error.message().to_string())?;
    if let Some(key) = table
        .keys()
        .find(|key| !matches!(key.as_str(), "terms" | "acronyms"))
    {
        return Err(format!("unknown key '{key}'"));
    }
    let terms = entries(&table, "terms", parse_term)?;
    check_strings(&terms)?;
    let acronyms = entries(&table, "acronyms", parse_acronym)?;
    check_acronyms(&acronyms)?;
    Ok((terms, acronyms))
}

/// The array of tables `key` of the dictionary, each parsed by `parse_one`; empty when absent.
fn entries<T>(
    table: &Table,
    key: &str,
    parse_one: fn(&Value) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    match table.get(key) {
        None => Ok(Vec::new()),
        Some(value) => value
            .as_array()
            .ok_or(format!("'{key}' must be an array of tables"))?
            .iter()
            .map(parse_one)
            .collect(),
    }
}

/// Parses one `[[terms]]` table: exactly the keys `preferred` and `variants` (FR-2).
fn parse_term(value: &Value) -> Result<Term, String> {
    let table = value
        .as_table()
        .ok_or("'terms' must be an array of tables")?;
    if let Some(key) = table
        .keys()
        .find(|key| !matches!(key.as_str(), "preferred" | "variants"))
    {
        return Err(format!("unknown key 'terms.{key}'"));
    }
    let preferred = table
        .get("preferred")
        .ok_or("missing key 'terms.preferred'")?
        .as_str()
        .ok_or("'terms.preferred' must be a string")?;
    let variants = table
        .get("variants")
        .ok_or("missing key 'terms.variants'")?
        .as_array()
        .ok_or("'terms.variants' must be an array of strings")?
        .iter()
        .map(|variant| variant.as_str().map(str::to_string))
        .collect::<Option<Vec<_>>>()
        .ok_or("'terms.variants' must be an array of strings")?;
    Ok(Term {
        preferred: preferred.to_string(),
        variants,
    })
}

/// One `[[acronyms]]` entry of the dictionary (FR-8). `word-lint` reports nothing for it;
/// rule `acronym-definition` reads it (acronym-definition FR-4, FR-6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acronym {
    /// The acronym, e.g. `RAG` (acronym-definition FR-1).
    pub name: String,
    /// What the acronym stands for; not empty after trimming whitespace (FR-9).
    pub expansion: String,
}

/// Parses the text of a dictionary file into its `[[acronyms]]` entries (FR-8), in file
/// order. Pure: no I/O. A dictionary without an `acronyms` key has none.
///
/// The whole dictionary is validated as by [`parse_dictionary`], so both functions accept
/// and reject the same texts with the same `<detail>`.
///
/// # Errors
/// Returns the `<detail>` of `invalid dictionary: <detail>`: everything [`parse_dictionary`]
/// returns, and for the first problem among the entries in file order (FR-9)
/// `invalid acronym '<name>'`, `empty expansion for '<name>'` or `duplicate acronym '<name>'`.
pub fn parse_acronyms(text: &str) -> Result<Vec<Acronym>, String> {
    parse(text).map(|(_, acronyms)| acronyms)
}

/// Rejects, for the first problem in file order, a name that is not an acronym, an empty
/// expansion and a repeated name (FR-9).
fn check_acronyms(acronyms: &[Acronym]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for acronym in acronyms {
        let name = &acronym.name;
        if !is_acronym(name) {
            return Err(format!("invalid acronym '{name}'"));
        }
        if acronym.expansion.trim().is_empty() {
            return Err(format!("empty expansion for '{name}'"));
        }
        if !seen.insert(name) {
            return Err(format!("duplicate acronym '{name}'"));
        }
    }
    Ok(())
}

/// Parses one `[[acronyms]]` table: exactly the string keys `name` and `expansion` (FR-8).
fn parse_acronym(value: &Value) -> Result<Acronym, String> {
    let table = value
        .as_table()
        .ok_or("'acronyms' must be an array of tables")?;
    if let Some(key) = table
        .keys()
        .find(|key| !matches!(key.as_str(), "name" | "expansion"))
    {
        return Err(format!("unknown key 'acronyms.{key}'"));
    }
    let string = |key: &str| {
        let value = table
            .get(key)
            .ok_or(format!("missing key 'acronyms.{key}'"))?;
        let text = value
            .as_str()
            .ok_or(format!("'acronyms.{key}' must be a string"))?;
        Ok::<_, String>(text.to_string())
    };
    Ok(Acronym {
        name: string("name")?,
        expansion: string("expansion")?,
    })
}

/// Reads the dictionary file named by option `dictionary` of `word-lint` in `config`,
/// relative to the configuration directory (FR-1), and parses it with `parse`
/// ([`parse_dictionary`] or [`parse_acronyms`]). Shared with rule `acronym-definition`,
/// which reads the same file (acronym-definition FR-6, FR-7).
///
/// Returns `Ok(None)` when the option is unset or empty.
///
/// # Errors
/// `<path>: <reason>` when the file cannot be read (FR-5) and
/// `<path>: invalid dictionary: <detail>` when `parse` rejects it (FR-6), where `<path>` is
/// the option value as written.
pub fn load<T>(config: &Config, parse: fn(&str) -> Result<T, String>) -> Result<Option<T>, String> {
    let rule = config.rules.get("word-lint");
    let dictionary = rule.map_or("", |rule| rule.string("dictionary"));
    if dictionary.is_empty() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(config.dir.join(dictionary))
        .map_err(|error| format!("{dictionary}: {}", io_reason(&error)))?;
    let parsed =
        parse(&text).map_err(|detail| format!("{dictionary}: invalid dictionary: {detail}"))?;
    Ok(Some(parsed))
}

/// Rejects an empty string and a string used more than once across all terms (FR-7).
fn check_strings(terms: &[Term]) -> Result<(), String> {
    let mut seen = HashSet::new();
    for term in terms {
        for string in std::iter::once(&term.preferred).chain(&term.variants) {
            if string.is_empty() {
                return Err("empty term".to_string());
            }
            if !seen.insert(string) {
                return Err(format!("duplicate term '{string}'"));
            }
        }
    }
    Ok(())
}

/// A string to look for, and the preferred term to report when it is a variant.
struct Candidate<'a> {
    text: &'a str,
    preferred: Option<&'a str>,
}

/// Every preferred term and variant of `terms`, longest first (FR-3).
fn candidates(terms: &[Term]) -> Vec<Candidate<'_>> {
    let mut all: Vec<_> = terms
        .iter()
        .flat_map(|term| {
            let preferred = std::iter::once(Candidate {
                text: &term.preferred,
                preferred: None,
            });
            preferred.chain(term.variants.iter().map(|variant| Candidate {
                text: variant,
                preferred: Some(&term.preferred),
            }))
        })
        // An empty string would match everywhere without advancing the scan.
        .filter(|candidate| !candidate.text.is_empty())
        .collect();
    all.sort_by_key(|candidate| std::cmp::Reverse(candidate.text.len()));
    all
}

/// True when `text[start..end]` is not glued to an ASCII letter or digit on either side.
/// Choice: any other neighbour, Japanese text included, is a word boundary (FR-3).
fn at_word_boundaries(text: &str, start: usize, end: usize) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric();
    !text[..start].chars().next_back().is_some_and(word)
        && !text[end..].chars().next().is_some_and(word)
}

/// The longest candidate that matches at byte `start` of `text` (FR-3).
fn match_at<'a>(
    text: &str,
    start: usize,
    candidates: &'a [Candidate<'a>],
) -> Option<&'a Candidate<'a>> {
    // shortcut: linear scan over the dictionary per character; switch to the
    // `aho-corasick` crate if dictionaries reach thousands of terms.
    candidates.iter().find(|candidate| {
        text[start..].starts_with(candidate.text)
            && (!candidate.text.is_ascii()
                || at_word_boundaries(text, start, start + candidate.text.len()))
    })
}

/// The variant matches in `text` as `(byte index, message)`, left to right without
/// overlap (FR-3, FR-4).
fn variant_matches(text: &str, candidates: &[Candidate<'_>]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut index = 0;
    while let Some(c) = text[index..].chars().next() {
        let Some(candidate) = match_at(text, index, candidates) else {
            index += c.len_utf8();
            continue;
        };
        if let Some(preferred) = candidate.preferred {
            let message = format!("'{}' should be '{preferred}'", candidate.text);
            found.push((index, message));
        }
        index += candidate.text.len();
    }
    found
}

/// The `word-lint` rule: reports dictionary variants found in prose as warnings.
pub struct WordLint;

impl Rule for WordLint {
    fn id(&self) -> &'static str {
        "word-lint"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[OptionSpec {
            name: "dictionary",
            kind: OptionKind::String,
            default: "\"\"",
        }]
    }

    /// Loads the dictionary (FR-1) with [`load`] and stores its `Vec<Term>`. Without the
    /// option nothing is loaded.
    fn prepare(&self, config: &mut RuleConfig, all: &Config) -> Result<(), String> {
        if let Some(terms) = load(all, parse_dictionary)? {
            config.set_data(terms);
        }
        Ok(())
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let Some(terms) = config.data::<Vec<Term>>() else {
            return Vec::new();
        };
        let candidates = candidates(terms);
        let mut findings = Vec::new();
        for block in &doc.prose {
            for (index, message) in variant_matches(&block.text, &candidates) {
                findings.push(doc.finding_at(block.offset(index), Severity::Warning, message));
            }
        }
        findings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{OptionKind, RuleConfig};
    use crate::document::Document;
    use crate::finding::Severity;

    fn term(preferred: &str, variants: &[&str]) -> Term {
        Term {
            preferred: preferred.to_string(),
            variants: variants.iter().map(|v| v.to_string()).collect(),
        }
    }

    /// Runs the rule on `markdown` with `terms` injected the way `prepare` stores them, and
    /// returns `(line, column, message)` sorted by position.
    fn check(terms: Vec<Term>, markdown: &str) -> Vec<(usize, usize, String)> {
        let mut config = RuleConfig::defaults(&WordLint);
        config.set_data(terms);
        let doc = Document::new(0, "a.md", markdown);
        let findings = WordLint.check(&doc, &config);
        assert!(findings.iter().all(|f| f.severity == Severity::Warning));
        assert!(findings.iter().all(|f| f.rule.is_empty()));
        let mut found: Vec<_> = findings
            .into_iter()
            .map(|f| (f.line, f.column, f.message))
            .collect();
        found.sort();
        found
    }

    fn server() -> Vec<Term> {
        vec![term("サーバー", &["サーバ"])]
    }

    fn github() -> Vec<Term> {
        vec![term("GitHub", &["Github", "github"])]
    }

    const SERVER: &str = "'サーバ' should be 'サーバー'";

    // ---- options (FR-1) ----

    #[test]
    fn fr_1_declares_dictionary_string_option_without_default() {
        let options = WordLint.options();
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].name, "dictionary");
        assert_eq!(options[0].kind, OptionKind::String);
        assert_eq!(RuleConfig::defaults(&WordLint).string("dictionary"), "");
    }

    #[test]
    fn fr_1_without_dictionary_data_reports_nothing_but_with_it_reports() {
        let doc = Document::new(0, "a.md", "サーバ\n");
        let config = RuleConfig::defaults(&WordLint);
        assert!(WordLint.check(&doc, &config).is_empty());
        assert_eq!(check(server(), "サーバ\n"), [(1, 1, SERVER.to_string())]);
    }

    // ---- parse_dictionary (FR-2, FR-6, FR-7) ----

    #[test]
    fn fr_2_parses_terms_in_file_order() {
        let text = "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n\n[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\", \"github\"]\n";
        assert_eq!(
            parse_dictionary(text),
            Ok(vec![
                term("サーバー", &["サーバ"]),
                term("GitHub", &["Github", "github"])
            ])
        );
    }

    #[test]
    fn fr_2_accepts_empty_variants() {
        assert_eq!(
            parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = []\n"),
            Ok(vec![term("A", &[])])
        );
    }

    #[test]
    fn fr_2_accepts_crlf_and_no_trailing_newline() {
        assert_eq!(
            parse_dictionary("[[terms]]\r\npreferred = \"A\"\r\nvariants = [\"a\"]"),
            Ok(vec![term("A", &["a"])])
        );
    }

    #[test]
    fn fr_6_rejects_invalid_toml_with_a_detail() {
        let detail = parse_dictionary("[[terms]\n").unwrap_err();
        assert!(!detail.trim().is_empty());
    }

    #[test]
    fn fr_2_rejects_unknown_key_in_a_term() {
        assert!(parse_dictionary("[[terms]]\npreferred = \"A\"\nvariant = [\"a\"]\n").is_err());
        assert!(
            parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\nnote = \"x\"\n")
                .is_err()
        );
    }

    // Literal reading of FR-2: "each table has `preferred` and `variants`", so both are required.
    #[test]
    fn fr_2_rejects_missing_preferred_or_variants() {
        assert!(parse_dictionary("[[terms]]\nvariants = [\"a\"]\n").is_err());
        assert!(parse_dictionary("[[terms]]\npreferred = \"A\"\n").is_err());
    }

    #[test]
    fn fr_2_rejects_wrong_types() {
        assert!(parse_dictionary("[[terms]]\npreferred = 1\nvariants = [\"a\"]\n").is_err());
        assert!(parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = \"a\"\n").is_err());
        assert!(parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = [1]\n").is_err());
        assert!(parse_dictionary("terms = \"x\"\n").is_err());
        assert!(parse_dictionary("[terms]\npreferred = \"A\"\nvariants = []\n").is_err());
    }

    #[test]
    fn fr_7_duplicate_across_terms() {
        let text = "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[terms]]\npreferred = \"サーバ\"\nvariants = []\n";
        assert_eq!(
            parse_dictionary(text),
            Err("duplicate term 'サーバ'".to_string())
        );
    }

    #[test]
    fn fr_7_duplicate_inside_one_term() {
        assert_eq!(
            parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = [\"a\", \"a\"]\n"),
            Err("duplicate term 'a'".to_string())
        );
        assert_eq!(
            parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = [\"A\"]\n"),
            Err("duplicate term 'A'".to_string())
        );
    }

    #[test]
    fn fr_7_duplicate_preferred_and_duplicate_variant_across_terms() {
        let preferred = "[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\n[[terms]]\npreferred = \"A\"\nvariants = [\"b\"]\n";
        assert_eq!(
            parse_dictionary(preferred),
            Err("duplicate term 'A'".to_string())
        );
        let variant = "[[terms]]\npreferred = \"A\"\nvariants = [\"x\"]\n[[terms]]\npreferred = \"B\"\nvariants = [\"x\"]\n";
        assert_eq!(
            parse_dictionary(variant),
            Err("duplicate term 'x'".to_string())
        );
    }

    #[test]
    fn fr_7_terms_differing_only_in_case_are_not_duplicates() {
        assert_eq!(
            parse_dictionary("[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\"]\n"),
            Ok(vec![term("GitHub", &["Github"])])
        );
    }

    #[test]
    fn fr_2_dictionary_without_terms_is_empty_and_unknown_top_level_key_is_invalid() {
        assert_eq!(parse_dictionary(""), Ok(Vec::new()));
        assert!(parse_dictionary("other = 1\n").is_err());
    }

    #[test]
    fn fr_2_rejects_an_empty_term() {
        assert_eq!(
            parse_dictionary("[[terms]]\npreferred = \"A\"\nvariants = [\"\"]\n"),
            Err("empty term".to_string())
        );
    }

    // ---- acronyms (FR-2, FR-8, FR-9) ----

    fn acronym(name: &str, expansion: &str) -> Acronym {
        Acronym {
            name: name.to_string(),
            expansion: expansion.to_string(),
        }
    }

    /// A dictionary of one `[[acronyms]]` entry.
    fn one_acronym(name: &str, expansion: &str) -> String {
        format!("[[acronyms]]\nname = \"{name}\"\nexpansion = \"{expansion}\"\n")
    }

    /// Asserts that both parsers reject `text` with `detail` (FR-6, FR-9).
    #[track_caller]
    fn assert_invalid(text: &str, detail: &str) {
        assert_eq!(parse_dictionary(text), Err(detail.to_string()));
        assert_eq!(parse_acronyms(text), Err(detail.to_string()));
    }

    #[test]
    fn fr_8_parses_acronyms_in_file_order() {
        let text = "[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n\n[[acronyms]]\nname = \"AST\"\nexpansion = \"抽象構文木\"\n";
        assert_eq!(
            parse_acronyms(text),
            Ok(vec![
                acronym("RAG", "Retrieval-Augmented Generation"),
                acronym("AST", "抽象構文木")
            ])
        );
        assert_eq!(parse_dictionary(text), Ok(Vec::new()));
    }

    #[test]
    fn fr_2_fr_8_terms_and_acronyms_in_one_dictionary() {
        let text = "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"検索拡張生成\"\n";
        assert_eq!(parse_dictionary(text), Ok(server()));
        assert_eq!(
            parse_acronyms(text),
            Ok(vec![acronym("RAG", "検索拡張生成")])
        );
    }

    #[test]
    fn fr_8_dictionary_without_acronyms_has_none() {
        assert_eq!(parse_acronyms(""), Ok(Vec::new()));
        assert_eq!(
            parse_acronyms("[[terms]]\npreferred = \"A\"\nvariants = []\n"),
            Ok(Vec::new())
        );
    }

    #[test]
    fn fr_8_accepts_crlf_and_no_trailing_newline() {
        assert_eq!(
            parse_acronyms("[[acronyms]]\r\nname = \"RAG\"\r\nexpansion = \"x\""),
            Ok(vec![acronym("RAG", "x")])
        );
    }

    #[test]
    fn fr_8_rejects_missing_unknown_and_wrongly_typed_keys() {
        for text in [
            "[[acronyms]]\nname = \"RAG\"\n",
            "[[acronyms]]\nexpansion = \"x\"\n",
            "[[acronyms]]\nname = \"RAG\"\nexpansion = \"x\"\nnote = \"y\"\n",
            "[[acronyms]]\nname = 1\nexpansion = \"x\"\n",
            "[[acronyms]]\nname = \"RAG\"\nexpansion = [\"x\"]\n",
            "acronyms = \"RAG\"\n",
            "[acronyms]\nname = \"RAG\"\nexpansion = \"x\"\n",
        ] {
            assert!(parse_dictionary(text).is_err(), "{text}");
            assert!(parse_acronyms(text).is_err(), "{text}");
        }
    }

    #[test]
    fn fr_8_invalid_terms_make_parse_acronyms_fail_too() {
        let text = format!(
            "[[terms]]\npreferred = \"A\"\nvariants = [\"A\"]\n{}",
            one_acronym("RAG", "x")
        );
        assert_invalid(&text, "duplicate term 'A'");
    }

    #[test]
    fn fr_9_accepts_names_that_are_acronyms() {
        for name in ["AB", "RAG", "H2O", "AB12", "ABCDEFGHIJ"] {
            assert_eq!(
                parse_acronyms(&one_acronym(name, "x")),
                Ok(vec![acronym(name, "x")]),
                "{name}"
            );
        }
    }

    #[test]
    fn fr_9_rejects_names_that_are_not_acronyms() {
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
            assert_invalid(
                &one_acronym(name, "x"),
                &format!("invalid acronym '{name}'"),
            );
        }
    }

    #[test]
    fn fr_9_rejects_empty_expansion() {
        for expansion in ["", " ", "\\t \\n"] {
            assert_invalid(&one_acronym("RAG", expansion), "empty expansion for 'RAG'");
        }
    }

    #[test]
    fn fr_9_rejects_duplicate_acronym() {
        let text = format!("{}{}", one_acronym("RAG", "a"), one_acronym("RAG", "b"));
        assert_invalid(&text, "duplicate acronym 'RAG'");
    }

    #[test]
    fn fr_9_reports_the_first_problem_in_file_order() {
        let text = [
            one_acronym("RAG", "a"),
            one_acronym("Rag", "b"),
            one_acronym("RAG", "c"),
        ]
        .concat();
        assert_invalid(&text, "invalid acronym 'Rag'");
        let text = [
            one_acronym("AST", " "),
            one_acronym("R", "x"),
            one_acronym("AST", "y"),
        ]
        .concat();
        assert_invalid(&text, "empty expansion for 'AST'");
        let text = [
            one_acronym("AST", "x"),
            one_acronym("AST", "y"),
            one_acronym("R", "z"),
        ]
        .concat();
        assert_invalid(&text, "duplicate acronym 'AST'");
    }

    // ---- check (FR-3, FR-4) ----

    #[test]
    fn fr_4_reports_variant_but_not_preferred() {
        assert_eq!(
            check(server(), "サーバを起動し、サーバーを止める。\n"),
            [(1, 1, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_reports_every_match_at_its_first_character() {
        assert_eq!(
            check(server(), "このサーバとあのサーバ\n"),
            [(1, 3, SERVER.to_string()), (1, 9, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_3_english_term_is_case_sensitive_and_needs_word_boundaries() {
        assert_eq!(
            check(
                github(),
                "Use Github, github, GITHUB and GitHub. Githubber.\n"
            ),
            [
                (1, 5, "'Github' should be 'GitHub'".to_string()),
                (1, 13, "'github' should be 'GitHub'".to_string()),
            ]
        );
    }

    #[test]
    fn fr_3_english_term_inside_a_longer_word_does_not_match() {
        let message = "'Github' should be 'GitHub'".to_string();
        assert_eq!(
            check(github(), "MyGithub Github2 Github\n"),
            [(1, 18, message)]
        );
    }

    #[test]
    fn fr_3_english_term_matches_next_to_punctuation_and_at_block_edges() {
        let message = "'Github' should be 'GitHub'".to_string();
        assert_eq!(
            check(github(), "Github\n\n(Github)\n"),
            [(1, 1, message.clone()), (3, 2, message)]
        );
    }

    // Choice: a Japanese character next to an English term is a word boundary (the "word" of an
    // ASCII-only term is made of ASCII letters and digits), so `Githubを使う` is reported.
    #[test]
    fn fr_3_english_term_matches_next_to_japanese_text() {
        assert_eq!(
            check(github(), "今日はGithubを使う。\n"),
            [(1, 4, "'Github' should be 'GitHub'".to_string())]
        );
    }

    #[test]
    fn fr_3_non_ascii_term_matches_anywhere() {
        assert_eq!(
            check(
                vec![term("Webサーバー", &["Webサーバ"])],
                "MyWebサーバ管理\n"
            ),
            [(1, 3, "'Webサーバ' should be 'Webサーバー'".to_string())]
        );
    }

    #[test]
    fn fr_3_longest_match_wins_and_matches_do_not_overlap() {
        let terms = vec![
            term("データ", &["データー"]),
            term("データベース", &["データーベース"]),
        ];
        assert_eq!(
            check(terms, "データーベースとデーター\n"),
            [
                (
                    1,
                    1,
                    "'データーベース' should be 'データベース'".to_string()
                ),
                (1, 9, "'データー' should be 'データ'".to_string()),
            ]
        );
    }

    #[test]
    fn fr_3_scan_resumes_after_a_match() {
        assert_eq!(
            check(vec![term("ア", &["ああ"])], "あああ\n"),
            [(1, 1, "'ああ' should be 'ア'".to_string())]
        );
    }

    #[test]
    fn fr_3_longer_preferred_term_hides_a_variant_of_another_term() {
        let terms = vec![term("Java", &["java"]), term("java script", &[])];
        assert_eq!(
            check(terms, "java script and java\n"),
            [(1, 17, "'java' should be 'Java'".to_string())]
        );
    }

    #[test]
    fn fr_3_checks_headings_list_items_and_block_quotes() {
        assert_eq!(
            check(server(), "# サーバ\n\n- サーバ\n\n> サーバ\n"),
            [
                (1, 3, SERVER.to_string()),
                (3, 3, SERVER.to_string()),
                (5, 3, SERVER.to_string()),
            ]
        );
    }

    #[test]
    fn fr_3_skips_code_html_and_link_destinations() {
        let markdown = "`サーバ`\n\n```\nサーバ\n```\n\n    サーバ\n\n<div>サーバ</div>\n\n[サーバ管理](サーバ.md)\n";
        assert_eq!(check(server(), markdown), [(11, 2, SERVER.to_string())]);
    }

    #[test]
    fn fr_3_skips_frontmatter_and_counts_its_lines() {
        assert_eq!(
            check(server(), "---\ntitle: サーバ\n---\nサーバ\n"),
            [(4, 1, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_position_on_a_later_line_of_a_paragraph() {
        assert_eq!(
            check(server(), "一行目\nここでサーバ\n"),
            [(2, 4, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_crlf_line_endings() {
        assert_eq!(
            check(server(), "ok\r\n\r\nサーバ管理\r\n"),
            [(3, 1, SERVER.to_string())]
        );
    }

    #[test]
    fn fr_4_empty_whitespace_and_no_trailing_newline() {
        assert!(check(server(), "").is_empty());
        assert!(check(server(), " \n\n\t\n").is_empty());
        assert_eq!(check(server(), "サーバ"), [(1, 1, SERVER.to_string())]);
    }

    #[test]
    fn fr_4_empty_dictionary_reports_nothing_and_filled_one_reports() {
        assert!(check(Vec::new(), "サーバ\n").is_empty());
        assert_eq!(check(server(), "サーバ\n"), [(1, 1, SERVER.to_string())]);
    }
}
