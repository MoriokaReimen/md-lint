//! Integration tests for spec `tui`: the `--tui` checks that happen before the screen
//! opens. Stdin and stdout are not terminals here, so the TUI itself never starts; its
//! behaviour (AC-4 to AC-20, AC-22 to AC-40, AC-42 to AC-49) is unit-tested in
//! `src/tui/mod.rs` (FR-70 to FR-73 helpers in `src/tui/edit.rs`), AC-41 in
//! `src/tui/help.rs`. AC-21 is a manual check.

mod common;

use common::{Run, Sandbox};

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
fn ac_3_invalid_config_is_reported_before_the_screen_opens() {
    let sandbox = Sandbox::new("tui_ac_3");
    sandbox.write("md-lint.toml", "[rules.nope]\n");
    assert_eq!(
        sandbox.run(&["--tui"]),
        err("md-lint: md-lint.toml: invalid config: unknown rule 'nope'\n")
    );
}

#[test]
fn ac_3_fr_6_invalid_terms_are_reported_before_the_screen_opens() {
    let sandbox = Sandbox::new("tui_ac_3_dict");
    sandbox.write(
        "md-lint.toml",
        "[[terms]]\npreferred = \"A\"\nvariants = [\"A\"]\n",
    );
    assert_eq!(
        sandbox.run(&["--tui"]),
        err("md-lint: md-lint.toml: invalid config: duplicate term 'A'\n")
    );
}

#[test]
fn ac_3_fr_6_invalid_acronym_is_reported_before_the_screen_opens() {
    let sandbox = Sandbox::new("tui_ac_3_acronym");
    sandbox.write(
        "md-lint.toml",
        "[[acronyms]]\nname = \"Rag\"\nexpansion = \"x\"\n",
    );
    assert_eq!(
        sandbox.run(&["--tui"]),
        err("md-lint: md-lint.toml: invalid config: invalid acronym 'Rag'\n")
    );
}
