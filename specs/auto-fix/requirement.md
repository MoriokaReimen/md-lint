---
type: Requirement
title: Automatic fixing
description: Option --fix edits the input files to repair the few findings that have exactly one safe repair, then reports the findings that are left.
status: draft
generated: { by: claude-code/claude-fable-5-2, at: "2026-12-14T08:21:27Z" }
---

# Automatic fixing

## Summary
Option `--fix`. Some findings have exactly one repair that cannot change the meaning of the text.
With `--fix`, md-lint makes those repairs in the input files and then lints the files as usual, so the output lists only what is left for the writer.

Only six kinds of finding are fixed; every other finding is reported unchanged. The TUI starts the same fixes with a key (spec [tui](../tui/requirement.md) FR-88 to FR-90).

## Functional Requirements
- FR-1: With `--fix`, a lint run first fixes the input files (FR-2 to FR-8, FR-13 to FR-16) and then lints them as a run without `--fix` does. Stdout, the TODO file (spec [todo-output](../todo-output/requirement.md)) and the exit code describe the files after fixing.
- FR-2: A fix is made only for a finding that the same run without `--fix` would report, and only when the finding is one of these six kinds:
  - a variant of a term (spec [word-lint](../word-lint/requirement.md) FR-4);
  - a run of blank lines (spec [markup-noise](../markup-noise/requirement.md) FR-1);
  - `#` characters not followed by a space (spec [syntax-lint](../syntax-lint/requirement.md) FR-2);
  - a malformed task list marker (spec [gfm-lint](../gfm-lint/requirement.md) FR-1);
  - a task list marker not followed by a space (spec [gfm-lint](../gfm-lint/requirement.md) FR-2);
  - a bare URL (spec [gfm-lint](../gfm-lint/requirement.md) FR-4).

  A finding of a rule that does not run (contract C-11, C-26, C-28) and a finding in a file that `target` does not select (contract C-39) are not fixed.
