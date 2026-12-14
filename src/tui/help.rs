//! The texts of the Help box in the Config tab (spec `tui` FR-61 to FR-65): a description
//! of every rule, and a description and an example value of every rule option.

/// Rule id and description (FR-64).
const RULE_HELP: &[(&str, &str)] = &[
    (
        "acronym-definition",
        "Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.",
    ),
    (
        "code-table-integrity",
        "Code blocks and tables: unclosed fences, fences without a language, empty table cells.",
    ),
    (
        "context-clarity",
        r#"Phrases that need context the reader may not have, such as "see above"."#,
    ),
    (
        "duplicate-section",
        "Sections that are almost the same as an earlier section, in any input file.",
    ),
    (
        "freshness",
        "Documents whose frontmatter date (updated, last_reviewed or version) is too old.",
    ),
    (
        "frontmatter",
        "YAML or TOML frontmatter with syntax errors or missing keys.",
    ),
    (
        "gfm-lint",
        "GitHub Flavored Markdown mistakes: task list markers, strikethrough, bare URLs, filtered HTML tags and table delimiter rows.",
    ),
    (
        "heading-content-alignment",
        "Level-1 or level-2 sections with many paragraphs but no subheadings.",
    ),
    (
        "heading-hierarchy",
        "Skipped heading levels, such as # followed by ###.",
    ),
    (
        "link-integrity",
        "Links to files or anchors that do not exist.",
    ),
    (
        "markup-noise",
        "Visual noise: runs of blank lines, repeated symbols and large HTML comments.",
    ),
    (
        "paragraph-nesting",
        "Paragraphs that are too long and lists nested too deeply.",
    ),
    (
        "redundant-expression",
        "Wordy phrases, too many など and vague words.",
    ),
    (
        "secret-pattern",
        "Hard-coded secrets: API keys, tokens and passwords.",
    ),
    ("section-size", "Sections that are too long or too short."),
    (
        "sentence-complexity",
        "Hard-to-read sentences: many commas, a distant subject, passives, chains of の.",
    ),
    ("sentence-lint", "Sentences that are too long."),
    ("syntax-lint", "Markdown syntax mistakes."),
    (
        "word-lint",
        "Inconsistent wording, using the [[terms]] of the configuration.",
    ),
];

