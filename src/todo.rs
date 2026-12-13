//! The TODO file: the findings of a run as a Markdown task list grouped by file
//! (spec `todo-output`, FR-3 and FR-4). Pure; writing the file is the CLI's job.

use crate::finding::Finding;

/// Renders the text of the TODO file for `findings`.
///
/// `findings` must already be in contract C-17 order (see [`crate::finding::sort`]).
/// The result starts with `# md-lint TODO` and a blank line. Each file that has findings
/// (consecutive findings with the same [`Finding::file`]) then gets `## <path>`, a blank
/// line and one `- [ ] <finding>` line per finding, formatted as on stdout (contract C-13);
/// groups are separated by one blank line. With no findings the body is `No findings.`.
/// The text always ends with exactly one line feed.
pub fn render(findings: &[Finding]) -> String {
    let mut text = String::from("# md-lint TODO\n");
    if findings.is_empty() {
        text.push_str("\nNo findings.\n");
    }
    for group in findings.chunk_by(|a, b| a.file == b.file) {
        text.push_str(&format!("\n## {}\n\n", group[0].path));
        for finding in group {
            text.push_str(&format!("- [ ] {finding}\n"));
        }
    }
    text
}

/// The name of the TODO file written by `--todo` and by the TUI's `t` key (spec
/// `todo-output` FR-1, spec `tui` FR-31): `todo-<time>.md`, where `<time>` is the current
/// local time in ISO 8601 basic format `YYYYMMDDTHHMMSS`, e.g. `todo-20261213T102030.md`.
pub fn default_file_name() -> String {
    chrono::Local::now()
        .format("todo-%Y%m%dT%H%M%S.md")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Severity;

    fn finding(file: usize, path: &str, line: usize, message: &str) -> Finding {
        Finding {
            file,
            path: path.to_string(),
            line,
            column: 1,
            severity: Severity::Error,
            rule: "heading-hierarchy",
            message: message.to_string(),
        }
    }

    #[test]
    fn fr_4_no_findings() {
        assert_eq!(render(&[]), "# md-lint TODO\n\nNo findings.\n");
    }

    #[test]
    fn fr_3_one_finding() {
        let findings = [finding(0, "a.md", 2, "heading level skipped (1 -> 3)")];
        assert_eq!(
            render(&findings),
            "# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n"
        );
    }

    #[test]
    fn fr_3_groups_by_file_separated_by_one_blank_line() {
        // File index 1 has no findings, so it gets no group.
        let findings = [
            finding(0, "a.md", 2, "heading level skipped (1 -> 3)"),
            finding(2, "b.md", 2, "empty heading"),
            finding(2, "b.md", 3, "heading level skipped (2 -> 4)"),
        ];
        assert_eq!(
            render(&findings),
            "# md-lint TODO\n\n## a.md\n\n- [ ] a.md:2:1: error: heading level skipped (1 -> 3) [heading-hierarchy]\n\n## b.md\n\n- [ ] b.md:2:1: error: empty heading [heading-hierarchy]\n- [ ] b.md:3:1: error: heading level skipped (2 -> 4) [heading-hierarchy]\n"
        );
    }

    #[test]
    fn fr_3_finding_line_matches_stdout_format() {
        let mut f = finding(0, "docs/日本語.md", 12, "m");
        f.column = 7;
        f.severity = Severity::Warning;
        f.rule = "word-lint";
        assert_eq!(
            render(std::slice::from_ref(&f)),
            format!("# md-lint TODO\n\n## docs/日本語.md\n\n- [ ] {f}\n")
        );
    }

    #[test]
    fn fr_3_ends_with_single_line_feed() {
        let text = render(&[finding(0, "a.md", 1, "m"), finding(1, "b.md", 1, "m")]);
        assert!(text.ends_with("[heading-hierarchy]\n"), "{text:?}");
        assert!(!text.ends_with("\n\n"), "{text:?}");
    }
}
