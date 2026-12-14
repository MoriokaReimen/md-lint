---
type: Requirement
title: Lint targets in the configuration
description: The configuration key target names the files and directories md-lint lints; the exclude key is gone.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-14T00:00:00Z" }
---

# Lint targets in the configuration

## Summary
The top-level configuration key `target` (contract C-39 to C-41) chooses which of the files under the PATH arguments are linted.
Only the files it selects are linted; without it no file is linted.
It replaces the former `exclude` key.

## Functional Requirements
- FR-1: A lint run lints only the files that `target` selects (contract C-39). This holds for a file named on the command line too.
- FR-2: When the configuration has no `target` key, or `target = []`, a lint run lints no file. Stdout is empty and, without a runtime error, the exit code is 0.
- FR-3: An entry that names a directory selects every file below it (contract C-39).
- FR-4: `exclude` is not a configuration key. A configuration that has it is invalid (contract C-27) with `<detail>` = `unknown key 'exclude'`.
- FR-5: A PATH that does not exist is still reported as contract C-22 says, whatever `target` holds.
- FR-6: `--fix` (spec [auto-fix](../auto-fix/requirement.md)) fixes only the files that `target` selects.

## Acceptance Criteria
In these criteria each named file is `"# A\n### B\n"` unless stated otherwise, and `<hh>` stands for `error: heading level skipped (1 -> 3) [heading-hierarchy]`.

- AC-1 (FR-2, FR-1): Given `a.md` and `.md-lint.toml` = `""`, when `md-lint --rule heading-hierarchy a.md`, then stdout and stderr are empty and exit code is 0.
- AC-2 (FR-2): Given `a.md` and `.md-lint.toml` = `"target = []\n"`, when `md-lint --rule heading-hierarchy .`, then stdout is empty, stderr is empty and exit code is 0.
- AC-3 (FR-1): Given `a.md`, `docs/b.md` and `.md-lint.toml` = `"target = [\"a.md\"]\n"`, when `md-lint --rule heading-hierarchy .`, then stdout is `./a.md:2:1: <hh>` and exit code is 1. When `md-lint --rule heading-hierarchy docs`, then stdout is empty and exit code is 0.
- AC-4 (FR-3): Given `.md-lint.toml` = `"target = [\"docs\"]\n"` and the files `a.md`, `docs/b.md` and `docs/sub/c.md`, when `md-lint --rule heading-hierarchy .`, then stdout is the two lines `./docs/b.md:2:1: <hh>` and `./docs/sub/c.md:2:1: <hh>`. The exit code is 1.
- AC-5 (FR-3): Given the files of AC-4 and `.md-lint.toml` = `"target = [\"docs/\"]\n"`, when `md-lint --rule heading-hierarchy .`, then stdout is the same as in AC-4 and exit code is 1.
- AC-6 (FR-1, contract C-39): Given the files of AC-4 and `.md-lint.toml` = `"target = [\"./*.md\", \"docs/**/c.md\"]\n"`, when `md-lint --rule heading-hierarchy .`, then stdout is the two lines `./a.md:2:1: <hh>` and `./docs/sub/c.md:2:1: <hh>`. The exit code is 1.
- AC-7 (FR-1, contract C-39): Given the files of AC-4 and `.md-lint.toml` = `"target = [\".\"]\n"`, when `md-lint --rule heading-hierarchy .`, then stdout is three lines. They are for `./a.md`, `./docs/b.md` and `./docs/sub/c.md`, in this order. The exit code is 1.
- AC-8 (contract C-40): Given `a.md` and `.md-lint.toml` = `"target = \"a.md\"\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: invalid value for 'target': expected array of strings` and exit code is 2.
- AC-9 (contract C-41): Given `a.md` and `.md-lint.toml` = `"target = [\"[a.md\"]\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: invalid pattern in 'target': '[a.md'` and exit code is 2.
- AC-10 (FR-4): Given `a.md` and `.md-lint.toml` = `"exclude = [\"a.md\"]\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: unknown key 'exclude'` and exit code is 2.
- AC-11 (FR-5): Given `.md-lint.toml` = `""`, when `md-lint missing.md`, then stderr is `md-lint: missing.md: No such file or directory` and exit code is 2.
- AC-12 (FR-6): Given `.md-lint.toml` = `"target = [\"b.md\"]\n"` and the files `a.md` and `b.md` each `"# A\n\n##B\n"`, when `md-lint --fix --rule syntax-lint a.md b.md`, then `a.md` is unchanged and `b.md` is `"# A\n\n## B\n"`. Stdout is empty and exit code is 0.

## Out of Scope
- Reading `exclude` from older configuration files or migrating it to `target`.
- A warning when `target` selects no file.
- Negated (`!`) entries.
