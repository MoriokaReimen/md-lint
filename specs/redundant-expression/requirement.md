---
type: Requirement
title: Redundant and vague expressions
description: 'Report wordy phrases that have a shorter replacement, overused `など` and vague hedging words.'
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Redundant and vague expressions

## Summary
Rule `redundant-expression`.
Wordy phrases cost tokens and attention, and vague words make specifications and procedures open to interpretation.
This rule reports them and suggests a plainer form.
Matching follows contract C-33.
Every finding has severity `warning`.

## Functional Requirements
- FR-1: Each occurrence of a phrase in the redundant-phrase table is reported as `redundant expression '<phrase as written>' (use '<replacement>')`, or as `redundant expression '<phrase as written>' (remove it)` when the replacement is empty, at its first character.
- FR-2: The built-in redundant-phrase table (phrase → replacement) is:
  - `することができる` → `できる`
  - `することができます` → `できます`
  - `することが可能` → `できる`
  - `することが可能です` → `できます`
  - `という点において` → `で`
  - `という観点から` → `から`
  - `を行う` → `する`
  - `を行います` → `します`
  - `を実施する` → `する`
  - `を実施します` → `します`
  - `であると言える` → `である`
  - `一番最初` → `最初`
  - `一番最後` → `最後`
  - `まず最初に` → `まず`
  - `後で後悔` → `後悔`
  - `in order to` → `to`
  - `is able to` → `can`
  - `are able to` → `can`
  - `due to the fact that` → `because`
  - `at this point in time` → `now`
  - `it should be noted that` → empty
- FR-3: When matches overlap, the one that starts first wins; among matches that start at the same character, the longest wins. Overlapped matches are not reported.
- FR-4: Option `phrases` (table of string → string, default empty) adds entries to the table and replaces built-in entries with the same phrase.
- FR-5: A sentence that contains `など` more than `max_nado` times is reported as `too many 'など' in sentence (<n> > <max_nado>)` at the sentence's position.
- FR-6: Option `max_nado` (integer, default `1`) sets the FR-5 limit.
- FR-7: Each occurrence of a vague word is reported as `vague expression '<word as written>'` at its first character. The built-in vague words are:
  - `なるべく`
  - `できるだけ`
  - `ある程度`
  - `おそらく`
  - `多分`
  - `基本的に`
  - `ほぼ`
  - `かなり`
  - `若干`
  - `probably`
  - `maybe`
  - `perhaps`
  - `fairly`
  - `quite`
  - `somewhat`
  - `various`
  - `several`
- FR-8: Option `vague_words` (array of strings, default `[]`) adds words to the FR-7 list.

## Acceptance Criteria
- AC-1 (FR-1, FR-2): Given `a.md` = `"設定を変更することができる。\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is `a.md:1:6: warning: redundant expression 'することができる' (use 'できる') [redundant-expression]` and exit code is 0.
- AC-2 (FR-3): Given `a.md` = `"変更することが可能です。\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is `a.md:1:3: warning: redundant expression 'することが可能です' (use 'できます') [redundant-expression]` and exit code is 0.
- AC-3 (FR-1, FR-2): Given `a.md` = `"Run it in order to test. It should be noted that X.\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is
  ```text
  a.md:1:8: warning: redundant expression 'in order to' (use 'to') [redundant-expression]
  a.md:1:26: warning: redundant expression 'It should be noted that' (remove it) [redundant-expression]
  ```
  and exit code is 0.
- AC-4 (FR-1): Given `a.md` = ``"`in order to`\n"``, when `md-lint --rule redundant-expression a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-4): Given `.md-lint.toml` = `"[rules.redundant-expression.phrases]\n\"利用する\" = \"使う\"\n"` and `a.md` = `"ツールを利用する。\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is `a.md:1:5: warning: redundant expression '利用する' (use '使う') [redundant-expression]` and exit code is 0.
- AC-6 (FR-5): Given `a.md` = `"りんごなど、みかんなどを買う。\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is `a.md:1:1: warning: too many 'など' in sentence (2 > 1) [redundant-expression]` and exit code is 0.
- AC-7 (FR-5): Given `a.md` = `"りんごなどを買う。みかんなどもある。\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is empty and exit code is 0.
- AC-8 (FR-6): Given `.md-lint.toml` = `"[rules.redundant-expression]\nmax_nado = 2\n"` and the `a.md` of AC-6, when `md-lint --rule redundant-expression a.md`, then stdout is empty and exit code is 0.
- AC-9 (FR-7): Given `a.md` = `"なるべく早く、Probably today.\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is
  ```text
  a.md:1:1: warning: vague expression 'なるべく' [redundant-expression]
  a.md:1:8: warning: vague expression 'Probably' [redundant-expression]
  ```
  and exit code is 0.
- AC-10 (FR-8): Given `.md-lint.toml` = `"[rules.redundant-expression]\nvague_words = [\"適度\"]\n"` and `a.md` = `"適度に休む。\n"`, when `md-lint --rule redundant-expression a.md`, then stdout is `a.md:1:1: warning: vague expression '適度' [redundant-expression]` and exit code is 0.

## Out of Scope
- Rewriting text automatically.
- Context-dependent references and deferred judgments such as `上記` or `必要に応じて` (rule `context-clarity`).
- Terminology dictionaries (rule `word-lint`).
