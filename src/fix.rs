//! Automatic fixing (spec `auto-fix`): repairs the findings that have exactly one safe
//! repair. Pure: text in, fixed text out. Reading and writing the files happens in
//! [`crate::runner::fix_file`].

use std::cell::OnceCell;
use std::ops::Range;

use crate::document::Document;
use crate::finding::Finding;
use crate::rules::gfm_lint;
use crate::runner::{Settings, check_document};

/// Fixes one file's text (spec `auto-fix` FR-2 to FR-8, FR-13 to FR-16).
///
/// Lints `text` once with the active rules of `settings` (already prepared with
/// [`Settings::prepare`]) and repairs every finding of the six fixable kinds: a term
/// variant (FR-3, FR-4), a run of blank lines (FR-5), `#` characters not followed by a
/// space (FR-6), a malformed task list marker (FR-13), a task list marker not followed by
/// a space (FR-14) and a bare URL (FR-15, FR-16). Findings of rules that do not run are not fixed (FR-2), and a finding
/// that appears only in the fixed text is left alone (FR-7).
///
/// Returns the fixed text and the number of fixes made. With zero fixes the text is
/// returned unchanged, byte for byte (FR-8); the caller then does not write the file.
pub fn fix_text(text: &str, settings: &Settings) -> (String, usize) {
    let doc = Document::new(0, "", text);
    // The bare URLs of the file, found only when the first one is to be fixed.
    let urls = OnceCell::new();
    let mut edits: Vec<Edit> = check_document(&doc, settings)
        .iter()
        .filter_map(|finding| edit(&doc, settings, finding, &urls))
        .collect();
    // An insertion sorts before a replacement that starts at the same place.
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let (mut fixed, mut done, mut fixes) = (String::with_capacity(text.len()), 0, 0);
    for (range, replacement) in edits {
        // An edit inside an earlier one is dropped; its finding shows up in the lint.
        if range.start < done {
            continue;
        }
        fixed.push_str(&text[done..range.start]);
        fixed.push_str(&replacement);
        done = range.end;
        fixes += 1;
    }
    fixed.push_str(&text[done..]);
    (fixed, fixes)
}

/// One repair: the byte range of the file to replace, and the replacement.
type Edit = (Range<usize>, String);

/// The repair of `finding`, or `None` when it is not one of the fixable kinds (FR-2).
/// The kind is read from the rule ID and the message the rule's spec defines. `urls`
/// caches the bare URLs of `doc`.
fn edit(doc: &Document, settings: &Settings, finding: &Finding, urls: &Urls) -> Option<Edit> {
    let line = doc.line(finding.line);
    let column = line.char_indices().nth(finding.column.saturating_sub(1));
    let index = column.map_or(line.len(), |(index, _)| index);
    let at = doc.line_start(finding.line) + index;
    match finding.rule {
        "word-lint" if in_url_or_email(line, index) => None,
        "word-lint" => term_edit(&doc.text[at..], at, &finding.message),
        "markup-noise" => blank_edit(doc, settings, finding),
        "syntax-lint" => hash_edit(&doc.text[at..], at, &finding.message),
        "gfm-lint" => gfm_edit(doc, at, &finding.message, urls),
        _ => None,
    }
}

/// The byte ranges of the bare URLs of a file ([`gfm_lint::bare_urls`]), found on first use.
type Urls = OnceCell<Vec<Range<usize>>>;

/// FR-13 to FR-16: the repair of the `gfm-lint` finding with `message` at offset `at`.
fn gfm_edit(doc: &Document, at: usize, message: &str, urls: &Urls) -> Option<Edit> {
    if message != gfm_lint::BARE_URL {
        return marker_edit(&doc.text[at..], at, message);
    }
    let found = urls.get_or_init(|| gfm_lint::bare_urls(doc));
    let url = found.iter().find(|url| url.start == at)?;
    let text = &doc.text[url.clone()];
    // FR-16: these characters do not survive unchanged inside `<` and `>`.
    let safe = text.is_ascii() && !text.contains(['\\', '&', '>', '|']);
    safe.then(|| (url.clone(), format!("<{text}>")))
}

/// FR-13, FR-14: the repair of the task list marker at offset `at`, where `rest` is the
/// file from there on.
fn marker_edit(rest: &str, at: usize, message: &str) -> Option<Edit> {
    let quoted = |prefix, suffix| {
        let marker: &str = message.strip_prefix(prefix)?;
        marker.strip_suffix(suffix).filter(|m| rest.starts_with(m))
    };
    if let Some(marker) = quoted("malformed task list marker '", "'") {
        let state = ['x', 'X'].into_iter().find(|&c| marker.contains(c));
        let fixed = format!("[{}]", state.unwrap_or(' '));
        return Some((at..at + marker.len(), fixed));
    }
    let marker = quoted("task list marker '", "' not followed by a space")?;
    let end = at + marker.len();
    Some((end..end, " ".to_string()))
}

