//! Finds the input files and lints them in parallel (contract C-3 to C-7, C-34 to C-38).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::sync::Semaphore;

use crate::config::{Config, RuleConfig};
use crate::document::Document;
use crate::finding::{self, Finding};
use crate::fix::fix_text;
use crate::rules::{self, Rule, Summary};

/// What a run lints with: the configuration and the `--rule` selection.
#[derive(Clone, Default)]
pub struct Settings {
    /// The configuration, edited by [`Settings::prepare`].
    pub config: Config,
    /// The `--rule` IDs (contract C-11). Empty means every enabled rule.
    pub only: Vec<String>,
}

impl Settings {
    /// The rules that run, in ID order: those named by `--rule`, enabled or not
    /// (contract C-28), or else every enabled rule (contract C-10).
    pub fn active(&self) -> Vec<&'static dyn Rule> {
        let selected = |rule: &&'static dyn Rule| {
            if self.only.is_empty() {
                self.config
                    .rules
                    .get(rule.id())
                    .is_some_and(|config| config.enabled)
            } else {
                self.only.iter().any(|id| id == rule.id())
            }
        };
        rules::all().iter().copied().filter(selected).collect()
    }

    /// Runs [`Rule::prepare`] of every active rule.
    ///
    /// # Errors
    /// Returns the first rule's error message; the caller prints it as `md-lint: <message>`
    /// and exits with code 2 without linting.
    pub fn prepare(&mut self) -> Result<(), String> {
        // A snapshot, so a rule can read other rules' options while its own is edited.
        let all = self.config.clone();
        for rule in self.active() {
            if let Some(config) = self.config.rules.get_mut(rule.id()) {
                rule.prepare(config, &all)?;
            }
        }
        Ok(())
    }

    /// The configuration of `rule`.
    fn rule_config(&self, rule: &dyn Rule) -> Option<&RuleConfig> {
        self.config.rules.get(rule.id())
    }
}

/// The result of a run.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Every finding, in contract C-17 order.
    pub findings: Vec<Finding>,
    /// Runtime error messages (contract C-22, C-23) without the `md-lint: ` prefix,
    /// in contract C-7 order.
    pub errors: Vec<String>,
    /// Number of files that were read and linted.
    pub files: usize,
}

/// Describes an I/O error without the ` (os error N)` suffix. Not-found and permission
/// errors use the Unix wording on every system, e.g. `No such file or directory`.
pub fn io_reason(error: &std::io::Error) -> String {
    // The contract's wording (C-22, C-25), which Windows words differently.
    match error.kind() {
        std::io::ErrorKind::NotFound => return "No such file or directory".to_string(),
        std::io::ErrorKind::PermissionDenied => return "Permission denied".to_string(),
        _ => {}
    }
    let text = error.to_string();
    match text.rfind(" (os error ") {
        Some(index) => text[..index].to_string(),
        None => text,
    }
}

/// Sets the rule ID of `findings` and applies the configured severity (contract C-26).
fn stamp(mut findings: Vec<Finding>, rule: &dyn Rule, config: &RuleConfig) -> Vec<Finding> {
    for finding in &mut findings {
        finding.rule = rule.id();
        if let Some(severity) = config.severity {
            finding.severity = severity;
        }
    }
    findings
}

/// Runs every active per-file rule on one document. Pure.
pub fn check_document(doc: &Document, settings: &Settings) -> Vec<Finding> {
    let mut findings = Vec::new();
    for rule in settings.active() {
        if let Some(config) = settings.rule_config(rule) {
            findings.extend(stamp(rule.check(doc, config), rule, config));
        }
    }
    findings
}

/// What the active multi-file rules keep of `doc` (contract C-37): its index and path,
/// filled by [`Rule::summarize`] of every active rule. `None` when no active rule has
/// [`Rule::uses_all`], so that nothing of the file is kept. Pure.
pub fn summarize(doc: &Document, settings: &Settings) -> Option<Summary> {
    let active = settings.active();
    if !active.iter().any(|rule| rule.uses_all()) {
        return None;
    }
    let mut summary = Summary::new(doc.index, &doc.path);
    for rule in active {
        if let Some(config) = settings.rule_config(rule) {
            rule.summarize(doc, config, &mut summary);
        }
    }
    Some(summary)
}

