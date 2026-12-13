//! Integration tests for spec `secret-pattern`, one per acceptance criterion.
//! Inputs are the obviously fake sample strings of the spec.

mod common;

use common::{Run, Sandbox, out};

const ARGS: [&str; 3] = ["--rule", "secret-pattern", "a.md"];
const AC_8_FILE: &str = "Contact taro@corp.co.jp or a@example.com.\n";

/// Runs `md-lint --rule secret-pattern a.md` in a sandbox `name` where `a.md` is `content`.
fn lint(name: &str, content: &str) -> Run {
    Sandbox::new(name).write("a.md", content).run(&ARGS)
}

#[test]
fn ac_1_reports_aws_access_key() {
    assert_eq!(
        lint("secret_pattern_ac_1", "key: AKIAABCDEFGHIJKLMNOP\n"), // pragma: allowlist secret
        out(
            "a.md:1:6: error: possible AWS access key [secret-pattern]\n",
            1
        )
    );
}

#[test]
fn ac_2_reports_github_token_in_code_block_once() {
    let content = "```sh\nexport TOKEN=ghp_abcdefghijabcdefghijabcdefghijabcdef\n```\n"; // pragma: allowlist secret
    assert_eq!(
        lint("secret_pattern_ac_2", content),
        out(
            "a.md:2:14: error: possible GitHub token [secret-pattern]\n",
            1
        )
    );
}

#[test]
fn ac_3_ignores_placeholder_keys() {
    let content = "AKIAIOSFODNN7EXAMPLE and sk-xxxxxxxxxxxxxxxxxxxxxxxx\n"; // pragma: allowlist secret
    assert_eq!(lint("secret_pattern_ac_3", content), out("", 0));
}

#[test]
fn ac_4_reports_hard_coded_credential() {
    assert_eq!(
        lint("secret_pattern_ac_4", "password: \"s3cr3tP4ssw0rd\"\n"), // pragma: allowlist secret
        out(
            "a.md:1:1: error: possible hard-coded credential 'password' [secret-pattern]\n",
            1
        )
    );
}

#[test]
fn ac_5_reports_private_key_block() {
    assert_eq!(
        lint("secret_pattern_ac_5", "-----BEGIN RSA PRIVATE KEY-----\n"), // pragma: allowlist secret
        out("a.md:1:1: error: private key block [secret-pattern]\n", 1)
    );
}

#[test]
fn ac_6_reports_anthropic_key_in_frontmatter() {
    let content = "---\napi_key: sk-ant-abcdefghijklmnopqrstu\n---\n"; // pragma: allowlist secret
    assert_eq!(
        lint("secret_pattern_ac_6", content),
        out(
            "a.md:2:10: error: possible Anthropic API key [secret-pattern]\n",
            1
        )
    );
}

#[test]
fn ac_7_reports_local_home_paths() {
    let content = "See /home/aoi/project and /home/user/x and C:\\Users\\taro\\docs\n";
    assert_eq!(
        lint("secret_pattern_ac_7", content),
        out(
            "a.md:1:5: warning: local path '/home/aoi' [secret-pattern]\n\
             a.md:1:44: warning: local path 'C:\\Users\\taro' [secret-pattern]\n",
            0
        )
    );
}

#[test]
fn ac_8_reports_email_address() {
    assert_eq!(
        lint("secret_pattern_ac_8", AC_8_FILE),
        out(
            "a.md:1:9: warning: email address 'taro@corp.co.jp' [secret-pattern]\n",
            0
        )
    );
}

#[test]
fn ac_9_reports_phone_number_and_private_ip() {
    assert_eq!(
        lint(
            "secret_pattern_ac_9",
            "Tel 03-1234-5678, host 192.168.0.10, 8.8.8.8\n"
        ),
        out(
            "a.md:1:5: warning: phone number '03-1234-5678' [secret-pattern]\n\
             a.md:1:24: warning: private IP address '192.168.0.10' [secret-pattern]\n",
            0
        )
    );
}

#[test]
fn ac_10_allow_option_suppresses_match() {
    let sandbox = Sandbox::new("secret_pattern_ac_10");
    sandbox
        .write(
            ".md-lint.toml",
            "[rules.secret-pattern]\nallow = [\"taro@corp.co.jp\"]\n",
        )
        .write("a.md", AC_8_FILE);
    assert_eq!(sandbox.run(&ARGS), out("", 0));
}
