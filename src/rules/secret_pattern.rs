//! Rule `secret-pattern` (spec: `specs/secret-pattern/requirement.md`).
//!
//! Scans every line of the file, frontmatter, code blocks and HTML included (the spec
//! overrides contract C-29 and C-30), so it works on raw lines instead of the document model.

use std::sync::LazyLock;

use regex::{Match, Regex};

use super::Rule;
use crate::config::{OptionKind, OptionSpec, RuleConfig};
use crate::document::Document;
use crate::finding::{Finding, Severity};

/// The `secret-pattern` rule: reports strings that look like credentials or personal details.
pub struct SecretPattern;

impl Rule for SecretPattern {
    fn id(&self) -> &'static str {
        "secret-pattern"
    }

    fn options(&self) -> &'static [OptionSpec] {
        &[OptionSpec {
            name: "allow",
            kind: OptionKind::StringArray,
            default: "[]",
        }]
    }

    fn check(&self, doc: &Document, config: &RuleConfig) -> Vec<Finding> {
        let allow = config.strings("allow");
        (1..=doc.line_count())
            .flat_map(|number| {
                let start = doc.line_start(number);
                scan_line(doc.line(number), &allow).into_iter().map(
                    move |(offset, severity, message)| {
                        doc.finding_at(start + offset, severity, message)
                    },
                )
            })
            .collect()
    }
}

/// A candidate: byte offset in the line, matched text (for FR-8), severity, message.
type Hit<'a> = (usize, &'a str, Severity, String);

/// Compiles a pattern written in this file.
fn regex(pattern: &str) -> Regex {
    // Invariant: every caller passes a literal of this file, compiled by the unit tests.
    Regex::new(pattern).expect("literal pattern is valid")
}

/// FR-1: pattern, length of its fixed prefix (FR-3), message.
static CREDENTIALS: LazyLock<Vec<(Regex, usize, &'static str)>> = LazyLock::new(|| {
    [
        ("AKIA[0-9A-Z]{16}", 4, "possible AWS access key"),
        ("gh[pousr]_[A-Za-z0-9]{36,}", 4, "possible GitHub token"),
        ("sk-ant-[A-Za-z0-9_-]{20,}", 7, "possible Anthropic API key"),
        ("sk-[A-Za-z0-9]{20,}", 3, "possible secret key"),
        ("xox[abprs]-[A-Za-z0-9-]{10,}", 5, "possible Slack token"),
        ("AIza[0-9A-Za-z_-]{35}", 4, "possible Google API key"),
        // The fixed prefix is read as `-----BEGIN `.
        (
            "-----BEGIN ([A-Z]+ )*PRIVATE KEY-----",
            11,
            "private key block",
        ),
    ]
    .into_iter()
    .map(|(pattern, prefix, message)| (regex(pattern), prefix, message))
    .collect()
});

/// FR-2: group 1 is the key, group 2 the value. "Spaces" is read as U+0020 only.
static GENERIC: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r#"(?i)(api_key|api-key|apikey|secret|token|password|passwd)["']? *[:=] *["']?([A-Za-z0-9_./+=-]{12,})"#,
    )
});

/// FR-4: group 1 is the name.
static HOME_PATH: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?:/home/|/Users/|[A-Za-z]:\\Users\\)([A-Za-z0-9._-]+)[/\\]"));

/// FR-5.
static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| regex(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}"));

/// FR-6. `\d` is read as an ASCII digit.
static PHONE: LazyLock<Regex> = LazyLock::new(|| regex("0[0-9]{1,4}-[0-9]{1,4}-[0-9]{3,4}"));

/// FR-7: four groups of one to three ASCII digits; the range check is in `is_private`.
static IPV4: LazyLock<Regex> = LazyLock::new(|| regex(r"[0-9]{1,3}(?:\.[0-9]{1,3}){3}"));

/// Scans one line (without its line ending) for every pattern of FR-1 to FR-7.
///
/// `allow` is the `allow` option (FR-8): a match whose text contains one of these strings
/// is dropped. Returns one `(byte offset of the match in line, severity, message)` per
/// reported match (FR-3 placeholders and FR-2 values holding an FR-1 match are not
/// reported), in any order.
fn scan_line(line: &str, allow: &[String]) -> Vec<(usize, Severity, String)> {
    let keys = credential_matches(line);
    let key_starts: Vec<usize> = keys.iter().map(|(m, ..)| m.start()).collect();
    let mut hits = credentials(&keys);
    hits.extend(generic_credentials(line, &key_starts));
    hits.extend(home_paths(line));
    hits.extend(emails(line));
    hits.extend(phones(line));
    hits.extend(private_ips(line));
    hits.into_iter()
        .filter(|(_, text, ..)| !allow.iter().any(|allowed| text.contains(allowed.as_str())))
        .map(|(offset, _, severity, message)| (offset, severity, message))
        .collect()
}