- FR-3: The fix of a term variant replaces the variant at the finding's position with the preferred term.
- FR-4: When the text of the file at the position of a term-variant finding is not exactly the variant, no fix is made and the finding is reported.
- FR-5: The fix of a run of blank lines removes the last lines of the run, so that `max_blank_lines` lines of the run are left.
- FR-6: The fix of `#` characters not followed by a space inserts one space directly after the `#` characters.
- FR-7: Every fix of a file is made from the findings of one lint of the file as it was before fixing. A finding that appears only in the fixed file is reported and not fixed.
- FR-8: Fixing changes nothing outside the fixed places: every other byte, the line endings (contract C-9) and the end of the file stay as they were. A file without a fix is not written.
- FR-9: For each file it writes, md-lint prints `md-lint: fixed <path> (<n> fixes)` to stderr, where `<path>` is the displayed path (contract C-6) and `<n>` is the number of fixes made in the file. The lines are in contract C-7 order.
- FR-10: When a fixed file cannot be written, md-lint prints `md-lint: <path>: <reason>` to stderr, where `<reason>` is the operating system's error description without an `(os error N)` suffix. The file is then linted as it is on disk, the other files are still fixed and linted, and the exit code is 2.
- FR-11: `--fix` together with `--init` or `--list-rules` changes no input file.
- FR-12: A term variant inside a URL or an email address is not fixed, and its finding is reported. A variant is inside one when the run of non-whitespace characters around it on its line contains `://` or `@`.
- FR-13: The fix of a malformed task list marker replaces the marker with `[x]` when it contains `x`, with `[X]` when it contains `X`, and with `[ ]` otherwise.
- FR-14: The fix of a task list marker not followed by a space inserts one space directly after the marker.
- FR-15: The fix of a bare URL inserts `<` directly before the URL and `>` directly after it.
- FR-16: A bare URL that contains a character outside ASCII or one of the characters `\`, `&`, `>` and `|` is not fixed; its finding is reported.

## Acceptance Criteria
In these criteria `<terms>` stands for the configuration `"[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\"]\n"` in `.md-lint.toml`.

### Single fixes
- AC-1 (FR-1, FR-3, FR-9): Given `<terms>` and `a.md` = `"# A\n\nUse Github and Github.\n"`. When `md-lint --fix --rule word-lint a.md`, then:
  - `a.md` is `"# A\n\nUse GitHub and GitHub.\n"`;
  - stdout is empty;
  - stderr is `md-lint: fixed a.md (2 fixes)`;
  - exit code is 0.
- AC-2 (FR-5): Given an empty `.md-lint.toml` and `a.md` = `"# A\n\n\n\n\nText.\n"`, when `md-lint --fix --rule markup-noise a.md`, then:
  - `a.md` is `"# A\n\n\nText.\n"`;
  - stdout is empty;
  - stderr is `md-lint: fixed a.md (1 fixes)`;
  - exit code is 0.
- AC-3 (FR-5): Given `.md-lint.toml` = `"[rules.markup-noise]\nmax_blank_lines = 1\n"` and `a.md` = `"# A\n\n  \n\nText.\n"`, when `md-lint --fix --rule markup-noise a.md`, then `a.md` is `"# A\n\nText.\n"` and exit code is 0.
- AC-4 (FR-6): Given an empty `.md-lint.toml` and `a.md` = `"# A\n\n##B\n"`, when `md-lint --fix --rule syntax-lint a.md`, then:
  - `a.md` is `"# A\n\n## B\n"`;
  - stdout is empty;
  - stderr is `md-lint: fixed a.md (1 fixes)`;
  - exit code is 0.

### Findings that are not fixed
- AC-5 (FR-2): Given `<terms>` and `a.md` = `"# A\n\nUse Github.\n"`, when `md-lint --fix --rule heading-hierarchy a.md`, then:
  - `a.md` is unchanged;
  - stdout is empty;
  - stderr is empty;
  - exit code is 0.
- AC-6 (FR-2): Given `.md-lint.toml` = `<terms>` followed by `"\n[rules.word-lint]\nenabled = false\n"` and `a.md` = `"# A\n\nUse Github.\n"`, when `md-lint --fix a.md`, then `a.md` is unchanged and stderr is empty.
- AC-7 (FR-2): Given `.md-lint.toml` = `"target = [\"b.md\"]\n"` followed by `<terms>` and `a.md` = `"# A\n\nUse Github.\n"`, when `md-lint --fix --rule word-lint a.md`, then:
  - `a.md` is unchanged;
  - stdout is empty;
  - stderr is empty;
  - exit code is 0.

### Output and TODO file
- AC-8 (FR-1): Given `<terms>` and `a.md` = `"# A\n### Github\n"`, when `md-lint --fix --rule word-lint --rule heading-hierarchy a.md`, then:
  - `a.md` is `"# A\n### GitHub\n"`;
  - stdout is `a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]`;
  - stderr is `md-lint: fixed a.md (1 fixes)`;
  - exit code is 1.
- AC-9 (FR-1): Given `<terms>`, `a.md` = `"# A\n### Github\n"` and an empty directory `out`, when `md-lint --fix --rule word-lint --rule heading-hierarchy --todo-file out/tasks.md a.md`, then `out/tasks.md` is `"# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n"`.

### Fix positions and file bytes
- AC-10 (FR-4): Given `.md-lint.toml` = `"[[terms]]\npreferred = \"X\"\nvariants = [\"A&B\"]\n"` and `a.md` = `"# A\n\nUse A&amp;B.\n"`, when `md-lint --fix --rule word-lint a.md`, then:
  - `a.md` is unchanged;
  - stdout is `a.md:3:5: warning: 'A&B' should be 'X' [word-lint]`;
  - stderr is empty;
  - exit code is 0.
- AC-11 (FR-7): Given `<terms>` and `a.md` = `"#Github\n"`, when `md-lint --fix --rule word-lint --rule syntax-lint a.md`, then:
  - `a.md` is `"# GitHub\n"`;
  - stdout is empty;
  - stderr is `md-lint: fixed a.md (2 fixes)`;
  - exit code is 0.
- AC-12 (FR-8): Given `<terms>` and `a.md` = `"# A\r\n\r\nUse Github.\r\n\r\n\r\n\r\n\r\nEnd"`, when `md-lint --fix --rule word-lint --rule markup-noise a.md`, then `a.md` is `"# A\r\n\r\nUse GitHub.\r\n\r\n\r\nEnd"` and stderr is `md-lint: fixed a.md (2 fixes)`.

### Multiple files and write errors
- AC-13 (FR-8, FR-9): Given `<terms>`, `a.md` = `"# A\n\nUse Github.\n"`, `b.md` = `"# B\n\nUse GitHub.\n"` and `c.md` = `"# C\n\nGithub\n"`. When `md-lint --fix --rule word-lint c.md b.md a.md`, then:
  - stderr is the two lines `md-lint: fixed c.md (1 fixes)` and `md-lint: fixed a.md (1 fixes)` in this order;
  - the modification time of `b.md` is unchanged;
  - exit code is 0.
- AC-14 (FR-10): Given `<terms>`, `a.md` = `"# A\n\nUse Github.\n"` made read-only and `b.md` = `"# B\n\nUse Github.\n"`, when `md-lint --fix --rule word-lint a.md b.md` runs as a user who is not root on Unix, then:
  - stderr is the two lines `md-lint: a.md: Permission denied` and `md-lint: fixed b.md (1 fixes)` in this order;
  - stdout is `a.md:3:5: warning: 'Github' should be 'GitHub' [word-lint]`;
  - `a.md` is unchanged and `b.md` is `"# B\n\nUse GitHub.\n"`;
  - exit code is 2.

### Other options and term variants in URLs
- AC-15 (FR-11): Given `<terms>` and `a.md` = `"# A\n\nUse Github.\n"`, when `md-lint --fix --list-rules a.md`, then `a.md` is unchanged and exit code is 0. When `md-lint --fix --init --config new.toml a.md`, then `a.md` is unchanged and exit code is 0.
- AC-16 (FR-12): Given `<terms>` and `a.md` = `"# A\n\nSee <https://example.com/Github/x> and https://example.com/Github/y and <Github@example.com> and Github.\n"`, when `md-lint --fix --rule word-lint a.md`, then:
  - `a.md` is `"# A\n\nSee <https://example.com/Github/x> and https://example.com/Github/y and <Github@example.com> and GitHub.\n"`;
  - stdout is the three lines `a.md:3:26: warning: 'Github' should be 'GitHub' [word-lint]`, `a.md:3:60: warning: 'Github' should be 'GitHub' [word-lint]` and `a.md:3:74: warning: 'Github' should be 'GitHub' [word-lint]`;
  - stderr is `md-lint: fixed a.md (1 fixes)`;
  - exit code is 0.

### GFM fixes
- AC-17 (FR-13, FR-14): Given an empty `.md-lint.toml` and `a.md` = `"- [] a\n- [ X ] b\n- [ x] c\n- [x]d\n"`, when `md-lint --fix --rule gfm-lint a.md`, then:
  - `a.md` is `"- [ ] a\n- [X] b\n- [x] c\n- [x] d\n"`;
  - stdout is empty;
  - stderr is `md-lint: fixed a.md (4 fixes)`;
  - exit code is 0.
- AC-18 (FR-15): Given an empty `.md-lint.toml` and `a.md` = `"See https://example.com/a. And (https://example.com/b) too.\n"`, when `md-lint --fix --rule gfm-lint a.md`, then:
  - `a.md` is `"See <https://example.com/a>. And (<https://example.com/b>) too.\n"`;
  - stdout is empty;
  - stderr is `md-lint: fixed a.md (2 fixes)`;
  - exit code is 0.
- AC-19 (FR-16): Given an empty `.md-lint.toml` and `a.md` = `"See https://example.com/あ\n"`, when `md-lint --fix --rule gfm-lint a.md`, then:
  - `a.md` is unchanged;
  - stdout is `a.md:1:5: warning: bare URL is a link only in GFM [gfm-lint]`;
  - stderr is empty;
  - exit code is 0.
- AC-20 (FR-16): Given an empty `.md-lint.toml` and `a.md` = `"See https://example.com/a?b=1&amp;c=2 and https://example.com/a\\_b and https://example.com/a>b here\n"` (the second URL is `https://example.com/a\_b`), when `md-lint --fix --rule gfm-lint a.md`, then:
  - `a.md` is unchanged;
  - stdout is the three lines `a.md:1:5: warning: bare URL is a link only in GFM [gfm-lint]`, `a.md:1:43: warning: bare URL is a link only in GFM [gfm-lint]` and `a.md:1:72: warning: bare URL is a link only in GFM [gfm-lint]`;
  - stderr is empty;
  - exit code is 0.
- AC-21 (FR-15, FR-16): Given an empty `.md-lint.toml` and `a.md` = `"| a | b |\n|---|---|\n| https://example.com/a| x |\n\nSee https://example.com/*a* here.\n"`, when `md-lint --fix --rule gfm-lint a.md`, then:
  - `a.md` is `"| a | b |\n|---|---|\n| https://example.com/a| x |\n\nSee <https://example.com/>*a* here.\n"`;
  - stdout is `a.md:3:3: warning: bare URL is a link only in GFM [gfm-lint]`;
  - stderr is `md-lint: fixed a.md (1 fixes)`;
  - exit code is 0.

## Out of Scope
- Fixing any finding not listed in FR-2.
- Repeating fixes until no fixable finding is left.
- A dry run that shows the fixes without writing, and backup copies of the fixed files.
- Choosing by option or configuration which kinds of finding are fixed.
