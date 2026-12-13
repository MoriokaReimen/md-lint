//! Integration tests for spec `context-clarity`.

mod common;

use common::{Sandbox, out};

const ARGS: [&str; 3] = ["--rule", "context-clarity", "a.md"];

#[test]
fn ac_1_reports_japanese_reference() {
    let sandbox = Sandbox::new("context_clarity_ac_1");
    sandbox.write("a.md", "上記の設定を使う。\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: context-dependent reference '上記' [context-clarity]\n",
            0
        )
    );
}

#[test]
fn ac_2_reports_english_references_as_written() {
    let sandbox = Sandbox::new("context_clarity_ac_2");
    sandbox.write(
        "a.md",
        "See below for details. The following steps apply.\n",
    );
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: context-dependent reference 'See below' [context-clarity]\n\
             a.md:1:24: warning: context-dependent reference 'The following' [context-clarity]\n",
            0
        )
    );
}

#[test]
fn ac_3_reports_heading_but_not_code_span() {
    let sandbox = Sandbox::new("context_clarity_ac_3");
    sandbox.write("a.md", "# 上記の補足\n\n`上記`\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:3: warning: context-dependent reference '上記' [context-clarity]\n",
            0
        )
    );
}

#[test]
fn ac_4_reports_japanese_instruction() {
    let sandbox = Sandbox::new("context_clarity_ac_4");
    sandbox.write("a.md", "必要に応じて再起動する。\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: ambiguous instruction '必要に応じて' [context-clarity]\n",
            0
        )
    );
}

#[test]
fn ac_5_reports_english_instruction() {
    let sandbox = Sandbox::new("context_clarity_ac_5");
    sandbox.write("a.md", "Restart as needed.\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:9: warning: ambiguous instruction 'as needed' [context-clarity]\n",
            0
        )
    );
}

#[test]
fn ac_6_longest_extra_reference_wins_at_same_start() {
    let sandbox = Sandbox::new("context_clarity_ac_6");
    sandbox.write(
        ".md-lint.toml",
        "[rules.context-clarity]\nextra_references = [\"上記の\"]\n",
    );
    sandbox.write("a.md", "上記の値。As mentioned earlier, it works.\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: context-dependent reference '上記の' [context-clarity]\n\
             a.md:1:6: warning: context-dependent reference 'As mentioned earlier' [context-clarity]\n",
            0
        )
    );
}

#[test]
fn ac_7_extra_references_and_instructions() {
    let sandbox = Sandbox::new("context_clarity_ac_7");
    sandbox.write(
        ".md-lint.toml",
        "[rules.context-clarity]\nextra_references = [\"前出\"]\nextra_instructions = [\"状況次第で\"]\n",
    );
    sandbox.write("a.md", "前出の値を状況次第で変える。\n");
    assert_eq!(
        sandbox.run(&ARGS),
        out(
            "a.md:1:1: warning: context-dependent reference '前出' [context-clarity]\n\
             a.md:1:6: warning: ambiguous instruction '状況次第で' [context-clarity]\n",
            0
        )
    );
}
