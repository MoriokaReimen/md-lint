//! Integration tests for spec `tui`: the `--tui` checks that happen before the screen
//! opens. Stdin and stdout are not terminals here, so the TUI itself never starts; its
//! behaviour (AC-4 to AC-20, AC-22 to AC-40, AC-42 to AC-56, the TUI part of AC-59, AC-60,
//! the TUI part of AC-63, AC-64, AC-65, the TUI parts of AC-66 and AC-72, AC-67 to AC-71, AC-73 to AC-77,
//! AC-79, AC-80) is unit-tested in `src/tui/mod.rs` (FR-70 to FR-73 helpers in
//! `src/tui/edit.rs`), AC-41 in `src/tui/help.rs`. AC-21 is a manual check. AC-57, AC-58,
//! AC-61 and AC-62 are removed (see spec target). The plain-run parts of AC-59 (FR-83),
//! AC-63, AC-66 and AC-72 drive the plain CLI run.

mod common;

use common::{Run, Sandbox, out};

fn err(stderr: &str) -> Run {
    Run {
        stdout: String::new(),
        stderr: stderr.to_string(),
        code: Some(2),
    }
}

#[test]
fn ac_1_tui_without_a_terminal() {
    let sandbox = Sandbox::new("tui_ac_1");
    assert_eq!(
        sandbox.run(&["--tui"]),
        err("md-lint: --tui needs a terminal\n")
    );
}

#[test]
fn ac_2_tui_cannot_be_combined_with_todo() {
    let sandbox = Sandbox::new("tui_ac_2");
    assert_eq!(
        sandbox.run(&["--tui", "--todo", "a.md"]),
        err("md-lint: --tui cannot be combined with --todo\n")
    );
    assert_eq!(sandbox.read("todo.md"), None);
    let todo_files = std::fs::read_dir(sandbox.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("todo-"))
        .count();
    assert_eq!(todo_files, 0);
}

#[test]
fn ac_2_fr_3_names_the_first_conflicting_option() {
    let sandbox = Sandbox::new("tui_ac_2_first");
    assert_eq!(
        sandbox.run(&[
            "--todo-file",
            "t.md",
            "--tui",
            "--rule",
            "word-lint",
            "--todo"
        ]),
        err("md-lint: --tui cannot be combined with --todo-file\n")
    );
    assert_eq!(
        sandbox.run(&["--tui", "--rule", "word-lint", "--todo"]),
        err("md-lint: --tui cannot be combined with --rule\n")
    );
}

#[test]
fn ac_78_fr_3_tui_cannot_be_combined_with_fix() {
    let sandbox = Sandbox::new("tui_ac_78");
    sandbox.write("a.md", "# A\n\n##B\n");
    assert_eq!(
        sandbox.run(&["--tui", "--fix", "a.md"]),
        err("md-lint: --tui cannot be combined with --fix\n")
    );
    assert_eq!(sandbox.read("a.md").as_deref(), Some("# A\n\n##B\n"));
}

#[test]
fn ac_3_invalid_config_is_reported_before_the_screen_opens() {
    let sandbox = Sandbox::new("tui_ac_3");
    sandbox.write(".md-lint.toml", "[rules.nope]\n");
    assert_eq!(
        sandbox.run(&["--tui"]),
        err("md-lint: .md-lint.toml: invalid config: unknown rule 'nope'\n")
    );
}

#[test]
fn ac_3_fr_6_invalid_terms_are_reported_before_the_screen_opens() {
    let sandbox = Sandbox::new("tui_ac_3_dict");
    sandbox.write(
        ".md-lint.toml",
        "[[terms]]\npreferred = \"A\"\nvariants = [\"A\"]\n",
    );
    assert_eq!(
        sandbox.run(&["--tui"]),
        err("md-lint: .md-lint.toml: invalid config: duplicate term 'A'\n")
    );
}

#[test]
fn ac_3_fr_6_invalid_acronym_is_reported_before_the_screen_opens() {
    let sandbox = Sandbox::new("tui_ac_3_acronym");
    sandbox.write(
        ".md-lint.toml",
        "[[acronyms]]\nname = \"Rag\"\nexpansion = \"x\"\n",
    );
    assert_eq!(
        sandbox.run(&["--tui"]),
        err("md-lint: .md-lint.toml: invalid config: invalid acronym 'Rag'\n")
    );
}

const A_BAD: &str = "# A\n### B\n";

/// The findings for an `A_BAD` file displayed as `path`: heading-content-alignment FR-1
/// reports the empty section `B`, heading-hierarchy the skipped level.
fn a_bad_findings(path: &str) -> String {
    format!(
        "{path}:2:1: warning: empty section 'B' [heading-content-alignment]\n\
         {path}:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n"
    )
}

/// The heading-hierarchy finding for an `A_BAD` file displayed as `path`.
fn hh(path: &str) -> String {
    format!("{path}:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n")
}

#[test]
fn ac_59_fr_83_c_5_plain_run_skips_dot_directories() {
    let sandbox = Sandbox::new("tui_ac_59");
    sandbox
        .write("a.md", A_BAD)
        .write(".docs/b.md", A_BAD)
        .write(".git/c.md", A_BAD)
        .write(".hidden.md", A_BAD)
        .write(".md-lint.toml", "target = [\"**\"]\n");
    assert_eq!(sandbox.run(&["."]), out(&a_bad_findings("./a.md"), 1));
}

#[test]
fn ac_63_fr_77_escaped_target_entries_select_their_files() {
    let sandbox = Sandbox::new("tui_ac_63");
    // The `target` value the TUI part of AC-63 saves.
    sandbox
        .write("a[b.md", A_BAD)
        .write("[x].md", A_BAD)
        .write(".md-lint.toml", "target = ['\\[x\\].md', 'a\\[b.md']\n");
    assert_eq!(
        sandbox.run(&["--rule", "heading-hierarchy", "."]),
        out(&(hh("./[x].md") + &hh("./a[b.md")), 1)
    );
}

/// `<config header>` of the acceptance criteria (FR-70).
const CONFIG_HEADER: &str = "# md-lint configuration file, written by md-lint --tui.\n# Each [rules.<rule-id>] table configures one rule. A key that is not set uses its default.\n# [[terms]]: word-lint reports each variant and suggests the preferred term.\n# [[acronyms]]: acronym-definition treats each name as defined, with its expansion.\n\n";

#[test]
fn ac_66_fr_87_c_39_plain_run_lints_the_directory_selected_in_the_tui() {
    let sandbox = Sandbox::new("tui_ac_66");
    // The file the TUI part of AC-66 saves (header, FR-82 comment, `docs/**`).
    let config = format!(
        "{CONFIG_HEADER}# Files and directories that md-lint lints (paths as shown in the TUI).\ntarget = [\"docs/**\"]\n"
    );
    sandbox
        .write("a.md", A_BAD)
        .write("docs/b.md", A_BAD)
        .write("docs/sub/c.md", A_BAD)
        .write(".md-lint.toml", &config);
    assert_eq!(
        sandbox.run(&["--rule", "heading-hierarchy", "."]),
        out(&(hh("./docs/b.md") + &hh("./docs/sub/c.md")), 1)
    );
}

#[test]
fn ac_72_fr_87_c_39_escaped_directory_entry_selects_its_files() {
    let sandbox = Sandbox::new("tui_ac_72");
    sandbox
        .write("d[1]/a.md", A_BAD)
        .write(".md-lint.toml", "target = ['d\\[1\\]/**']\n");
    assert_eq!(
        sandbox.run(&["--rule", "heading-hierarchy", "."]),
        out(&hh("./d[1]/a.md"), 1)
    );
}
