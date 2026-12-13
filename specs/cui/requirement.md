---
type: Requirement
title: Command-line interface
description: Parse command-line arguments and provide help, version, rule listing and the switch into TUI mode.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:21:19Z" }
---

# Command-line interface

## Summary
The non-interactive mode of md-lint. It parses the command line with `clap` (derive API) and decides what to run: lint (contract C-3 to C-28), help, version, the rule list, or the TUI (spec [tui](../tui/requirement.md)). This spec adds the commands that are not lint runs and states the exact usage error.

## Functional Requirements
- FR-1: The command line is parsed with `clap` using its derive API.
- FR-2: `-h` or `--help` prints help to stdout and exits with code 0. The help starts with the line `Usage: md-lint [OPTIONS] [PATH]...` and lists every option: `--config <FILE>`, `--rule <RULE-ID>`, `--todo`, `--todo-file <FILE>`, `--list-rules`, `--tui`, `--init`, `-h, --help` and `-V, --version`.
- FR-3: `-V` or `--version` prints `md-lint <version>` to stdout, where `<version>` is the `version` in `Cargo.toml`, and exits with code 0.
- FR-4: `--list-rules` prints every rule ID to stdout, one per line, in byte-wise order, and exits with code 0 without linting. PATH arguments are not needed.
- FR-5: In the `--list-rules` output, a rule whose configuration sets `enabled = false` is followed by ` (disabled)`.
- FR-6: Without PATH and without `--list-rules`, `--tui`, `--init`, `--help` or `--version`, md-lint prints `md-lint: no input paths` and then the line `Usage: md-lint [OPTIONS] [PATH]...` to stderr and exits with code 2 (refines contract C-8).
- FR-7: An unknown option prints clap's error message to stderr and exits with code 2.
- FR-8: `--tui` starts TUI mode (spec [tui](../tui/requirement.md)) instead of a lint run.

## Acceptance Criteria
- AC-1 (FR-1, FR-2): When `md-lint --help`, then stdout starts with `Usage: md-lint [OPTIONS] [PATH]...`, contains each of `--config <FILE>`, `--rule <RULE-ID>`, `--todo`, `--todo-file <FILE>`, `--list-rules`, `--tui`, `-h, --help`, `-V, --version`, and exit code is 0.
- AC-2 (FR-2): When `md-lint -h`, then stdout starts with `Usage: md-lint [OPTIONS] [PATH]...` and exit code is 0.
- AC-3 (FR-3): Given `Cargo.toml` version `0.1.0`, when `md-lint --version`, then stdout is `md-lint 0.1.0` and exit code is 0.
- AC-4 (FR-4): Given an empty directory, when `md-lint --list-rules`, then stdout is
  ```
  acronym-definition
  code-table-integrity
  context-clarity
  duplicate-section
  freshness
  frontmatter
  heading-content-alignment
  heading-hierarchy
  link-integrity
  markup-noise
  paragraph-nesting
  redundant-expression
  secret-pattern
  section-size
  sentence-complexity
  sentence-lint
  syntax-lint
  word-lint
  ```
  and exit code is 0.
- AC-5 (FR-5): Given `md-lint.toml` = `"[rules.secret-pattern]\nenabled = false\n"`, when `md-lint --list-rules`, then the stdout line for `secret-pattern` is `secret-pattern (disabled)`, the other 17 lines are as in AC-4, and exit code is 0.
- AC-6 (FR-6): When `md-lint`, then stdout is empty, stderr is
  ```
  md-lint: no input paths
  Usage: md-lint [OPTIONS] [PATH]...
  ```
  and exit code is 2.
- AC-7 (FR-7): When `md-lint --bogus a.md`, then stdout is empty, stderr contains `--bogus`, and exit code is 2.
- AC-8 (FR-8): When `md-lint --tui` runs with stdin and stdout not connected to a terminal, then stderr is `md-lint: --tui needs a terminal` and exit code is 2 (spec tui FR-2).

## Out of Scope
- Colored output and a `--color` option.
- Shell completion scripts and man pages.
- Subcommands; every mode is selected by an option.
