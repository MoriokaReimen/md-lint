---
type: Requirement
title: Default configuration file generation
description: Option --init, or a finished lint run, writes the default .md-lint.toml when it does not exist yet.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-14T00:00:00Z" }
---

# Default configuration file generation

## Summary
Option `--init`.
Writes a commented configuration file that lists every rule with its default options, so a user can start editing settings without looking them up.
A lint run also writes it to the current directory when it is missing, so every project gets an editable configuration after its first run.

## Functional Requirements
- FR-1: With `--init`, md-lint writes the default configuration to `.md-lint.toml` in the current directory, prints `md-lint: created <FILE>` to stderr, and exits with code 0 without linting.
- FR-2: With `--init --config <FILE>`, the default configuration is written to `<FILE>` instead.
- FR-3: The default configuration is byte-for-byte the `.md-lint.toml` file at the repository root, embedded in the binary at build time. It is a valid configuration (contract C-26, C-27).
- FR-4: When the target file already exists, md-lint leaves it unchanged, prints `md-lint: <FILE>: already exists` to stderr, and exits with code 2.
- FR-5: When the target file cannot be written, md-lint prints `md-lint: <FILE>: <reason>` to stderr, where `<reason>` is the operating system's error description without an `(os error N)` suffix, and exits with code 2.
- FR-6: `--init` needs no PATH; any PATH given is ignored and no file is linted.
- FR-7: (removed)
- FR-8: After a lint run without `--config` whose exit code is 0 or 1, when `.md-lint.toml` does not exist in the current directory, md-lint writes the default configuration (FR-3) to `.md-lint.toml`.
- FR-9: When FR-8 writes the file, md-lint prints `md-lint: created .md-lint.toml` to stderr after the findings and after any TODO file is written. The exit code is unchanged.
- FR-10: No configuration file is written by a lint run with `--config`, by a lint run whose exit code is 2, or by `--list-rules` or `--tui`. An existing `.md-lint.toml` is never changed.
- FR-11: When FR-8 cannot write the file, md-lint prints `md-lint: .md-lint.toml: <reason>` to stderr, with `<reason>` as in FR-5, and exits with code 2.

## Acceptance Criteria
- AC-1 (FR-1, FR-3): Given an empty directory, when `md-lint --init`, then stdout is empty and stderr is `md-lint: created .md-lint.toml`. The exit code is 0, and `.md-lint.toml` equals the repository's `.md-lint.toml`.
- AC-2 (FR-2): Given an empty directory `conf`, when `md-lint --init --config conf/lint.toml`, then exit code is 0 and stderr is `md-lint: created conf/lint.toml`. In addition, `conf/lint.toml` equals the repository's `.md-lint.toml` and `.md-lint.toml` does not exist.
- AC-3 (FR-4): Given `.md-lint.toml` = `"old\n"`, when `md-lint --init`, then stderr is `md-lint: .md-lint.toml: already exists` and exit code is 2. The file `.md-lint.toml` is still `"old\n"`.
- AC-4 (FR-5): Given no directory `missing`, when `md-lint --init --config missing/lint.toml`, then stderr is `md-lint: missing/lint.toml: No such file or directory` and exit code is 2.
- AC-5 (FR-6): Given `a.md` = `"# A\n### B\n"`, when `md-lint --init a.md`, then stdout is empty and exit code is 0. The file `.md-lint.toml` exists.
- AC-6 (FR-3): Given the file written by `md-lint --init` and `a.md` = `"# A\n## B\n"`, when `md-lint --rule heading-hierarchy a.md`, then exit code is 0 and stderr is empty.
- AC-7: (removed)
- AC-8 (FR-8, FR-9): Given an empty directory and `a.md` = `"# A\n## B\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is empty and stderr is `md-lint: created .md-lint.toml`. The exit code is 0 and `.md-lint.toml` equals the repository's `.md-lint.toml`.
- AC-9 (FR-8, FR-9): Given an empty directory and `a.md` = `"# A\n### B\n"`, when `md-lint --rule heading-hierarchy a.md`, then stdout is empty because the default configuration has no `target` key (contract C-39). Stderr is `md-lint: created .md-lint.toml` and exit code is 0. `.md-lint.toml` exists.
- AC-10 (FR-10): Given `.md-lint.toml` = `""` and `a.md` = `"# A\n## B\n"`, when `md-lint --rule heading-hierarchy a.md`, then stderr is empty, exit code is 0 and `.md-lint.toml` is still `""`.
- AC-11 (FR-10): Given an empty directory `conf`, `conf/lint.toml` = `""` and `a.md` = `"# A\n## B\n"`, when `md-lint --config conf/lint.toml --rule heading-hierarchy a.md`, then stderr is empty and exit code is 0. `.md-lint.toml` does not exist.
- AC-12 (FR-10): Given an empty directory, when `md-lint --rule heading-hierarchy missing.md`, then stderr is `md-lint: missing.md: No such file or directory`, exit code is 2 and `.md-lint.toml` does not exist.
- AC-13 (FR-10): Given an empty directory, when `md-lint --list-rules`, then exit code is 0 and `.md-lint.toml` does not exist.
- AC-14 (FR-11): Given a directory `.md-lint.toml` cannot be created in (a read-only directory) and `a.md` = `"# A\n## B\n"` in it, when `md-lint --rule heading-hierarchy a.md`, then stderr is `md-lint: .md-lint.toml: Permission denied` and exit code is 2.

## Out of Scope
- Writing the preset terms (spec config-dictionary FR-7); the TUI adds them (spec tui FR-66 to FR-69).
- A `--force` option to overwrite an existing file.
- Reading or migrating a `md-lint.toml` file without the leading dot.
- Interactive prompts.
