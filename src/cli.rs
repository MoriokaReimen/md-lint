//! The command-line layer: argument parsing, printing and exit codes (spec `cui`,
//! contract C-3 to C-28). All process I/O of a lint run happens here and in [`crate::runner`].

use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use ratatui::crossterm::event::{self, Event, KeyEventKind};

use crate::config::Config;
use crate::finding::Severity;
use crate::rules;
use crate::runner::{self, Outcome, Settings};
use crate::todo;
use crate::tui::App;

/// The usage line printed by the usage error (spec `cui` FR-6) and at the top of the help.
const USAGE: &str = "Usage: md-lint [OPTIONS] [PATH]...";

/// The configuration file used when `--config` is not given (contract C-24).
const DEFAULT_CONFIG: &str = ".md-lint.toml";

/// The command line of md-lint (spec `cui` FR-1).
#[derive(Debug, Parser)]
#[command(name = "md-lint", bin_name = "md-lint", version = crate::VERSION, about = None, long_about = None)]
pub struct Args {
    /// Configuration file (default: .md-lint.toml in the current directory)
    #[arg(long, value_name = "FILE")]
    pub config: Option<String>,

    /// Run only this rule; may be given more than once
    #[arg(long = "rule", value_name = "RULE-ID")]
    pub rules: Vec<String>,

    /// Write the findings to todo-<time>.md as a task list
    #[arg(long)]
    pub todo: bool,

    /// Write the task list to FILE instead of todo-<time>.md
    #[arg(long, value_name = "FILE")]
    pub todo_file: Option<String>,

    /// Fix the findings that have one safe repair in the input files, then lint
    #[arg(long)]
    pub fix: bool,

    /// Print every rule ID and exit
    #[arg(long)]
    pub list_rules: bool,

    /// Open the terminal user interface
    #[arg(long)]
    pub tui: bool,

    /// Write the default configuration file and exit
    #[arg(long)]
    pub init: bool,

    /// Files to lint, or directories to search for .md files
    #[arg(value_name = "PATH")]
    pub paths: Vec<String>,
}

/// Parses the process arguments and runs the selected mode: lint, rule list or TUI.
/// Help, version and argument errors are handled by clap (exit code 0 or 2).
///
/// Returns the process exit code (contract C-19 to C-21).
pub async fn run() -> ExitCode {
    let args = Args::parse();
    match execute(args).await {
        Ok(code) => code,
        Err(message) => {
            eprintln!("md-lint: {message}");
            ExitCode::from(2)
        }
    }
}

/// Runs the mode `args` selects. An `Err` is a message to print after `md-lint: ` with
/// exit code 2.
async fn execute(args: Args) -> Result<ExitCode, String> {
    if args.tui {
        return run_tui(args);
    }
    if args.init {
        return write_default_config(args.config.as_deref().unwrap_or(DEFAULT_CONFIG));
    }
    let config = load_config(args.config.as_deref())?;
    if args.list_rules {
        print!("{}", rule_list(&config));
        return Ok(ExitCode::SUCCESS);
    }
    lint_run(args, config).await
}

/// Runs a lint run with `config`: fixes the files first with `--fix` (spec `auto-fix`
/// FR-1), prints the findings and writes the TODO file and a missing configuration file.
///
/// # Errors
/// Returns the message of a bad argument, of a rule that cannot be prepared, or of a
/// TODO or configuration file that cannot be written.
async fn lint_run(args: Args, config: Config) -> Result<ExitCode, String> {
    check_lint_args(&args)?;
    let mut settings = Settings {
        config,
        only: args.rules,
    };
    settings.prepare()?;
    let fix_failed = args.fix && !fix_files(&args.paths, &settings);
    let outcome = runner::lint(&args.paths, Arc::new(settings)).await;
    let code = report(&outcome);
    write_todo(args.todo, args.todo_file, &outcome)?;
    if fix_failed {
        // Exit code 2 (auto-fix FR-10), so no configuration file is created (init FR-8).
        return Ok(ExitCode::from(2));
    }
    create_missing_config(args.config.is_some(), &outcome)?;
    Ok(code)
}

