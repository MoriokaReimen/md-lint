---
type: Requirement
title: Terminal user interface
description: Interactive terminal mode for editing the configuration and its dictionary, choosing the files and directories to lint and running lint on the edited settings.
status: draft
generated: { by: claude-code/claude-fable-5-2, at: "2026-12-14T08:21:27Z" }
---

# Terminal user interface

## Summary
`md-lint --tui [--config <FILE>] [PATH]...` opens a full-screen terminal UI built with `ratatui` and `crossterm`. It has three tabs:

- Lint: choose the files to lint (`target`), run lint with the settings being edited and look at the findings.
- Dictionary: edit the terms and acronyms of the configuration.
- Config: edit the configuration.

Files change only when the user saves. Lists and commands follow vim key bindings, panes are bordered and colored, and inputs and prompts open as popups. A Help box in the Config tab explains the selected rule or option, with an example. Every configuration file the TUI saves has comments that describe the file and each setting the TUI adds to it.

Overrides contract C-8: in TUI mode PATH is optional and defaults to `.`.

Overrides contract C-5 (FR-83): in TUI mode directories whose name starts with `.` are searched too.

## Functional Requirements

### Start and exit
- FR-1: `--tui` runs the TUI with the PATH arguments as lint targets, or `.` when there are none.
- FR-2: When stdin or stdout is not a terminal, md-lint prints `md-lint: --tui needs a terminal` to stderr and exits with code 2.
- FR-3: `--tui` together with `--rule`, `--todo`, `--todo-file` or `--fix` prints `md-lint: --tui cannot be combined with <option>` to stderr and exits with code 2. `<option>` names the first such option on the command line.
- FR-4: The configuration file is the `--config` file, or `.md-lint.toml` in the current directory. If it does not exist the TUI starts with defaults and the preset terms (FR-66) and creates the file on save (overrides contract C-25 in TUI mode).
- FR-5: (Removed: the dictionary is part of the configuration file, spec [config-dictionary](../config-dictionary/requirement.md).)
- FR-6: An invalid configuration (contract C-27, config-dictionary FR-3 to FR-5) prints the same stderr message as a lint run and exits with code 2 before the screen opens.
- FR-7: The TUI uses the terminal's alternate screen and raw mode, and restores the terminal on every exit, including a panic.
- FR-8: After the user quits, md-lint exits with code 0.
- FR-84: The TUI opens on the Lint tab.

### Layout and global keys
- FR-9: The first screen line is the tab bar `[1] Lint  [2] Dictionary  [3] Config`; the second-to-last line is the key-hint line (FR-46); the last screen line is the status line. The title of the tab bar ends with ` *` while there are unsaved changes. The label of the selected tab is drawn bold and reversed.
- FR-10: When the terminal is smaller than 80 columns or 24 rows, the screen shows only `Terminal too small: need at least 80x24` until it is resized.
- FR-11: When no text input or prompt is open: `1`, `2` and `3` switch to the Lint, Dictionary and Config tab; `Tab` and `Shift+Tab` switch to the next and previous tab; `q` quits.
- FR-12: `Ctrl+S` saves; `Ctrl+C` quits. Both work in every state except while a prompt from FR-14 is open.
- FR-13: `Esc` closes an open text input, prompt or popup without changing anything.
- FR-14: Quitting with unsaved changes opens the prompt `Unsaved changes. Save before quitting? (y/n/Esc)`. `y` saves and quits, or stays when the save fails; `n` quits without saving; `Esc` closes the prompt.

### Config tab
- FR-15: The left pane lists every rule in byte-wise order as `[x] <rule-id>  <severity>` when enabled or `[ ] <rule-id>  <severity>` when disabled, where `<severity>` is `default`, `error` or `warning`. `Up` and `Down` select a rule.
- FR-16: `Space` toggles `enabled` of the selected rule.
- FR-17: `s` cycles the `severity` of the selected rule through `default`, `error`, `warning`, where `default` means the key is not set.
- FR-18: The right pane lists the options of the selected rule as defined in its spec, one per line. Each line is `<name> = <value>` in TOML syntax, followed by `  (default)` when the value is not set in the configuration. A rule without options shows `No options.`
- FR-19: `Enter` in the left pane moves the selection into the right pane; `Esc` there moves it back. In the right pane `Up` and `Down` select an option, and `x` resets the selected option to its default.
- FR-20: `Enter` on an option opens a text input filled with the current value in TOML syntax. `Enter` in the input parses the text as a TOML value of the option's type and applies it.
- FR-21: Text that is not a valid value of the option's type keeps the input open and shows `invalid value for <name>: expected <type>` in the status line. `<type>` is one of these names:
  - `integer`
  - `float`
  - `boolean`
  - `string`
  - `array of strings`
  - `table of strings`

### Dictionary tab
- FR-22: The tab shows two bordered boxes side by side. On the left is the terms box titled `Dictionary: <path>`, where `<path>` is the configuration file (FR-4). On the right is the acronyms box (FR-54). Inside the terms box each term is listed as `<preferred> <- <variant>, <variant>, ...` in dictionary order; an empty dictionary shows `No terms.` `Up` and `Down` select a term.
- FR-23: With the terms box focused, `a` adds a term: it opens the input `Preferred: `, then the input `Variants (comma-separated): `. Variants are split at `,` and `、`, trimmed, and empty parts are dropped. The new term is appended.
- FR-24: With the terms box focused, `e` edits the selected term with the same two inputs, filled with its current values.
- FR-25: With the terms box focused, `d` opens the prompt `Delete term '<preferred>'? (y/n)`; `y` deletes the term, `n` or `Esc` keeps it.
- FR-26: An empty preferred term is refused with `preferred term cannot be empty` in the status line. A string that would appear twice in the dictionary is refused with `duplicate term '<string>'`. A refused input stays open.

### Lint tab
- FR-27: The findings are in a bordered box titled `Targets: <paths>`, the targets of FR-1 separated by spaces.
- FR-28: `r` runs lint on the targets with the configuration as currently edited, saved or not, following contract C-34 to C-38. While it runs the tab shows `Linting...` and keys keep working.
- FR-29: After a run the tab lists one finding per line in contract C-13 format and C-17 order. The summary line `<e> errors, <w> warnings in <f> files` follows, where `<f>` is the number of files linted. A run without findings shows `No findings.` above the summary. `Up` and `Down` scroll the list.
- FR-30: A runtime error of a run (contract C-22, C-23) is shown in the status line with the same text as on stderr.
- FR-31: `t` writes the findings of the last run to `todo-<time>.md` (spec [todo-output](../todo-output/requirement.md) FR-1) in the current directory. The format is that of spec todo-output FR-3 and FR-4. It then shows `wrote todo-<time>.md` in the status line. Before the first run it shows `no lint results yet`.

### Saving
- FR-32: Saving writes the configuration file, then shows `saved <file>` in the status line and clears the unsaved mark.
- FR-33: (Removed: there is no dictionary file.)
- FR-34: Saving keeps comments, key order and every key the user did not change. An edited setting equal to its default is removed, and a `[rules.<rule-id>]` table left empty is removed.
- FR-35: When a file cannot be written, the status line shows `cannot save <file>: <reason>` and the changes stay unsaved.

