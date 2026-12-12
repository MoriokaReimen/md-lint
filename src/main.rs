//! `md-lint` binary: starts the tokio runtime and hands over to [`md_lint::cli::run`].
#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    md_lint::cli::run().await
}
