---
type: Requirement
title: Terminology consistency
description: Report words written in a variant spelling instead of the preferred term defined in the dictionary of the configuration file.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-13T14:00:00Z" }
---

# Terminology consistency

## Summary
Rule `word-lint`.
When one concept is written in more than one way (`サーバ` / `サーバー`, `Github` / `GitHub`), readers stumble and the same idea is split across different tokens.
This rule checks every input file against the `[[terms]]` of the configuration file (spec [config-dictionary](../config-dictionary/requirement.md)): preferred terms and their variants.
Every finding has severity `warning`.

Overrides contract C-33: term matching is case-sensitive.

## Functional Requirements
- FR-1: The terms are the `[[terms]]` entries of the configuration file (config-dictionary FR-1). Without terms the rule reports nothing. The rule has no options.
- FR-2: (Removed: the format is config-dictionary FR-1.)
- FR-3: In prose (contract C-30), at each position the longest preferred term or variant that matches wins, and matches do not overlap. An English term (ASCII only) matches only at word boundaries; any other term matches anywhere. Matching is case-sensitive.
- FR-4: Each match of a variant is reported as `'<variant>' should be '<preferred>'` at its first character. Matches of preferred terms are not reported.
- FR-5: (Removed: there is no dictionary file, config-dictionary FR-6.)
- FR-6: (Removed: see config-dictionary FR-3.)
- FR-7: (Removed: see config-dictionary FR-4.)
- FR-8: (Removed: see config-dictionary FR-2.)
- FR-9: (Removed: see config-dictionary FR-5.)

## Acceptance Criteria
- AC-1 (FR-1, FR-3, FR-4): Given `.md-lint.toml` = `"[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n"` and `a.md` = `"サーバを起動し、サーバーを止める。\n"`. When `md-lint --rule word-lint a.md`, then stdout is `a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]` and exit code is 0.
- AC-2 (FR-3, FR-4): Given `.md-lint.toml` = `"[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\", \"github\"]\n"` and `a.md` = `"Use Github, github, GITHUB and GitHub. Githubber.\n"`, when `md-lint --rule word-lint a.md`, then stdout is
  ```text
  a.md:1:5: warning: 'Github' should be 'GitHub' [word-lint]
  a.md:1:13: warning: 'github' should be 'GitHub' [word-lint]
  ```
  and exit code is 0.
- AC-3 (FR-3): Given the `.md-lint.toml` of AC-1 and `a.md` = ``"`サーバ`\n\n```\nサーバ\n```\n"``, when `md-lint --rule word-lint a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-4): Given the `.md-lint.toml` of AC-1, `a.md` = `"# サーバ\n"` and `b.md` = `"ok\n\nサーバ管理\n"`, when `md-lint --rule word-lint a.md b.md`, then stdout is
  ```text
  a.md:1:3: warning: 'サーバ' should be 'サーバー' [word-lint]
  b.md:3:1: warning: 'サーバ' should be 'サーバー' [word-lint]
  ```
  and exit code is 0.
- AC-5 (FR-1): Given no `.md-lint.toml` and `a.md` = `"サーバ\n"`, when `md-lint --rule word-lint a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-1): Given `conf/md-lint.toml` = the `.md-lint.toml` of AC-1 and `a.md` = `"サーバ\n"`, when `md-lint --config conf/md-lint.toml --rule word-lint a.md`, then stdout is `a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]` and exit code is 0.
- AC-7: (Removed: see config-dictionary AC-4 to AC-11.)
- AC-8: (Removed: see config-dictionary AC-4 to AC-11.)
- AC-9: (Removed: see config-dictionary AC-4 to AC-11.)
- AC-10: (Removed: see config-dictionary AC-4 to AC-11.)
- AC-11 (FR-1): Given `.md-lint.toml` = `"[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"検索拡張生成\"\n"` and `a.md` = `"サーバでRAGを使う。\n"`, when `md-lint --rule word-lint a.md`, then stdout is `a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]` and exit code is 0.
- AC-12: (Removed: see config-dictionary AC-4 to AC-11.)
- AC-13: (Removed: see config-dictionary AC-4 to AC-11.)
- AC-14: (Removed: see config-dictionary AC-4 to AC-11.)
- AC-15: (Removed: see config-dictionary AC-4 to AC-11.)

## Out of Scope
- Finding inconsistent spellings that are not in the dictionary.
- Using the preset dictionary without writing it into the configuration file (spec config-dictionary FR-7).
- Spell checking and automatic replacement.
- Acronym variants (rule `acronym-definition`).
