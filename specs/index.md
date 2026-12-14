---
okf_version: "0.3"
title: md-lint specs
description: Requirements for md-lint features and the app-wide contract. Use it to find what a feature must do.
---

# md-lint specs

## Contract

The contract holds the rules that every feature must meet.
A feature spec overrides one of them only by saying so.

* [App-wide contract](contract.md) - CLI conventions, output format, exit codes and configuration that every md-lint rule must follow.

## Features

### Lint rules

* [Heading hierarchy](heading-hierarchy/requirement.md) - Report skipped heading levels, multiple level-1 headings and empty headings.
* [Section size](section-size/requirement.md) - Report sections whose body is too long in estimated tokens or too short in lines to make a useful chunk.
* [Markup noise](markup-noise/requirement.md) - Report markup that wastes tokens: blank-line runs, repeated symbols, HTML tags, large HTML comments and empty links or images.
* [Link and anchor integrity](link-integrity/requirement.md) - Report relative links and images whose local file does not exist and heading anchors that match no heading.
* [Frontmatter](frontmatter/requirement.md) - Report frontmatter with YAML or TOML syntax errors and frontmatter that lacks required metadata keys.
* [Sentence complexity](sentence-complexity/requirement.md) - Report sentences with too many commas, double negation, a distant subject and predicate, chained passives or chained `の` modifiers.
* [Paragraph length and list nesting](paragraph-nesting/requirement.md) - Report wall-of-text paragraphs and lists nested too deeply.
* [Acronym first-use definition](acronym-definition/requirement.md) - Report acronyms that are not expanded at their first use and acronyms written in inconsistent forms.
* [Redundant and vague expressions](redundant-expression/requirement.md) - Report wordy phrases that have a shorter replacement, overused `など` and vague hedging words.
* [Context and instruction clarity](context-clarity/requirement.md) - Report positional references and deferred-judgment instructions that become unclear when a chunk is read on its own.
* [Code block and table integrity](code-table-integrity/requirement.md) - Report unclosed code fences, code blocks without a language, table rows whose cell count differs from the header, and runs of empty table cells.
* [Duplicate sections](duplicate-section/requirement.md) - Report sibling headings with the same text and sections whose bodies are nearly identical within or across the input files.
* [Freshness and metadata consistency](freshness/requirement.md) - Report documents whose updated or last_reviewed date is too old or in the future, and body dates or versions newer than the frontmatter says.
* [Heading and content alignment](heading-content-alignment/requirement.md) - Report headings with no content and top-level sections of long prose with no subheadings.
* [Secret and sensitive patterns](secret-pattern/requirement.md) - Report strings that look like secrets (API keys, tokens and private keys) or personal data (home paths, email addresses, phone numbers and private IP addresses).
* [Sentence length](sentence-lint/requirement.md) - Report sentences that are too long to read, counted in characters for Japanese and in words for English.
* [CommonMark syntax](syntax-lint/requirement.md) - Parse Markdown strictly by CommonMark 0.31.2 and report constructs that CommonMark reads differently from what the writer most likely meant.
* [GFM syntax](gfm-lint/requirement.md) - Report GitHub Flavored Markdown constructs in task lists, strikethrough, autolinks, raw HTML and tables that GFM reads differently from what the writer most likely meant.
* [Terminology consistency](word-lint/requirement.md) - Report words written in a variant spelling instead of the preferred term defined in the dictionary of the configuration file.
### Tool behavior

* [TODO list output](todo-output/requirement.md) - Write all findings of a run to a Markdown task list (`todo-<time>.md`) grouped by file.
* [Command-line interface](cui/requirement.md) - Parse command-line arguments and provide help, version, rule listing and the switch into TUI mode.
* [Dictionary in the configuration file](config-dictionary/requirement.md) - Keep the dictionary terms and acronyms in the configuration file, and ship a preset dictionary of at least 3000 terms.
* [Terminal user interface](tui/requirement.md) - Interactive terminal mode for editing the configuration and its dictionary, choosing the files and directories to lint and running lint on the edited settings.
* [Automatic fixing](auto-fix/requirement.md) - Option --fix edits the input files to repair the few findings that have exactly one safe repair, then reports the findings that are left.
* [Default configuration file generation](init/requirement.md) - Option --init, or a finished lint run, writes the default .md-lint.toml when it does not exist yet.
* [Lint targets in the configuration](target/requirement.md) - The configuration key target names the files and directories md-lint lints; the exclude key is gone.
* [Version and git hash](version-info/requirement.md) - Show the version of md-lint together with the git commit it was built from, in the CLI and the TUI, so every release can be traced to its source.