/// Fixes the files `paths` expand to, only those `target` selects (contract C-39), before the lint (spec
/// `auto-fix` FR-1, FR-2). Prints `md-lint: fixed <path> (<n> fixes)` for each file
/// written (FR-9) and `md-lint: <path>: <reason>` for each that cannot be written
/// (FR-10) to stderr. Returns whether every fixed file was written.
fn fix_files(paths: &[String], settings: &Settings) -> bool {
    let mut written = true;
    for path in runner::files(Path::new(""), paths) {
        if !settings.config.selects(&path) {
            continue;
        }
        match runner::fix_file(Path::new(""), &path, settings) {
            Ok(0) => {}
            Ok(fixes) => eprintln!("md-lint: fixed {path} ({fixes} fixes)"),
            Err(reason) => {
                eprintln!("md-lint: {path}: {reason}");
                written = false;
            }
        }
    }
    written
}

/// Checks the arguments of a lint run: every `--rule` names a known rule and at least one
/// PATH is given (spec `cui`).
///
/// # Errors
/// Returns `unknown rule '<id>'` or the usage error `no input paths`, in that order.
fn check_lint_args(args: &Args) -> Result<(), String> {
    if let Some(id) = args.rules.iter().find(|id| rules::find(id).is_none()) {
        return Err(format!("unknown rule '{id}'"));
    }
    if args.paths.is_empty() {
        return Err(format!("no input paths\n{USAGE}"));
    }
    Ok(())
}

/// After a lint run without `--config` (`config_given` false) whose exit code is 0 or 1,
/// writes the default configuration to `.md-lint.toml` when it is missing (spec `init`
/// FR-8 to FR-10). The exit code of the run stays unchanged.
///
/// # Errors
/// Returns `.md-lint.toml: <reason>` when the file cannot be written (FR-11).
fn create_missing_config(config_given: bool, outcome: &Outcome) -> Result<(), String> {
    if config_given || exit_code(outcome) == 2 || Path::new(DEFAULT_CONFIG).exists() {
        return Ok(());
    }
    write_default_config(DEFAULT_CONFIG).map(drop)
}

/// Writes the TODO file when `--todo` or `--todo-file` asks for one (spec `todo-output`
/// FR-1, FR-2, FR-9). `--todo-file` implies `--todo`.
///
/// # Errors
/// Returns `<file>: <reason>` when the file cannot be written (FR-7).
fn write_todo(todo: bool, todo_file: Option<String>, outcome: &Outcome) -> Result<(), String> {
    let Some(file) = todo_file.or(todo.then(todo::default_file_name)) else {
        return Ok(());
    };
    std::fs::write(&file, todo::render(&outcome.findings))
        .map_err(|error| format!("{file}: {}", runner::io_reason(&error)))
}

/// The first option on the command line that `--tui` cannot be combined with (spec `tui`
/// FR-3): `--rule`, `--todo`, `--todo-file` or `--fix`, also in the `--option=value` form.
fn tui_conflict(args: impl Iterator<Item = String>) -> Option<String> {
    args.take_while(|arg| arg != "--")
        .filter_map(|arg| arg.split('=').next().map(str::to_string))
        .find(|arg| matches!(arg.as_str(), "--rule" | "--todo" | "--todo-file" | "--fix"))
}

