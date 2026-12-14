---
type: Contract
title: App-wide contract
description: CLI conventions, output format, exit codes and configuration that every md-lint rule must follow.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-14T00:00:00Z" }
---

# App-wide contract

## Summary
Rules shared by every feature: how to invoke md-lint, how it prints findings and which exit code it returns.
They also cover how md-lint is configured.
Each feature spec defines one rule; its rule ID is the feature name.

## Requirements

### Input
- C-1: Input Markdown files are written in Japanese or English. Every rule handles both.
- C-2: Dictionary and configuration files use TOML.
- C-3: The command line is `md-lint [OPTIONS] <PATH>...`. Each PATH is a file or a directory.
- C-4: A file named on the command line is linted whatever its extension.
- C-5: A directory is searched recursively for files whose name ends in `.md`. Entries whose name starts with `.` are skipped.
- C-6: A file found in a directory is displayed as the directory argument joined to its relative path with `/` (e.g. `docs/guide/a.md` for argument `docs`). A file named on the command line is displayed exactly as given.
- C-7: Files are linted in command-line order. Files found in one directory are linted in byte-wise order of their displayed path.
- C-8: With no PATH, md-lint prints a usage message to stderr and exits with code 2.
- C-9: Line endings are LF or CRLF. A trailing CR is not part of the line.

### Rules and options
- C-10: Every rule is enabled by default.
- C-11: `--rule <RULE-ID>` may be given more than once. When given, only the named rules run.
- C-42: `--fix` makes a lint run edit the input files before it lints them (spec [auto-fix](auto-fix/requirement.md)). Without `--fix`, md-lint never changes an input file.
- C-12: An unknown rule ID in `--rule` prints `md-lint: unknown rule '<RULE-ID>'` to stderr and exits with code 2 without linting.

### Output
- C-13: Each finding is printed to stdout on one line: `<path>:<line>:<column>: <severity>: <message> [<rule-id>]`.
- C-14: `<severity>` is `error` or `warning`. Each feature spec gives the default severity of every finding it defines.
- C-15: `<line>` is 1-based and counts every line of the original file, frontmatter included.
- C-16: `<column>` is 1-based and counts Unicode scalar values (characters), not bytes.
- C-17: Findings are ordered by file (C-7), then line and then column. Ties are ordered by rule ID, then message.
- C-18: With no findings, stdout is empty.

### Exit codes
- C-19: Exit code is 0 when no finding has severity `error`.
- C-20: Exit code is 1 when at least one finding has severity `error` and no runtime error occurred.
- C-21: Exit code is 2 on a runtime error. A runtime error wins over findings.
- C-22: A PATH that does not exist prints `md-lint: <path>: No such file or directory` to stderr. The other paths are still linted, and the exit code is 2.
- C-23: A file that is not valid UTF-8 prints `md-lint: <path>: invalid UTF-8` to stderr. The other paths are still linted, and the exit code is 2.

### Configuration
- C-24: `--config <FILE>` names the configuration file. Without it, `.md-lint.toml` in the current directory is used if it exists. Otherwise every rule uses its defaults, and a lint run then creates `.md-lint.toml` (spec [init](init/requirement.md) FR-8 to FR-11).

  An acceptance criterion in a feature spec that does not mention `.md-lint.toml` assumes `.md-lint.toml` = `"target = [\"**\"]\n"` exists, so every file is linted (C-39), a lint run writes no file and prints no `created` line.
- C-25: A `--config` file that does not exist prints `md-lint: <file>: No such file or directory` to stderr and exits with code 2 without linting.
- C-26: Each rule is configured in a table `[rules.<rule-id>]`. Every rule accepts two keys:
  - `enabled` (boolean, default `true`).
  - `severity` (`"error"` or `"warning"`). When set, it replaces the severity of every finding of that rule.

  Rule-specific keys are defined in each feature spec. Besides `rules`, the only top-level keys are these:
  - the dictionary tables `[[terms]]` and `[[acronyms]]` (spec [config-dictionary](config-dictionary/requirement.md));
  - `target` (C-39).
