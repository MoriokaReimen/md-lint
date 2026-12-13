---
paths:
  - "**/tests/**/*.rs"
  - "**/src/**/*.rs"
---

# Testing

Test names carry FR/AC IDs (`specs/CLAUDE.md`).

- Each feature has at least one unit test and at least one integration test.
- Unit tests check individual functions, data structures, and edge cases in isolation.
- Integration tests run the CLI end to end and assert on exit codes and output format as specified in `requirement.md` and `contract.md`.

## Integration tests (`tests/<feature-name>.rs`)
- Run the built binary through `env!("CARGO_BIN_EXE_<bin-name>")` with `std::process::Command`, unless `assert_cmd` is already a dev-dependency.
- Assert the whole stdout, the whole stderr and the exit code. Do not use `contains` when the spec gives exact output.
- Load fixtures by absolute path: `concat!(env!("CARGO_MANIFEST_DIR"), "/specs/<feature-name>/<file>")`. The working directory of a test is not guaranteed.
- One test per AC at least. Split a test that covers more than one AC.

## Unit tests (`#[cfg(test)] mod tests`)
- Pass Markdown as string literals; no file or process I/O.
- Cover these edge cases:
  - empty input
  - only whitespace
  - no trailing newline
  - CRLF line endings
  - code blocks that look like the syntax being checked

## Always
- Tests are deterministic: no network, clock or random input. Temporary files go in a directory unique to the test.
- Never weaken or delete a test to make it pass. If a test contradicts the spec, report it.
- A new test must first fail for the expected reason, not a typo or wrong path.
