---
type: Requirement
title: Heading hierarchy
description: Report skipped heading levels, multiple level-1 headings and empty headings.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Heading hierarchy

## Summary
Rule `heading-hierarchy`.
Chunkers attach parent headings to each chunk and split documents at headings, so a broken heading tree gives chunks the wrong context.
This rule reports headings that break the tree.

## Functional Requirements
- FR-1: A heading whose level is more than one greater than the level of the previous heading is reported as `heading level skipped (<previous> -> <current>)`, severity `error`, at the heading's line, column 1.
- FR-2: The first heading of a document is never reported by FR-1, whatever its level.
- FR-3: Every level-1 heading after the first one is reported as `multiple level-1 headings (first at line <n>)`, where `<n>` is the line of the first level-1 heading. The finding has severity `warning` and is placed at the heading's line, column 1. ATX (`#`) and setext (`===`) level-1 headings both count.
- FR-4: An ATX heading with no text after removing the markers and surrounding whitespace is reported as `empty heading`, severity `error`, at the heading's line, column 1.
- FR-5: Lines inside code blocks and HTML blocks are not headings (contract C-30).

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = `"# A\n### B\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is `a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]` and exit code is 1.
- AC-2 (FR-1): Given `a.md` = `"# A\n## B\n### C\n## D\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-1): Given `a.md` = `"# A\n## B\n### C\n## D\n#### E\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is `a.md:5:1: error: heading level skipped (2 -> 4) [heading-hierarchy]` and exit code is 1.
- AC-4 (FR-2): Given `a.md` = `"### A\n#### B\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-3): Given `a.md` = `"# A\n\nB\n===\n\n# C\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is
  ```text
  a.md:3:1: warning: multiple level-1 headings (first at line 1) [heading-hierarchy]
  a.md:6:1: warning: multiple level-1 headings (first at line 1) [heading-hierarchy]
  ```
  and exit code is 0.
- AC-6 (FR-4): Given `a.md` = `"# A\n##\n## ##\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is
  ```text
  a.md:2:1: error: empty heading [heading-hierarchy]
  a.md:3:1: error: empty heading [heading-hierarchy]
  ```
  and exit code is 1.
- AC-7 (FR-5): Given `a.md` = ``"# A\n```\n### B\n# C\n```\n"``, when `md-lint --rule heading-hierarchy a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Requiring the first heading to be level 1.
- Treating a frontmatter `title` as a level-1 heading.
- Heading style (ATX versus setext, trailing `#`).
- Empty sections under a heading (rule `heading-content-alignment`).
