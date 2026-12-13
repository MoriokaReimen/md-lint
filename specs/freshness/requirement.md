---
type: Requirement
title: Freshness and metadata consistency
description: Report documents whose updated or last_reviewed date is too old or in the future, and body dates or versions newer than the frontmatter says.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Freshness and metadata consistency

## Summary
Rule `freshness`.
Stale documents and metadata that contradicts the body mislead readers and retrieval ranking.
This rule reads frontmatter (contract C-29) and compares its dates and version with today and with the body.
A file without frontmatter, or whose frontmatter does not parse, gets no finding from this rule.
Every finding has severity `warning`.

## Functional Requirements
- FR-1: The date keys are the top-level frontmatter keys `updated` and `last_reviewed`. A date key's value is valid when it is a YAML or TOML date, a TOML date-time, or a string `YYYY-MM-DD` or RFC 3339 date-time. Its date is the calendar date it names.
- FR-2: A date key with an invalid value is reported as `invalid date in '<key>': '<value>'` at the key's line, column 1.
- FR-3: Today is the current UTC date. When the environment variable `MD_LINT_TODAY` holds a `YYYY-MM-DD` date, today is that date.
- FR-4: When the later of the valid date keys is more than `max_age_days` days before today, it is reported as `document not updated for <days> days (<key>: <YYYY-MM-DD>)` at that key's line, column 1.
- FR-5: Option `max_age_days` (integer, default `365`) sets the FR-4 limit.
- FR-6: A valid date key whose date is after today is reported as `'<key>' is in the future (<YYYY-MM-DD>)` at the key's line, column 1.
- FR-7: A body date is prose text of the form `YYYY-MM-DD`, `YYYY/MM/DD` or `YYYY年M月D日` (month and day with or without a leading zero) that names a real calendar date. Each body date later than the date of `updated` is reported as `body date <date as written> is newer than 'updated' (<YYYY-MM-DD>)` at its first character.
- FR-8: When the top-level frontmatter key `version` holds a version `N.N` or `N.N.N` (string or number), each body version greater than it is reported as `body version <body version> is newer than frontmatter version <frontmatter version>` at the first character of its prefix.
  - A body version is a version `N.N` or `N.N.N` in prose directly preceded by the prefix `v`, `version ` or `バージョン`, the prefix not preceded by an ASCII letter.
  - Versions are compared component by component as integers; a missing component is 0.

## Acceptance Criteria
All criteria run with `MD_LINT_TODAY=2026-12-12` unless they say otherwise.
- AC-1 (FR-1, FR-4): Given `a.md` = `"---\ntitle: a\nupdated: 2025-01-01\n---\n"`, when `md-lint --rule freshness a.md`, then stdout is `a.md:3:1: warning: document not updated for 710 days (updated: 2025-01-01) [freshness]` and exit code is 0.
- AC-2 (FR-4): Given `a.md` = `"---\nupdated: 2026-06-01\n---\n"`, when `md-lint --rule freshness a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-1, FR-4): Given `a.md` = `"---\nupdated: 2024-01-01\nlast_reviewed: \"2026-11-01\"\n---\n"`, when `md-lint --rule freshness a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-4): Given `a.md` = `"---\nupdated: 2024-01-01\nlast_reviewed: 2025-06-01\n---\n"`, when `md-lint --rule freshness a.md`, then stdout is `a.md:3:1: warning: document not updated for 559 days (last_reviewed: 2025-06-01) [freshness]` and exit code is 0.
- AC-5 (FR-5): Given `.md-lint.toml` = `"[rules.freshness]\nmax_age_days = 30\n"` and `a.md` = `"---\nupdated: 2026-11-01\n---\n"`, when `md-lint --rule freshness a.md`, then stdout is `a.md:2:1: warning: document not updated for 41 days (updated: 2026-11-01) [freshness]` and exit code is 0.
- AC-6 (FR-2): Given `a.md` = `"---\nupdated: yesterday\n---\n"`, when `md-lint --rule freshness a.md`, then stdout is `a.md:2:1: warning: invalid date in 'updated': 'yesterday' [freshness]` and exit code is 0.
- AC-7 (FR-6): Given `a.md` = `"---\nupdated: 2027-01-01\n---\n"`, when `md-lint --rule freshness a.md`, then stdout is `a.md:2:1: warning: 'updated' is in the future (2027-01-01) [freshness]` and exit code is 0.
- AC-8 (FR-1): Given `a.md` = `"+++\nupdated = 2026-12-01T10:00:00Z\n+++\n"`, when `md-lint --rule freshness a.md`, then stdout is empty and exit code is 0.
- AC-9 (FR-3): Given `a.md` = `"---\nupdated: 2026-06-01\n---\n"`, when `MD_LINT_TODAY=2027-06-03 md-lint --rule freshness a.md`, then stdout is `a.md:2:1: warning: document not updated for 367 days (updated: 2026-06-01) [freshness]` and exit code is 0.
- AC-10 (FR-7): Given `a.md` = `"---\nupdated: 2026-01-01\n---\nReleased on 2026-05-01. Also 2025/12/31 and 2026年3月5日.\n"`, when `md-lint --rule freshness a.md`, then stdout is
  ```text
  a.md:4:13: warning: body date 2026-05-01 is newer than 'updated' (2026-01-01) [freshness]
  a.md:4:45: warning: body date 2026年3月5日 is newer than 'updated' (2026-01-01) [freshness]
  ```
  and exit code is 0.
- AC-11 (FR-8): Given `a.md` = `"---\nversion: 1.2.0\n---\nSince v1.0, see version 1.3 and バージョン1.2.0.\n"`, when `md-lint --rule freshness a.md`, then stdout is `a.md:4:17: warning: body version 1.3 is newer than frontmatter version 1.2.0 [freshness]` and exit code is 0.
- AC-12 (FR-1): Given `a.md` = `"Updated 2020-01-01. See v9.9.\n"`, when `md-lint --rule freshness a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Reading dates from git history or file modification times.
- Date formats other than those in FR-1 and FR-7.
- Frontmatter syntax errors (rule `frontmatter`).