/// Rule id, option name, description and example (FR-64).
const OPTION_HELP: &[(&str, &str, &str, &str)] = &[
    (
        "code-table-integrity",
        "max_empty_run",
        "Most consecutive empty cells allowed in one table row.",
        "2",
    ),
    (
        "context-clarity",
        "extra_references",
        "Extra context-dependent references to report, added to the built-in list.",
        r#"["前述の通り", "as mentioned"]"#,
    ),
    (
        "context-clarity",
        "extra_instructions",
        "Extra vague instructions to report, added to the built-in list.",
        r#"["いい感じに", "handle appropriately"]"#,
    ),
    (
        "duplicate-section",
        "min_chars",
        "Sections shorter than this many characters are not compared.",
        "200",
    ),
    (
        "duplicate-section",
        "similarity",
        "Report a section at least this similar to an earlier one, from 0.0 to 1.0.",
        "0.8",
    ),
    (
        "freshness",
        "max_age_days",
        "Report a document last updated more than this many days ago.",
        "180",
    ),
    (
        "frontmatter",
        "required_keys",
        "Top-level keys every frontmatter must have.",
        r#"["title", "updated"]"#,
    ),
    (
        "heading-content-alignment",
        "max_paragraphs",
        "Most paragraphs allowed in a section without subheadings.",
        "8",
    ),
    (
        "markup-noise",
        "max_blank_lines",
        "Most consecutive blank lines allowed outside code blocks.",
        "1",
    ),
    (
        "markup-noise",
        "min_symbol_run",
        "Report a run of this many identical symbols or more.",
        "3",
    ),
    (
        "markup-noise",
        "max_comment_lines",
        "Most lines an HTML comment may span.",
        "10",
    ),
    (
        "paragraph-nesting",
        "max_paragraph_chars",
        "Most characters allowed in one paragraph.",
        "600",
    ),
    (
        "paragraph-nesting",
        "max_list_depth",
        "Deepest list nesting allowed.",
        "2",
    ),
    (
        "redundant-expression",
        "phrases",
        "Extra phrases to report, as phrase = replacement; an empty replacement means remove it. An entry with a built-in phrase replaces it.",
        r#"{ "することができる" = "できる" }"#,
    ),
    (
        "redundant-expression",
        "max_nado",
        "Most など allowed in one sentence.",
        "2",
    ),
    (
        "redundant-expression",
        "vague_words",
        "Extra vague words to report, added to the built-in list.",
        r#"["適宜", "some"]"#,
    ),
    (
        "secret-pattern",
        "allow",
        "A match that contains any of these strings is not reported.",
        r#"["EXAMPLE", "dummy"]"#,
    ),
    (
        "section-size",
        "max_tokens",
        "Most estimated tokens allowed in a section body.",
        "2000",
    ),
    (
        "section-size",
        "min_lines",
        "Fewest non-blank lines a non-empty section body should have.",
        "1",
    ),
    (
        "sentence-complexity",
        "max_commas",
        "Most commas (、 ， ,) allowed in one sentence.",
        "4",
    ),
    (
        "sentence-complexity",
        "max_subject_distance",
        "Most characters allowed between the subject (は/が) and the end of the sentence.",
        "40",
    ),
    (
        "sentence-complexity",
        "max_passives",
        "Most passive forms allowed in one sentence.",
        "1",
    ),
    (
        "sentence-complexity",
        "min_no_chain",
        "Report a chain of this many の or more.",
        "3",
    ),
    (
        "sentence-lint",
        "max_chars",
        "Most characters allowed in a Japanese sentence.",
        "80",
    ),
    (
        "sentence-lint",
        "max_words",
        "Most words allowed in an English sentence.",
        "25",
    ),
];

/// The description of rule `id` (FR-64), or the empty string for an unknown rule.
pub(super) fn rule_description(id: &str) -> &'static str {
    RULE_HELP
        .iter()
        .find(|(rule, _)| *rule == id)
        .map_or("", |(_, description)| description)
}

/// The description and the example value in TOML syntax of option `name` of rule `id`
/// (FR-64), or two empty strings for an unknown rule or option.
pub(super) fn option_help(id: &str, name: &str) -> (&'static str, &'static str) {
    OPTION_HELP
        .iter()
        .find(|(rule, option, ..)| *rule == id && *option == name)
        .map_or(("", ""), |(_, _, description, example)| {
            (description, example)
        })
}

#[cfg(test)]
mod tests {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::text::Line;
    use ratatui::widgets::{Paragraph, Widget, Wrap};
    use toml::Table;

    use super::*;
    use crate::rules;

    /// The rule table of FR-64.
    const RULES: &[(&str, &str)] = &[
        (
            "acronym-definition",
            "Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.",
        ),
        (
            "code-table-integrity",
            "Code blocks and tables: unclosed fences, fences without a language, empty table cells.",
        ),
        (
            "context-clarity",
            r#"Phrases that need context the reader may not have, such as "see above"."#,
        ),
        (
            "duplicate-section",
            "Sections that are almost the same as an earlier section, in any input file.",
        ),
        (
            "freshness",
            "Documents whose frontmatter date (updated, last_reviewed or version) is too old.",
        ),
        (
            "frontmatter",
            "YAML or TOML frontmatter with syntax errors or missing keys.",
        ),
        (
            "gfm-lint",
            "GitHub Flavored Markdown mistakes: task list markers, strikethrough, bare URLs, filtered HTML tags and table delimiter rows.",
        ),
        (
            "heading-content-alignment",
            "Level-1 or level-2 sections with many paragraphs but no subheadings.",
        ),
        (
            "heading-hierarchy",
            "Skipped heading levels, such as # followed by ###.",
        ),
        (
            "link-integrity",
            "Links to files or anchors that do not exist.",
        ),
        (
            "markup-noise",
            "Visual noise: runs of blank lines, repeated symbols and large HTML comments.",
        ),
        (
            "paragraph-nesting",
            "Paragraphs that are too long and lists nested too deeply.",
        ),
        (
            "redundant-expression",
            "Wordy phrases, too many など and vague words.",
        ),
        (
            "secret-pattern",
            "Hard-coded secrets: API keys, tokens and passwords.",
        ),
        ("section-size", "Sections that are too long or too short."),
        (
            "sentence-complexity",
            "Hard-to-read sentences: many commas, a distant subject, passives, chains of の.",
        ),
        ("sentence-lint", "Sentences that are too long."),
        ("syntax-lint", "Markdown syntax mistakes."),
        (
            "word-lint",
            "Inconsistent wording, using the [[terms]] of the configuration.",
        ),
    ];

