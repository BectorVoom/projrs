//! Hashes of the texts of every operation in `proj.db`, for `cargo xtask
//! gen-reference`.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::thread;

use anyhow::{Context, Result, bail, ensure};

use crate::reference::hash;

/// Number of files, so that tests can share the work.
const PARTS: usize = 6;

/// Hexadecimal digits of each hash. They only have to show changes.
const DIGITS: usize = 16;

/// Writes the hashes to `directory`, and the texts to `texts`.
///
/// Each line holds a code, and one hash each for the operation, its inverse,
/// and what upstream reads from its WKT. A hash covers WKT2:2019, PROJJSON, and
/// the PROJ string, which each end with a NUL byte. A `-` means that upstream
/// has no such operation.
///
/// # Errors
/// Returns an error if the driver fails.
pub fn generate(
    directory: &Path,
    texts: &Path,
    container: impl Fn() -> Command + Sync,
) -> Result<()> {
    fs::create_dir_all(directory)?;
    fs::create_dir_all(texts)?;
    let write = |part: usize| -> Result<usize> {
        let output = container()
            .arg("/build/operation_driver")
            .args([part.to_string(), PARTS.to_string()])
            .output()
            .context("cannot start podman")?;
        ensure!(
            output.status.success(),
            "the operation driver failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8(output.stdout)?;
        let name = format!("part-{}.txt", part + 1);
        fs::write(texts.join(&name), &text)?;
        let (lines, count) = hash_lines(&text)?;
        fs::write(directory.join(&name), lines)?;
        Ok(count)
    };
    let count = thread::scope(|scope| {
        let write = &write;
        let threads: Vec<_> = (0..PARTS)
            .map(|part| scope.spawn(move || write(part)))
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
    eprintln!("{count} operations of the database");
    Ok(())
}

fn hash_lines(text: &str) -> Result<(String, usize)> {
    let fields: Vec<&str> = text.split_terminator('\0').collect();
    let (records, rest) = fields.as_chunks::<10>();
    ensure!(
        rest.is_empty(),
        "the operation driver wrote an incomplete record"
    );
    let mut lines = String::from("# code, hashes of the operation, its inverse, and its WKT\n");
    for [code, texts @ ..] in records {
        write!(lines, "{code}")?;
        for texts in texts.chunks(3) {
            if texts.iter().all(|text| text.is_empty()) {
                lines.push_str(" -");
                continue;
            }
            let mut joined = texts.join("\0");
            joined.push('\0');
            let digest = hash(joined.as_bytes())?;
            write!(lines, " {}", digest.get(..DIGITS).unwrap_or(&digest))?;
        }
        lines.push('\n');
    }
    Ok((lines, records.len()))
}
