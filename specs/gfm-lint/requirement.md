---
type: Requirement
title: GFM syntax
description: Report GitHub Flavored Markdown constructs that GFM reads differently from what the writer most likely meant, in task lists, strikethrough, autolinks, raw HTML and tables.
status: draft
generated: { by: claude-code/claude-fable-5-2, at: "2026-12-14T08:21:27Z" }
sources:
  - id: gfm
    url: "https://github.github.com/gfm/"
---

# GFM syntax

## Summary
Rule `gfm-lint`. GitHub Flavored Markdown 0.29-gfm[^gfm] adds five extensions to CommonMark: tables, task list items, strikethrough, autolinks and disallowed raw HTML.

This rule reports text in a file written in GFM that GFM reads differently from what the writer most likely meant.
Every finding has severity `warning`. Three kinds of finding are fixed by `--fix` (spec [auto-fix](../auto-fix/requirement.md) FR-13 to FR-16).

Only this rule reads the GFM extensions; every other rule keeps the strict CommonMark parser (spec [syntax-lint](../syntax-lint/requirement.md) FR-1).

## Functional Requirements
- FR-1: This FR covers a list item whose first paragraph starts with this sequence:
  - `[`;
  - zero or more spaces;
  - at most one `x` or `X`;
  - zero or more spaces;
  - `]`.

  The text from `[` to `]` is its `<marker>`. The marker is reported as `malformed task list marker '<marker>'` at its `[` when all of these hold:[^gfm]
  - it is followed by a space, a tab or the end of the line;
  - it is not `[ ]`, `[x]` or `[X]`;
  - it is not part of a link.
- FR-2: This FR covers a list item whose first paragraph starts with the marker `[ ]`, `[x]` or `[X]`. When the marker is followed directly by a character other than a space or a tab and is not part of a link, it is reported as `task list marker '<marker>' not followed by a space` at its `[`.
- FR-3: This FR covers a run of two or three `~` in prose. When GFM does not read the run as a strikethrough delimiter (it opens or closes no strikethrough), it is reported as `unmatched strikethrough delimiter '<run>'` at the first character of the run. A run of three `~` is never a strikethrough delimiter.[^gfm] Escaped characters (`\~`) are not delimiters.
- FR-4: A bare URL is prose text that meets all of these:[^gfm]
  - it is not inside a link or an autolink (`<...>`);
  - it comes at the start of a line or directly after whitespace, `*`, `_`, `~` or `(`;
  - it starts with `http://` or `https://` and then a domain: two or more segments separated by `.`, each made of ASCII letters, digits, `_` and `-`;
  - after the domain it runs up to the first of these:
    - a whitespace character;
    - `<`;
    - inline markup that CommonMark reads (an emphasis or strikethrough delimiter, a code span, a link or an image);
    - the end of the line.

    A character reference (`&amp;`) and a backslash escape (`\_`) are part of the URL;
  - then these are removed from its end until none is left:
    - a `?`, `!`, `.` or `,`;
    - a `:`, `*`, `_` or `~`;
    - a `)` when the URL has more `)` than `(`;
    - an `&` followed by ASCII letters or digits and a `;`;
  - after the removal its domain still has two or more segments.

  A bare URL is reported as `bare URL is a link only in GFM` at its first character.
- FR-5: This FR covers an HTML start tag in an HTML block or in inline HTML whose name, ignoring ASCII case, is one of these:[^gfm]
  - `title`, `textarea` or `style`;
  - `xmp`, `iframe` or `noembed`;
  - `noframes`, `script` or `plaintext`.

  The tag is reported as `HTML tag '<<name>>' is disallowed in GFM` at its `<`, where `<name>` is the tag name in lower case. End tags are not reported.
- FR-6: This FR covers the delimiter row of a candidate table (spec [code-table-integrity](../code-table-integrity/requirement.md) FR-3) with its cells split as in FR-4 of that spec. After trimming spaces, a well-formed cell is an optional `:`, then one or more `-`, then an optional `:`.[^gfm]

  A delimiter row with a cell that is not well-formed is reported once as `malformed delimiter row: not a table in GFM` at the row's first non-space character.
- FR-7: The rule has no options. It is turned on and off with the key `enabled` of `[rules.gfm-lint]` in the configuration file (contract C-10, C-26, C-28). The TUI edits this key in its Config tab (spec [tui](../tui/requirement.md) FR-15, FR-16, FR-32).

## Acceptance Criteria
### Task lists
- AC-1 (FR-1): Given `a.md` = `"- [] a\n- [ x ] b\n1. [  ] c\n- [ ] d\n- [X] e\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is
  ```text
  a.md:1:3: warning: malformed task list marker '[]' [gfm-lint]
  a.md:2:3: warning: malformed task list marker '[ x ]' [gfm-lint]
  a.md:3:4: warning: malformed task list marker '[  ]' [gfm-lint]
  ```
  and exit code is 0.
- AC-2 (FR-1): Given `a.md` = `"- [ x ]y\n\n[] a\n\n- text [] a\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-2): Given `a.md` = `"- [x]done\n- [ ]todo\n- [x](u.md)\n- [x] ok\n- [x]\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is
  ```text
  a.md:1:3: warning: task list marker '[x]' not followed by a space [gfm-lint]
  a.md:2:3: warning: task list marker '[ ]' not followed by a space [gfm-lint]
  ```
  and exit code is 0.