    /// The option table of FR-64: rule, option, description, example.
    const OPTIONS: &[(&str, &str, &str, &str)] = &[
        (
            "code-table-integrity",
            "max_empty_run",
            "Most consecutive empty cells allowed in one table row.",
            "2",
        ),
        (
            "context-clarity",
            "extra_references",
            "Extra context-dependent references to report, added to the built-in list.",
            r#"["前述の通り", "as mentioned"]"#,
        ),
        (
            "context-clarity",
            "extra_instructions",
            "Extra vague instructions to report, added to the built-in list.",
            r#"["いい感じに", "handle appropriately"]"#,
        ),
        (
            "duplicate-section",
            "min_chars",
            "Sections shorter than this many characters are not compared.",
            "200",
        ),
        (
            "duplicate-section",
            "similarity",
            "Report a section at least this similar to an earlier one, from 0.0 to 1.0.",
            "0.8",
        ),
        (
            "freshness",
            "max_age_days",
            "Report a document last updated more than this many days ago.",
            "180",
        ),
        (
            "frontmatter",
            "required_keys",
            "Top-level keys every frontmatter must have.",
            r#"["title", "updated"]"#,
        ),
        (
            "heading-content-alignment",
            "max_paragraphs",
            "Most paragraphs allowed in a section without subheadings.",
            "8",
        ),
        (
            "markup-noise",
            "max_blank_lines",
            "Most consecutive blank lines allowed outside code blocks.",
            "1",
        ),
        (
            "markup-noise",
            "min_symbol_run",
            "Report a run of this many identical symbols or more.",
            "3",
        ),
        (
            "markup-noise",
            "max_comment_lines",
            "Most lines an HTML comment may span.",
            "10",
        ),
        (
            "paragraph-nesting",
            "max_paragraph_chars",
            "Most characters allowed in one paragraph.",
            "600",
        ),
        (
            "paragraph-nesting",
            "max_list_depth",
            "Deepest list nesting allowed.",
            "2",
        ),
        (
            "redundant-expression",
            "phrases",
            "Extra phrases to report, as phrase = replacement; an empty replacement means remove it. An entry with a built-in phrase replaces it.",
            r#"{ "することができる" = "できる" }"#,
        ),
        (
            "redundant-expression",
            "max_nado",
            "Most など allowed in one sentence.",
            "2",
        ),
        (
            "redundant-expression",
            "vague_words",
            "Extra vague words to report, added to the built-in list.",
            r#"["適宜", "some"]"#,
        ),
        (
            "secret-pattern",
            "allow",
            "A match that contains any of these strings is not reported.",
            r#"["EXAMPLE", "dummy"]"#,
        ),
        (
            "section-size",
            "max_tokens",
            "Most estimated tokens allowed in a section body.",
            "2000",
        ),
        (
            "section-size",
            "min_lines",
            "Fewest non-blank lines a non-empty section body should have.",
            "1",
        ),
        (
            "sentence-complexity",
            "max_commas",
            "Most commas (、 ， ,) allowed in one sentence.",
            "4",
        ),
        (
            "sentence-complexity",
            "max_subject_distance",
            "Most characters allowed between the subject (は/が) and the end of the sentence.",
            "40",
        ),
        (
            "sentence-complexity",
            "max_passives",
            "Most passive forms allowed in one sentence.",
            "1",
        ),
        (
            "sentence-complexity",
            "min_no_chain",
            "Report a chain of this many の or more.",
            "3",
        ),
        (
            "sentence-lint",
            "max_chars",
            "Most characters allowed in a Japanese sentence.",
            "80",
        ),
        (
            "sentence-lint",
            "max_words",
            "Most words allowed in an English sentence.",
            "25",
        ),
    ];

