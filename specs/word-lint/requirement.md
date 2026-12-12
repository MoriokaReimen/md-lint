---
type: Requirement
title: Terminology consistency
description: Report words written in a variant spelling instead of the preferred term defined in a user dictionary.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:17:32Z" }
---

# Terminology consistency

## Summary
Rule `word-lint`. When one concept is written several ways (サーバ / サーバー, Github / GitHub), readers stumble and the same idea is split across different tokens. This rule checks every input file against a TOML dictionary (contract C-2) of preferred terms and their variants. Every finding has severity `warning`.

Overrides contract C-33: term matching is case-sensitive.

## Functional Requirements
- FR-1: Option `dictionary` (string, no default) is the path of the dictionary file, relative to the directory of the configuration file. Without it the rule reports nothing.
- FR-2: The dictionary is a TOML file with an array of tables `[[terms]]`; each table has `preferred` (string) and `variants` (array of strings). No other keys are allowed.
- FR-3: In prose (contract C-30), at each position the longest preferred term or variant that matches wins, and matches do not overlap. An English term (ASCII only) matches only at word boundaries; any other term matches anywhere. Matching is case-sensitive.
- FR-4: Each match of a variant is reported as `'<variant>' should be '<preferred>'` at its first character. Matches of preferred terms are not reported.
- FR-5: A dictionary file that does not exist prints `md-lint: <path>: No such file or directory` to stderr, where `<path>` is the `dictionary` value as written, and md-lint exits with code 2 without linting.
- FR-6: A dictionary file that is not valid TOML or breaks FR-2 prints `md-lint: <path>: invalid dictionary: <detail>` to stderr and md-lint exits with code 2 without linting.
- FR-7: A string that appears more than once across all `preferred` and `variants` values makes the dictionary invalid with `<detail>` = `duplicate term '<string>'`.

## Acceptance Criteria
Unless stated otherwise, `md-lint.toml` = `"[rules.word-lint]\ndictionary = \"dict.toml\"\n"`.
- AC-1 (FR-1, FR-3, FR-4): Given `dict.toml` = `"[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n"` and `a.md` = `"サーバを起動し、サーバーを止める。\n"`, when `md-lint --rule word-lint a.md`, then stdout is `a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]` and exit code is 0.
- AC-2 (FR-3, FR-4): Given `dict.toml` = `"[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\", \"github\"]\n"` and `a.md` = `"Use Github, github, GITHUB and GitHub. Githubber.\n"`, when `md-lint --rule word-lint a.md`, then stdout is
  ```
  a.md:1:5: warning: 'Github' should be 'GitHub' [word-lint]
  a.md:1:13: warning: 'github' should be 'GitHub' [word-lint]
  ```
  and exit code is 0.
- AC-3 (FR-3): Given the `dict.toml` of AC-1 and `a.md` = ``"`サーバ`\n\n```\nサーバ\n```\n"``, when `md-lint --rule word-lint a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-4): Given the `dict.toml` of AC-1, `a.md` = `"# サーバ\n"` and `b.md` = `"ok\n\nサーバ管理\n"`, when `md-lint --rule word-lint a.md b.md`, then stdout is
  ```
  a.md:1:3: warning: 'サーバ' should be 'サーバー' [word-lint]
  b.md:3:1: warning: 'サーバ' should be 'サーバー' [word-lint]
  ```
  and exit code is 0.
- AC-5 (FR-1): Given no `md-lint.toml` and `a.md` = `"サーバ\n"`, when `md-lint --rule word-lint a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-1): Given `conf/md-lint.toml` = `"[rules.word-lint]\ndictionary = \"dict.toml\"\n"`, `conf/dict.toml` = the `dict.toml` of AC-1 and `a.md` = `"サーバ\n"`, when `md-lint --config conf/md-lint.toml --rule word-lint a.md`, then stdout is `a.md:1:1: warning: 'サーバ' should be 'サーバー' [word-lint]` and exit code is 0.
- AC-7 (FR-5): Given no `dict.toml` and `a.md` = `"サーバ\n"`, when `md-lint --rule word-lint a.md`, then stdout is empty, stderr is `md-lint: dict.toml: No such file or directory` and exit code is 2.
- AC-8 (FR-6): Given `dict.toml` = `"[[terms]\n"` and `a.md` = `"サーバ\n"`, when `md-lint --rule word-lint a.md`, then stdout is empty, stderr starts with `md-lint: dict.toml: invalid dictionary: ` and exit code is 2.
- AC-9 (FR-2, FR-6): Given `dict.toml` = `"[[terms]]\npreferred = \"A\"\nvariant = [\"a\"]\n"` and `a.md` = `"x\n"`, when `md-lint --rule word-lint a.md`, then stdout is empty, stderr starts with `md-lint: dict.toml: invalid dictionary: ` and exit code is 2.
- AC-10 (FR-7): Given `dict.toml` = `"[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\"]\n[[terms]]\npreferred = \"サーバ\"\nvariants = []\n"` and `a.md` = `"x\n"`, when `md-lint --rule word-lint a.md`, then stdout is empty, stderr is `md-lint: dict.toml: invalid dictionary: duplicate term 'サーバ'` and exit code is 2.

## Out of Scope
- Finding inconsistent spellings that are not in the dictionary.
- A built-in dictionary.
- Spell checking and automatic replacement.
- Acronym variants (rule `acronym-definition`).
