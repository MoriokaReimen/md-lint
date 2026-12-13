---
type: Requirement
title: Section size
description: Report sections whose body is too long in estimated tokens or too short in lines to make a useful chunk.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Section size

## Summary
Rule `section-size`.
A section that is too long fills the context window and splits badly; a section of one or two lines gives a chunk too little context.
This rule reports both, using the section body defined in contract C-32.

## Functional Requirements
- FR-1: The estimated token count of a body is `ceil(A / 4) + N`, where `A` is the number of ASCII characters and `N` the number of non-ASCII characters in the body, line breaks excluded. Code blocks count.
- FR-2: A section whose body has more estimated tokens than `max_tokens` is reported as `section too long (<tokens> tokens > <max_tokens>)`, severity `warning`, at the heading's line, column 1.
- FR-3: Option `max_tokens` (integer, default `1000`) sets the FR-2 limit.
- FR-4: A section whose body has at least 1 and fewer than `min_lines` non-blank lines is reported as `section too short (<lines> lines < <min_lines>)`, severity `warning`, at the heading's line, column 1. A section reported by FR-2 is not also reported by FR-4.
- FR-5: FR-4 does not report a section that is directly followed by a heading of a deeper level (an introduction to its subsections).
- FR-6: Option `min_lines` (integer, default `3`) sets the FR-4 limit.
- FR-7: Text before the first heading is not a section.

## Acceptance Criteria
- AC-1 (FR-1, FR-2): Given `a.md` = `"# A\n"` followed by one line of 4004 ASCII `x` characters and `"\n"`, when `md-lint --rule section-size a.md`, then stdout is `a.md:1:1: warning: section too long (1001 tokens > 1000) [section-size]` and exit code is 0.
- AC-2 (FR-1, FR-2): Given `a.md` = `"# A\n"` followed by one line of 1001 `あ` characters and `"\n"`, when `md-lint --rule section-size a.md`, then stdout is `a.md:1:1: warning: section too long (1001 tokens > 1000) [section-size]` and exit code is 0.
- AC-3 (FR-2): Given `a.md` = `"# A\n"` followed by one line of 3998 ASCII `x` characters and `"\nb\nc\n"` (4000 characters, 1000 tokens), when `md-lint --rule section-size a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-3): Given `.md-lint.toml` = `"[rules.section-size]\nmax_tokens = 2\n"` and `a.md` = `"# A\nabcdefghijkl\nb\nc\n"`, when `md-lint --rule section-size a.md`, then stdout is `a.md:1:1: warning: section too long (4 tokens > 2) [section-size]` and exit code is 0.
- AC-5 (FR-4): Given `a.md` = `"# A\nline one\n\nline two\n# B\n1\n2\n3\n"`, when `md-lint --rule section-size a.md`, then stdout is `a.md:1:1: warning: section too short (2 lines < 3) [section-size]` and exit code is 0.
- AC-6 (FR-4): Given `a.md` = `"# A\n# B\n1\n2\n3\n"`, when `md-lint --rule section-size a.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-5): Given `a.md` = `"# A\nintro\n## B\n1\n2\n3\n"`, when `md-lint --rule section-size a.md`, then stdout is empty and exit code is 0.
- AC-8 (FR-6): Given `.md-lint.toml` = `"[rules.section-size]\nmin_lines = 1\n"` and `a.md` = `"# A\nonly\n"`, when `md-lint --rule section-size a.md`, then stdout is empty and exit code is 0.
- AC-9 (FR-7): Given `a.md` = `"preamble\n# A\n1\n2\n3\n"`, when `md-lint --rule section-size a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Real tokenizers (tiktoken or model-specific); only the FR-1 estimate is used.
- Sections with an empty body (rule `heading-content-alignment`).
- Splitting or rewriting sections.
