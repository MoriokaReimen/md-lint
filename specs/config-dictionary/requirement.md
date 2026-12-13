---
type: Requirement
title: Dictionary in the configuration file
description: Keep the dictionary terms and acronyms in the configuration file, and ship a preset dictionary of at least 3000 terms.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-13T14:00:00Z" }
---

# Dictionary in the configuration file

## Summary
The terms read by rule [word-lint](../word-lint/requirement.md) and the acronyms read by rule [acronym-definition](../acronym-definition/requirement.md) live in the configuration file (contract C-24).
They are top-level `[[terms]]` and `[[acronyms]]` tables, next to the `[rules.<rule-id>]` tables. There is no separate dictionary file.

md-lint ships a preset dictionary of common terms that the TUI writes into the configuration (spec [tui](../tui/requirement.md) FR-66, FR-67).

## Functional Requirements
- FR-1: The configuration file may contain an array of tables `[[terms]]`. Each entry has exactly the keys `preferred` (string) and `variants` (array of strings).
- FR-2: The configuration file may contain an array of tables `[[acronyms]]`. Each entry has exactly the keys `name` (string) and `expansion` (string).
- FR-3: An entry that breaks FR-1 or FR-2 makes the configuration invalid (contract C-27) with `<detail>` = `unknown key '<table>.<key>'`, `missing key '<table>.<key>'`, `'<table>.<key>' must be a string` or `'terms.variants' must be an array of strings`, where `<table>` is `terms` or `acronyms`.
- FR-4: A string that appears more than once across all `preferred` and `variants` values makes the configuration invalid with `<detail>` = `duplicate term '<string>'`; an empty string makes it invalid with `<detail>` = `empty term`.
- FR-5: The configuration is invalid with `<detail>` = `invalid acronym '<name>'` when `name` is not an acronym as defined in acronym-definition FR-1; `empty expansion for '<name>'` when `expansion` is empty after trimming whitespace; and `duplicate acronym '<name>'` when a `name` appears more than once. Entries are checked in file order and the first problem is reported.
- FR-6: The configuration has no option that names a dictionary file: `dictionary` in `[rules.word-lint]` is an unknown key (contract C-27).
- FR-7: md-lint contains a preset dictionary, compiled into the binary: a list of `[[terms]]` entries in the format of FR-1 and no `[[acronyms]]` entries.
- FR-8: The preset dictionary has at least 3000 entries, and every entry has at least one variant.
- FR-9: The preset entries come from four groups:
  - Japanese katakana words with a final long vowel (`サーバー` <- `サーバ`, following JIS Z 8301 and 外来語の表記).
  - Japanese words that technical writing writes in kana instead of kanji or the reverse.
    Example: `できる` <- `出来る`, following 公用文作成の考え方.
  - US English spellings (`color` <- `colour`).
  - The official casing of technology names (`GitHub` <- `Github`).
- FR-10: The preset dictionary, written as `[[terms]]` tables, is a valid configuration under FR-1 and FR-4.

## Acceptance Criteria
- AC-1 (FR-1): Given `.md-lint.toml` = `"[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n"` and `a.md` = `"サーバ\n"`, when `md-lint --rule word-lint a.md`, then stdout is `a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]` and exit code is 0.
- AC-2 (FR-2): Given `.md-lint.toml` = `"[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n"` and `a.md` = `"RAGを使う。\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-1, FR-2): Given `.md-lint.toml` = `"[rules.section-size]\nmax_tokens = 2000\n\n[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"x\"\n"` and `a.md` = `"RAGとサーバ\n"`, when `md-lint --rule word-lint --rule acronym-definition a.md`, then stdout is `a.md:1:5: warning: 'サーバ' should be 'サーバー' [word-lint]` and exit code is 0.
- AC-4 (FR-3): Given `.md-lint.toml` = `"[[terms]]\npreferred = \"A\"\nvariant = [\"a\"]\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stdout is empty, stderr is `md-lint: .md-lint.toml: invalid config: unknown key 'terms.variant'` and exit code is 2.
- AC-5 (FR-3): Given `.md-lint.toml` = `"[[acronyms]]\nname = \"RAG\"\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stdout is empty, stderr is `md-lint: .md-lint.toml: invalid config: missing key 'acronyms.expansion'` and exit code is 2.
- AC-6 (FR-3): Given `.md-lint.toml` = `"[[terms]]\npreferred = 1\nvariants = []\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: 'terms.preferred' must be a string` and exit code is 2.
- AC-7 (FR-4): Given `.md-lint.toml` = `"[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[terms]]\npreferred = \"サーバ\"\nvariants = []\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stdout is empty, stderr is `md-lint: .md-lint.toml: invalid config: duplicate term 'サーバ'` and exit code is 2.
- AC-8 (FR-5): Given `.md-lint.toml` = `"[[acronyms]]\nname = \"Rag\"\nexpansion = \"x\"\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: invalid acronym 'Rag'` and exit code is 2.
- AC-9 (FR-5): Given `.md-lint.toml` = `"[[acronyms]]\nname = \"RAG\"\nexpansion = \" \"\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: empty expansion for 'RAG'` and exit code is 2.
- AC-10 (FR-5): Given `.md-lint.toml` = `"[[acronyms]]\nname = \"RAG\"\nexpansion = \"a\"\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"b\"\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stderr is `md-lint: .md-lint.toml: invalid config: duplicate acronym 'RAG'` and exit code is 2.
- AC-11 (FR-6): Given `.md-lint.toml` = `"[rules.word-lint]\ndictionary = \"dict.toml\"\n"` and `a.md` = `"x\n"`, when `md-lint a.md`, then stdout is empty, stderr is `md-lint: .md-lint.toml: invalid config: unknown key 'rules.word-lint.dictionary'` and exit code is 2.
- AC-12 (FR-7, FR-8, FR-10): A unit test checks these properties of the preset dictionary:
  - it has no acronyms;
  - it has at least 3000 terms;
  - every term has at least one variant;
  - its text parses as a valid configuration.
- AC-13 (FR-9): A unit test checks that the preset dictionary contains the terms `サーバー` with variant `サーバ`, `できる` with variant `出来る`, `color` with variant `colour` and `GitHub` with variant `Github`.

## Out of Scope
- Preset acronyms.
- Loading the presets in a lint run without writing them into the configuration file.
- Reading terms or acronyms from any file other than the configuration file.
- Migrating an old separate dictionary file automatically.