/// Every match of `re` in `line` for which `accept(text before, match, text after)` holds.
/// After a rejected match the search resumes one byte later, so `re` must only match at an
/// ASCII character (true for every pattern passed here).
fn find_all<'a>(
    re: &Regex,
    line: &'a str,
    accept: impl Fn(&str, &str, &str) -> bool,
) -> Vec<Match<'a>> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(m) = re.find_at(line, at) {
        if accept(&line[..m.start()], m.as_str(), &line[m.end()..]) {
            at = m.end();
            found.push(m);
        } else {
            at = m.start() + 1;
        }
    }
    found
}

/// FR-1: every credential pattern match not directly preceded by an ASCII letter or digit,
/// with the length of its fixed prefix and its message. Placeholders are still included.
fn credential_matches(line: &str) -> Vec<(Match<'_>, usize, &'static str)> {
    let alnum = |c: char| c.is_ascii_alphanumeric();
    CREDENTIALS
        .iter()
        .flat_map(|(re, prefix, message)| {
            find_all(re, line, |before, _, _| !before.ends_with(alnum))
                .into_iter()
                .map(move |m| (m, *prefix, *message))
        })
        .collect()
}

/// FR-1 and FR-3: the credential matches that are not placeholders.
fn credentials<'a>(keys: &[(Match<'a>, usize, &'static str)]) -> Vec<Hit<'a>> {
    keys.iter()
        .filter(|(m, prefix, _)| !is_placeholder(&m.as_str()[*prefix..]))
        .map(|(m, _, message)| (m.start(), m.as_str(), Severity::Error, message.to_string()))
        .collect()
}

/// FR-3: `tail` contains `example`, `xxxx` or `****`, or is one repeated character.
fn is_placeholder(tail: &str) -> bool {
    let lower = tail.to_ascii_lowercase();
    let first = tail.chars().next();
    lower.contains("example")
        || lower.contains("xxxx")
        || tail.contains("****")
        || tail.chars().all(|c| Some(c) == first)
}

/// FR-2: generic credentials whose value is no placeholder and holds no FR-1 match
/// (`key_starts` are the offsets of the FR-1 matches of the line).
fn generic_credentials<'a>(line: &'a str, key_starts: &[usize]) -> Vec<Hit<'a>> {
    GENERIC
        .captures_iter(line)
        .filter_map(|caps| {
            let (whole, key, value) = (caps.get(0)?, caps.get(1)?, caps.get(2)?);
            let ignored = is_placeholder(value.as_str())
                || key_starts.iter().any(|start| value.range().contains(start));
            let message = format!("possible hard-coded credential '{}'", key.as_str());
            (!ignored).then(|| (whole.start(), whole.as_str(), Severity::Error, message))
        })
        .collect()
}

/// FR-4: local home paths. The match text for FR-8 is the reported path.
fn home_paths(line: &str) -> Vec<Hit<'_>> {
    const IGNORED: [&str; 5] = ["user", "username", "name", "yourname", "example"];
    HOME_PATH
        .captures_iter(line)
        .filter_map(|caps| {
            let name = caps.get(1)?;
            let path = &line[caps.get(0)?.start()..name.end()];
            let message = format!("local path '{path}'");
            (!IGNORED.contains(&name.as_str()))
                .then(|| (name.end() - path.len(), path, Severity::Warning, message))
        })
        .collect()
}

/// FR-5: email addresses outside the reserved domains.
fn emails(line: &str) -> Vec<Hit<'_>> {
    EMAIL
        .find_iter(line)
        .filter(|m| {
            !m.as_str()
                .split_once('@')
                .is_some_and(|(_, d)| is_reserved_domain(d))
        })
        .map(|m| {
            let message = format!("email address '{}'", m.as_str());
            (m.start(), m.as_str(), Severity::Warning, message)
        })
        .collect()
}