### Vim key bindings
These keys work when no text input, prompt or popup is open, in addition to the keys above.
- FR-36: `j` and `k` act as `Down` and `Up` in every list: rules, options, terms, acronyms and findings.
- FR-37: `g` and `Home` select the first row of the focused list; `G` and `End` select the last row. In the Lint tab they scroll to the first and last finding.
- FR-38: `Ctrl+D` and `Ctrl+U` move the selection of the focused list 10 rows down and up, stopping at the first and last row.
- FR-39: In the Config tab, `l` acts as `Enter` in the left pane and `h` acts as `Esc` in the right pane.
- FR-40: `i` on an option acts as `Enter` (FR-20).
- FR-41: `:` opens the command input `:` on the key-hint line. `Enter` runs the typed command and closes the input; `Esc` closes it without running anything.
- FR-42: The commands are:
  - `w`: save (FR-32).
  - `q`: quit.
  - `q!`: quit without saving.
  - `wq` or `x`: save, then quit; stay when the save fails.
- FR-43: `q` with unsaved changes does not quit and shows `unsaved changes (add ! to override)` in the status line.
- FR-44: Any other command shows `not a command: <text>` in the status line, where `<text>` is the typed text without `:`.

### Look
- FR-45: Each pane is a bordered box. In the Config tab the left box is titled `Rules` and the right box `Options: <rule-id>`. The border of the pane that has the selection is cyan; other borders use the default color.
- FR-46: The key-hint line shows the main keys of the current state:
  - Config tab, left pane: `j/k move  Space toggle  s severity  l/Enter options  ? help  q quit`
  - Config tab, right pane: `j/k move  i/Enter edit  x reset  h/Esc back  ? help`
  - Dictionary tab: `j/k move  h/l box  a add  e edit  d delete  p presets  ? help  q quit`
  - Lint tab: `j/k scroll  r run  f files  F fix  t todo  ? help  q quit`
  - `Files` popup (FR-74): `j/k move  l/h open/close  Space toggle  a all  Esc close`
  - A text input or prompt is open: `Enter apply  Esc cancel`
- FR-47: In the rule list, `[x]` is green and `[ ]` is dark gray; the severity `error` is red and `warning` is yellow. The selected row of every list is drawn reversed.
- FR-48: In the Lint tab, a finding line is red when its severity is `error` and yellow when it is `warning`. The summary line is bold.
- FR-49: A text input (FR-20, FR-23, FR-24) opens as a bordered popup titled `Input` in the middle of the screen, showing `<label><text>_`.
- FR-50: A prompt (FR-14, FR-25) opens as a bordered popup titled `Confirm` in the middle of the screen, showing the prompt text.
- FR-51: `?` opens a bordered popup titled `Keys` in the middle of the screen with these lines:
  ```text
  1/2/3 Tab S-Tab  switch tab
  j/k Down/Up      move
  g/G Home/End     first/last
  Ctrl+D/Ctrl+U    10 rows down/up
  h/l              leave/enter pane
  Space            toggle rule
  s                cycle severity
  i/Enter          edit option
  x                reset option
  a/e/d            add/edit/delete entry
  p                add preset terms
  r                run lint
  f                select files
  F                fix files
  t                write TODO file
  :w :q :wq :q!    save/quit
  Ctrl+S/Ctrl+C    save/quit
  ?                this help
  ```
- FR-52: While the `Keys` popup is open, `?`, `q` and `Esc` close it. `Ctrl+S` and `Ctrl+C` work as in FR-12, and every other key is ignored.
- FR-53: After a run with findings, the Lint tab shows a bordered box titled `Findings per rule` below the findings box. It holds a horizontal bar chart with one bar per rule that has findings, at most 5 bars. Each bar is labeled with the rule id and its count. The bars are ordered by count descending and then by rule id byte-wise. A run without findings shows no chart.

### Acronyms
- FR-54: The acronyms box is titled `Acronyms`. Inside it each `[[acronyms]]` entry (config-dictionary FR-2) is listed as `<name>  <expansion>` in dictionary order; an empty list shows `No acronyms.`
- FR-55: In the Dictionary tab the terms box is focused when the tab opens. `l` and `Right` focus the acronyms box; `h` and `Left` focus the terms box. The focused box has a cyan border (FR-45). `Up` and `Down` select an entry of the focused box.
- FR-56: With the acronyms box focused, `a` opens the input `Acronym: `, then the input `Expansion: `. Both texts are trimmed. The new acronym is appended.
- FR-57: With the acronyms box focused, `e` edits the selected acronym with the same two inputs, filled with its current values.
- FR-58: With the acronyms box focused, `d` opens the prompt `Delete acronym '<name>'? (y/n)`; `y` deletes the acronym, `n` or `Esc` keeps it.
- FR-59: The `Acronym: ` input is refused with `invalid acronym '<name>'` or `duplicate acronym '<name>'` (config-dictionary FR-5), and the `Expansion: ` input with `empty expansion for '<name>'`, in the status line. A refused input stays open.
- FR-60: Saving writes terms as `[[terms]]` tables and acronyms as `[[acronyms]]` tables in the configuration file. A table the TUI adds goes after every existing table of its kind. In a file the TUI creates, every `[rules.<rule-id>]` table comes before the first `[[terms]]` table. In such a file every `[[terms]]` table also comes before the first `[[acronyms]]` table.

### Help box
- FR-61: In the Config tab the right column holds a bordered box titled `Help` on top and the `Options: <rule-id>` box below it. The Help box is 9 rows tall: 7 text lines plus its two borders. The Options box takes the rest of the height. The Help box text wraps at word boundaries to the box width.
- FR-62: When the left pane has the selection, the Help box shows the description of the selected rule from the texts of FR-64.
- FR-63: When the right pane has the selection, the Help box shows three parts for the selected option, from the texts of FR-64, each starting on a new line:
  - the option's description;
  - `Type: <type>  Default: <default>`, where `<type>` is a name from FR-21 and `<default>` is the default value in TOML syntax as in FR-18;
  - `Example: <name> = <example>`.
- FR-64: The texts are listed in the two subsections below: one description per rule, and one description and one example per option.
- FR-65: Every rule has a description and every option has a description and an example in FR-64. Each example is a valid value of the option's type and differs from its default. Every Help box text of FR-62 and FR-63 fits in the 7 text lines of FR-61 at an 80-column screen.

#### Rule descriptions (FR-64)
- `acronym-definition`: Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.
- `code-table-integrity`: Code blocks and tables: unclosed fences, fences without a language, empty table cells.
- `context-clarity`: Phrases that need context the reader may not have, such as `see above`.
- `duplicate-section`: Sections that are almost the same as an earlier section, in any input file.
- `freshness`: Documents whose frontmatter date (updated, last_reviewed or version) is too old.
- `frontmatter`: YAML or TOML frontmatter with syntax errors or missing keys.
- `gfm-lint`: GitHub Flavored Markdown mistakes: task list markers, strikethrough, bare URLs, filtered HTML tags and table delimiter rows.
- `heading-content-alignment`: Level-1 or level-2 sections with many paragraphs but no subheadings.
- `heading-hierarchy`: Skipped heading levels, such as # followed by ###.
- `link-integrity`: Links to files or anchors that do not exist.
- `markup-noise`: Visual noise: runs of blank lines, repeated symbols and large HTML comments.
- `paragraph-nesting`: Paragraphs that are too long and lists nested too deeply.
- `redundant-expression`: Wordy phrases, too many など and vague words.
- `secret-pattern`: Hard-coded secrets: API keys, tokens and passwords.
- `section-size`: Sections that are too long or too short.
- `sentence-complexity`: Hard-to-read sentences: many commas, a distant subject, passives, chains of の.
- `sentence-lint`: Sentences that are too long.
- `syntax-lint`: Markdown syntax mistakes.
- `word-lint`: Inconsistent wording, using the [[terms]] of the configuration.

