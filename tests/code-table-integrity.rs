//! Integration tests for spec `code-table-integrity`.

mod common;

use common::{Run, Sandbox, out};

const RULE: &str = "code-table-integrity";
const AC_9: &str = "| a | b | c |\n|---|---|---|\n| 1 |  |  |\n| 1 |  | 3 |\n";

/// Runs `md-lint --rule code-table-integrity a.md` on `a.md` = `content`.
fn lint(name: &str, content: &str) -> Run {
    let sandbox = Sandbox::new(name);
    sandbox.write("a.md", content);
    sandbox.run(&["--rule", RULE, "a.md"])
}

#[test]
fn ac_1_reports_unclosed_fence_at_end_of_document() {
    assert_eq!(
        lint("cti_ac_1", "# A\n```rust\nfn main() {}\n"),
        out(
            "a.md:2:1: error: unclosed code fence [code-table-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_2_reports_unclosed_fence_ended_by_its_list_item() {
    assert_eq!(
        lint("cti_ac_2", "- a\n  ```sh\n  x\n- b\n"),
        out(
            "a.md:2:3: error: unclosed code fence [code-table-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_3_reports_code_block_without_language() {
    assert_eq!(
        lint("cti_ac_3", "```\nx\n```\n"),
        out(
            "a.md:1:1: warning: code block without language [code-table-integrity]\n",
            0
        )
    );
}

#[test]
fn ac_4_accepts_closed_fences_with_language() {
    assert_eq!(
        lint("cti_ac_4", "```rust\nx\n```\n~~~toml\ny\n~~~\n"),
        out("", 0)
    );
}

#[test]
fn ac_5_reports_body_rows_with_other_cell_count() {
    assert_eq!(
        lint(
            "cti_ac_5",
            "| a | b | c |\n|---|---|---|\n| 1 | 2 |\n| 1 | 2 | 3 | 4 |\n| 1 | 2 | 3 |\n"
        ),
        out(
            "a.md:3:1: error: cell count 2 differs from header (3) [code-table-integrity]\n\
             a.md:4:1: error: cell count 4 differs from header (3) [code-table-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_6_reports_delimiter_row_with_other_cell_count() {
    assert_eq!(
        lint("cti_ac_6", "| a | b |\n|---|\n| 1 | 2 |\n"),
        out(
            "a.md:2:1: error: delimiter row cell count 1 differs from header (2) [code-table-integrity]\n",
            1
        )
    );
}

#[test]
fn ac_7_escaped_pipe_does_not_split_cells() {
    assert_eq!(lint("cti_ac_7", "a | b\n--|--\n1 | c\\|d\n"), out("", 0));
}

#[test]
fn ac_8_ignores_table_lines_inside_code_block() {
    assert_eq!(
        lint("cti_ac_8", "```text\n| a | b |\n|---|---|\n| 1 |\n```\n"),
        out("", 0)
    );
}

#[test]
fn ac_9_reports_run_of_empty_cells() {
    assert_eq!(
        lint("cti_ac_9", AC_9),
        out(
            "a.md:3:1: warning: 2 consecutive empty table cells [code-table-integrity]\n",
            0
        )
    );
}

#[test]
fn ac_10_max_empty_run_raises_the_limit() {
    let sandbox = Sandbox::new("cti_ac_10");
    sandbox
        .write(
            ".md-lint.toml",
            "[rules.code-table-integrity]\nmax_empty_run = 2\n",
        )
        .write("a.md", AC_9);
    assert_eq!(sandbox.run(&["--rule", RULE, "a.md"]), out("", 0));
}

#[test]
fn fr_1_fr_2_fr_6_fr_7_findings_follow_contract_order() {
    // Same position: ordered by message (contract C-17). Lines count frontmatter (C-15).
    assert_eq!(
        lint(
            "cti_order",
            "---\ntitle: a\n---\n| a | b | c |\n|---|---|---|\n| 1 |  |  |  |\n\n```\nx\n"
        ),
        out(
            "a.md:6:1: warning: 3 consecutive empty table cells [code-table-integrity]\n\
             a.md:6:1: error: cell count 4 differs from header (3) [code-table-integrity]\n\
             a.md:8:1: warning: code block without language [code-table-integrity]\n\
             a.md:8:1: error: unclosed code fence [code-table-integrity]\n",
            1
        )
    );
}