/// FR-5: `domain` is reserved for documentation or testing. Compared case-insensitively.
fn is_reserved_domain(domain: &str) -> bool {
    let domain = domain.to_ascii_lowercase();
    let under = |root: &&str| domain == *root || domain.ends_with(&format!(".{root}"));
    ["example.com", "example.org", "example.net"]
        .iter()
        .any(under)
        || [".example", ".test", ".invalid", ".localhost"]
            .iter()
            .any(|suffix| domain.ends_with(suffix))
}

/// FR-6: Japanese phone numbers.
fn phones(line: &str) -> Vec<Hit<'_>> {
    let edge = |c: char| c.is_ascii_digit() || c == '-';
    let accept = |before: &str, number: &str, after: &str| {
        let digits = number.bytes().filter(u8::is_ascii_digit).count();
        (10..=11).contains(&digits) && !before.ends_with(edge) && !after.starts_with(edge)
    };
    find_all(&PHONE, line, accept)
        .into_iter()
        .map(|m| {
            let message = format!("phone number '{}'", m.as_str());
            (m.start(), m.as_str(), Severity::Warning, message)
        })
        .collect()
}

/// FR-7: private IPv4 addresses.
fn private_ips(line: &str) -> Vec<Hit<'_>> {
    let digit = |c: char| c.is_ascii_digit();
    let accept = |before: &str, address: &str, after: &str| {
        is_private(address)
            && !before.strip_suffix('.').unwrap_or(before).ends_with(digit)
            && !after.strip_prefix('.').unwrap_or(after).starts_with(digit)
    };
    find_all(&IPV4, line, accept)
        .into_iter()
        .map(|m| {
            let message = format!("private IP address '{}'", m.as_str());
            (m.start(), m.as_str(), Severity::Warning, message)
        })
        .collect()
}