#### Option descriptions and examples (FR-64)
- `code-table-integrity`
  - `max_empty_run`: Most consecutive empty cells allowed in one table row. Example: `2`.
- `context-clarity`
  - `extra_references`: Extra context-dependent references to report, added to the built-in list. Example: `["前述の通り", "as mentioned"]`.
  - `extra_instructions`: Extra vague instructions to report, added to the built-in list. Example: `["いい感じに", "handle appropriately"]`.
- `duplicate-section`
  - `min_chars`: Sections shorter than this many characters are not compared. Example: `200`.
  - `similarity`: Report a section at least this similar to an earlier one, from 0.0 to 1.0. Example: `0.8`.
- `freshness`
  - `max_age_days`: Report a document last updated more than this many days ago. Example: `180`.
- `frontmatter`
  - `required_keys`: Top-level keys every frontmatter must have. Example: `["title", "updated"]`.
- `heading-content-alignment`
  - `max_paragraphs`: Most paragraphs allowed in a section without subheadings. Example: `8`.
- `markup-noise`
  - `max_blank_lines`: Most consecutive blank lines allowed outside code blocks. Example: `1`.
  - `min_symbol_run`: Report a run of this many identical symbols or more. Example: `3`.
  - `max_comment_lines`: Most lines an HTML comment may span. Example: `10`.
- `paragraph-nesting`
  - `max_paragraph_chars`: Most characters allowed in one paragraph. Example: `600`.
  - `max_list_depth`: Deepest list nesting allowed. Example: `2`.
- `redundant-expression`
  - `phrases`: Extra phrases to report, as phrase = replacement; an empty replacement means remove it. An entry with a built-in phrase replaces it. Example: `{ "することができる" = "できる" }`.
  - `max_nado`: Most など allowed in one sentence. Example: `2`.
  - `vague_words`: Extra vague words to report, added to the built-in list. Example: `["適宜", "some"]`.
- `secret-pattern`
  - `allow`: A match that contains any of these strings is not reported. Example: `["EXAMPLE", "dummy"]`.
- `section-size`
  - `max_tokens`: Most estimated tokens allowed in a section body. Example: `2000`.
  - `min_lines`: Fewest non-blank lines a non-empty section body should have. Example: `1`.
- `sentence-complexity`
  - `max_commas`: Most commas (、 ， ,) allowed in one sentence. Example: `4`.
  - `max_subject_distance`: Most characters allowed between the subject (は/が) and the end of the sentence. Example: `40`.
  - `max_passives`: Most passive forms allowed in one sentence. Example: `1`.
  - `min_no_chain`: Report a chain of this many の or more. Example: `3`.
- `sentence-lint`
  - `max_chars`: Most characters allowed in a Japanese sentence. Example: `80`.
  - `max_words`: Most words allowed in an English sentence. Example: `25`.

### Preset terms
- FR-66: When the configuration file does not exist (FR-4), the dictionary starts with every preset term (config-dictionary FR-7) in preset order, and the tab bar title has no unsaved mark. Saving writes them with the other changes.
- FR-67: In the Dictionary tab, `p` opens the prompt `Add preset terms? (y/n)` as a `Confirm` popup (FR-50); `n` or `Esc` closes it without changing anything.
- FR-68: `y` in that prompt appends every preset term whose preferred term and variants are all absent from the dictionary, in preset order. It then shows `added <n> preset terms` in the status line, where `<n>` is the number appended. When `<n>` is above 0 the dictionary counts as changed (FR-9).
- FR-69: A preset term with any string already in the dictionary, as a preferred term or a variant, is skipped by FR-68.

### Comments in saved files
- FR-70: A saved configuration file starts with these four header lines, followed by an empty line:
  ```text
  # md-lint configuration file, written by md-lint --tui.
  # Each [rules.<rule-id>] table configures one rule. A key that is not set uses its default.
  # [[terms]]: word-lint reports each variant and suggests the preferred term.
  # [[acronyms]]: acronym-definition treats each name as defined, with its expansion.
  ```
- FR-71: The header of FR-70 is added only when the saved text does not already start with its first line. Before it is added, empty lines at the start of the text are dropped.
- FR-72: When saving adds a `[rules.<rule-id>]` table, the table header is preceded by an empty line and the comment line `# <description>`, where `<description>` is the rule's description from FR-64.
- FR-73: When saving adds a key under a `[rules.<rule-id>]` table header, the key is preceded by the comment line `# <description>`.
  - `<description>` is the option's description from FR-64.
  - For `enabled` it is `Whether the rule runs (true or false).`
  - For `severity` it is `Severity of every finding of this rule ("error" or "warning").`
  - A key whose value is replaced keeps its own comments (FR-34).
  - A key added to an inline table or as a dotted key gets no comment.

### File selection

#### Files popup
- FR-74: In the Lint tab, `f` opens a bordered popup titled `Files` in the middle of the screen. It lists the files of the targets (FR-1) as a tree, one row per line. The file rows are in contract C-7 order, and each directory row (FR-86) comes directly before the first row inside its directory. Only the rows that FR-91 shows are drawn.
  - A file that `target` (contract C-39) of the configuration as currently edited selects will be linted and has the row `[x] <name>`.
  - Any other file has the row `[ ] <name>`.
  - `<name>` is the file name for a file found in a directory target, and the path as given for a file target.
  - A row is indented by two spaces for each directory row it is inside.
  - A target that does not exist or a directory that cannot be read adds no row.
  - With no files the popup shows `No files.`
- FR-75: The file list is read from disk each time the popup opens.
- FR-76: In the `Files` popup, the selected row is drawn reversed and the list scrolls to keep it visible. These keys move the selection among the shown rows (FR-91) as in FR-36 to FR-38:
  - `Up`, `Down`, `j` and `k`;
  - `g`, `G`, `Home` and `End`;
  - `Ctrl+D` and `Ctrl+U`.

#### Checking files and hidden directories
- FR-77: In the `Files` popup, `Space` toggles the selected file: checking it appends its entry to `target`; unchecking it removes its entry from `target`. The configuration counts as changed (FR-9).
  - A file's entry is its displayed path with every leading `./` removed and a `\` put before each special character, so the entry selects only that file (contract C-39). The special characters are:
    - `*` and `?`;
    - `[` and `]`;
    - `{` and `}`;
    - `\`.
  - Unchecking removes every entry that, with every leading `./` removed, equals the file's entry or its displayed path with every leading `./` removed.
- FR-78: In the `Files` popup, `a` checks every file when some file is unchecked and otherwise unchecks every file. It does so as `Space` does for each file row in list order, rows hidden by FR-91 included. Before it unchecks the files, it removes the entry (FR-87) of every directory row from `target`. `a` adds no directory entry.
- FR-79: `Esc`, `f` and `q` close the `Files` popup. `Ctrl+S` and `Ctrl+C` work as in FR-12. Every other key not named in FR-76 to FR-78 and FR-91 to FR-93 is ignored.
- FR-80: Entries of `target` that match no file of the list are kept unchanged.
- FR-81: `r` (FR-28) lints only the files that `target` of the configuration as currently edited selects, so the summary line (FR-29) counts only those files.
- FR-82: Saving writes `target` as a top-level array of strings. When saving adds the key, it goes before the first table and is preceded by the comment line `# Files and directories that md-lint lints (paths as shown in the TUI).` When `target` becomes empty, the key is removed.
- FR-85: In the `Files` popup, `Space` on a checked file that a `target` entry other than the file's own entry (FR-77) selects leaves the configuration unchanged. It shows `selected by pattern '<entry>'` in the status line, naming the first such entry.
  - `a` (FR-78) leaves a file unchanged when an entry selects it that is neither the file's own entry nor the entry of a directory row (FR-87).
  - `a` ignores such files when it decides whether some file is unchecked.
