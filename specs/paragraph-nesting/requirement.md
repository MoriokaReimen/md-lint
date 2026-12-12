---
type: Requirement
title: Paragraph length and list nesting
description: Report wall-of-text paragraphs and lists nested too deeply.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Paragraph length and list nesting

## Summary
Rule `paragraph-nesting`. Long unbroken paragraphs and deeply nested lists are hard to scan and hide structure from a model. This rule reports both so the writer can split or flatten them. Every finding has severity `warning`.

## Functional Requirements
- FR-1: The length of a paragraph is the number of characters in its source lines, line breaks and leading indentation excluded. Paragraphs inside list items and block quotes count; block quote markers and list markers are not part of the paragraph.
- FR-2: A paragraph longer than `max_paragraph_chars` is reported as `paragraph too long (<n> chars > <max_paragraph_chars>)` at its first character.
- FR-3: Option `max_paragraph_chars` (integer, default `400`) sets the FR-2 limit.
- FR-4: The depth of a list is 1 for a list that is not inside another list item, and one more than the depth of the list that contains it otherwise. Bullet and ordered lists count alike.
- FR-5: Each list whose depth is greater than `max_list_depth` is reported once as `list nested too deeply (depth <d> > <max_list_depth>)` at the marker of its first item.
- FR-6: Option `max_list_depth` (integer, default `3`) sets the FR-5 limit.

## Acceptance Criteria
- AC-1 (FR-1, FR-2): Given `a.md` = 401 `a` characters followed by `"\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is `a.md:1:1: warning: paragraph too long (401 chars > 400) [paragraph-nesting]` and exit code is 0.
- AC-2 (FR-1, FR-2): Given `a.md` = 200 `a` characters, `"\n"`, 200 `い` characters and `"\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-1, FR-2): Given `a.md` = `"- "` followed by 401 `x` characters and `"\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is `a.md:1:3: warning: paragraph too long (401 chars > 400) [paragraph-nesting]` and exit code is 0.
- AC-4 (FR-3): Given `md-lint.toml` = `"[rules.paragraph-nesting]\nmax_paragraph_chars = 5\n"` and `a.md` = `"abc\n  def\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is `a.md:1:1: warning: paragraph too long (6 chars > 5) [paragraph-nesting]` and exit code is 0.
- AC-5 (FR-4, FR-5): Given `a.md` = `"- a\n  - b\n    - c\n      - d\n      - e\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is `a.md:4:7: warning: list nested too deeply (depth 4 > 3) [paragraph-nesting]` and exit code is 0.
- AC-6 (FR-5): Given `a.md` = `"- a\n  - b\n    - c\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-4, FR-5): Given `a.md` = `"1. a\n   - b\n     1. c\n        - d\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is `a.md:4:9: warning: list nested too deeply (depth 4 > 3) [paragraph-nesting]` and exit code is 0.
- AC-8 (FR-5): Given `a.md` = `"- a\n  - b\n    - c\n      - d\n        - e\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is
  ```
  a.md:4:7: warning: list nested too deeply (depth 4 > 3) [paragraph-nesting]
  a.md:5:9: warning: list nested too deeply (depth 5 > 3) [paragraph-nesting]
  ```
  and exit code is 0.
- AC-9 (FR-6): Given `md-lint.toml` = `"[rules.paragraph-nesting]\nmax_list_depth = 1\n"` and `a.md` = `"- a\n  - b\n"`, when `md-lint --rule paragraph-nesting a.md`, then stdout is `a.md:2:3: warning: list nested too deeply (depth 2 > 1) [paragraph-nesting]` and exit code is 0.

## Out of Scope
- Splitting paragraphs or flattening lists.
- Paragraph length in sentences (rule `sentence-lint` covers sentences).
- Nesting of block quotes.
