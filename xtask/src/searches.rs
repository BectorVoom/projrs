//! The searches of upstream's unit tests for its planner, for `cargo xtask
//! gen-reference`.
//!
//! `xtask/reference-driver/recorder` runs `test_operationfactory.cpp` and
//! writes the CRSs, the options, and the result of each search.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{Context, Result, bail, ensure};

use crate::reference::hash;

/// Number of files, so that tests can share the work.
const PARTS: usize = 6;

/// Longer lists of operations are cut, and end with a hash of the whole list.
const MOST_OPERATIONS: usize = 3;

/// Writes the records to `directory`.
///
/// # Errors
/// Returns an error if the recorder fails.
pub fn generate(directory: &Path, container: impl Fn() -> Command + Sync) -> Result<()> {
    fs::create_dir_all(directory)?;
    let record = |part: usize| -> Result<usize> {
        let output = container()
            .arg("/build/search_recorder")
            .args([part.to_string(), PARTS.to_string()])
            .output()
            .context("cannot start podman")?;
        ensure!(
            output.status.success(),
            "the recorder failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout)?;
        let (text, count) = shorten(&text)?;
        fs::write(directory.join(format!("part-{}.txt", part + 1)), text)?;
        Ok(count)
    };
    let count = thread::scope(|scope| {
        let record = &record;
        let threads: Vec<_> = (0..PARTS)
            .map(|part| scope.spawn(move || record(part)))
            .collect();
        let mut count = 0;
        for thread in threads {
            match thread.join() {
                Ok(result) => count += result?,
                Err(_) => bail!("a thread panicked"),
            }
        }
        Ok(count)
    })?;
    eprintln!("{count} searches of unit tests");
    Ok(())
}

/// Cuts long lists of operations. Returns the text and the number of records.
fn shorten(text: &str) -> Result<(String, usize)> {
    let mut result = String::new();
    let mut count = 0;
    let mut operations: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.starts_with("# ") {
            finish(&mut result, &mut operations)?;
            count += 1;
        }
        if ["# ", "< ", "> ", "@ "]
            .iter()
            .any(|start| line.starts_with(start))
        {
            writeln!(result, "{line}")?;
        } else {
            operations.push(line);
        }
    }
    finish(&mut result, &mut operations)?;
    Ok((result, count))
}

fn finish(result: &mut String, operations: &mut Vec<&str>) -> Result<()> {
    for operation in operations.iter().take(MOST_OPERATIONS) {
        writeln!(result, "{operation}")?;
    }
    if operations.len() > MOST_OPERATIONS {
        let digest = hash(operations.join("\n").as_bytes())?;
        writeln!(result, "= {} {digest}", operations.len())?;
    }
    operations.clear();
    Ok(())
}
