---
type: Requirement
title: Context and instruction clarity
description: Report positional references and deferred-judgment instructions that become unclear when a chunk is read on its own.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Context and instruction clarity

## Summary
Rule `context-clarity`.
A chunk retrieved alone has no "above" or "following", and an instruction such as `as needed` gives an agent no criterion.
This rule reports both kinds of phrase.
Matching follows contract C-33.
Every finding has severity `warning` and is placed at the phrase's first character.

## Functional Requirements
- FR-1: Each occurrence of a context-dependent reference is reported as `context-dependent reference '<phrase as written>'`. The built-in references are:
  - `上記`
  - `下記`
  - `前述`
  - `後述`
  - `以下の通り`
  - `以下のとおり`
  - `次の通り`
  - `次のとおり`
  - `先ほど`
  - `前項`
  - `see above`
  - `see below`
  - `the above`
  - `the following`
  - `mentioned above`
  - `described above`
  - `shown below`
  - `described below`
  - `aforementioned`
  - `as mentioned earlier`
- FR-2: Each occurrence of an ambiguous instruction is reported as `ambiguous instruction '<phrase as written>'`. The built-in instructions are:
  - `適当に`
  - `必要に応じて`
  - `適宜`
  - `臨機応変に`
  - `よしなに`
  - `いい感じに`
  - `as needed`
  - `as appropriate`
  - `if necessary`
  - `when appropriate`
- FR-3: When matches overlap, the one that starts first wins; among matches that start at the same character, the longest wins. Overlapped matches are not reported.
- FR-4: Option `extra_references` (array of strings, default `[]`) adds phrases to the FR-1 list.
- FR-5: Option `extra_instructions` (array of strings, default `[]`) adds phrases to the FR-2 list.

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = `"上記の設定を使う。\n"`, when `md-lint --rule context-clarity a.md`, then stdout is `a.md:1:1: warning: context-dependent reference '上記' [context-clarity]` and exit code is 0.
- AC-2 (FR-1): Given `a.md` = `"See below for details. The following steps apply.\n"`, when `md-lint --rule context-clarity a.md`, then stdout is
  ```text
  a.md:1:1: warning: context-dependent reference 'See below' [context-clarity]
  a.md:1:24: warning: context-dependent reference 'The following' [context-clarity]
  ```
  and exit code is 0.
- AC-3 (FR-1): Given `a.md` = ``"# 上記の補足\n\n`上記`\n"``, when `md-lint --rule context-clarity a.md`, then stdout is `a.md:1:3: warning: context-dependent reference '上記' [context-clarity]` and exit code is 0.
- AC-4 (FR-2): Given `a.md` = `"必要に応じて再起動する。\n"`, when `md-lint --rule context-clarity a.md`, then stdout is `a.md:1:1: warning: ambiguous instruction '必要に応じて' [context-clarity]` and exit code is 0.
- AC-5 (FR-2): Given `a.md` = `"Restart as needed.\n"`, when `md-lint --rule context-clarity a.md`, then stdout is `a.md:1:9: warning: ambiguous instruction 'as needed' [context-clarity]` and exit code is 0.
- AC-6 (FR-3, FR-4): Given `.md-lint.toml` = `"[rules.context-clarity]\nextra_references = [\"上記の\"]\n"` and `a.md` = `"上記の値。As mentioned earlier, it works.\n"`, when `md-lint --rule context-clarity a.md`, then stdout is
  ```text
  a.md:1:1: warning: context-dependent reference '上記の' [context-clarity]
  a.md:1:6: warning: context-dependent reference 'As mentioned earlier' [context-clarity]
  ```
  and exit code is 0.
- AC-7 (FR-4, FR-5): Given `.md-lint.toml` = `"[rules.context-clarity]\nextra_references = [\"前出\"]\nextra_instructions = [\"状況次第で\"]\n"` and `a.md` = `"前出の値を状況次第で変える。\n"`, when `md-lint --rule context-clarity a.md`, then stdout is
  ```text
  a.md:1:1: warning: context-dependent reference '前出' [context-clarity]
  a.md:1:6: warning: ambiguous instruction '状況次第で' [context-clarity]
  ```
  and exit code is 0.

## Out of Scope
- Deciding whether the referenced content is inside the same chunk.
- Vague hedging words such as `なるべく` (rule `redundant-expression`).
- Rewriting the phrase.
