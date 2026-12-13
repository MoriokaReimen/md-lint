//! Integration tests for spec `freshness` (`specs/freshness/requirement.md`).

mod common;

use common::{Run, Sandbox, out};

/// Writes `a.md`, then runs `md-lint --rule freshness a.md` with `MD_LINT_TODAY=today`.
fn lint_on(sandbox: &Sandbox, markdown: &str, today: &str) -> Run {
    sandbox.write("a.md", markdown);
    sandbox.run_env(
        &["--rule", "freshness", "a.md"],
        &[("MD_LINT_TODAY", today)],
    )
}

/// [`lint_on`] with the date every criterion uses unless it says otherwise.
fn lint(name: &str, markdown: &str) -> Run {
    lint_on(&Sandbox::new(name), markdown, "2026-12-12")
}

#[test]
fn ac_1_reports_document_not_updated() {
    assert_eq!(
        lint(
            "freshness_ac_1",
            "---\ntitle: a\nupdated: 2025-01-01\n---\n"
        ),
        out(
            "a.md:3:1: warning: document not updated for 710 days (updated: 2025-01-01) [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_2_recent_update_is_silent() {
    assert_eq!(
        lint("freshness_ac_2", "---\nupdated: 2026-06-01\n---\n"),
        out("", 0)
    );
}

#[test]
fn ac_3_recent_last_reviewed_string_keeps_old_update_fresh() {
    assert_eq!(
        lint(
            "freshness_ac_3",
            "---\nupdated: 2024-01-01\nlast_reviewed: \"2026-11-01\"\n---\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_4_reports_the_later_date_key() {
    assert_eq!(
        lint(
            "freshness_ac_4",
            "---\nupdated: 2024-01-01\nlast_reviewed: 2025-06-01\n---\n"
        ),
        out(
            "a.md:3:1: warning: document not updated for 559 days (last_reviewed: 2025-06-01) [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_5_max_age_days_sets_the_limit() {
    let sandbox = Sandbox::new("freshness_ac_5");
    sandbox.write(".md-lint.toml", "[rules.freshness]\nmax_age_days = 30\n");
    assert_eq!(
        lint_on(&sandbox, "---\nupdated: 2026-11-01\n---\n", "2026-12-12"),
        out(
            "a.md:2:1: warning: document not updated for 41 days (updated: 2026-11-01) [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_6_reports_invalid_date() {
    assert_eq!(
        lint("freshness_ac_6", "---\nupdated: yesterday\n---\n"),
        out(
            "a.md:2:1: warning: invalid date in 'updated': 'yesterday' [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_7_reports_future_date() {
    assert_eq!(
        lint("freshness_ac_7", "---\nupdated: 2027-01-01\n---\n"),
        out(
            "a.md:2:1: warning: 'updated' is in the future (2027-01-01) [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_8_toml_date_time_is_valid() {
    assert_eq!(
        lint(
            "freshness_ac_8",
            "+++\nupdated = 2026-12-01T10:00:00Z\n+++\n"
        ),
        out("", 0)
    );
}

#[test]
fn ac_9_md_lint_today_overrides_today() {
    assert_eq!(
        lint_on(
            &Sandbox::new("freshness_ac_9"),
            "---\nupdated: 2026-06-01\n---\n",
            "2027-06-03"
        ),
        out(
            "a.md:2:1: warning: document not updated for 367 days (updated: 2026-06-01) [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_10_reports_body_dates_newer_than_updated() {
    assert_eq!(
        lint(
            "freshness_ac_10",
            "---\nupdated: 2026-01-01\n---\nReleased on 2026-05-01. Also 2025/12/31 and 2026年3月5日.\n"
        ),
        out(
            "a.md:4:13: warning: body date 2026-05-01 is newer than 'updated' (2026-01-01) [freshness]\n\
             a.md:4:45: warning: body date 2026年3月5日 is newer than 'updated' (2026-01-01) [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_11_reports_body_version_newer_than_frontmatter() {
    assert_eq!(
        lint(
            "freshness_ac_11",
            "---\nversion: 1.2.0\n---\nSince v1.0, see version 1.3 and バージョン1.2.0.\n"
        ),
        out(
            "a.md:4:17: warning: body version 1.3 is newer than frontmatter version 1.2.0 [freshness]\n",
            0
        )
    );
}

#[test]
fn ac_12_no_frontmatter_is_silent() {
    assert_eq!(
        lint("freshness_ac_12", "Updated 2020-01-01. See v9.9.\n"),
        out("", 0)
    );
}