/// FR-12: whether the run of non-whitespace characters around byte `index` of `line`
/// contains `://` or `@`. The run is taken around the first character of the variant.
fn in_url_or_email(line: &str, index: usize) -> bool {
    let (before, after) = line.split_at(index);
    let start = before
        .rsplit(char::is_whitespace)
        .next()
        .map_or(0, str::len);
    let end = after.split(char::is_whitespace).next().map_or(0, str::len);
    let run = &line[index - start..index + end];
    run.contains("://") || run.contains('@')
}

/// FR-3, FR-4: replaces the variant at offset `at`, where `rest` is the file from there
/// on, when `rest` starts with exactly the variant of `'<variant>' should be '<preferred>'`.
fn term_edit(rest: &str, at: usize, message: &str) -> Option<Edit> {
    const BETWEEN: &str = "' should be '";
    let inner = message.strip_prefix('\'')?.strip_suffix('\'')?;
    // A term that itself contains BETWEEN can split in several places; the first split
    // whose variant is in the text wins.
    inner.match_indices(BETWEEN).find_map(|(index, _)| {
        let (variant, preferred) = (&inner[..index], &inner[index + BETWEEN.len()..]);
        rest.starts_with(variant)
            .then(|| (at..at + variant.len(), preferred.to_string()))
    })
}

/// FR-5: removes the last lines of the run of blank lines that starts at the finding's
/// line, so that `max_blank_lines` lines are left.
fn blank_edit(doc: &Document, settings: &Settings, finding: &Finding) -> Option<Edit> {
    let run = finding
        .message
        .strip_prefix("too many consecutive blank lines (")?
        .strip_suffix(')')?
        .parse::<usize>()
        .ok()?;
    let max = settings
        .config
        .rules
        .get("markup-noise")?
        .limit("max_blank_lines");
    let range = doc.line_start(finding.line + max)..doc.line_start(finding.line + run);
    Some((range, String::new()))
}

