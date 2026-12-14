//! Integration tests for spec `version-info`.
//!
//! AC-4 (TUI) is unit-tested in `src/tui/mod.rs` (`version_info_ac_4_*`); the TUI does not
//! start without a terminal. The `-dirty` and `unknown` cases of FR-1 are unit-tested in
//! `build.rs`.

mod common;

use std::process::Command;

use common::Sandbox;

#[test]
fn ac_1_version_shows_cargo_version_and_hash() {
    let run = Sandbox::new("version_info_ac_1").run(&["--version"]);
    let shape =
        regex::Regex::new(r"^md-lint 0\.2\.0 \(([0-9a-f]{7}(-dirty)?|unknown)\)\n$").unwrap();
    assert!(shape.is_match(&run.stdout), "{run:?}");
    assert_eq!(run.stderr, "", "{run:?}");
    assert_eq!(run.code, Some(0), "{run:?}");
}

#[test]
fn ac_2_hash_equals_git_head() {
    let head = Command::new("git")
        .args(["rev-parse", "--short=7", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("git must be available: AC-2 assumes a build inside the repository");
    assert!(head.status.success(), "{head:?}");
    let head = String::from_utf8(head.stdout).unwrap();
    let run = Sandbox::new("version_info_ac_2").run(&["--version"]);
    let hash = run
        .stdout
        .strip_prefix("md-lint 0.2.0 (")
        .and_then(|rest| rest.strip_suffix(")\n"))
        .map(|hash| hash.trim_end_matches("-dirty"))
        .unwrap_or_else(|| panic!("{run:?}"));
    assert_eq!(hash, head.trim_end(), "{run:?}");
}

#[test]
fn ac_3_short_flag_matches_long_flag() {
    let sandbox = Sandbox::new("version_info_ac_3");
    let long = sandbox.run(&["--version"]);
    assert_eq!(sandbox.run(&["-V"]), long);
}