- FR-83: In TUI mode, the search of a directory target (contract C-5) also enters directories whose name starts with `.`, both for the `Files` popup (FR-74) and for `r` (FR-28). Directories named exactly `.git` are still skipped. Files whose name starts with `.` are still skipped. Outside TUI mode contract C-5 applies unchanged.

#### Directory rows
- FR-86: In the `Files` popup, each directory target with at least one file row has a directory row. Each directory below a directory target that holds a file row, directly or in a directory below it, has a directory row too.
  - The row is `<fold>[x] <name>/` when at least one file inside the directory will be linted, and `<fold>[ ] <name>/` when no file inside it will be linted. `<fold>` is given by FR-91.
  - `<name>` is the target as given for a directory target, and the directory name for a directory below a target. A target that already ends with `/` gets no second `/`.
  - A row is inside a directory when its file, or its directory, is in that directory or in a directory below it.
- FR-87: In the `Files` popup, `Space` on a directory row toggles the whole directory. The directory's entry is `<prefix>**`.
  - `<prefix>` is the part of the displayed path (contract C-6) of the files inside the directory up to and including the `/` after the directory. Every leading `./` is removed from it, and it is escaped as in FR-77. The entry of directory `docs` is `docs/**`; the entry of the directory target `.` is `**`.
  - When `target` holds the directory's entry, compared with every leading `./` removed, `Space` removes every such entry.
  - Otherwise, when the row is `[ ]`, `Space` appends the directory's entry to `target`.
  - Otherwise `Space` removes the own entry (FR-77) of every file row inside the directory and the entry of every directory row inside it. When `target` holds none of them, the configuration stays unchanged and the status line shows `selected by pattern '<entry>'`, naming the first `target` entry that selects the first checked file row inside the directory.
  - When `target` changes, the configuration counts as changed (FR-9).

#### Folding
- FR-91: Each time the `Files` popup opens, every directory row is collapsed. The rows inside a collapsed directory row are not shown; every other row is shown. `<fold>` is `▸ ` for a collapsed directory row and `▾ ` for an expanded one.
- FR-92: In the `Files` popup, `l`, `Right` and `Enter` expand the selected directory row when it is collapsed. On any other row they do nothing.
- FR-93: In the `Files` popup, `h` and `Left` collapse the selected directory row when it is expanded. On any other row they do nothing.

In the acceptance criteria, `<config header>` stands for the text of FR-70 including the empty line. Written as a string, it is:

`# md-lint configuration file, written by md-lint --tui.\n# Each [rules.<rule-id>] table configures one rule. A key that is not set uses its default.\n# [[terms]]: word-lint reports each variant and suggests the preferred term.\n# [[acronyms]]: acronym-definition treats each name as defined, with its expansion.\n\n`

### Fixing files
- FR-88: In the Lint tab, `F` opens the prompt `Fix files in place? (y/n)` (FR-50). `n` and `Esc` close it without changing a file.
- FR-89: In that prompt, `y` fixes the files that `r` would lint (FR-81, FR-83), with the configuration as currently edited. Fixing follows spec [auto-fix](../auto-fix/requirement.md) FR-2 to FR-8 and FR-13 to FR-16. Then `y` starts a run (FR-28).
- FR-90: After the fixes the status line shows `fixed <n> files`, where `<n>` is the number of files written. When a file cannot be written, it shows `cannot fix <path>: <reason>` for the first such file instead, with `<reason>` as in FR-35; the other files are still fixed.

## Acceptance Criteria
The TUI is tested with its state driven by key events and rendered to a `ratatui` `TestBackend` of 80×24 cells in a temporary directory. "Screen shows X" means some screen line contains X.

### Start and layout
- AC-1 (FR-2): When `md-lint --tui` runs with stdin and stdout not connected to a terminal, then stdout is empty, stderr is `md-lint: --tui needs a terminal` and exit code is 2.
- AC-2 (FR-3): When `md-lint --tui --todo a.md`, then stderr is `md-lint: --tui cannot be combined with --todo` and exit code is 2.
- AC-3 (FR-6): Given `.md-lint.toml` = `"[rules.nope]\n"`, when `md-lint --tui` runs, then stderr is `md-lint: .md-lint.toml: invalid config: unknown rule 'nope'` and exit code is 2.
- AC-4 (FR-1, FR-9, FR-27, FR-84):
  - Given no arguments, when the TUI starts, then the first screen line contains `[1] Lint  [2] Dictionary  [3] Config`.
  - The screen also shows `Targets: .`
- AC-5 (FR-10): Given a `TestBackend` of 79×24, when the TUI renders, then the screen shows `Terminal too small: need at least 80x24`.

### Config tab
- AC-6 (FR-15, FR-16, FR-17):
  - Given no `.md-lint.toml`, when the TUI starts and `3` is pressed, then the screen shows `[x] acronym-definition  default`.
  - After `Space`, the screen shows `[ ] acronym-definition  default`.
  - After `s`, the screen shows `[ ] acronym-definition  error`.
- AC-7 (FR-16, FR-32, FR-70, FR-72 and FR-73):
  - Given an empty `.md-lint.toml`, when the keys `3`, `Space`, `Ctrl+S` are sent:
  - then `.md-lint.toml` is `"<config header># Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.\n[rules.acronym-definition]\n# Whether the rule runs (true or false).\nenabled = false\n"`;
  - and the status line shows `saved .md-lint.toml`.
- AC-8 (FR-18 to FR-20, FR-32, FR-72 and FR-73):
  - Given an empty `.md-lint.toml`.
  - When `3` is pressed, then `Down` until `section-size` is selected, then `Enter`, the screen shows `max_tokens = 1000  (default)`.
  - After `Enter`, replacing the input text with `2000`, `Enter` and `Ctrl+S`, the screen shows `max_tokens = 2000`.
  - Then `.md-lint.toml` is `"<config header># Sections that are too long or too short.\n[rules.section-size]\n# Most estimated tokens allowed in a section body.\nmax_tokens = 2000\n"`.
- AC-9 (FR-21): Start in the state of AC-8 with the input open. When the text is replaced with `abc` and `Enter` is pressed, then the status line shows `invalid value for max_tokens: expected integer` and the input is still open.
- AC-10 (FR-19, FR-34, FR-71):
  - Given `.md-lint.toml` = `"[rules.section-size]\nmax_tokens = 2000\n[rules.markup-noise]\nmax_blank_lines = 1 # keep\n"`.
  - When `3` is pressed and `section-size` is selected, then `Enter`, `x` and `Ctrl+S` are sent.
  - Then `.md-lint.toml` is `"<config header>[rules.markup-noise]\nmax_blank_lines = 1 # keep\n"`.
- AC-11 (FR-18): Given no `.md-lint.toml`, when `3` is pressed and `heading-hierarchy` is selected, then the right pane shows `No options.`

### Dictionary tab
- AC-12 (FR-22, FR-23, FR-32, FR-70):
  - Given an empty `.md-lint.toml`, when `2` is pressed, then the screen shows `Dictionary: .md-lint.toml` and `No terms.`
  - After `a`, typing `サーバー` and `Enter`, then typing `サーバ, server` and `Enter`, the screen shows `サーバー <- サーバ, server`.
  - After `Ctrl+S`, `.md-lint.toml` is `"<config header>[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\", \"server\"]\n"` and the status line shows `saved .md-lint.toml`.
