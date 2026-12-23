//! `cargo xtask test-coverage`.
//!
//! Every upstream unit test needs a Rust test, a later phase, or a reason to
//! leave it out.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::api_coverage;
use crate::repository_root;
use crate::rust_index::RustIndex;

const COVERAGE: &str = "docs/test-coverage.toml";

/// Phase for tests that upstream adds later.
const DEFAULT_PHASE: u8 = 5;

/// Upstream files in `PROJ/test/unit` whose tests are listed.
const FILES: &[&str] = &[
    "gie_self_tests.cpp",
    "test_c_api.cpp",
    "test_common.cpp",
    "test_coordinates.cpp",
    "test_crs.cpp",
    "test_datum.cpp",
    "test_defmodel.cpp",
    "test_factory.cpp",
    "test_grids.cpp",
    "test_io.cpp",
    "test_metadata.cpp",
    "test_network.cpp",
    "test_operation.cpp",
    "test_operationfactory.cpp",
    "test_tinshift.cpp",
    "test_util.cpp",
];

/// Contents of `docs/test-coverage.toml`.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TestCoverage {
    /// Tests by upstream file and `suite.name`.
    #[serde(default)]
    pub files: BTreeMap<String, BTreeMap<String, UpstreamTest>>,
}

/// State of one upstream test.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UpstreamTest {
    /// Phase that ports the test.
    pub phase: u8,
    /// Current state.
    pub status: TestStatus,
    /// Rust tests that check the same behavior.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<String>,
    /// Why the test is dropped or belongs to a later phase.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// State of an [`UpstreamTest`].
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TestStatus {
    /// Not ported yet.
    Planned,
    /// Ported.
    Done,
    /// Left out, because it checks something that Rust code does not have.
    Dropped,
}

/// Checks or updates the list.
///
/// # Errors
/// Returns an error if the list does not match upstream or the Rust tests.
pub fn run(update: bool) -> Result<()> {
    let root = repository_root();
    let mut declared = BTreeMap::new();
    for file in FILES {
        let source = fs::read_to_string(root.join("PROJ/test/unit").join(file))
            .with_context(|| format!("cannot read {file}"))?;
        declared.insert((*file).to_owned(), upstream_tests(&source));
    }
    let path = root.join(COVERAGE);
    let mut coverage: TestCoverage = match fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).with_context(|| format!("cannot parse {COVERAGE}"))?,
        Err(_) if update => TestCoverage::default(),
        Err(error) => return Err(error).with_context(|| format!("cannot read {COVERAGE}")),
    };
    if update {
        reconcile(&mut coverage, &declared);
        mark_ported(&mut coverage, &ported_tests(&test_text(&root)?));
        fs::write(&path, render(&coverage)?)?;
    }
    let finished_phase = api_coverage::finished_phase(&root)?;
    let problems = problems(
        &coverage,
        finished_phase,
        &declared,
        &RustIndex::of_repository(&root)?,
    );
    ensure!(problems.is_empty(), "{COVERAGE}:\n{}", problems.join("\n"));

    for (file, tests) in &coverage.files {
        let count = |status| tests.values().filter(|test| test.status == status).count();
        println!(
            "{file}: {} done, {} dropped, {} planned",
            count(TestStatus::Done),
            count(TestStatus::Dropped),
            count(TestStatus::Planned)
        );
    }
    Ok(())
}

fn render(coverage: &TestCoverage) -> Result<String> {
    use std::fmt::Write as _;
    let mut text = String::from(
        "# Upstream unit tests and the Rust tests that replace them.\n\
         # See docs/design/phase1.md section 8.\n\
         # `cargo xtask test-coverage --update` adds and removes entries.\n",
    );
    for (file, tests) in &coverage.files {
        writeln!(text, "\n[files.\"{file}\"]")?;
        for (name, test) in tests {
            let value = toml::Value::try_from(test)?;
            writeln!(text, "\"{name}\" = {value}")?;
        }
    }
    Ok(text)
}

fn reconcile(coverage: &mut TestCoverage, declared: &BTreeMap<String, BTreeSet<String>>) {
    let mut old = std::mem::take(&mut coverage.files);
    for (file, names) in declared {
        let mut known = old.remove(file).unwrap_or_default();
        let tests = names.iter().map(|name| {
            let test = known.remove(name).unwrap_or(UpstreamTest {
                phase: DEFAULT_PHASE,
                status: TestStatus::Planned,
                tests: Vec::new(),
                reason: Some("not assigned yet".to_owned()),
            });
            (name.clone(), test)
        });
        coverage.files.insert(file.clone(), tests.collect());
    }
}

