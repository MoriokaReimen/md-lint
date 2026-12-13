---
type: Requirement
title: Acronym first-use definition
description: Report acronyms that are not expanded at their first use and acronyms written in inconsistent forms.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-13T14:00:00Z" }
---

# Acronym first-use definition

## Summary
Rule `acronym-definition`.
An acronym such as RAG or AST that is never expanded leaves a reader, or a chunk read on its own, without its meaning.
This rule checks that each acronym is defined at its first use and is written the same way throughout.
Headings are not inspected.
Every finding has severity `warning`.

## Functional Requirements
- FR-1: An acronym is a word in prose (not in a heading) of 2 to 10 ASCII uppercase letters and digits. It starts with a letter, contains at least two uppercase letters, and is not preceded or followed by an ASCII letter or digit.
- FR-2: An acronym is defined at its first use when that occurrence is followed, after at most one space, by `(` or `（` that encloses at least one character. It is also defined when that occurrence is itself enclosed as `(<acronym>)` or `（<acronym>）`.
- FR-3: An acronym that is not defined at its first use is reported once as `acronym '<acronym>' is not defined at first use` at its first occurrence.
- FR-4: FR-3 does not report acronyms in the built-in list `AI API CPU CSS FAQ GPU HTML HTTP HTTPS ID JSON OK OS PDF TODO TOML UI URL USB YAML`, nor those given as `name` of an `[[acronyms]]` entry of the configuration file (FR-6), which add to the built-in list. The entry's `expansion` is not used.
- FR-5: A word in prose of ASCII or full-width letters and digits is reported as `inconsistent acronym '<word>' (first written '<acronym>' at line <n>)` at the word when all of these hold:
  - its NFKC form, upper-cased, equals an acronym found in the file;
  - it is written differently from that acronym's first occurrence;
  - it is not all lower-case.
- FR-6: The acronyms are the `[[acronyms]]` entries of the configuration file (spec [config-dictionary](../config-dictionary/requirement.md) FR-2). Without them only the built-in list applies. The rule has no options of its own.
- FR-7: (Removed: invalid entries are an invalid configuration, config-dictionary FR-3 and FR-5.)

## Acceptance Criteria
- AC-1 (FR-1, FR-3): Given `a.md` = `"RAGを使う。RAGは便利。\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is `a.md:1:1: warning: acronym 'RAG' is not defined at first use [acronym-definition]` and exit code is 0.
- AC-2 (FR-2): Given `a.md` = `"RAG（検索拡張生成）を使う。RAGは便利。\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-2): Given `a.md` = `"Retrieval-Augmented Generation (RAG) is used. RAG helps.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-4 (FR-4): Given `a.md` = `"Use the API and JSON.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-4, FR-6): Given `.md-lint.toml` = `"[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n"` and the `a.md` of AC-1, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-1): Given `a.md` = `"# RAG\n\nRAG (Retrieval-Augmented Generation) is used.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-7 (FR-1): Given `a.md` = ``"`AST` and I use Go and X11.\n"``, when `md-lint --rule acronym-definition a.md`, then stdout is empty and exit code is 0.
- AC-8 (FR-5): Given `a.md` = `"RAG (retrieval) is used. Rag and ＲＡＧ differ. rag is cloth.\n"`, when `md-lint --rule acronym-definition a.md`, then stdout is
  ```text
  a.md:1:26: warning: inconsistent acronym 'Rag' (first written 'RAG' at line 1) [acronym-definition]
  a.md:1:34: warning: inconsistent acronym 'ＲＡＧ' (first written 'RAG' at line 1) [acronym-definition]
  ```
  and exit code is 0.
- AC-9 (FR-6): Given `.md-lint.toml` = `"[rules.acronym-definition]\nknown = [\"RAG\"]\n"` and the `a.md` of AC-1, when `md-lint --rule acronym-definition a.md`, then stdout is empty, stderr is `md-lint: .md-lint.toml: invalid config: unknown key 'rules.acronym-definition.known'` and exit code is 2.
- AC-10: (Removed: see config-dictionary AC-8.)
- AC-11: (Removed: see config-dictionary AC-8.)

## Out of Scope
- Checking that an expansion is correct.
- Acronyms with lower-case letters (e.g. `gRPC`) or dots (e.g. `U.S.`).
- Definitions given in a glossary elsewhere in the file or in other files.
- General spelling variants (rule `word-lint`).
