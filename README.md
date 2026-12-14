# md-lint

![md-lint icon](assets/icon.svg)

A Markdown linter for documents that are read by both AI models and people.

md-lint checks Markdown written in Japanese or English. It reports problems that make a document hard for people to read or hard for an AI model to use.

Typical problems are broken structure, badly sized sections and token-wasting markup. It also finds unclear references, inconsistent terms, stale metadata and leaked secrets.

## Features

- 18 [rules](#rules) that check structure, syntax, prose, terms and secrets.
- Japanese and English text in every rule.
- Files are linted in parallel. Output order is always the same as in a sequential run.
- Each rule can be configured in a TOML file (`.md-lint.toml`).
- Optional TODO output: writes all findings to a Markdown task list.
- A terminal UI for editing the configuration, including its dictionary of terms and acronyms, and for running lint.

## Installation

You need a Rust toolchain that supports edition 2024 (Rust 1.85 or later).

```sh
cargo install --path .
```

Or build without installing. The binary is written to `target/release/md-lint`.

```sh
cargo build --release
```

## Usage

```text
md-lint [OPTIONS] [PATH]...
```

Each `PATH` is a file or a directory. A file named on the command line is linted whatever its extension. A directory is searched recursively for `.md` files. Names that start with `.` are skipped.

- `--config <FILE>`: Configuration file. The default is `.md-lint.toml` in the current directory, if it exists.
- `--rule <RULE-ID>`: Run only this rule. Repeat it to run more rules.
- `--todo`: Also write the findings to `todo-<time>.md` (local time, e.g. `todo-20261213T102030.md`) as a task list. The default configuration excludes `todo-*.md` from linting.
- `--todo-file <FILE>`: Write the task list to `FILE` instead of `todo-<time>.md`. Implies `--todo`.
- `--fix`: Before linting, fix the input files in place. It replaces term variants with the preferred term, cuts runs of blank lines down to `max_blank_lines`, and inserts the missing space after `#`. Every other finding is reported as usual.
- `--list-rules`: Print every rule ID and exit. Rules disabled in the configuration are marked `(disabled)`.
- `--tui`: Open the terminal user interface.
- `--init`: Write the default configuration to `.md-lint.toml` (or the `--config` file) and exit. Never overwrites an existing file.
- `-h`, `--help`: Print help.
- `-V`, `--version`: Print the version.

### Examples

```sh
# Lint one file
md-lint README.md

# Lint every .md file under docs/
md-lint docs

# Run only two rules
md-lint --rule heading-hierarchy --rule link-integrity docs

# Use a different configuration file and write a task list
md-lint --config ci/md-lint.toml --todo-file review.md docs
```

### Output

Each finding is printed to stdout on one line:

```text
<path>:<line>:<column>: <severity>: <message> [<rule-id>]
```

For example:

```text
a.md:3:1: error: heading level skipped (1 -> 3) [heading-hierarchy]
a.md:5:1: warning: context-dependent reference 'See above' [context-clarity]
a.md:7:1: warning: duplicate heading 'Title' (first at line 1) [duplicate-section]
```

Lines and columns start at 1. Lines include frontmatter. Columns count characters, not bytes. Findings are sorted by file, line, column, rule ID and message. With no findings, stdout is empty. Errors such as a missing file are printed to stderr as `md-lint: <message>`.

### Exit codes

| Code | Meaning |
|---|---|
| `0` | No finding has severity `error`. |
| `1` | At least one finding has severity `error`. |
| `2` | Runtime error. Examples: a missing path or unknown rule, a file that is not valid Unicode text, or an invalid configuration file. |

## Rules

Every rule is enabled by default.

- `acronym-definition`: Acronyms not expanded at their first use, and acronyms written in different forms.
- `code-table-integrity`: Unclosed code fences, code blocks without a language, table rows with the wrong number of cells, and runs of empty cells.
- `context-clarity`: Positional references such as "the table below" and deferred-judgment instructions that are unclear when a chunk is read alone.
- `duplicate-section`: Sibling headings with the same text, and sections with nearly identical bodies, within or across files.
- `freshness`: `updated` or `last_reviewed` dates that are too old or in the future, and body dates or versions newer than the frontmatter says.
- `frontmatter`: YAML or TOML frontmatter with syntax errors or missing required keys.
- `heading-content-alignment`: Headings with no content, and long top-level sections with no subheadings.
- `heading-hierarchy`: Skipped heading levels, multiple level-1 headings and empty headings.
- `link-integrity`: Relative links and images to missing local files, and anchors that match no heading.
- `markup-noise`: Blank-line runs and repeated decoration symbols. HTML tags, empty links or images, and large HTML comments.
- `paragraph-nesting`: Wall-of-text paragraphs and lists nested too deeply.
- `redundant-expression`: Wordy phrases that have a shorter form, overused など, and vague hedging words.
- `secret-pattern`: Strings that look like API keys, tokens or private keys. Home paths, email addresses, phone numbers or private IP (Internet Protocol) addresses.
- `section-size`: Sections too long (estimated tokens) or too short (lines) to make a useful chunk.
- `sentence-complexity`: Too many commas or double negation. A distant subject and predicate, chained passives or chained の modifiers.
- `sentence-lint`: Sentences that are too long: characters for Japanese, words for English.
- `syntax-lint`: Constructs that CommonMark 0.31.2 reads differently from what the writer most likely meant.
- `word-lint`: Variant spellings of the terms in the configuration file (for example `サーバ` instead of `サーバー`).

The full requirements of each rule, including its options and defaults, are in [`specs/<rule-id>/requirement.md`](specs/index.md).

## Configuration

md-lint reads `.md-lint.toml` from the current directory, or the file given with `--config`. Without a configuration file, every rule uses its defaults. Run `md-lint --init` to write a commented `.md-lint.toml` that lists every rule with its default options; it exits with code 2 if the file already exists.

A lint run without `--config` also writes this file when `.md-lint.toml` is missing, and prints `md-lint: created .md-lint.toml` to stderr.

Each rule is configured in a `[rules.<rule-id>]` table. Every rule accepts these keys:

- `enabled` (boolean, default `true`): turn the rule on or off. `--rule` runs a rule even when it is disabled here.
- `severity` (`"error"` or `"warning"`): replace the severity of every finding of the rule.

Other keys are rule-specific and are listed in each rule's spec.

```toml
[rules.section-size]
max_tokens = 1500
min_lines = 2

[rules.markup-noise]
enabled = false

[rules.secret-pattern]
severity = "error"
```

An unknown rule, an unknown key or a value of the wrong type is an error (exit code 2).

### Dictionary

The dictionary lives in the configuration file, next to the `[rules.<rule-id>]` tables: terms (`[[terms]]`) and acronyms (`[[acronyms]]`), both optional. There is no separate dictionary file.

```toml
[[terms]]
preferred = "サーバー"
variants = ["サーバ"]

[[terms]]
preferred = "GitHub"
variants = ["Github", "github"]

[[acronyms]]
name = "RAG"
expansion = "Retrieval-Augmented Generation"
```

`word-lint` reports each use of a variant, for example `'サーバ' should be 'サーバー'`. Matching is case-sensitive. Each term string can appear only once across all terms, and none may be empty. Without terms, `word-lint` reports nothing.

`acronym-definition` does not ask for a definition of the acronyms listed under `[[acronyms]]`. These add to its built-in list (`API`, `JSON`, `URL` and others). The rule has no options of its own. Each `name` must be 2 to 10 uppercase ASCII letters and digits, start with a letter and contain at least two letters. Each name can appear only once, and `expansion` must not be empty.

An invalid term or acronym makes the configuration invalid (exit code 2).

md-lint ships a preset dictionary of common terms:

- katakana words with a final long vowel (`サーバー`)
- kana and kanji spellings used in technical writing (`できる`)
- US English spellings (`color`)
- the official casing of technology names (`GitHub`)

The terminal UI writes it into a new configuration file and can add it to an existing one with `p`.

## TODO output

With `--todo` or `--todo-file`, md-lint also writes the findings as a Markdown task list, grouped by file. Stdout and the exit code do not change. An existing file is overwritten.

```markdown
# md-lint TODO

## a.md

- [ ] a.md:3:1: error: heading level skipped (1 -> 3) [heading-hierarchy]
- [ ] a.md:5:1: warning: context-dependent reference 'See above' [context-clarity]
```

## Terminal UI

`md-lint --tui [PATH]...` opens an interactive mode on the Lint tab. It needs a terminal of at least 80×24 and cannot be combined with `--rule`, `--todo`, `--todo-file` or `--fix`. If the configuration file does not exist yet, the TUI starts with the preset terms and creates the file when you save.

- `[1] Lint`: `r` lints the given paths with the current settings, saved or not. `Up`/`Down` scroll the results. `t` writes the results to `todo-<time>.md`. `F` fixes the files in place as `--fix` does, after a confirmation, and lints them again.
- `[2] Dictionary`: The terms box is on the left and the acronyms box on the right. `h`/`Left` and `l`/`Right` switch between them. In the focused box, `a` adds an entry, `e` edits the selected entry and `d` deletes it. Separate variants with `,` or `、`. `p` adds the preset terms that share no spelling with the existing terms.
- `[3] Config`: `Up`/`Down` select a rule, `Space` toggles it, `s` cycles its severity through `default`, `error` and `warning`. `Enter` moves to its options, where `Enter` edits an option, `x` resets it to the default and `Esc` goes back.

Global keys: `1`, `2`, `3`, `Tab` and `Shift+Tab` switch tabs. `Ctrl+S` saves. `Esc` closes an input. `q` or `Ctrl+C` quits; with unsaved changes, md-lint asks whether to save first. Saving keeps the comments and key order of the configuration file.

## Development

The requirements of each feature are in [`specs/`](specs/index.md). [`CLAUDE.md`](CLAUDE.md) describes the project layout, the workflow and the checks every change must pass:

```sh
cargo fmt --all --check
cargo test --lib --bins
cargo test --test '*'
cargo clippy --all-targets -- -D warnings
cargo machete
```
