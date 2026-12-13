---
type: Requirement
title: Sentence length
description: Report sentences that are too long to read, counted in characters for Japanese and in words for English.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:17:32Z" }
---

# Sentence length

## Summary
Rule `sentence-lint`.
Long sentences are hard for people to follow and blur what a chunk says.
This rule measures each sentence (contract C-31) and reports those over a limit.
Japanese is measured in characters, English in words.
Every finding has severity `warning` and is placed at the sentence's position.

## Functional Requirements
- FR-1: Terminal punctuation is part of the sentence. The text of a sentence is its prose as rendered:
  - link and emphasis markup removed, link text kept;
  - link destinations and code spans dropped (contract C-30);
  - line breaks inside a paragraph removed;
  - leading and trailing whitespace trimmed.
- FR-2: A sentence is Japanese when its text contains at least one hiragana, katakana or CJK ideograph; otherwise it is English.
- FR-3: A Japanese sentence whose text has more than `max_chars` characters is reported as `sentence too long (<n> chars > <max_chars>)`.
- FR-4: Option `max_chars` (integer, default `100`) sets the FR-3 limit.
- FR-5: An English sentence with more than `max_words` words, a word being a run of non-whitespace characters, is reported as `sentence too long (<n> words > <max_words>)`.
- FR-6: Option `max_words` (integer, default `30`) sets the FR-5 limit.

## Acceptance Criteria
- AC-1 (FR-2, FR-3): Given `a.md` = 100 `あ` characters followed by `"。\n"`, when `md-lint --rule sentence-lint a.md`, then stdout is `a.md:1:1: warning: sentence too long (101 chars > 100) [sentence-lint]` and exit code is 0.
- AC-2 (FR-3): Given `a.md` = 99 `あ` characters followed by `"。\n"`, when `md-lint --rule sentence-lint a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-1, FR-3): Given `a.md` = 60 `あ` characters, `"\n"`, 40 `い` characters and `"。\n"`. When `md-lint --rule sentence-lint a.md`, then stdout is `a.md:1:1: warning: sentence too long (101 chars > 100) [sentence-lint]` and exit code is 0.
- AC-4 (FR-3): Given `a.md` = 60 `あ` characters, `"。"`, 60 `い` characters and `"。\n"`. When `md-lint --rule sentence-lint a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-1, FR-4): Given `.md-lint.toml` = `"[rules.sentence-lint]\nmax_chars = 8\n"` and `a.md` = `"詳細は[こちら](https://example.com/a/b/c)です。\n"`, when `md-lint --rule sentence-lint a.md`, then stdout is `a.md:1:1: warning: sentence too long (9 chars > 8) [sentence-lint]` and exit code is 0.
- AC-6 (FR-1, FR-4): Given `.md-lint.toml` = `"[rules.sentence-lint]\nmax_chars = 8\n"` and `a.md` = ``"値は`abcdefghijklmnop`です。\n"``, when `md-lint --rule sentence-lint a.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-4): Given `.md-lint.toml` = `"[rules.sentence-lint]\nmax_chars = 3\n"` and `a.md` = `"# あいうえ\n"`, when `md-lint --rule sentence-lint a.md`, then stdout is `a.md:1:3: warning: sentence too long (4 chars > 3) [sentence-lint]` and exit code is 0.
- AC-8 (FR-2, FR-5): Given `a.md` = `"word "` repeated 30 times followed by `"end.\n"`, when `md-lint --rule sentence-lint a.md`, then stdout is `a.md:1:1: warning: sentence too long (31 words > 30) [sentence-lint]` and exit code is 0.
- AC-9 (FR-6): Given `.md-lint.toml` = `"[rules.sentence-lint]\nmax_words = 3\n"` and `a.md` = `"Short. This one is long.\n"`, when `md-lint --rule sentence-lint a.md`, then stdout is `a.md:1:8: warning: sentence too long (4 words > 3) [sentence-lint]` and exit code is 0.
- AC-10 (FR-1): Given `a.md` = ``"```\n"`` followed by 200 `あ` characters and ``"\n```\n"``, when `md-lint --rule sentence-lint a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Sentence structure such as commas, negation or passives (rule `sentence-complexity`).
- Paragraph length (rule `paragraph-nesting`).
- Splitting sentences automatically.
