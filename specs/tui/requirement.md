---
type: Requirement
title: Terminal user interface
description: Interactive terminal mode for editing the configuration and the word-lint dictionary and for running lint on the edited settings.
status: draft
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-12T12:21:19Z" }
---

# Terminal user interface

## Summary
`md-lint --tui [--config <FILE>] [PATH]...` opens a full-screen terminal UI built with `ratatui` and `crossterm`. It has three tabs: Rules (edit the configuration), Dictionary (edit the `word-lint` dictionary) and Lint (run lint with the settings being edited and look at the findings). Files change only when the user saves.

Overrides contract C-8: in TUI mode PATH is optional and defaults to `.`.

## Functional Requirements

### Start and exit
- FR-1: `--tui` runs the TUI with the PATH arguments as lint targets, or `.` when there are none.
- FR-2: When stdin or stdout is not a terminal, md-lint prints `md-lint: --tui needs a terminal` to stderr and exits with code 2.
- FR-3: `--tui` together with `--rule`, `--todo` or `--todo-file` prints `md-lint: --tui cannot be combined with <option>` to stderr, naming the first such option on the command line, and exits with code 2.
- FR-4: The configuration file is the `--config` file, or `md-lint.toml` in the current directory. If it does not exist the TUI starts with defaults and creates the file on save (overrides contract C-25 in TUI mode).
- FR-5: The dictionary file is the `dictionary` option of `word-lint` (spec [word-lint](../word-lint/requirement.md) FR-1), or `md-lint.dict.toml` next to the configuration file when that option is unset. If it does not exist the dictionary starts empty and is created on save (overrides word-lint FR-5 in TUI mode).
- FR-6: An invalid configuration (contract C-27) or dictionary (word-lint FR-6, FR-7) prints the same stderr message as a lint run and exits with code 2 before the screen opens.
- FR-7: The TUI uses the terminal's alternate screen and raw mode, and restores the terminal on every exit, including a panic.
- FR-8: After the user quits, md-lint exits with code 0.

### Layout and global keys
- FR-9: The first screen line is the tab bar `[1] Rules  [2] Dictionary  [3] Lint`; the last screen line is the status line. The title of the tab bar ends with ` *` while there are unsaved changes.
- FR-10: When the terminal is smaller than 80 columns or 24 rows, the screen shows only `Terminal too small: need at least 80x24` until it is resized.
- FR-11: When no text input or prompt is open: `1`, `2` and `3` switch to the Rules, Dictionary and Lint tab; `Tab` and `Shift+Tab` switch to the next and previous tab; `q` quits.
- FR-12: `Ctrl+S` saves; `Ctrl+C` quits. Both work in every state except while a prompt from FR-14 is open.
- FR-13: `Esc` closes an open text input or prompt without changing anything.
- FR-14: Quitting with unsaved changes opens the prompt `Unsaved changes. Save before quitting? (y/n/Esc)`. `y` saves and quits, or stays when the save fails; `n` quits without saving; `Esc` closes the prompt.

### Rules tab
- FR-15: The left pane lists every rule in byte-wise order as `[x] <rule-id>  <severity>` when enabled or `[ ] <rule-id>  <severity>` when disabled, where `<severity>` is `default`, `error` or `warning`. `Up` and `Down` select a rule.
- FR-16: `Space` toggles `enabled` of the selected rule.
- FR-17: `s` cycles the `severity` of the selected rule through `default`, `error`, `warning`, where `default` means the key is not set.
- FR-18: The right pane lists the options of the selected rule as defined in its spec, one per line, as `<name> = <value>` in TOML syntax, followed by `  (default)` when the value is not set in the configuration. A rule without options shows `No options.`
- FR-19: `Enter` in the left pane moves the selection into the right pane; `Esc` there moves it back. In the right pane `Up` and `Down` select an option, and `x` resets the selected option to its default.
- FR-20: `Enter` on an option opens a text input filled with the current value in TOML syntax. `Enter` in the input parses the text as a TOML value of the option's type and applies it.
- FR-21: Text that is not a valid value of the option's type keeps the input open and shows `invalid value for <name>: expected <type>` in the status line, where `<type>` is `integer`, `float`, `boolean`, `string`, `array of strings` or `table of strings`.

