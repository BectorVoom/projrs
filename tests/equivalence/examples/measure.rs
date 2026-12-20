//! Prints the largest deviation from upstream for each reference file.

use anyhow::Result;
use projrs_equivalence::{apply, build_operation, deviations, load_references};
use projrs_test_support::Direction;

fn main() -> Result<()> {
    println!("| Reference | Finite points | Largest deviation | Share of limit |");
    println!("| --- | --- | --- | --- |");
    for (name, reference) in load_references()? {
        let operation = build_operation(&reference.definition)?;
        let (mut count, mut largest, mut largest_share) = (0, 0.0_f64, 0.0_f64);
        for point in &reference.points {
            let expected = point.expected;
            let Ok(actual) = apply(operation.as_ref(), reference.direction, point.input) else {
                continue;
            };
            if !(expected.x.is_finite() && expected.y.is_finite()) {
                continue;
            }
            count += 1;
            for deviation in deviations(&reference, actual, expected) {
                largest = largest.max(deviation.measured);
                largest_share = largest_share.max(deviation.measured / deviation.allowed);
            }
        }
        let unit = match reference.direction {
            Direction::Forward => " m",
            Direction::Inverse => "°",
        };
        println!(
            "| `{name}` | {count} | {largest:.1e}{unit} | {:.2}% |",
            100.0 * largest_share
        );
    }
    Ok(())
}
