//! Prints the largest deviation from upstream for each reference file.

use anyhow::Result;
use projrs_core::IoUnits;
use projrs_equivalence::{apply, build_operation, components, deviations, load_references};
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
            let values = components(&reference, expected);
            if !values.iter().take(3).all(|value| value.is_finite()) {
                continue;
            }
            count += 1;
            let all = deviations(&reference, operation.as_ref(), actual, expected);
            for (index, deviation) in all.iter().enumerate() {
                // The first two are in the unit of the column.
                if index < 2 {
                    largest = largest.max(deviation.measured);
                }
                if deviation.measured != 0.0 {
                    largest_share = largest_share.max(deviation.measured / deviation.allowed);
                }
            }
        }
        let units = match reference.direction {
            Direction::Forward => operation.output_units(),
            Direction::Inverse => operation.input_units(),
        };
        let unit = if units == IoUnits::Radians {
            "°"
        } else {
            " m"
        };
        println!(
            "| `{name}` | {count} | {largest:.1e}{unit} | {:.2}% |",
            100.0 * largest_share
        );
    }
    Ok(())
}
