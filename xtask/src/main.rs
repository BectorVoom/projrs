//! Entry point for `cargo xtask`.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};
use xtask::{
    api_coverage, bench_report, build_db, check, lint_source, models, reference, test_coverage,
};

#[derive(Parser)]
#[command(about = "Development tasks for projrs")]
struct Arguments {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Compile every supported feature set and check crate dependencies.
    Check {
        /// Run Clippy with warnings denied instead of `cargo check`.
        #[arg(long)]
        clippy: bool,
        /// Only build without default features, and reject native code.
        #[arg(long)]
        minimal: bool,
    },
    /// Check project rules that Clippy cannot express.
    LintSource,
    /// Compare `docs/api-coverage.toml` with the upstream headers.
    ApiCoverage {
        /// Add missing entries and remove stale ones.
        #[arg(long)]
        update: bool,
    },
    /// Compare `docs/test-coverage.toml` with the upstream unit tests.
    TestCoverage {
        /// Add missing entries and remove stale ones.
        #[arg(long)]
        update: bool,
    },
    /// Build `proj.db` from the SQL files of upstream.
    BuildDb {
        /// The database file. The default is `target/proj.db`.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Regenerate `tests/data/reference` with upstream PROJ. Needs podman.
    GenReference {
        /// Parallel jobs, for the C++ build and for the cases.
        #[arg(long, default_value_t = 4)]
        jobs: usize,
        /// Only the cases whose id starts with one of these, separated by commas,
        /// with the drivers that exist.
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
    },
    /// Regenerate `tests/data/models` from the models. Needs `quint` and `lake`.
    GenModels,
    /// Check that the reference files match `tests/data/MANIFEST.json`.
    VerifyReference,
    /// Save Criterion results, or compare them with saved ones.
    BenchReport {
        /// Write the current results to this file.
        #[arg(
            long,
            conflicts_with = "baseline",
            required_unless_present = "baseline"
        )]
        save: Option<PathBuf>,
        /// Compare the current results with this file.
        #[arg(long)]
        baseline: Option<PathBuf>,
        /// Largest accepted slowdown, in percent.
        #[arg(long, default_value_t = 10.0)]
        max_regression: f64,
    },
}

fn main() -> Result<()> {
    match Arguments::parse().task {
        Task::Check { clippy, minimal } => check::run(check::Options { clippy, minimal }),
        Task::LintSource => lint_source::run(),
        Task::ApiCoverage { update } => api_coverage::run(update),
        Task::TestCoverage { update } => test_coverage::run(update),
        Task::BuildDb { output } => build_db::run(output),
        Task::GenReference { jobs, only } if !only.is_empty() => {
            reference::generate_cases(&only, jobs)
        }
        Task::GenReference { jobs, .. } => reference::generate(jobs),
        Task::GenModels => models::generate(),
        Task::VerifyReference => reference::verify(),
        Task::BenchReport {
            save: Some(path), ..
        } => bench_report::save(&path),
        Task::BenchReport {
            baseline,
            max_regression,
            ..
        } => bench_report::compare(&baseline.unwrap_or_default(), max_regression),
    }
}
