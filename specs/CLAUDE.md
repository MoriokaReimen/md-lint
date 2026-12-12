# specs/

Feature requirements for md-lint. Each feature's `requirement.md` is the source of truth for its implementation and tests (see the workflow in the root `CLAUDE.md`).

## Layout
```
specs/
└── <feature-name>/
    └── requirement.md    # requirements for one feature
```

- `<feature-name>` is kebab-case (e.g. `heading-levels`). The same name is used for the branch (`feature/<feature-name>`) and the integration test file (`tests/<feature-name>.rs`).
- One feature per directory. Put supporting files (sample Markdown inputs, expected outputs) next to `requirement.md` in the same directory.

## requirement.md Format
Use these sections so requirements map directly to tests:

```markdown
# <Feature title>

## Summary
One or two sentences on what the feature does and why.

## Functional Requirements
- FR-1: <one testable behavior>
- FR-2: ...

## Acceptance Criteria
- AC-1 (FR-1): Given <input>, when <command>, then <output / exit code>.
- AC-2 ...

## Out of Scope
- <behavior this feature must not add>
```

- Give every requirement and criterion an ID (`FR-n`, `AC-n`) and reference those IDs in test names or comments.
- Acceptance criteria must state concrete inputs, CLI arguments, expected output, and exit codes.

## Rules for Claude
- Treat specs as read-only. Do not create, edit, or delete files under `specs/` unless the user asks.
- If a spec is missing, incomplete, or contradictory, stop and ask instead of filling the gap yourself.
