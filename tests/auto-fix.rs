//! Integration tests for spec `auto-fix` (`--fix`).

mod common;

use common::{Run, Sandbox, out};

/// `<terms>` of the acceptance criteria.
const TERMS: &str = "[[terms]]\npreferred = \"GitHub\"\nvariants = [\"Github\"]\n";
const USE_GITHUB: &str = "# A\n\nUse Github.\n";

/// A sandbox with `.md-lint.toml` = `config` and `a.md` = `a`.
fn sandbox(name: &str, config: &str, a: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    sandbox.write_config(config).write("a.md", a);
    sandbox
}

/// A run with the given stdout, stderr and exit code.
fn run(stdout: &str, stderr: &str, code: i32) -> Run {
    Run {
        stdout: stdout.to_string(),
        stderr: stderr.to_string(),
        code: Some(code),
    }
}

/// The content of `a.md`.
fn a_md(sandbox: &Sandbox) -> String {
    sandbox.read("a.md").unwrap()
}

#[test]
fn ac_1_fixes_term_variants_and_reports_the_fixed_file() {
    let sandbox = sandbox("auto_fix_ac_1", TERMS, "# A\n\nUse Github and Github.\n");
    let result = sandbox.run(&["--fix", "--rule", "word-lint", "a.md"]);
    assert_eq!(result, run("", "md-lint: fixed a.md (2 fixes)\n", 0));
    assert_eq!(a_md(&sandbox), "# A\n\nUse GitHub and GitHub.\n");
}

#[test]
fn ac_2_removes_the_last_lines_of_a_run_of_blank_lines() {
    let sandbox = sandbox("auto_fix_ac_2", "", "# A\n\n\n\n\nText.\n");
    let result = sandbox.run(&["--fix", "--rule", "markup-noise", "a.md"]);
    assert_eq!(result, run("", "md-lint: fixed a.md (1 fixes)\n", 0));
    assert_eq!(a_md(&sandbox), "# A\n\n\nText.\n");
}

#[test]
fn ac_3_leaves_max_blank_lines_of_the_run() {
    let config = "[rules.markup-noise]\nmax_blank_lines = 1\n";
    let sandbox = sandbox("auto_fix_ac_3", config, "# A\n\n  \n\nText.\n");
    let result = sandbox.run(&["--fix", "--rule", "markup-noise", "a.md"]);
    assert_eq!(result.code, Some(0));
    assert_eq!(a_md(&sandbox), "# A\n\nText.\n");
}

#[test]
fn ac_4_inserts_a_space_after_the_hashes() {
    let sandbox = sandbox("auto_fix_ac_4", "", "# A\n\n##B\n");
    let result = sandbox.run(&["--fix", "--rule", "syntax-lint", "a.md"]);
    assert_eq!(result, run("", "md-lint: fixed a.md (1 fixes)\n", 0));
    assert_eq!(a_md(&sandbox), "# A\n\n## B\n");
}

#[test]
fn ac_5_finding_of_a_rule_not_named_by_rule_is_not_fixed() {
    let sandbox = sandbox("auto_fix_ac_5", TERMS, USE_GITHUB);
    let result = sandbox.run(&["--fix", "--rule", "heading-hierarchy", "a.md"]);
    assert_eq!(result, out("", 0));
    assert_eq!(a_md(&sandbox), USE_GITHUB);
}

#[test]
fn ac_6_finding_of_a_disabled_rule_is_not_fixed() {
    let config = format!("{TERMS}\n[rules.word-lint]\nenabled = false\n");
    let sandbox = sandbox("auto_fix_ac_6", &config, USE_GITHUB);
    let result = sandbox.run(&["--fix", "a.md"]);
    // AC-6 states neither stdout nor the exit code; a usage error would be code 2.
    assert_eq!(result.stderr, "");
    assert_ne!(result.code, Some(2));
    assert_eq!(a_md(&sandbox), USE_GITHUB);
}

#[test]
fn ac_7_file_not_selected_by_target_is_not_fixed() {
    let sandbox = Sandbox::new("auto_fix_ac_7");
    // The AC gives a `target` key, so contract C-43 adds none.
    sandbox
        .write(".md-lint.toml", format!("target = [\"b.md\"]\n{TERMS}"))
        .write("a.md", USE_GITHUB);
    let result = sandbox.run(&["--fix", "--rule", "word-lint", "a.md"]);
    assert_eq!(result, out("", 0));
    assert_eq!(a_md(&sandbox), USE_GITHUB);
}

#[test]
fn ac_8_output_and_exit_code_describe_the_fixed_file() {
    let sandbox = sandbox("auto_fix_ac_8", TERMS, "# A\n### Github\n");
    let result = sandbox.run(&[
        "--fix",
        "--rule",
        "word-lint",
        "--rule",
        "heading-hierarchy",
        "a.md",
    ]);
    assert_eq!(
        result,
        run(
            "a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n",
            "md-lint: fixed a.md (1 fixes)\n",
            1
        )
    );
    assert_eq!(a_md(&sandbox), "# A\n### GitHub\n");
}

