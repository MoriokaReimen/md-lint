//! Integration tests for spec `init`: `--init` writes the default configuration file.

mod common;

use common::{Run, Sandbox, out};

/// The repository's `md-lint.toml`, which `--init` must reproduce byte for byte (FR-3).
const REPO_CONFIG: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/md-lint.toml"));

fn stderr_only(stderr: &str, code: i32) -> Run {
    Run {
        stdout: String::new(),
        stderr: stderr.to_string(),
        code: Some(code),
    }
}

#[test]
fn ac_1_init_writes_default_config_in_current_directory() {
    let sandbox = Sandbox::new("init_ac_1");
    let run = sandbox.run(&["--init"]);
    assert_eq!(run, stderr_only("md-lint: created md-lint.toml\n", 0));
    assert_eq!(sandbox.read("md-lint.toml").as_deref(), Some(REPO_CONFIG));
}

#[test]
fn ac_2_init_with_config_writes_named_file() {
    let sandbox = Sandbox::new("init_ac_2");
    std::fs::create_dir(sandbox.path().join("conf")).unwrap();
    let run = sandbox.run(&["--init", "--config", "conf/lint.toml"]);
    assert_eq!(run, stderr_only("md-lint: created conf/lint.toml\n", 0));
    assert_eq!(sandbox.read("conf/lint.toml").as_deref(), Some(REPO_CONFIG));
    assert_eq!(sandbox.read("md-lint.toml"), None);
}

#[test]
fn ac_3_init_leaves_existing_file_unchanged() {
    let sandbox = Sandbox::new("init_ac_3");
    sandbox.write("md-lint.toml", "old\n");
    let run = sandbox.run(&["--init"]);
    assert_eq!(
        run,
        stderr_only("md-lint: md-lint.toml: already exists\n", 2)
    );
    assert_eq!(sandbox.read("md-lint.toml").as_deref(), Some("old\n"));
}

#[test]
fn ac_4_init_reports_unwritable_target() {
    let sandbox = Sandbox::new("init_ac_4");
    let run = sandbox.run(&["--init", "--config", "missing/lint.toml"]);
    assert_eq!(
        run,
        stderr_only("md-lint: missing/lint.toml: No such file or directory\n", 2)
    );
}

#[test]
fn ac_5_init_ignores_paths_and_lints_nothing() {
    let sandbox = Sandbox::new("init_ac_5");
    sandbox.write("a.md", "# A\n### B\n");
    let run = sandbox.run(&["--init", "a.md"]);
    assert_eq!(run, stderr_only("md-lint: created md-lint.toml\n", 0));
    assert!(sandbox.read("md-lint.toml").is_some());
}

#[test]
fn ac_6_generated_config_is_valid() {
    let sandbox = Sandbox::new("init_ac_6");
    sandbox.write("a.md", "# A\n## B\n");
    assert_eq!(sandbox.run(&["--init"]).code, Some(0));
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    assert_eq!(run, out("", 0));
}

#[test]
fn ac_7_lint_run_writes_no_config() {
    let sandbox = Sandbox::new("init_ac_7");
    sandbox.write("a.md", "# A\n## B\n");
    let run = sandbox.run(&["--rule", "heading-hierarchy", "a.md"]);
    assert_eq!(run, out("", 0));
    assert_eq!(sandbox.read("md-lint.toml"), None);
}