### Dictionary tab
- FR-22: The first line of the tab is `Dictionary: <path>`. Below it each term is listed as `<preferred> <- <variant>, <variant>, ...` in dictionary order; an empty dictionary shows `No terms.` `Up` and `Down` select a term.
- FR-23: `a` adds a term: it opens the input `Preferred: `, then the input `Variants (comma-separated): `. Variants are split at `,` and `、`, trimmed, and empty parts are dropped. The new term is appended.
- FR-24: `e` edits the selected term with the same two inputs, filled with its current values.
- FR-25: `d` opens the prompt `Delete term '<preferred>'? (y/n)`; `y` deletes the term, `n` or `Esc` keeps it.
- FR-26: An empty preferred term is refused with `preferred term cannot be empty` in the status line. A string that would appear twice in the dictionary is refused with `duplicate term '<string>'`. A refused input stays open.

### Lint tab
- FR-27: The first line of the tab is `Targets: <paths>`, the targets of FR-1 separated by spaces.
- FR-28: `r` runs lint on the targets with the configuration and dictionary as currently edited, saved or not, following contract C-34 to C-38. While it runs the tab shows `Linting...` and keys keep working.
- FR-29: After a run the tab lists one finding per line in contract C-13 format and C-17 order, followed by the summary line `<e> errors, <w> warnings in <f> files`, where `<f>` is the number of files linted. A run without findings shows `No findings.` above the summary. `Up` and `Down` scroll the list.
- FR-30: A runtime error of a run (contract C-22, C-23) is shown in the status line with the same text as on stderr.
- FR-31: `t` writes the findings of the last run to `todo.md` in the current directory in the format of spec [todo-output](../todo-output/requirement.md) FR-3 and FR-4, and shows `wrote todo.md` in the status line. Before the first run it shows `no lint results yet`.

### Saving
- FR-32: Saving writes the configuration file and, when the dictionary changed, the dictionary file, then shows `saved <file>` or `saved <file>, <file>` in the status line and clears the unsaved mark.
- FR-33: When `md-lint.dict.toml` is used because `dictionary` was unset (FR-5) and the dictionary is saved, the configuration gets `dictionary = "md-lint.dict.toml"` in `[rules.word-lint]`.
- FR-34: Saving keeps comments, key order and every key the user did not change. An edited setting equal to its default is removed, and a `[rules.<rule-id>]` table left empty is removed.
- FR-35: When a file cannot be written, the status line shows `cannot save <file>: <reason>` and the changes stay unsaved.