#[test]
fn ac_9_todo_file_describes_the_fixed_file() {
    let sandbox = sandbox("auto_fix_ac_9", TERMS, "# A\n### Github\n");
    std::fs::create_dir(sandbox.path().join("out")).unwrap();
    sandbox.run(&[
        "--fix",
        "--rule",
        "word-lint",
        "--rule",
        "heading-hierarchy",
        "--todo-file",
        "out/tasks.md",
        "a.md",
    ]);
    assert_eq!(
        sandbox.read("out/tasks.md").as_deref(),
        Some(
            "# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n"
        )
    );
}

#[test]
fn ac_10_text_that_is_not_exactly_the_variant_is_reported_not_fixed() {
    let config = "[[terms]]\npreferred = \"X\"\nvariants = [\"A&B\"]\n";
    let text = "# A\n\nUse A&amp;B.\n";
    let sandbox = sandbox("auto_fix_ac_10", config, text);
    let result = sandbox.run(&["--fix", "--rule", "word-lint", "a.md"]);
    assert_eq!(
        result,
        out("a.md:3:5: warning: 'A&B' should be 'X' [word-lint]\n", 0)
    );
    assert_eq!(a_md(&sandbox), text);
}

#[test]
fn ac_11_every_fix_comes_from_one_lint_of_the_unfixed_file() {
    let sandbox = sandbox("auto_fix_ac_11", TERMS, "#Github\n");
    let result = sandbox.run(&[
        "--fix",
        "--rule",
        "word-lint",
        "--rule",
        "syntax-lint",
        "a.md",
    ]);
    assert_eq!(result, run("", "md-lint: fixed a.md (2 fixes)\n", 0));
    assert_eq!(a_md(&sandbox), "# GitHub\n");
}

#[test]
fn ac_12_line_endings_and_the_end_of_the_file_stay() {
    let text = "# A\r\n\r\nUse Github.\r\n\r\n\r\n\r\n\r\nEnd";
    let sandbox = sandbox("auto_fix_ac_12", TERMS, text);
    let result = sandbox.run(&[
        "--fix",
        "--rule",
        "word-lint",
        "--rule",
        "markup-noise",
        "a.md",
    ]);
    assert_eq!(result.stderr, "md-lint: fixed a.md (2 fixes)\n");
    assert_eq!(a_md(&sandbox), "# A\r\n\r\nUse GitHub.\r\n\r\n\r\nEnd");
}

#[test]
fn ac_13_file_without_a_fix_is_not_written_and_lines_are_in_path_order() {
    let sandbox = sandbox("auto_fix_ac_13", TERMS, USE_GITHUB);
    sandbox
        .write("b.md", "# B\n\nUse GitHub.\n")
        .write("c.md", "# C\n\nGithub\n");
    let b = sandbox.path().join("b.md");
    // An old modification time, so that any write of `b.md` changes it whatever the
    // resolution of the file system's clock.
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    let file = std::fs::File::options().write(true).open(&b).unwrap();
    file.set_modified(old).unwrap();
    drop(file);
    let before = std::fs::metadata(&b).unwrap().modified().unwrap();
    let result = sandbox.run(&["--fix", "--rule", "word-lint", "c.md", "b.md", "a.md"]);
    assert_eq!(
        result,
        run(
            "",
            "md-lint: fixed c.md (1 fixes)\nmd-lint: fixed a.md (1 fixes)\n",
            0
        )
    );
    let after = std::fs::metadata(&b).unwrap().modified().unwrap();
    assert_eq!(after, before);
    assert_eq!(
        sandbox.read("b.md").as_deref(),
        Some("# B\n\nUse GitHub.\n")
    );
}

// Unix-only: the test makes the file read-only through Unix permission bits.
#[cfg(unix)]
#[test]
fn ac_14_unwritable_file_is_reported_and_the_others_are_fixed() {
    use std::os::unix::fs::PermissionsExt;
    let sandbox = sandbox("auto_fix_ac_14", TERMS, USE_GITHUB);
    sandbox.write("b.md", "# B\n\nUse Github.\n");
    let a = sandbox.path().join("a.md");
    std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o444)).unwrap();
    // AC-14 holds for a user who is not root; root can write a read-only file.
    if std::fs::OpenOptions::new().append(true).open(&a).is_ok() {
        return;
    }
    let result = sandbox.run(&["--fix", "--rule", "word-lint", "a.md", "b.md"]);
    assert_eq!(
        result,
        run(
            "a.md:3:5: warning: 'Github' should be 'GitHub' [word-lint]\n",
            "md-lint: a.md: Permission denied\nmd-lint: fixed b.md (1 fixes)\n",
            2
        )
    );
    assert_eq!(a_md(&sandbox), USE_GITHUB);
    assert_eq!(
        sandbox.read("b.md").as_deref(),
        Some("# B\n\nUse GitHub.\n")
    );
}

