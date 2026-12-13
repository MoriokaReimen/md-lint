//! Integration tests for spec `todo-output` (`--todo`, `--todo-file`).

mod common;

use common::{Run, Sandbox, out};
use regex::Regex;

const A_BAD: &str = "# A\n### B\n";
const A_FINDING: &str = "a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n";
const A_TODO: &str = "# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n";
const NO_FINDINGS: &str = "# md-lint TODO\n\nNo findings.\n";

/// Names of the files directly in the sandbox that match `pattern`, sorted.
fn names_matching(sandbox: &Sandbox, pattern: &str) -> Vec<String> {
    let pattern = Regex::new(pattern).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(sandbox.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| pattern.is_match(name))
        .collect();
    names.sort();
    names
}

/// The content of the one TODO file `todo-<time>.md` of FR-1 (the time is unknown, so the
/// file is found by name); panics unless exactly one such file exists.
fn todo_file(sandbox: &Sandbox) -> String {
    let names = names_matching(sandbox, r"^todo-\d{8}T\d{6}\.md$");
    assert_eq!(
        names.len(),
        1,
        "expected one todo-<time>.md, found {names:?}"
    );
    sandbox.read(&names[0]).unwrap()
}

/// Files matching `todo-*.md` (AC-4, AC-8: none may exist).
fn todo_globbed(sandbox: &Sandbox) -> Vec<String> {
    names_matching(sandbox, r"^todo-.*\.md$")
}

#[test]
fn ac_1_todo_writes_todo_time_md_and_keeps_stdout_and_exit_code() {
    let sandbox = Sandbox::new("todo_output_ac_1");
    sandbox.write("a.md", A_BAD);
    let run = sandbox.run(&["--rule", "heading-hierarchy", "--todo", "a.md"]);
    assert_eq!(run, out(A_FINDING, 1));
    assert_eq!(todo_file(&sandbox), A_TODO);
    assert_eq!(sandbox.read("todo.md"), None);
}

#[test]
fn ac_2_groups_findings_by_file_and_skips_clean_files() {
    let sandbox = Sandbox::new("todo_output_ac_2");
    sandbox
        .write("a.md", A_BAD)
        .write("b.md", "# A\n##\n#### C\n")
        .write("c.md", "# C\n");
    let run = sandbox.run(&[
        "--rule",
        "heading-hierarchy",
        "--todo",
        "a.md",
        "b.md",
        "c.md",
    ]);
    // The AC states only the exit code; stdout follows from FR-6 and contract C-13/C-17.
    let stdout = format!(
        "{A_FINDING}b.md:2:1: error: empty heading [heading-hierarchy]\nb.md:3:1: error: heading level skipped (2 -> 4) [heading-hierarchy]\n"
    );
    assert_eq!(run, out(&stdout, 1));
    assert_eq!(
        todo_file(&sandbox),
        "# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n\n## b.md\n\n- [ ] b.md:2:1: error: empty heading [heading-hierarchy]\n- [ ] b.md:3:1: error: heading level skipped (2 -> 4) [heading-hierarchy]\n"
    );
}

#[test]
fn ac_3_no_findings_writes_no_findings() {
    let sandbox = Sandbox::new("todo_output_ac_3");
    sandbox.write("a.md", "# A\n## B\n");
    let run = sandbox.run(&["--rule", "heading-hierarchy", "--todo", "a.md"]);
    assert_eq!(run, out("", 0));
    assert_eq!(todo_file(&sandbox), NO_FINDINGS);
}

#[test]
fn ac_4_todo_file_writes_to_named_file_only() {
    let sandbox = Sandbox::new("todo_output_ac_4");
    sandbox.write("a.md", A_BAD);
    std::fs::create_dir(sandbox.path().join("out")).unwrap();
    let run = sandbox.run(&[
        "--rule",
        "heading-hierarchy",
        "--todo-file",
        "out/tasks.md",
        "a.md",
    ]);
    assert_eq!(run, out(A_FINDING, 1));
    assert_eq!(sandbox.read("out/tasks.md").as_deref(), Some(A_TODO));
    assert_eq!(todo_globbed(&sandbox), Vec::<String>::new());
}

#[test]
fn ac_5_existing_todo_file_is_overwritten() {
    let sandbox = Sandbox::new("todo_output_ac_5");
    sandbox
        .write("out.md", "old\n")
        .write("a.md", "# A\n## B\n");
    let run = sandbox.run(&[
        "--rule",
        "heading-hierarchy",
        "--todo-file",
        "out.md",
        "a.md",
    ]);
    assert_eq!(run, out("", 0));
    assert_eq!(sandbox.read("out.md").as_deref(), Some(NO_FINDINGS));
}

#[test]
fn ac_6_unwritable_todo_file_reports_error_and_exits_2() {
    let sandbox = Sandbox::new("todo_output_ac_6");
    sandbox.write("a.md", A_BAD);
    let run = sandbox.run(&[
        "--rule",
        "heading-hierarchy",
        "--todo-file",
        "missing/todo.md",
        "a.md",
    ]);
    assert_eq!(
        run,
        Run {
            stdout: A_FINDING.to_string(),
            stderr: "md-lint: missing/todo.md: No such file or directory\n".to_string(),
            code: Some(2),
        }
    );
    assert!(!sandbox.path().join("missing").exists());
}

#[test]
fn ac_7_todo_file_written_despite_runtime_error() {
    let sandbox = Sandbox::new("todo_output_ac_7");
    sandbox.write("a.md", A_BAD);
    let run = sandbox.run(&["--rule", "heading-hierarchy", "--todo", "a.md", "nope.md"]);
    // The AC does not state stdout; it follows from FR-6 and contract C-22 (a.md is still linted).
    assert_eq!(
        run,
        Run {
            stdout: A_FINDING.to_string(),
            stderr: "md-lint: nope.md: No such file or directory\n".to_string(),
            code: Some(2),
        }
    );
    assert_eq!(todo_file(&sandbox), A_TODO);
}

#[test]
fn ac_8_no_todo_file_without_the_options() {
    let sandbox = Sandbox::new("todo_output_ac_8");
    sandbox.write("a.md", A_BAD);
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    assert_eq!(run, out(A_FINDING, 1));
    assert_eq!(todo_globbed(&sandbox), Vec::<String>::new());
    assert_eq!(sandbox.read("todo.md"), None);
}

#[test]
fn ac_9_fr_10_default_config_excludes_todo_files() {
    let sandbox = Sandbox::empty("todo_output_ac_9");
    let init = sandbox.run(&["--init"]);
    assert_eq!(init.code, Some(0), "{init:?}");
    sandbox
        .write("a.md", "# A\n## B\n")
        .write("todo-20261213T102030.md", A_BAD);
    let run = sandbox.run(&["--rule", "heading-hierarchy", "."]);
    assert_eq!(run, out("", 0));
}