    /// `text` parsed as a TOML value, as the option input does (FR-20).
    fn parse_value(text: &str) -> Option<toml::Value> {
        format!("v = {text}")
            .parse::<Table>()
            .ok()
            .and_then(|mut table| table.remove("v"))
    }

    #[test]
    fn ac_41_fr_65_every_rule_and_option_has_help() {
        for rule in rules::all() {
            assert!(!rule_description(rule.id()).is_empty(), "{}", rule.id());
            for spec in rule.options() {
                let (description, example) = option_help(rule.id(), spec.name);
                let at = format!("{}.{}", rule.id(), spec.name);
                assert!(!description.is_empty(), "no description for {at}");
                let value = parse_value(example)
                    .unwrap_or_else(|| panic!("example of {at} is not TOML: {example:?}"));
                assert!(
                    spec.kind.accepts(&value),
                    "example of {at} is not a {}",
                    spec.kind.name()
                );
                assert_ne!(
                    value,
                    spec.default_value(),
                    "example of {at} equals the default"
                );
            }
        }
    }

    /// The number of rows `lines` take in the Help box at an 80-column screen, wrapped
    /// as rendered (FR-61): the right column is 80 - 42 columns, minus two borders.
    fn wrapped_rows(lines: Vec<Line<'static>>) -> usize {
        let area = Rect::new(0, 0, 36, 50);
        let mut buffer = Buffer::empty(area);
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .render(area, &mut buffer);
        (0..area.height)
            .rev()
            .find(|y| (0..area.width).any(|x| buffer[(x, *y)].symbol() != " "))
            .map_or(0, |y| usize::from(y) + 1)
    }

    #[test]
    fn ac_41_fr_65_every_help_text_fits_in_seven_lines() {
        for rule in rules::all() {
            let rows = wrapped_rows(vec![Line::from(rule_description(rule.id()))]);
            assert!(rows <= 7, "{}: {rows} lines", rule.id());
            for spec in rule.options() {
                let (description, example) = option_help(rule.id(), spec.name);
                let rows = wrapped_rows(vec![
                    Line::from(description),
                    Line::from(format!(
                        "Type: {}  Default: {}",
                        spec.kind.name(),
                        spec.default_value()
                    )),
                    Line::from(format!("Example: {} = {example}", spec.name)),
                ]);
                assert!(rows <= 7, "{}.{}: {rows} lines", rule.id(), spec.name);
            }
        }
    }

    #[test]
    fn fr_64_rule_descriptions() {
        for (id, description) in RULES {
            assert_eq!(rule_description(id), *description, "{id}");
        }
        let ids: Vec<&str> = rules::all().iter().map(|rule| rule.id()).collect();
        let listed: Vec<&str> = RULES.iter().map(|(id, _)| *id).collect();
        assert_eq!(listed, ids);
    }

    #[test]
    fn fr_64_option_descriptions_and_examples() {
        for (id, name, description, example) in OPTIONS {
            assert_eq!(
                option_help(id, name),
                (*description, *example),
                "{id}.{name}"
            );
        }
        let mut all: Vec<(&str, &str)> = rules::all()
            .iter()
            .flat_map(|rule| rule.options().iter().map(|spec| (rule.id(), spec.name)))
            .collect();
        let mut listed: Vec<(&str, &str)> =
            OPTIONS.iter().map(|(id, name, ..)| (*id, *name)).collect();
        all.sort();
        listed.sort();
        assert_eq!(listed, all);
    }

    #[test]
    fn unknown_rule_or_option_has_no_help() {
        assert_eq!(rule_description("nope"), "");
        assert_eq!(rule_description(""), "");
        assert_eq!(option_help("section-size", "nope"), ("", ""));
        assert_eq!(option_help("nope", "max_tokens"), ("", ""));
    }
}
