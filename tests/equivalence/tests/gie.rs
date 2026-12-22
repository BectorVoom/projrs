//! Runs all upstream `.gie` files. Blocks that need a missing operation, a
//! grid, the network, or a CRS definition wait with their reason; the rest
//! must pass.

#![allow(clippy::unwrap_used, clippy::panic)]

use projrs_equivalence::gie::{run_all, unexpected_waits};

#[test]
fn gie_files_match() {
    let summaries = run_all();
    assert!(!summaries.is_empty());
    let mut failures = Vec::new();
    let mut unexpected = Vec::new();
    let (mut passed, mut skipped, mut waiting) = (0, 0, 0);
    for summary in &summaries {
        passed += summary.passed;
        skipped += summary.skipped;
        waiting += summary.waiting.len();
        failures.extend(summary.failures.iter().cloned());
        unexpected.extend(unexpected_waits(summary));
    }
    for failure in failures.iter().take(20) {
        println!("{failure}");
    }
    for problem in unexpected.iter().take(20) {
        println!("{problem}");
    }
    assert!(
        failures.is_empty(),
        "{} checks failed ({passed} passed, {skipped} skipped, {waiting} waiting)",
        failures.len()
    );
    assert!(
        unexpected.is_empty(),
        "{} waiting blocks have no allowed reason",
        unexpected.len()
    );
}
