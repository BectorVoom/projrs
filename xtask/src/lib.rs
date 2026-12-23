//! Development tasks for projrs.

#![deny(unsafe_code)]

pub mod api_coverage;
pub mod bench_report;
pub mod build_db;
pub mod check;
pub mod lint_source;
pub mod models;
mod operation_texts;
pub mod reference;
mod reference_inputs;
pub mod rust_index;
mod searches;
pub mod test_coverage;
pub mod text_samples;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// Root directory of the repository.
#[must_use]
pub fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_owned()
}

/// Runs a command in the repository root and fails if it fails.
fn run(command: &mut Command) -> Result<()> {
    eprintln!("> {command:?}");
    let status = command
        .current_dir(repository_root())
        .status()
        .with_context(|| format!("cannot start {command:?}"))?;
    ensure!(status.success(), "{command:?} failed with {status}");
    Ok(())
}

/// Runs a command in the repository root and returns its standard output.
fn output(command: &mut Command) -> Result<String> {
    let output = command
        .current_dir(repository_root())
        .output()
        .with_context(|| format!("cannot start {command:?}"))?;
    ensure!(
        output.status.success(),
        "{command:?} failed with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}
