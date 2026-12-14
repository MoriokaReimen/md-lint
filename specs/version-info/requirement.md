---
type: Requirement
title: Version and git hash
description: Show the version of md-lint together with the git commit it was built from, in the CLI and the TUI, so every release can be traced to its source.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-14T09:00:00Z" }
---

# Version and git hash

## Summary
Release builds must be traceable to the commit they were built from.
md-lint records the short git hash of its source at build time (a Cargo build script) and shows it next to the version, both in `--version` and in the TUI.

## Functional Requirements
- FR-1: The version string is `<version> (<hash>)`.
  - `<version>` is the `version` in `Cargo.toml`.
  - `<hash>` is the first 7 hex characters of the git commit `HEAD` at build time, in lower case.
  - When tracked files had uncommitted changes at build time, `<hash>` ends with `-dirty`. Untracked files do not count.
  - When git or the repository is not available at build time, `<hash>` is `unknown`. The build does not fail.
- FR-2: `-V` or `--version` prints `md-lint <version string>` (FR-1) and a newline to stdout, with nothing on stderr, and exits with code 0. This replaces the output of spec [cui](../cui/requirement.md) FR-3.
- FR-3: The TUI shows `md-lint <version string>` (FR-1) right-aligned on the tab-bar line (spec [tui](../tui/requirement.md) FR-9), in every tab. The tab labels and the ` *` marker keep their place on the left.

## Acceptance Criteria
- AC-1 (FR-1, FR-2): Given `Cargo.toml` version `0.2.0`, when `md-lint --version`, then stdout matches `^md-lint 0\.2\.0 \(([0-9a-f]{7}(-dirty)?|unknown)\)\n$`, stderr is empty and the exit code is 0.
- AC-2 (FR-1): Given the build ran inside the git repository, when `md-lint --version`, then the hash in stdout, without `-dirty`, equals the output of `git rev-parse --short=7 HEAD`.
- AC-3 (FR-2): When `md-lint -V`, then stdout, stderr and exit code are the same as for `md-lint --version`.
- AC-4 (FR-3): Given an 80x24 terminal, when the TUI draws any of its three tabs, then the first screen line starts with the tab bar and ends with `md-lint <version string>` as its last characters.

## Out of Scope
- Build date, toolchain version, branch name or a full 40-character hash.
- A separate version command or TUI key; the version only appears where FR-2 and FR-3 say.
- Changes to `--help` output.