- AC-13 (FR-26): Start in the Dictionary tab after AC-12. When `a`, typing `サーバ` and `Enter` are sent, then the status line shows `duplicate term 'サーバ'` and the `Preferred: ` input is still open.
- AC-14 (FR-24, FR-25):
  - Given `.md-lint.toml` = `"[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\n"`.
  - When `2`, `e` and `Enter` are sent, the variants text is replaced with `a、ａ` and `Enter` is sent.
  - Then the screen shows `A <- a, ａ`.
  - After `d`, the screen shows `Delete term 'A'? (y/n)`.
  - After `y`, the screen shows `No terms.`

### Lint tab
- AC-15 (FR-28, FR-29):
  - Given `a.md` = `"# A\n### B\n"` and `.md-lint.toml` = `"target = [\"**\"]\n"`.
  - When `md-lint --tui a.md` starts and `1`, `r` are sent and the run finishes:
  - then the screen shows `a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]` and the summary line ends with `in 1 files`.
- AC-16 (FR-28):
  - Given the `a.md` of AC-15 and no `.md-lint.toml`.
  - When the TUI starts with target `a.md`, `3` is pressed, then `Down` until `heading-hierarchy` is selected.
  - Next, `Space`, `1` and `r` are sent and the run finishes.
  - Then no screen line contains `[heading-hierarchy]` and `.md-lint.toml` does not exist.
- AC-17 (FR-30): When `md-lint --tui nope.md` starts and `1`, `r` are sent and the run finishes, then the status line shows `md-lint: nope.md: No such file or directory`.
- AC-18 (FR-31): Given AC-15 after the run, when `t` is pressed, then exactly one `todo-<time>.md` file exists with the content that `md-lint --todo a.md` would write, and the status line shows `wrote todo-<time>.md` with that file name. Before any run, `t` shows `no lint results yet`.

### Quitting, saving and global keys
- AC-19 (FR-14, FR-9):
  - Given no `.md-lint.toml`, when `3` and `Space` are pressed, then the tab bar title ends with ` *`.
  - After `q`, the screen shows `Unsaved changes. Save before quitting? (y/n/Esc)`.
  - After `Esc`, the TUI is still running.
  - After `q` and `n`, the TUI exits and `.md-lint.toml` does not exist.
- AC-20 (FR-35): Given `.md-lint.toml` is a directory, when `3`, `Space` and `Ctrl+S` are sent, then the status line starts with `cannot save .md-lint.toml: ` and the tab bar title still ends with ` *`.
- AC-21 (FR-7, FR-8): This is a manual check in a real terminal. When the TUI runs and the user presses `q` with no unsaved changes, then the shell prompt returns on the normal screen with echo enabled. The exit code is 0.
- AC-22 (FR-11, FR-12, FR-13):
  - Given an empty `.md-lint.toml`, when `2` is pressed, then the Dictionary tab is shown.
  - After `Tab`, the Config tab is shown.
  - After `Shift+Tab`, the Dictionary tab is shown.
  - After `a`, typing `1` and `Esc`, the Dictionary tab is still shown with `No terms.` and no input open.
  - After `Ctrl+C`, the TUI exits.

### Vim key bindings
- AC-23 (FR-36, FR-37, FR-38):
  - Given no `.md-lint.toml`, when the TUI starts and `3`, `j` are pressed, then the selected row is `[x] code-table-integrity  default`.
  - After `k`, the selected row is `[x] acronym-definition  default`.
  - After `G`, the selected row is `[x] word-lint  default`.
  - After `g`, the selected row is `[x] acronym-definition  default`.
  - After `Ctrl+D`, the selected row is `[x] markup-noise  default`.
  - After `Ctrl+U`, the selected row is `[x] acronym-definition  default`.
- AC-24 (FR-39, FR-40, FR-45):
  - Given no `.md-lint.toml`, the user presses `3`, selects `section-size` and presses `l`.
  - Then the box `Options: section-size` has a cyan border and the box `Rules` does not.
  - After `i`, the `Input` popup shows `max_tokens = 1000_`.
  - After `Esc` and `h`, the box `Rules` has a cyan border.
- AC-25 (FR-41, FR-42, FR-70):
  - Given an empty `.md-lint.toml`, the keys `3`, `Space` and `:` are sent, followed by typing `w` and `Enter`.
  - Before `Enter`, the key-hint line showed `:w_`.
  - Then `.md-lint.toml` is `"<config header># Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.\n[rules.acronym-definition]\n# Whether the rule runs (true or false).\nenabled = false\n"`.
  - The status line shows `saved .md-lint.toml`.
  - After `:`, typing `q` and `Enter`, the TUI exits.
- AC-26 (FR-42, FR-43):
  - Given no `.md-lint.toml`, the keys `3`, `Space` and `:` are sent, followed by typing `q` and `Enter`.
  - Then the status line shows `unsaved changes (add ! to override)` and the TUI is still running.
  - After `:`, typing `q!` and `Enter`, the TUI exits and `.md-lint.toml` does not exist.
- AC-27 (FR-42, FR-70):
  - Given an empty `.md-lint.toml`, the keys `3`, `Space` and `:` are sent, followed by typing `wq` and `Enter`.
  - Then the TUI exits and `.md-lint.toml` is `"<config header># Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.\n[rules.acronym-definition]\n# Whether the rule runs (true or false).\nenabled = false\n"`.
  - Given `.md-lint.toml` is a directory, the same keys leave the TUI running with the status line starting with `cannot save .md-lint.toml: `.
- AC-28 (FR-44): When `:`, typing `foo` and `Enter` are sent, then the status line shows `not a command: foo` and no input is open.

### Look
- AC-29 (FR-46):
  - Given no `.md-lint.toml`, when the TUI starts, then the second-to-last screen line contains `j/k scroll  r run  f files  F fix  t todo  ? help  q quit`.
  - After `3`, it contains `j/k move  Space toggle  s severity  l/Enter options  ? help  q quit`.
  - After `2`, it contains `j/k move  h/l box  a add  e edit  d delete  p presets  ? help  q quit`.
  - After `2` and `a`, it contains `Enter apply  Esc cancel`.
- AC-30 (FR-47, FR-9):
  - Given `.md-lint.toml` = `"[rules.code-table-integrity]\nenabled = false\nseverity = \"warning\"\n[rules.acronym-definition]\nseverity = \"error\"\n"`.
  - When `3` is pressed and the TUI renders, then the cells of `[x]` on the `acronym-definition` row are green.
  - The cells of `error` on that row are red.
  - The cells of `[ ]` on the `code-table-integrity` row are dark gray.
  - The cells of `warning` on that row are yellow.
  - The cells of `[3] Config` in the tab bar are bold and reversed.
- AC-31 (FR-48, FR-53):
  - Given `a.md` = `"# A\n### B\n"` and `.md-lint.toml` = `"target = [\"**\"]\n"`.
  - When `md-lint --tui a.md` starts and `1`, `r` are sent and the run finishes:
  - then the cells of the line `a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]` are red;
  - the screen shows `Findings per rule`, and a screen line below it contains `heading-hierarchy` and `1`.
  - Given `b.md` = `"Text.\n"` as the only target, the run shows `No findings.` and no screen line contains `Findings per rule`.
