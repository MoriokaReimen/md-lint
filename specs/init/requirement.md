---
type: Requirement
title: Default configuration file generation
description: Option --init writes the default md-lint.toml when it does not exist yet.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-13T01:23:46Z" }
---

# Default configuration file generation

## Summary
Option `--init`.
Writes a commented configuration file that lists every rule with its default options, so a user can start editing settings without looking them up.
A normal lint run never writes a configuration file; contract C-24 is unchanged.

## Functional Requirements
- FR-1: With `--init`, md-lint writes the default configuration to `md-lint.toml` in the current directory, prints `md-lint: created <FILE>` to stderr, and exits with code 0 without linting.
- FR-2: With `--init --config <FILE>`, the default configuration is written to `<FILE>` instead.
- FR-3: The default configuration is byte-for-byte the `md-lint.toml` file at the repository root, embedded in the binary at build time. It is a valid configuration (contract C-26, C-27).
- FR-4: When the target file already exists, md-lint leaves it unchanged, prints `md-lint: <FILE>: already exists` to stderr, and exits with code 2.
- FR-5: When the target file cannot be written, md-lint prints `md-lint: <FILE>: <reason>` to stderr, where `<reason>` is the operating system's error description without an `(os error N)` suffix, and exits with code 2.
- FR-6: `--init` needs no PATH; any PATH given is ignored and no file is linted.
- FR-7: Without `--init`, no configuration file is written.

## Acceptance Criteria
- AC-1 (FR-1, FR-3): Given an empty directory, when `md-lint --init`, then stdout is empty and stderr is `md-lint: created md-lint.toml`. The exit code is 0, and `md-lint.toml` equals the repository's `md-lint.toml`.
- AC-2 (FR-2): Given an empty directory `conf`, when `md-lint --init --config conf/lint.toml`, then exit code is 0 and stderr is `md-lint: created conf/lint.toml`. In addition, `conf/lint.toml` equals the repository's `md-lint.toml` and `md-lint.toml` does not exist.
- AC-3 (FR-4): Given `md-lint.toml` = `"old\n"`, when `md-lint --init`, then stderr is `md-lint: md-lint.toml: already exists` and exit code is 2. The file `md-lint.toml` is still `"old\n"`.
- AC-4 (FR-5): Given no directory `missing`, when `md-lint --init --config missing/lint.toml`, then stderr is `md-lint: missing/lint.toml: No such file or directory` and exit code is 2.
- AC-5 (FR-6): Given `a.md` = `"# A\n### B\n"`, when `md-lint --init a.md`, then stdout is empty and exit code is 0. The file `md-lint.toml` exists.
- AC-6 (FR-3): Given the file written by `md-lint --init` and `a.md` = `"# A\n## B\n"`, when `md-lint --rule heading-hierarchy a.md`, then exit code is 0 and stderr is empty.
- AC-7 (FR-7): Given an empty directory and `a.md` = `"# A\n## B\n"`, when `md-lint --rule heading-hierarchy a.md`, then `md-lint.toml` does not exist.

## Out of Scope
- Writing the preset terms (spec config-dictionary FR-7); the TUI adds them (spec tui FR-66 to FR-69).
- A `--force` option to overwrite an existing file.
- Interactive prompts.