- C-27: A configuration is invalid when any of these holds:
  - it is not valid TOML;
  - it names an unknown rule;
  - it has an unknown key;
  - it has a value of the wrong type.

  An invalid configuration prints `md-lint: <file>: invalid config: <detail>` to stderr and exits with code 2 without linting. For an unknown rule `<detail>` is `unknown rule '<rule-id>'`; for an unknown key it is `unknown key '<dotted.key>'`.
- C-28: `--rule` (C-11) runs a rule even when the configuration sets `enabled = false` for it.
- C-39: The configuration may have a top-level key `target`, an array of strings (spec [target](target/requirement.md)). A file (C-4, C-5) is linted, and counts as linted, only when `target` selects it. A file that `target` does not select is not linted and does not count as linted. Without a `target` key, or with an empty array, no file is linted.

  `target` selects a file when its displayed path (C-6) with every leading `./` removed, `<p>`, matches an entry with every leading `./` removed and then every trailing `/` removed, `<e>`:
  - `<p>` matches `<e>` as a glob pattern: `*` and `?` match within one path segment, `**` matches across directories, `[...]` is a character class, `{a,b}` matches either alternative and `\` escapes the next character. An entry without these characters matches only the identical path. No other path normalization is done.
  - or `<p>` matches the glob pattern `<e>/**`, so an entry that names a directory selects every file below it;
  - or `<e>` is `.` or empty, which selects every file.
- C-40: A `target` value that is not an array of strings makes the configuration invalid (C-27) with `<detail>` = `invalid value for 'target': expected array of strings`.
- C-41: A `target` entry that is not a valid glob pattern makes the configuration invalid (C-27) with `<detail>` = `invalid pattern in 'target': '<entry>'`.
- C-43: This applies to an acceptance criterion in a feature spec other than specs [target](target/requirement.md), [init](init/requirement.md) and [tui](tui/requirement.md). When such a criterion gives the text of `.md-lint.toml` without a `target` key, it reads as if that text started with the line `target = ["**"]`.

### Execution
- C-34: md-lint runs on a tokio multi-thread runtime (`#[tokio::main]`).
- C-35: Input files are read with `tokio::fs`, and the per-file rules of each file run in a separate `tokio::task::spawn_blocking` task, so files are read and linted in parallel.
- C-36: At most `std::thread::available_parallelism()` lint tasks run at the same time.
- C-37: Rules that need more than one file (e.g. `duplicate-section`, `link-integrity` anchors in other files) run after every input file has been read and parsed.
- C-38: Parallel execution never changes results: stdout, stderr, the TODO file and the exit code are byte-identical to a run that lints the files one by one. Findings follow C-17 order, and runtime error messages (C-22, C-23) are printed in C-7 order.

### Document model
- C-29: Frontmatter is a block that starts on line 1 with a line that is exactly `---` (YAML) or `+++` (TOML). It ends at the next line that is exactly the same delimiter. Only rules that say so read frontmatter; all others treat the Markdown body after it as the document.
- C-30: Prose is the text of paragraphs, headings, list items, block quotes and table cells. These are not prose:
  - code spans, fenced code blocks and indented code blocks;
  - HTML blocks and inline HTML;
  - link and image destinations;
  - frontmatter.

  A rule that inspects text inspects only prose unless its spec overrides this rule.
- C-31: A sentence is a run of prose that ends at one of these:
  - `。`, `！`, `？`, `!` or `?`;
  - `.` followed by whitespace;
  - the end of a paragraph, heading, list item or table cell.

  A sentence's position is the position of its first non-whitespace character.
- C-32: A heading's section is the heading and every line after it up to the next heading of any level, or the end of the file. Its body is that range without the heading line.
- C-33: Phrase matching in a rule is case-insensitive for ASCII letters. An English phrase matches only at word boundaries; a Japanese phrase matches anywhere.

## Conventions for feature specs
- In acceptance criteria, file contents are written as a quoted string where `\n` is a line feed, e.g. `"# A\n### B\n"`.
- Each command runs in a temporary directory that holds only the files the criterion names.
- Criteria use `--rule <feature-name>` so other rules do not add findings.

## Out of Scope
- Output formats other than C-13 (JSON, SARIF).
- Inline comments that disable rules.
- Reading Markdown from stdin.