### Strikethrough
- AC-4 (FR-3): Given `a.md` = `"This ~~has a\n\nnew ~~ok~~ and ~~~not~~~ here.\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is
  ```text
  a.md:1:6: warning: unmatched strikethrough delimiter '~~' [gfm-lint]
  a.md:3:16: warning: unmatched strikethrough delimiter '~~~' [gfm-lint]
  a.md:3:22: warning: unmatched strikethrough delimiter '~~~' [gfm-lint]
  ```
  and exit code is 0.
- AC-5 (FR-3): Given `a.md` = ``"~~done~~ and ~5 and \\~\\~x and `~~`\n\n~~~text\n~~\n~~~\n"`` (the first line has `\~\~x`), when `md-lint --rule gfm-lint a.md`, then stdout is empty and exit code is 0.
### Bare URLs
- AC-6 (FR-4): Given `a.md` = `"See https://example.com/a. And (https://example.com/b) too.\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is
  ```text
  a.md:1:5: warning: bare URL is a link only in GFM [gfm-lint]
  a.md:1:33: warning: bare URL is a link only in GFM [gfm-lint]
  ```
  and exit code is 0.
- AC-7 (FR-4): Given `a.md` = ``"<https://example.com/c> and [d](https://example.com/d) and [https://example.com/e](e.md) and `https://example.com/f` and xhttps://example.com/g and http://localhost/h\n"``, when `md-lint --rule gfm-lint a.md`, then stdout is empty and exit code is 0.
- AC-17 (FR-4): Given `a.md` = `"See https://a.__ and https://example.com/*a* here.\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is `a.md:1:22: warning: bare URL is a link only in GFM [gfm-lint]` and exit code is 0.
### Raw HTML and tables
- AC-8 (FR-5): Given `a.md` = `"<script>alert(1)</script>\n\nA <XMP> and <em>b</em>.\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is
  ```text
  a.md:1:1: warning: HTML tag '<script>' is disallowed in GFM [gfm-lint]
  a.md:3:3: warning: HTML tag '<xmp>' is disallowed in GFM [gfm-lint]
  ```
  and exit code is 0.
- AC-9 (FR-6): Given `a.md` = `"| a | b |\n| - - | :-: |\n| 1 | 2 |\n\n| c | d |\n|:--|--:|\n| 1 | 2 |\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is `a.md:2:1: warning: malformed delimiter row: not a table in GFM [gfm-lint]` and exit code is 0.
- AC-10 (FR-6): Given `a.md` = ``"```text\n| a | b |\n|---|::|\n```\n"``, when `md-lint --rule gfm-lint a.md`, then stdout is empty and exit code is 0.
### Configuration
- AC-11 (FR-7): Given `a.md` = `"- [] a\n"` and an empty `.md-lint.toml`, when `md-lint a.md`, then stdout contains the line `a.md:1:3: warning: malformed task list marker '[]' [gfm-lint]`.
- AC-12 (FR-7): Given `a.md` = `"- [] a\n"` and `.md-lint.toml` = `"[rules.gfm-lint]\nenabled = false\n"`:
  - when `md-lint a.md`, then no stdout line ends with `[gfm-lint]`;
  - when `md-lint --list-rules`, then stdout contains the line `gfm-lint (disabled)`;
  - when `md-lint --rule gfm-lint a.md`, then stdout is `a.md:1:3: warning: malformed task list marker '[]' [gfm-lint]` and exit code is 0.
- AC-13 (FR-7): Given `.md-lint.toml` = `"[rules.gfm-lint]\nseverity = \"error\"\n"` and `a.md` = `"- [] a\n"`, when `md-lint --rule gfm-lint a.md`, then stdout is `a.md:1:3: error: malformed task list marker '[]' [gfm-lint]` and exit code is 1.
- AC-14 (FR-7): Given `.md-lint.toml` = `"[rules.gfm-lint]\nstrict = true\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: unknown key 'rules.gfm-lint.strict'` and exit code is 2.
- AC-15 (FR-7):
  - Given no `.md-lint.toml`, when `md-lint --tui` starts and `3` is pressed and then `Down` six times, then the screen shows `[x] gfm-lint  default` and the right pane shows `No options.`
  - After `Space`, the screen shows `[ ] gfm-lint  default`.
- AC-16 (FR-7): Given an empty `.md-lint.toml`, when `md-lint --tui` starts and these keys are sent:
  - `3`;
  - `Down` six times;
  - `Space`;
  - `Ctrl+S`.

  Then `.md-lint.toml` is `"<config header># GitHub Flavored Markdown mistakes: task list markers, strikethrough, bare URLs, filtered HTML tags and table delimiter rows.\n[rules.gfm-lint]\n# Whether the rule runs (true or false).\nenabled = false\n"`.

  Here `<config header>` is the text that spec [tui](../tui/requirement.md) defines for its acceptance criteria.

## Out of Scope
- Switching the parser of the other rules to GFM: they read every file as CommonMark 0.31.2.
- Table rows whose cell count differs from the header (rule `code-table-integrity`).
- Autolinks that start with `www.`, email autolinks and `mailto:` or `xmpp:` autolinks.
- The GFM rule that the last two segments of an autolink domain hold no `_`.
- A single `~` as a strikethrough delimiter.
- Task list markers outside list items, and a list marker without a space before the task list marker (`-[ ] a`).
- Fixing findings of FR-3, FR-5 and FR-6: none has exactly one safe repair.
- Extensions that are not in GFM 0.29-gfm (footnotes, alerts, emoji shortcodes, mentions).
