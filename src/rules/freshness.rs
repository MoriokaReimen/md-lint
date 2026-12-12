//! Rule `freshness` (spec: `specs/freshness/requirement.md`).

use std::path::Path;
use std::sync::LazyLock;

use chrono::NaiveDate;
use regex::{Captures, Regex};

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::{Document, Frontmatter, FrontmatterKind};
use crate::finding::{Finding, Severity};

/// The `freshness` rule: reports stale or future frontmatter dates, and body dates or
/// versions newer than the frontmatter says.
pub struct Freshness;

/// The top-level frontmatter keys the rule reads: the two date keys (FR-1), then `version`.
const KEYS: [&str; 3] = ["updated", "last_reviewed", "version"];

// Invariant for every `expect` below: the pattern is a literal that is valid regex syntax.
/// A whole string `YYYY-MM-DD` (FR-1, FR-3).
static DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([0-9]{4})-([0-9]{2})-([0-9]{2})$").expect("literal regex"));
/// A body date (FR-7). Only the `年月日` form allows a month or day without a leading zero.
static BODY_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"([0-9]{4})(?:-([0-9]{2})-([0-9]{2})|/([0-9]{2})/([0-9]{2})|年([0-9]{1,2})月([0-9]{1,2})日)",
    )
    .expect("literal regex")
});
/// A whole version `N.N` or `N.N.N` (FR-8).
static VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]+\.[0-9]+(\.[0-9]+)?$").expect("literal regex"));
/// A body version with its prefix (FR-8). The prefix is matched as written (case-sensitive).
static BODY_VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:v|version |バージョン)([0-9]+\.[0-9]+(?:\.[0-9]+)?)").expect("literal regex")
});

impl Rule for Freshness {
    fn id(&self) -> &'static str {
        "freshness"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[OptionSpec {
            name: "max_age_days",
            kind: OptionKind::Integer,
            default: "365",
        }]
    }

    fn prepare(&self, config: &mut RuleConfig, _config_dir: &Path) -> Result<(), String> {
        let env = std::env::var("MD_LINT_TODAY").ok();
        config.set_data(resolve_today(
            env.as_deref(),
            chrono::Utc::now().date_naive(),
        ));
        Ok(())
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let fields = doc.frontmatter.as_ref().and_then(read_fields);
        let (Some(fields), Some(&today)) = (fields, config.data::<NaiveDate>()) else {
            return Vec::new();
        };
        let mut findings = Vec::new();
        for field in fields.iter().filter(|field| field.key != "version") {
            findings.extend(date_finding(doc, field, today));
        }
        findings.extend(stale_finding(
            doc,
            &fields,
            today,
            config.integer("max_age_days"),
        ));
        let updated = fields.iter().find(|field| field.key == "updated");
        if let Some(updated) = updated.and_then(|field| field.date) {
            body_dates(doc, updated, &mut findings);
        }
        let version = fields.iter().find(|field| field.key == "version");
        if let Some(version) = version.filter(|field| VERSION.is_match(&field.text)) {
            body_versions(doc, &version.text, &mut findings);
        }
        findings
    }
}

/// Resolves "today" (FR-3): the `YYYY-MM-DD` date in `env` (the value of `MD_LINT_TODAY`,
/// `None` when unset), otherwise `utc_today`. A value that is not such a date is ignored.
fn resolve_today(env: Option<&str>, utc_today: NaiveDate) -> NaiveDate {
    env.and_then(parse_ymd).unwrap_or(utc_today)
}

/// The value of one of [`KEYS`] in the frontmatter.
struct Field {
    key: &'static str,
    /// 1-based line of the key in the file.
    line: usize,
    /// The value as text: a string's content, any other value as its format writes it.
    text: String,
    /// The calendar date the value names (FR-1), `None` when it is not a valid date.
    date: Option<NaiveDate>,
}