- AC-32 (FR-49, FR-50):
  - Given no `.md-lint.toml`, when `2` and `a` are sent, then the screen shows `Input` and `Preferred: _` on a line that does not start at column 0.
  - After `Esc`, `3`, `Space` and `q`, the screen shows `Confirm` and `Unsaved changes. Save before quitting? (y/n/Esc)`.
- AC-33 (FR-51, FR-52):
  - Given no `.md-lint.toml`, when `3` and `?` are pressed, then the screen shows `Keys` and `:w :q :wq :q!    save/quit`.
  - After `Space`, the first rule is still `[x] acronym-definition  default` and `Keys` is still shown.
  - After `Esc`, no screen line contains `this help`.

### Acronyms
- AC-34 (FR-54, FR-55, FR-56, FR-60 and FR-70):
  - Given an empty `.md-lint.toml`, when `2` is pressed, then the screen shows `Acronyms` and `No acronyms.`
  - After `l`, the box `Acronyms` has a cyan border and the box `Dictionary: .md-lint.toml` does not.
  - After `a`, typing `RAG` and `Enter`, then typing `Retrieval-Augmented Generation` and `Enter`, the screen shows `RAG  Retrieval-Augmented Generation`.
  - After `Ctrl+S`, `.md-lint.toml` is `"<config header>[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n"` and the status line shows `saved .md-lint.toml`.
- AC-35 (FR-59):
  - Start in the Dictionary tab after AC-34.
  - When `a`, typing `Rag` and `Enter` are sent, then the status line shows `invalid acronym 'Rag'` and the `Acronym: ` input is still open.
  - After replacing the text with `RAG` and `Enter`, the status line shows `duplicate acronym 'RAG'`.
  - After replacing the text with `AST` and `Enter`, then typing ` ` and `Enter`, the status line shows `empty expansion for 'AST'` and the `Expansion: ` input is still open.
- AC-36 (FR-55, FR-57, FR-58, FR-60):
  - Given `.md-lint.toml` = `"[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\n\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"x\"\n"`.
  - When `2`, `l`, `e` and `Enter` are sent, then the expansion text is replaced with `検索拡張生成` and `Enter` is sent.
  - Then the screen shows `RAG  検索拡張生成` and `A <- a`.
  - After `d`, the screen shows `Delete acronym 'RAG'? (y/n)`.
  - After `y`, the screen shows `No acronyms.`
  - After `h` and `d`, the screen shows `Delete term 'A'? (y/n)`.

### Help box texts
- AC-37 (FR-61, FR-62):
  - Given no `.md-lint.toml`, when the TUI starts, the user presses `3`, then `Down` until `section-size` is selected.
  - Then the screen shows a box titled `Help` of 9 rows directly above the box `Options: section-size`, both in the right column.
  - The Help box's top border is on the row below the tab bar.
  - The Options box's bottom border is on the row above the key-hint line.
  - The text inside the Help box, its lines trimmed and joined with single spaces, is `Sections that are too long or too short.`
- AC-38 (FR-63):
  - Start in the state of AC-37.
  - When `l` is pressed, then the joined Help box text (as in AC-37) is `Most estimated tokens allowed in a section body. Type: integer  Default: 1000 Example: max_tokens = 2000`.
  - Some screen line contains `Type: integer  Default: 1000` and some screen line contains `Example: max_tokens = 2000`.
  - After `j`, some screen line contains `Example: min_lines = 1`.
  - After `h`, the joined Help box text is again `Sections that are too long or too short.`
- AC-39 (FR-62): Given no `.md-lint.toml`, when `3` is pressed and `heading-hierarchy` is selected, then the right pane shows `No options.` and the joined Help box text is `Skipped heading levels, such as # followed by ###.`
- AC-40 (FR-63): Given no `.md-lint.toml`, the user presses `3`, selects `duplicate-section` and presses `l`, `j`. Then some screen line contains `Type: float  Default: 0.9` and some screen line contains `Example: similarity = 0.8`.
- AC-41 (FR-65): For every rule, a unit test checks these properties:
  - its description is not empty;
  - every option has a non-empty description;
  - every option has an example that parses as a TOML value its type accepts and that differs from its default;
  - each Help box text of FR-62 and FR-63, wrapped as rendered, takes at most 7 lines.

### Preset terms in the TUI
- AC-42 (FR-4, FR-66, FR-60, FR-70):
  - Given no `.md-lint.toml`, when the TUI starts and `2` is pressed, then the screen shows `サーバー <- サーバ` and the tab bar title does not end with ` *`.
  - After `3`, `Space` and `Ctrl+S`, `.md-lint.toml` is a valid configuration whose `[[terms]]` equal the preset terms in preset order.
  - It sets `enabled = false` in `[rules.acronym-definition]`.
  - The file starts with `<config header>`.
  - The line `[rules.acronym-definition]` comes before the first line `[[terms]]`.
- AC-43 (FR-66): Given no `.md-lint.toml`, when the TUI starts and `q` is pressed, then the TUI exits without the unsaved-changes prompt and `.md-lint.toml` does not exist.
- AC-44 (FR-67, FR-68, FR-69):
  - Given `.md-lint.toml` = `"[[terms]]\npreferred = \"サーバ\"\nvariants = [\"server\"]\n"`.
  - When `2` and `p` are sent, then the screen shows `Confirm` and `Add preset terms? (y/n)`.
  - After `y`:
    - the status line shows `added <n> preset terms`, with `<n>` = the number of preset terms minus the number of preset terms that contain `サーバ` or `server`;
    - the first term is still `サーバ <- server`;
    - no screen line contains `サーバー <- サーバ`;
    - the tab bar title ends with ` *`.
  - After `Ctrl+S`, `.md-lint.toml` is a valid configuration whose first `[[terms]]` entry is `サーバ` and that has 1 + `<n>` terms.
- AC-45 (FR-67): Given an empty `.md-lint.toml`, when `2`, `p` and `n` are sent, then the screen shows `No terms.` and the tab bar title does not end with ` *`. After `p` and `Esc`, the same holds.
- AC-46 (FR-68): Given an empty `.md-lint.toml`, the keys `2`, `p` and `y` are sent, then `p` and `y` again. Then the status line shows `added 0 preset terms`.

### Comments in the saved file
- AC-47 (FR-71, FR-73, FR-34):
  - Given `.md-lint.toml` = `"# mine\n[rules.section-size]\nmax_tokens = 5 # keep\n"`.
  - When the user presses `3`, selects `section-size` and sends `s` and `Ctrl+S`, then `.md-lint.toml` is `"<config header># mine\n[rules.section-size]\nmax_tokens = 5 # keep\n# Severity of every finding of this rule (\"error\" or \"warning\").\nseverity = \"error\"\n"`.
  - After `s`, `s` and `Ctrl+S`, `.md-lint.toml` is `"<config header># mine\n[rules.section-size]\nmax_tokens = 5 # keep\n"`.
- AC-48 (FR-71, FR-72):
  - Given `.md-lint.toml` = `"<config header>[rules.markup-noise]\nmax_blank_lines = 1\n"`.
  - When `3`, `Space` and `Ctrl+S` are sent, then `.md-lint.toml` is `"<config header>[rules.markup-noise]\nmax_blank_lines = 1\n\n# Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.\n[rules.acronym-definition]\n# Whether the rule runs (true or false).\nenabled = false\n"`.
- AC-49 (FR-73): Given `.md-lint.toml` = `"rules.word-lint = { enabled = false }\n"`, the user presses `3`, selects `word-lint` and sends `s` and `Ctrl+S`. Then `.md-lint.toml` is `"<config header>rules.word-lint = { enabled = false, severity = \"error\" }\n"`.

