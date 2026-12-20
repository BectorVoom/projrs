//! `cargo xtask api-coverage`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::repository_root;

const COVERAGE: &str = "docs/api-coverage.toml";

/// Phase for functions that upstream adds later. Phase 5 covers the rest.
const DEFAULT_PHASE: u8 = 5;

/// Public headers. `nn.hpp` is left out because it holds only a pointer type,
/// and `proj_experimental.h` because it declares nothing.
const HEADERS: &[&str] = &[
    "src/proj.h",
    "src/geodesic.h",
    "include/proj/common.hpp",
    "include/proj/coordinateoperation.hpp",
    "include/proj/coordinates.hpp",
    "include/proj/coordinatesystem.hpp",
    "include/proj/crs.hpp",
    "include/proj/datum.hpp",
    "include/proj/io.hpp",
    "include/proj/metadata.hpp",
    "include/proj/util.hpp",
];

/// Contents of `docs/api-coverage.toml`.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Coverage {
    /// Last finished phase. Every item up to this phase must be covered.
    pub finished_phase: u8,
    /// Items by header and name.
    #[serde(default)]
    pub headers: BTreeMap<String, BTreeMap<String, Item>>,
}

/// Coverage of one upstream function, method, or constant.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Phase that delivers the item.
    pub phase: u8,
    /// Current state.
    pub status: Status,
    /// Rust path of the equivalent, such as `projrs_core::Coord`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rust: Option<String>,
    /// Name of the test that covers it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test: Option<String>,
    /// Which language feature replaces it, for [`Status::Language`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// State of an [`Item`].
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Not available yet.
    Planned,
    /// Available and tested.
    Done,
    /// Replaced by a language feature.
    Language,
}

/// Checks or updates the coverage file.
///
/// # Errors
/// Returns an error if the file does not match the headers or the code.
pub fn run(update: bool) -> Result<()> {
    let root = repository_root();
    let path = root.join(COVERAGE);
    let mut declared = BTreeMap::new();
    for header in HEADERS {
        let source = fs::read_to_string(root.join("PROJ").join(header))
            .with_context(|| format!("cannot read {header}"))?;
        declared.insert((*header).to_owned(), declarations(&source));
    }
    let mut coverage: Coverage = match fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).with_context(|| format!("cannot parse {COVERAGE}"))?,
        Err(_) if update => Coverage::default(),
        Err(error) => return Err(error).with_context(|| format!("cannot read {COVERAGE}")),
    };
    if update {
        reconcile(&mut coverage, &declared);
        fs::write(&path, render(&coverage)?)?;
    }
    let sources = library_sources(&root)?;
    let tests = test_sources(&root)?;
    let problems = problems(&coverage, &declared, &sources, &tests);
    ensure!(problems.is_empty(), "{COVERAGE}:\n{}", problems.join("\n"));

    for (header, items) in &coverage.headers {
        let covered = items
            .values()
            .filter(|item| item.status != Status::Planned)
            .count();
        println!("{header}: {covered} of {}", items.len());
    }
    Ok(())
}

fn render(coverage: &Coverage) -> Result<String> {
    use std::fmt::Write as _;
    let mut text = format!(
        "# Rust equivalents of the public PROJ API. See docs/DESIGN.md section 2.4.\n\
         # `cargo xtask api-coverage --update` adds and removes entries.\n\
         # Overloaded C++ methods share one entry.\n\n\
         finished_phase = {}\n",
        coverage.finished_phase
    );
    for (header, items) in &coverage.headers {
        writeln!(text, "\n[headers.\"{header}\"]")?;
        for (name, item) in items {
            let value = toml::Value::try_from(item)?;
            writeln!(text, "\"{name}\" = {value}")?;
        }
    }
    Ok(text)
}

fn reconcile(coverage: &mut Coverage, declared: &BTreeMap<String, BTreeSet<String>>) {
    let mut old = std::mem::take(&mut coverage.headers);
    for (header, names) in declared {
        let mut known = old.remove(header).unwrap_or_default();
        let items = names.iter().map(|name| {
            let item = known.remove(name).unwrap_or(Item {
                phase: DEFAULT_PHASE,
                status: Status::Planned,
                rust: None,
                test: None,
                reason: None,
            });
            (name.clone(), item)
        });
        coverage.headers.insert(header.clone(), items.collect());
    }
}

/// Differences between the coverage file, the headers, and the Rust code.
///
/// `sources` maps crate names such as `projrs_core` to their source text.
#[must_use]
pub fn problems(
    coverage: &Coverage,
    declared: &BTreeMap<String, BTreeSet<String>>,
    sources: &BTreeMap<String, String>,
    tests: &str,
) -> Vec<String> {
    let mut problems = Vec::new();
    for (header, names) in declared {
        let items = coverage.headers.get(header);
        for name in names {
            if !items.is_some_and(|items| items.contains_key(name)) {
                problems.push(format!("{header}: `{name}` has no entry"));
            }
        }
    }
    for (header, items) in &coverage.headers {
        for (name, item) in items {
            let mut report = |message: &str| problems.push(format!("{header}: `{name}` {message}"));
            if !declared
                .get(header)
                .is_some_and(|names| names.contains(name))
            {
                report("is not declared upstream");
            }
            match item.status {
                Status::Planned if item.phase <= coverage.finished_phase => {
                    report("is due but not done");
                }
                Status::Planned => {}
                Status::Language if item.reason.is_none() => report("needs a reason"),
                Status::Language => {}
                Status::Done => {
                    if !item
                        .rust
                        .as_deref()
                        .is_some_and(|path| is_defined(path, sources))
                    {
                        report("names no existing Rust path");
                    }
                    let is_tested = item
                        .test
                        .as_ref()
                        .is_some_and(|test| tests.contains(&format!("fn {test}(")));
                    if !is_tested {
                        report("names no existing test");
                    }
                }
            }
        }
    }
    problems
}

