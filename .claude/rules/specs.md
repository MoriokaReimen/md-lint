---
paths:
  - "**/specs/**"
---

# Spec documents

Adds to `specs/CLAUDE.md` (format, IDs, read-only rule) and `CLAUDE.md` → Workflow step 2.

## Writing or editing a spec (only when the user asks)
- Ask about every behavior the user has not stated. Do not invent output text, exit codes or edge cases.
- One behavior per FR. If an FR needs "and", split it.
- Replace untestable words such as "should", "properly", "fast" or "clean" with an observable result. That result is the exact output, the exit code or the file content.
- Every FR has at least one AC; every AC names its FR and gives input, command, exact stdout/stderr and exit code.
- Put app-wide rules (output format, exit codes, CLI flags shared by all features) in `contract.md`, not in a feature spec.
- Keep fixtures minimal: the smallest Markdown that shows the behavior.

## Reviewing a spec before implementing
Do this review before writing any test or code for the spec.
- Check it against `contract.md`: a conflict without an explicit "Overrides C-n" is a question for the user.
- List what is missing (empty input, missing file, multiple files, no findings) and ask; do not decide.

## Changing a spec that is already implemented
A spec change can break tests and code that already pass.
- Name the tests and code the change affects.
- To find them, search for the FR/AC IDs in `tests/` and `src/`.
