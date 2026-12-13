---
type: Requirement
title: Sentence complexity
description: 'Report sentences with too many commas, double negation, a distant subject and predicate, chained passives or chained `の` modifiers.'
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Sentence complexity

## Summary
Rule `sentence-complexity`.
Complex sentences are hard for people to read and easy for models to misread.
This rule uses simple heuristics on each sentence (contract C-31) and suggests splitting or simplifying it.
Every finding has severity `warning`.

## Functional Requirements
- FR-1: A sentence that contains more than `max_commas` of the characters `、`, `，` and `,` is reported as `too many commas in sentence (<n> > <max_commas>)` at the sentence's position.
- FR-2: Option `max_commas` (integer, default `3`) sets the FR-1 limit.
- FR-3: Each occurrence of a double-negation phrase is reported as `double negation '<phrase as written>'` at its first character. The phrases are:
  - `ないわけではない`
  - `ないわけではありません`
  - `ないことはない`
  - `ないこともない`
  - `なくはない`
  - `なくもない`
  - `ないとは言えない`
  - `ないとはいえない`
  - `ないでもない`
  - `not uncommon`
  - `not unlike`
  - `not unusual`
  - `not unimportant`
  - `not impossible`
  - `not infrequent`
  - `not without`
- FR-4: In a sentence, the subject marker is the first `は` or `が` whose preceding character is a kanji, a katakana or an ASCII letter or digit. When the number of characters after the marker up to the end of the sentence, terminal punctuation excluded, is greater than `max_subject_distance`, it is reported as `subject and predicate are far apart (<n> chars)` at the marker.
- FR-5: Option `max_subject_distance` (integer, default `50`) sets the FR-4 limit.
- FR-6: The passive count of a sentence is the number of occurrences of `され` and `られ` plus the number of matches of `(am|is|are|was|were|be|been|being) <word ending in "ed">`. A sentence whose passive count is greater than `max_passives` is reported as `too many passive forms in sentence (<n> > <max_passives>)` at the sentence's position.
- FR-7: Option `max_passives` (integer, default `2`) sets the FR-6 limit.
- FR-8: A chain is a sequence of `の` characters in which each next `の` follows the previous one after 1 to 10 characters, none of them `、`, `，`, `,` or `・`. A chain of at least `min_no_chain` `の` is reported as `long chain of 'の' (<n>)` at its first `の`.
- FR-9: Option `min_no_chain` (integer, default `4`) sets the FR-8 limit.

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = `"A、B、C、D、Eです。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:1: warning: too many commas in sentence (4 > 3) [sentence-complexity]` and exit code is 0.
- AC-2 (FR-1): Given `a.md` = `"A、B、C、Dです。E、F。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-1): Given `a.md` = `"x\n\nWe need a, b, c, d, and e.\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:3:1: warning: too many commas in sentence (4 > 3) [sentence-complexity]` and exit code is 0.
- AC-4 (FR-2): Given `.md-lint.toml` = `"[rules.sentence-complexity]\nmax_commas = 1\n"` and `a.md` = `"A、B、Cです。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:1: warning: too many commas in sentence (2 > 1) [sentence-complexity]` and exit code is 0.
- AC-5 (FR-1): Given `a.md` = ``"`A、B、C、D、E`\n"``, when `md-lint --rule sentence-complexity a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-3): Given `a.md` = `"それは正しくないわけではない。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:7: warning: double negation 'ないわけではない' [sentence-complexity]` and exit code is 0.
- AC-7 (FR-3): Given `a.md` = `"This is Not Uncommon.\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:9: warning: double negation 'Not Uncommon' [sentence-complexity]` and exit code is 0.
- AC-8 (FR-4): Given `a.md` = `"私は"` followed by 51 `あ` characters and `"。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:2: warning: subject and predicate are far apart (51 chars) [sentence-complexity]` and exit code is 0.
- AC-9 (FR-4): Given `a.md` = `"あが"` followed by 60 `い` characters and `"。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is empty and exit code is 0.
- AC-10 (FR-5): Given `.md-lint.toml` = `"[rules.sentence-complexity]\nmax_subject_distance = 5\n"` and `a.md` = `"私は東京に行きました。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:2: warning: subject and predicate are far apart (8 chars) [sentence-complexity]` and exit code is 0.
- AC-11 (FR-6): Given `a.md` = `"データは送信され、保存され、削除された。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:1: warning: too many passive forms in sentence (3 > 2) [sentence-complexity]` and exit code is 0.
- AC-12 (FR-6): Given `a.md` = `"It was created, was tested and was deployed.\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:1: warning: too many passive forms in sentence (3 > 2) [sentence-complexity]` and exit code is 0.
- AC-13 (FR-7): Given `.md-lint.toml` = `"[rules.sentence-complexity]\nmax_passives = 3\n"` and the `a.md` of AC-11, when `md-lint --rule sentence-complexity a.md`, then stdout is empty and exit code is 0.
- AC-14 (FR-8): Given `a.md` = `"東京の会社の部署の課長の机。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:3: warning: long chain of 'の' (4) [sentence-complexity]` and exit code is 0.
- AC-15 (FR-8): Given `a.md` = `"東京の会社の部署の、課長の机。\n"`, when `md-lint --rule sentence-complexity a.md`, then stdout is empty and exit code is 0.
- AC-16 (FR-9): Given `.md-lint.toml` = `"[rules.sentence-complexity]\nmin_no_chain = 3\n"` and the `a.md` of AC-15, when `md-lint --rule sentence-complexity a.md`, then stdout is `a.md:1:3: warning: long chain of 'の' (3) [sentence-complexity]` and exit code is 0.

## Out of Scope
- Morphological analysis or dependency parsing; only the heuristics above are used.
- Sentence length (rule `sentence-lint`).
- Rewriting sentences.
- FR-4 for English sentences.