/// Runs TUI mode (spec `cui` FR-8, spec `tui` FR-1 to FR-8) and returns exit code 0
/// after the user quits.
///
/// # Errors
/// Returns the message of FR-3, of an invalid configuration (FR-6), of
/// FR-2, or of a terminal I/O failure, in that order of checks.
fn run_tui(args: Args) -> Result<ExitCode, String> {
    if !args.rules.is_empty() || args.todo || args.todo_file.is_some() || args.fix {
        let option = tui_conflict(std::env::args().skip(1)).unwrap_or_default();
        return Err(format!("--tui cannot be combined with {option}"));
    }
    let mut app = App::new(args.config.as_deref(), Path::new(""), args.paths)?;
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err("--tui needs a terminal".to_string());
    }
    // `init` enters the alternate screen and raw mode and installs a panic hook that
    // restores the terminal (FR-7).
    let mut terminal = ratatui::init();
    let result = tui_loop(&mut terminal, &mut app);
    ratatui::restore();
    result
        .map(|()| ExitCode::SUCCESS)
        .map_err(|error| runner::io_reason(&error))
}

/// Draws the TUI and feeds it key presses until the user quits. The short poll timeout
/// lets a finished lint run show up without a key press (spec `tui` FR-28).
fn tui_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> std::io::Result<()> {
    while app.is_running() {
        app.poll();
        terminal.draw(|frame| app.draw(frame))?;
        if !event::poll(Duration::from_millis(100))? {
            continue;
        }
        if let Event::Key(key) = event::read()?
            && key.kind != KeyEventKind::Release
        {
            app.handle_key(key);
        }
    }
    Ok(())
}

/// The configuration `--init` writes: the repository's `.md-lint.toml`, embedded at build
/// time (spec `init` FR-3).
pub fn default_config() -> &'static str {
    include_str!("../.md-lint.toml")
}

/// Writes [`default_config`] to `file` without overwriting it (spec `init` FR-1, FR-2) and
/// returns exit code 0.
///
/// # Errors
/// Returns `<file>: already exists` when `file` exists (FR-4) and `<file>: <reason>` when
/// it cannot be written (FR-5).
fn write_default_config(file: &str) -> Result<ExitCode, String> {
    let created = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .and_then(|mut handle| handle.write_all(default_config().as_bytes()));
    match created {
        Ok(()) => {
            eprintln!("md-lint: created {file}");
            Ok(ExitCode::SUCCESS)
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            Err(format!("{file}: already exists"))
        }
        Err(error) => Err(format!("{file}: {}", runner::io_reason(&error))),
    }
}

/// Loads the configuration (contract C-24, C-25, C-27). `path` is the `--config` value.
///
/// # Errors
/// Returns `<file>: <reason>` when a named file cannot be read and
/// `<file>: invalid config: <detail>` when it is not a valid configuration.
pub fn load_config(path: Option<&str>) -> Result<Config, String> {
    let file = path.unwrap_or(DEFAULT_CONFIG);
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if path.is_none() && error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Config::default());
        }
        Err(error) => return Err(format!("{file}: {}", runner::io_reason(&error))),
    };
    let mut config =
        Config::parse(&text).map_err(|detail| format!("{file}: invalid config: {detail}"))?;
    config.dir = Path::new(file)
        .parent()
        .unwrap_or(Path::new(""))
        .to_path_buf();
    Ok(config)
}

/// The `--list-rules` output: every rule ID on its own line, with ` (disabled)` after a
/// rule the configuration disables (spec `cui` FR-4, FR-5).
pub fn rule_list(config: &Config) -> String {
    let line = |(id, rule): (&&str, &crate::config::RuleConfig)| {
        let mark = if rule.enabled { "" } else { " (disabled)" };
        format!("{id}{mark}\n")
    };
    config.rules.iter().map(line).collect()
}

/// The exit code of a run (contract C-19 to C-21).
pub fn exit_code(outcome: &Outcome) -> u8 {
    if !outcome.errors.is_empty() {
        2
    } else if outcome
        .findings
        .iter()
        .any(|finding| finding.severity == Severity::Error)
    {
        1
    } else {
        0
    }
}