/// Returns true if the crate in `path` publicly defines its last segment.
fn is_defined(path: &str, sources: &BTreeMap<String, String>) -> bool {
    let Some((crate_name, _)) = path.split_once("::") else {
        return false;
    };
    let name = path.rsplit("::").next().unwrap_or_default();
    sources.get(crate_name).is_some_and(|source| {
        source.lines().any(|line| {
            let line = line.trim_start();
            let Some(line) = line.strip_prefix("pub ") else {
                return false;
            };
            let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_');
            words.any(|word| {
                ["fn", "struct", "enum", "trait", "type", "const", "mod"].contains(&word)
            }) && words.next() == Some(name)
        })
    })
}

fn library_sources(root: &Path) -> Result<BTreeMap<String, String>> {
    let mut sources = BTreeMap::new();
    for entry in fs::read_dir(root.join("crates"))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().replace('-', "_");
        sources.insert(name, read_rust_files(&entry.path().join("src"))?);
    }
    Ok(sources)
}

fn test_sources(root: &Path) -> Result<String> {
    let mut text = read_rust_files(&root.join("tests"))?;
    for entry in fs::read_dir(root.join("crates"))? {
        let tests = entry?.path().join("tests");
        if tests.exists() {
            text += &read_rust_files(&tests)?;
        }
    }
    Ok(text)
}

fn read_rust_files(directory: &Path) -> Result<String> {
    let mut text = String::new();
    for entry in WalkDir::new(directory).sort_by_file_name() {
        let entry = entry?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "rs")
        {
            text += &fs::read_to_string(entry.path())?;
        }
    }
    Ok(text)
}

/// Names of everything a header exports.
///
/// C functions keep their name. C++ members become `Class::member`. C++ members
/// that upstream hides from its documentation, such as destructors, are left out.
#[must_use]
pub fn declarations(source: &str) -> BTreeSet<String> {
    let is_c = !source.contains("class PROJ_GCC_DLL");
    // C functions are public even where upstream leaves them undocumented.
    let visible = if is_c {
        source.to_owned()
    } else {
        strip_hidden(source)
    };
    let source = strip_preprocessor(&strip_comments(&visible));
    let mut names = BTreeSet::new();
    let mut classes: Vec<Option<String>> = Vec::new();
    let mut statement = String::new();
    for character in source.chars() {
        match character {
            '{' | ';' => {
                let class = classes.iter().rev().flatten().next();
                if let Some(name) = declared_name(&statement, is_c) {
                    names.insert(match class {
                        Some(class) => format!("{class}::{name}"),
                        None => name,
                    });
                }
                if character == '{' {
                    classes.push(class_name(&statement));
                }
                statement.clear();
            }
            '}' => {
                classes.pop();
                statement.clear();
            }
            other => statement.push(other),
        }
    }
    names
}

fn strip_hidden(source: &str) -> String {
    let mut is_hidden = false;
    let mut kept = String::new();
    for line in source.lines() {
        if line.contains("@cond Doxygen_Suppress") {
            is_hidden = true;
        }
        if !is_hidden {
            kept.push_str(line);
            kept.push('\n');
        }
        if line.contains("@endcond") {
            is_hidden = false;
        }
    }
    kept
}

fn strip_comments(source: &str) -> String {
    let mut kept = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("/*").into_iter().chain(rest.find("//")).min() {
        kept.push_str(&rest[..start]);
        let terminator = if rest[start..].starts_with("/*") {
            "*/"
        } else {
            "\n"
        };
        let end = rest[start + 2..]
            .find(terminator)
            .map(|end| start + 2 + end + terminator.len());
        kept.push('\n');
        rest = end.map_or("", |end| &rest[end..]);
    }
    kept + rest
}

fn strip_preprocessor(source: &str) -> String {
    let mut is_directive = false;
    let mut kept = String::new();
    for line in source.lines() {
        is_directive = is_directive || line.trim_start().starts_with('#');
        if !is_directive {
            kept.push_str(line);
            kept.push('\n');
        }
        is_directive = is_directive && line.trim_end().ends_with('\\');
    }
    kept
}

fn identifiers(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
}

fn class_name(statement: &str) -> Option<String> {
    let mut words = identifiers(statement);
    if statement.contains("enum") || !words.any(|word| word == "class" || word == "struct") {
        return None;
    }
    words
        .find(|word| !word.starts_with("PROJ_"))
        .map(str::to_owned)
}

fn declared_name(statement: &str, is_c: bool) -> Option<String> {
    if is_c {
        if statement.contains("typedef") {
            return None;
        }
        let is_function = |word: &&str| word.starts_with("proj_") || word.starts_with("geod_");
        return statement
            .match_indices('(')
            .filter_map(|(index, _)| identifiers(&statement[..index]).next_back())
            .find(is_function)
            .map(str::to_owned);
    }
    let declaration = statement.split_once("PROJ_DLL")?.1;
    if let Some((_, operator)) = declaration.split_once("operator") {
        let symbol = operator.split('(').next().unwrap_or_default().trim();
        return Some(format!("operator{symbol}"));
    }
    let end = declaration.find(['(', '=']).unwrap_or(declaration.len());
    identifiers(&declaration[..end])
        .next_back()
        .map(str::to_owned)
}
