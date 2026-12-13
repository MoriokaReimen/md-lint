//! Integration tests for spec `cui` and the parts of the contract that need no rule.

mod common;

use common::{Run, Sandbox, out};

const RULES: &str = "acronym-definition\ncode-table-integrity\ncontext-clarity\nduplicate-section\nfreshness\nfrontmatter\nheading-content-alignment\nheading-hierarchy\nlink-integrity\nmarkup-noise\nparagraph-nesting\nredundant-expression\nsecret-pattern\nsection-size\nsentence-complexity\nsentence-lint\nsyntax-lint\nword-lint\n";

fn err(stderr: &str) -> Run {
    Run {
        stdout: String::new(),
        stderr: stderr.to_string(),
        code: Some(2),
    }
}

#[test]
fn ac_1_help_lists_every_option() {
    let run = Sandbox::new("cui_ac_1").run(&["--help"]);
    assert!(
        run.stdout
            .starts_with("Usage: md-lint [OPTIONS] [PATH]...\n"),
        "{}",
        run.stdout
    );
    for option in [
        "--config <FILE>",
        "--rule <RULE-ID>",
        "--todo",
        "--todo-file <FILE>",
        "--fix",
        "--list-rules",
        "--tui",
        "--init",
        "-h, --help",
        "-V, --version",
    ] {
        assert!(
            run.stdout.contains(option),
            "missing {option} in {}",
            run.stdout
        );
    }
    assert_eq!((run.stderr.as_str(), run.code), ("", Some(0)));
}

#[test]
fn ac_2_short_help() {
    let run = Sandbox::new("cui_ac_2").run(&["-h"]);
    assert!(
        run.stdout
            .starts_with("Usage: md-lint [OPTIONS] [PATH]...\n"),
        "{}",
        run.stdout
    );
    assert_eq!((run.stderr.as_str(), run.code), ("", Some(0)));
}

#[test]
fn ac_3_version() {
    let sandbox = Sandbox::new("cui_ac_3");
    assert_eq!(sandbox.run(&["--version"]), out("md-lint 0.2.0\n", 0));
    assert_eq!(sandbox.run(&["-V"]), out("md-lint 0.2.0\n", 0));
}

#[test]
fn ac_4_list_rules() {
    assert_eq!(
        Sandbox::new("cui_ac_4").run(&["--list-rules"]),
        out(RULES, 0)
    );
}

#[test]
fn ac_5_list_rules_marks_disabled() {
    let sandbox = Sandbox::new("cui_ac_5");
    sandbox.write(".md-lint.toml", "[rules.secret-pattern]\nenabled = false\n");
    let expected = RULES.replace("secret-pattern\n", "secret-pattern (disabled)\n");
    assert_eq!(sandbox.run(&["--list-rules"]), out(&expected, 0));
}

#[test]
fn ac_6_no_input_paths() {
    let run = Sandbox::new("cui_ac_6").run(&[]);
    assert_eq!(
        run,
        err("md-lint: no input paths\nUsage: md-lint [OPTIONS] [PATH]...\n")
    );
}

#[test]
fn ac_7_unknown_option() {
    let run = Sandbox::new("cui_ac_7")
        .write("a.md", "x\n")
        .run(&["--bogus", "a.md"]);
    assert_eq!(run.stdout, "");
    assert!(run.stderr.contains("--bogus"), "{}", run.stderr);
    assert_eq!(run.code, Some(2));
}

#[test]
fn ac_8_tui_needs_a_terminal() {
    let run = Sandbox::new("cui_ac_8").run(&["--tui"]);
    assert_eq!(run, err("md-lint: --tui needs a terminal\n"));
}

#[test]
fn c_12_unknown_rule() {
    let run = Sandbox::new("c_12")
        .write("a.md", "x\n")
        .run(&["--rule", "nope", "a.md"]);
    assert_eq!(run, err("md-lint: unknown rule 'nope'\n"));
}

#[test]
fn c_18_no_findings_gives_empty_stdout() {
    let sandbox = Sandbox::new("c_18");
    sandbox
        .write("a.md", "plain\n")
        .write("docs/b.md", "plain\n");
    assert_eq!(
        sandbox.run(&["--rule", "word-lint", "a.md", "docs"]),
        out("", 0)
    );
}

#[test]
fn c_22_missing_path_is_reported_and_others_are_linted() {
    let sandbox = Sandbox::new("c_22");
    sandbox.write("a.md", "x\n");
    let run = sandbox.run(&["nope.md", "a.md", "gone"]);
    assert_eq!(
        run,
        err(
            "md-lint: nope.md: No such file or directory\nmd-lint: gone: No such file or directory\n"
        )
    );
}

#[test]
fn c_23_invalid_utf_8() {
    let sandbox = Sandbox::new("c_23");
    sandbox
        .write("bad.md", [0xff_u8, 0xfe, b'\n'])
        .write("a.md", "x\n");
    assert_eq!(
        sandbox.run(&["bad.md", "a.md"]),
        err("md-lint: bad.md: invalid UTF-8\n")
    );
}

#[test]
fn c_25_missing_config_file() {
    let run = Sandbox::new("c_25")
        .write("a.md", "x\n")
        .run(&["--config", "no.toml", "a.md"]);
    assert_eq!(run, err("md-lint: no.toml: No such file or directory\n"));
}

