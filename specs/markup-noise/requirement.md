---
type: Requirement
title: Markup noise
description: 'Report markup that wastes tokens: blank-line runs, repeated symbols, HTML tags, large HTML comments and empty links or images.'
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Markup noise

## Summary
Rule `markup-noise`.
Markup that carries no meaning still costs tokens and can confuse a model.
This rule reports common kinds of such noise.
Every finding has severity `warning`.

## Functional Requirements
- FR-1: A run of more than `max_blank_lines` consecutive blank lines outside fenced code blocks is reported as `too many consecutive blank lines (<n>)`, where `<n>` is the run length. It is reported at the first blank line of the run, column 1.
- FR-2: Option `max_blank_lines` (integer, default `2`) sets the FR-1 limit.
- FR-3: In prose, a run of at least `min_symbol_run` identical characters from the set `! ? * ~ = - _ # + ★ ☆ ■ □ ◆ ◇ ● ○ ◎ ※ ！ ？ ♪` is reported as `repeated symbol '<c>' (<n> times)` at the first character of the run.
- FR-4: Option `min_symbol_run` (integer, default `4`) sets the FR-3 limit.
- FR-5: Every HTML start tag in an HTML block or in inline HTML is reported as `HTML tag '<<name>>'`, where `<name>` is the tag name in lower case, at its `<`. End tags and comments are not reported by this FR.
- FR-6: A link whose destination is empty is reported as `link with empty destination` at its `[`.
- FR-7: A link whose text is empty after trimming whitespace and that contains no image is reported as `link with empty text` at its `[`.
- FR-8: An image whose source is empty is reported as `image with empty source` at its `!`.
- FR-9: An HTML comment that spans more than `max_comment_lines` lines is reported as `large HTML comment (<n> lines)` at its `<!--`.
- FR-10: Option `max_comment_lines` (integer, default `3`) sets the FR-9 limit.

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = `"a\n\n\n\nb\n"`, when `md-lint --rule markup-noise a.md`, then stdout is `a.md:2:1: warning: too many consecutive blank lines (3) [markup-noise]` and exit code is 0.
- AC-2 (FR-1): Given `a.md` = `"a\n\n\nb\n"`, when `md-lint --rule markup-noise a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-1): Given `a.md` = ``"```\n\n\n\n\n```\n"``, when `md-lint --rule markup-noise a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-2): Given `.md-lint.toml` = `"[rules.markup-noise]\nmax_blank_lines = 0\n"` and `a.md` = `"a\n\nb\n"`, when `md-lint --rule markup-noise a.md`, then stdout is `a.md:2:1: warning: too many consecutive blank lines (1) [markup-noise]` and exit code is 0.
- AC-5 (FR-3): Given `a.md` = `"Great★★★★★\n"`, when `md-lint --rule markup-noise a.md`, then stdout is `a.md:1:6: warning: repeated symbol '★' (5 times) [markup-noise]` and exit code is 0.
- AC-6 (FR-3): Given `a.md` = `"Wow!!!\n\n----\n"`, when `md-lint --rule markup-noise a.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-4): Given `.md-lint.toml` = `"[rules.markup-noise]\nmin_symbol_run = 3\n"` and `a.md` = `"Wow!!!\n"`, when `md-lint --rule markup-noise a.md`, then stdout is `a.md:1:4: warning: repeated symbol '!' (3 times) [markup-noise]` and exit code is 0.
- AC-8 (FR-5): Given `a.md` = `"a <BR> b\n\n<div>\nx\n</div>\n"`, when `md-lint --rule markup-noise a.md`, then stdout is
  ```text
  a.md:1:3: warning: HTML tag '<br>' [markup-noise]
  a.md:3:1: warning: HTML tag '<div>' [markup-noise]
  ```
  and exit code is 0.
- AC-9 (FR-6, FR-7, FR-8): Given `a.md` = `"[a]() [](b) ![c]()\n"`. When `md-lint --rule markup-noise a.md`, then stdout is
  ```text
  a.md:1:1: warning: link with empty destination [markup-noise]
  a.md:1:7: warning: link with empty text [markup-noise]
  a.md:1:13: warning: image with empty source [markup-noise]
  ```
  and exit code is 0.
- AC-10 (FR-7): Given `a.md` = `"[![logo](logo.png)](https://example.com)\n"`, when `md-lint --rule markup-noise a.md`, then stdout is empty and exit code is 0.
- AC-11 (FR-9, FR-5): Given `a.md` = `"<!--\na\nb\n-->\n\n<!--\nc\n-->\n"`, when `md-lint --rule markup-noise a.md`, then stdout is `a.md:1:1: warning: large HTML comment (4 lines) [markup-noise]` and exit code is 0.
- AC-12 (FR-10): Given `.md-lint.toml` = `"[rules.markup-noise]\nmax_comment_lines = 4\n"` and `a.md` = `"<!--\na\nb\n-->\n"`, when `md-lint --rule markup-noise a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Removing the noise automatically.
- Trailing whitespace and hard tabs.
- Broken link targets (rule `link-integrity`).
