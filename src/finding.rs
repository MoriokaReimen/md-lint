//! Findings: what a rule reports, and the one place that formats them (contract C-13).

use std::fmt;

/// Severity of a finding (contract C-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Makes the exit code 1 (contract C-20).
    Error,
    /// Reported without changing the exit code.
    Warning,
}

impl Severity {
    /// The word printed in a finding and written in the configuration: `error` or `warning`.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }

    /// Parses `error` or `warning`; any other text gives `None`.
    pub fn parse(text: &str) -> Option<Severity> {
        match text {
            "error" => Some(Severity::Error),
            "warning" => Some(Severity::Warning),
            _ => None,
        }
    }
}

/// One finding of one rule in one file.
///
/// Rules build findings with [`crate::document::Document::finding`] or
/// [`crate::document::Document::finding_at`] and leave `rule` empty; the runner
/// fills in the rule ID and applies a configured severity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Index of the file in lint order (contract C-7); the first sort key.
    pub file: usize,
    /// Displayed path of the file (contract C-6).
    pub path: String,
    /// 1-based line in the original file (contract C-15).
    pub line: usize,
    /// 1-based column in characters (contract C-16).
    pub column: usize,
    /// Severity, before or after the configured override.
    pub severity: Severity,
    /// ID of the rule that reported it; set by the runner.
    pub rule: &'static str,
    /// Message text as defined in the rule's spec.
    pub message: String,
}

impl fmt::Display for Finding {
    /// Formats as `<path>:<line>:<column>: <severity>: <message> [<rule-id>]` (contract C-13).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}: {} [{}]",
            self.path,
            self.line,
            self.column,
            self.severity.as_str(),
            self.message,
            self.rule
        )
    }
}

/// Sorts findings by file, line, column, rule ID, then message (contract C-17).
pub fn sort(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        (a.file, a.line, a.column, a.rule, &a.message)
            .cmp(&(b.file, b.line, b.column, b.rule, &b.message))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(file: usize, line: usize, column: usize, rule: &'static str) -> Finding {
        Finding {
            file,
            path: format!("f{file}.md"),
            line,
            column,
            severity: Severity::Warning,
            rule,
            message: "m".to_string(),
        }
    }

    #[test]
    fn c_13_display_format() {
        let mut f = finding(0, 2, 3, "heading-hierarchy");
        f.severity = Severity::Error;
        assert_eq!(f.to_string(), "f0.md:2:3: error: m [heading-hierarchy]");
    }

    #[test]
    fn c_17_sort_order() {
        let mut all = vec![
            finding(1, 1, 1, "a"),
            finding(0, 2, 1, "b"),
            finding(0, 2, 1, "a"),
            finding(0, 1, 9, "z"),
        ];
        sort(&mut all);
        let keys: Vec<_> = all.iter().map(|f| (f.file, f.line, f.rule)).collect();
        assert_eq!(keys, [(0, 1, "z"), (0, 2, "a"), (0, 2, "b"), (1, 1, "a")]);
    }

    #[test]
    fn severity_round_trip() {
        assert_eq!(Severity::parse("error"), Some(Severity::Error));
        assert_eq!(
            Severity::parse(Severity::Warning.as_str()),
            Some(Severity::Warning)
        );
        assert_eq!(Severity::parse("info"), None);
    }
}