### Selecting files

#### Checking files
- AC-50 (FR-74, FR-91, FR-92, FR-77 and FR-9):
  - Given `a.md` and `b.md`, each `"# A\n### B\n"`, and an empty `.md-lint.toml`.
  - When `md-lint --tui` starts and `1`, `f` are sent, then the screen shows `Files` and `▸ [ ] ./`, and no screen line contains `a.md`.
  - After `l`, the screen shows `▾ [ ] ./`, `  [ ] a.md` and `  [ ] b.md`.
  - After `j` and `Space`, the screen shows `▾ [x] ./`, `[x] a.md` and `[ ] b.md`, and the first screen line ends with ` *`.
- AC-51 (FR-81, FR-79): Continuing AC-50, when `Esc` and `r` are sent and the run finishes, then no screen line contains `./b.md:` and the summary line is `1 errors, 1 warnings in 1 files`.
- AC-52 (FR-82, FR-32): Continuing AC-50, when `Ctrl+S` is sent, then `.md-lint.toml` is `"<config header># Files and directories that md-lint lints (paths as shown in the TUI).\ntarget = [\"a.md\"]\n"`.
- AC-53 (FR-74, FR-80, FR-77, FR-82):
  - Given `a.md` and `b.md` and `.md-lint.toml` = `"target = [\"a.md\", \"gone.md\"]\n"`.
  - When `md-lint --tui` starts and `1`, `f`, `l` are sent, then the screen shows `[x] a.md` and `[ ] b.md`.
  - After `j`, `Space` and `Ctrl+S`, `.md-lint.toml` is `"<config header>target = [\"gone.md\"]\n"`.
  - After another `Space` and `Ctrl+S`, it is `"<config header>target = [\"gone.md\", \"a.md\"]\n"`.
- AC-54 (FR-78):
  - Given `a.md` and `b.md` and an empty `.md-lint.toml`. When `1`, `f`, `a` and `l` are sent, then the screen shows `[x] a.md` and `[x] b.md`.
  - After `j`, `Space` and `a`, the screen shows `[x] a.md` and `[x] b.md`.
  - After another `a`, the screen shows `[ ] a.md` and `[ ] b.md`.
- AC-55 (FR-74, FR-75):
  - Given an empty directory and an empty `.md-lint.toml`, when `1` and `f` are sent, then the screen shows `No files.`
  - After `Esc`, creating `c.md` and sending `f` and `l`, the screen shows `▾ [ ] ./` and `  [ ] c.md`.
- AC-56 (FR-79, FR-46):
  - Given `a.md` and an empty `.md-lint.toml`, when `1` and `f` are sent, then the key-hint line is `j/k move  l/h open/close  Space toggle  a all  Esc close`.
  - After `3`, the screen still shows `Files`.
  - After `q`, no screen line contains `Files` and the Lint tab key-hint line is `j/k scroll  r run  f files  F fix  t todo  ? help  q quit`.
- AC-57: (removed; see spec target AC-3)
- AC-58: (removed; see spec target AC-8)

#### Hidden directories and patterns
- AC-59 (FR-83, FR-74, FR-81):
  - Given the files `a.md`, `.docs/b.md`, `.git/c.md` and `.hidden.md` and `.md-lint.toml` = `"target = [\"**\"]\n"`. Each file is `"# A\n### B\n"`.
  - When `md-lint --tui` starts, the keys `1`, `f` and `l` are sent, followed by `j` and `l`. Then the screen shows these rows in this order:
    - `▾ [x] ./`
    - `  ▾ [x] .docs/`
    - `    [x] b.md`
    - `  [x] a.md`
  - No line contains `.hidden.md`, `.git` or `c.md`.
  - After `Esc` and `r`, when the run finishes, the summary line is `2 errors, 2 warnings in 2 files`.
  - When `md-lint .` runs, stdout contains no line with `.docs/b.md`.
- AC-60 (FR-85):
  - Given `a.md` and `b.md` and `.md-lint.toml` = `"target = [\"*.md\"]\n"`.
  - When `md-lint --tui` starts and `1`, `f` and `l` are sent, then the screen shows `▾ [x] ./`, `[x] a.md` and `[x] b.md`.
  - After `j` and `Space`, the status line shows `selected by pattern '*.md'` and the screen still shows `[x] a.md`. After `Ctrl+S`, the file `.md-lint.toml` is `"<config header>target = [\"*.md\"]\n"`, with `target` unchanged.
- AC-61: (removed; see spec target AC-6)
- AC-62: (removed; see spec target AC-9)
- AC-63 (FR-77):
  - Given `a[b.md` and `[x].md`, each `"# A\n### B\n"`, and an empty `.md-lint.toml`.
  - When `md-lint --tui` starts and `1`, `f` and `l` are sent, then `Space` on the file rows `[x].md` and `a[b.md`, then `Ctrl+S`:
    - both file rows start with `[x]` after their indentation;
    - the `target` value of `.md-lint.toml`, read as TOML, is the two strings `\[x\].md` and `a\[b.md`.
  - Then `md-lint --rule heading-hierarchy .` runs with stdout the two lines `./[x].md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]` and `./a[b.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]`, and exit code 1.
  - The TUI starts again and `1`, `f` and `l` are sent, then `Space` on the file row `[x].md` and `Space` on the file row `a[b.md`, then `Ctrl+S`. Then both file rows start with `[ ]` after their indentation and `.md-lint.toml` has no `target` key.
### Directory tree

#### Rows and toggling
- AC-64 (FR-74, FR-86, FR-91, FR-92):
  - Given `a.md`, `docs/b.md` and `docs/sub/c.md`, each `"# A\n### B\n"`, and `.md-lint.toml` = `"target = [\"**\"]\n"`.
  - When `md-lint --tui` starts and `1`, `f` are sent, then the popup shows `▸ [x] ./` and no screen line contains `a.md`.
  - Then `l`, `j` and `j` are sent. Next `l`, `j` and `j` are sent, then `l`. Now the popup shows these rows in this order:
    - `▾ [x] ./`
    - `  [x] a.md`
    - `  ▾ [x] docs/`
    - `    [x] b.md`
    - `    ▾ [x] sub/`
    - `      [x] c.md`
- AC-65 (FR-87, FR-86, FR-82, FR-85 and FR-9):
  - Given `a.md`, `docs/b.md` and `docs/sub/c.md`, each `"# A\n### B\n"`, and an empty `.md-lint.toml`.
  - When `md-lint --tui` starts, `1`, `f` and `l` are sent. Next `j`, `j` and `l` are sent, then `j`, `j` and `l`. Then `k`, `k` and `Space` are sent.
  - Then the screen shows:
    - `▾ [x] ./`
    - `[ ] a.md`
    - `▾ [x] docs/`
    - `[x] b.md`
    - `▾ [x] sub/`
    - `[x] c.md`
  - The first screen line ends with ` *`.
  - After `Ctrl+S`, `.md-lint.toml` is `"<config header># Files and directories that md-lint lints (paths as shown in the TUI).\ntarget = [\"docs/**\"]\n"`.
  - After `j` and `Space`, the status line shows `selected by pattern 'docs/**'` and the screen still shows `[x] b.md`.
  - After `k`, `Space` and `Ctrl+S`, `.md-lint.toml` has no `target` key. The screen then shows `[ ] docs/`, `[ ] b.md`, `[ ] sub/` and `[ ] c.md`.
