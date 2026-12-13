---
type: Requirement
title: TODO list output
description: Write all findings of a run to a Markdown task list (todo-<time>.md) grouped by file.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# TODO list output

## Summary
Options `--todo` and `--todo-file`.
They turn the findings of a run into a Markdown checklist that a person or an agent can work through and tick off.
They change neither stdout nor the exit code.

## Functional Requirements
- FR-1: With `--todo`, after linting, md-lint writes the TODO file `todo-<time>.md` in the current directory. `<time>` is the local date and time when the file is written, in ISO 8601 basic format `YYYYMMDDTHHMMSS` (e.g. `todo-20261213T102030.md`).
- FR-2: With `--todo-file <FILE>`, md-lint writes the TODO file to `<FILE>` instead. `--todo-file` implies `--todo`.
- FR-3: The TODO file starts with the line `# md-lint TODO` and a blank line. Then it has one group for each file that has findings, in contract C-17 order. Each group has these lines:
  - a line `## <path>`;
  - a blank line;
  - one line `- [ ] <finding>` per finding, where `<finding>` is the finding as printed to stdout (contract C-13).

  Groups are separated by one blank line. The file ends with a single line feed.
- FR-4: When the run has no findings, the TODO file is `# md-lint TODO`, a blank line and `No findings.`, ending with a line feed.
- FR-5: An existing TODO file is overwritten.
- FR-6: Stdout and the exit code are the same as without `--todo`.
- FR-7: When the TODO file cannot be written, md-lint prints `md-lint: <FILE>: <reason>` to stderr, where `<reason>` is the operating system's error description without an `(os error N)` suffix, and the exit code is 2.
- FR-8: The TODO file is written even when a runtime error (contract C-22, C-23) occurred for some input path; it lists the findings of the other files.
- FR-9: Without `--todo` or `--todo-file`, no TODO file is written.
- FR-10: The default configuration (spec [init](../init/requirement.md) FR-3) has `exclude = ["todo-*.md"]` (contract C-39), so TODO files written by FR-1 are not linted.

## Acceptance Criteria
- AC-1 (FR-1, FR-3, FR-6): Given `a.md` = `"# A\n### B\n"`.
  When `md-lint --rule heading-hierarchy --todo a.md`, then:
  - stdout is `a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]`;
  - exit code is 1;
  - exactly one file in the directory matches `todo-<8 digits>T<6 digits>.md`, and it is `"# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n"`.
- AC-2 (FR-3): Given these files:
  - `a.md` = `"# A\n### B\n"`;
  - `b.md` = `"# A\n##\n#### C\n"`;
  - `c.md` = `"# C\n"`.

  When `md-lint --rule heading-hierarchy --todo a.md b.md c.md`, then exit code is 1 and the TODO file `todo-<time>.md` is `"# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n\n## b.md\n\n- [ ] b.md:2:1: error: empty heading [heading-hierarchy]\n- [ ] b.md:3:1: error: heading level skipped (2 -> 4) [heading-hierarchy]\n"`.
- AC-3 (FR-4): Given `a.md` = `"# A\n## B\n"`, when `md-lint --rule heading-hierarchy --todo a.md`, then:
  - stdout is empty;
  - exit code is 0;
  - the TODO file `todo-<time>.md` is `"# md-lint TODO\n\nNo findings.\n"`.
- AC-4 (FR-2): Given `a.md` = `"# A\n### B\n"` and an empty directory `out`, when `md-lint --rule heading-hierarchy --todo-file out/tasks.md a.md`, then:
  - exit code is 1;
  - `out/tasks.md` is `"# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n"`;
  - no file matching `todo-*.md` exists.
- AC-5 (FR-5): Given `out.md` = `"old\n"` and `a.md` = `"# A\n## B\n"`, when `md-lint --rule heading-hierarchy --todo-file out.md a.md`, then exit code is 0 and `out.md` is `"# md-lint TODO\n\nNo findings.\n"`.
- AC-6 (FR-7): Given `a.md` = `"# A\n### B\n"` and no directory `missing`, when `md-lint --rule heading-hierarchy --todo-file missing/todo.md a.md`, then:
  - stdout is `a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]`;
  - stderr is `md-lint: missing/todo.md: No such file or directory`;
  - exit code is 2.
- AC-7 (FR-8): Given `a.md` = `"# A\n### B\n"` and no `nope.md`, when `md-lint --rule heading-hierarchy --todo a.md nope.md`, then:
  - stderr is `md-lint: nope.md: No such file or directory`;
  - exit code is 2;
  - the TODO file `todo-<time>.md` is `"# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n"`.
- AC-8 (FR-9): Given `a.md` = `"# A\n### B\n"`, when `md-lint --rule heading-hierarchy a.md`, then exit code is 1 and no file matching `todo-*.md` exists.
- AC-9 (FR-10): Given the file written by `md-lint --init`, `a.md` = `"# A\n## B\n"` and `todo-20261213T102030.md` = `"# A\n### B\n"`, when `md-lint --rule heading-hierarchy .`, then stdout is empty, stderr is empty and exit code is 0.

## Out of Scope
- Merging with or keeping ticked items of an existing TODO file.
- Grouping by rule or severity.
- Formats other than the Markdown of FR-3.
