//! Integration tests for spec `init`: `--init`, or a finished lint run, writes the default
//! configuration file.

mod common;

use common::{Run, Sandbox, out};

/// The repository's `.md-lint.toml`, which md-lint must reproduce byte for byte (FR-3).
const REPO_CONFIG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/.md-lint.toml"));

fn stderr_only(stderr: &str, code: i32) -> Run {
    Run {
        stdout: String::new(),
        stderr: stderr.to_string(),
        code: Some(code),
    }
}

#[test]
fn ac_1_init_writes_default_config_in_current_directory() {
    let sandbox = Sandbox::empty("init_ac_1");
    let run = sandbox.run(&["--init"]);
    assert_eq!(run, stderr_only("md-lint: created .md-lint.toml\n", 0));
    assert_eq!(sandbox.read(".md-lint.toml").as_deref(), Some(REPO_CONFIG));
}

#[test]
fn ac_2_init_with_config_writes_named_file() {
    let sandbox = Sandbox::empty("init_ac_2");
    std::fs::create_dir(sandbox.path().join("conf")).unwrap();
    let run = sandbox.run(&["--init", "--config", "conf/lint.toml"]);
    assert_eq!(run, stderr_only("md-lint: created conf/lint.toml\n", 0));
    assert_eq!(sandbox.read("conf/lint.toml").as_deref(), Some(REPO_CONFIG));
    assert_eq!(sandbox.read(".md-lint.toml"), None);
}

#[test]
fn ac_3_init_leaves_existing_file_unchanged() {
    let sandbox = Sandbox::empty("init_ac_3");
    sandbox.write(".md-lint.toml", "old\n");
    let run = sandbox.run(&["--init"]);
    assert_eq!(
        run,
        stderr_only("md-lint: .md-lint.toml: already exists\n", 2)
    );
    assert_eq!(sandbox.read(".md-lint.toml").as_deref(), Some("old\n"));
}

#[test]
fn ac_4_init_reports_unwritable_target() {
    let sandbox = Sandbox::empty("init_ac_4");
    let run = sandbox.run(&["--init", "--config", "missing/lint.toml"]);
    assert_eq!(
        run,
        stderr_only("md-lint: missing/lint.toml: No such file or directory\n", 2)
    );
}

#[test]
fn ac_5_init_ignores_paths_and_lints_nothing() {
    let sandbox = Sandbox::empty("init_ac_5");
    sandbox.write("a.md", "# A\n### B\n");
    let run = sandbox.run(&["--init", "a.md"]);
    assert_eq!(run, stderr_only("md-lint: created .md-lint.toml\n", 0));
    assert!(sandbox.read(".md-lint.toml").is_some());
}

#[test]
fn ac_6_generated_config_is_valid() {
    let sandbox = Sandbox::empty("init_ac_6");
    sandbox.write("a.md", "# A\n## B\n");
    assert_eq!(sandbox.run(&["--init"]).code, Some(0));
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    assert_eq!(run, out("", 0));
}

#[test]
fn ac_8_clean_lint_run_creates_default_config() {
    let sandbox = Sandbox::empty("init_ac_8");
    sandbox.write("a.md", "# A\n## B\n");
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    assert_eq!(run, stderr_only("md-lint: created .md-lint.toml\n", 0));
    assert_eq!(sandbox.read(".md-lint.toml").as_deref(), Some(REPO_CONFIG));
}

#[test]
fn ac_9_lint_run_with_errors_creates_config_after_findings() {
    let sandbox = Sandbox::empty("init_ac_9");
    sandbox.write("a.md", "# A\n### B\n");
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    let expected = Run {
        stdout: "a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n".to_string(),
        stderr: "md-lint: created .md-lint.toml\n".to_string(),
        code: Some(1),
    };
    assert_eq!(run, expected);
    assert!(sandbox.read(".md-lint.toml").is_some());
}

#[test]
fn ac_10_existing_config_is_left_unchanged() {
    let sandbox = Sandbox::empty("init_ac_10");
    sandbox
        .write(".md-lint.toml", "")
        .write("a.md", "# A\n## B\n");
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    assert_eq!(run, out("", 0));
    assert_eq!(sandbox.read(".md-lint.toml").as_deref(), Some(""));
}

#[test]
fn ac_11_lint_run_with_config_option_creates_nothing() {
    let sandbox = Sandbox::empty("init_ac_11");
    sandbox
        .write("conf/lint.toml", "")
        .write("a.md", "# A\n## B\n");
    let run = sandbox.run(&[
        "--config",
        "conf/lint.toml",
        "--rule",
        "heading-hierarchy",
        "a.md",
    ]);
    assert_eq!(run, out("", 0));
    assert_eq!(sandbox.read(".md-lint.toml"), None);
}

#[test]
fn ac_12_lint_run_with_exit_code_2_creates_nothing() {
    let sandbox = Sandbox::empty("init_ac_12");
    let run = sandbox.run(&["--rule", "heading-hierarchy", "missing.md"]);
    assert_eq!(
        run,
        stderr_only("md-lint: missing.md: No such file or directory\n", 2)
    );
    assert_eq!(sandbox.read(".md-lint.toml"), None);
}

#[test]
fn ac_13_list_rules_creates_nothing() {
    let sandbox = Sandbox::empty("init_ac_13");
    let run = sandbox.run(&["--list-rules"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(sandbox.read(".md-lint.toml"), None);
}

// Unix-only: the test makes the directory read-only through Unix permission bits.
#[cfg(unix)]
#[test]
fn ac_14_lint_run_reports_unwritable_config() {
    use std::os::unix::fs::PermissionsExt;
    let sandbox = Sandbox::empty("init_ac_14");
    sandbox.write("a.md", "# A\n## B\n");
    let set_mode = |mode| {
        std::fs::set_permissions(sandbox.path(), std::fs::Permissions::from_mode(mode)).unwrap()
    };
    set_mode(0o555);
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    set_mode(0o755);
    assert_eq!(
        run,
        stderr_only("md-lint: .md-lint.toml: Permission denied\n", 2)
    );
}