/// Prints the findings to stdout and the runtime errors to stderr, and returns the exit code.
fn report(outcome: &Outcome) -> ExitCode {
    let mut stdout = std::io::stdout().lock();
    for finding in &outcome.findings {
        // A closed stdout (e.g. `md-lint | head`) must not turn into a panic.
        let _ = writeln!(stdout, "{finding}");
    }
    for error in &outcome.errors {
        eprintln!("md-lint: {error}");
    }
    ExitCode::from(exit_code(outcome))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;

    #[test]
    fn fr_1_clap_definition_is_consistent() {
        use clap::CommandFactory;
        Args::command().debug_assert();
    }

    #[test]
    fn fr_2_usage_line_matches_clap() {
        use clap::CommandFactory;
        let usage = Args::command().render_usage().to_string();
        assert_eq!(usage, USAGE);
    }

    #[test]
    fn fr_4_rule_list_is_every_id_in_order() {
        let list = rule_list(&Config::default());
        let lines: Vec<_> = list.lines().collect();
        let ids: Vec<_> = rules::all().iter().map(|rule| rule.id()).collect();
        assert_eq!(lines, ids);
        assert!(list.ends_with('\n'));
    }

    #[test]
    fn fr_5_rule_list_marks_disabled_rules() {
        let config = Config::parse("[rules.secret-pattern]\nenabled = false\n").unwrap();
        let list = rule_list(&config);
        assert!(list.contains("\nsecret-pattern (disabled)\n"));
        assert_eq!(list.matches("(disabled)").count(), 1);
    }

    #[test]
    fn init_fr_3_default_config_is_the_repository_file() {
        let repo = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.md-lint.toml"));
        assert_eq!(default_config(), repo);
    }

    #[test]
    fn init_fr_3_default_config_is_valid_and_enables_every_rule() {
        let config = Config::parse(default_config()).unwrap();
        assert_eq!(rule_list(&config), rule_list(&Config::default()));
    }

    #[test]
    fn tui_fr_3_first_conflicting_option() {
        let conflict = |args: &[&str]| tui_conflict(args.iter().map(|arg| arg.to_string()));
        let first = conflict(&["--todo-file=t.md", "--tui", "--rule", "x", "--todo"]);
        assert_eq!(first.as_deref(), Some("--todo-file"));
        assert_eq!(conflict(&["--tui", "--", "--todo"]), None);
    }

    #[test]
    fn tui_fr_3_fix_is_a_conflicting_option() {
        let conflict = |args: &[&str]| tui_conflict(args.iter().map(|arg| arg.to_string()));
        assert_eq!(conflict(&["--tui", "--fix"]).as_deref(), Some("--fix"));
        let first = conflict(&["--fix", "--tui", "--todo"]);
        assert_eq!(first.as_deref(), Some("--fix"));
        let first = conflict(&["--tui", "--rule", "x", "--fix"]);
        assert_eq!(first.as_deref(), Some("--rule"));
    }

    #[test]
    fn auto_fix_fr_1_fix_option_is_a_flag() {
        let args = Args::try_parse_from(["md-lint", "--fix", "a.md"]).unwrap();
        assert_eq!(args.paths, ["a.md"]);
        assert!(Args::try_parse_from(["md-lint", "--fix=1", "a.md"]).is_err());
    }

    #[test]
    fn c_19_c_20_c_21_exit_code() {
        let doc = Document::new(0, "a.md", "x\n");
        let mut outcome = Outcome::default();
        assert_eq!(exit_code(&outcome), 0);
        outcome
            .findings
            .push(doc.finding(1, 1, Severity::Warning, "w"));
        assert_eq!(exit_code(&outcome), 0);
        outcome
            .findings
            .push(doc.finding(1, 1, Severity::Error, "e"));
        assert_eq!(exit_code(&outcome), 1);
        outcome
            .errors
            .push("nope.md: No such file or directory".to_string());
        assert_eq!(exit_code(&outcome), 2);
    }
}
