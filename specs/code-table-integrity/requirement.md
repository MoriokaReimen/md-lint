---
type: Requirement
title: Code block and table integrity
description: Report unclosed code fences, code blocks without a language, table rows whose cell count differs from the header, and runs of empty table cells.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Code block and table integrity

## Summary
Rule `code-table-integrity`.
A fence that never closes swallows the rest of the document into code, and a table with uneven rows is parsed differently by different tools.
This rule reports the structural slips that make a model misread code and tables.

## Functional Requirements
- FR-1: A fenced code block is unclosed when no matching fence closes it before the end of the document or of its containing block. An unclosed fenced code block is reported as `unclosed code fence`, severity `error`, at the first character of its opening fence.
- FR-2: A fenced code block whose info string is empty is reported as `code block without language`, severity `warning`, at the first character of its opening fence.
- FR-3: A candidate table is these rows in order:
  - The header row: a line containing an unescaped `|`.
  - The delimiter row: directly after it, a line made only of `|`, `-`, `:` and spaces that contains at least one `-` and one `|`.
  - The body rows: the next lines up to the first blank line or line without an unescaped `|`.

  Lines inside code blocks are never part of a candidate table.
- FR-4: To count the cells of a row, split the row at every unescaped `|`, then drop an empty first part (leading pipe) and an empty last part (trailing pipe). The cell count is the number of parts left. An escaped pipe `\|` does not split cells.
- FR-5: A delimiter row whose cell count differs from the header's is reported as `delimiter row cell count <n> differs from header (<m>)`, severity `error`, at the row's first non-space character.
- FR-6: A body row whose cell count differs from the header's is reported as `cell count <n> differs from header (<m>)`, severity `error`, at the row's first non-space character.
- FR-7: This FR covers a header or body row with a run of more than `max_empty_run` consecutive cells that are empty after trimming spaces. Such a row is reported once as `<n> consecutive empty table cells`, severity `warning`, at the row's first non-space character. Here `<n>` is the length of its longest run.
- FR-8: Option `max_empty_run` (integer, default `1`) sets the FR-7 limit.

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = ``"# A\n```rust\nfn main() {}\n"``, when `md-lint --rule code-table-integrity a.md`, then stdout is `a.md:2:1: error: unclosed code fence [code-table-integrity]` and exit code is 1.
- AC-2 (FR-1): Given `a.md` = ``"- a\n  ```sh\n  x\n- b\n"``, when `md-lint --rule code-table-integrity a.md`, then stdout is `a.md:2:3: error: unclosed code fence [code-table-integrity]` and exit code is 1.
- AC-3 (FR-2): Given `a.md` = ``"```\nx\n```\n"``, when `md-lint --rule code-table-integrity a.md`, then stdout is `a.md:1:1: warning: code block without language [code-table-integrity]` and exit code is 0.
- AC-4 (FR-1, FR-2): Given `a.md` = ``"```rust\nx\n```\n~~~toml\ny\n~~~\n"``, when `md-lint --rule code-table-integrity a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-3, FR-4, FR-6): Given `a.md` = `"| a | b | c |\n|---|---|---|\n| 1 | 2 |\n| 1 | 2 | 3 | 4 |\n| 1 | 2 | 3 |\n"`.
  When `md-lint --rule code-table-integrity a.md`, then stdout is
  ```text
  a.md:3:1: error: cell count 2 differs from header (3) [code-table-integrity]
  a.md:4:1: error: cell count 4 differs from header (3) [code-table-integrity]
  ```
  and exit code is 1.
- AC-6 (FR-5): Given `a.md` = `"| a | b |\n|---|\n| 1 | 2 |\n"`, when `md-lint --rule code-table-integrity a.md`, then stdout is `a.md:2:1: error: delimiter row cell count 1 differs from header (2) [code-table-integrity]` and exit code is 1.
- AC-7 (FR-4): Given `a.md` = `"a | b\n--|--\n1 | c\\|d\n"` (the third line is `1 | c\|d`), when `md-lint --rule code-table-integrity a.md`, then stdout is empty and exit code is 0.
- AC-8 (FR-3): Given `a.md` = ``"```text\n| a | b |\n|---|---|\n| 1 |\n```\n"``, when `md-lint --rule code-table-integrity a.md`, then stdout is empty and exit code is 0.
- AC-9 (FR-7): Given `a.md` = `"| a | b | c |\n|---|---|---|\n| 1 |  |  |\n| 1 |  | 3 |\n"`, when `md-lint --rule code-table-integrity a.md`, then stdout is `a.md:3:1: warning: 2 consecutive empty table cells [code-table-integrity]` and exit code is 0.
- AC-10 (FR-8): Given `.md-lint.toml` = `"[rules.code-table-integrity]\nmax_empty_run = 2\n"` and the `a.md` of AC-9, when `md-lint --rule code-table-integrity a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Checking that the language name is a known language.
- Indented code blocks.
- Column alignment or table formatting.
- Other CommonMark conformance issues (rule `syntax-lint`).