## Acceptance Criteria
The TUI is tested with its state driven by key events and rendered to a `ratatui` `TestBackend` of 80×24 cells in a temporary directory. "Screen shows X" means some screen line contains X.
- AC-1 (FR-2): When `md-lint --tui` runs with stdin and stdout not connected to a terminal, then stdout is empty, stderr is `md-lint: --tui needs a terminal` and exit code is 2.
- AC-2 (FR-3): When `md-lint --tui --todo a.md`, then stderr is `md-lint: --tui cannot be combined with --todo` and exit code is 2.
- AC-3 (FR-6): Given `md-lint.toml` = `"[rules.nope]\n"`, when `md-lint --tui` runs, then stderr is `md-lint: md-lint.toml: invalid config: unknown rule 'nope'` and exit code is 2.
- AC-4 (FR-1, FR-9, FR-27): Given no arguments, when the TUI starts and `3` is pressed, then the first screen line contains `[1] Rules  [2] Dictionary  [3] Lint` and the screen shows `Targets: .`.
- AC-5 (FR-10): Given a `TestBackend` of 79×24, when the TUI renders, then the screen shows `Terminal too small: need at least 80x24`.
- AC-6 (FR-15, FR-16, FR-17): Given no `md-lint.toml`, when the TUI starts, then the screen shows `[x] acronym-definition  default`; after `Space`, the screen shows `[ ] acronym-definition  default`; after `s`, `[ ] acronym-definition  error`.
- AC-7 (FR-16, FR-32, FR-4): Given no `md-lint.toml`, when the keys `Space`, `Ctrl+S` are sent, then `md-lint.toml` is `"[rules.acronym-definition]\nenabled = false\n"` and the status line shows `saved md-lint.toml`.
- AC-8 (FR-18, FR-19, FR-20, FR-32): Given no `md-lint.toml`, when `Down` is pressed until `section-size` is selected, then `Enter`, and the screen shows `max_tokens = 1000  (default)`; after `Enter`, replacing the input text with `2000`, `Enter` and `Ctrl+S`, then the screen shows `max_tokens = 2000` and `md-lint.toml` is `"[rules.section-size]\nmax_tokens = 2000\n"`.
- AC-9 (FR-21): In the state of AC-8 with the input open, when the text is replaced with `abc` and `Enter` is pressed, then the status line shows `invalid value for max_tokens: expected integer` and the input is still open.
- AC-10 (FR-19, FR-34): Given `md-lint.toml` = `"[rules.section-size]\nmax_tokens = 2000\n[rules.markup-noise]\nmax_blank_lines = 1 # keep\n"`, when `section-size` is selected, `Enter`, `x`, `Ctrl+S`, then `md-lint.toml` is `"[rules.markup-noise]\nmax_blank_lines = 1 # keep\n"`.
- AC-11 (FR-18): Given no `md-lint.toml`, when `heading-hierarchy` is selected, then the right pane shows `No options.`
- AC-12 (FR-5, FR-22, FR-23, FR-32, FR-33): Given no `md-lint.toml`, when `2` is pressed, then the screen shows `Dictionary: md-lint.dict.toml` and `No terms.`; after `a`, typing `サーバー`, `Enter`, typing `サーバ, server`, `Enter`, the screen shows `サーバー <- サーバ, server`; after `Ctrl+S`, `md-lint.dict.toml` is `"[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\", \"server\"]\n"`, `md-lint.toml` is `"[rules.word-lint]\ndictionary = \"md-lint.dict.toml\"\n"`, and the status line shows `saved md-lint.toml, md-lint.dict.toml`.
- AC-13 (FR-26): In the Dictionary tab after AC-12, when `a`, typing `サーバ`, `Enter` are sent, then the status line shows `duplicate term 'サーバ'` and the `Preferred: ` input is still open.
- AC-14 (FR-24, FR-25): Given `md-lint.dict.toml` = `"[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\n"` and no `md-lint.toml`, when `2`, `e`, `Enter`, replacing the variants text with `a、ａ`, `Enter` are sent, then the screen shows `A <- a, ａ`; after `d`, the screen shows `Delete term 'A'? (y/n)`; after `y`, the screen shows `No terms.`
- AC-15 (FR-28, FR-29): Given `a.md` = `"# A\n### B\n"` and no `md-lint.toml`, when `md-lint --tui a.md` starts and `3`, `r` are sent and the run finishes, then the screen shows `a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]` and the summary line ends with `in 1 files`.
- AC-16 (FR-28): Given the `a.md` of AC-15 and no `md-lint.toml`, when the TUI starts with target `a.md`, `Down` is pressed until `heading-hierarchy` is selected, `Space`, `3`, `r` are sent and the run finishes, then no screen line contains `[heading-hierarchy]` and `md-lint.toml` does not exist.
- AC-17 (FR-30): When `md-lint --tui nope.md` starts and `3`, `r` are sent and the run finishes, then the status line shows `md-lint: nope.md: No such file or directory`.
- AC-18 (FR-31): Given AC-15 after the run, when `t` is pressed, then `todo.md` exists with the content that `md-lint --todo a.md` would write, and the status line shows `wrote todo.md`. Before any run, `t` shows `no lint results yet`.
- AC-19 (FR-14, FR-9): Given no `md-lint.toml`, when `Space` is pressed, then the tab bar title ends with ` *`; after `q`, the screen shows `Unsaved changes. Save before quitting? (y/n/Esc)`; after `Esc`, the TUI is still running; after `q`, `n`, the TUI exits and `md-lint.toml` does not exist.
- AC-20 (FR-35): Given `md-lint.toml` is a directory, when `Space`, `Ctrl+S` are sent, then the status line starts with `cannot save md-lint.toml: ` and the tab bar title still ends with ` *`.
- AC-21 (FR-7, FR-8): When the TUI runs in a real terminal (manual check) and the user presses `q` with no unsaved changes, then the shell prompt returns on the normal screen with echo enabled and exit code is 0.
- AC-22 (FR-11, FR-12, FR-13): Given no `md-lint.toml`, when `2` is pressed, then the Dictionary tab is shown; after `Tab`, the Lint tab; after `Shift+Tab`, the Dictionary tab; after `a`, typing `1` and `Esc`, the Dictionary tab is still shown with `No terms.` and no input open; after `Ctrl+C`, the TUI exits.

## Out of Scope
- Mouse support and custom key bindings.
- Editing Markdown files or jumping from a finding to an editor.
- Repairing an invalid configuration or dictionary inside the TUI.
- Changing the lint targets inside the TUI.
- Filtering or sorting findings.