/// Runs every active multi-file rule on the summaries of all files of the run
/// (contract C-37). `summaries` is in lint order with `summaries[i].index == i`.
pub fn check_summaries(summaries: &[Summary], settings: &Settings) -> Vec<Finding> {
    let mut findings = Vec::new();
    for rule in settings.active() {
        if let Some(config) = settings.rule_config(rule) {
            findings.extend(stamp(rule.check_all(summaries, config), rule, config));
        }
    }
    findings
}

/// Whether the directory search skips an entry: dot names (C-5), except directories
/// other than `.git` when `dot_dirs` is set (FR-83).
fn skipped(name: &str, is_dir: bool, dot_dirs: bool) -> bool {
    name.starts_with('.') && !(dot_dirs && is_dir && name != ".git")
}

/// Lists the Markdown files under `dir` (contract C-5) as displayed paths (contract C-6),
/// unsorted. `shown` is the displayed path of `dir`. A directory that cannot be read gives
/// an error entry under its own displayed path; the walk goes on with the others.
/// Symbolic links to directories are not followed, so a link cycle cannot repeat files.
/// `dot_dirs` also enters directories whose name starts with `.`, except `.git`
/// (spec `tui` FR-83).
fn walk(
    dir: &Path,
    shown: &str,
    dot_dirs: bool,
    targets: &mut Vec<(String, Result<String, String>)>,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            let message = format!("{shown}: {}", io_reason(&error));
            return targets.push((shown.to_string(), Err(message)));
        }
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if skipped(&name, is_dir, dot_dirs) {
            continue;
        }
        let shown = format!("{shown}/{name}");
        if is_dir {
            walk(&entry.path(), &shown, dot_dirs, targets);
        } else if name.ends_with(".md") {
            targets.push((shown.clone(), Ok(shown)));
        }
    }
}

/// Expands one PATH argument into the files to lint, or the runtime error for it. Files
/// and errors found in a directory are in byte-wise order of their displayed path
/// (contract C-7). `path` is looked up under `base` but displayed without it.
fn expand_path(base: &Path, path: &str, dot_dirs: bool) -> Vec<Result<String, String>> {
    let metadata = match std::fs::metadata(base.join(path)) {
        Ok(metadata) => metadata,
        Err(error) => return vec![Err(format!("{path}: {}", io_reason(&error)))],
    };
    if !metadata.is_dir() {
        return vec![Ok(path.to_string())];
    }
    let shown = match path.trim_end_matches('/') {
        "" => path,
        trimmed => trimmed,
    };
    let mut targets = Vec::new();
    walk(
        &base.join(path),
        shown.trim_end_matches('/'),
        dot_dirs,
        &mut targets,
    );
    targets.sort_by(|a, b| a.0.cmp(&b.0));
    targets.into_iter().map(|(_, target)| target).collect()
}

/// Expands the PATH arguments in command-line order (contract C-7).
fn expand(base: &Path, paths: &[String], dot_dirs: bool) -> Vec<Result<String, String>> {
    paths
        .iter()
        .flat_map(|path| expand_path(base, path, dot_dirs))
        .collect()
}

/// The files the PATH arguments expand to, in contract C-7 order, as displayed paths
/// (contract C-6). A PATH that does not exist or a directory that cannot be read adds
/// nothing. Files that `target` does not select (contract C-39) are listed too (spec `tui` FR-74).
pub fn files(base: &Path, paths: &[String]) -> Vec<String> {
    expand(base, paths, false).into_iter().flatten().collect()
}

/// [`files`] in TUI mode (spec `tui` FR-83): the search of a directory also enters
/// directories whose name starts with `.`; files whose name starts with `.` are still
/// skipped. Order and displayed paths are as in [`files`].
pub fn tui_files(base: &Path, paths: &[String]) -> Vec<String> {
    expand(base, paths, true).into_iter().flatten().collect()
}

