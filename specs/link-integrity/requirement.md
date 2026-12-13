---
type: Requirement
title: Link and anchor integrity
description: Report relative links and images whose local file does not exist and heading anchors that match no heading.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Link and anchor integrity

## Summary
Rule `link-integrity`.
A broken reference sends an agent or a RAG pipeline down a wrong path.
This rule checks local link targets and heading anchors.
Every finding has severity `error` and is placed at the link's `[` or the image's `!`.

## Functional Requirements
- FR-1: A destination is relative when it does not start with a URI scheme (`[A-Za-z][A-Za-z0-9+.-]*:`), with `/`, or with `#`.
- FR-2: For a relative destination of a link or image, the path part (before the first `#` or `?`, percent-decoded) is resolved against the directory of the file that contains it. If no file or directory exists there, it is reported as `link target not found: <destination>`, with the destination as written.
- FR-3: A destination that starts with a URI scheme or with `/` is not checked.
- FR-4: A destination `#<fragment>` is reported as `anchor not found: #<fragment>` when no heading in the same file has the slug `<fragment>`.
- FR-5: A relative destination `<path>#<fragment>` whose path names an existing file ending in `.md` is reported as `anchor not found: <path>#<fragment>` when no heading in that file has the slug `<fragment>`.
- FR-6: A heading's slug is made from its plain text in three steps:
  1. The text is lower-cased.
  2. Every character is removed that is not a Unicode letter, Unicode number, space, `-` or `_`.
  3. Each space is then replaced by `-`.
- FR-7: When two or more headings in a file have the same slug, the second gets the suffix `-1`, the third `-2`, and so on.
- FR-8: A fragment is percent-decoded before it is compared with slugs. The comparison is exact.
- FR-9: Reference-style links and images are checked through their link reference definitions. Unused definitions are not checked.

## Acceptance Criteria
- AC-1 (FR-1, FR-2): Given `a.md` = `"[x](b.md)\n"` and no `b.md`, when `md-lint --rule link-integrity a.md`, then stdout is `a.md:1:1: error: link target not found: b.md [link-integrity]` and exit code is 1.
- AC-2 (FR-2): Given `a.md` = `"[x](b.md)\n"` and `b.md` = `"b\n"`, when `md-lint --rule link-integrity a.md`, then stdout is empty and exit code is 0.
- AC-3 (FR-2): Given `docs/a.md` = `"[x](../b.md) ![i](img/p.png)\n"`, `b.md` = `"b\n"` and no `docs/img/p.png`, when `md-lint --rule link-integrity docs/a.md`, then stdout is `docs/a.md:1:14: error: link target not found: img/p.png [link-integrity]` and exit code is 1.
- AC-4 (FR-2, FR-8): Given `a.md` = `"[x](my%20file.md)\n"` and `my file.md` = `"m\n"`, when `md-lint --rule link-integrity a.md`, then stdout is empty and exit code is 0.
- AC-5 (FR-3): Given `a.md` = `"[x](https://example.com/none) [y](/abs.md) [z](mailto:a@example.com)\n"`, when `md-lint --rule link-integrity a.md`, then stdout is empty and exit code is 0.
- AC-6 (FR-4, FR-6): Given `a.md` = `"# Getting Started\n[x](#getting-started) [y](#missing)\n"`, when `md-lint --rule link-integrity a.md`, then stdout is `a.md:2:23: error: anchor not found: #missing [link-integrity]` and exit code is 1.
- AC-7 (FR-5): Given `a.md` = `"[x](b.md#setup) [y](b.md#nope)\n"` and `b.md` = `"## Setup\n"`, when `md-lint --rule link-integrity a.md`, then stdout is `a.md:1:17: error: anchor not found: b.md#nope [link-integrity]` and exit code is 1.
- AC-8 (FR-6): Given `a.md` = `"# はじめに: 概要 (v2)\n[x](#はじめに-概要-v2)\n"`, when `md-lint --rule link-integrity a.md`, then stdout is empty and exit code is 0.
- AC-9 (FR-7): Given `a.md` = `"# A\n## A\n[x](#a-1) [y](#a-2)\n"`, when `md-lint --rule link-integrity a.md`, then stdout is `a.md:3:11: error: anchor not found: #a-2 [link-integrity]` and exit code is 1.
- AC-10 (FR-8): Given `a.md` = `"# Café\n[x](#caf%C3%A9)\n"`, when `md-lint --rule link-integrity a.md`, then stdout is empty and exit code is 0.
- AC-11 (FR-9): Given `a.md` = `"[x][r]\n\n[r]: missing.md\n[u]: unused.md\n"`, when `md-lint --rule link-integrity a.md`, then stdout is `a.md:1:1: error: link target not found: missing.md [link-integrity]` and exit code is 1.

## Out of Scope
- Checking external URLs over the network.
- Resolving `/`-rooted paths (no project root is known).
- Anchors in non-Markdown targets and explicit HTML `id` attributes.