#[test]
fn ac_16_variant_inside_a_url_or_an_email_address_is_reported_not_fixed() {
    let text = "# A\n\nSee <https://example.com/Github/x> and https://example.com/Github/y and <Github@example.com> and Github.\n";
    let sandbox = sandbox("auto_fix_ac_16", TERMS, text);
    let result = sandbox.run(&["--fix", "--rule", "word-lint", "a.md"]);
    assert_eq!(
        result,
        run(
            "a.md:3:26: warning: 'Github' should be 'GitHub' [word-lint]\na.md:3:60: warning: 'Github' should be 'GitHub' [word-lint]\na.md:3:74: warning: 'Github' should be 'GitHub' [word-lint]\n",
            "md-lint: fixed a.md (1 fixes)\n",
            0
        )
    );
    assert_eq!(
        a_md(&sandbox),
        "# A\n\nSee <https://example.com/Github/x> and https://example.com/Github/y and <Github@example.com> and GitHub.\n"
    );
}

#[test]
fn ac_17_fixes_task_list_markers() {
    let text = "- [] a\n- [ X ] b\n- [ x] c\n- [x]d\n";
    let sandbox = sandbox("auto_fix_ac_17", "", text);
    let result = sandbox.run(&["--fix", "--rule", "gfm-lint", "a.md"]);
    assert_eq!(result, run("", "md-lint: fixed a.md (4 fixes)\n", 0));
    assert_eq!(a_md(&sandbox), "- [ ] a\n- [X] b\n- [x] c\n- [x] d\n");
}

#[test]
fn ac_18_wraps_bare_urls_in_angle_brackets() {
    let text = "See https://example.com/a. And (https://example.com/b) too.\n";
    let sandbox = sandbox("auto_fix_ac_18", "", text);
    let result = sandbox.run(&["--fix", "--rule", "gfm-lint", "a.md"]);
    assert_eq!(result, run("", "md-lint: fixed a.md (2 fixes)\n", 0));
    assert_eq!(
        a_md(&sandbox),
        "See <https://example.com/a>. And (<https://example.com/b>) too.\n"
    );
}

#[test]
fn ac_19_bare_url_with_a_non_ascii_character_is_reported_not_fixed() {
    let text = "See https://example.com/あ\n";
    let sandbox = sandbox("auto_fix_ac_19", "", text);
    let result = sandbox.run(&["--fix", "--rule", "gfm-lint", "a.md"]);
    assert_eq!(
        result,
        out(
            "a.md:1:5: warning: bare URL is a link only in GFM [gfm-lint]\n",
            0
        )
    );
    assert_eq!(a_md(&sandbox), text);
}

#[test]
fn ac_20_bare_url_with_a_reference_an_escape_or_a_greater_than_is_reported_not_fixed() {
    let text = "See https://example.com/a?b=1&amp;c=2 and https://example.com/a\\_b and https://example.com/a>b here\n";
    let sandbox = sandbox("auto_fix_ac_20", "", text);
    let result = sandbox.run(&["--fix", "--rule", "gfm-lint", "a.md"]);
    assert_eq!(
        result,
        out(
            "a.md:1:5: warning: bare URL is a link only in GFM [gfm-lint]\n\
             a.md:1:43: warning: bare URL is a link only in GFM [gfm-lint]\n\
             a.md:1:72: warning: bare URL is a link only in GFM [gfm-lint]\n",
            0
        )
    );
    assert_eq!(a_md(&sandbox), text);
}

#[test]
fn ac_21_bare_url_with_a_pipe_is_not_fixed_and_markup_ends_a_fixed_url() {
    let text =
        "| a | b |\n|---|---|\n| https://example.com/a| x |\n\nSee https://example.com/*a* here.\n";
    let sandbox = sandbox("auto_fix_ac_21", "", text);
    let result = sandbox.run(&["--fix", "--rule", "gfm-lint", "a.md"]);
    assert_eq!(
        result,
        run(
            "a.md:3:3: warning: bare URL is a link only in GFM [gfm-lint]\n",
            "md-lint: fixed a.md (1 fixes)\n",
            0
        )
    );
    assert_eq!(
        a_md(&sandbox),
        "| a | b |\n|---|---|\n| https://example.com/a| x |\n\nSee <https://example.com/>*a* here.\n"
    );
}

#[test]
fn ac_15_fix_with_list_rules_changes_no_file() {
    let sandbox = sandbox("auto_fix_ac_15_list", TERMS, USE_GITHUB);
    let result = sandbox.run(&["--fix", "--list-rules", "a.md"]);
    assert_eq!(result.code, Some(0));
    assert_eq!(a_md(&sandbox), USE_GITHUB);
}

#[test]
fn ac_15_fix_with_init_changes_no_file() {
    let sandbox = sandbox("auto_fix_ac_15_init", TERMS, USE_GITHUB);
    let result = sandbox.run(&["--fix", "--init", "--config", "new.toml", "a.md"]);
    assert_eq!(result.code, Some(0));
    assert_eq!(a_md(&sandbox), USE_GITHUB);
}