#[test]
fn c_24_config_option_names_the_file() {
    let sandbox = Sandbox::new("c_24");
    sandbox.write("conf/x.toml", "[rules.frontmatter]\nenabled = false\n");
    let run = sandbox.run(&["--config", "conf/x.toml", "--list-rules"]);
    assert!(
        run.stdout.contains("frontmatter (disabled)\n"),
        "{}",
        run.stdout
    );
    assert_eq!(run.code, Some(0));
}

#[test]
fn c_27_invalid_config_unknown_rule() {
    let sandbox = Sandbox::new("c_27_rule");
    sandbox
        .write(".md-lint.toml", "[rules.nope]\n")
        .write("a.md", "x\n");
    assert_eq!(
        sandbox.run(&["a.md"]),
        err("md-lint: .md-lint.toml: invalid config: unknown rule 'nope'\n")
    );
}

#[test]
fn c_27_invalid_config_unknown_key() {
    let sandbox = Sandbox::new("c_27_key");
    sandbox
        .write(".md-lint.toml", "[rules.word-lint]\nbogus = 1\n")
        .write("a.md", "x\n");
    assert_eq!(
        sandbox.run(&["a.md"]),
        err("md-lint: .md-lint.toml: invalid config: unknown key 'rules.word-lint.bogus'\n")
    );
}

#[test]
fn c_27_invalid_config_wrong_type_and_bad_toml() {
    let sandbox = Sandbox::new("c_27_type");
    sandbox
        .write(".md-lint.toml", "[rules.word-lint]\nenabled = 1\n")
        .write("a.md", "x\n");
    assert_eq!(
        sandbox.run(&["a.md"]),
        err(
            "md-lint: .md-lint.toml: invalid config: invalid value for 'rules.word-lint.enabled': expected boolean\n"
        )
    );
    sandbox.write(".md-lint.toml", "[rules\n");
    let run = sandbox.run(&["a.md"]);
    assert!(
        run.stderr
            .starts_with("md-lint: .md-lint.toml: invalid config: "),
        "{}",
        run.stderr
    );
    assert_eq!((run.stdout.as_str(), run.code), ("", Some(2)));
}

#[test]
fn c_5_c_6_c_7_directory_walk_reports_errors_in_path_order() {
    let sandbox = Sandbox::new("c_5_walk");
    sandbox
        .write("docs/z.md", [0xff_u8])
        .write("docs/sub/b.md", [0xff_u8])
        .write("docs/.hidden/c.md", [0xff_u8])
        .write("docs/note.txt", [0xff_u8])
        .write("a.txt", [0xff_u8]);
    let run = sandbox.run(&["a.txt", "docs/"]);
    assert_eq!(
        run,
        err(
            "md-lint: a.txt: invalid UTF-8\nmd-lint: docs/sub/b.md: invalid UTF-8\nmd-lint: docs/z.md: invalid UTF-8\n"
        )
    );
}

/// Two files whose findings exercise ordering by file, line and rule ID.
fn skipped_levels(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox
        .write("a.md", "# A\n### B\n")
        .write("b.md", "# A\n### B\n#### C\n##### D\n");
    sandbox
}

#[test]
fn c_13_c_17_c_20_findings_are_formatted_ordered_and_errors_exit_1() {
    let sandbox = skipped_levels("c_13_c_17_c_20");
    assert_eq!(
        sandbox.run(&["b.md", "a.md"]),
        out(
            "b.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n\
             b.md:4:1: warning: empty section 'D' [heading-content-alignment]\n\
             a.md:2:1: warning: empty section 'B' [heading-content-alignment]\n\
             a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n",
            1
        )
    );
}

#[test]
fn c_26_severity_replaces_the_severity_of_every_finding_of_the_rule() {
    let sandbox = skipped_levels("c_26_severity");
    sandbox.write(
        ".md-lint.toml",
        "[rules.heading-hierarchy]\nseverity = \"warning\"\n[rules.heading-content-alignment]\nseverity = \"error\"\n",
    );
    assert_eq!(
        sandbox.run(&["a.md"]),
        out(
            "a.md:2:1: error: empty section 'B' [heading-content-alignment]\n\
             a.md:2:1: warning: heading level skipped (1 -> 3) [heading-hierarchy]\n",
            1
        )
    );
}

#[test]
fn c_26_c_19_disabled_rule_reports_nothing() {
    let sandbox = skipped_levels("c_26_enabled");
    sandbox.write(
        ".md-lint.toml",
        "[rules.heading-hierarchy]\nenabled = false\n",
    );
    assert_eq!(
        sandbox.run(&["a.md"]),
        out(
            "a.md:2:1: warning: empty section 'B' [heading-content-alignment]\n",
            0
        )
    );
}

#[test]
fn c_28_rule_option_runs_a_disabled_rule() {
    let sandbox = skipped_levels("c_28");
    sandbox.write(
        ".md-lint.toml",
        "[rules.heading-hierarchy]\nenabled = false\n",
    );
    assert_eq!(
        sandbox.run(&["--rule", "heading-hierarchy", "a.md"]),
        out(
            "a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n",
            1
        )
    );
}