/// One of [`KEYS`] with its value as text and its date (FR-1).
type Value = (&'static str, (String, Option<NaiveDate>));

/// The [`KEYS`] present in closed frontmatter that parses as a mapping, else `None`.
fn read_fields(frontmatter: &Frontmatter) -> Option<Vec<Field>> {
    if !frontmatter.closed {
        return None;
    }
    let values = match frontmatter.kind {
        FrontmatterKind::Yaml => yaml_values(&frontmatter.text),
        FrontmatterKind::Toml => toml_values(&frontmatter.text),
    }?;
    let field = |(key, (text, date))| Field {
        key,
        line: key_line(frontmatter, key),
        text,
        date,
    };
    Some(values.into_iter().map(field).collect())
}

/// The [`KEYS`] of YAML frontmatter, `None` when it is not a mapping.
fn yaml_values(text: &str) -> Option<Vec<Value>> {
    let map: serde_yaml_ng::Mapping = serde_yaml_ng::from_str(text).ok()?;
    let value = |&key| Some((key, yaml_value(map.get(key)?)));
    Some(KEYS.iter().filter_map(value).collect())
}

/// The [`KEYS`] of TOML frontmatter, `None` when it does not parse.
fn toml_values(text: &str) -> Option<Vec<Value>> {
    let table: toml::Table = text.parse().ok()?;
    let value = |&key| Some((key, toml_value(table.get(key)?)));
    Some(KEYS.iter().filter_map(value).collect())
}

/// The text and date (FR-1) of a YAML value. YAML has no date type: a plain date is a string.
fn yaml_value(value: &serde_yaml_ng::Value) -> (String, Option<NaiveDate>) {
    match value {
        serde_yaml_ng::Value::String(text) => (text.clone(), parse_date(text)),
        // shortcut: a number is shown as the parser normalizes it (`1.10` becomes `1.1`);
        // read the raw line instead if unquoted YAML versions must keep trailing zeros.
        other => {
            let text = serde_yaml_ng::to_string(other).unwrap_or_default();
            (text.trim().to_string(), None)
        }
    }
}

/// The text and date (FR-1) of a TOML value.
fn toml_value(value: &toml::Value) -> (String, Option<NaiveDate>) {
    match value {
        toml::Value::String(text) => (text.clone(), parse_date(text)),
        toml::Value::Datetime(datetime) => {
            let date = datetime.date.and_then(|date| {
                NaiveDate::from_ymd_opt(date.year.into(), date.month.into(), date.day.into())
            });
            (datetime.to_string(), date)
        }
        other => (other.to_string(), None),
    }
}

/// The 1-based file line of top-level `key` in the frontmatter (whose text starts on
/// line 2): the first line that starts with the key and a `:` or `=`. A TOML key may be
/// indented; a YAML key may not, because YAML indentation means nesting.
fn key_line(frontmatter: &Frontmatter, key: &str) -> usize {
    let toml = frontmatter.kind == FrontmatterKind::Toml;
    let is_key = |line: &str| {
        let line = if toml { line.trim_start() } else { line };
        let rest = line.trim_start_matches(['"', '\'']).strip_prefix(key);
        rest.is_some_and(|rest| {
            rest.trim_start_matches(['"', '\'', ' ', '\t'])
                .starts_with([':', '='])
        })
    };
    // A key written another way (e.g. inside a flow mapping) falls back to the first line.
    frontmatter.text.lines().position(is_key).unwrap_or(0) + 2
}

/// The date of a string `YYYY-MM-DD` or RFC 3339 date-time (FR-1).
fn parse_date(text: &str) -> Option<NaiveDate> {
    // Most literal reading of "the calendar date it names": the date as written, in the
    // value's own offset, not converted to UTC.
    let date_time = || chrono::DateTime::parse_from_rfc3339(text).ok();
    parse_ymd(text).or_else(|| date_time().map(|date_time| date_time.date_naive()))
}

/// The real calendar date of a whole string `YYYY-MM-DD`.
fn parse_ymd(text: &str) -> Option<NaiveDate> {
    let captures = DATE.captures(text)?;
    ymd(&captures, 2, 3)
}

/// The real calendar date of year group 1 and the given month and day groups.
fn ymd(captures: &Captures, month: usize, day: usize) -> Option<NaiveDate> {
    let number = |group| captures.get(group)?.as_str().parse::<u32>().ok();
    NaiveDate::from_ymd_opt(number(1)?.try_into().ok()?, number(month)?, number(day)?)
}

/// The finding of one date key on its own: invalid (FR-2) or in the future (FR-6).
fn date_finding(doc: &Document, field: &Field, today: NaiveDate) -> Option<Finding> {
    let key = field.key;
    let message = match field.date {
        // Contract C-13 (one finding, one line): each control character of the value,
        // line breaks included, is shown as a space.
        None => format!(
            "invalid date in '{key}': '{}'",
            field.text.replace(char::is_control, " ")
        ),
        Some(date) if date > today => format!("'{key}' is in the future ({date})"),
        Some(_) => return None,
    };
    Some(doc.finding(field.line, 1, Severity::Warning, message))
}

/// The FR-4 finding: the later valid date key is more than `max_age` days before `today`.
fn stale_finding(
    doc: &Document,
    fields: &[Field],
    today: NaiveDate,
    max_age: i64,
) -> Option<Finding> {
    // `fields` is in `KEYS` order and `max_by_key` keeps the last maximum, so the reversed
    // scan reports `updated` when both keys name the same date.
    let dated = fields
        .iter()
        .rev()
        .filter_map(|field| Some((field, field.date?)));
    let (field, date) = dated.max_by_key(|&(_, date)| date)?;
    let days = (today - date).num_days();
    let message = format!(
        "document not updated for {days} days ({}: {date})",
        field.key
    );
    (days > max_age).then(|| doc.finding(field.line, 1, Severity::Warning, message))
}

/// Whether the date match `range` of `text` is not cut out of a longer number: no ASCII
/// digit directly before it, nor after it unless it ends with `日`, which ends the date.
fn stands_alone(text: &str, range: std::ops::Range<usize>) -> bool {
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let closed = text[..range.end].ends_with('日');
    !digit(text[..range.start].chars().next_back())
        && (closed || !digit(text[range.end..].chars().next()))
}

/// Adds the FR-7 findings: prose dates later than `updated`.
fn body_dates(doc: &Document, updated: NaiveDate, findings: &mut Vec<Finding>) {
    for block in &doc.prose {
        for captures in BODY_DATE.captures_iter(&block.text) {
            let Some(whole) = captures.get(0) else {
                continue;
            };
            let date = [(2, 3), (4, 5), (6, 7)]
                .into_iter()
                .find_map(|(month, day)| ymd(&captures, month, day));
            if date.is_some_and(|date| date > updated) && stands_alone(&block.text, whole.range()) {
                let message = format!(
                    "body date {} is newer than 'updated' ({updated})",
                    whole.as_str()
                );
                findings.push(doc.finding_at(
                    block.offset(whole.start()),
                    Severity::Warning,
                    message,
                ));
            }
        }
    }
}

/// The components of a version as integers, padded to three (FR-8: a missing one is 0).
fn components(version: &str) -> Vec<u64> {
    // A component too large for `u64` compares as the largest value.
    let mut parts: Vec<u64> = version
        .split('.')
        .map(|part| part.parse().unwrap_or(u64::MAX))
        .collect();
    parts.resize(3, 0);
    parts
}

/// Adds the FR-8 findings: prefixed prose versions greater than the frontmatter `version`.
fn body_versions(doc: &Document, version: &str, findings: &mut Vec<Finding>) {
    let limit = components(version);
    for block in &doc.prose {
        for captures in BODY_VERSION.captures_iter(&block.text) {
            let (Some(whole), Some(body)) = (captures.get(0), captures.get(1)) else {
                continue;
            };
            let before = block.text[..whole.start()].chars().next_back();
            if before.is_some_and(|c| c.is_ascii_alphabetic()) || components(body.as_str()) <= limit
            {
                continue;
            }
            let message = format!(
                "body version {} is newer than frontmatter version {version}",
                body.as_str()
            );
            findings.push(doc.finding_at(block.offset(whole.start()), Severity::Warning, message));
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::config::RuleConfig;
    use crate::document::Document;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    /// Findings of `markdown` as sorted `(line, column, message)`, with the given
    /// `max_age_days` and today = 2026-12-12 (the date `prepare` would store).
    fn check_with(markdown: &str, max_age_days: i64) -> Vec<(usize, usize, String)> {
        let mut config = RuleConfig::defaults(&Freshness);
        config
            .values
            .insert("max_age_days".into(), toml::Value::Integer(max_age_days));
        config.set_data(date(2026, 12, 12));
        let doc = Document::new(0, "a.md", markdown);
        let findings = Freshness.check(&doc, &config);
        assert!(findings.iter().all(|f| f.severity.as_str() == "warning"));
        let mut found: Vec<_> = findings
            .into_iter()
            .map(|f| (f.line, f.column, f.message))
            .collect();
        found.sort();
        found
    }

    fn check(markdown: &str) -> Vec<(usize, usize, String)> {
        check_with(markdown, 365)
    }

    fn one(line: usize, column: usize, message: &str) -> Vec<(usize, usize, String)> {
        vec![(line, column, message.to_string())]
    }

    const STALE: &str = "document not updated for 710 days (updated: 2025-01-01)";

    #[test]
    fn fr_3_resolve_today_prefers_a_valid_env_date() {
        let utc = date(2026, 12, 12);
        assert_eq!(resolve_today(Some("2027-06-03"), utc), date(2027, 6, 3));
        assert_eq!(resolve_today(None, utc), utc);
        assert_eq!(resolve_today(Some(""), utc), utc);
        assert_eq!(resolve_today(Some("tomorrow"), utc), utc);
        assert_eq!(resolve_today(Some("2027-02-30"), utc), utc);
    }

    #[test]
    fn fr_5_max_age_days_defaults_to_365() {
        assert_eq!(
            RuleConfig::defaults(&Freshness).integer("max_age_days"),
            365
        );
    }

    #[test]
    fn fr_1_yaml_date_forms() {
        for value in ["2025-01-01", "\"2025-01-01\"", "\"2025-01-01T10:00:00Z\""] {
            let markdown = format!("---\nupdated: {value}\n---\n");
            assert_eq!(check(&markdown), one(2, 1, STALE), "{value}");
        }
    }

    #[test]
    fn fr_1_toml_date_forms() {
        for value in [
            "2025-01-01",
            "\"2025-01-01\"",
            "2025-01-01T10:00:00",
            "2025-01-01T10:00:00Z",
            "\"2025-01-01T10:00:00+09:00\"",
        ] {
            let markdown = format!("+++\ntitle = \"a\"\nupdated = {value}\n+++\n");
            assert_eq!(check(&markdown), one(3, 1, STALE), "{value}");
        }
    }

    #[test]
    fn fr_1_date_time_names_its_written_date() {
        // Most literal reading of "the calendar date it names": the date as written, not
        // converted to UTC (23:30-05:00 is the next day in UTC, which would be the future).
        let markdown =
            "---\nupdated: \"2026-12-12T23:30:00-05:00\"\nlast_reviewed: 2027-01-01\n---\n";
        assert_eq!(
            check(markdown),
            one(3, 1, "'last_reviewed' is in the future (2027-01-01)")
        );
    }

    #[test]
    fn fr_1_only_top_level_keys_count() {
        let markdown = "---\nmeta:\n  updated: nonsense\nupdated: 2025-01-01\n---\n";
        assert_eq!(check(markdown), one(4, 1, STALE));
    }

    #[test]
    fn fr_1_crlf_line_endings() {
        assert_eq!(
            check("---\r\ntitle: a\r\nupdated: 2025-01-01\r\n---\r\n"),
            one(3, 1, STALE)
        );
    }

    #[test]
    fn fr_1_no_trailing_newline() {
        assert_eq!(check("---\nupdated: 2025-01-01\n---"), one(2, 1, STALE));
    }

    #[test]
    fn summary_no_or_unusable_frontmatter_gives_no_finding() {
        for markdown in [
            "",
            " \n\t\n",
            "Updated 2020-01-01. See v9.9.\n",
            // Does not start on line 1 (contract C-29).
            "\n---\nupdated: 2020-01-01\n---\n",
            // Never closed (contract C-29).
            "---\nupdated: 2020-01-01\nversion: 1.0\n\nSee v9.9 of 2026-01-01.\n",
            // Does not parse.
            "---\nupdated: 2020-01-01\nversion: 1.0\nbad: [\n---\nSee v9.9 of 2026-01-01.\n",
            "+++\nupdated = 2020-01-01\nbad = \n+++\nSee v9.9.\n",
            // No date key and no version.
            "---\ntitle: a\n---\nSee v9.9 of 2026-01-01.\n",
        ] {
            assert_eq!(check(markdown), vec![], "{markdown:?}");
        }
    }

    #[test]
    fn fr_2_invalid_values() {
        assert_eq!(
            check("---\nupdated: 2025-13-01\n---\n"),
            one(2, 1, "invalid date in 'updated': '2025-13-01'")
        );
        assert_eq!(
            check("+++\nlast_reviewed = 5\n+++\n"),
            one(2, 1, "invalid date in 'last_reviewed': '5'")
        );
    }

    #[test]
    fn fr_2_invalid_key_does_not_hide_the_valid_one() {
        assert_eq!(
            check("---\nupdated: yesterday\nlast_reviewed: 2025-06-01\n---\n"),
            vec![
                (2, 1, "invalid date in 'updated': 'yesterday'".to_string()),
                (
                    3,
                    1,
                    "document not updated for 559 days (last_reviewed: 2025-06-01)".to_string()
                ),
            ]
        );
    }

    #[test]
    fn fr_4_limit_is_exclusive() {
        // 2025-12-12 is exactly 365 days before today: not "more than".
        assert_eq!(check("---\nupdated: 2025-12-12\n---\n"), vec![]);
        assert_eq!(
            check("---\nupdated: 2025-12-11\n---\n"),
            one(
                2,
                1,
                "document not updated for 366 days (updated: 2025-12-11)"
            )
        );
    }

    #[test]
    fn fr_4_later_key_wins_whatever_the_order() {
        assert_eq!(
            check("---\nlast_reviewed: 2025-01-01\nupdated: 2024-01-01\n---\n"),
            one(
                2,
                1,
                "document not updated for 710 days (last_reviewed: 2025-01-01)"
            )
        );
    }

    #[test]
    fn fr_5_configured_limit() {
        assert_eq!(
            check_with("---\nupdated: 2026-11-01\n---\n", 30),
            one(
                2,
                1,
                "document not updated for 41 days (updated: 2026-11-01)"
            )
        );
        assert_eq!(check_with("---\nupdated: 2025-01-01\n---\n", 710), vec![]);
    }

    #[test]
    fn fr_6_today_is_not_the_future() {
        assert_eq!(
            check("---\nupdated: 2026-12-12\nlast_reviewed: 2026-12-13\n---\n"),
            one(3, 1, "'last_reviewed' is in the future (2026-12-13)")
        );
    }

    #[test]
    fn fr_6_future_key_is_the_later_one_so_nothing_is_stale() {
        assert_eq!(
            check("+++\nupdated = 2027-01-01\nlast_reviewed = 2020-01-01\n+++\n"),
            one(2, 1, "'updated' is in the future (2027-01-01)")
        );
    }

    #[test]
    fn fr_7_body_date_forms_and_positions() {
        let markdown = "---\nupdated: 2026-01-01\n---\n# 2026/02/03\n\nfoo\nbar 2026年03月05日 and 2026-01-01, 2025年12月31日.\n\n- on 2026-1-5 or 2026-01-05\n";
        assert_eq!(
            check(markdown),
            vec![
                (
                    4,
                    3,
                    "body date 2026/02/03 is newer than 'updated' (2026-01-01)".to_string()
                ),
                (
                    7,
                    5,
                    "body date 2026年03月05日 is newer than 'updated' (2026-01-01)".to_string()
                ),
                (
                    9,
                    18,
                    "body date 2026-01-05 is newer than 'updated' (2026-01-01)".to_string()
                ),
            ]
        );
    }

    #[test]
    fn fr_7_unreal_dates_and_code_are_skipped() {
        let markdown = "---\nupdated: 2026-01-01\n---\n2026-02-30, 2026/13/01, 2026年2月30日, `2026-05-01` but 2026-02-28.\n\n```\n2026-05-01\n```\n\n    2026-05-01\n";
        assert_eq!(
            check(markdown),
            one(
                4,
                54,
                "body date 2026-02-28 is newer than 'updated' (2026-01-01)"
            )
        );
    }

    #[test]
    fn fr_7_compares_with_updated_only() {
        // No `updated`, or an invalid one: there is no date to compare with.
        assert_eq!(
            check("---\nlast_reviewed: 2026-06-01\n---\nOn 2026-11-01.\n"),
            vec![]
        );
        assert_eq!(
            check("---\nupdated: soon\n---\nOn 2026-11-01.\n"),
            one(2, 1, "invalid date in 'updated': 'soon'")
        );
        // `last_reviewed` is later, but FR-7 names `updated`.
        assert_eq!(
            check("---\nupdated: 2026-06-01\nlast_reviewed: 2026-12-01\n---\nOn 2026-11-01.\n"),
            one(
                5,
                4,
                "body date 2026-11-01 is newer than 'updated' (2026-06-01)"
            )
        );
    }

    #[test]
    fn fr_8_integer_comparison_and_prefix_rule() {
        let markdown = "---\nversion: \"1.9\"\n---\nUse v1.10 or rev2.0 and v1.9.0, version 1.9.1.\n\nsubversion 2.0, `v9.9`, 3.0\n";
        assert_eq!(
            check(markdown),
            vec![
                (
                    4,
                    5,
                    "body version 1.10 is newer than frontmatter version 1.9".to_string()
                ),
                (
                    4,
                    33,
                    "body version 1.9.1 is newer than frontmatter version 1.9".to_string()
                ),
            ]
        );
    }

    #[test]
    fn fr_8_number_version_and_japanese_prefix() {
        assert_eq!(
            check("---\nversion: 1.2\n---\nv1.2.0 と バージョン1.2.1\n"),
            one(
                4,
                10,
                "body version 1.2.1 is newer than frontmatter version 1.2"
            )
        );
    }

    #[test]
    fn fr_8_toml_version() {
        assert_eq!(
            check("+++\nversion = \"2.0.0\"\n+++\nv2.0.1\n"),
            one(
                4,
                1,
                "body version 2.0.1 is newer than frontmatter version 2.0.0"
            )
        );
    }

    #[test]
    fn fr_8_frontmatter_version_of_another_form_is_ignored() {
        for version in ["3", "abc", "\"1.2.3.4\"", "[1, 2]"] {
            let markdown = format!("---\nupdated: 2025-01-01\nversion: {version}\n---\nv9.9\n");
            assert_eq!(check(&markdown), one(2, 1, STALE), "{version}");
        }
    }

    #[test]
    fn fr_7_japanese_date_followed_by_a_digit() {
        let markdown = "---\nupdated: 2026-01-01\n---\n2026年3月5日10時に公開。2026年3月6日に公開。12026-05-011\n";
        assert_eq!(
            check(markdown),
            vec![
                (
                    4,
                    1,
                    "body date 2026年3月5日 is newer than 'updated' (2026-01-01)".to_string()
                ),
                (
                    4,
                    17,
                    "body date 2026年3月6日 is newer than 'updated' (2026-01-01)".to_string()
                ),
            ]
        );
    }

    #[test]
    fn fr_2_multi_line_value_is_shown_on_one_line() {
        for markdown in [
            "---\nupdated: [1, 2]\n---\n",
            "---\nupdated: |\n  a\n  b\n---\n",
            "+++\nupdated = \"\"\"\na\nb\"\"\"\n+++\n",
        ] {
            let found = check(markdown);
            assert_eq!(found.len(), 1, "{markdown:?}");
            let (line, column, message) = &found[0];
            assert_eq!((*line, *column), (2, 1), "{markdown:?}");
            assert!(message.starts_with("invalid date in 'updated': '"));
            assert!(!message.contains(char::is_control), "{message:?}");
        }
        assert_eq!(
            check("---\nupdated: |\n  a\n  b\n---\n"),
            one(2, 1, "invalid date in 'updated': 'a b '")
        );
    }

    #[test]
    fn fr_1_indented_toml_key_line() {
        assert_eq!(
            check("+++\ntitle = \"a\"\n  updated = 2025-01-01\n+++\n"),
            one(3, 1, STALE)
        );
    }
}
