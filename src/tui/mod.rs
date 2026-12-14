//! The interactive terminal mode `md-lint --tui` (spec `tui`): the state of the three tabs
//! (Lint, Dictionary, Config), driven by key events and drawn with `ratatui`.
//!
//! [`App`] never touches the real terminal: the event loop in [`crate::cli`] feeds it key
//! events and a frame to draw on, so tests drive it with a `TestBackend`.
//!
//! The configuration, with its `[[terms]]` and `[[acronyms]]`, is held as a `toml_edit`
//! document and edited in place, so that saving keeps comments and untouched keys (FR-34).

mod draw;
mod edit;
mod help;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::oneshot;
use toml_edit::DocumentMut;

use crate::config::{Config, preset_terms, target_dir_entry, target_entry, trim_dot_slash};
use crate::finding::Severity;
use crate::rules::acronym_definition::is_acronym;
use crate::rules::word_lint::{Acronym, Term};
use crate::rules::{self, Rule};
use crate::runner::{self, Outcome, Settings, io_reason};
use crate::todo;

/// The configuration file used when `--config` is not given (FR-4).
const DEFAULT_CONFIG: &str = ".md-lint.toml";

/// The prompt of FR-14.
const QUIT_PROMPT: &str = "Unsaved changes. Save before quitting? (y/n/Esc)";

/// What a text input is for.
enum InputKind {
    /// The value of the selected option (FR-20).
    Option,
    /// The preferred spelling of a new term, or of the term at this index (FR-23, FR-24).
    Preferred(Option<usize>),
    /// The variants of the term whose preferred spelling was just entered.
    Variants(Option<usize>, String),
    /// The name of a new acronym, or of the acronym at this index (FR-56, FR-57).
    Acronym(Option<usize>),
    /// The expansion of the acronym whose name was just entered.
    Expansion(Option<usize>, String),
}

/// An open text input: its purpose, the label before the text and the text itself. The
/// cursor is always at the end of the text.
struct Input {
    kind: InputKind,
    label: String,
    text: String,
}

/// What is open on top of the tab.
#[derive(Default)]
enum Modal {
    /// Nothing.
    #[default]
    None,
    /// The prompt of FR-14.
    Quit,
    /// The prompt of FR-25 for the selected term, or of FR-58 for the selected acronym.
    Delete,
    /// The prompt of FR-67.
    Presets,
    /// The prompt of FR-88.
    Fix,
    /// A text input.
    Input(Input),
    /// The command input of FR-41 with the text typed after `:`.
    Command(String),
    /// The `Keys` popup of FR-51.
    Help,
    /// The `Files` popup of FR-74: the rows of the tree and the selected row among the
    /// shown rows (FR-91).
    Files(Vec<FileRow>, usize),
}

/// One row of the `Files` popup (FR-74, FR-86).
struct FileRow {
    /// The text after the check mark: a file name, a target as given or `<directory>/`.
    name: String,
    /// The displayed path (contract C-6) of a file, or the `<prefix>` of FR-87 of a
    /// directory.
    path: String,
    /// Number of directory rows the row is inside.
    depth: usize,
    /// True for a directory row.
    dir: bool,
    /// True for an expanded directory row (FR-91).
    open: bool,
}

impl FileRow {
    /// The row's `target` entry (FR-77 for a file, FR-87 for a directory).
    fn entry(&self) -> String {
        if self.dir {
            target_dir_entry(&self.path)
        } else {
            target_entry(&self.path)
        }
    }
}

/// The indices of the rows of the `Files` popup that are shown: every row not inside a
/// collapsed directory row (FR-91).
fn shown(rows: &[FileRow]) -> Vec<usize> {
    let mut hidden_below = None;
    let mut indices = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if hidden_below.is_some_and(|depth| row.depth > depth) {
            continue;
        }
        hidden_below = (row.dir && !row.open).then_some(row.depth);
        indices.push(index);
    }
    indices
}

/// Expands (`open`) or collapses the directory row `index` of the `Files` popup
/// (FR-92, FR-93). A file row or no row is left as it is.
fn fold(rows: &mut [FileRow], index: Option<usize>, open: bool) {
    if let Some(row) = index.and_then(|index| rows.get_mut(index)) {
        row.open = open && row.dir;
    }
}

/// The rows inside the directory row `index` (FR-86): the rows after it that are deeper.
fn inside(rows: &[FileRow], index: usize) -> &[FileRow] {
    let rest = &rows[index + 1..];
    let depth = rows[index].depth;
    let end = rest.iter().position(|row| row.depth <= depth);
    &rest[..end.unwrap_or(rest.len())]
}

/// Appends the rows of one target, read from disk, to `rows` (FR-74, FR-86): the row of a
/// file target, or the row of a directory target followed by the tree of its files. A
/// target without files adds nothing.
fn target_rows(base: &Path, target: &String, rows: &mut Vec<FileRow>) {
    let files = runner::tui_files(base, std::slice::from_ref(target));
    let row = |name: String, path: String, depth, dir| FileRow {
        name,
        path,
        depth,
        dir,
        open: false,
    };
    // A file target is displayed as given; a file found in a directory never is.
    if files.first().is_none_or(|file| file == target) {
        rows.extend(
            files
                .into_iter()
                .map(|path| row(path.clone(), path, 0, false)),
        );
        return;
    }
    let root = format!("{}/", target.trim_end_matches('/'));
    let name = if target.ends_with('/') {
        target.clone()
    } else {
        root.clone()
    };
    rows.push(row(name, root.clone(), 0, true));
    // The directories of the file before: the files of one directory are adjacent in
    // contract C-7 order, so a directory that differs from them gets its row here.
    let mut open: Vec<&str> = Vec::new();
    for file in &files {
        let mut dirs: Vec<&str> = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .split('/')
            .collect();
        let name = dirs.pop().unwrap_or_default();
        let shared = open.iter().zip(&dirs).take_while(|(a, b)| a == b).count();
        for depth in shared..dirs.len() {
            let path = format!("{root}{}/", dirs[..=depth].join("/"));
            rows.push(row(format!("{}/", dirs[depth]), path, depth + 1, true));
        }
        rows.push(row(name.to_string(), file.clone(), dirs.len() + 1, false));
        open = dirs;
    }
}

/// The whole state of the TUI: the configuration being edited, the selected
/// tab and rows, an open text input or prompt, the status line and the last lint run.
#[derive(Default)]
pub struct App {
    /// The current directory; every file is resolved against it.
    dir: PathBuf,
    /// The configuration file as shown (FR-4).
    config_file: String,
    /// The configuration being edited.
    doc: DocumentMut,
    /// `doc` parsed; refreshed after every edit.
    config: Config,
    /// True when the configuration file did not exist at start, so the TUI creates it
    /// (FR-4, FR-60, FR-66).
    created: bool,
    /// The terms being edited. `doc` mirrors them once one is edited; until then a created
    /// file holds the preset terms here only (FR-66).
    terms: Vec<Term>,
    /// The acronyms being edited; mirrored in `doc`.
    acronyms: Vec<Acronym>,
    targets: Vec<String>,
    config_changed: bool,
    /// 0 Lint, 1 Dictionary, 2 Config.
    tab: usize,
    rule: usize,
    /// The selected option while the selection is in the right pane (FR-19).
    option: Option<usize>,
    term: usize,
    acronym: usize,
    /// True while the acronyms box of the Dictionary tab has the focus (FR-55).
    acronym_focus: bool,
    scroll: usize,
    modal: Modal,
    status: String,
    /// The lint run in flight (FR-28).
    run: Option<oneshot::Receiver<Outcome>>,
    /// The last finished lint run (FR-29).
    outcome: Option<Outcome>,
    quit: bool,
}

/// Reads a file that may not exist yet: a missing file gives the empty text (FR-4).
fn read_or_empty(path: &Path, shown: &str) -> Result<String, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        // AC-20 taken literally: a directory in place of the file does not stop the start.
        // Checked by path: Windows reports a directory as "Access is denied", not IsADirectory.
        Err(_) if path.is_dir() => Ok(String::new()),
        Err(error) => Err(format!("{shown}: {}", io_reason(&error))),
    }
}

/// Writes a file on save; the error is the status line of FR-35.
fn write(path: &Path, shown: &str, text: &str) -> Result<(), String> {
    std::fs::write(path, text)
        .map_err(|error| format!("cannot save {shown}: {}", io_reason(&error)))
}

/// Stores `entry` in `entries` and the configuration document: replaced at `index`, or
/// appended and selected (FR-23, FR-24, FR-56, FR-57).
fn put<T: edit::Entry>(
    doc: &mut DocumentMut,
    entries: &mut Vec<T>,
    selected: &mut usize,
    index: Option<usize>,
    entry: T,
) {
    edit::put_entry(doc, entries, index, &entry);
    match index.and_then(|index| entries.get_mut(index)) {
        Some(slot) => *slot = entry,
        None => {
            *selected = entries.len();
            entries.push(entry);
        }
    }
}

/// Removes the selected entry of `entries` from it and from the configuration document, and
/// keeps the selection in range (FR-25, FR-58).
fn delete<T: edit::Entry>(doc: &mut DocumentMut, entries: &mut Vec<T>, selected: &mut usize) {
    if *selected < entries.len() {
        edit::remove_entry(doc, entries, *selected);
        entries.remove(*selected);
        *selected = (*selected).min(entries.len().saturating_sub(1));
    }
}

/// The row that a move key selects from `index` in a list of `len` rows (FR-36, FR-37),
/// or `None` when `code` is not a move key.
fn motion(index: usize, len: usize, code: KeyCode) -> Option<usize> {
    let last = len.saturating_sub(1);
    match code {
        KeyCode::Down | KeyCode::Char('j') => Some((index + 1).min(last)),
        KeyCode::Up | KeyCode::Char('k') => Some(index.saturating_sub(1)),
        KeyCode::Home | KeyCode::Char('g') => Some(0),
        KeyCode::End | KeyCode::Char('G') => Some(last),
        _ => None,
    }
}

impl App {
    /// Loads the configuration and returns the TUI in its start state: Lint tab, first rule
    /// selected, no unsaved changes (spec `tui` FR-1, FR-4, FR-6, FR-66, FR-84).
    ///
    /// - `config`: the `--config` value; `None` means `.md-lint.toml` (FR-4).
    /// - `dir`: the current directory. Every relative path (configuration, lint targets,
    ///   `todo-<time>.md`) is resolved against it, but shown and written to the screen
    ///   without it, exactly as on the command line.
    /// - `targets`: the PATH arguments; an empty list means `.` (FR-1).
    ///
    /// A configuration file that does not exist is not an error: the TUI starts with
    /// defaults and the preset terms (FR-4, FR-66).
    ///
    /// # Errors
    /// Returns the text printed after `md-lint: ` on stderr when the configuration is
    /// invalid (FR-6), e.g. `.md-lint.toml: invalid config: unknown rule 'nope'`.
    pub fn new(config: Option<&str>, dir: &Path, targets: Vec<String>) -> Result<App, String> {
        let mut app = App {
            dir: dir.to_path_buf(),
            config_file: config.unwrap_or(DEFAULT_CONFIG).to_string(),
            targets,
            ..App::default()
        };
        if app.targets.is_empty() {
            app.targets.push(".".to_string());
        }
        app.created = !app.dir.join(&app.config_file).exists();
        app.load_config()?;
        app.terms = if app.created {
            preset_terms()
        } else {
            app.config.terms.clone()
        };
        app.acronyms = app.config.acronyms.clone();
        Ok(app)
    }

    /// Reads the configuration file (FR-4). Errors read as in a lint run (FR-6).
    fn load_config(&mut self) -> Result<(), String> {
        let file = &self.config_file;
        let text = read_or_empty(&self.dir.join(file), file)?;
        let invalid = |detail: String| format!("{file}: invalid config: {detail}");
        self.config = Config::parse(&text).map_err(invalid)?;
        self.doc = text
            .parse()
            .map_err(|error: toml_edit::TomlError| invalid(error.message().to_string()))?;
        Ok(())
    }

    /// The directory of the configuration file; empty when it is the current directory.
    fn config_dir(&self) -> &Path {
        Path::new(&self.config_file)
            .parent()
            .unwrap_or(Path::new(""))
    }

    /// True while there are unsaved changes (FR-9).
    fn unsaved(&self) -> bool {
        self.config_changed
    }