/// Fixes the file `path` under `base` in place (spec `auto-fix` FR-2 to FR-8) with
/// `settings` (already prepared). Returns the number of fixes made; with zero fixes the
/// file is not written. A file that cannot be read as UTF-8 has zero fixes: the lint
/// run that follows reports it.
///
/// # Errors
/// Returns the reason (see [`io_reason`]) when the fixed file cannot be written.
pub fn fix_file(base: &Path, path: &str, settings: &Settings) -> Result<usize, String> {
    let file = base.join(path);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Ok(0);
    };
    let (fixed, fixes) = fix_text(&text, settings);
    if fixes > 0 {
        // Written in place, so a read-only file fails (FR-10).
        std::fs::write(&file, fixed).map_err(|error| io_reason(&error))?;
    }
    Ok(fixes)
}

/// False for a file that `target` does not select: it is neither linted nor counted
/// (contract C-39). An error (contract C-22) is always kept, so it is reported.
fn linted(target: &Result<String, String>, config: &Config) -> bool {
    target.as_ref().map_or(true, |path| config.selects(path))
}

/// Reads and lints one target, and returns its summary (see [`summarize`]) and per-file
/// findings; the document itself is dropped. At most as many targets as the semaphore has permits are
/// in progress at once (contract C-36).
async fn lint_target(
    base: PathBuf,
    index: usize,
    target: Result<String, String>,
    settings: Arc<Settings>,
    permits: Arc<Semaphore>,
) -> Result<(Option<Summary>, Vec<Finding>), String> {
    let path = target?;
    // The semaphore is never closed, so acquiring only fails if that invariant breaks.
    let _permit = permits
        .acquire()
        .await
        .map_err(|error| format!("{path}: {error}"))?;
    let bytes = tokio::fs::read(base.join(&path))
        .await
        .map_err(|error| format!("{path}: {}", io_reason(&error)))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{path}: invalid UTF-8"))?;
    let shown = path.clone();
    let task = tokio::task::spawn_blocking(move || {
        let doc = Document::new(index, &shown, &text);
        (summarize(&doc, &settings), check_document(&doc, &settings))
    });
    task.await.map_err(|error| format!("{path}: {error}"))
}

/// Lints `paths` with `settings` (already prepared) and returns the sorted outcome.
///
/// Files are read with `tokio::fs` and linted in `spawn_blocking` tasks (contract C-35);
/// results are collected in lint order, so the outcome does not depend on scheduling
/// (contract C-38).
pub async fn lint(paths: &[String], settings: Arc<Settings>) -> Outcome {
    lint_in(Path::new(""), paths, settings, false).await
}

