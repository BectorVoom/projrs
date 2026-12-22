//! Prints a summary for each upstream `.gie` file.

use projrs_equivalence::gie::{run_all, unexpected_waits};

fn main() {
    let mut passed = 0;
    let mut skipped = 0;
    let mut waiting = 0;
    let mut failed = 0;
    for summary in run_all() {
        passed += summary.passed;
        skipped += summary.skipped;
        waiting += summary.waiting.len();
        failed += summary.failures.len();
        let unexpected = unexpected_waits(&summary).len();
        println!(
            "{}: {} passed, {} skipped, {} waiting, {} failed, {} unexpected",
            summary.file,
            summary.passed,
            summary.skipped,
            summary.waiting.len(),
            summary.failures.len(),
            unexpected,
        );
        let mut reasons: Vec<&str> = summary
            .waiting
            .iter()
            .map(|waiting| waiting.reason.as_str())
            .collect();
        reasons.sort_unstable();
        reasons.dedup();
        for reason in reasons {
            println!("    waits for {reason}");
        }
        for failure in summary.failures.iter().take(5) {
            println!("    {failure}");
        }
    }
    println!("total: {passed} passed, {skipped} skipped, {waiting} waiting, {failed} failed");
}
