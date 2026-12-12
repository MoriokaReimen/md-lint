---
type: Requirement
title: Acronym first-use definition
description: Report acronyms that are not expanded at their first use and acronyms written in inconsistent forms.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Acronym first-use definition

## Summary
Rule `acronym-definition`. An acronym such as RAG or AST that is never expanded leaves a reader, or a chunk read on its own, without its meaning. This rule checks that each acronym is defined at its first use and is written the same way throughout. Headings are not inspected. Every finding has severity `warning`.

## Functional Requirements
- FR-1: An acronym is a word in prose (not in a heading) of 2 to 10 ASCII uppercase letters and digits that starts with a letter, contains at least two uppercase letters, and is not preceded or followed by an ASCII letter or digit.
- FR-2: An acronym is defined at its first use when that occurrence is followed, after at most one space, by `(` or `（` that encloses at least one character, or when that occurrence is itself enclosed as `(<acronym>)` or `（<acronym>）`.
- FR-3: An acronym that is not defined at its first use is reported once as `acronym '<acronym>' is not defined at first use` at its first occurrence.
- FR-4: FR-3 does not report acronyms in the built-in list `AI API CPU CSS FAQ GPU HTML HTTP HTTPS ID JSON OK OS PDF TODO TOML UI URL USB YAML`, nor those given as `name` of an `[[acronyms]]` entry in the dictionary (FR-6), which add to the built-in list. The entry's `expansion` is not used.
- FR-5: A word in prose of ASCII or full-width letters and digits whose NFKC form, upper-cased, equals an acronym found in the file, but which is written differently from that acronym's first occurrence and is not all lower-case, is reported as `inconsistent acronym '<word>' (first written '<acronym>' at line <n>)` at the word.
- FR-6: The dictionary is the file named by option `dictionary` of rule `word-lint` (spec [word-lint](../word-lint/requirement.md) FR-1), in the format of word-lint FR-2 and FR-8. Without that option only the built-in list applies. The rule has no options of its own.
- FR-7: A dictionary that does not exist or is invalid is reported as in word-lint FR-5, FR-6, FR-7 and FR-9, also when `word-lint` is not active.

## Acceptance Criteria
- AC-1 (FR-1, FR-3): Given `a.md` = `"RAGを使う。RAGは便利。\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is `a.md:1:1: warning: acronym 'RAG' is not defined at first use [acronym-definition]` and exit code is 0.
- AC-2 (FR-2): Given `a.md` = `"RAG（検索拡張生成）を使う。RAGは便利。\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-2): Given `a.md` = `"Retrieval-Augmented Generation (RAG) is used. RAG helps.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-4): Given `a.md` = `"Use the API and JSON.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-4, FR-6): Given `md-lint.toml` = `"[rules.word-lint]\ndictionary = \"dict.toml\"\n"`, `dict.toml` = `"[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n"` and the `a.md` of AC-1, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-1): Given `a.md` = `"# RAG\n\nRAG (Retrieval-Augmented Generation) is used.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-1): Given `a.md` = ``"`AST` and I use Go and X11.\n"``, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-8 (FR-5): Given `a.md` = `"RAG (retrieval) is used. Rag and ＲＡＧ differ. rag is cloth.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is
  ```
  a.md:1:26: warning: inconsistent acronym 'Rag' (first written 'RAG' at line 1) [acronym-definition]
  a.md:1:34: warning: inconsistent acronym 'ＲＡＧ' (first written 'RAG' at line 1) [acronym-definition]
  ```
  and exit code is 0.
- AC-9 (FR-6): Given `md-lint.toml` = `"[rules.acronym-definition]\nknown = [\"RAG\"]\n"` and the `a.md` of AC-1, when `md-lint --rule acronym-definition a.md`, then stdout is empty, stderr is `md-lint: md-lint.toml: invalid config: unknown key 'rules.acronym-definition.known'` and exit code is 2.
- AC-10 (FR-7): Given `md-lint.toml` = `"[rules.word-lint]\ndictionary = \"dict.toml\"\n"`, no `dict.toml` and the `a.md` of AC-1, when `md-lint --rule acronym-definition a.md`, then stdout is empty, stderr is `md-lint: dict.toml: No such file or directory` and exit code is 2.
- AC-11 (FR-7): Given the `md-lint.toml` of AC-10, `dict.toml` = `"[[acronyms]]\nname = \"Rag\"\nexpansion = \"x\"\n"` and the `a.md` of AC-1, when `md-lint --rule acronym-definition a.md`, then stdout is empty, stderr is `md-lint: dict.toml: invalid dictionary: invalid acronym 'Rag'` and exit code is 2.

## Out of Scope
- Checking that an expansion is correct.
- Acronyms with lower-case letters (e.g. `gRPC`) or dots (e.g. `U.S.`).
- Definitions given in a glossary elsewhere in the file or in other files.
- General spelling variants (rule `word-lint`).
