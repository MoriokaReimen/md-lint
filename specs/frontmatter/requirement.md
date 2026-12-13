---
type: Requirement
title: Frontmatter
description: Report frontmatter with YAML or TOML syntax errors and frontmatter that lacks required metadata keys.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Frontmatter

## Summary
Rule `frontmatter`.
RAG pipelines and document managers read metadata from frontmatter; a syntax error or a missing key silently drops it.
This rule reads frontmatter as defined in contract C-29.
Every finding has severity `error` and is placed at line 1, column 1.

## Functional Requirements
- FR-1: YAML frontmatter that does not parse as YAML 1.2 is reported as `invalid YAML frontmatter`. A mapping with a duplicate key does not parse.
- FR-2: TOML frontmatter that does not parse as TOML is reported as `invalid TOML frontmatter`.
- FR-3: A file whose line 1 is exactly `---` or `+++` with no later line that is exactly the same delimiter is reported as `unclosed frontmatter`.
- FR-4: YAML frontmatter that parses to something other than a mapping is reported as `frontmatter is not a mapping`. Empty frontmatter is an empty mapping.
- FR-5: Option `required_keys` (array of strings, default `[]`) lists top-level keys every frontmatter must have.
- FR-6: Each key in `required_keys` that the frontmatter mapping lacks is reported as `missing frontmatter key '<key>'`.
- FR-7: A file with no frontmatter is reported as `missing frontmatter` when `required_keys` is not empty, and is not reported otherwise.
- FR-8: FR-6 is not checked when FR-1, FR-2, FR-3 or FR-4 reported the file.

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = `"---\ntitle: [a\n---\n# A\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: invalid YAML frontmatter [frontmatter]` and exit code is 1.
- AC-2 (FR-1): Given `a.md` = `"---\ntitle: a\ntitle: b\n---\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: invalid YAML frontmatter [frontmatter]` and exit code is 1.
- AC-3 (FR-2): Given `a.md` = `"+++\ntitle = \n+++\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: invalid TOML frontmatter [frontmatter]` and exit code is 1.
- AC-4 (FR-3): Given `a.md` = `"---\ntitle: a\n# A\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: unclosed frontmatter [frontmatter]` and exit code is 1.
- AC-5 (FR-4): Given `a.md` = `"---\n- a\n- b\n---\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: frontmatter is not a mapping [frontmatter]` and exit code is 1.
- AC-6 (FR-1, FR-7): Given `a.md` = `"---\ntitle: a\n---\n# A\n"` and `b.md` = `"# B\n"`, when `md-lint --rule frontmatter a.md b.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-5, FR-6): Given `.md-lint.toml` = `"[rules.frontmatter]\nrequired_keys = [\"title\", \"tags\", \"updated\"]\n"` and `a.md` = `"---\ntitle: a\n---\n"`, when `md-lint --rule frontmatter a.md`, then stdout is
  ```text
  a.md:1:1: error: missing frontmatter key 'tags' [frontmatter]
  a.md:1:1: error: missing frontmatter key 'updated' [frontmatter]
  ```
  and exit code is 1.
- AC-8 (FR-6): Given the `.md-lint.toml` of AC-7 and `a.md` = `"+++\ntitle = \"a\"\ntags = []\nupdated = 2026-01-01\n+++\n"`, when `md-lint --rule frontmatter a.md`, then stdout is empty and exit code is 0.
- AC-9 (FR-4, FR-6): Given `.md-lint.toml` = `"[rules.frontmatter]\nrequired_keys = [\"title\"]\n"` and `a.md` = `"---\n---\n# A\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: missing frontmatter key 'title' [frontmatter]` and exit code is 1.
- AC-10 (FR-7): Given the `.md-lint.toml` of AC-9 and `a.md` = `"# A\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: missing frontmatter [frontmatter]` and exit code is 1.
- AC-11 (FR-8): Given the `.md-lint.toml` of AC-9 and `a.md` = `"---\ntitle: [a\n---\n"`, when `md-lint --rule frontmatter a.md`, then stdout is `a.md:1:1: error: invalid YAML frontmatter [frontmatter]` and exit code is 1.

## Out of Scope
- Checking value types or formats of keys (dates are checked by rule `freshness`).
- Frontmatter that does not start on line 1, and JSON frontmatter.
- Nested required keys.