/// FR-7: `address` (four dot-separated digit groups) has every octet in 0 to 255 and lies in
/// `10.0.0.0/8`, `172.16.0.0/12` or `192.168.0.0/16`.
fn is_private(address: &str) -> bool {
    // An octet over 255 fails to parse, which leaves fewer than four and matches nothing.
    let octets: Vec<u8> = address.split('.').filter_map(|o| o.parse().ok()).collect();
    matches!(
        octets[..],
        [10, _, _, _] | [172, 16..=31, _, _] | [192, 168, _, _]
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use Severity::{Error, Warning};

    // Sample strings of the spec's acceptance criteria (obviously fake).
    const AWS: &str = "AKIAABCDEFGHIJKLMNOP"; // pragma: allowlist secret
    const GITHUB: &str = "ghp_abcdefghijabcdefghijabcdefghijabcdef"; // pragma: allowlist secret
    const ANTHROPIC: &str = "sk-ant-abcdefghijklmnopqrstu"; // pragma: allowlist secret
    const PASSWORD: &str = "s3cr3tP4ssw0rd"; // pragma: allowlist secret

    /// Hits of `line` with no allow list, sorted by offset.
    fn scan(line: &str) -> Vec<(usize, Severity, String)> {
        scan_allow(line, &[])
    }

    fn scan_allow(line: &str, allow: &[&str]) -> Vec<(usize, Severity, String)> {
        let allow: Vec<String> = allow.iter().map(|s| s.to_string()).collect();
        let mut hits = scan_line(line, &allow);
        hits.sort_by_key(|hit| hit.0);
        hits
    }

    fn hit(offset: usize, severity: Severity, message: &str) -> (usize, Severity, String) {
        (offset, severity, message.to_string())
    }

    /// `(line, column, severity, message)` of every finding of `check` with default options.
    fn check(text: &str) -> Vec<(usize, usize, Severity, String)> {
        let doc = Document::new(0, "a.md", text);
        let mut findings = SecretPattern.check(&doc, &RuleConfig::defaults(&SecretPattern));
        crate::finding::sort(&mut findings);
        findings
            .into_iter()
            .map(|f| (f.line, f.column, f.severity, f.message))
            .collect()
    }

    #[test]
    fn fr_1_aws_access_key() {
        assert_eq!(
            scan(&format!("key: {AWS}")),
            [hit(5, Error, "possible AWS access key")]
        );
    }

    #[test]
    fn fr_1_github_token() {
        assert_eq!(scan(GITHUB), [hit(0, Error, "possible GitHub token")]);
    }

    #[test]
    fn fr_1_anthropic_key_is_not_also_a_secret_key() {
        assert_eq!(
            scan(&format!("x {ANTHROPIC}")),
            [hit(2, Error, "possible Anthropic API key")]
        );
    }

    /// An obviously fake value: the first `n` characters of a repeated alphabet.
    fn fake(n: usize) -> String {
        "abcdefghijklmnopqrstuvwxyz"
            .chars()
            .cycle()
            .take(n)
            .collect()
    }

    #[test]
    fn fr_1_secret_key() {
        assert_eq!(
            scan(&format!("k sk-{}", fake(20))),
            [hit(2, Error, "possible secret key")]
        );
        assert_eq!(scan(&format!("sk-{}", fake(19))), []);
    }

    #[test]
    fn fr_1_slack_token() {
        assert_eq!(
            scan(&format!("xoxb-{}", fake(10))),
            [hit(0, Error, "possible Slack token")]
        );
        assert_eq!(scan(&format!("xoxz-{}", fake(10))), []);
    }

    #[test]
    fn fr_1_google_api_key() {
        assert_eq!(
            scan(&format!("(AIza{})", fake(35))),
            [hit(1, Error, "possible Google API key")]
        );
        assert_eq!(scan(&format!("AIza{}", fake(34))), []);
    }

    #[test]
    fn fr_1_private_key_block_with_and_without_algorithm() {
        let message = "private key block";
        assert_eq!(
            scan("-----BEGIN RSA PRIVATE KEY-----"), // pragma: allowlist secret
            [hit(0, Error, message)]
        );
        assert_eq!(
            scan("-----BEGIN PRIVATE KEY-----"), // pragma: allowlist secret
            [hit(0, Error, message)]
        );
        assert_eq!(
            scan("  -----BEGIN OPENSSH PRIVATE KEY-----"), // pragma: allowlist secret
            [hit(2, Error, message)]
        );
        assert_eq!(scan("-----BEGIN PUBLIC KEY-----"), []);
    }

    #[test]
    fn fr_1_not_matched_after_ascii_letter_or_digit() {
        assert_eq!(scan(&format!("x{AWS}")), []);
        assert_eq!(scan(&format!("9{AWS}")), []);
        assert_eq!(
            scan(&format!("({AWS})")),
            [hit(1, Error, "possible AWS access key")]
        );
    }

    #[test]
    fn fr_1_is_case_sensitive_and_needs_full_length() {
        assert_eq!(scan(&AWS.to_lowercase()), []);
        assert_eq!(scan(&AWS[..AWS.len() - 1]), []);
    }

    #[test]
    fn fr_1_message_never_contains_the_value() {
        for (_, _, message) in scan(&format!("{AWS} {GITHUB} {ANTHROPIC}")) {
            assert!(!message.contains("ABCDEFGH") && !message.contains("abcdefgh"));
        }
    }

    #[test]
    fn fr_1_two_matches_on_one_line() {
        assert_eq!(
            scan(&format!("{AWS} {GITHUB}")),
            [
                hit(0, Error, "possible AWS access key"),
                hit(21, Error, "possible GitHub token"),
            ]
        );
    }

    #[test]
    fn fr_2_generic_credential_with_quotes() {
        assert_eq!(
            scan(&format!("password: \"{PASSWORD}\"")),
            [hit(0, Error, "possible hard-coded credential 'password'")]
        );
    }

    #[test]
    fn fr_2_key_is_reported_as_written() {
        for key in [
            "api_key", "api-key", "apikey", "secret", "token", "password", "passwd", "API_KEY",
            "Token",
        ] {
            assert_eq!(
                scan(&format!("{key} = '{PASSWORD}'")),
                [hit(
                    0,
                    Error,
                    &format!("possible hard-coded credential '{key}'")
                )]
            );
        }
    }

    #[test]
    fn fr_2_separator_forms() {
        let found = [hit(0, Error, "possible hard-coded credential 'token'")];
        assert_eq!(scan(&format!("token={PASSWORD}")), found);
        assert_eq!(scan(&format!("token:{PASSWORD}")), found);
        assert_eq!(scan(&format!("token  :  {PASSWORD}")), found);
        // Quote after the key (JSON style): the match starts at the key, not the quote before it.
        assert_eq!(
            scan(&format!("\"token\": \"{PASSWORD}\"")),
            [hit(1, Error, "possible hard-coded credential 'token'")]
        );
    }

    #[test]
    fn fr_2_needs_separator_and_twelve_value_characters() {
        assert_eq!(scan(&format!("password {PASSWORD}")), []);
        assert_eq!(scan(&format!("password: {}", &PASSWORD[..11])), []);
        assert_eq!(
            scan(&format!("password: {}", &PASSWORD[..12])),
            [hit(0, Error, "possible hard-coded credential 'password'")]
        );
        assert_eq!(scan("the password: see the vault"), []);
    }

    #[test]
    fn fr_2_value_with_fr_1_match_is_reported_once() {
        assert_eq!(
            scan(&format!("export TOKEN={GITHUB}")),
            [hit(13, Error, "possible GitHub token")]
        );
        assert_eq!(
            scan(&format!("api_key: {ANTHROPIC}")),
            [hit(9, Error, "possible Anthropic API key")]
        );
    }

    #[test]
    fn fr_3_placeholders_are_ignored() {
        assert_eq!(scan("AKIAIOSFODNN7EXAMPLE"), []); // pragma: allowlist secret
        assert_eq!(scan("sk-xxxxxxxxxxxxxxxxxxxxxxxx"), []);
        assert_eq!(scan("sk-XXXXXXXXXXXXXXXXXXXXXXXX"), []);
        assert_eq!(scan("password: my-example-value"), []);
        assert_eq!(scan("password: abcdXXXXefghijkl"), []);
        assert_eq!(scan("token: aaaaaaaaaaaaaaaa"), []);
        assert_eq!(scan("token = AKIAIOSFODNN7EXAMPLE"), []); // pragma: allowlist secret
    }

    #[test]
    fn fr_4_home_paths() {
        assert_eq!(
            scan("See /home/aoi/project"),
            [hit(4, Warning, "local path '/home/aoi'")]
        );
        assert_eq!(
            scan("/Users/taro.y-1/x"),
            [hit(0, Warning, "local path '/Users/taro.y-1'")]
        );
        assert_eq!(
            scan(r"at C:\Users\taro\docs"),
            [hit(3, Warning, r"local path 'C:\Users\taro'")]
        );
    }

    #[test]
    fn fr_4_name_must_be_followed_by_a_separator() {
        assert_eq!(scan("/home/aoi"), []);
        assert_eq!(scan("/home/aoi and more"), []);
        assert_eq!(scan("/home/"), []);
    }

    #[test]
    fn fr_4_placeholder_names_are_ignored() {
        for name in ["user", "username", "name", "yourname", "example"] {
            assert_eq!(scan(&format!("/home/{name}/x")), [], "{name}");
            assert_eq!(scan(&format!("/Users/{name}/x")), [], "{name}");
            assert_eq!(scan(&format!(r"C:\Users\{name}\x")), [], "{name}");
        }
        assert_eq!(
            scan("/home/user2/x"),
            [hit(0, Warning, "local path '/home/user2'")]
        );
    }

    #[test]
    fn fr_5_email_address() {
        assert_eq!(
            scan("Contact taro@corp.co.jp."),
            [hit(8, Warning, "email address 'taro@corp.co.jp'")]
        );
        assert_eq!(
            scan("<t.y+tag@notexample.com>"),
            [hit(1, Warning, "email address 't.y+tag@notexample.com'")]
        );
    }

    #[test]
    fn fr_5_reserved_domains_are_ignored() {
        for address in [
            "a@example.com",
            "a@example.org",
            "a@example.net",
            "a@mail.example.com",
            "a@corp.example",
            "a@corp.test",
            "a@corp.invalid",
            "a@corp.localhost",
        ] {
            assert_eq!(scan(&format!("mail {address} now")), [], "{address}");
        }
    }

    #[test]
    fn fr_6_phone_number() {
        assert_eq!(
            scan("Tel 03-1234-5678,"),
            [hit(4, Warning, "phone number '03-1234-5678'")]
        );
        assert_eq!(
            scan("090-1234-5678"),
            [hit(0, Warning, "phone number '090-1234-5678'")]
        );
        assert_eq!(
            scan("0120-123-456"),
            [hit(0, Warning, "phone number '0120-123-456'")]
        );
    }

    #[test]
    fn fr_6_digit_count_and_boundaries() {
        assert_eq!(scan("03-123-456"), []); // 8 digits
        assert_eq!(scan("01234-1234-5678"), []); // 13 digits
        assert_eq!(scan("103-1234-5678"), []);
        assert_eq!(scan("03-1234-56789"), []);
        assert_eq!(scan("03-1234-5678-9"), []);
        assert_eq!(scan("1-03-1234-5678"), []);
        assert_eq!(scan("13-1234-5678"), []);
    }

    #[test]
    fn fr_7_private_ip_ranges() {
        for address in [
            "10.0.0.1",
            "10.255.255.255",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.0.10",
        ] {
            assert_eq!(
                scan(&format!("host {address}, up")),
                [hit(5, Warning, &format!("private IP address '{address}'"))]
            );
        }
        // A sentence-ending period is not "`.` plus digit".
        assert_eq!(
            scan("10.0.0.1."),
            [hit(0, Warning, "private IP address '10.0.0.1'")]
        );
    }

    #[test]
    fn fr_7_public_malformed_and_embedded_addresses() {
        for text in [
            "8.8.8.8",
            "172.15.0.1",
            "172.32.0.1",
            "192.169.0.1",
            "11.0.0.1",
            "10.0.0.256",
            "10.0.0",
            "110.0.0.1",
            "10.0.0.1.5",
            "1.10.0.0.1",
            "10.0.0.12345",
        ] {
            assert_eq!(scan(text), [], "{text}");
        }
    }

    #[test]
    fn fr_8_allow_drops_matches_containing_a_listed_string() {
        assert_eq!(
            scan_allow("taro@corp.co.jp /home/aoi/x", &["corp.co.jp"]),
            [hit(16, Warning, "local path '/home/aoi'")]
        );
        assert_eq!(scan_allow(&format!("key: {AWS}"), &["AKIAABCD"]), []);
        assert_eq!(
            scan_allow("192.168.0.10 10.0.0.1", &["nothing", "192.168."]),
            [hit(13, Warning, "private IP address '10.0.0.1'")]
        );
    }

    #[test]
    fn fr_8_allow_option_is_declared_with_empty_default() {
        assert_eq!(
            SecretPattern.options(),
            [OptionSpec {
                name: "allow",
                kind: OptionKind::StringArray,
                default: "[]",
            }]
        );
    }

    #[test]
    fn fr_8_check_reads_allow_from_config() {
        let doc = Document::new(0, "a.md", "taro@corp.co.jp\n10.0.0.1\n");
        let mut config = RuleConfig::defaults(&SecretPattern);
        let allow = toml::Value::Array(vec![toml::Value::String("taro@".to_string())]);
        config.values.insert("allow".to_string(), allow);
        let findings = SecretPattern.check(&doc, &config);
        let messages: Vec<_> = findings.iter().map(|f| f.message.as_str()).collect();
        assert_eq!(messages, ["private IP address '10.0.0.1'"]);
    }

    #[test]
    fn no_findings_in_empty_whitespace_or_clean_text() {
        assert_eq!(scan(""), []);
        assert_eq!(scan("   \t"), []);
        assert_eq!(check(""), []);
        assert_eq!(check(" \n\n"), []);
        assert_eq!(check("# Title\n\nPlain text, version 1.2.3.\n"), []);
    }

    #[test]
    fn check_reports_line_and_character_column() {
        assert_eq!(
            check(&format!("# T\n\n鍵は {AWS}\n")),
            [(3, 4, Error, "possible AWS access key".to_string())]
        );
    }

    #[test]
    fn check_handles_crlf_and_no_trailing_newline() {
        // The CR is not part of the line (C-9): `/home/aoi\r` has no separator after the name.
        assert_eq!(
            check("a\r\n/home/aoi\r\ntaro@corp.co.jp"),
            [(3, 1, Warning, "email address 'taro@corp.co.jp'".to_string())]
        );
    }

    #[test]
    fn check_scans_frontmatter_code_and_html() {
        let text = format!(
            "---\napi_key: {ANTHROPIC}\n---\n\n```sh\nexport TOKEN={GITHUB}\n```\n\n    {AWS}\n\n<div>10.0.0.1</div>\n\n`taro@corp.co.jp`\n"
        );
        assert_eq!(
            check(&text),
            [
                (2, 10, Error, "possible Anthropic API key".to_string()),
                (6, 14, Error, "possible GitHub token".to_string()),
                (9, 5, Error, "possible AWS access key".to_string()),
                (11, 6, Warning, "private IP address '10.0.0.1'".to_string()),
                (
                    13,
                    2,
                    Warning,
                    "email address 'taro@corp.co.jp'".to_string()
                ),
            ]
        );
    }
}
