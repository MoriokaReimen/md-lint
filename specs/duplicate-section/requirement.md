---
type: Requirement
title: Duplicate sections
description: Report sibling headings with the same text and sections whose bodies are nearly identical within or across the input files.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Duplicate sections

## Summary
Rule `duplicate-section`. Repeated content wastes tokens and, once the copies drift apart, feeds a model contradicting facts.
This rule reports duplicated headings and near-duplicate section bodies (contract C-32) across every file of one run.
Every finding has severity `warning` and is placed at the later heading's line, column 1.

## Functional Requirements
- FR-1: Two headings are siblings when they have the same level and the same parent, the parent being the nearest preceding heading of a lower level (or none).
- FR-2: The normalized text of a heading is its plain text after NFKC normalization, trimming, collapsing whitespace runs to one space and lower-casing.
- FR-3: A heading whose normalized text equals that of an earlier sibling is reported as `duplicate heading '<text as written>' (first at line <n>)`, where `<n>` is the line of the first such sibling.
- FR-4: The normalized body of a section is its body text after NFKC normalization, lower-casing and removing all whitespace.
- FR-5: The similarity of two sections is the Jaccard index of the sets of 3-character substrings of their normalized bodies.
- FR-6: Only sections whose normalized body has at least `min_chars` characters are compared. Every such section is compared with every earlier one, in the same file or in an earlier file (contract C-17 order).
- FR-7: A section whose highest similarity to an earlier section is at least `similarity` is reported once as `section is <p>% similar to <path>:<line>`. Here `<p>` is the similarity times 100 rounded down. `<path>:<line>` is the heading of the most similar earlier section (the first one on a tie).
- FR-8: Option `min_chars` (integer, default `100`) sets the FR-6 limit.
- FR-9: Option `similarity` (float from 0.0 to 1.0, default `0.9`) sets the FR-7 limit.

## Acceptance Criteria
- AC-1 (FR-5, FR-6, FR-7): Given these files:
  - `a.md` = `"# Setup\n\n"` followed by 120 `x` characters and `"\n"`;
  - `b.md` = `"# Install\n\n"` followed by 120 `x` characters and `"\n"`.

  When `md-lint --rule duplicate-section a.md b.md`, then stdout is `b.md:1:1: warning: section is 100% similar to a.md:1 [duplicate-section]` and exit code is 0.
- AC-2 (FR-6, FR-7): Given `a.md` made of these parts in order:
  - `"# A\n\n"`;
  - 120 `x` characters;
  - `"\n\n# B\n\n"`;
  - 120 `x` characters;
  - `"\n"`.

  When `md-lint --rule duplicate-section a.md`, then stdout is `a.md:5:1: warning: section is 100% similar to a.md:1 [duplicate-section]` and exit code is 0.
- AC-3 (FR-5, FR-7): Given `a.md` made of these parts in order:
  - `"# A\n\n"`;
  - 120 `x` characters;
  - `"\n\n# B\n\n"`;
  - 120 `y` characters;
  - `"\n"`.

  When `md-lint --rule duplicate-section a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-6): Given `a.md` = `"# A\n\nshort text\n\n# B\n\nshort text\n"`, when `md-lint --rule duplicate-section a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-4, FR-8): Given `.md-lint.toml` = `"[rules.duplicate-section]\nmin_chars = 5\n"` and `a.md` = `"# A\n\nShort  text\n\n# B\n\nshort text\n"`, when `md-lint --rule duplicate-section a.md`, then stdout is `a.md:5:1: warning: section is 100% similar to a.md:1 [duplicate-section]` and exit code is 0.
- AC-6 (FR-5, FR-9): Given `.md-lint.toml` = `"[rules.duplicate-section]\nmin_chars = 5\nsimilarity = 0.5\n"` and `a.md` = `"# A\nabcdef\n# B\nabcdeg\n"`, when `md-lint --rule duplicate-section a.md`, then stdout is `a.md:3:1: warning: section is 60% similar to a.md:1 [duplicate-section]` and exit code is 0.
- AC-7 (FR-7): Given `.md-lint.toml` = `"[rules.duplicate-section]\nmin_chars = 5\n"` and the `a.md` of AC-6, when `md-lint --rule duplicate-section a.md`, then stdout is empty and exit code is 0.
- AC-8 (FR-1, FR-2, FR-3): Given `a.md` = `"# Doc\n## Setup\nx\n## setup\ny\n"`.
  When `md-lint --rule duplicate-section a.md`, then stdout is `a.md:4:1: warning: duplicate heading 'setup' (first at line 2) [duplicate-section]` and exit code is 0.
- AC-9 (FR-1): Given `a.md` = `"# A\n## Example\nx\n# B\n## Example\ny\n"`, when `md-lint --rule duplicate-section a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Detecting contradictions between sections.
- Paragraph-level or sentence-level duplicates.
- Comparing with files that are not given in the same run.
