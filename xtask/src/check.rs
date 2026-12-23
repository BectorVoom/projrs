//! `cargo xtask check`.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use anyhow::{Result, ensure};
use serde::Deserialize;

use crate::{build_db, output};

/// Allowed dependencies between crates, from docs/DESIGN.md section 3.2.
const ALLOWED_DEPENDENCIES: &[(&str, &[&str])] = &[
    ("projrs-core", &[]),
    ("projrs-data", &[]),
    ("projrs-db", &["projrs-core"]),
    ("projrs-grids", &["projrs-core"]),
    ("projrs-ops", &["projrs-core", "projrs-grids"]),
    ("projrs-kernels", &["projrs-core"]),
    ("projrs-compute", &["projrs-core", "projrs-kernels"]),
    (
        "projrs",
        &[
            "projrs-core",
            "projrs-data",
            "projrs-db",
            "projrs-grids",
            "projrs-ops",
            "projrs-kernels",
            "projrs-compute",
        ],
    ),
    ("projrs-cli", &["projrs"]),
    ("projrs-test-support", &["projrs-core"]),
];

/// Packages that build or bind C and C++ code.
const NATIVE_BUILD_TOOLS: &[&str] = &["cc", "cmake", "bindgen", "pkg-config"];

/// Packages that set `links` only to prevent duplicates, without native code.
const LINKS_WITHOUT_NATIVE_CODE: &[&str] = &["rayon-core"];

/// The minimal build with the catalog in the binary.
const EMBEDDED_MINIMAL: [&str; 5] = [
    "--package",
    "projrs",
    "--no-default-features",
    "--features",
    "embedded-db",
];

/// The parts of `cargo metadata` that the checks need.
#[derive(Debug, Deserialize)]
pub struct Metadata {
    packages: Vec<Package>,
}

#[derive(Debug, Deserialize)]
struct Package {
    name: String,
    links: Option<String>,
    dependencies: Vec<Dependency>,
}

#[derive(Debug, Deserialize)]
struct Dependency {
    name: String,
    kind: Option<String>,
}

/// What to check.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Run Clippy with warnings denied instead of `cargo check`.
    pub clippy: bool,
    /// Only check the build without default features.
    pub minimal: bool,
}

/// Runs the checks.
///
/// # Errors
/// Returns an error if any check fails.
pub fn run(options: Options) -> Result<()> {
    let Options { clippy, minimal } = options;
    let metadata: Metadata = serde_json::from_str(&output(Command::new("cargo").args([
        "metadata",
        "--format-version",
        "1",
        "--locked",
    ]))?)?;
    let extra = extra_dependencies(&metadata);
    ensure!(
        extra.is_empty(),
        "dependencies not allowed by docs/DESIGN.md: {extra:?}"
    );

    // The feature `embedded-db` compiles in a file that is not in Git.
    build_db::run(None)?;

    let tree = output(Command::new("cargo").args([
        "tree",
        "--locked",
        "--package",
        "projrs",
        "--no-default-features",
        "--features",
        "embedded-db",
        "--edges",
        "normal,build",
        "--target",
        "all",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ]))?;
    let names = tree
        .lines()
        .filter_map(|line| line.split(' ').next())
        .collect();
    let native = native_packages(&metadata, &names);
    ensure!(
        native.is_empty(),
        "the minimal build contains native code: {native:?}"
    );

    let compile = |arguments: &[&str]| {
        let mut command = Command::new("cargo");
        command
            .arg(if clippy { "clippy" } else { "check" })
            .arg("--locked")
            .args(arguments);
        if clippy {
            command.args(["--", "--deny", "warnings"]);
        }
        crate::run(&mut command)
    };
    compile(&["--package", "projrs", "--no-default-features"])?;
    compile(&EMBEDDED_MINIMAL)?;
    // The feature changes what a lookup gives, so it is tested and not only
    // compiled.
    crate::run(
        Command::new("cargo")
            .args(["test", "--locked"])
            .args(EMBEDDED_MINIMAL),
    )?;
    if !minimal {
        compile(&["--workspace", "--all-targets"])?;
        compile(&[
            "--package",
            "projrs",
            "--all-targets",
            "--features",
            "embedded-db,network,testing",
        ])?;
        compile(&[
            "--package",
            "projrs",
            "--package",
            "projrs-compute",
            "--all-targets",
            "--features",
            "projrs/vulkan,projrs/testing",
        ])?;
        // The build needs the tools of the vendors. With this variable, their packages
        // skip that, which is enough to check the types.
        crate::run(
            Command::new("cargo")
                .env("DOCS_RS", "1")
                .args(["check", "--locked", "--package", "projrs-compute"])
                .args(["--features", "cuda,rocm"]),
        )?;
    }
    Ok(())
}

/// Internal dependencies that the design does not allow.
#[must_use]
pub fn extra_dependencies(metadata: &Metadata) -> Vec<String> {
    let allowed: BTreeMap<_, _> = ALLOWED_DEPENDENCIES.iter().copied().collect();
    let mut extra = Vec::new();
    for package in &metadata.packages {
        let Some(allowed) = allowed.get(package.name.as_str()) else {
            continue;
        };
        for dependency in &package.dependencies {
            let is_internal = matches!(dependency.name.as_str(), "projrs" | "xtask")
                || dependency.name.starts_with("projrs-");
            let is_development = dependency.kind.as_deref() == Some("dev");
            if is_internal && !is_development && !allowed.contains(&dependency.name.as_str()) {
                extra.push(format!("{} -> {}", package.name, dependency.name));
            }
        }
    }
    extra
}

/// Packages among `names` that contain or build native code.
#[must_use]
pub fn native_packages(metadata: &Metadata, names: &BTreeSet<&str>) -> BTreeSet<String> {
    metadata
        .packages
        .iter()
        .filter(|package| names.contains(package.name.as_str()))
        .filter(|package| {
            let name = package.name.as_str();
            NATIVE_BUILD_TOOLS.contains(&name)
                || (package.links.is_some() && !LINKS_WITHOUT_NATIVE_CODE.contains(&name))
        })
        .map(|package| package.name.clone())
        .collect()
}