    /// The rule selected in the Config tab.
    fn selected_rule(&self) -> &'static dyn Rule {
        // `rule` only moves through `motion` and `page`, which keeps it below the number of rules.
        rules::all()[self.rule]
    }

    /// The current value of option `name` of the selected rule in TOML syntax (FR-18).
    fn option_value(&self, name: &str) -> String {
        let rule = self.config.rules.get(self.selected_rule().id());
        let value = rule.and_then(|rule| rule.values.get(name));
        value.map(ToString::to_string).unwrap_or_default()
    }

    /// Sets or removes (`None`: back to the default) a key of rule `id` (FR-34).
    fn set(&mut self, id: &str, key: &str, value: Option<toml_edit::Value>) {
        edit::set_key(&mut self.doc, id, key, value);
        self.refresh();
        self.config_changed = true;
    }

    /// Re-parses the edited configuration. Edits only write validated values, so the
    /// parse succeeds; if it ever did not, the previous settings stay in use.
    fn refresh(&mut self) {
        if let Ok(config) = Config::parse(&self.doc.to_string()) {
            self.config = config;
        }
    }

    /// Applies one key press to the state (FR-11 to FR-31, FR-36 to FR-44, FR-52). `r` in the Lint tab spawns the
    /// lint run on the current tokio runtime (FR-28); [`App::poll`] picks up its result.
    ///
    /// # Panics
    /// `r` in the Lint tab panics when called outside a tokio runtime.
    pub fn handle_key(&mut self, key: KeyEvent) {
        self.status.clear();
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match std::mem::take(&mut self.modal) {
            // FR-12: Ctrl+S and Ctrl+C do not work while this prompt is open.
            Modal::Quit => self.quit_prompt_key(key.code),
            modal if control => {
                self.modal = modal;
                self.control_key(key.code);
            }
            modal => self.modal_key(modal, key.code),
        }
    }

    /// A key without `Ctrl`, passed to what `modal` (taken out of `self`) shows.
    fn modal_key(&mut self, modal: Modal, code: KeyCode) {
        match modal {
            Modal::Quit => self.quit_prompt_key(code),
            Modal::Delete => self.delete_prompt_key(code),
            Modal::Presets => self.presets_prompt_key(code),
            Modal::Fix => self.fix_prompt_key(code),
            Modal::Input(input) => self.modal = self.input_key(input, code),
            Modal::Command(text) => self.command_key(text, code),
            Modal::Help => self.help_key(code),
            Modal::Files(files, selected) => self.files_key(files, selected, code),
            Modal::None => self.normal_key(code),
        }
    }

    /// A key while the `Keys` popup is open: `?`, `q` and `Esc` close it; every other key
    /// is ignored (FR-52).
    fn help_key(&mut self, code: KeyCode) {
        if !matches!(code, KeyCode::Char('?' | 'q') | KeyCode::Esc) {
            self.modal = Modal::Help;
        }
    }

    /// A key while the `Files` popup is open (FR-76 to FR-79, FR-87, FR-91 to FR-93):
    /// `Esc`, `f` and `q` close it, `Space` and `a` toggle rows, `l`/`h` and the arrows
    /// expand and collapse directory rows, move keys move; every other key is ignored.
    fn files_key(&mut self, mut rows: Vec<FileRow>, selected: usize, code: KeyCode) {
        let index = shown(&rows).get(selected).copied();
        match code {
            KeyCode::Esc | KeyCode::Char('f' | 'q') => return,
            KeyCode::Char(' ') => self.toggle_row(&rows, index),
            KeyCode::Char('a') => self.toggle_all(&rows),
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => fold(&mut rows, index, true),
            KeyCode::Char('h') | KeyCode::Left => fold(&mut rows, index, false),
            _ => {}
        }
        self.modal = Modal::Files(rows, selected);
        self.move_key(code);
    }

    /// `Space` on row `index` of the `Files` popup, if any: toggles a directory (FR-87) or
    /// a file (FR-77).
    fn toggle_row(&mut self, rows: &[FileRow], index: Option<usize>) {
        match index.map(|index| (index, &rows[index])) {
            Some((index, row)) if row.dir => self.toggle_dir(rows, index),
            Some((_, row)) => self.toggle_file(&row.path),
            None => {}
        }
    }

    /// Whether row `index` of the `Files` popup is drawn `[x]`: a file that will be
    /// linted (FR-74), or a directory with at least one such file inside (FR-86).
    fn row_checked(&self, rows: &[FileRow], index: usize) -> bool {
        let linted = |row: &FileRow| !row.dir && self.config.selects(&row.path);
        linted(&rows[index]) || inside(rows, index).iter().any(linted)
    }

    /// Replaces `target` by `target`; the configuration counts as changed (FR-9).
    fn set_target(&mut self, target: &[String]) {
        edit::set_target(&mut self.doc, target);
        self.refresh();
        self.config_changed = true;
    }

    /// `target` without the entries that, with every leading `./` removed, are in `drop`.
    fn target_without(&self, drop: &[String]) -> Vec<String> {
        let kept = |entry: &&String| !drop.iter().any(|d| d == trim_dot_slash(entry));
        self.config.target.iter().filter(kept).cloned().collect()
    }

    /// Unchecks `path` by removing every `target` entry equal to its own entry or its plain
    /// path, or checks it by appending its own entry (FR-77, [`target_entry`]). Other
    /// entries stay (FR-80). A checked file selected by another entry stays as it is and the
    /// status line names the entry (FR-85).
    fn toggle_file(&mut self, path: &str) {
        if let Some(entry) = self.config.selecting_pattern(path, &[]) {
            self.status = format!("selected by pattern '{entry}'");
            return;
        }
        let own = target_entry(path);
        let mut target = self.config.target.clone();
        if self.config.selects(path) {
            target = self.target_without(&[own, trim_dot_slash(path).to_string()]);
        } else {
            target.push(own);
        }
        self.set_target(&target);
    }

    /// `Space` on the directory row `index` (FR-87): removes the directory's entry when
    /// `target` holds it, else appends it when the row is `[ ]`, else removes the entries
    /// of the rows inside. When there is none to remove, the status line names the entry
    /// that selects the first checked file inside.
    fn toggle_dir(&mut self, rows: &[FileRow], index: usize) {
        let own = rows[index].entry();
        let inner = inside(rows, index);
        let mut target = self.target_without(std::slice::from_ref(&own));
        if target.len() == self.config.target.len() {
            if self.row_checked(rows, index) {
                let entries: Vec<String> = inner.iter().map(FileRow::entry).collect();
                target = self.target_without(&entries);
            } else {
                target.push(own);
            }
        }
        if target != self.config.target {
            return self.set_target(&target);
        }
        let file = inner
            .iter()
            .find(|row| !row.dir && self.config.selects(&row.path));
        if let Some(entry) = file.and_then(|row| self.config.selecting_pattern(&row.path, &[])) {
            self.status = format!("selected by pattern '{entry}'");
        }
    }

    /// Checks every file when some file is unchecked, else removes the entry of every
    /// directory row and unchecks every file, toggling the files one by one in list order,
    /// hidden rows included (FR-78). Files selected by an entry that is neither their own
    /// nor a directory row's are left out (FR-85).
    fn toggle_all(&mut self, rows: &[FileRow]) {
        let (dirs, files): (Vec<&FileRow>, Vec<&FileRow>) = rows.iter().partition(|row| row.dir);
        let dirs: Vec<String> = dirs.into_iter().map(FileRow::entry).collect();
        let free = |row: &&FileRow| self.config.selecting_pattern(&row.path, &dirs).is_none();
        let files: Vec<&FileRow> = files.into_iter().filter(free).collect();
        let check = files.iter().any(|row| !self.config.selects(&row.path));
        let target = self.target_without(&dirs);
        if !check && target.len() != self.config.target.len() {
            self.set_target(&target);
        }
        for row in files {
            if self.config.selects(&row.path) != check {
                self.toggle_file(&row.path);
            }
        }
    }

    /// `Ctrl+S` and `Ctrl+C` (FR-12); `Ctrl+D` and `Ctrl+U` when nothing or the `Files`
    /// popup is open (FR-38, FR-76).
    fn control_key(&mut self, code: KeyCode) {
        let free = matches!(self.modal, Modal::None | Modal::Files(..));
        match code {
            KeyCode::Char('s') => {
                self.save();
            }
            KeyCode::Char('c') => self.request_quit(),
            KeyCode::Char('d') if free => self.page(true),
            KeyCode::Char('u') if free => self.page(false),
            _ => {}
        }
    }

    /// The selected row of the focused list and the number of its rows: the rows of the
    /// `Files` popup, the options in the right pane, else the rules, terms or findings of
    /// the tab.
    fn focus(&mut self) -> (&mut usize, usize) {
        let options = rules::all()[self.rule].options().len();
        let findings = self.outcome.as_ref().map_or(0, |run| run.findings.len());
        match (&mut self.modal, self.tab, self.option.as_mut()) {
            (Modal::Files(files, selected), ..) => (selected, shown(files).len()),
            (_, 0, _) => (&mut self.scroll, findings),
            (_, 1, _) if self.acronym_focus => (&mut self.acronym, self.acronyms.len()),
            (_, 1, _) => (&mut self.term, self.terms.len()),
            (_, _, Some(option)) => (option, options),
            _ => (&mut self.rule, rules::all().len()),
        }
    }

    /// Applies a move key to the focused list; false when `code` is not one (FR-36, FR-37).
    fn move_key(&mut self, code: KeyCode) -> bool {
        let (index, len) = self.focus();
        let next = motion(*index, len, code);
        *index = next.unwrap_or(*index);
        next.is_some()
    }

    /// Moves the focused list 10 rows down or up, stopping at its ends (FR-38).
    fn page(&mut self, down: bool) {
        let (index, len) = self.focus();
        *index = if down {
            (*index + 10).min(len.saturating_sub(1))
        } else {
            index.saturating_sub(10)
        };
    }

    /// A key while the command input is open (FR-41).
    fn command_key(&mut self, mut text: String, code: KeyCode) {
        match code {
            KeyCode::Esc => return,
            KeyCode::Enter => return self.run_command(&text),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Char(c) => text.push(c),
            _ => {}
        }
        self.modal = Modal::Command(text);
    }

    /// Runs a command typed after `:` (FR-42 to FR-44).
    fn run_command(&mut self, text: &str) {
        match text {
            "w" => {
                self.save();
            }
            "q" if self.unsaved() => self.status = "unsaved changes (add ! to override)".into(),
            "q" | "q!" => self.quit = true,
            "wq" | "x" => self.quit = self.save(),
            _ => self.status = format!("not a command: {text}"),
        }
    }

    /// Quits, or asks first when there are unsaved changes (FR-14). An open input is
    /// closed by the prompt.
    fn request_quit(&mut self) {
        if self.unsaved() {
            self.modal = Modal::Quit;
        } else {
            self.quit = true;
        }
    }

    /// A key while the prompt of FR-14 is open.
    fn quit_prompt_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('y') => self.quit = self.save(),
            KeyCode::Char('n') => self.quit = true,
            KeyCode::Esc => {}
            _ => self.modal = Modal::Quit,
        }
    }

    /// A key while the prompt of FR-25 or FR-58 is open.
    fn delete_prompt_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('y') if self.acronym_focus => {
                delete(&mut self.doc, &mut self.acronyms, &mut self.acronym);
                self.config_changed = true;
            }
            KeyCode::Char('y') => {
                delete(&mut self.doc, &mut self.terms, &mut self.term);
                self.config_changed = true;
            }
            KeyCode::Char('n') | KeyCode::Esc => {}
            _ => self.modal = Modal::Delete,
        }
    }

    /// A key while the prompt of FR-67 is open.
    fn presets_prompt_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('y') => self.add_presets(),
            KeyCode::Char('n') | KeyCode::Esc => {}
            _ => self.modal = Modal::Presets,
        }
    }

    /// Appends, in preset order, every preset term none of whose strings is in the
    /// dictionary yet, and keeps the selection (FR-68, FR-69).
    fn add_presets(&mut self) {
        let strings = |term: &Term| {
            std::iter::once(&term.preferred)
                .chain(&term.variants)
                .cloned()
                .collect::<Vec<_>>()
        };
        let present: HashSet<String> = self.terms.iter().flat_map(strings).collect();
        let added: Vec<Term> = preset_terms()
            .into_iter()
            .filter(|term| strings(term).iter().all(|string| !present.contains(string)))
            .collect();
        self.status = format!("added {} preset terms", added.len());
        if added.is_empty() {
            return;
        }
        for term in added {
            edit::put_entry(&mut self.doc, &self.terms, None, &term);
            self.terms.push(term);
        }
        self.config_changed = true;
    }

    /// A key while a text input is open; returns what is open afterwards. `Backspace`
    /// deletes the last character (the spec names no editing keys).
    fn input_key(&mut self, mut input: Input, code: KeyCode) -> Modal {
        match code {
            KeyCode::Esc => return Modal::None,
            KeyCode::Enter => return self.submit(input),
            KeyCode::Backspace => {
                input.text.pop();
            }
            KeyCode::Char(c) => input.text.push(c),
            _ => {}
        }
        Modal::Input(input)
    }

    /// `Enter` in a text input: applies it, or keeps it open with the reason in the
    /// status line (FR-21, FR-26).
    fn submit(&mut self, input: Input) -> Modal {
        let result = match &input.kind {
            InputKind::Option => self.submit_option(&input.text).map(|()| Modal::None),
            InputKind::Preferred(index) => self.submit_preferred(*index, &input.text),
            InputKind::Variants(index, preferred) => self
                .submit_variants(*index, preferred, &input.text)
                .map(|()| Modal::None),
            InputKind::Acronym(index) => self.submit_acronym(*index, &input.text),
            InputKind::Expansion(index, name) => self
                .submit_expansion(*index, name, &input.text)
                .map(|()| Modal::None),
        };
        result.unwrap_or_else(|message| {
            self.status = message;
            Modal::Input(input)
        })
    }

    /// Applies `text` as the value of the selected option (FR-20). A value equal to the
    /// default removes the key (FR-34).
    fn submit_option(&mut self, text: &str) -> Result<(), String> {
        let rule = self.selected_rule();
        let Some(spec) = rule.options().get(self.option.unwrap_or(0)) else {
            return Ok(());
        };
        let typed = format!("v = {text}")
            .parse::<toml::Table>()
            .ok()
            .and_then(|mut table| table.remove("v"))
            .filter(|value| spec.kind.accepts(value));
        let (Some(typed), Ok(value)) = (typed, text.trim().parse::<toml_edit::Value>()) else {
            let expected = spec.kind.name();
            return Err(format!(
                "invalid value for {}: expected {expected}",
                spec.name
            ));
        };
        let value = (typed != spec.default_value()).then_some(value);
        self.set(rule.id(), spec.name, value);
        Ok(())
    }

    /// Rejects a string of `strings` that is used by another term or twice in `strings`
    /// (FR-26). `skip` is the term being edited.
    fn check_duplicates(&self, skip: Option<usize>, strings: &[String]) -> Result<(), String> {
        let others = self.terms.iter().enumerate();
        let others = others.filter(|(index, _)| Some(*index) != skip);
        let mut seen: HashSet<&String> = others
            .flat_map(|(_, term)| std::iter::once(&term.preferred).chain(&term.variants))
            .collect();
        match strings.iter().find(|string| !seen.insert(string)) {
            Some(string) => Err(format!("duplicate term '{string}'")),
            None => Ok(()),
        }
    }

    /// Accepts the preferred spelling and opens the variants input (FR-23, FR-24).
    fn submit_preferred(&self, index: Option<usize>, text: &str) -> Result<Modal, String> {
        if text.is_empty() {
            return Err("preferred term cannot be empty".to_string());
        }
        self.check_duplicates(index, &[text.to_string()])?;
        let term = index.and_then(|index| self.terms.get(index));
        Ok(Modal::Input(Input {
            kind: InputKind::Variants(index, text.to_string()),
            label: "Variants (comma-separated): ".to_string(),
            text: term
                .map(|term| term.variants.join(", "))
                .unwrap_or_default(),
        }))
    }

    /// Splits the variants and stores the term: replaced at `index`, or appended (FR-23).
    fn submit_variants(
        &mut self,
        index: Option<usize>,
        preferred: &str,
        text: &str,
    ) -> Result<(), String> {
        let parts = text.split([',', '、']).map(str::trim);
        let mut strings = vec![preferred.to_string()];
        strings.extend(parts.filter(|part| !part.is_empty()).map(str::to_string));
        self.check_duplicates(index, &strings)?;
        let term = Term {
            preferred: strings.remove(0),
            variants: strings,
        };
        put(&mut self.doc, &mut self.terms, &mut self.term, index, term);
        self.config_changed = true;
        Ok(())
    }

    /// Accepts the trimmed acronym name and opens the expansion input (FR-56, FR-57, FR-59).
    fn submit_acronym(&self, index: Option<usize>, text: &str) -> Result<Modal, String> {
        let name = text.trim();
        if !is_acronym(name) {
            return Err(format!("invalid acronym '{name}'"));
        }
        let mut others = self.acronyms.iter().enumerate();
        if others.any(|(other, acronym)| Some(other) != index && acronym.name == name) {
            return Err(format!("duplicate acronym '{name}'"));
        }
        let acronym = index.and_then(|index| self.acronyms.get(index));
        Ok(Modal::Input(Input {
            kind: InputKind::Expansion(index, name.to_string()),
            label: "Expansion: ".to_string(),
            text: acronym
                .map(|acronym| acronym.expansion.clone())
                .unwrap_or_default(),
        }))
    }

    /// Stores the acronym with the trimmed expansion: replaced at `index`, or appended
    /// (FR-56, FR-59).
    fn submit_expansion(
        &mut self,
        index: Option<usize>,
        name: &str,
        text: &str,
    ) -> Result<(), String> {
        let expansion = text.trim();
        if expansion.is_empty() {
            return Err(format!("empty expansion for '{name}'"));
        }
        let acronym = Acronym {
            name: name.to_string(),
            expansion: expansion.to_string(),
        };
        put(
            &mut self.doc,
            &mut self.acronyms,
            &mut self.acronym,
            index,
            acronym,
        );
        self.config_changed = true;
        Ok(())
    }

    /// A key while no input or prompt is open (FR-11), passed on to the tab otherwise.
    fn normal_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char(c @ '1'..='3') => self.open_tab(c as usize - '1' as usize),
            KeyCode::Tab => self.open_tab((self.tab + 1) % 3),
            KeyCode::BackTab => self.open_tab((self.tab + 2) % 3),
            KeyCode::Char('q') => self.request_quit(),
            KeyCode::Char('?') => self.modal = Modal::Help,
            KeyCode::Char(':') => self.modal = Modal::Command(String::new()),
            _ if self.move_key(code) => {}
            _ => self.tab_key(code),
        }
    }

    /// Selects tab `tab`; the Dictionary tab opens with the terms box focused (FR-55).
    fn open_tab(&mut self, tab: usize) {
        self.tab = tab;
        self.acronym_focus = false;
    }

    /// A key for the selected tab.
    fn tab_key(&mut self, code: KeyCode) {
        match self.tab {
            0 => self.lint_key(code),
            1 => self.dictionary_key(code),
            _ if self.option.is_some() => self.options_key(code),
            _ => self.rules_key(code),
        }
    }

    /// A key in the left pane of the Config tab (FR-15 to FR-17, FR-19).
    fn rules_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char(' ') => self.toggle_enabled(),
            KeyCode::Char('s') => self.cycle_severity(),
            // A rule without options has nothing to select in the right pane.
            KeyCode::Enter | KeyCode::Char('l') if !self.selected_rule().options().is_empty() => {
                self.option = Some(0)
            }
            _ => {}
        }
    }

    /// Toggles `enabled` of the selected rule (FR-16); `true` is the default.
    fn toggle_enabled(&mut self) {
        let id = self.selected_rule().id();
        let enabled = self.config.rules.get(id).is_some_and(|rule| rule.enabled);
        self.set(id, "enabled", enabled.then(|| false.into()));
    }

    /// Moves `severity` of the selected rule to the next of default, error, warning (FR-17).
    fn cycle_severity(&mut self) {
        let id = self.selected_rule().id();
        let next = match self.config.rules.get(id).and_then(|rule| rule.severity) {
            None => Some(Severity::Error),
            Some(Severity::Error) => Some(Severity::Warning),
            Some(Severity::Warning) => None,
        };
        self.set(id, "severity", next.map(|next| next.as_str().into()));
    }

    /// A key in the right pane of the Config tab (FR-19, FR-20).
    fn options_key(&mut self, code: KeyCode) {
        let rule = self.selected_rule();
        let Some(spec) = rule.options().get(self.option.unwrap_or(0)) else {
            return self.option = None;
        };
        match code {
            KeyCode::Esc | KeyCode::Char('h') => self.option = None,
            KeyCode::Char('x') if edit::is_set(&self.doc, rule.id(), spec.name) => {
                self.set(rule.id(), spec.name, None);
            }
            KeyCode::Enter | KeyCode::Char('i') => {
                self.modal = Modal::Input(Input {
                    kind: InputKind::Option,
                    label: format!("{} = ", spec.name),
                    text: self.option_value(spec.name),
                });
            }
            _ => {}
        }
    }

    /// A key in the Dictionary tab: box focus (FR-55) and presets (FR-67), then the
    /// focused box.
    fn dictionary_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('p') => self.modal = Modal::Presets,
            KeyCode::Char('h') | KeyCode::Left => self.acronym_focus = false,
            KeyCode::Char('l') | KeyCode::Right => self.acronym_focus = true,
            _ if self.acronym_focus => self.acronyms_key(code),
            _ => self.terms_key(code),
        }
    }

    /// A key in the acronyms box (FR-56 to FR-58).
    fn acronyms_key(&mut self, code: KeyCode) {
        let selected = self.acronyms.get(self.acronym);
        let name = |index, text: &str| {
            Modal::Input(Input {
                kind: InputKind::Acronym(index),
                label: "Acronym: ".to_string(),
                text: text.to_string(),
            })
        };
        match (code, selected) {
            (KeyCode::Char('a'), _) => self.modal = name(None, ""),
            (KeyCode::Char('e'), Some(acronym)) => {
                self.modal = name(Some(self.acronym), &acronym.name);
            }
            (KeyCode::Char('d'), Some(_)) => self.modal = Modal::Delete,
            _ => {}
        }
    }

    /// A key in the terms box (FR-23 to FR-25).
    fn terms_key(&mut self, code: KeyCode) {
        let selected = self.terms.get(self.term);
        let preferred = |index, text: &str| {
            Modal::Input(Input {
                kind: InputKind::Preferred(index),
                label: "Preferred: ".to_string(),
                text: text.to_string(),
            })
        };
        match (code, selected) {
            (KeyCode::Char('a'), _) => self.modal = preferred(None, ""),
            (KeyCode::Char('e'), Some(term)) => {
                self.modal = preferred(Some(self.term), &term.preferred);
            }
            (KeyCode::Char('d'), Some(_)) => self.modal = Modal::Delete,
            _ => {}
        }
    }

    /// A key in the Lint tab (FR-28, FR-29, FR-31, FR-74). The file list of the `Files`
    /// popup is read from disk each time it opens (FR-75).
    fn lint_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('r') => self.run_lint(),
            KeyCode::Char('f') => {
                let mut rows = Vec::new();
                for target in &self.targets {
                    target_rows(&self.dir, target, &mut rows);
                }
                self.modal = Modal::Files(rows, 0);
            }
            KeyCode::Char('F') => self.modal = Modal::Fix,
            KeyCode::Char('t') => self.write_todo(),
            _ => {}
        }
    }

    /// A key while the prompt of FR-88 is open.
    fn fix_prompt_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('y') => self.fix_files(),
            KeyCode::Char('n') | KeyCode::Esc => {}
            _ => self.modal = Modal::Fix,
        }
    }

    /// Fixes the files a run would lint with the edited configuration, then starts a
    /// run (FR-89). The status line says how many files were written, or names the first
    /// file that could not be written (FR-90).
    fn fix_files(&mut self) {
        let settings = match self.settings() {
            Ok(settings) => settings,
            Err(message) => return self.status = format!("md-lint: {message}"),
        };
        let (mut written, mut failure) = (0, None);
        for path in runner::tui_files(&self.dir, &self.targets) {
            if !settings.config.selects(&path) {
                continue;
            }
            match runner::fix_file(&self.dir, &path, &settings) {
                Ok(fixes) => written += usize::from(fixes > 0),
                Err(reason) => {
                    failure.get_or_insert(format!("cannot fix {path}: {reason}"));
                }
            }
        }
        self.status = failure.unwrap_or(format!("fixed {written} files"));
        self.run_lint();
    }

    /// The prepared settings of a run: the edited configuration, saved or not (FR-28).
    ///
    /// # Errors
    /// Returns the message of the first rule that cannot be prepared.
    fn settings(&self) -> Result<Settings, String> {
        let mut config = self.config.clone();
        config.dir = self.dir.join(self.config_dir());
        // The preset terms of a created file are not in `doc` yet (FR-66).
        config.terms = self.terms.clone();
        config.acronyms = self.acronyms.clone();
        let mut settings = Settings {
            config,
            only: Vec::new(),
        };
        settings.prepare()?;
        Ok(settings)
    }

    /// Starts a lint run on the targets with the edited configuration, saved or not
    /// (FR-28). A run already in flight is dropped.
    fn run_lint(&mut self) {
        let settings = match self.settings() {
            Ok(settings) => settings,
            Err(message) => return self.status = format!("md-lint: {message}"),
        };
        let (sender, receiver) = oneshot::channel();
        let (dir, targets) = (self.dir.clone(), self.targets.clone());
        tokio::spawn(async move {
            // The receiver is gone when the TUI has quit or started a newer run.
            let _ = sender.send(runner::lint_in(&dir, &targets, Arc::new(settings), true).await);
        });
        self.run = Some(receiver);
    }

    /// Writes the findings of the last run to `todo-<time>.md` (FR-31).
    fn write_todo(&mut self) {
        let Some(outcome) = &self.outcome else {
            self.status = "no lint results yet".to_string();
            return;
        };
        let name = todo::default_file_name();
        let written = std::fs::write(self.dir.join(&name), todo::render(&outcome.findings));
        self.status = match written {
            Ok(()) => format!("wrote {name}"),
            Err(error) => format!("md-lint: {name}: {}", io_reason(&error)),
        };
    }

    /// Saves the configuration (FR-32 to FR-35, FR-60, FR-66, FR-70). Returns whether it was
    /// written; the status line says what happened.
    fn save(&mut self) -> bool {
        let mut doc = self.doc.clone();
        if self.created {
            edit::order_created(&mut doc, &self.terms);
        }
        let file = &self.config_file;
        let text = edit::with_header(&doc.to_string());
        if let Err(message) = write(&self.dir.join(file), file, &text) {
            self.status = message;
            return false;
        }
        self.status = format!("saved {file}");
        self.doc = doc;
        self.refresh();
        self.config_changed = false;
        true
    }

    /// Picks up the result of a finished lint run without blocking (FR-28 to FR-30). Does
    /// nothing while no run is in flight or the run has not finished. The event loop calls
    /// it on every tick.
    pub fn poll(&mut self) {
        let Some(receiver) = &mut self.run else {
            return;
        };
        match receiver.try_recv() {
            Ok(outcome) => {
                if !outcome.errors.is_empty() {
                    // FR-30: the status line is one line, so the messages are joined.
                    let line = |error: &String| format!("md-lint: {error}");
                    let lines: Vec<_> = outcome.errors.iter().map(line).collect();
                    self.status = lines.join("; ");
                }
                self.scroll = 0;
                self.outcome = Some(outcome);
                self.run = None;
            }
            Err(oneshot::error::TryRecvError::Empty) => {}
            Err(oneshot::error::TryRecvError::Closed) => {
                self.run = None;
                self.status = "md-lint: lint run failed".to_string();
            }
        }
    }

    /// Draws the screen: the tab bar on the first line, the status line on the last, the
    /// selected tab between them, or only the "too small" message below 80x24 (FR-9, FR-10).
    pub fn draw(&self, frame: &mut Frame) {
        draw::draw(self, frame);
    }

    /// False once the user has quit (FR-11, FR-12, FR-14); the event loop then exits.
    pub fn is_running(&self) -> bool {
        !self.quit
    }

    /// True while a text input (FR-20, FR-23, FR-24) is open. A `y/n` prompt (FR-14, FR-25)
    /// is not a text input.
    pub fn input_open(&self) -> bool {
        matches!(self.modal, Modal::Input(_))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::CellWidth;
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};
    use ratatui::style::{Color, Modifier};

    use super::*;
    use crate::rules;
    use crate::runner::{self, Settings};
    use crate::todo;

    const TAB_BAR: &str = "[1] Lint  [2] Dictionary  [3] Config";
    const A_BAD: &str = "# A\n### B\n";
    const A_FINDING: &str = "a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]";
    const DICT_A: &str = "[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\n";
    /// `<config header>` of the acceptance criteria (FR-70).
    const CONFIG_HEADER: &str = "# md-lint configuration file, written by md-lint --tui.\n# Each [rules.<rule-id>] table configures one rule. A key that is not set uses its default.\n# [[terms]]: word-lint reports each variant and suggests the preferred term.\n# [[acronyms]]: acronym-definition treats each name as defined, with its expansion.\n\n";
    /// The body of the configuration saved by AC-7, AC-25 and AC-27 (FR-72, FR-73).
    const ACRONYM_DISABLED: &str = "# Acronyms such as RAG must be spelled out at first use. Known acronyms come from a built-in list and the [[acronyms]] of the configuration.\n[rules.acronym-definition]\n# Whether the rule runs (true or false).\nenabled = false\n";
    const DICT_TITLE: &str = "Dictionary: .md-lint.toml";
    /// The configuration that selects every file (contract C-39), as AC-15 gives it.
    const TARGET_ALL: &str = "target = [\"**\"]\n";

    /// `<config header>` followed by `body`.
    fn config_text(body: &str) -> String {
        format!("{CONFIG_HEADER}{body}")
    }

    /// A temporary directory unique to one test; removed on drop.
    struct Tmp(PathBuf);

    impl Tmp {
        fn new(name: &str) -> Tmp {
            let dir =
                std::env::temp_dir().join(format!("md-lint-tui-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Tmp(dir)
        }

        fn write(&self, file: &str, content: &str) -> &Tmp {
            std::fs::write(self.0.join(file), content).unwrap();
            self
        }

        fn read(&self, file: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(file)).ok()
        }

        /// The TUI started in this directory without `--config`.
        fn app(&self, targets: &[&str]) -> App {
            let targets = targets.iter().map(|target| target.to_string()).collect();
            App::new(None, &self.0, targets).unwrap()
        }

        /// The TUI started on an empty `.md-lint.toml`, so it has no preset terms (FR-66).
        fn empty_app(&self, targets: &[&str]) -> App {
            self.write(".md-lint.toml", "");
            self.app(targets)
        }

        /// The TUI started on `.md-lint.toml` = [`TARGET_ALL`], so `r` lints every file.
        fn target_app(&self, targets: &[&str]) -> App {
            self.write(".md-lint.toml", TARGET_ALL);
            self.app(targets)
        }

        /// `file` read as a configuration; panics when it is missing or invalid.
        fn config(&self, file: &str) -> Config {
            let text = self.read(file).unwrap_or_else(|| panic!("no {file}"));
            Config::parse(&text).unwrap_or_else(|e| panic!("{file} is invalid: {e}\n{text}"))
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn ch(app: &mut App, c: char) {
        press(app, KeyCode::Char(c));
    }

    fn ctrl(app: &mut App, c: char) {
        app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    }

    fn type_text(app: &mut App, text: &str) {
        text.chars().for_each(|c| ch(app, c));
    }

    /// Replaces the text of the open input. The spec names no editing keys; this assumes
    /// the cursor starts at the end of the text and `Backspace` deletes the character
    /// before it (and does nothing on an empty input).
    fn replace_text(app: &mut App, text: &str) {
        (0..40).for_each(|_| press(app, KeyCode::Backspace));
        type_text(app, text);
    }

    /// Presses `Down` from the first rule until `id` is selected (FR-15: byte-wise order).
    fn select_rule(app: &mut App, id: &str) {
        let index = rules::all()
            .iter()
            .position(|rule| rule.id() == id)
            .unwrap();
        (0..index).for_each(|_| press(app, KeyCode::Down));
    }

    /// The screen lines of a `width` x `height` terminal, without trailing spaces. The cell
    /// after a double-width character is skipped, as a real terminal does.
    fn screen_sized(app: &App, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let buffer = terminal.backend().buffer();
        let line = |cells: &[ratatui::buffer::Cell]| {
            let mut text = String::new();
            let mut skip: u16 = 0;
            for cell in cells {
                if skip == 0 {
                    text.push_str(cell.symbol());
                }
                skip = skip.max(cell.cell_width()).saturating_sub(1);
            }
            text.trim_end().to_string()
        };
        buffer.content.chunks(width as usize).map(line).collect()
    }

    fn screen(app: &App) -> Vec<String> {
        screen_sized(app, 80, 24)
    }

    /// "Screen shows X": some screen line contains X.
    fn shows(app: &App, text: &str) -> bool {
        screen(app).iter().any(|line| line.contains(text))
    }

    #[track_caller]
    fn assert_shows(app: &App, text: &str) {
        let lines = screen(app);
        assert!(
            lines.iter().any(|line| line.contains(text)),
            "screen does not show {text:?}:\n{}",
            lines.join("\n")
        );
    }

    /// The first screen line (FR-9).
    fn tab_bar(app: &App) -> String {
        screen(app).remove(0)
    }

    /// The last screen line (FR-9).
    fn status(app: &App) -> String {
        screen(app).pop().unwrap()
    }

    /// The unsaved mark of FR-9. Ambiguity: the spec does not say where the "title of the
    /// tab bar" is on the first line, so this only requires ` *` somewhere on that line
    /// (the tab labels themselves hold no `*`).
    fn unsaved(app: &App) -> bool {
        tab_bar(app).contains(" *")
    }

    /// Polls until the Lint tab no longer shows `Linting...`; panics after 10 seconds.
    /// Uses a thread sleep: tokio's `time` feature is not enabled, and the run is on the
    /// worker threads of the multi-thread runtime.
    fn finish_run(app: &mut App) {
        for _ in 0..1000 {
            app.poll();
            if !shows(app, "Linting...") {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the lint run did not finish within 10 seconds");
    }

    /// AC-12: adds the term `サーバー <- サーバ, server` in the Dictionary tab.
    fn add_server_term(app: &mut App) {
        ch(app, 'a');
        type_text(app, "サーバー");
        press(app, KeyCode::Enter);
        type_text(app, "サーバ, server");
        press(app, KeyCode::Enter);
    }

    // --- Version (spec version-info FR-3) ---

    #[test]
    fn version_info_ac_4_fr_3_version_right_of_tab_bar_in_every_tab() {
        let tmp = Tmp::new("version_info_ac_4");
        let mut app = tmp.app(&[]);
        let version = format!("md-lint {}", crate::VERSION);
        for key in ['1', '2', '3'] {
            ch(&mut app, key);
            let bar = tab_bar(&app);
            assert!(bar.starts_with(TAB_BAR), "tab {key}: {bar:?}");
            assert!(bar.ends_with(&version), "tab {key}: {bar:?}");
            assert_eq!(bar.chars().count(), 80, "tab {key}: {bar:?}");
        }
    }

    #[test]
    fn version_info_ac_4_fr_3_unsaved_mark_stays_left_of_version() {
        let tmp = Tmp::new("version_info_ac_4_unsaved");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        let bar = tab_bar(&app);
        assert!(bar.starts_with(&format!("{TAB_BAR} *")), "{bar:?}");
        assert!(
            bar.ends_with(&format!("md-lint {}", crate::VERSION)),
            "{bar:?}"
        );
    }

    // --- Start (FR-1, FR-4 to FR-6) ---

    #[test]
    fn ac_4_fr_1_fr_9_fr_27_fr_84_tab_bar_and_default_target() {
        let tmp = Tmp::new("ac_4");
        let app = tmp.app(&[]);
        assert!(tab_bar(&app).contains(TAB_BAR), "{}", tab_bar(&app));
        assert_shows(&app, "Targets: .");
        assert!(app.is_running());
    }

    #[test]
    fn fr_84_fr_9_opens_on_the_lint_tab() {
        let tmp = Tmp::new("fr_84");
        let app = tmp.app(&[]);
        assert_shows(&app, "Targets: .");
        assert!(!shows(&app, "[x] acronym-definition  default"));
        let tab = cells_of(&app, "[1] Lint", "[1] Lint");
        let bold_reversed = Modifier::BOLD | Modifier::REVERSED;
        assert!(
            tab.iter().all(|cell| cell.modifier.contains(bold_reversed)),
            "{:?}",
            tab.iter().map(|cell| cell.modifier).collect::<Vec<_>>()
        );
        let config = cells_of(&app, "[3] Config", "[3] Config");
        assert!(
            !config
                .iter()
                .any(|cell| cell.modifier.contains(Modifier::REVERSED)),
            "{:?}",
            config.iter().map(|cell| cell.modifier).collect::<Vec<_>>()
        );
    }

    #[test]
    fn fr_27_targets_are_separated_by_spaces() {
        let tmp = Tmp::new("fr_27");
        let mut app = tmp.app(&["a.md", "docs"]);
        ch(&mut app, '1');
        assert_shows(&app, "Targets: a.md docs");
    }

    #[test]
    fn fr_6_invalid_config_is_an_error() {
        let tmp = Tmp::new("fr_6_config");
        tmp.write(".md-lint.toml", "[rules.nope]\n");
        let error = App::new(None, &tmp.0, Vec::new()).err();
        assert_eq!(
            error.as_deref(),
            Some(".md-lint.toml: invalid config: unknown rule 'nope'")
        );
    }

    #[test]
    fn fr_6_invalid_terms_are_an_error() {
        let tmp = Tmp::new("fr_6_dict");
        tmp.write(
            ".md-lint.toml",
            "[[terms]]\npreferred = \"A\"\nvariants = [\"A\"]\n",
        );
        let error = App::new(None, &tmp.0, Vec::new()).err();
        assert_eq!(
            error.as_deref(),
            Some(".md-lint.toml: invalid config: duplicate term 'A'")
        );
    }

    #[test]
    fn fr_4_fr_66_config_option_names_the_file_created_on_save() {
        let tmp = Tmp::new("fr_4_config");
        std::fs::create_dir(tmp.0.join("conf")).unwrap();
        let mut app = App::new(Some("conf/x.toml"), &tmp.0, Vec::new()).unwrap();
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let saved = tmp.read("conf/x.toml").unwrap_or_default();
        // FR-60: in a file the TUI creates, the rule tables come before the `[[terms]]`.
        assert!(saved.starts_with(&config_text(ACRONYM_DISABLED)), "{saved}");
        assert_eq!(
            tmp.config("conf/x.toml").terms,
            crate::config::preset_terms()
        );
        assert!(
            status(&app).contains("saved conf/x.toml"),
            "{}",
            status(&app)
        );
        assert_eq!(tmp.read(".md-lint.toml"), None);
    }

    // --- Layout and global keys (FR-9 to FR-14) ---

    #[test]
    fn ac_5_fr_10_terminal_too_narrow() {
        let tmp = Tmp::new("ac_5");
        let app = tmp.app(&[]);
        let lines = screen_sized(&app, 79, 24);
        let message = "Terminal too small: need at least 80x24";
        assert!(lines.iter().any(|line| line.contains(message)), "{lines:?}");
        assert!(
            !lines.iter().any(|line| line.contains("[1] Lint")),
            "{lines:?}"
        );
    }

    #[test]
    fn fr_10_terminal_too_short() {
        let tmp = Tmp::new("fr_10");
        let app = tmp.app(&[]);
        let lines = screen_sized(&app, 80, 23);
        let message = "Terminal too small: need at least 80x24";
        assert!(lines.iter().any(|line| line.contains(message)), "{lines:?}");
        assert!(
            !lines.iter().any(|line| line.contains("[1] Lint")),
            "{lines:?}"
        );
    }

    #[test]
    fn ac_22_fr_11_fr_12_fr_13_tab_keys_esc_and_ctrl_c() {
        let tmp = Tmp::new("ac_22");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        assert_shows(&app, DICT_TITLE);
        press(&mut app, KeyCode::Tab);
        assert_shows(&app, "[x] acronym-definition  default");
        // Shift+Tab as crossterm reports it.
        app.handle_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
        assert_shows(&app, DICT_TITLE);
        ch(&mut app, 'a');
        ch(&mut app, '1');
        assert!(app.input_open());
        press(&mut app, KeyCode::Esc);
        assert_shows(&app, DICT_TITLE);
        assert_shows(&app, "No terms.");
        assert!(!app.input_open());
        assert!(!shows(&app, "Preferred: "));
        assert!(app.is_running());
        ctrl(&mut app, 'c');
        assert!(!app.is_running());
    }

    #[test]
    fn fr_11_number_keys_switch_tabs_and_q_quits() {
        let tmp = Tmp::new("fr_11");
        let mut app = tmp.app(&[]);
        assert_shows(&app, "Targets: .");
        ch(&mut app, '3');
        assert_shows(&app, "[x] acronym-definition  default");
        assert!(!shows(&app, "Targets: ."));
        ch(&mut app, '2');
        assert_shows(&app, DICT_TITLE);
        ch(&mut app, '1');
        assert_shows(&app, "Targets: .");
        assert!(!shows(&app, "[x] acronym-definition  default"));
        ch(&mut app, 'q');
        assert!(!app.is_running());
    }

    #[test]
    fn ac_19_fr_14_fr_9_quit_prompt_with_unsaved_changes() {
        let tmp = Tmp::new("ac_19");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        assert!(!unsaved(&app), "{}", tab_bar(&app));
        press(&mut app, KeyCode::Char(' '));
        assert!(unsaved(&app), "{}", tab_bar(&app));
        ch(&mut app, 'q');
        let prompt = "Unsaved changes. Save before quitting? (y/n/Esc)";
        assert_shows(&app, prompt);
        assert!(app.is_running());
        press(&mut app, KeyCode::Esc);
        assert!(app.is_running());
        assert!(!shows(&app, prompt));
        ch(&mut app, 'q');
        ch(&mut app, 'n');
        assert!(!app.is_running());
        assert_eq!(tmp.read(".md-lint.toml"), None);
    }

    #[test]
    fn fr_14_y_saves_and_quits() {
        let tmp = Tmp::new("fr_14_y");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, 'q');
        ch(&mut app, 'y');
        assert!(!app.is_running());
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(ACRONYM_DISABLED).as_str())
        );
    }

    #[test]
    fn fr_14_y_stays_when_the_save_fails() {
        let tmp = Tmp::new("fr_14_fail");
        std::fs::create_dir(tmp.0.join(".md-lint.toml")).unwrap();
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, 'q');
        ch(&mut app, 'y');
        assert!(app.is_running());
        assert!(unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn fr_12_ctrl_c_with_unsaved_changes_opens_the_prompt() {
        let tmp = Tmp::new("fr_12");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 'c');
        assert_shows(&app, "Unsaved changes. Save before quitting? (y/n/Esc)");
        assert!(app.is_running());
    }

    // --- Config tab (FR-15 to FR-21) ---

    #[test]
    fn ac_6_fr_15_fr_16_fr_17_rule_list_toggle_and_severity() {
        let tmp = Tmp::new("ac_6");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        assert_shows(&app, "[x] acronym-definition  default");
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "[ ] acronym-definition  default");
        ch(&mut app, 's');
        assert_shows(&app, "[ ] acronym-definition  error");
    }

    #[test]
    fn fr_15_lists_every_rule_in_order() {
        let tmp = Tmp::new("fr_15");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        let lines = screen(&app);
        let row = |id: &str| {
            let text = format!("[x] {id}  default");
            lines.iter().position(|line| line.contains(&text))
        };
        let rows: Vec<_> = rules::all().iter().map(|rule| row(rule.id())).collect();
        assert!(rows.iter().all(Option::is_some), "{}", lines.join("\n"));
        assert!(rows.is_sorted(), "{rows:?}");
    }

    #[test]
    fn fr_17_severity_cycles_back_to_default() {
        let tmp = Tmp::new("fr_17");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        ch(&mut app, 's');
        assert_shows(&app, "[x] acronym-definition  error");
        ch(&mut app, 's');
        assert_shows(&app, "[x] acronym-definition  warning");
        ch(&mut app, 's');
        assert_shows(&app, "[x] acronym-definition  default");
    }

    #[test]
    fn ac_7_fr_16_fr_32_fr_70_fr_72_fr_73_save_writes_the_config() {
        let tmp = Tmp::new("ac_7");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(ACRONYM_DISABLED).as_str())
        );
        assert!(
            status(&app).contains("saved .md-lint.toml"),
            "{}",
            status(&app)
        );
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn ac_8_fr_18_fr_19_fr_20_fr_32_fr_72_fr_73_edit_an_option() {
        let tmp = Tmp::new("ac_8");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "max_tokens = 1000  (default)");
        assert_shows(&app, "min_lines = 3  (default)");
        press(&mut app, KeyCode::Enter);
        assert!(app.input_open());
        replace_text(&mut app, "2000");
        press(&mut app, KeyCode::Enter);
        assert!(!app.input_open());
        ctrl(&mut app, 's');
        assert_shows(&app, "max_tokens = 2000");
        assert!(!shows(&app, "max_tokens = 2000  (default)"));
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text("# Sections that are too long or too short.\n[rules.section-size]\n# Most estimated tokens allowed in a section body.\nmax_tokens = 2000\n").as_str())
        );
    }

    #[test]
    fn ac_9_fr_21_invalid_value_keeps_the_input_open() {
        let tmp = Tmp::new("ac_9");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        press(&mut app, KeyCode::Enter);
        // Checked before the input opens: the centered popup (FR-49) covers the option row.
        assert_shows(&app, "max_tokens = 1000  (default)");
        press(&mut app, KeyCode::Enter);
        replace_text(&mut app, "abc");
        press(&mut app, KeyCode::Enter);
        let status = status(&app);
        assert!(
            status.contains("invalid value for max_tokens: expected integer"),
            "{status}"
        );
        assert!(app.input_open());
        press(&mut app, KeyCode::Esc);
        assert_shows(&app, "max_tokens = 1000  (default)");
    }

    #[test]
    fn fr_21_names_the_expected_type() {
        let tmp = Tmp::new("fr_21");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        // frontmatter has the option `required_keys` (array of strings).
        select_rule(&mut app, "frontmatter");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "required_keys = []  (default)");
        press(&mut app, KeyCode::Enter);
        replace_text(&mut app, "5");
        press(&mut app, KeyCode::Enter);
        let status = status(&app);
        assert!(
            status.contains("invalid value for required_keys: expected array of strings"),
            "{status}"
        );
        assert!(app.input_open());
    }

    #[test]
    fn fr_13_esc_closes_the_option_input_without_change() {
        let tmp = Tmp::new("fr_13");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter);
        replace_text(&mut app, "2000");
        press(&mut app, KeyCode::Esc);
        assert!(!app.input_open());
        assert_shows(&app, "max_tokens = 1000  (default)");
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn fr_19_down_selects_the_next_option() {
        let tmp = Tmp::new("fr_19_down");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        replace_text(&mut app, "5");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "min_lines = 5");
        assert!(!shows(&app, "min_lines = 5  (default)"));
        assert_shows(&app, "max_tokens = 1000  (default)");
    }

    #[test]
    fn fr_19_esc_moves_back_to_the_rule_list() {
        let tmp = Tmp::new("fr_19_esc");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "[ ] section-size  default");
    }

    #[test]
    fn ac_10_fr_19_fr_34_fr_71_reset_removes_the_key_and_the_empty_table() {
        let tmp = Tmp::new("ac_10");
        tmp.write(
            ".md-lint.toml",
            "[rules.section-size]\nmax_tokens = 2000\n[rules.markup-noise]\nmax_blank_lines = 1 # keep\n",
        );
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "max_tokens = 2000");
        assert!(!shows(&app, "max_tokens = 2000  (default)"));
        ch(&mut app, 'x');
        assert_shows(&app, "max_tokens = 1000  (default)");
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text("[rules.markup-noise]\nmax_blank_lines = 1 # keep\n").as_str())
        );
    }

    #[test]
    fn fr_34_fr_71_save_keeps_comments_and_untouched_keys() {
        let tmp = Tmp::new("fr_34");
        let config = "# top\n[rules.markup-noise]\nmax_blank_lines = 1 # keep\n\n[rules.section-size]\nmin_lines = 4\nmax_tokens = 2000\n";
        tmp.write(".md-lint.toml", config);
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        // Toggle twice: the edited setting is back at its default, so nothing is added.
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(config).as_str())
        );
    }

    #[test]
    fn ac_11_fr_18_rule_without_options() {
        let tmp = Tmp::new("ac_11");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        // acronym-definition, the first rule, has no options (acronym-definition FR-6).
        assert_shows(&app, "No options.");
        // The second rule, code-table-integrity, has options.
        press(&mut app, KeyCode::Down);
        assert!(!shows(&app, "No options."));
        press(&mut app, KeyCode::Up);
        select_rule(&mut app, "heading-hierarchy");
        assert_shows(&app, "No options.");
    }

    // --- Spec gfm-lint: the rule in the Config tab (gfm-lint FR-7) ---

    /// The body of the configuration saved by gfm-lint AC-16.
    const GFM_LINT_DISABLED: &str = "# GitHub Flavored Markdown mistakes: task list markers, strikethrough, bare URLs, filtered HTML tags and table delimiter rows.\n[rules.gfm-lint]\n# Whether the rule runs (true or false).\nenabled = false\n";

    /// Sends `3` and then `Down` six times (gfm-lint AC-15, AC-16).
    fn gfm_lint_row(app: &mut App) {
        ch(app, '3');
        (0..6).for_each(|_| press(app, KeyCode::Down));
    }

    #[test]
    fn gfm_lint_ac_15_fr_7_rule_row_without_options_and_toggle() {
        let tmp = Tmp::new("gfm_lint_ac_15");
        let mut app = tmp.app(&[]);
        gfm_lint_row(&mut app);
        assert_shows(&app, "[x] gfm-lint  default");
        assert_shows(&app, "No options.");
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "[ ] gfm-lint  default");
    }

    #[test]
    fn gfm_lint_ac_16_fr_7_save_writes_the_disabled_rule() {
        let tmp = Tmp::new("gfm_lint_ac_16");
        let mut app = tmp.empty_app(&[]);
        gfm_lint_row(&mut app);
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(GFM_LINT_DISABLED).as_str())
        );
    }

    // --- Dictionary tab (FR-22 to FR-26) ---

    #[test]
    fn ac_12_fr_22_fr_23_fr_32_fr_70_add_a_term_and_save() {
        let tmp = Tmp::new("ac_12");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        assert_shows(&app, DICT_TITLE);
        assert_shows(&app, "No terms.");
        ch(&mut app, 'a');
        assert_shows(&app, "Preferred: ");
        type_text(&mut app, "サーバー");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "Variants (comma-separated): ");
        type_text(&mut app, "サーバ, server");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "サーバー <- サーバ, server");
        assert!(!shows(&app, "No terms."));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(
                config_text(
                    "[[terms]]\npreferred = \"サーバー\"\nvariants = [\"サーバ\", \"server\"]\n"
                )
                .as_str()
            )
        );
        assert_eq!(tmp.read("md-lint.dict.toml"), None);
        let status = status(&app);
        assert!(status.contains("saved .md-lint.toml"), "{status}");
        assert!(!status.contains(','), "{status}");
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn ac_13_fr_26_duplicate_term_is_refused() {
        let tmp = Tmp::new("ac_13");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        add_server_term(&mut app);
        ctrl(&mut app, 's');
        ch(&mut app, 'a');
        type_text(&mut app, "サーバ");
        press(&mut app, KeyCode::Enter);
        assert!(
            status(&app).contains("duplicate term 'サーバ'"),
            "{}",
            status(&app)
        );
        assert!(app.input_open());
        assert_shows(&app, "Preferred: ");
        assert!(!shows(&app, "Variants (comma-separated): "));
    }

    #[test]
    fn fr_26_empty_preferred_term_is_refused() {
        let tmp = Tmp::new("fr_26_empty");
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'a');
        press(&mut app, KeyCode::Enter);
        let status = status(&app);
        assert!(
            status.contains("preferred term cannot be empty"),
            "{status}"
        );
        assert!(app.input_open());
        assert_shows(&app, "Preferred: ");
    }

    #[test]
    fn fr_26_duplicate_variant_is_refused() {
        let tmp = Tmp::new("fr_26_variant");
        tmp.write(".md-lint.toml", DICT_A);
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'a');
        type_text(&mut app, "B");
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, "b, a");
        press(&mut app, KeyCode::Enter);
        assert!(
            status(&app).contains("duplicate term 'a'"),
            "{}",
            status(&app)
        );
        assert!(app.input_open());
        assert_shows(&app, "Variants (comma-separated): ");
    }

    #[test]
    fn fr_23_variants_are_split_trimmed_and_empty_parts_dropped() {
        let tmp = Tmp::new("fr_23");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'a');
        type_text(&mut app, "X");
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, " a ,, b、 、c,");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "X <- a, b, c");
        assert!(!app.input_open());
    }

    #[test]
    fn ac_14_fr_24_fr_25_edit_and_delete_a_term() {
        let tmp = Tmp::new("ac_14");
        tmp.write(".md-lint.toml", DICT_A);
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        assert_shows(&app, "A <- a");
        ch(&mut app, 'e');
        press(&mut app, KeyCode::Enter);
        replace_text(&mut app, "a、ａ");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "A <- a, ａ");
        ch(&mut app, 'd');
        assert_shows(&app, "Delete term 'A'? (y/n)");
        ch(&mut app, 'y');
        assert_shows(&app, "No terms.");
        assert!(!shows(&app, "A <- "));
    }

    #[test]
    fn fr_25_n_and_esc_keep_the_term() {
        let tmp = Tmp::new("fr_25");
        tmp.write(".md-lint.toml", DICT_A);
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        for key in [KeyCode::Char('n'), KeyCode::Esc] {
            ch(&mut app, 'd');
            assert_shows(&app, "Delete term 'A'? (y/n)");
            press(&mut app, key);
            assert!(!shows(&app, "Delete term 'A'? (y/n)"));
            assert_shows(&app, "A <- a");
        }
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    // --- Lint tab (FR-27 to FR-31) ---

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_15_fr_28_fr_29_run_lists_findings_and_summary() {
        let tmp = Tmp::new("ac_15");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.target_app(&["a.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        // The result is only picked up by `poll`, so the run is still "running" here.
        assert_shows(&app, "Linting...");
        finish_run(&mut app);
        assert_shows(&app, A_FINDING);
        let lines = screen(&app);
        let summary = lines.iter().find(|line| line.contains(" errors, "));
        let summary = summary.unwrap_or_else(|| panic!("no summary:\n{}", lines.join("\n")));
        assert!(summary.ends_with("in 1 files"), "{summary}");
        assert!(summary.contains("1 errors, "), "{summary}");
        assert!(!shows(&app, "No findings."));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fr_28_keys_keep_working_while_linting() {
        let tmp = Tmp::new("fr_28");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.target_app(&["a.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        ch(&mut app, '2');
        assert_shows(&app, DICT_TITLE);
        ch(&mut app, '1');
        finish_run(&mut app);
        assert_shows(&app, A_FINDING);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_16_fr_28_run_uses_unsaved_settings() {
        let tmp = Tmp::new("ac_16");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.app(&["a.md"]);
        ch(&mut app, '3');
        select_rule(&mut app, "heading-hierarchy");
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        // Without `.md-lint.toml` there is no `target`, so the run lints no file (contract
        // C-39); AC-16 does not state the summary.
        assert_shows(&app, "in 0 files");
        assert!(!shows(&app, "[heading-hierarchy]"));
        assert_eq!(tmp.read(".md-lint.toml"), None);
        assert!(!tmp.0.join(".md-lint.toml").exists());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fr_28_run_uses_the_unsaved_dictionary() {
        let tmp = Tmp::new("fr_28_dict");
        tmp.write("a.md", "# A\n\nサーバ\n");
        let mut app = tmp.target_app(&["a.md"]);
        ch(&mut app, '2');
        add_server_term(&mut app);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert_shows(
            &app,
            "a.md:3:1: warning: 'サーバ' should be 'サーバー' [word-lint]",
        );
        assert_eq!(tmp.read(".md-lint.toml").as_deref(), Some(TARGET_ALL));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fr_28_run_uses_the_unsaved_acronyms() {
        let tmp = Tmp::new("fr_28_acronyms");
        tmp.write("a.md", "# A\n\nRAGを使う。\n");
        let mut app = tmp.target_app(&["a.md"]);
        let finding = "a.md:3:1: warning: acronym 'RAG' is not defined at first use";
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert_shows(&app, finding);
        ch(&mut app, '2');
        ch(&mut app, 'l');
        add_acronym(&mut app, "RAG", "x");
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert_shows(&app, "in 1 files");
        assert!(!shows(&app, finding));
        assert_eq!(tmp.read(".md-lint.toml").as_deref(), Some(TARGET_ALL));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fr_29_run_without_findings() {
        let tmp = Tmp::new("fr_29");
        // The default target `.` holds no Markdown file.
        let mut app = tmp.app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        let lines = screen(&app);
        let none = lines.iter().position(|line| line.contains("No findings."));
        let summary = lines
            .iter()
            .position(|line| line.contains("0 errors, 0 warnings in 0 files"));
        assert!(none.is_some() && summary.is_some(), "{}", lines.join("\n"));
        assert!(none < summary, "{}", lines.join("\n"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_17_fr_30_runtime_error_in_the_status_line() {
        let tmp = Tmp::new("ac_17");
        let mut app = tmp.app(&["nope.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        let status = status(&app);
        assert!(
            status.contains("md-lint: nope.md: No such file or directory"),
            "{status}"
        );
    }

    /// Names of the TODO files `todo-<time>.md` (todo-output FR-1) in `tmp`, sorted.
    fn todo_files(tmp: &Tmp) -> Vec<String> {
        let pattern = regex::Regex::new(r"^todo-\d{8}T\d{6}\.md$").unwrap();
        let mut names: Vec<String> = std::fs::read_dir(&tmp.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| pattern.is_match(name))
            .collect();
        names.sort();
        names
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_18_fr_31_t_writes_todo_time_md() {
        let tmp = Tmp::new("ac_18");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.target_app(&["a.md"]);
        ch(&mut app, '1');
        ch(&mut app, 't');
        assert!(
            status(&app).contains("no lint results yet"),
            "{}",
            status(&app)
        );
        assert_eq!(todo_files(&tmp), Vec::<String>::new());
        ch(&mut app, 'r');
        finish_run(&mut app);
        ch(&mut app, 't');
        let names = todo_files(&tmp);
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(!tmp.0.join("todo.md").exists());
        assert_status(&app, &format!("wrote {}", names[0]));
        // What `md-lint --todo a.md` writes in that directory: the run with AC-15's
        // configuration, linted by absolute path here and shown relative to the directory.
        let path = tmp.0.join("a.md").to_string_lossy().into_owned();
        let settings = Settings {
            config: Config::parse(TARGET_ALL).unwrap(),
            ..Settings::default()
        };
        let outcome = runner::lint(&[path], Arc::new(settings)).await;
        let expected = todo::render(&outcome.findings).replace(
            &format!("{}{}", tmp.0.display(), std::path::MAIN_SEPARATOR),
            "",
        );
        assert!(
            expected.contains(&format!("- [ ] {A_FINDING}\n")),
            "{expected}"
        );
        assert_eq!(tmp.read(&names[0]), Some(expected));
    }

    // --- Saving (FR-32 to FR-35) ---

    #[test]
    fn ac_20_fr_35_save_failure_keeps_changes_unsaved() {
        let tmp = Tmp::new("ac_20");
        // Ambiguity: AC-20 needs the TUI to start although `.md-lint.toml` cannot be read
        // as a file; taken literally, a directory there does not stop the start.
        std::fs::create_dir(tmp.0.join(".md-lint.toml")).unwrap();
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let status = status(&app);
        assert!(
            status.starts_with("cannot save .md-lint.toml: "),
            "{status}"
        );
        assert!(unsaved(&app), "{}", tab_bar(&app));
        assert!(app.is_running());
    }

    #[test]
    fn fr_32_save_keeps_the_terms_of_the_config() {
        let tmp = Tmp::new("fr_32");
        tmp.write(".md-lint.toml", DICT_A);
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let status = status(&app);
        assert!(status.contains("saved .md-lint.toml"), "{status}");
        assert!(!status.contains(','), "{status}");
        let config = tmp.config(".md-lint.toml");
        assert!(!config.rules["acronym-definition"].enabled);
        assert_eq!(config.terms, Config::parse(DICT_A).unwrap().terms);
        assert_eq!(tmp.read("md-lint.dict.toml"), None);
    }

    // --- Vim keys, commands and look (FR-36 to FR-53) ---

    /// The rendered 80x24 buffer, one row of cells per screen line.
    fn rows(app: &App) -> Vec<Vec<ratatui::buffer::Cell>> {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let buffer = terminal.backend().buffer();
        buffer.content.chunks(80).map(<[_]>::to_vec).collect()
    }

    /// The start column of `text` in a row of cells, one character per cell (ASCII text).
    fn find_cells(row: &[ratatui::buffer::Cell], text: &str) -> Option<usize> {
        let chars: Vec<String> = text.chars().map(String::from).collect();
        (0..=row.len().saturating_sub(chars.len())).find(|&x| {
            chars
                .iter()
                .enumerate()
                .all(|(i, c)| row[x + i].symbol() == c)
        })
    }

    /// The cells of `text` on the first screen line that contains both `line` and `text`.
    #[track_caller]
    fn cells_of(app: &App, line: &str, text: &str) -> Vec<ratatui::buffer::Cell> {
        let lines = screen(app);
        for (y, row) in rows(app).iter().enumerate() {
            if !lines[y].contains(line) {
                continue;
            }
            if let Some(x) = find_cells(row, text) {
                return row[x..x + text.chars().count()].to_vec();
            }
        }
        panic!("no line with {line:?} and {text:?}:\n{}", lines.join("\n"));
    }

    /// Asserts that every cell of `text` on the line with `line` has foreground `color`.
    #[track_caller]
    fn assert_fg(app: &App, line: &str, text: &str, color: Color) {
        let cells = cells_of(app, line, text);
        assert!(
            cells.iter().all(|cell| cell.fg == color),
            "{text:?} on {line:?} is not {color:?}: {:?}",
            cells.iter().map(|cell| cell.fg).collect::<Vec<_>>()
        );
    }

    /// The color of the border cell just before the box title `title` (FR-45).
    #[track_caller]
    fn border_fg(app: &App, title: &str) -> Color {
        for row in rows(app).iter().skip(1) {
            let border = |&x: &usize| x > 0 && "┌╭┏╔─━═".contains(row[x - 1].symbol());
            if let Some(x) = find_cells(row, title).filter(border) {
                return row[x - 1].fg;
            }
        }
        panic!("no box titled {title:?}:\n{}", screen(app).join("\n"));
    }

    /// The second-to-last screen line: the key-hint line (FR-9, FR-46).
    fn hint_line(app: &App) -> String {
        let mut lines = screen(app);
        lines.pop();
        lines.pop().unwrap()
    }

    /// The lines below the tab bar that hold a reversed cell: the selected rows (FR-47).
    fn selected_rows(app: &App) -> Vec<String> {
        let lines = screen(app);
        let reversed = |row: &Vec<ratatui::buffer::Cell>| {
            row.iter()
                .any(|cell| cell.modifier.contains(Modifier::REVERSED))
        };
        let rows = rows(app);
        (1..rows.len())
            .filter(|&y| reversed(&rows[y]))
            .map(|y| lines[y].clone())
            .collect()
    }

    /// Asserts that exactly one row is selected and that it contains `text`.
    #[track_caller]
    fn assert_selected(app: &App, text: &str) {
        let selected = selected_rows(app);
        assert!(
            selected.len() == 1 && selected[0].contains(text),
            "selected rows {selected:?}, expected one with {text:?}"
        );
    }

    /// Types `:<command>` and `Enter` (FR-41).
    fn command(app: &mut App, text: &str) {
        ch(app, ':');
        type_text(app, text);
        press(app, KeyCode::Enter);
    }

    #[test]
    fn ac_23_fr_36_fr_37_fr_38_vim_moves_in_the_rule_list() {
        let tmp = Tmp::new("ac_23");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        ch(&mut app, 'j');
        assert_selected(&app, "[x] code-table-integrity  default");
        ch(&mut app, 'k');
        assert_selected(&app, "[x] acronym-definition  default");
        ch(&mut app, 'G');
        assert_selected(&app, "[x] word-lint  default");
        ch(&mut app, 'g');
        assert_selected(&app, "[x] acronym-definition  default");
        ctrl(&mut app, 'd');
        assert_selected(&app, "[x] markup-noise  default");
        ctrl(&mut app, 'u');
        assert_selected(&app, "[x] acronym-definition  default");
    }

    #[test]
    fn fr_37_home_and_end_select_the_first_and_last_rule() {
        let tmp = Tmp::new("fr_37");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::End);
        assert_selected(&app, "[x] word-lint  default");
        press(&mut app, KeyCode::Home);
        assert_selected(&app, "[x] acronym-definition  default");
    }

    #[test]
    fn fr_38_ctrl_d_and_ctrl_u_stop_at_the_ends() {
        let tmp = Tmp::new("fr_38");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        ctrl(&mut app, 'd');
        ctrl(&mut app, 'd');
        assert_selected(&app, "[x] word-lint  default");
        ctrl(&mut app, 'u');
        ctrl(&mut app, 'u');
        assert_selected(&app, "[x] acronym-definition  default");
    }

    #[test]
    fn ac_24_fr_39_fr_40_fr_45_h_l_i_and_focused_border() {
        let tmp = Tmp::new("ac_24");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        ch(&mut app, 'l');
        assert_eq!(border_fg(&app, "Options: section-size"), Color::Cyan);
        assert_ne!(border_fg(&app, "Rules"), Color::Cyan);
        ch(&mut app, 'i');
        assert_shows(&app, "Input");
        assert_shows(&app, "max_tokens = 1000_");
        press(&mut app, KeyCode::Esc);
        ch(&mut app, 'h');
        assert_eq!(border_fg(&app, "Rules"), Color::Cyan);
        assert_ne!(border_fg(&app, "Options: section-size"), Color::Cyan);
    }

    #[test]
    fn ac_25_fr_41_fr_42_fr_70_w_saves_and_q_quits() {
        let tmp = Tmp::new("ac_25");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, ':');
        type_text(&mut app, "w");
        assert!(hint_line(&app).contains(":w_"), "{}", hint_line(&app));
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(ACRONYM_DISABLED).as_str())
        );
        assert!(
            status(&app).contains("saved .md-lint.toml"),
            "{}",
            status(&app)
        );
        assert!(app.is_running());
        command(&mut app, "q");
        assert!(!app.is_running());
    }

    #[test]
    fn fr_41_esc_closes_the_command_input_without_running_it() {
        let tmp = Tmp::new("fr_41");
        let mut app = tmp.app(&[]);
        ch(&mut app, ':');
        type_text(&mut app, "q");
        press(&mut app, KeyCode::Esc);
        assert!(app.is_running());
        assert!(!hint_line(&app).contains(":q_"), "{}", hint_line(&app));
    }

    #[test]
    fn ac_26_fr_42_fr_43_q_refuses_unsaved_and_q_bang_quits() {
        let tmp = Tmp::new("ac_26");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        command(&mut app, "q");
        assert!(
            status(&app).contains("unsaved changes (add ! to override)"),
            "{}",
            status(&app)
        );
        assert!(app.is_running());
        command(&mut app, "q!");
        assert!(!app.is_running());
        assert!(!tmp.0.join(".md-lint.toml").exists());
    }

    #[test]
    fn ac_27_fr_42_fr_70_wq_saves_and_quits() {
        let tmp = Tmp::new("ac_27");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        command(&mut app, "wq");
        assert!(!app.is_running());
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(ACRONYM_DISABLED).as_str())
        );
    }

    #[test]
    fn ac_27_fr_42_wq_stays_when_the_save_fails() {
        let tmp = Tmp::new("ac_27_fail");
        std::fs::create_dir(tmp.0.join(".md-lint.toml")).unwrap();
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        command(&mut app, "wq");
        assert!(app.is_running());
        let status = status(&app);
        assert!(
            status.starts_with("cannot save .md-lint.toml: "),
            "{status}"
        );
    }

    #[test]
    fn fr_42_x_saves_and_quits() {
        let tmp = Tmp::new("fr_42_x");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        command(&mut app, "x");
        assert!(!app.is_running());
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(ACRONYM_DISABLED).as_str())
        );
    }

    #[test]
    fn ac_28_fr_44_unknown_command() {
        let tmp = Tmp::new("ac_28");
        let mut app = tmp.app(&[]);
        command(&mut app, "foo");
        assert!(
            status(&app).contains("not a command: foo"),
            "{}",
            status(&app)
        );
        assert!(!app.input_open());
        assert!(!hint_line(&app).contains(":foo"), "{}", hint_line(&app));
        assert!(app.is_running());
    }

    #[test]
    fn ac_29_fr_46_key_hint_line() {
        let tmp = Tmp::new("ac_29");
        let mut app = tmp.app(&[]);
        let hint = |app: &App, text: &str| {
            assert!(hint_line(app).contains(text), "{:?}", hint_line(app));
        };
        hint(&app, LINT_HINT);
        ch(&mut app, '3');
        hint(
            &app,
            "j/k move  Space toggle  s severity  l/Enter options  ? help  q quit",
        );
        ch(&mut app, '2');
        hint(
            &app,
            "j/k move  h/l box  a add  e edit  d delete  p presets  ? help  q quit",
        );
        ch(&mut app, '2');
        ch(&mut app, 'a');
        hint(&app, "Enter apply  Esc cancel");
    }

    #[test]
    fn fr_46_key_hint_line_in_the_right_pane() {
        let tmp = Tmp::new("fr_46");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        press(&mut app, KeyCode::Enter);
        let hint = hint_line(&app);
        assert!(
            hint.contains("j/k move  i/Enter edit  x reset  h/Esc back  ? help"),
            "{hint:?}"
        );
    }

    #[test]
    fn ac_30_fr_47_fr_9_colors_of_the_rule_list_and_tab_bar() {
        let tmp = Tmp::new("ac_30");
        tmp.write(
            ".md-lint.toml",
            "[rules.code-table-integrity]\nenabled = false\nseverity = \"warning\"\n[rules.acronym-definition]\nseverity = \"error\"\n",
        );
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        assert_fg(&app, "acronym-definition", "[x]", Color::Green);
        assert_fg(&app, "acronym-definition", "error", Color::Red);
        assert_fg(&app, "code-table-integrity", "[ ]", Color::DarkGray);
        assert_fg(&app, "code-table-integrity", "warning", Color::Yellow);
        let tab = cells_of(&app, "[3] Config", "[3] Config");
        let bold_reversed = Modifier::BOLD | Modifier::REVERSED;
        assert!(
            tab.iter().all(|cell| cell.modifier.contains(bold_reversed)),
            "{:?}",
            tab.iter().map(|cell| cell.modifier).collect::<Vec<_>>()
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_31_fr_48_fr_53_finding_colors_and_bar_chart() {
        let tmp = Tmp::new("ac_31");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.target_app(&["a.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert_fg(&app, A_FINDING, A_FINDING, Color::Red);
        let lines = screen(&app);
        let chart = lines
            .iter()
            .position(|line| line.contains("Findings per rule"))
            .unwrap_or_else(|| panic!("no chart:\n{}", lines.join("\n")));
        assert!(
            lines[chart + 1..]
                .iter()
                .any(|line| line.contains("heading-hierarchy") && line.contains('1')),
            "{}",
            lines.join("\n")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_31_fr_53_no_chart_without_findings() {
        let tmp = Tmp::new("ac_31_none");
        tmp.write("b.md", "Text.\n");
        let mut app = tmp.target_app(&["b.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert_shows(&app, "No findings.");
        assert!(!shows(&app, "Findings per rule"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fr_48_summary_line_is_bold() {
        let tmp = Tmp::new("fr_48");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.target_app(&["a.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        let summary = "1 errors, 1 warnings in 1 files";
        let cells = cells_of(&app, summary, summary);
        assert!(
            cells
                .iter()
                .all(|cell| cell.modifier.contains(Modifier::BOLD))
        );
    }

    #[test]
    fn ac_32_fr_49_fr_50_input_and_prompt_popups() {
        let tmp = Tmp::new("ac_32");
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'a');
        assert_shows(&app, "Input");
        let lines = screen(&app);
        let line = lines.iter().find(|line| line.contains("Preferred: _"));
        let line = line.unwrap_or_else(|| panic!("no input:\n{}", lines.join("\n")));
        assert!(!line.starts_with("Preferred: _"), "{line:?}");
        press(&mut app, KeyCode::Esc);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, 'q');
        assert_shows(&app, "Confirm");
        assert_shows(&app, QUIT_PROMPT);
    }

    #[test]
    fn ac_33_fr_51_fr_52_help_popup() {
        let tmp = Tmp::new("ac_33");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        ch(&mut app, '?');
        assert_shows(&app, "Keys");
        assert_shows(&app, ":w :q :wq :q!    save/quit");
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "Keys");
        // The popup may cover the rule list, so the ignored `Space` is checked by the
        // missing unsaved mark here and by the rule line after the popup closes.
        assert!(!unsaved(&app), "{}", tab_bar(&app));
        press(&mut app, KeyCode::Esc);
        assert!(!shows(&app, "this help"));
        assert_shows(&app, "[x] acronym-definition  default");
        assert!(app.is_running());
    }

    #[test]
    fn fr_52_q_and_question_mark_close_the_help_popup() {
        let tmp = Tmp::new("fr_52");
        let mut app = tmp.app(&[]);
        ch(&mut app, '?');
        ch(&mut app, 'q');
        assert!(app.is_running());
        assert!(!shows(&app, "this help"));
        ch(&mut app, '?');
        ch(&mut app, '?');
        assert!(!shows(&app, "this help"));
    }

    // --- Acronyms (FR-6, FR-22, FR-36, FR-46, FR-51, FR-54 to FR-60) ---

    const DICT_TERM_AND_RAG: &str = "[[terms]]\npreferred = \"A\"\nvariants = [\"a\"]\n\n[[acronyms]]\nname = \"RAG\"\nexpansion = \"x\"\n";

    /// Adds the acronym `name` with `expansion` in the focused acronyms box (FR-56).
    fn add_acronym(app: &mut App, name: &str, expansion: &str) {
        ch(app, 'a');
        type_text(app, name);
        press(app, KeyCode::Enter);
        type_text(app, expansion);
        press(app, KeyCode::Enter);
    }

    #[track_caller]
    fn assert_status(app: &App, text: &str) {
        let status = status(app);
        assert!(status.contains(text), "status {status:?} lacks {text:?}");
    }

    /// AC-34: from an empty `.md-lint.toml`, opens the acronyms box, adds `RAG` and saves.
    fn ac_34_steps(tmp: &Tmp) -> App {
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        assert_shows(&app, "Acronyms");
        assert_shows(&app, "No acronyms.");
        assert_shows(&app, "No terms.");
        ch(&mut app, 'l');
        assert_eq!(border_fg(&app, "Acronyms"), Color::Cyan);
        assert_ne!(border_fg(&app, DICT_TITLE), Color::Cyan);
        add_acronym(&mut app, "RAG", "Retrieval-Augmented Generation");
        assert_shows(&app, "RAG  Retrieval-Augmented Generation");
        assert!(!shows(&app, "No acronyms."));
        ctrl(&mut app, 's');
        app
    }

    #[test]
    fn ac_34_fr_54_fr_55_fr_56_fr_60_fr_70_add_an_acronym_and_save() {
        let tmp = Tmp::new("ac_34");
        let app = ac_34_steps(&tmp);
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(
                config_text(
                    "[[acronyms]]\nname = \"RAG\"\nexpansion = \"Retrieval-Augmented Generation\"\n"
                )
                .as_str()
            )
        );
        assert_eq!(tmp.read("md-lint.dict.toml"), None);
        assert_status(&app, "saved .md-lint.toml");
        assert!(!status(&app).contains(','), "{}", status(&app));
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn ac_35_fr_59_invalid_duplicate_and_empty_acronym_inputs_are_refused() {
        let tmp = Tmp::new("ac_35");
        let mut app = ac_34_steps(&tmp);
        ch(&mut app, 'a');
        type_text(&mut app, "Rag");
        press(&mut app, KeyCode::Enter);
        assert_status(&app, "invalid acronym 'Rag'");
        assert!(app.input_open());
        assert_shows(&app, "Acronym: ");
        replace_text(&mut app, "RAG");
        press(&mut app, KeyCode::Enter);
        assert_status(&app, "duplicate acronym 'RAG'");
        assert!(app.input_open());
        assert_shows(&app, "Acronym: ");
        replace_text(&mut app, "AST");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "Expansion: ");
        ch(&mut app, ' ');
        press(&mut app, KeyCode::Enter);
        assert_status(&app, "empty expansion for 'AST'");
        assert!(app.input_open());
        assert_shows(&app, "Expansion: ");
        assert!(!shows(&app, "AST  "));
    }

    #[test]
    fn ac_36_fr_55_fr_57_fr_58_edit_and_delete_an_acronym() {
        let tmp = Tmp::new("ac_36");
        tmp.write(".md-lint.toml", DICT_TERM_AND_RAG);
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'l');
        ch(&mut app, 'e');
        assert_shows(&app, "Acronym: RAG");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "Expansion: x");
        replace_text(&mut app, "検索拡張生成");
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "RAG  検索拡張生成");
        assert_shows(&app, "A <- a");
        ch(&mut app, 'd');
        assert_shows(&app, "Delete acronym 'RAG'? (y/n)");
        ch(&mut app, 'y');
        assert_shows(&app, "No acronyms.");
        assert_shows(&app, "A <- a");
        ch(&mut app, 'h');
        ch(&mut app, 'd');
        assert_shows(&app, "Delete term 'A'? (y/n)");
    }

    #[test]
    fn fr_55_terms_box_is_focused_first_and_arrows_switch_boxes() {
        let tmp = Tmp::new("fr_55");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        assert_eq!(border_fg(&app, DICT_TITLE), Color::Cyan);
        assert_ne!(border_fg(&app, "Acronyms"), Color::Cyan);
        press(&mut app, KeyCode::Right);
        assert_eq!(border_fg(&app, "Acronyms"), Color::Cyan);
        press(&mut app, KeyCode::Left);
        assert_eq!(border_fg(&app, DICT_TITLE), Color::Cyan);
        // `a` in the terms box still adds a term (FR-23).
        ch(&mut app, 'a');
        assert_shows(&app, "Preferred: ");
    }

    #[test]
    fn fr_55_fr_36_up_down_and_j_k_select_an_acronym() {
        let tmp = Tmp::new("fr_55_select");
        tmp.write(
            ".md-lint.toml",
            "[[acronyms]]\nname = \"RAG\"\nexpansion = \"x\"\n\n[[acronyms]]\nname = \"AST\"\nexpansion = \"y\"\n",
        );
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'l');
        assert_selected(&app, "RAG  x");
        ch(&mut app, 'j');
        assert_selected(&app, "AST  y");
        ch(&mut app, 'k');
        assert_selected(&app, "RAG  x");
        press(&mut app, KeyCode::Down);
        ch(&mut app, 'd');
        assert_shows(&app, "Delete acronym 'AST'? (y/n)");
    }

    #[test]
    fn fr_56_acronym_and_expansion_are_trimmed() {
        let tmp = Tmp::new("fr_56");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'l');
        add_acronym(&mut app, " AST ", "  abstract syntax tree ");
        assert!(!app.input_open());
        assert_shows(&app, "AST  abstract syntax tree");
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(
                config_text("[[acronyms]]\nname = \"AST\"\nexpansion = \"abstract syntax tree\"\n")
                    .as_str()
            )
        );
    }

    #[test]
    fn fr_57_editing_an_acronym_may_keep_its_name() {
        let tmp = Tmp::new("fr_57");
        tmp.write(".md-lint.toml", DICT_TERM_AND_RAG);
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'l');
        ch(&mut app, 'e');
        press(&mut app, KeyCode::Enter);
        assert!(
            !status(&app).contains("duplicate acronym"),
            "{}",
            status(&app)
        );
        assert_shows(&app, "Expansion: ");
    }

    #[test]
    fn fr_58_n_and_esc_keep_the_acronym() {
        let tmp = Tmp::new("fr_58");
        tmp.write(".md-lint.toml", DICT_TERM_AND_RAG);
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'l');
        for key in [KeyCode::Char('n'), KeyCode::Esc] {
            ch(&mut app, 'd');
            assert_shows(&app, "Delete acronym 'RAG'? (y/n)");
            press(&mut app, key);
            assert!(!shows(&app, "Delete acronym 'RAG'? (y/n)"));
            assert_shows(&app, "RAG  x");
        }
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn fr_60_acronyms_are_saved_after_the_terms() {
        let tmp = Tmp::new("fr_60");
        tmp.write(".md-lint.toml", DICT_A);
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'l');
        add_acronym(&mut app, "RAG", "x");
        ch(&mut app, 'h');
        ch(&mut app, 'a');
        type_text(&mut app, "B");
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, "b");
        press(&mut app, KeyCode::Enter);
        ctrl(&mut app, 's');
        let saved = tmp.read(".md-lint.toml").unwrap();
        let last_term = saved
            .rfind("[[terms]]")
            .unwrap_or_else(|| panic!("{saved}"));
        let first_acronym = saved
            .find("\n[[acronyms]]")
            .unwrap_or_else(|| panic!("{saved}"));
        assert!(last_term < first_acronym, "{saved}");
        assert!(saved.starts_with(&config_text(DICT_A)), "{saved}");
        let config = tmp.config(".md-lint.toml");
        assert_eq!(
            config
                .terms
                .iter()
                .map(|t| t.preferred.as_str())
                .collect::<Vec<_>>(),
            ["A", "B"]
        );
        assert_eq!(
            config.acronyms,
            [Acronym {
                name: "RAG".to_string(),
                expansion: "x".to_string()
            }]
        );
    }

    #[test]
    fn fr_6_invalid_acronym_is_an_error() {
        let tmp = Tmp::new("fr_6_acronym");
        tmp.write(
            ".md-lint.toml",
            "[[acronyms]]\nname = \"RAG\"\nexpansion = \"\"\n",
        );
        let error = App::new(None, &tmp.0, Vec::new()).err();
        assert_eq!(
            error.as_deref(),
            Some(".md-lint.toml: invalid config: empty expansion for 'RAG'")
        );
    }

    #[test]
    fn fr_51_help_popup_names_panes_and_entries() {
        let tmp = Tmp::new("fr_51_entries");
        let mut app = tmp.app(&[]);
        ch(&mut app, '?');
        assert_shows(&app, "h/l              leave/enter pane");
        assert_shows(&app, "a/e/d            add/edit/delete entry");
        assert_shows(&app, "p                add preset terms");
        assert_shows(&app, "f                select files");
        assert_shows(&app, "F                fix files");
        assert_shows(&app, "t                write TODO file");
        assert!(!shows(&app, "todo.md"), "{}", screen(&app).join("\n"));
    }

    // --- Help box (FR-61 to FR-65) ---

    /// The box whose top border starts with `┌<title>`: its top row and the columns of
    /// its left and right border.
    fn find_box(lines: &[Vec<char>], title: &str) -> Option<(usize, usize, usize)> {
        let title: Vec<char> = format!("┌{title}").chars().collect();
        lines.iter().enumerate().find_map(|(row, line)| {
            let left = line
                .windows(title.len())
                .position(|w| w == title.as_slice())?;
            let right = left + line[left..].iter().position(|c| *c == '┐')?;
            Some((row, left, right))
        })
    }

    fn screen_chars(app: &App) -> Vec<Vec<char>> {
        screen(app)
            .iter()
            .map(|line| line.chars().collect())
            .collect()
    }

    /// The bottom row of the box at `(row, left)`.
    fn box_bottom(lines: &[Vec<char>], row: usize, left: usize) -> usize {
        (row + 1..lines.len())
            .find(|r| lines[*r].get(left) == Some(&'└'))
            .unwrap_or_else(|| panic!("box at row {row} has no bottom"))
    }

    /// The rows inside the `Help` box, each trimmed, without empty rows.
    fn help_lines(app: &App) -> Vec<String> {
        let lines = screen_chars(app);
        let (row, left, right) = find_box(&lines, "Help")
            .unwrap_or_else(|| panic!("no Help box:\n{}", screen(app).join("\n")));
        let inside = |line: &Vec<char>| {
            let text: String = line.iter().take(right).skip(left + 1).collect();
            text.trim().to_string()
        };
        lines[row + 1..box_bottom(&lines, row, left)]
            .iter()
            .map(inside)
            .filter(|text| !text.is_empty())
            .collect()
    }

    /// The text inside the Help box, its lines trimmed and joined with single spaces (AC-37).
    fn help_text(app: &App) -> String {
        help_lines(app).join(" ")
    }

    #[test]
    fn ac_37_fr_61_fr_62_help_box_above_the_options_box() {
        let tmp = Tmp::new("ac_37");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        let lines = screen_chars(&app);
        let options = find_box(&lines, "Options: section-size");
        let help = find_box(&lines, "Help");
        let (Some((o_row, o_left, o_right)), Some((h_row, h_left, h_right))) = (options, help)
        else {
            panic!("boxes missing:\n{}", screen(&app).join("\n"));
        };
        // Row 0 is the tab bar, row 22 the key-hint line (FR-9).
        assert_eq!(h_row, 1, "Help box top border below the tab bar");
        assert_eq!(box_bottom(&lines, h_row, h_left), 9, "Help box is 9 rows");
        assert_eq!(o_row, 10, "Options box directly below the Help box");
        assert_eq!(
            box_bottom(&lines, o_row, o_left),
            21,
            "Options box bottom border above the key-hint line"
        );
        assert_eq!(
            (h_left, h_right),
            (o_left, o_right),
            "not in the same column"
        );
        assert!(o_left > 0, "Options box is not in the right column");
        assert_eq!(help_text(&app), "Sections that are too long or too short.");
    }

    #[test]
    fn fr_61_help_box_has_fixed_height_and_options_take_the_rest() {
        let tmp = Tmp::new("fr_61");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        for id in ["heading-hierarchy", "section-size", "markup-noise"] {
            press(&mut app, KeyCode::Home);
            select_rule(&mut app, id);
            let lines = screen_chars(&app);
            let (h_row, h_left, _) = find_box(&lines, "Help").unwrap();
            let (o_row, o_left, _) = find_box(&lines, &format!("Options: {id}")).unwrap();
            assert_eq!((h_row, box_bottom(&lines, h_row, h_left)), (1, 9), "{id}");
            // Rows 22 and 23 are the key-hint and status lines (FR-9).
            assert_eq!(
                (o_row, box_bottom(&lines, o_row, o_left)),
                (10, 21),
                "{id}: Options box takes the rest"
            );
        }
    }

    #[test]
    fn fr_61_help_text_wraps_at_word_boundaries() {
        let tmp = Tmp::new("fr_61_wrap");
        // The first rule, acronym-definition, has the longest rule description (FR-64).
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        let lines = help_lines(&app);
        assert!(lines.len() > 3, "{lines:?}");
        assert!(
            lines.iter().all(|line| line.chars().count() <= 36),
            "{lines:?}"
        );
        assert_eq!(
            lines.join(" "),
            "Acronyms such as RAG must be spelled out at first use. Known acronyms come \
             from a built-in list and the [[acronyms]] of the configuration."
        );
    }

    #[test]
    fn ac_38_fr_63_help_box_explains_the_selected_option() {
        let tmp = Tmp::new("ac_38");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        ch(&mut app, 'l');
        assert_eq!(
            help_text(&app),
            "Most estimated tokens allowed in a section body. Type: integer  Default: 1000 \
             Example: max_tokens = 2000"
        );
        assert_shows(&app, "Type: integer  Default: 1000");
        assert_shows(&app, "Example: max_tokens = 2000");
        ch(&mut app, 'j');
        assert_shows(&app, "Example: min_lines = 1");
        ch(&mut app, 'h');
        assert_eq!(help_text(&app), "Sections that are too long or too short.");
    }

    #[test]
    fn ac_39_fr_62_help_box_for_a_rule_without_options() {
        let tmp = Tmp::new("ac_39");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "heading-hierarchy");
        assert_shows(&app, "No options.");
        assert_eq!(
            help_text(&app),
            "Skipped heading levels, such as # followed by ###."
        );
    }

    #[test]
    fn ac_40_fr_63_help_box_for_a_float_option() {
        let tmp = Tmp::new("ac_40");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "duplicate-section");
        ch(&mut app, 'l');
        ch(&mut app, 'j');
        assert_shows(&app, "Type: float  Default: 0.9");
        assert_shows(&app, "Example: similarity = 0.8");
    }

    // --- Comments in saved files (FR-70 to FR-73) ---

    #[test]
    fn ac_47_fr_71_fr_73_fr_34_severity_key_gets_a_comment_and_loses_it_on_reset() {
        let tmp = Tmp::new("ac_47");
        let config = "# mine\n[rules.section-size]\nmax_tokens = 5 # keep\n";
        tmp.write(".md-lint.toml", config);
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "section-size");
        ch(&mut app, 's');
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(
                config_text(&format!(
                    "{config}# Severity of every finding of this rule (\"error\" or \"warning\").\nseverity = \"error\"\n"
                ))
                .as_str()
            )
        );
        ch(&mut app, 's');
        ch(&mut app, 's');
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(config).as_str())
        );
    }

    #[test]
    fn ac_48_fr_71_fr_72_new_table_after_an_existing_header() {
        let tmp = Tmp::new("ac_48");
        let config = config_text("[rules.markup-noise]\nmax_blank_lines = 1\n");
        tmp.write(".md-lint.toml", &config);
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml"),
            Some(format!("{config}\n{ACRONYM_DISABLED}"))
        );
    }

    #[test]
    fn ac_49_fr_73_key_added_to_an_inline_table_gets_no_comment() {
        let tmp = Tmp::new("ac_49");
        tmp.write(".md-lint.toml", "rules.word-lint = { enabled = false }\n");
        let mut app = tmp.app(&[]);
        ch(&mut app, '3');
        select_rule(&mut app, "word-lint");
        ch(&mut app, 's');
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(
                config_text("rules.word-lint = { enabled = false, severity = \"error\" }\n")
                    .as_str()
            )
        );
    }

    // --- Preset terms (FR-66 to FR-69) ---

    /// Whether `term` holds `text` as its preferred term or a variant (FR-69).
    fn holds(term: &Term, text: &str) -> bool {
        term.preferred == text || term.variants.iter().any(|v| v == text)
    }

    #[test]
    fn ac_42_fr_4_fr_66_fr_60_fr_70_new_config_starts_with_the_preset_terms() {
        let tmp = Tmp::new("ac_42");
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        assert_shows(&app, "サーバー <- サーバ");
        assert!(!unsaved(&app), "{}", tab_bar(&app));
        ch(&mut app, '3');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let config = tmp.config(".md-lint.toml");
        assert_eq!(config.terms, crate::config::preset_terms());
        assert!(!config.rules["acronym-definition"].enabled);
        let saved = tmp.read(".md-lint.toml").unwrap();
        assert!(saved.starts_with(CONFIG_HEADER), "{saved}");
        let line = |text: &str| saved.lines().position(|line| line == text);
        let rule = line("[rules.acronym-definition]");
        let terms = line("[[terms]]");
        assert!(rule.is_some() && rule < terms, "{saved}");
    }

    #[test]
    fn ac_43_fr_66_preset_terms_alone_are_not_unsaved_changes() {
        let tmp = Tmp::new("ac_43");
        let mut app = tmp.app(&[]);
        ch(&mut app, 'q');
        assert!(!app.is_running());
        assert!(!shows(&app, QUIT_PROMPT));
        assert!(!tmp.0.join(".md-lint.toml").exists());
    }

    #[test]
    fn ac_44_fr_67_fr_68_fr_69_p_adds_the_missing_preset_terms() {
        let tmp = Tmp::new("ac_44");
        tmp.write(
            ".md-lint.toml",
            "[[terms]]\npreferred = \"サーバ\"\nvariants = [\"server\"]\n",
        );
        let mut app = tmp.app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'p');
        assert_shows(&app, "Confirm");
        assert_shows(&app, "Add preset terms? (y/n)");
        ch(&mut app, 'y');
        let presets = crate::config::preset_terms();
        let skipped = presets
            .iter()
            .filter(|term| holds(term, "サーバ") || holds(term, "server"))
            .count();
        let added = presets.len() - skipped;
        assert_status(&app, &format!("added {added} preset terms"));
        assert_shows(&app, "サーバ <- server");
        assert!(!shows(&app, "サーバー <- サーバ"));
        assert!(unsaved(&app), "{}", tab_bar(&app));
        ctrl(&mut app, 's');
        let config = tmp.config(".md-lint.toml");
        assert_eq!(config.terms[0].preferred, "サーバ");
        assert_eq!(config.terms.len(), 1 + added);
    }

    #[test]
    fn ac_45_fr_67_n_and_esc_close_the_preset_prompt() {
        let tmp = Tmp::new("ac_45");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        for key in [KeyCode::Char('n'), KeyCode::Esc] {
            ch(&mut app, 'p');
            assert_shows(&app, "Add preset terms? (y/n)");
            press(&mut app, key);
            assert!(!shows(&app, "Add preset terms? (y/n)"));
            assert_shows(&app, "No terms.");
            assert!(!unsaved(&app), "{}", tab_bar(&app));
        }
    }

    #[test]
    fn ac_46_fr_68_adding_the_presets_twice_adds_nothing_the_second_time() {
        let tmp = Tmp::new("ac_46");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '2');
        ch(&mut app, 'p');
        ch(&mut app, 'y');
        ch(&mut app, 'p');
        ch(&mut app, 'y');
        assert_status(&app, "added 0 preset terms");
    }

    // --- File selection (FR-74 to FR-82, FR-85, FR-91 to FR-93, FR-46) ---

    /// The Lint tab key-hint line (FR-46).
    const LINT_HINT: &str = "j/k scroll  r run  f files  F fix  t todo  ? help  q quit";
    /// The key-hint line while the `Files` popup is open (FR-46).
    const FILES_HINT: &str = "j/k move  l/h open/close  Space toggle  a all  Esc close";
    /// The comment line before an added `target` key (FR-82).
    const TARGET_COMMENT: &str =
        "# Files and directories that md-lint lints (paths as shown in the TUI).\n";

    /// The TUI started on `.md-lint.toml` = `config` with `a.md` and `b.md` (`A_BAD`) and
    /// no PATH, then `1`, `f` (AC-50, AC-53, AC-54). The directory row `./` is collapsed.
    fn files_popup(tmp: &Tmp, config: &str) -> App {
        tmp.write("a.md", A_BAD).write("b.md", A_BAD);
        tmp.write(".md-lint.toml", config);
        let mut app = tmp.app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        app
    }

    /// [`files_popup`], then `l`, which expands the directory row `./` (FR-92), so the
    /// rows are `./`, `a.md`, `b.md` and `./` is selected.
    fn open_files_popup(tmp: &Tmp, config: &str) -> App {
        let mut app = files_popup(tmp, config);
        ch(&mut app, 'l');
        app
    }

    /// The summary line (FR-29) without the box border around it.
    fn summary(app: &App) -> String {
        let lines = screen(app);
        let line = lines.iter().find(|line| line.contains(" errors, "));
        let line = line.unwrap_or_else(|| panic!("no summary:\n{}", lines.join("\n")));
        line.trim_matches(|c: char| c == '│' || c.is_whitespace())
            .to_string()
    }

    /// The row of the first screen line that contains `text`.
    #[track_caller]
    fn row_of(app: &App, text: &str) -> usize {
        let lines = screen(app);
        lines
            .iter()
            .position(|line| line.contains(text))
            .unwrap_or_else(|| panic!("screen does not show {text:?}:\n{}", lines.join("\n")))
    }

    #[test]
    fn ac_50_fr_74_fr_91_fr_92_fr_77_fr_9_files_popup_lists_and_toggles_files() {
        let tmp = Tmp::new("ac_50");
        let mut app = files_popup(&tmp, "");
        assert_shows(&app, "Files");
        assert_shows(&app, "▸ [ ] ./");
        assert!(!shows(&app, "a.md"), "{}", screen(&app).join("\n"));
        assert_eq!(file_rows(&app), ["▸ [ ] ./"]);
        ch(&mut app, 'l');
        assert_shows(&app, "▾ [ ] ./");
        assert_shows(&app, "  [ ] a.md");
        assert_shows(&app, "  [ ] b.md");
        assert_eq!(file_rows(&app), ["▾ [ ] ./", "  [ ] a.md", "  [ ] b.md"]);
        assert!(!unsaved(&app), "{}", tab_bar(&app));
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "▾ [x] ./");
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[ ] b.md");
        assert!(unsaved(&app), "{:?}", tab_bar(&app));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_51_fr_81_fr_79_run_lints_only_checked_files() {
        let tmp = Tmp::new("ac_51");
        let mut app = open_files_popup(&tmp, "");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Esc);
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert!(!shows(&app, "./b.md:"), "{}", screen(&app).join("\n"));
        assert_shows(&app, "./a.md:2:1: error: heading level skipped (1 -> 3)");
        assert_eq!(summary(&app), "1 errors, 1 warnings in 1 files");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fr_81_run_without_target_lints_no_file() {
        let tmp = Tmp::new("fr_81_none");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert!(!shows(&app, "./a.md:"), "{}", screen(&app).join("\n"));
        assert_eq!(summary(&app), "0 errors, 0 warnings in 0 files");
    }

    #[test]
    fn ac_52_fr_82_fr_32_save_writes_target() {
        let tmp = Tmp::new("ac_52");
        let mut app = open_files_popup(&tmp, "");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(&format!("{TARGET_COMMENT}target = [\"a.md\"]\n")).as_str())
        );
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn ac_53_fr_74_fr_80_fr_77_fr_82_existing_target_is_edited_in_place() {
        let tmp = Tmp::new("ac_53");
        let mut app = open_files_popup(&tmp, "target = [\"a.md\", \"gone.md\"]\n");
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[ ] b.md");
        assert!(!shows(&app, "gone.md"));
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text("target = [\"gone.md\"]\n").as_str())
        );
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text("target = [\"gone.md\", \"a.md\"]\n").as_str())
        );
    }

    #[test]
    fn fr_77_fr_82_unchecking_removes_a_dot_slash_entry_and_the_empty_key() {
        let tmp = Tmp::new("fr_77_dot");
        let mut app = open_files_popup(&tmp, "target = [\"./a.md\"]\n");
        assert_shows(&app, "[x] a.md");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "[ ] a.md");
        assert!(unsaved(&app), "{}", tab_bar(&app));
        ctrl(&mut app, 's');
        assert_eq!(tmp.read(".md-lint.toml").as_deref(), Some(CONFIG_HEADER));
    }

    #[test]
    fn fr_82_added_target_goes_before_the_first_table() {
        let tmp = Tmp::new("fr_82_first");
        let rules = "[rules.word-lint]\nenabled = false\n";
        let mut app = open_files_popup(&tmp, rules);
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let text = tmp.read(".md-lint.toml").unwrap();
        let key = format!("{TARGET_COMMENT}target = [\"a.md\"]\n");
        let at = text
            .find(&key)
            .unwrap_or_else(|| panic!("no target:\n{text}"));
        let table = text
            .find(rules)
            .unwrap_or_else(|| panic!("no table:\n{text}"));
        assert!(text.starts_with(CONFIG_HEADER), "{text}");
        assert!(at < table, "{text}");
        assert_eq!(tmp.config(".md-lint.toml").target, ["a.md"]);
    }

    #[test]
    fn fr_82_added_target_keeps_the_header_above_and_one_empty_line_below() {
        let tmp = Tmp::new("fr_82_header");
        let rules = "[rules.markup-noise]\nmax_blank_lines = 1\n";
        let mut app = open_files_popup(&tmp, &config_text(rules));
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let expected = format!("{TARGET_COMMENT}target = [\"a.md\"]\n\n{rules}");
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(&expected).as_str())
        );
        // Unchecking the file again removes the key and gives the header back to the table.
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(rules).as_str())
        );
    }

    /// Checks `./a.md` in a file `before`, saves and expects `<config header>` + `after`;
    /// then unchecks it again, saves and expects `<config header>` + `before` without the
    /// header (FR-77, FR-82, FR-34).
    fn target_round_trip(name: &str, before: &str, after: &str) {
        let tmp = Tmp::new(name);
        let mut app = open_files_popup(&tmp, before);
        let saved = |tmp: &Tmp| tmp.read(".md-lint.toml").unwrap_or_default();
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(saved(&tmp), config_text(after));
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let original = before.strip_prefix(CONFIG_HEADER).unwrap_or(before);
        assert_eq!(saved(&tmp), config_text(original));
    }

    #[test]
    fn fr_82_fr_72_rule_comment_stays_on_its_table_after_an_added_target() {
        target_round_trip(
            "fr_82_fr_72",
            &config_text(ACRONYM_DISABLED),
            &format!("{TARGET_COMMENT}target = [\"a.md\"]\n\n{ACRONYM_DISABLED}"),
        );
    }

    #[test]
    fn fr_82_fr_34_user_comment_stays_on_its_table_after_an_added_target() {
        let table = "# mine\n[rules.section-size]\nmax_tokens = 5\n";
        target_round_trip(
            "fr_82_fr_34",
            table,
            &format!("{TARGET_COMMENT}target = [\"a.md\"]\n\n{table}"),
        );
    }

    #[test]
    fn fr_82_added_target_in_a_created_file_has_one_empty_line_before_the_terms() {
        let tmp = Tmp::new("fr_82_created");
        tmp.write("a.md", A_BAD).write("b.md", A_BAD);
        let mut app = tmp.app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        ch(&mut app, 'l');
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let expected = config_text(&format!(
            "{TARGET_COMMENT}target = [\"a.md\"]\n\n[[terms]]\n"
        ));
        let text = tmp.read(".md-lint.toml").unwrap();
        assert!(
            text.starts_with(&expected),
            "{}",
            &text[..expected.len().min(text.len())]
        );
        ctrl(&mut app, 's');
        assert!(tmp.read(".md-lint.toml").unwrap().starts_with(&expected));
    }

    #[test]
    fn fr_82_added_target_stays_below_a_leading_user_comment() {
        let tmp = Tmp::new("fr_82_comment");
        let mut app = open_files_popup(&tmp, "# mine\n");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        let expected = format!("# mine\n{TARGET_COMMENT}target = [\"a.md\"]\n");
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(&expected).as_str())
        );
    }

    #[test]
    fn ac_54_fr_78_a_checks_or_unchecks_every_file() {
        let tmp = Tmp::new("ac_54");
        let mut app = files_popup(&tmp, "");
        // `a` also works on the rows hidden in the collapsed `./` (FR-78, FR-91).
        ch(&mut app, 'a');
        ch(&mut app, 'l');
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[x] b.md");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "[ ] a.md");
        ch(&mut app, 'a');
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[x] b.md");
        ch(&mut app, 'a');
        assert_shows(&app, "[ ] a.md");
        assert_shows(&app, "[ ] b.md");
        ctrl(&mut app, 's');
        // Everything unchecked: `target` is empty, so the key is gone (FR-82).
        assert_eq!(tmp.read(".md-lint.toml").as_deref(), Some(CONFIG_HEADER));
    }

    #[test]
    fn ac_60_fr_85_space_on_a_pattern_selected_file_changes_nothing() {
        let tmp = Tmp::new("ac_60");
        let config = "target = [\"*.md\"]\n";
        let mut app = open_files_popup(&tmp, config);
        assert_shows(&app, "▾ [x] ./");
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[x] b.md");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        assert_status(&app, "selected by pattern '*.md'");
        assert_shows(&app, "[x] a.md");
        assert!(!unsaved(&app), "{}", tab_bar(&app));
        ctrl(&mut app, 's');
        // Saving adds the FR-70 header; `target` itself is unchanged.
        assert_eq!(
            tmp.read(".md-lint.toml"),
            Some(format!("{CONFIG_HEADER}{config}"))
        );
    }

    #[test]
    fn fr_85_names_the_first_selecting_pattern_entry() {
        let tmp = Tmp::new("fr_85_first");
        let config = "target = [\"b.md\", \"?.md\", \"*.md\"]\n";
        let mut app = open_files_popup(&tmp, config);
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        assert_status(&app, "selected by pattern '?.md'");
        assert_shows(&app, "[x] a.md");
    }

    #[test]
    fn fr_85_a_leaves_pattern_selected_files_unchanged() {
        let tmp = Tmp::new("fr_85_a");
        // `a.md` is selected by a pattern, `b.md` only by a plain entry (FR-77, FR-78).
        let config = "target = [\"a*.md\", \"b.md\"]\n";
        let mut app = open_files_popup(&tmp, config);
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[x] b.md");
        ch(&mut app, 'a');
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[ ] b.md");
        ctrl(&mut app, 's');
        assert_eq!(tmp.config(".md-lint.toml").target, ["a*.md"]);
        // Ignoring `a.md`, some file is unchecked, so the second `a` checks `b.md`.
        ch(&mut app, 'a');
        assert_shows(&app, "[x] a.md");
        assert_shows(&app, "[x] b.md");
        ctrl(&mut app, 's');
        assert_eq!(tmp.config(".md-lint.toml").target, ["a*.md", "b.md"]);
    }

    /// The TUI started with `files` (each `A_BAD`) and `.md-lint.toml` = `config`, then
    /// `1`, `f`, `l` (AC-63).
    fn files_popup_with(tmp: &Tmp, files: &[&str], config: &str) -> App {
        let mut app = tree_popup(tmp, files, config, &[]);
        ch(&mut app, 'l');
        app
    }

    /// The TUI started on `targets` with `files` (each `A_BAD`, parent directories
    /// created) and `.md-lint.toml` = `config`, then `1`, `f` (AC-64 to AC-72). Every
    /// directory row is collapsed (FR-91).
    fn tree_popup(tmp: &Tmp, files: &[&str], config: &str, targets: &[&str]) -> App {
        for file in files {
            if let Some(parent) = Path::new(file).parent() {
                std::fs::create_dir_all(tmp.0.join(parent)).unwrap();
            }
            tmp.write(file, A_BAD);
        }
        tmp.write(".md-lint.toml", config);
        let mut app = tmp.app(targets);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        app
    }

    /// The rows of the `Files` popup, top to bottom, without the popup border and without
    /// the selection-marker column: whatever stands before the first `▸`, `▾` or `[` of the
    /// first row, which is never indented (FR-74), is cut from every row. Indentation and
    /// fold markers (FR-91) are kept.
    #[track_caller]
    fn file_rows(app: &App) -> Vec<String> {
        let lines: Vec<Vec<char>> = screen(app).iter().map(|l| l.chars().collect()).collect();
        let (top, left) = files_corner(&lines).expect("no Files popup on the screen");
        let rows: Vec<Vec<char>> = lines[top + 1..]
            .iter()
            .take_while(|line| line.get(left) == Some(&'│'))
            .map(|line| {
                let inner = line[left + 1..].iter().take_while(|c| **c != '│');
                let row: String = inner.collect();
                row.trim_end().chars().collect()
            })
            .collect();
        let starts = |c: &char| matches!(c, '▸' | '▾' | '[');
        let marker = rows
            .first()
            .and_then(|row| row.iter().position(starts))
            .unwrap_or(0);
        rows.iter()
            .map(|row| row.iter().skip(marker).collect())
            .collect()
    }

    /// The screen row and column of the top-left corner of the `Files` popup.
    fn files_corner(lines: &[Vec<char>]) -> Option<(usize, usize)> {
        let title: Vec<char> = "┌Files".chars().collect();
        let corner = |line: &Vec<char>| line.windows(title.len()).position(|w| w == title);
        lines
            .iter()
            .enumerate()
            .find_map(|(row, line)| corner(line).map(|left| (row, left)))
    }

    /// True when the saved `.md-lint.toml`, read as TOML, has a `target` key.
    fn has_target_key(tmp: &Tmp) -> bool {
        let text = tmp.read(".md-lint.toml").expect("no .md-lint.toml");
        text.parse::<toml::Table>().unwrap().contains_key("target")
    }

    /// Asserts that the file row of `name`, without its indentation, starts with `start`
    /// (AC-63: "starts with ... after their indentation").
    #[track_caller]
    fn file_row_starts_with(app: &App, name: &str, start: &str) {
        let rows = file_rows(app);
        let row = rows
            .iter()
            .map(|row| row.trim_start())
            .find(|row| row.ends_with(&format!("] {name}")))
            .unwrap_or_else(|| panic!("no file row {name:?}: {rows:?}"));
        assert!(
            row.starts_with(start),
            "{row:?} does not start with {start:?}"
        );
    }

    #[test]
    fn ac_63_fr_77_checking_escapes_glob_characters_and_unchecking_removes_them() {
        let tmp = Tmp::new("ac_63");
        let mut app = files_popup_with(&tmp, &["a[b.md", "[x].md"], "");
        assert!(row_of(&app, "[ ] [x].md") < row_of(&app, "[ ] a[b.md"));
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        file_row_starts_with(&app, "[x].md", "[x]");
        file_row_starts_with(&app, "a[b.md", "[x]");
        assert_eq!(
            tmp.config(".md-lint.toml").target,
            [r"\[x\].md", r"a\[b.md"]
        );
        let mut app = tmp.app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        ch(&mut app, 'l');
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        file_row_starts_with(&app, "[x].md", "[ ]");
        file_row_starts_with(&app, "a[b.md", "[ ]");
        assert!(!has_target_key(&tmp), "{:?}", tmp.read(".md-lint.toml"));
    }

    // Unix-only: Windows forbids `*`, `?` and `\` in file names.
    #[cfg(unix)]
    #[test]
    fn fr_77_escapes_every_glob_character() {
        let tmp = Tmp::new("fr_77_chars");
        let mut app = files_popup_with(&tmp, &["a*?{}\\b.md"], "");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(tmp.config(".md-lint.toml").target, [r"a\*\?\{\}\\b.md"]);
    }

    #[test]
    fn fr_77_escaped_entry_selects_only_that_file() {
        let tmp = Tmp::new("fr_77_only");
        // Unescaped, `[x].md` would be a glob matching `x.md`, not `[x].md`.
        let mut app = files_popup_with(&tmp, &["[x].md", "x.md"], "");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        file_row_starts_with(&app, "[x].md", "[x]");
        file_row_starts_with(&app, "x.md", "[ ]");
        ctrl(&mut app, 's');
        let config = tmp.config(".md-lint.toml");
        assert!(config.selects("./[x].md"));
        assert!(!config.selects("./x.md"));
    }

    #[test]
    fn fr_77_unchecking_also_removes_a_plain_entry_equal_to_the_path() {
        let tmp = Tmp::new("fr_77_plain");
        let config = r#"target = ['\[x\].md', '[x].md', './[x].md', 'gone.md']"#;
        let mut app = files_popup_with(&tmp, &["[x].md"], &format!("{config}\n"));
        file_row_starts_with(&app, "[x].md", "[x]");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        file_row_starts_with(&app, "[x].md", "[ ]");
        ctrl(&mut app, 's');
        assert_eq!(tmp.config(".md-lint.toml").target, ["gone.md"]);
    }

    #[test]
    fn fr_85_escaped_own_entry_is_not_a_pattern() {
        let tmp = Tmp::new("fr_85_own");
        let config = "target = ['\\[x\\].md', './a\\[b.md']\n";
        let mut app = files_popup_with(&tmp, &["[x].md", "a[b.md"], config);
        file_row_starts_with(&app, "[x].md", "[x]");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        assert!(
            !status(&app).contains("selected by pattern"),
            "{}",
            status(&app)
        );
        file_row_starts_with(&app, "[x].md", "[ ]");
        // `a` checks `[x].md` again; the next `a` treats the `./`-prefixed own entry of
        // `a[b.md` as its own entry too (FR-78).
        ch(&mut app, 'a');
        file_row_starts_with(&app, "[x].md", "[x]");
        ch(&mut app, 'a');
        assert!(
            !status(&app).contains("selected by pattern"),
            "{}",
            status(&app)
        );
        file_row_starts_with(&app, "a[b.md", "[ ]");
        ctrl(&mut app, 's');
        assert!(!has_target_key(&tmp), "{:?}", tmp.read(".md-lint.toml"));
    }

    #[test]
    fn fr_78_a_appends_in_list_order() {
        let tmp = Tmp::new("fr_78_order");
        let mut app = files_popup(&tmp, "");
        ch(&mut app, 'a');
        ctrl(&mut app, 's');
        assert_eq!(tmp.config(".md-lint.toml").target, ["a.md", "b.md"]);
    }

    #[test]
    fn ac_55_fr_74_fr_75_list_is_read_each_time_the_popup_opens() {
        let tmp = Tmp::new("ac_55");
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        assert_shows(&app, "Files");
        assert_shows(&app, "No files.");
        press(&mut app, KeyCode::Esc);
        tmp.write("c.md", "# C\n");
        ch(&mut app, 'f');
        ch(&mut app, 'l');
        assert_eq!(file_rows(&app), ["▾ [ ] ./", "  [ ] c.md"]);
        assert!(!shows(&app, "No files."));
    }

    #[test]
    fn ac_56_fr_79_fr_46_keys_of_the_files_popup() {
        let tmp = Tmp::new("ac_56");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '1');
        assert_eq!(hint_line(&app), LINT_HINT);
        ch(&mut app, 'f');
        assert_eq!(hint_line(&app), FILES_HINT);
        ch(&mut app, '3');
        assert_shows(&app, "Files");
        ch(&mut app, 'q');
        assert!(app.is_running());
        assert!(!shows(&app, "Files"), "{}", screen(&app).join("\n"));
        assert_eq!(hint_line(&app), LINT_HINT);
    }

    #[test]
    fn fr_79_esc_and_f_close_the_popup_and_other_keys_are_ignored() {
        let tmp = Tmp::new("fr_79");
        tmp.write("a.md", A_BAD);
        let mut app = tmp.empty_app(&[]);
        ch(&mut app, '1');
        for close in [KeyCode::Esc, KeyCode::Char('f')] {
            ch(&mut app, 'f');
            for ignored in ['r', 't', '?', ':', '2', 'x'] {
                ch(&mut app, ignored);
                assert_shows(&app, "Files");
                assert_eq!(hint_line(&app), FILES_HINT);
            }
            press(&mut app, KeyCode::Tab);
            assert_shows(&app, "Files");
            press(&mut app, close);
            assert!(!shows(&app, "Files"), "{}", screen(&app).join("\n"));
            assert!(!shows(&app, "Linting..."));
            assert!(!tmp.0.join("todo.md").exists());
            assert_eq!(todo_files(&tmp), Vec::<String>::new());
            assert_eq!(hint_line(&app), LINT_HINT);
        }
    }

    #[test]
    fn fr_79_ctrl_c_opens_the_quit_prompt_from_the_popup() {
        let tmp = Tmp::new("fr_79_ctrl_c");
        let mut app = files_popup(&tmp, "");
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 'c');
        assert_shows(&app, QUIT_PROMPT);
        ch(&mut app, 'n');
        assert!(!app.is_running());
        assert_eq!(tmp.read(".md-lint.toml").as_deref(), Some(""));
    }

    #[test]
    fn fr_74_explicit_targets_in_command_line_order_and_missing_ones_skipped() {
        let tmp = Tmp::new("fr_74_targets");
        tmp.write("a.md", A_BAD).write("b.txt", "x\n");
        let mut app = tmp.empty_app(&["missing.md", "b.txt", "a.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        // The `Targets:` title still names `missing.md`; only its file line is absent.
        assert!(!shows(&app, "] missing.md"));
        assert_eq!(file_rows(&app), ["[ ] b.txt", "[ ] a.md"]);
        assert!(!shows(&app, "No files."));
    }

    #[test]
    fn fr_74_files_selected_by_the_loaded_config_are_checked() {
        let tmp = Tmp::new("fr_74_loaded");
        tmp.write("a.md", A_BAD).write("b.md", A_BAD);
        tmp.write(".md-lint.toml", "target = [\"a.md\"]\n");
        let mut app = tmp.app(&["./a.md", "a.md", "b.md"]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        assert_eq!(file_rows(&app), ["[x] ./a.md", "[x] a.md", "[ ] b.md"]);
    }

    #[test]
    fn fr_76_fr_91_moves_select_and_scroll_the_shown_rows() {
        let tmp = Tmp::new("fr_76");
        for i in 0..30 {
            tmp.write(&format!("f{i:02}.md"), "# A\n");
        }
        tmp.write(".md-lint.toml", "");
        let mut app = tmp.app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        // Collapsed, `./` is the only shown row, so moves stay on it (FR-76, FR-91).
        for key in [KeyCode::Char('j'), KeyCode::Char('G'), KeyCode::End] {
            press(&mut app, key);
            assert_selected(&app, "▸ [ ] ./");
        }
        ch(&mut app, 'l');
        // Row 0 is the directory row `./` (FR-86); the 30 files follow it.
        ch(&mut app, 'g');
        assert_selected(&app, "▾ [ ] ./");
        ch(&mut app, 'j');
        assert_selected(&app, "f00.md");
        press(&mut app, KeyCode::Down);
        assert_selected(&app, "f01.md");
        ch(&mut app, 'k');
        press(&mut app, KeyCode::Up);
        assert_selected(&app, "[ ] ./");
        ctrl(&mut app, 'd');
        assert_selected(&app, "f09.md");
        ch(&mut app, 'G');
        assert_selected(&app, "f29.md");
        ctrl(&mut app, 'd');
        assert_selected(&app, "f29.md");
        ctrl(&mut app, 'u');
        assert_selected(&app, "f19.md");
        ch(&mut app, 'g');
        assert_selected(&app, "[ ] ./");
        press(&mut app, KeyCode::End);
        assert_selected(&app, "f29.md");
        press(&mut app, KeyCode::Home);
        assert_selected(&app, "[ ] ./");
        ctrl(&mut app, 'u');
        assert_selected(&app, "[ ] ./");
        // Space toggles the selected file, not the first one.
        press(&mut app, KeyCode::End);
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "[x] f29.md");
        assert_shows(&app, "[ ] f28.md");
    }

    /// `a.md`, `.docs/b.md`, `.git/c.md` and `.hidden.md` (`A_BAD`) on `.md-lint.toml` =
    /// [`TARGET_ALL`], then `1`, `f` (AC-59).
    fn dot_dir_files_popup(tmp: &Tmp) -> App {
        std::fs::create_dir_all(tmp.0.join(".docs")).unwrap();
        std::fs::create_dir_all(tmp.0.join(".git")).unwrap();
        tmp.write("a.md", A_BAD)
            .write(".docs/b.md", A_BAD)
            .write(".git/c.md", A_BAD)
            .write(".hidden.md", A_BAD);
        let mut app = tmp.target_app(&[]);
        ch(&mut app, '1');
        ch(&mut app, 'f');
        app
    }

    #[test]
    fn ac_59_fr_83_fr_74_files_popup_lists_files_in_dot_directories() {
        let tmp = Tmp::new("ac_59_popup");
        let mut app = dot_dir_files_popup(&tmp);
        for key in ['l', 'j', 'l'] {
            ch(&mut app, key);
        }
        assert_eq!(
            file_rows(&app),
            ["▾ [x] ./", "  ▾ [x] .docs/", "    [x] b.md", "  [x] a.md"]
        );
        for hidden in [".hidden.md", ".git", "c.md"] {
            assert!(!shows(&app, hidden), "{}", screen(&app).join("\n"));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_59_fr_83_fr_81_run_lints_files_in_dot_directories() {
        let tmp = Tmp::new("ac_59_run");
        let mut app = dot_dir_files_popup(&tmp);
        for key in ['l', 'j', 'l'] {
            ch(&mut app, key);
        }
        press(&mut app, KeyCode::Esc);
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert_eq!(summary(&app), "2 errors, 2 warnings in 2 files");
        assert_shows(
            &app,
            "./.docs/b.md:2:1: error: heading level skipped (1 -> 3)",
        );
        assert!(!shows(&app, ".hidden.md"), "{}", screen(&app).join("\n"));
        assert!(!shows(&app, ".git/c.md"), "{}", screen(&app).join("\n"));
    }

    // --- Directory tree (FR-86, FR-87, AC-64 to AC-72) ---

    /// The files of AC-64.
    const TREE: [&str; 3] = ["a.md", "docs/b.md", "docs/sub/c.md"];

    /// The saved `target` value of `.md-lint.toml`.
    fn saved_target(tmp: &Tmp) -> Vec<String> {
        tmp.config(".md-lint.toml").target
    }

    /// Sends `keys` as characters.
    fn keys(app: &mut App, keys: &str) {
        keys.chars().for_each(|c| ch(app, c));
    }

    /// The keys of AC-64 after `1`, `f`: they expand `./`, `docs/` and `sub/` of [`TREE`]
    /// and leave `sub/` (row 4) selected.
    const EXPAND_TREE: &str = "ljjljjl";

    /// The rows of AC-64 with every directory expanded, each row `[x]`.
    const TREE_ALL_CHECKED: [&str; 6] = [
        "▾ [x] ./",
        "  [x] a.md",
        "  ▾ [x] docs/",
        "    [x] b.md",
        "    ▾ [x] sub/",
        "      [x] c.md",
    ];

    /// AC-64: [`TREE`] on `.md-lint.toml` = [`TARGET_ALL`], then `1`, `f`.
    fn ac_64_popup(tmp: &Tmp) -> App {
        tree_popup(tmp, &TREE, TARGET_ALL, &[])
    }

    #[test]
    fn ac_64_fr_74_fr_86_fr_91_fr_92_popup_shows_the_directory_tree() {
        let tmp = Tmp::new("ac_64");
        let mut app = ac_64_popup(&tmp);
        assert_shows(&app, "▸ [x] ./");
        assert!(!shows(&app, "a.md"), "{}", screen(&app).join("\n"));
        assert_eq!(file_rows(&app), ["▸ [x] ./"]);
        keys(&mut app, EXPAND_TREE);
        assert_eq!(file_rows(&app), TREE_ALL_CHECKED);
        assert_selected(&app, "sub/");
    }

    #[test]
    fn ac_79_fr_92_fr_93_fold_keys_expand_and_collapse_directory_rows() {
        let tmp = Tmp::new("ac_79");
        let mut app = ac_64_popup(&tmp);
        keys(&mut app, EXPAND_TREE);
        ch(&mut app, 'h');
        assert_shows(&app, "    ▸ [x] sub/");
        assert!(!shows(&app, "c.md"), "{}", screen(&app).join("\n"));
        keys(&mut app, "kkh");
        assert_shows(&app, "  ▸ [x] docs/");
        assert!(!shows(&app, "b.md"), "{}", screen(&app).join("\n"));
        // `h` on a file row does nothing (FR-93).
        keys(&mut app, "kh");
        assert_shows(&app, "  [x] a.md");
        assert_shows(&app, "  ▸ [x] docs/");
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Enter);
        assert_shows(&app, "  ▾ [x] docs/");
        assert_shows(&app, "    [x] b.md");
        press(&mut app, KeyCode::Left);
        assert_shows(&app, "  ▸ [x] docs/");
        press(&mut app, KeyCode::Right);
        assert_shows(&app, "  ▾ [x] docs/");
    }

    #[test]
    fn fr_92_fr_93_fold_keys_on_rows_they_do_not_apply_to_do_nothing() {
        let tmp = Tmp::new("fr_92_noop");
        let mut app = ac_64_popup(&tmp);
        // `h` and `Left` on a collapsed directory row do nothing.
        ch(&mut app, 'h');
        press(&mut app, KeyCode::Left);
        assert_eq!(file_rows(&app), ["▸ [x] ./"]);
        // `l`, `Right` and `Enter` on an expanded directory row do nothing.
        ch(&mut app, 'l');
        let expanded = file_rows(&app);
        assert_eq!(expanded, ["▾ [x] ./", "  [x] a.md", "  ▸ [x] docs/"]);
        ch(&mut app, 'l');
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Enter);
        assert_eq!(file_rows(&app), expanded);
        // `l`, `Right` and `Enter` on a file row do nothing.
        ch(&mut app, 'j');
        ch(&mut app, 'l');
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Enter);
        assert_eq!(file_rows(&app), expanded);
        assert_selected(&app, "a.md");
        assert!(!unsaved(&app), "{}", tab_bar(&app));
    }

    #[test]
    fn ac_80_fr_91_fr_75_every_directory_row_is_collapsed_when_the_popup_opens() {
        let tmp = Tmp::new("ac_80");
        let mut app = ac_64_popup(&tmp);
        keys(&mut app, EXPAND_TREE);
        press(&mut app, KeyCode::Esc);
        ch(&mut app, 'f');
        assert_shows(&app, "▸ [x] ./");
        assert!(!shows(&app, "a.md"), "{}", screen(&app).join("\n"));
        assert_eq!(file_rows(&app), ["▸ [x] ./"]);
    }

    #[test]
    fn ac_65_fr_87_fr_86_fr_82_fr_85_fr_9_space_toggles_a_directory() {
        let tmp = Tmp::new("ac_65");
        let mut app = tree_popup(&tmp, &TREE, "", &[]);
        keys(&mut app, EXPAND_TREE);
        keys(&mut app, "kk ");
        assert_eq!(
            file_rows(&app),
            [
                "▾ [x] ./",
                "  [ ] a.md",
                "  ▾ [x] docs/",
                "    [x] b.md",
                "    ▾ [x] sub/",
                "      [x] c.md"
            ]
        );
        assert!(unsaved(&app), "{:?}", tab_bar(&app));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml").as_deref(),
            Some(config_text(&format!("{TARGET_COMMENT}target = [\"docs/**\"]\n")).as_str())
        );
        // A file inside the selected directory is selected by the directory's entry (FR-85).
        ch(&mut app, 'j');
        press(&mut app, KeyCode::Char(' '));
        assert_status(&app, "selected by pattern 'docs/**'");
        assert_shows(&app, "[x] b.md");
        assert!(!unsaved(&app), "{}", tab_bar(&app));
        ch(&mut app, 'k');
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(
            file_rows(&app),
            [
                "▾ [ ] ./",
                "  [ ] a.md",
                "  ▾ [ ] docs/",
                "    [ ] b.md",
                "    ▾ [ ] sub/",
                "      [ ] c.md"
            ]
        );
        assert!(!has_target_key(&tmp), "{:?}", tmp.read(".md-lint.toml"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_66_fr_87_fr_81_run_lints_a_selected_directory() {
        let tmp = Tmp::new("ac_66");
        let mut app = tree_popup(&tmp, &TREE, "", &[]);
        keys(&mut app, "ljj ");
        press(&mut app, KeyCode::Esc);
        ch(&mut app, 'r');
        finish_run(&mut app);
        assert_eq!(summary(&app), "2 errors, 2 warnings in 2 files");
        ctrl(&mut app, 's');
        // The plain run on this saved file is in `tests/tui.rs`.
        assert_eq!(saved_target(&tmp), ["docs/**"]);
    }

    #[test]
    fn ac_67_fr_87_space_on_the_dot_target_selects_everything() {
        let tmp = Tmp::new("ac_67");
        let mut app = tree_popup(&tmp, &["a.md"], "", &[]);
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(file_rows(&app), ["▸ [x] ./"]);
        ch(&mut app, 'l');
        assert_eq!(file_rows(&app), ["▾ [x] ./", "  [x] a.md"]);
        ctrl(&mut app, 's');
        assert_eq!(saved_target(&tmp), ["**"]);
    }

    #[test]
    fn ac_68_fr_87_space_on_a_checked_directory_removes_the_file_entries() {
        let tmp = Tmp::new("ac_68");
        let config = "target = [\"docs/b.md\", \"docs/c.md\"]\n";
        let mut app = tree_popup(&tmp, &["docs/b.md", "docs/c.md"], config, &[]);
        keys(&mut app, "ljl");
        assert_eq!(
            file_rows(&app),
            ["▾ [x] ./", "  ▾ [x] docs/", "    [x] b.md", "    [x] c.md"]
        );
        press(&mut app, KeyCode::Char(' '));
        assert!(unsaved(&app), "{}", tab_bar(&app));
        ctrl(&mut app, 's');
        assert_eq!(
            file_rows(&app),
            ["▾ [ ] ./", "  ▾ [ ] docs/", "    [ ] b.md", "    [ ] c.md"]
        );
        assert!(!has_target_key(&tmp), "{:?}", tmp.read(".md-lint.toml"));
    }

    #[test]
    fn ac_69_fr_87_directory_selected_only_by_a_pattern_stays_unchanged() {
        let tmp = Tmp::new("ac_69");
        let config = "target = [\"*/*.md\"]\n";
        let mut app = tree_popup(&tmp, &["docs/b.md"], config, &[]);
        keys(&mut app, "lj ");
        assert_status(&app, "selected by pattern '*/*.md'");
        assert_shows(&app, "[x] docs/");
        assert!(!unsaved(&app), "{}", tab_bar(&app));
        ctrl(&mut app, 's');
        assert_eq!(
            tmp.read(".md-lint.toml"),
            Some(format!("{CONFIG_HEADER}{config}"))
        );
    }

    #[test]
    fn ac_70_fr_78_fr_85_a_keeps_directory_entries_when_checking_and_removes_them_when_unchecking()
    {
        let tmp = Tmp::new("ac_70");
        let config = "target = [\"docs/**\"]\n";
        let mut app = tree_popup(&tmp, &["a.md", "docs/b.md"], config, &[]);
        keys(&mut app, "aljjl");
        assert_eq!(
            file_rows(&app),
            ["▾ [x] ./", "  [x] a.md", "  ▾ [x] docs/", "    [x] b.md"]
        );
        ctrl(&mut app, 's');
        assert_eq!(saved_target(&tmp), ["docs/**", "a.md"]);
        ch(&mut app, 'a');
        ctrl(&mut app, 's');
        assert_eq!(
            file_rows(&app),
            ["▾ [ ] ./", "  [ ] a.md", "  ▾ [ ] docs/", "    [ ] b.md"]
        );
        assert!(!has_target_key(&tmp), "{:?}", tmp.read(".md-lint.toml"));
    }

    #[test]
    fn ac_71_fr_74_fr_86_fr_87_file_and_directory_targets() {
        let tmp = Tmp::new("ac_71");
        let mut app = tree_popup(&tmp, &["a.md", "docs/b.md"], "", &["a.md", "docs"]);
        assert_eq!(file_rows(&app), ["[ ] a.md", "▸ [ ] docs/"]);
        keys(&mut app, "jl");
        assert_eq!(file_rows(&app), ["[ ] a.md", "▾ [ ] docs/", "  [ ] b.md"]);
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(saved_target(&tmp), ["docs/**"]);
    }

    #[test]
    fn ac_72_fr_87_directory_entry_escapes_glob_characters() {
        let tmp = Tmp::new("ac_72");
        let mut app = tree_popup(&tmp, &["d[1]/a.md"], "", &[]);
        keys(&mut app, "lj ");
        ctrl(&mut app, 's');
        assert_shows(&app, "[x] d[1]/");
        // The plain run on this entry is in `tests/tui.rs`.
        assert_eq!(saved_target(&tmp), [r"d\[1\]/**"]);
    }

    #[test]
    fn fr_86_target_ending_with_a_slash_gets_no_second_slash() {
        let tmp = Tmp::new("fr_86_slash");
        let mut app = tree_popup(&tmp, &["docs/b.md"], "", &["docs/"]);
        assert_eq!(file_rows(&app), ["▸ [ ] docs/"]);
        ch(&mut app, 'l');
        assert_eq!(file_rows(&app), ["▾ [ ] docs/", "  [ ] b.md"]);
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(saved_target(&tmp), ["docs/**"]);
    }

    #[test]
    fn fr_86_fr_87_dot_slash_target_is_named_as_given_and_its_entry_has_no_dot_slash() {
        let tmp = Tmp::new("fr_86_dot_slash");
        let mut app = tree_popup(&tmp, &["docs/b.md"], "", &["./docs"]);
        ch(&mut app, 'l');
        assert_eq!(file_rows(&app), ["▾ [ ] ./docs/", "  [ ] b.md"]);
        press(&mut app, KeyCode::Char(' '));
        ctrl(&mut app, 's');
        assert_eq!(saved_target(&tmp), ["docs/**"]);
    }

    #[test]
    fn fr_86_directory_without_a_file_row_has_no_row() {
        let tmp = Tmp::new("fr_86_empty");
        let mut app = tree_popup(&tmp, &["a.md", "notes/x.txt"], "", &[]);
        ch(&mut app, 'l');
        assert_eq!(file_rows(&app), ["▾ [ ] ./", "  [ ] a.md"]);
        // A directory target without a file row has no row either (FR-74: `No files.`).
        press(&mut app, KeyCode::Esc);
        std::fs::remove_file(tmp.0.join("a.md")).unwrap();
        ch(&mut app, 'f');
        assert_shows(&app, "No files.");
        assert!(!shows(&app, "] ./"), "{}", screen(&app).join("\n"));
    }

    #[test]
    fn fr_87_space_on_a_nested_directory_appends_its_entry() {
        let tmp = Tmp::new("fr_87_nested");
        let mut app = tree_popup(&tmp, &TREE, "", &[]);
        keys(&mut app, EXPAND_TREE);
        assert_selected(&app, "[ ] sub/");
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(
            file_rows(&app),
            [
                "▾ [x] ./",
                "  [ ] a.md",
                "  ▾ [x] docs/",
                "    [ ] b.md",
                "    ▾ [x] sub/",
                "      [x] c.md"
            ]
        );
        ctrl(&mut app, 's');
        assert_eq!(saved_target(&tmp), ["docs/sub/**"]);
    }

    #[test]
    fn fr_87_fr_80_space_removes_every_spelling_of_the_directory_entry() {
        let tmp = Tmp::new("fr_87_spellings");
        let config = "target = [\"./docs/**\", \"gone/**\", \"docs/**\"]\n";
        let mut app = tree_popup(&tmp, &["a.md", "docs/b.md"], config, &[]);
        keys(&mut app, "ljjl");
        assert_shows(&app, "[x] docs/");
        press(&mut app, KeyCode::Char(' '));
        assert_shows(&app, "[ ] docs/");
        assert_shows(&app, "[ ] b.md");
        ctrl(&mut app, 's');
        assert_eq!(saved_target(&tmp), ["gone/**"]);
    }

    #[test]
    fn fr_87_space_on_a_checked_directory_removes_the_entries_of_inner_directories() {
        let tmp = Tmp::new("fr_87_inner");
        let config = "target = [\"docs/sub/**\", \"docs/b.md\"]\n";
        let mut app = tree_popup(&tmp, &TREE, config, &[]);
        keys(&mut app, EXPAND_TREE);
        assert_shows(&app, "▾ [x] ./");
        assert_shows(&app, "[ ] a.md");
        assert_shows(&app, "▾ [x] docs/");
        keys(&mut app, "kk ");
        assert_shows(&app, "[ ] docs/");
        assert_shows(&app, "[ ] sub/");
        assert_shows(&app, "[ ] c.md");
        ctrl(&mut app, 's');
        assert!(!has_target_key(&tmp), "{:?}", tmp.read(".md-lint.toml"));
    }

    #[test]
    fn fr_78_a_removes_the_entry_of_the_dot_target() {
        let tmp = Tmp::new("fr_78_dot");
        let mut app = tree_popup(&tmp, &["a.md", "docs/b.md"], TARGET_ALL, &[]);
        assert_shows(&app, "▸ [x] ./");
        ch(&mut app, 'a');
        assert_shows(&app, "▸ [ ] ./");
        keys(&mut app, "ljjl");
        assert_shows(&app, "[ ] b.md");
        ctrl(&mut app, 's');
        assert!(!has_target_key(&tmp), "{:?}", tmp.read(".md-lint.toml"));
    }

    // --- Fixing files (FR-88 to FR-90) ---

    const UNSPACED: &str = "# A\n\n##B\n";
    const SPACED: &str = "# A\n\n## B\n";
    const FIX_PROMPT: &str = "Fix files in place? (y/n)";

    /// The TUI started without PATH on `a.md` = `UNSPACED` and `.md-lint.toml` = `config`.
    fn fix_app(tmp: &Tmp, config: &str) -> App {
        tmp.write("a.md", UNSPACED).write(".md-lint.toml", config);
        tmp.app(&[])
    }

    #[test]
    fn ac_73_fr_88_fr_46_f_opens_the_fix_prompt_and_n_or_esc_closes_it() {
        let tmp = Tmp::new("ac_73");
        let mut app = fix_app(&tmp, TARGET_ALL);
        for close in [KeyCode::Char('n'), KeyCode::Esc] {
            ch(&mut app, 'F');
            assert_shows(&app, "Confirm");
            assert_shows(&app, FIX_PROMPT);
            press(&mut app, close);
            assert!(
                !shows(&app, "Fix files in place?"),
                "{}",
                screen(&app).join("\n")
            );
            assert_eq!(tmp.read("a.md").as_deref(), Some(UNSPACED));
        }
        assert!(app.is_running());
    }

    #[test]
    fn fr_88_f_opens_the_prompt_only_in_the_lint_tab() {
        let tmp = Tmp::new("fr_88_tab");
        let mut app = fix_app(&tmp, TARGET_ALL);
        for tab in ['2', '3'] {
            ch(&mut app, tab);
            ch(&mut app, 'F');
            assert!(!shows(&app, FIX_PROMPT), "{}", screen(&app).join("\n"));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_74_fr_89_fr_90_y_fixes_the_files_and_starts_a_run() {
        let tmp = Tmp::new("ac_74");
        let mut app = fix_app(&tmp, TARGET_ALL);
        tmp.write("b.md", "# B\n");
        ch(&mut app, 'F');
        ch(&mut app, 'y');
        assert_eq!(tmp.read("a.md").as_deref(), Some(SPACED));
        assert_eq!(tmp.read("b.md").as_deref(), Some("# B\n"));
        assert_status(&app, "fixed 1 files");
        assert!(!shows(&app, FIX_PROMPT), "{}", screen(&app).join("\n"));
        assert_shows(&app, "Linting...");
        finish_run(&mut app);
        assert!(
            !shows(&app, "not followed by a space"),
            "{}",
            screen(&app).join("\n")
        );
        assert!(summary(&app).ends_with("in 2 files"), "{}", summary(&app));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_75_fr_89_files_not_selected_by_target_are_not_fixed() {
        let tmp = Tmp::new("ac_75");
        let mut app = fix_app(&tmp, "target = [\"a.md\"]\n");
        std::fs::create_dir(tmp.0.join("docs")).unwrap();
        tmp.write("docs/b.md", UNSPACED);
        ch(&mut app, 'F');
        ch(&mut app, 'y');
        assert_eq!(tmp.read("a.md").as_deref(), Some(SPACED));
        assert_eq!(tmp.read("docs/b.md").as_deref(), Some(UNSPACED));
        assert_status(&app, "fixed 1 files");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn fr_89_without_target_no_file_is_fixed() {
        let tmp = Tmp::new("fr_89_none");
        let mut app = fix_app(&tmp, "");
        ch(&mut app, 'F');
        ch(&mut app, 'y');
        assert_eq!(tmp.read("a.md").as_deref(), Some(UNSPACED));
        assert_status(&app, "fixed 0 files");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ac_76_fr_89_fix_uses_the_edited_configuration() {
        let tmp = Tmp::new("ac_76");
        let mut app = fix_app(&tmp, TARGET_ALL);
        ch(&mut app, '3');
        select_rule(&mut app, "syntax-lint");
        press(&mut app, KeyCode::Char(' '));
        ch(&mut app, '1');
        ch(&mut app, 'F');
        ch(&mut app, 'y');
        assert_eq!(tmp.read("a.md").as_deref(), Some(UNSPACED));
        assert_status(&app, "fixed 0 files");
    }

    // Unix-only: the test makes the file read-only through Unix permission bits.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn ac_77_fr_90_unwritable_file_is_named_in_the_status_line() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = Tmp::new("ac_77");
        let mut app = fix_app(&tmp, TARGET_ALL);
        let path = tmp.0.join("a.md");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        // AC-77 holds for a user who is not root; root can write a read-only file.
        if std::fs::OpenOptions::new().append(true).open(&path).is_ok() {
            return;
        }
        ch(&mut app, 'F');
        ch(&mut app, 'y');
        assert_status(&app, "cannot fix ./a.md: Permission denied");
        assert_eq!(tmp.read("a.md").as_deref(), Some(UNSPACED));
    }

    // Unix-only, as AC-77.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn fr_90_other_files_are_still_fixed_and_the_first_failure_is_shown() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = Tmp::new("fr_90_others");
        let mut app = fix_app(&tmp, TARGET_ALL);
        tmp.write("b.md", UNSPACED).write("c.md", UNSPACED);
        for file in ["a.md", "c.md"] {
            let mode = std::fs::Permissions::from_mode(0o444);
            std::fs::set_permissions(tmp.0.join(file), mode).unwrap();
        }
        let path = tmp.0.join("a.md");
        if std::fs::OpenOptions::new().append(true).open(&path).is_ok() {
            return;
        }
        ch(&mut app, 'F');
        ch(&mut app, 'y');
        assert_status(&app, "cannot fix ./a.md: Permission denied");
        assert!(!status(&app).contains("c.md"), "{}", status(&app));
        assert_eq!(tmp.read("b.md").as_deref(), Some(SPACED));
        assert_eq!(tmp.read("c.md").as_deref(), Some(UNSPACED));
    }
}
