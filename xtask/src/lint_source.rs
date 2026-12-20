//! `cargo xtask lint-source`.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::{output, repository_root};

const BANNED_MODULES: &[&str] = &[
    "util", "utils", "helper", "helpers", "common", "misc", "shared",
];

/// The only files that may contain `allow(unsafe_code)`.
const UNSAFE_ALLOWED: &[&str] = &[
    "crates/projrs-grids/src/vfs/mmap.rs",
    "crates/projrs-compute/src/buffer.rs",
];

/// Directories in which every file is a port of an upstream file.
const PORTED_DIRECTORIES: &[&str] = &[
    "crates/projrs-ops/src/projection/",
    "crates/projrs-ops/src/conversion/",
    "crates/projrs-ops/src/transformation/",
];

const MAX_REFERENCE_BYTES: u64 = 256 * 1024;
const MAX_FIXTURE_BYTES: u64 = 512 * 1024;
const MAX_TOTAL_BYTES: u64 = 20 * 1024 * 1024;

/// Runs all source checks.
///
/// # Errors
/// Returns an error that lists every violation.
pub fn run() -> Result<()> {
    let root = repository_root();
    let provenance = fs::read_to_string(root.join("docs/PROVENANCE.md"))
        .context("cannot read docs/PROVENANCE.md")?;
    let files = output(Command::new("git").args([
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        ".",
        ":!PROJ",
        ":!.codegraph",
    ]))?;
    let mut violations = Vec::new();
    let mut fixture_bytes = 0;
    for file in files.lines() {
        let path = root.join(file);
        // A deleted file stays in the index until it is staged.
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if file.starts_with("tests/data/") {
            fixture_bytes += metadata.len();
            violations.extend(fixture_violation(file, metadata.len()));
        }
        if Path::new(file)
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            let source =
                fs::read_to_string(&path).with_context(|| format!("cannot read {file}"))?;
            violations.extend(source_violations(file, &source, &provenance));
            for upstream in upstream_paths(&source) {
                if !root.join(upstream).is_file() {
                    violations.push(format!("{file}: `{upstream}` does not exist"));
                }
            }
        }
    }
    if fixture_bytes > MAX_TOTAL_BYTES {
        violations.push(format!(
            "tests/data has {fixture_bytes} bytes, limit {MAX_TOTAL_BYTES}"
        ));
    }
    violations.extend(snapshot_violation(&provenance)?);
    ensure!(
        violations.is_empty(),
        "source rules violated:\n{}",
        violations.join("\n")
    );
    Ok(())
}

fn snapshot_violation(provenance: &str) -> Result<Option<String>> {
    let changes = output(Command::new("git").args(["status", "--porcelain", "--", "PROJ"]))?;
    if !changes.is_empty() {
        return Ok(Some(format!(
            "PROJ is read-only but has changes:\n{changes}"
        )));
    }
    let tree = output(Command::new("git").args(["rev-parse", "HEAD:PROJ"]))?;
    Ok((!provenance.contains(tree.trim())).then(|| {
        format!(
            "docs/PROVENANCE.md does not list the PROJ tree {}",
            tree.trim()
        )
    }))
}

fn fixture_violation(file: &str, bytes: u64) -> Option<String> {
    let limit = if file.starts_with("tests/data/reference/") {
        MAX_REFERENCE_BYTES
    } else {
        MAX_FIXTURE_BYTES
    };
    (bytes > limit).then(|| format!("{file}: {bytes} bytes, limit {limit}"))
}

/// Upstream files named in `// Upstream:` headers.
fn upstream_paths(source: &str) -> impl Iterator<Item = &str> {
    source
        .lines()
        .filter_map(|line| line.strip_prefix("// Upstream: "))
        // Tests name an upstream test instead: `// Upstream: <file> <suite>.<name>`.
        .filter(|path| !path.contains(' '))
}

/// Violations in one Rust file.
#[must_use]
pub fn source_violations(file: &str, source: &str, provenance: &str) -> Vec<String> {
    let mut violations = Vec::new();
    let mut report = |message: String| violations.push(format!("{file}: {message}"));

    let path = Path::new(file);
    let is_module_file = path.file_stem().is_some_and(|stem| stem == "mod");
    let module = if is_module_file {
        path.parent().and_then(Path::file_name)
    } else {
        path.file_stem()
    };
    if let Some(name) = module.and_then(|name| name.to_str())
        && BANNED_MODULES.contains(&name)
    {
        report(format!(
            "module name `{name}` says nothing about its content"
        ));
    }
    // The rules below would match their own text in this crate.
    if file.starts_with("xtask/") {
        return violations;
    }
    let is_library_source = file.contains("/src/");
    for (index, line) in source.lines().enumerate() {
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        let number = index + 1;
        if is_library_source && (code.starts_with("#[test]") || code.contains("cfg(test)")) {
            report(format!("line {number}: tests belong outside `src/`"));
        }
        if code.contains("allow(unsafe_code)") && !UNSAFE_ALLOWED.contains(&file) {
            report(format!(
                "line {number}: unsafe code is not allowed in this file"
            ));
        }
        if code.contains("fast_math") {
            report(format!("line {number}: fast-math is never allowed"));
        }
        let without_spaces: String = code.split_whitespace().collect();
        if without_spaces.contains("{message:String}") {
            report(format!(
                "line {number}: error variants need structured fields"
            ));
        }
    }
    let is_ported = PORTED_DIRECTORIES
        .iter()
        .any(|directory| file.starts_with(directory));
    if is_ported && !is_module_file && upstream_paths(source).next().is_none() {
        report("missing `// Upstream: PROJ/src/...` header".to_owned());
    }
    for upstream in upstream_paths(source) {
        let is_listed = provenance
            .lines()
            .any(|line| line.contains(file) && line.contains(upstream));
        if !is_listed {
            report(format!(
                "docs/PROVENANCE.md does not list `{upstream}` for this file"
            ));
        }
    }
    violations
}
