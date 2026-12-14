//! Integration tests for spec `target` (the `target` configuration key).

mod common;

use common::{Run, Sandbox, out};

/// The content of each named file unless an AC says otherwise.
const BAD: &str = "# A\n### B\n";
/// `<hh>` of the acceptance criteria.
const HH: &str = "error: heading level skipped (1 -> 3) [heading-hierarchy]";
const RULE: [&str; 2] = ["--rule", "heading-hierarchy"];

/// A sandbox with `.md-lint.toml` = `config` (taken as is: spec target is exempt from
/// contract C-43) and each of `files` = [`BAD`].
fn sandbox(name: &str, config: &str, files: &[&str]) -> Sandbox {
    let sandbox = Sandbox::empty(name);
    sandbox.write(".md-lint.toml", config);
    for file in files {
        sandbox.write(file, BAD);
    }
    sandbox
}

/// The files of AC-4.
const TREE: [&str; 3] = ["a.md", "docs/b.md", "docs/sub/c.md"];

/// `md-lint --rule heading-hierarchy <args>`.
fn lint(sandbox: &Sandbox, args: &[&str]) -> Run {
    let args: Vec<&str> = RULE.iter().chain(args).copied().collect();
    sandbox.run(&args)
}

/// The finding line `<path>:2:1: <hh>`.
fn hh(path: &str) -> String {
    format!("{path}:2:1: {HH}\n")
}

/// A run with empty stdout, the given stderr line and exit code 2.
fn err(stderr: &str) -> Run {
    Run {
        stdout: String::new(),
        stderr: format!("{stderr}\n"),
        code: Some(2),
    }
}

#[test]
fn ac_1_fr_2_fr_1_without_target_key_no_file_is_linted() {
    let sandbox = sandbox("target_ac_1", "", &["a.md"]);
    assert_eq!(lint(&sandbox, &["a.md"]), out("", 0));
}

#[test]
fn ac_2_fr_2_empty_target_lints_no_file() {
    let sandbox = sandbox("target_ac_2", "target = []\n", &["a.md"]);
    assert_eq!(lint(&sandbox, &["."]), out("", 0));
}

#[test]
fn ac_3_fr_1_only_selected_files_are_linted() {
    let sandbox = sandbox(
        "target_ac_3",
        "target = [\"a.md\"]\n",
        &["a.md", "docs/b.md"],
    );
    assert_eq!(lint(&sandbox, &["."]), out(&hh("./a.md"), 1));
    assert_eq!(lint(&sandbox, &["docs"]), out("", 0));
}

#[test]
fn ac_4_fr_3_directory_entry_selects_every_file_below_it() {
    let sandbox = sandbox("target_ac_4", "target = [\"docs\"]\n", &TREE);
    let expected = hh("./docs/b.md") + &hh("./docs/sub/c.md");
    assert_eq!(lint(&sandbox, &["."]), out(&expected, 1));
}

#[test]
fn ac_5_fr_3_directory_entry_with_trailing_slash() {
    let sandbox = sandbox("target_ac_5", "target = [\"docs/\"]\n", &TREE);
    let expected = hh("./docs/b.md") + &hh("./docs/sub/c.md");
    assert_eq!(lint(&sandbox, &["."]), out(&expected, 1));
}

#[test]
fn ac_6_fr_1_glob_entries_select_matching_files() {
    let config = "target = [\"./*.md\", \"docs/**/c.md\"]\n";
    let sandbox = sandbox("target_ac_6", config, &TREE);
    let expected = hh("./a.md") + &hh("./docs/sub/c.md");
    assert_eq!(lint(&sandbox, &["."]), out(&expected, 1));
}

#[test]
fn ac_7_fr_1_dot_entry_selects_every_file() {
    let sandbox = sandbox("target_ac_7", "target = [\".\"]\n", &TREE);
    let expected = hh("./a.md") + &hh("./docs/b.md") + &hh("./docs/sub/c.md");
    assert_eq!(lint(&sandbox, &["."]), out(&expected, 1));
}

#[test]
fn ac_8_c_40_target_must_be_an_array_of_strings() {
    let sandbox = sandbox("target_ac_8", "target = \"a.md\"\n", &["a.md"]);
    assert_eq!(
        sandbox.run(&["a.md"]),
        err(
            "md-lint: .md-lint.toml: invalid config: invalid value for 'target': expected array of strings"
        )
    );
}

#[test]
fn ac_9_c_41_invalid_pattern_in_target() {
    let sandbox = sandbox("target_ac_9", "target = [\"[a.md\"]\n", &["a.md"]);
    assert_eq!(
        sandbox.run(&["a.md"]),
        err("md-lint: .md-lint.toml: invalid config: invalid pattern in 'target': '[a.md'")
    );
}

#[test]
fn ac_10_fr_4_exclude_is_an_unknown_key() {
    let sandbox = sandbox("target_ac_10", "exclude = [\"a.md\"]\n", &["a.md"]);
    assert_eq!(
        sandbox.run(&["a.md"]),
        err("md-lint: .md-lint.toml: invalid config: unknown key 'exclude'")
    );
}

#[test]
fn ac_11_fr_5_missing_path_is_reported_without_target() {
    let sandbox = sandbox("target_ac_11", "", &[]);
    assert_eq!(
        sandbox.run(&["missing.md"]),
        err("md-lint: missing.md: No such file or directory")
    );
}

#[test]
fn ac_12_fr_6_fix_changes_only_selected_files() {
    let unfixed = "# A\n\n##B\n";
    let sandbox = sandbox("target_ac_12", "target = [\"b.md\"]\n", &[]);
    sandbox.write("a.md", unfixed).write("b.md", unfixed);
    let run = sandbox.run(&["--fix", "--rule", "syntax-lint", "a.md", "b.md"]);
    assert_eq!(sandbox.read("a.md").as_deref(), Some(unfixed));
    assert_eq!(sandbox.read("b.md").as_deref(), Some("# A\n\n## B\n"));
    // The stderr line is the one of spec auto-fix FR-7 / AC-4; AC-12 does not restate it.
    let expected = Run {
        stdout: String::new(),
        stderr: "md-lint: fixed b.md (1 fixes)\n".to_string(),
        code: Some(0),
    };
    assert_eq!(run, expected);
}