- AC-66 (FR-87, FR-81, contract C-39):
  - Given the files of AC-65 and an empty `.md-lint.toml`. The keys `1`, `f` and `l` are sent. Then `j`, `j` and `Space` are sent, then `Esc` and `r`. When the run finishes, the summary line is `2 errors, 2 warnings in 2 files`.
  - After `Ctrl+S` and quitting, when `md-lint --rule heading-hierarchy .` runs, then stdout is the two lines `./docs/b.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]` and `./docs/sub/c.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]`, and exit code is 1.
- AC-67 (FR-87):
  - Given `a.md` and an empty `.md-lint.toml`, when `1`, `f` and `Space` are sent, then the screen shows `▸ [x] ./`. After `l`, it shows `[x] a.md`.
  - After `Ctrl+S`, the `target` value of `.md-lint.toml`, read as TOML, is the one string `**`.

#### Existing entries and escaping
- AC-68 (FR-87):
  - Given `docs/b.md` and `docs/c.md` and `.md-lint.toml` = `"target = [\"docs/b.md\", \"docs/c.md\"]\n"`.
  - When `md-lint --tui` starts, `1`, `f` and `l` are sent, then `j` and `l`. Then the screen shows `▾ [x] ./`, `▾ [x] docs/`, `[x] b.md` and `[x] c.md`.
  - After `Space` and `Ctrl+S`, `.md-lint.toml` has no `target` key. The screen then shows `[ ] ./`, `[ ] docs/`, `[ ] b.md` and `[ ] c.md`.
- AC-69 (FR-87):
  - Given `docs/b.md` and `.md-lint.toml` = `"target = [\"*/*.md\"]\n"`.
  - When `md-lint --tui` starts, `1`, `f` and `l` are sent, then `j` and `Space`. Then the status line shows `selected by pattern '*/*.md'` and the screen still shows `[x] docs/`.
  - After `Ctrl+S`, `.md-lint.toml` is `"<config header>target = [\"*/*.md\"]\n"`.
- AC-70 (FR-78, FR-85):
  - Given `a.md` and `docs/b.md` and `.md-lint.toml` = `"target = [\"docs/**\"]\n"`.
  - When `md-lint --tui` starts, `1`, `f` and `a` are sent. Then `l`, `j`, `j` and `l` are sent. Then the screen shows `[x] ./`, `[x] a.md`, `[x] docs/` and `[x] b.md`. After `Ctrl+S`, the `target` value of `.md-lint.toml`, read as TOML, is the two strings `docs/**` and `a.md`.
  - After another `a` and `Ctrl+S`, `.md-lint.toml` has no `target` key. The screen then shows `[ ] ./`, `[ ] a.md`, `[ ] docs/` and `[ ] b.md`.
- AC-71 (FR-74, FR-86, FR-87):
  - Given `a.md` and `docs/b.md` and an empty `.md-lint.toml`, when `md-lint --tui a.md docs` starts and `1`, `f` are sent, then the popup shows the rows `[ ] a.md` and `▸ [ ] docs/` in this order.
  - After `j` and `l`, the rows are `[ ] a.md`, `▾ [ ] docs/` and `  [ ] b.md` in this order.
  - After `Space` and `Ctrl+S`, the `target` value of `.md-lint.toml`, read as TOML, is the one string `docs/**`.
- AC-72 (FR-87):
  - Given `d[1]/a.md` = `"# A\n### B\n"` and an empty `.md-lint.toml`.
  - The keys `1`, `f` and `l` are sent, then `j`, `Space` and `Ctrl+S`.
  - Then the screen shows `[x] d[1]/` and the `target` value of `.md-lint.toml`, read as TOML, is the one string `d\[1\]/**`.
  - Then `md-lint --rule heading-hierarchy .` runs with stdout `./d[1]/a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]` and exit code 1.
### Folding directories
- AC-79 (FR-92, FR-93):
  - Continuing AC-64, after `h`, the screen shows `    ▸ [x] sub/` and no screen line contains `c.md`.
  - After `k`, `k` and `h`, the screen shows `  ▸ [x] docs/` and no screen line contains `b.md`.
  - After `k` and `h`, the screen still shows `  [x] a.md` and `  ▸ [x] docs/`.
  - After `j` and `Enter`, the screen shows `  ▾ [x] docs/` and `    [x] b.md`. After `Left`, it shows `  ▸ [x] docs/`; after `Right`, it shows `  ▾ [x] docs/`.
- AC-80 (FR-91, FR-75): Continuing AC-64, after `Esc` and `f`, the popup shows `▸ [x] ./` and no screen line contains `a.md`.

### Fixing files in the TUI
- AC-73 (FR-88, FR-46):
  - Given `a.md` = `"# A\n\n##B\n"` and `.md-lint.toml` = `"target = [\"**\"]\n"`, when `md-lint --tui` starts and `F` is sent, then the screen shows `Confirm` and `Fix files in place? (y/n)`.
  - After `n`, no screen line contains `Fix files in place?` and `a.md` is still `"# A\n\n##B\n"`. The same holds after `F` and `Esc`.
- AC-74 (FR-89, FR-90):
  - Given `a.md` = `"# A\n\n##B\n"`, `b.md` = `"# B\n"` and `.md-lint.toml` = `"target = [\"**\"]\n"`. When `md-lint --tui` starts and `F` and `y` are sent, then `a.md` is `"# A\n\n## B\n"`, `b.md` is unchanged and the status line shows `fixed 1 files`.
  - When the run finishes, no screen line contains `not followed by a space` and the summary line ends with `in 2 files`.
- AC-75 (FR-89):
  - Given `a.md` and `docs/b.md`, each `"# A\n\n##B\n"`, and `.md-lint.toml` = `"target = [\"a.md\"]\n"`. When `md-lint --tui` starts and `F` and `y` are sent, then `a.md` is `"# A\n\n## B\n"`, `docs/b.md` is unchanged and the status line shows `fixed 1 files`.
- AC-76 (FR-89):
  - Given `a.md` = `"# A\n\n##B\n"` and `.md-lint.toml` = `"target = [\"**\"]\n"`. When `md-lint --tui` starts, `3` is sent and `syntax-lint` is selected and disabled with `Space`. Then `1`, `F` and `y` are sent. Then `a.md` is unchanged and the status line shows `fixed 0 files`.
- AC-77 (FR-90): Given `a.md` = `"# A\n\n##B\n"` made read-only (Unix, not root) and `.md-lint.toml` = `"target = [\"**\"]\n"`, when `md-lint --tui` starts and `F` and `y` are sent, then the status line shows `cannot fix ./a.md: Permission denied`.
- AC-78 (FR-3): When `md-lint --tui --fix a.md`, then stderr is `md-lint: --tui cannot be combined with --fix` and exit code is 2.

## Out of Scope
- Keeping which directory rows are expanded after the `Files` popup closes.
- Directory rows for directories without a file row.
- Mouse support and custom key bindings.
- Vim counts (`5j`), operators (`dd`), visual mode, `/` search and command history.
- Colors or themes chosen by the user.
- Editing Markdown files other than by FR-88 to FR-90, or jumping from a finding to an editor.
- Repairing an invalid configuration or dictionary inside the TUI.
- Adding lint targets inside the TUI beyond the PATH arguments; only files under them can be checked or unchecked.
- Comments per entry in `target`.
- Filtering or sorting findings.
- Help texts for the Dictionary or Lint tab, translated help texts, and inserting the example into the input.
- Comments for each `[[terms]]` or `[[acronyms]]` entry, wrapping long comment lines, and updating a comment when a description changes.