/// Rust tests by the upstream test that they replace, from comments such as
/// `// Upstream: test_crs.cpp crs.name` above a test.
///
/// A test with a `// Partial:` comment does not count.
#[must_use]
pub fn ported_tests(source: &str) -> BTreeMap<(String, String), BTreeSet<String>> {
    let mut ported: BTreeMap<_, BTreeSet<String>> = BTreeMap::new();
    let mut names = Vec::new();
    let mut is_partial = false;
    for line in source.lines().map(str::trim) {
        if let Some(reference) = line.strip_prefix("// Upstream: ") {
            if let Some((file, name)) = reference.split_once(' ') {
                names.push((file.to_owned(), name.trim().to_owned()));
            }
        } else if line.starts_with("// Partial:") {
            is_partial = true;
        } else if let Some(signature) = line.strip_prefix("fn ") {
            let test = signature.split('(').next().unwrap_or_default();
            for name in names.drain(..) {
                if !is_partial {
                    ported.entry(name).or_default().insert(test.to_owned());
                }
            }
            is_partial = false;
        }
    }
    ported
}

fn test_text(root: &Path) -> Result<String> {
    let mut text = String::new();
    for directory in ["crates", "tests", "xtask/tests"] {
        for entry in WalkDir::new(root.join(directory)).sort_by_file_name() {
            let path = entry?.into_path();
            let is_test = path.components().any(|part| part.as_os_str() == "tests");
            if is_test && path.extension().is_some_and(|extension| extension == "rs") {
                text += &fs::read_to_string(path)?;
            }
        }
    }
    Ok(text)
}

fn mark_ported(coverage: &mut TestCoverage, ported: &BTreeMap<(String, String), BTreeSet<String>>) {
    for (file, tests) in &mut coverage.files {
        for (name, test) in tests {
            if let Some(rust_tests) = ported.get(&(file.clone(), name.clone())) {
                test.status = TestStatus::Done;
                test.reason = None;
                test.tests = rust_tests.iter().cloned().collect();
            }
        }
    }
}

/// Differences between the list, the upstream tests, and the Rust tests.
#[must_use]
pub fn problems(
    coverage: &TestCoverage,
    finished_phase: u8,
    declared: &BTreeMap<String, BTreeSet<String>>,
    index: &RustIndex,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (file, names) in declared {
        for name in names {
            let is_listed = coverage
                .files
                .get(file)
                .is_some_and(|tests| tests.contains_key(name));
            if !is_listed {
                problems.push(format!("{file}: `{name}` has no entry"));
            }
        }
    }
    for (file, tests) in &coverage.files {
        for (name, test) in tests {
            let mut report = |message: &str| problems.push(format!("{file}: `{name}` {message}"));
            if !declared.get(file).is_some_and(|names| names.contains(name)) {
                report("does not exist upstream");
            }
            let has_reason = test
                .reason
                .as_ref()
                .is_some_and(|reason| !reason.trim().is_empty());
            match test.status {
                TestStatus::Planned if test.phase <= finished_phase => {
                    report("is due but not done");
                }
                TestStatus::Planned if test.phase > 1 && !has_reason => {
                    report("needs a reason for its later phase");
                }
                TestStatus::Dropped if !has_reason => report("needs a reason"),
                TestStatus::Planned | TestStatus::Dropped => {}
                TestStatus::Done if test.tests.is_empty() => report("names no Rust test"),
                TestStatus::Done => {
                    for rust_test in &test.tests {
                        if let Err(reason) = index.check_test(rust_test, None) {
                            report(&reason);
                        }
                    }
                }
            }
        }
    }
    problems
}

/// Names of the GoogleTest cases in a source file, as `suite.name`.
#[must_use]
pub fn upstream_tests(source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut position = 0;
    for line in source.split_inclusive('\n') {
        let start = position;
        position += line.len();
        let is_case = ["TEST(", "TEST_F(", "TEST_P("]
            .iter()
            .any(|macro_name| line.starts_with(macro_name));
        if !is_case {
            continue;
        }
        let case = &source[start..];
        let (Some(open), Some(close)) = (case.find('('), case.find(')')) else {
            continue;
        };
        if let Some((suite, name)) = case[open + 1..close].split_once(',') {
            names.insert(format!("{}.{}", suite.trim(), name.trim()));
        }
    }
    names
}
