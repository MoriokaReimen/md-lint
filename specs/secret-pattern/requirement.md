---
type: Requirement
title: Secret and sensitive patterns
description: Report strings that look like secrets (API keys, tokens and private keys) or personal data (home paths, email addresses, phone numbers and private IP addresses).
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:01:16Z" }
---

# Secret and sensitive patterns

## Summary
Rule `secret-pattern`.
Documents and prompt examples are often sent to RAG stores and external LLMs; a pasted key or personal detail leaks with them.
This rule is a quick safety check before sending. Each finding is placed at the first character of its match.

Overrides contract C-29 and C-30: this rule scans every line of the file, frontmatter, code blocks and HTML included.

## Functional Requirements
- FR-1: Each match of a credential pattern is reported with its message below, severity `error`. The message never contains the matched value. A pattern does not match when directly preceded by an ASCII letter or digit.
  Each pattern is case-sensitive and is followed here by its message.
  - `AKIA[0-9A-Z]{16}`: `possible AWS access key`
  - `gh[pousr]_[A-Za-z0-9]{36,}`: `possible GitHub token`
  - `sk-ant-[A-Za-z0-9_-]{20,}`: `possible Anthropic API key`
  - `sk-[A-Za-z0-9]{20,}`: `possible secret key`
  - `xox[abprs]-[A-Za-z0-9-]{10,}`: `possible Slack token`
  - `AIza[0-9A-Za-z_-]{35}`: `possible Google API key`
  - `-----BEGIN ([A-Z]+ )*PRIVATE KEY-----`: `private key block`
- FR-2: A generic credential is this sequence:
  - a key (case-insensitive) that is one of these:
    - `api_key`, `api-key` or `apikey`;
    - `secret` or `token`;
    - `password` or `passwd`;
  - optionally a quote;
  - optional spaces, then `:` or `=`, then optional spaces;
  - an optional quote;
  - a value of at least 12 characters from `A-Z a-z 0-9 _ - . / + =`.

  Each one is reported as `possible hard-coded credential '<key as written>'`, severity `error`. It is not reported when its value contains an FR-1 match.
- FR-3: An FR-1 or FR-2 match is ignored when the part after its fixed prefix meets any of these conditions. For FR-2, that part is the value.
  - It contains `example` (case-insensitive).
  - It contains `xxxx` (case-insensitive).
  - It contains `****`.
  - It consists of one repeated character.
- FR-4: A local home path is reported as `local path '<path up to and including name>'`, severity `warning`. A local home path is `/home/<name>`, `/Users/<name>` or `<drive>:\Users\<name>`, where `<name>` is `[A-Za-z0-9._-]+` followed by `/` or `\`. Names `user`, `username`, `name`, `yourname` and `example` are ignored.
- FR-5: An email address (`[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}`) is reported as `email address '<address>'`, severity `warning`. It is not reported when its domain is one of these:
  - `example.com`, `example.org` or `example.net`, or a subdomain of one;
  - a domain that ends in `.example`, `.test`, `.invalid` or `.localhost`.
- FR-6: A Japanese phone number (`0\d{1,4}-\d{1,4}-\d{3,4}` with 10 or 11 digits in total, not directly preceded or followed by a digit or `-`) is reported as `phone number '<number>'`, severity `warning`.
- FR-7: A private IPv4 address is reported as `private IP address '<address>'`, severity `warning`. It is an address in `10.0.0.0/8`, `172.16.0.0/12` or `192.168.0.0/16` written as four decimal octets from 0 to 255. It must not be directly preceded or followed by a digit or `.` plus digit.
- FR-8: Option `allow` (array of strings, default `[]`): a match whose text contains any of these strings is not reported.

## Acceptance Criteria
- AC-1 (FR-1): Given `a.md` = `"key: AKIAABCDEFGHIJKLMNOP\n"`, when `md-lint --rule secret-pattern a.md`, then stdout is `a.md:1:6: error: possible AWS access key [secret-pattern]` and exit code is 1. <!-- pragma: allowlist secret -->
- AC-2 (FR-1, FR-2): Given `a.md` = ``"```sh\nexport TOKEN=ghp_abcdefghijabcdefghijabcdefghijabcdef\n```\n"``, when `md-lint --rule secret-pattern a.md`, then stdout is `a.md:2:14: error: possible GitHub token [secret-pattern]` and exit code is 1. <!-- pragma: allowlist secret -->
- AC-3 (FR-3): Given `a.md` = `"AKIAIOSFODNN7EXAMPLE and sk-xxxxxxxxxxxxxxxxxxxxxxxx\n"`, when `md-lint --rule secret-pattern a.md`, then stdout is empty and exit code is 0. <!-- pragma: allowlist secret -->
- AC-4 (FR-2): Given `a.md` = `"password: \"s3cr3tP4ssw0rd\"\n"`, when `md-lint --rule secret-pattern a.md`, then stdout is `a.md:1:1: error: possible hard-coded credential 'password' [secret-pattern]` and exit code is 1.
- AC-5 (FR-1): Given `a.md` = `"-----BEGIN RSA` + ` PRIVATE KEY-----\n"` (one line; split in two here so that this spec does not contain a key header). When `md-lint --rule secret-pattern a.md`, then stdout is `a.md:1:1: error: private key block [secret-pattern]` and exit code is 1. <!-- pragma: allowlist secret -->
- AC-6 (FR-1): Given `a.md` = `"---\napi_key: sk-ant-abcdefghijklmnopqrstu\n---\n"`, when `md-lint --rule secret-pattern a.md`, then stdout is `a.md:2:10: error: possible Anthropic API key [secret-pattern]` and exit code is 1. <!-- pragma: allowlist secret -->
- AC-7 (FR-4): Given `a.md` = `"See /home/aoi/project and /home/user/x and C:\\Users\\taro\\docs\n"` (the line is `See /home/aoi/project and /home/user/x and C:\Users\taro\docs`), when `md-lint --rule secret-pattern a.md`, then stdout is
  ```text
  a.md:1:5: warning: local path '/home/aoi' [secret-pattern]
  a.md:1:44: warning: local path 'C:\Users\taro' [secret-pattern]
  ```
  and exit code is 0.
- AC-8 (FR-5): Given `a.md` = `"Contact taro@corp.co.jp or a@example.com.\n"`, when `md-lint --rule secret-pattern a.md`, then stdout is `a.md:1:9: warning: email address 'taro@corp.co.jp' [secret-pattern]` and exit code is 0.
- AC-9 (FR-6, FR-7): Given `a.md` = `"Tel 03-1234-5678, host 192.168.0.10, 8.8.8.8\n"`, when `md-lint --rule secret-pattern a.md`, then stdout is
  ```text
  a.md:1:5: warning: phone number '03-1234-5678' [secret-pattern]
  a.md:1:24: warning: private IP address '192.168.0.10' [secret-pattern]
  ```
  and exit code is 0.
- AC-10 (FR-8): Given `.md-lint.toml` = `"[rules.secret-pattern]\nallow = [\"taro@corp.co.jp\"]\n"` and the `a.md` of AC-8, when `md-lint --rule secret-pattern a.md`, then stdout is empty and exit code is 0.

## Out of Scope
- Entropy-based secret detection and verifying keys against providers.
- Masking or removing matches.
- Personal names and addresses.
