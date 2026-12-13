---
type: Requirement
title: Heading and content alignment
description: Report headings with no content and top-level sections of long prose with no subheadings.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Heading and content alignment

## Summary
Rule `heading-content-alignment`.
A heading with nothing under it makes an empty chunk, and a top-level section of long prose with no subheadings gives a chunker no place to split.
This rule reports both.
Every finding has severity `warning` and is placed at the heading's line, column 1.

## Functional Requirements
- FR-1: A heading whose body (contract C-32) has no non-blank line and that is not directly followed by a heading of a deeper level is reported as `empty section '<heading text>'`.
- FR-2: A level-1 or level-2 heading has subheadings when a heading of a deeper level appears before the next heading of the same or a lower level.
- FR-3: A level-1 or level-2 heading without subheadings whose body contains more than `max_paragraphs` paragraphs that are not inside a list or block quote is reported as `section has <n> paragraphs but no subheadings`.
- FR-4: Option `max_paragraphs` (integer, default `5`) sets the FR-3 limit.

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = `"# A\n## B\n\n## C\ntext\n"`, when `md-lint --rule heading-content-alignment a.md`, then stdout is `a.md:2:1: warning: empty section 'B' [heading-content-alignment]` and exit code is 0.
- AC-2 (FR-1): Given `a.md` = `"# A\ntext\n## B\n"`, when `md-lint --rule heading-content-alignment a.md`, then stdout is `a.md:3:1: warning: empty section 'B' [heading-content-alignment]` and exit code is 0.
- AC-3 (FR-3): Given `a.md` = `"# A\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n"`, when `md-lint --rule heading-content-alignment a.md`, then stdout is `a.md:1:1: warning: section has 6 paragraphs but no subheadings [heading-content-alignment]` and exit code is 0.
- AC-4 (FR-2, FR-3): Given `a.md` = `"# A\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n\n## B\nx\n"`, when `md-lint --rule heading-content-alignment a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-3): Given `a.md` = `"# A\nintro\n### B\n\np1\n\np2\n\np3\n\np4\n\np5\n\np6\n"`, when `md-lint --rule heading-content-alignment a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-3): Given `a.md` = `"# A\n\n- a\n\n- b\n\n- c\n\n- d\n\n- e\n\n- f\n"`, when `md-lint --rule heading-content-alignment a.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-4): Given `.md-lint.toml` = `"[rules.heading-content-alignment]\nmax_paragraphs = 1\n"` and `a.md` = `"# A\n\np1\n\np2\n"`, when `md-lint --rule heading-content-alignment a.md`, then stdout is `a.md:1:1: warning: section has 2 paragraphs but no subheadings [heading-content-alignment]` and exit code is 0.

## Out of Scope
- Sections that are short but not empty (rule `section-size`).
- Section length in tokens (rule `section-size`).
- Judging whether a heading matches the meaning of its text.
