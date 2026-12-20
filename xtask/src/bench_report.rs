//! `cargo xtask bench-report`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::repository_root;

/// Median time of one benchmark, in nanoseconds, with its 95% interval.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Measurement {
    /// Median time.
    pub median: f64,
    /// Lower bound of the interval.
    pub lower: f64,
    /// Upper bound of the interval.
    pub upper: f64,
}

/// Measurements by benchmark id.
pub type Measurements = BTreeMap<String, Measurement>;

#[derive(Deserialize)]
struct Benchmark {
    full_id: String,
}

#[derive(Deserialize)]
struct Estimates {
    median: Estimate,
}

#[derive(Deserialize)]
struct Estimate {
    point_estimate: f64,
    confidence_interval: Interval,
}

#[derive(Deserialize)]
struct Interval {
    lower_bound: f64,
    upper_bound: f64,
}

/// Saves the latest Criterion results.
///
/// # Errors
/// Returns an error if there are no results or the file cannot be written.
pub fn save(path: &Path) -> Result<()> {
    fs::write(
        path,
        serde_json::to_string_pretty(&load_criterion()?)? + "\n",
    )
    .with_context(|| format!("cannot write {}", path.display()))
}

/// Compares the latest Criterion results with saved ones.
///
/// # Errors
/// Returns an error if a benchmark regressed or disappeared.
pub fn compare(baseline: &Path, max_regression: f64) -> Result<()> {
    let text = fs::read_to_string(baseline)
        .with_context(|| format!("cannot read {}", baseline.display()))?;
    let baseline: Measurements = serde_json::from_str(&text)?;
    let current = load_criterion()?;
    for (id, new) in &current {
        match baseline.get(id) {
            Some(old) => println!("{id}: {:+.1}%", change_percent(old, new)),
            None => println!("{id}: new"),
        }
    }
    let failures = regressions(&baseline, &current, max_regression);
    ensure!(
        failures.is_empty(),
        "benchmarks failed:\n{}",
        failures.join("\n")
    );
    Ok(())
}

fn load_criterion() -> Result<Measurements> {
    let mut measurements = Measurements::new();
    for entry in WalkDir::new(repository_root().join("target/criterion")) {
        let entry = entry.context("no results; run `cargo bench` first")?;
        if entry.file_name() != "benchmark.json"
            || !entry.path().parent().is_some_and(|p| p.ends_with("new"))
        {
            continue;
        }
        let benchmark: Benchmark = serde_json::from_str(&fs::read_to_string(entry.path())?)?;
        let estimates = entry.path().with_file_name("estimates.json");
        let estimates: Estimates = serde_json::from_str(&fs::read_to_string(estimates)?)?;
        let median = estimates.median;
        measurements.insert(
            benchmark.full_id,
            Measurement {
                median: median.point_estimate,
                lower: median.confidence_interval.lower_bound,
                upper: median.confidence_interval.upper_bound,
            },
        );
    }
    ensure!(
        !measurements.is_empty(),
        "no results; run `cargo bench` first"
    );
    Ok(measurements)
}

fn change_percent(old: &Measurement, new: &Measurement) -> f64 {
    100.0 * (new.median / old.median - 1.0)
}

/// Benchmarks that are missing, or slower by more than `max_regression` percent
/// with confidence intervals that do not overlap.
#[must_use]
pub fn regressions(
    baseline: &Measurements,
    current: &Measurements,
    max_regression: f64,
) -> Vec<String> {
    baseline
        .iter()
        .filter_map(|(id, old)| {
            let Some(new) = current.get(id) else {
                return Some(format!("{id}: missing"));
            };
            let change = change_percent(old, new);
            (change > max_regression && new.lower > old.upper)
                .then(|| format!("{id}: {change:.1}% slower"))
        })
        .collect()
}
