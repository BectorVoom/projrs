//! Prints a hash of all CPU results. CI compares it between platforms.

use anyhow::Result;
use projrs_core::Coord;
use projrs_equivalence::{apply, build_operation, components, load_references};
use sha2::{Digest, Sha256};

fn main() -> Result<()> {
    let mut hasher = Sha256::new();
    for (_, reference) in load_references()? {
        let operation = build_operation(&reference.definition)?;
        for point in &reference.points {
            let result =
                apply(operation.as_ref(), reference.direction, point.input).unwrap_or(Coord::ERROR);
            for value in components(&reference, result) {
                // The sign and payload of NaN carry no meaning.
                let value = if value.is_nan() { f64::NAN } else { value };
                hasher.update(value.to_bits().to_le_bytes());
            }
        }
    }
    for byte in hasher.finalize() {
        print!("{byte:02x}");
    }
    println!();
    Ok(())
}
