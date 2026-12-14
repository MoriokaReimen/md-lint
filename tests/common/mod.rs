//! Shared helpers for integration tests: a temporary directory unique to one test and a
//! runner for the compiled `md-lint` binary. Use with `mod common;`.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// What one `md-lint` run produced.
#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub stdout: String,
    pub stderr: String,
    pub code: Option<i32>,
}

/// A temporary directory that holds only the files a test writes. Removed on drop.
pub struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    /// Creates a directory unique to `name` (use the test's name) and this process, holding
    /// `.md-lint.toml` = `target = ["**"]` (contract C-24: an AC that does not mention
    /// `.md-lint.toml` assumes that file, so every file is linted, a lint run creates no file
    /// and prints no `created` line).
    pub fn new(name: &str) -> Sandbox {
        let sandbox = Sandbox::empty(name);
        sandbox.write(".md-lint.toml", TARGET_ALL);
        sandbox
    }

    /// Creates an empty directory unique to `name` (use the test's name) and this process.
    pub fn empty(name: &str) -> Sandbox {
        let dir = std::env::temp_dir().join(format!("md-lint-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Sandbox { dir }
    }

    /// The directory's path.
    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// Writes `content` to the relative path `file`, creating parent directories.
    pub fn write(&self, file: &str, content: impl AsRef<[u8]>) -> &Sandbox {
        let path = self.dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
        self
    }

    /// Writes the configuration text `config` of an acceptance criterion to `.md-lint.toml`,
    /// read as contract C-43 says: `target = ["**"]` followed by `config`. Use it only for
    /// text without a `target` key.
    pub fn write_config(&self, config: impl AsRef<str>) -> &Sandbox {
        self.write_config_at(".md-lint.toml", config)
    }

    /// [`Sandbox::write_config`] for the configuration file at the relative path `file`.
    pub fn write_config_at(&self, file: &str, config: impl AsRef<str>) -> &Sandbox {
        self.write(file, with_target(config.as_ref()))
    }

    /// Reads the relative path `file`; `None` when it does not exist.
    pub fn read(&self, file: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join(file)).ok()
    }

    /// Runs `md-lint <args>` in the directory.
    pub fn run(&self, args: &[&str]) -> Run {
        self.run_env(args, &[])
    }

    /// Runs `md-lint <args>` in the directory with extra environment variables.
    pub fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> Run {
        let output = Command::new(env!("CARGO_BIN_EXE_md-lint"))
            .args(args)
            .envs(env.iter().copied())
            .current_dir(&self.dir)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        Run {
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
            code: output.status.code(),
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The configuration line that selects every file (contract C-24, C-39).
pub const TARGET_ALL: &str = "target = [\"**\"]\n";

/// `config` as contract C-43 reads configuration text without a `target` key: the line
/// `target = ["**"]` followed by `config`.
pub fn with_target(config: &str) -> String {
    format!("{TARGET_ALL}{config}")
}

/// A run with the given stdout, empty stderr and exit code. Stdout lines end with `\n`.
pub fn out(stdout: &str, code: i32) -> Run {
    Run {
        stdout: stdout.to_string(),
        stderr: String::new(),
        code: Some(code),
    }
}
