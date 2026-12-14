//! Build script: records the short git hash of the source as `MD_LINT_GIT_HASH`
//! (spec `version-info` FR-1). Any git failure gives `unknown`; the build never fails.

use std::process::Command;

/// Runs `git` with `args` and returns its trimmed stdout, or `None` when git is missing
/// or exits with an error.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    out.status.success().then(|| text.trim().to_string())
}

/// The hash of FR-1: 7 lower-case hex digits, `-dirty` when tracked files changed, or
/// `unknown` when `git` (a runner like [`git`]) fails. Takes the runner so tests can fake it.
fn hash(git: impl Fn(&[&str]) -> Option<String>) -> String {
    let label = || {
        let head = git(&["rev-parse", "--short=7", "HEAD"])?;
        let status = git(&["status", "--porcelain", "--untracked-files=no"])?;
        Some(if status.is_empty() {
            head
        } else {
            format!("{head}-dirty")
        })
    };
    label().unwrap_or_else(|| "unknown".to_string())
}

fn main() {
    // `.git` is a file in a worktree, so ask git for the real paths.
    let mut watched = vec![
        "HEAD".to_string(),
        "index".to_string(),
        "packed-refs".to_string(),
    ];
    watched.extend(git(&["symbolic-ref", "-q", "HEAD"]));
    for name in watched {
        // A missing path (e.g. no packed-refs) would make Cargo rerun this on every build.
        let path = git(&["rev-parse", "--git-path", &name]);
        if let Some(path) = path.filter(|p| std::path::Path::new(p).exists()) {
            println!("cargo::rerun-if-changed={path}");
        }
    }
    // shortcut: edits to tracked files outside these paths do not refresh `-dirty` until
    // the next rebuild for another reason; watch more paths if that matters.
    for path in ["build.rs", "Cargo.toml", "src"] {
        println!("cargo::rerun-if-changed={path}");
    }
    println!("cargo::rustc-env=MD_LINT_GIT_HASH={}", hash(git));
}

// Cargo never tests a build script, so `src/lib.rs` compiles this file as a test module.
#[cfg(test)]
mod tests {
    use super::hash;

    /// A fake git: `head` answers `rev-parse`, `status` answers `status`.
    fn fake(
        head: Option<&'static str>,
        status: Option<&'static str>,
    ) -> impl Fn(&[&str]) -> Option<String> {
        move |args| match args[0] {
            "rev-parse" => head.map(String::from),
            "status" => status.map(String::from),
            other => panic!("unexpected git {other}"),
        }
    }

    #[test]
    fn fr_1_clean_tree_gives_bare_hash() {
        assert_eq!(hash(fake(Some("abc1234"), Some(""))), "abc1234");
    }

    #[test]
    fn fr_1_changed_tracked_file_gives_dirty() {
        assert_eq!(
            hash(fake(Some("abc1234"), Some("M src/lib.rs"))),
            "abc1234-dirty"
        );
    }

    #[test]
    fn fr_1_no_git_or_no_repo_gives_unknown() {
        assert_eq!(hash(fake(None, None)), "unknown");
    }

    #[test]
    fn fr_1_failing_status_gives_unknown() {
        assert_eq!(hash(fake(Some("abc1234"), None)), "unknown");
    }
}