/// [`lint`] with every PATH looked up under `base` (empty for the current directory).
/// Only the files that `target` selects are linted (contract C-39).
/// Paths in findings and error messages stay as given, without `base` (spec `tui` FR-28).
/// `dot_dirs` also searches directories whose name starts with `.` (spec `tui` FR-83).
pub async fn lint_in(
    base: &Path,
    paths: &[String],
    settings: Arc<Settings>,
    dot_dirs: bool,
) -> Outcome {
    let parallelism = std::thread::available_parallelism().map_or(1, usize::from);
    let permits = Arc::new(Semaphore::new(parallelism));
    let tasks: Vec<_> = expand(base, paths, dot_dirs)
        .into_iter()
        .filter(|target| linted(target, &settings.config))
        .enumerate()
        .map(|(index, target)| {
            tokio::spawn(lint_target(
                base.to_path_buf(),
                index,
                target,
                settings.clone(),
                permits.clone(),
            ))
        })
        .collect();
    let mut outcome = Outcome::default();
    let mut summaries = Vec::new();
    for task in tasks {
        match task.await {
            Ok(Ok((summary, mut findings))) => {
                // Number the files by their place among the readable files, so that
                // `summaries[i].index == i` holds in `check_all`. The order stays contract C-7.
                let index = outcome.files;
                outcome.files += 1;
                findings.iter_mut().for_each(|finding| finding.file = index);
                outcome.findings.extend(findings);
                summaries.extend(summary.map(|summary| Summary { index, ..summary }));
            }
            Ok(Err(message)) => outcome.errors.push(message),
            Err(error) => outcome.errors.push(error.to_string()),
        }
    }
    outcome
        .findings
        .extend(check_summaries(&summaries, &settings));
    finding::sort(&mut outcome.findings);
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Severity;

    #[test]
    fn c_10_every_rule_is_active_by_default() {
        assert_eq!(Settings::default().active().len(), rules::all().len());
    }

    #[test]
    fn c_11_only_named_rules_run() {
        let settings = Settings {
            only: vec!["word-lint".to_string()],
            ..Settings::default()
        };
        let ids: Vec<_> = settings.active().iter().map(|rule| rule.id()).collect();
        assert_eq!(ids, ["word-lint"]);
    }

    #[test]
    fn c_26_disabled_rule_is_not_active() {
        let config = Config::parse("[rules.word-lint]\nenabled = false\n").unwrap();
        let settings = Settings {
            config,
            only: Vec::new(),
        };
        assert!(
            settings
                .active()
                .iter()
                .all(|rule| rule.id() != "word-lint")
        );
    }

    #[test]
    fn c_28_rule_option_runs_a_disabled_rule() {
        let config = Config::parse("[rules.word-lint]\nenabled = false\n").unwrap();
        let settings = Settings {
            config,
            only: vec!["word-lint".to_string()],
        };
        assert_eq!(settings.active().len(), 1);
    }

    #[test]
    fn c_26_stamp_sets_rule_and_overrides_severity() {
        let doc = Document::new(0, "a.md", "x\n");
        let rule = rules::all()[0];
        let mut config = RuleConfig::defaults(rule);
        let found = vec![doc.finding(1, 1, Severity::Warning, "m")];
        let kept = stamp(found.clone(), rule, &config);
        assert_eq!(
            (kept[0].rule, kept[0].severity),
            (rule.id(), Severity::Warning)
        );
        config.severity = Some(Severity::Error);
        assert_eq!(stamp(found, rule, &config)[0].severity, Severity::Error);
    }

    /// The default settings with `--rule <id>` for every ID of `only`.
    fn only(only: &[&str]) -> Settings {
        Settings {
            only: only.iter().map(|id| id.to_string()).collect(),
            ..Settings::default()
        }
    }

    /// A file with one heading, one link and a section body of 120 characters.
    fn summarized() -> Document {
        let text = format!("# A\n\n[x](#nope)\n\n{}\n", "x".repeat(120));
        Document::new(4, "docs/a.md", &text)
    }

    #[test]
    fn c_37_summarize_is_none_without_a_multi_file_rule() {
        let settings = only(&["heading-hierarchy"]);
        assert!(summarize(&summarized(), &settings).is_none());
        let settings = only(&["heading-hierarchy", "word-lint"]);
        assert!(summarize(&summarized(), &settings).is_none());
    }

    #[test]
    fn c_37_summarize_is_none_when_the_multi_file_rules_are_disabled() {
        let text = "[rules.duplicate-section]\nenabled = false\n\
                    [rules.link-integrity]\nenabled = false\n";
        let settings = Settings {
            config: Config::parse(text).unwrap(),
            only: Vec::new(),
        };
        assert!(summarize(&summarized(), &settings).is_none());
    }

    #[test]
    fn c_37_summarize_with_the_default_settings_fills_every_part() {
        let summary = summarize(&summarized(), &Settings::default()).unwrap();
        assert_eq!((summary.index, summary.path.as_str()), (4, "docs/a.md"));
        assert_eq!(summary.slugs.iter().collect::<Vec<_>>(), ["a"]);
        assert_eq!(summary.links, [(3, 1, "#nope".to_string())]);
        assert_eq!(summary.sections.len(), 1);
        assert_eq!(summary.sections[0].0, 1);
    }

    #[test]
    fn c_11_c_37_summarize_runs_only_the_active_rules() {
        let settings = only(&["duplicate-section"]);
        let summary = summarize(&summarized(), &settings).unwrap();
        assert_eq!((summary.index, summary.path.as_str()), (4, "docs/a.md"));
        assert_eq!(summary.sections.len(), 1);
        assert!(summary.slugs.is_empty());
        assert!(summary.links.is_empty());

        let settings = only(&["link-integrity"]);
        let summary = summarize(&summarized(), &settings).unwrap();
        assert_eq!(summary.links.len(), 1);
        assert!(summary.sections.is_empty());
    }

    #[test]
    fn c_37_check_summaries_gives_the_multi_file_findings() {
        let settings = only(&["link-integrity"]);
        let doc = Document::new(0, "a.md", "# A\n\n[x](#nope)\n");
        let summaries = [summarize(&doc, &settings).unwrap()];
        let mut expected = doc.finding(3, 1, Severity::Error, "anchor not found: #nope");
        expected.rule = "link-integrity";
        assert_eq!(check_summaries(&summaries, &settings), [expected]);
        assert_eq!(check_summaries(&[], &settings), []);
    }

    #[test]
    fn c_13_summary_finding_equals_document_finding() {
        let doc = Document::new(7, "docs/a.md", "x\n");
        let summary = rules::Summary::new(7, "docs/a.md");
        for (line, column, severity) in [(1, 1, Severity::Warning), (12, 34, Severity::Error)] {
            assert_eq!(
                summary.finding(line, column, severity, "m".to_string()),
                doc.finding(line, column, severity, "m")
            );
        }
    }

    #[test]
    fn io_reason_drops_the_os_error_suffix() {
        let error = std::io::Error::from_raw_os_error(2);
        assert_eq!(io_reason(&error), "No such file or directory");
        assert_eq!(io_reason(&std::io::Error::other("plain")), "plain");
    }

    /// A temporary directory unique to one test; removed on drop.
    struct Tmp(PathBuf);

    impl Tmp {
        fn new(name: &str, files: &[&str]) -> Tmp {
            let dir =
                std::env::temp_dir().join(format!("md-lint-runner-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            for file in files {
                let path = dir.join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "# A\n").unwrap();
            }
            std::fs::create_dir_all(&dir).unwrap();
            Tmp(dir)
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const DOT_FILES: [&str; 8] = [
        "a.md",
        ".hidden.md",
        ".docs/b.md",
        ".docs/.c.md",
        ".docs/.deep/d.md",
        ".git/c.md",
        ".docs/.git/e.md",
        ".github/f.md",
    ];

    #[test]
    fn fr_83_tui_walk_enters_dot_directories_but_skips_dot_files_and_git() {
        let tmp = Tmp::new("fr_83_tui", &DOT_FILES);
        assert_eq!(
            tui_files(&tmp.0, &[".".to_string()]),
            [
                "./.docs/.deep/d.md",
                "./.docs/b.md",
                "./.github/f.md",
                "./a.md"
            ]
        );
        assert_eq!(
            tui_files(&tmp.0, &["a.md".to_string(), ".docs/".to_string()]),
            ["a.md", ".docs/.deep/d.md", ".docs/b.md"]
        );
    }

    #[test]
    fn fr_83_tui_walk_lists_a_named_dot_file_like_files() {
        let tmp = Tmp::new("fr_83_named", &DOT_FILES);
        assert_eq!(
            tui_files(&tmp.0, &[".hidden.md".to_string()]),
            [".hidden.md"]
        );
    }

    #[test]
    fn fr_83_c_5_plain_walk_still_skips_dot_directories() {
        let tmp = Tmp::new("fr_83_plain", &DOT_FILES);
        assert_eq!(files(&tmp.0, &[".".to_string()]), ["./a.md"]);
    }
}