/// FR-6: inserts a space after the `#` characters at offset `at`, where `rest` is the
/// file from there on.
fn hash_edit(rest: &str, at: usize, message: &str) -> Option<Edit> {
    let hashes = message
        .strip_prefix('\'')?
        .strip_suffix("' not followed by a space: not a heading")?;
    let end = at + hashes.len();
    rest.starts_with(hashes)
        .then(|| (end..end, " ".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    /// `<terms>` of the acceptance criteria.
    const TERMS: &str = "[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\"]\n";

    /// Prepared settings for the configuration text `config` and the `--rule` IDs `only`.
    fn settings(config: &str, only: &[&str]) -> Settings {
        let mut settings = Settings {
            config: Config::parse(config).unwrap(),
            only: only.iter().map(|id| id.to_string()).collect(),
        };
        settings.prepare().unwrap();
        settings
    }

    /// [`fix_text`] with `config` and only the rules `only`.
    fn fixed(config: &str, only: &[&str], text: &str) -> (String, usize) {
        fix_text(text, &settings(config, only))
    }

    #[track_caller]
    fn assert_fixed(config: &str, only: &[&str], text: &str, expected: &str, fixes: usize) {
        assert_eq!(
            fixed(config, only, text),
            (expected.to_string(), fixes),
            "input {text:?}"
        );
    }

    #[track_caller]
    fn assert_unchanged(config: &str, only: &[&str], text: &str) {
        assert_fixed(config, only, text, text, 0);
    }

    #[test]
    fn fr_3_replaces_every_variant_with_the_preferred_term() {
        assert_fixed(
            TERMS,
            &["word-lint"],
            "# A\n\nUse Github and Github.\n",
            "# A\n\nUse GitHub and GitHub.\n",
            2,
        );
    }

    #[test]
    fn fr_3_column_is_counted_in_characters_not_bytes() {
        assert_fixed(
            TERMS,
            &["word-lint"],
            "日本語 Github と Github\n",
            "日本語 GitHub と GitHub\n",
            2,
        );
    }

    #[test]
    fn fr_3_preferred_term_of_another_length_keeps_later_fixes_in_place() {
        let terms = "[[terms]]\npreferred = \"JavaScript\"\nvariants = [\"JS\"]\n\n[[terms]]\npreferred = \"OK\"\nvariants = [\"okay\"]\n";
        assert_fixed(
            terms,
            &["word-lint"],
            "JS okay JS\nokay\n",
            "JavaScript OK JavaScript\nOK\n",
            4,
        );
    }

    #[test]
    fn fr_4_text_that_is_not_exactly_the_variant_is_not_fixed() {
        let terms = "[[terms]]\npreferred = \"X\"\nvariants = [\"A&B\"]\n";
        assert_unchanged(terms, &["word-lint"], "# A\n\nUse A&amp;B.\n");
    }

    #[test]
    fn fr_12_variant_inside_a_url_or_an_email_address_is_not_fixed() {
        for text in [
            "See <https://example.com/Github/x>.\n",
            "See https://example.com/Github/y\n",
            "Mail <Github@example.com>\r\n",
            "日本語 me@Github.example",
        ] {
            assert_unchanged(TERMS, &["word-lint"], text);
        }
    }

    #[test]
    fn fr_12_plain_variant_on_the_line_of_a_url_is_still_fixed() {
        assert_fixed(
            TERMS,
            &["word-lint"],
            "Github https://example.com/Github/y Github@example.com Github.\n",
            "GitHub https://example.com/Github/y Github@example.com GitHub.\n",
            2,
        );
    }

    #[test]
    fn fr_5_removes_the_last_lines_of_a_run_of_blank_lines() {
        assert_fixed(
            "",
            &["markup-noise"],
            "# A\n\n\n\n\nText.\n",
            "# A\n\n\nText.\n",
            1,
        );
    }

    #[test]
    fn fr_5_keeps_max_blank_lines_and_the_first_lines_of_the_run() {
        let config = "[rules.markup-noise]\nmax_blank_lines = 1\n";
        assert_fixed(
            config,
            &["markup-noise"],
            "# A\n\n  \n\nText.\n",
            "# A\n\nText.\n",
            1,
        );
        // The first line of the run stays, whitespace included.
        assert_fixed(config, &["markup-noise"], "a\n  \n\nb\n", "a\n  \nb\n", 1);
    }

    #[test]
    fn fr_5_each_run_is_one_fix() {
        assert_fixed(
            "",
            &["markup-noise"],
            "a\n\n\n\nb\n\n\n\n\nc\n",
            "a\n\n\nb\n\n\nc\n",
            2,
        );
    }

    #[test]
    fn fr_5_run_within_the_limit_is_not_fixed() {
        assert_unchanged("", &["markup-noise"], "a\n\n\nb\n");
    }

    #[test]
    fn fr_5_blank_lines_in_a_fenced_code_block_are_not_fixed() {
        assert_unchanged("", &["markup-noise"], "```\n\n\n\n\n```\n");
    }

    #[test]
    fn fr_6_inserts_one_space_after_the_hashes() {
        assert_fixed("", &["syntax-lint"], "# A\n\n##B\n", "# A\n\n## B\n", 1);
        assert_fixed("", &["syntax-lint"], "   #B\n", "   # B\n", 1);
    }

    #[test]
    fn fr_6_no_trailing_newline_stays_without_one() {
        assert_fixed("", &["syntax-lint"], "#Title", "# Title", 1);
    }

    #[test]
    fn fr_6_hashes_in_code_are_not_fixed() {
        assert_unchanged("", &["syntax-lint"], "```\n#Title\n```\n`#tag`\n");
    }

    #[test]
    fn fr_13_replaces_a_malformed_task_list_marker() {
        assert_fixed(
            "",
            &["gfm-lint"],
            "- [] a\n- [ X ] b\n- [ x] c\n1. [  ] d\n",
            "- [ ] a\n- [X] b\n- [x] c\n1. [ ] d\n",
            4,
        );
    }

    #[test]
    fn fr_13_line_endings_and_well_formed_markers_stay() {
        assert_fixed(
            "",
            &["gfm-lint"],
            "- [ ] a\r\n- [x ]\r\n- [X] c",
            "- [ ] a\r\n- [x]\r\n- [X] c",
            1,
        );
    }

    #[test]
    fn fr_14_inserts_one_space_after_the_task_list_marker() {
        assert_fixed(
            "",
            &["gfm-lint"],
            "- [x]done\n- [ ]todo\n- [X]完了",
            "- [x] done\n- [ ] todo\n- [X] 完了",
            3,
        );
    }

    #[test]
    fn fr_15_wraps_a_bare_url_in_angle_brackets() {
        assert_fixed(
            "",
            &["gfm-lint"],
            "See https://example.com/a. And (https://example.com/b) too.\n",
            "See <https://example.com/a>. And (<https://example.com/b>) too.\n",
            2,
        );
        assert_fixed(
            "",
            &["gfm-lint"],
            "日本語 http://example.com",
            "日本語 <http://example.com>",
            1,
        );
    }

    #[test]
    fn fr_15_the_url_ends_as_gfm_lint_fr_4_defines() {
        for (text, expected) in [
            // Trailing punctuation is not part of the URL.
            (
                "https://example.com/a?!.,:\n",
                "<https://example.com/a>?!.,:\n",
            ),
            ("*https://example.com/a*\n", "*<https://example.com/a>*\n"),
            (
                "~~https://example.com/a~~\n",
                "~~<https://example.com/a>~~\n",
            ),
            // A `)` stays while the parentheses of the URL are balanced.
            (
                "https://example.com/a_(b) x\r\n",
                "<https://example.com/a_(b)> x\r\n",
            ),
            (
                "(https://example.com/a_(b))\n",
                "(<https://example.com/a_(b)>)\n",
            ),
            // A trailing entity reference is not part of the URL.
            (
                "https://example.com/a&amp; b\n",
                "<https://example.com/a>&amp; b\n",
            ),
            // Inline markup ends the URL.
            (
                "See https://example.com/*a* here.\n",
                "See <https://example.com/>*a* here.\n",
            ),
        ] {
            assert_fixed("", &["gfm-lint"], text, expected, 1);
        }
    }

    #[test]
    fn fr_16_bare_url_with_a_non_ascii_character_is_not_fixed() {
        assert_fixed(
            "",
            &["gfm-lint"],
            "See https://example.com/あ and https://example.com/a\n",
            "See https://example.com/あ and <https://example.com/a>\n",
            1,
        );
    }

    #[test]
    fn fr_16_bare_url_with_a_character_unsafe_in_an_autolink_is_not_fixed() {
        for text in [
            "See https://example.com/a?b=1&amp;c=2 here\n",
            "See https://example.com/a\\_b here\n",
            "See https://example.com/a>b here\n",
            "| a | b |\n|---|---|\n| https://example.com/a| x |\n",
            "https://example.com/a?b=1&c=2\r\n",
            // Not a bare URL: no domain is left after the trailing removal.
            "https://a.__",
        ] {
            assert_unchanged("", &["gfm-lint"], text);
        }
    }

    #[test]
    fn fr_2_gfm_lint_findings_without_one_safe_repair_are_not_fixed() {
        // Strikethrough, HTML tag and delimiter row findings stay; the marker is fixed.
        assert_fixed(
            "",
            &["gfm-lint"],
            "- [] a ~~ b <script>\n\n| a |\n| - - |\n",
            "- [ ] a ~~ b <script>\n\n| a |\n| - - |\n",
            1,
        );
    }

    #[test]
    fn fr_2_finding_of_a_rule_that_does_not_run_is_not_fixed() {
        let text = "# A\n\nUse Github.\n\n\n\n\n##B\n";
        assert_unchanged(TERMS, &["heading-hierarchy"], text);
        let disabled = format!(
            "{TERMS}\n[rules.word-lint]\nenabled = false\n[rules.markup-noise]\nenabled = false\n[rules.syntax-lint]\nenabled = false\n"
        );
        assert_unchanged(&disabled, &[], text);
    }

    #[test]
    fn fr_2_only_the_active_fixable_rules_fix() {
        assert_fixed(
            TERMS,
            &["syntax-lint"],
            "Use Github.\n\n##B\n",
            "Use Github.\n\n## B\n",
            1,
        );
    }

    #[test]
    fn fr_7_fixes_of_several_kinds_on_one_line_come_from_one_lint() {
        assert_fixed(
            TERMS,
            &["word-lint", "syntax-lint"],
            "#Github\n",
            "# GitHub\n",
            2,
        );
    }

    #[test]
    fn fr_8_crlf_line_endings_and_a_missing_final_newline_stay() {
        assert_fixed(
            TERMS,
            &["word-lint", "markup-noise"],
            "# A\r\n\r\nUse Github.\r\n\r\n\r\n\r\n\r\nEnd",
            "# A\r\n\r\nUse GitHub.\r\n\r\n\r\nEnd",
            2,
        );
    }

    #[test]
    fn fr_8_text_without_a_fix_is_returned_unchanged() {
        let all = ["word-lint", "markup-noise", "syntax-lint"];
        for text in ["", " \n", "  ", "# A\n\nUse GitHub.\n", "# A\r\n\r\ntext"] {
            assert_unchanged(TERMS, &all, text);
        }
    }
}
