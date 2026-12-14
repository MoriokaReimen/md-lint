---
type: Requirement
title: CommonMark syntax
description: Parse Markdown strictly by CommonMark 0.31.2 and report constructs that CommonMark reads differently from what the writer most likely meant.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:17:32Z" }
sources:
  - id: commonmark
    url: "https://spec.commonmark.org/0.31.2/"
  - id: commonmark-tests
    url: "https://spec.commonmark.org/0.31.2/spec.json"
---

# CommonMark syntax

## Summary
Rule `syntax-lint`. Every input is valid CommonMark, so this rule does not reject documents.
Instead it makes sure md-lint parses exactly by CommonMark 0.31.2[^commonmark].
It also reports constructs that CommonMark renders differently from what the writer most likely meant, because a model or renderer will read them the CommonMark way.
Every finding has severity `warning`.

## Functional Requirements
- FR-1: The Markdown parser that every md-lint rule uses renders each of the 652 examples in `specs/syntax-lint/spec.json`[^commonmark-tests] (field `markdown`) to exactly the HTML in its field `html`.
- FR-2: This FR covers a paragraph line that starts with 1 to 6 `#` characters after at most three spaces of indentation. When the `#` characters are followed directly by a character other than a space, a tab or `#`, the line is reported as `'<hashes>' not followed by a space: not a heading` at the first `#`.
- FR-3: This FR covers a run of two or three `*` or two or three `_`. When the parser leaves the run as literal prose text (it opens or closes no emphasis), it is reported as `unmatched emphasis delimiter '<run>'` at the first character of the run. Escaped characters (`\*`) are not delimiters.
- FR-4: A full reference link `[text][label]` or a collapsed reference link `[label][]` whose label matches no link reference definition is reported as `undefined link reference '<label>'` at its first `[`.
- FR-5: A setext heading underlined with `-` characters is reported as `'---' under a paragraph makes a setext heading` at the first character of the underline.
- FR-6: An ordered list marker is 1 to 9 digits, then `.` or `)`, then a space. A paragraph continuation line that starts with an ordered list marker whose number is not 1 is reported as `'<marker>' cannot start a list inside a paragraph` at the first digit. Here `<marker>` is the digits and the `.` or `)`.
- FR-7: This FR covers literal prose text of the form `[<text>](<destination>)` that the parser did not read as a link. When its destination is not enclosed in `<` and `>` and contains a space, it is reported as `not a link: destination contains a space` at its `[`.

## Acceptance Criteria
- AC-1 (FR-1): Given `specs/syntax-lint/spec.json`, when a test renders the `markdown` of every example with md-lint's parser to HTML, then the result equals `html` for all 652 examples. A failure names the example number.
- AC-2 (FR-2): Given `a.md` = `"#Title\n\n##Sub\n\n# ok\n\n#\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is
  ```text
  a.md:1:1: warning: '#' not followed by a space: not a heading [syntax-lint]
  a.md:3:1: warning: '##' not followed by a space: not a heading [syntax-lint]
  ```
  and exit code is 0.
- AC-3 (FR-2): Given `a.md` = ``"```\n#Title\n```\n`#tag`\n"``, when `md-lint --rule syntax-lint a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-3): Given `a.md` = `"**「強調」**の例\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is
  ```text
  a.md:1:1: warning: unmatched emphasis delimiter '**' [syntax-lint]
  a.md:1:7: warning: unmatched emphasis delimiter '**' [syntax-lint]
  ```
  and exit code is 0.
- AC-5 (FR-3): Given `a.md` = `"**強調**の例。5 * 3 = 15。\\*\\*literal\\*\\*\n"` (the line ends with `\*\*literal\*\*`), when `md-lint --rule syntax-lint a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-4): Given `a.md` = `"See [docs][ref] and [x][] and [api][].\n\n[api]: https://example.com\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is
  ```text
  a.md:1:5: warning: undefined link reference 'ref' [syntax-lint]
  a.md:1:21: warning: undefined link reference 'x' [syntax-lint]
  ```
  and exit code is 0.
- AC-7 (FR-5): Given `a.md` = `"Intro text\n---\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is `a.md:2:1: warning: '---' under a paragraph makes a setext heading [syntax-lint]` and exit code is 0.
- AC-8 (FR-5): Given `a.md` = `"Intro text\n\n---\n\nTitle\n===\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is empty and exit code is 0.
- AC-9 (FR-6): Given `a.md` = `"Steps:\n2. second\n3) third\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is
  ```text
  a.md:2:1: warning: '2.' cannot start a list inside a paragraph [syntax-lint]
  a.md:3:1: warning: '3)' cannot start a list inside a paragraph [syntax-lint]
  ```
  and exit code is 0.
- AC-10 (FR-6): Given `a.md` = `"Steps:\n1. first\n2. second\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is empty and exit code is 0.
- AC-11 (FR-7): Given `a.md` = `"[a](my file.md) and [b](<my file.md>)\n"`, when `md-lint --rule syntax-lint a.md`, then stdout is `a.md:1:1: warning: not a link: destination contains a space [syntax-lint]` and exit code is 0.

## Out of Scope
- GFM and other extensions (tables, task lists, strikethrough, autolinks without `<>`); only CommonMark 0.31.2 is checked (GFM: rule `gfm-lint`).
- Rejecting a document as invalid: every input is valid CommonMark.
- Style rules (heading style, list marker style, line length).
- Code fences and tables (rule `code-table-integrity`) and links to missing files (rule `link-integrity`).
- Fetching the spec over the network at test time; tests read the committed fixture.
