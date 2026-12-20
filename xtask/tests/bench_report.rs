//! Tests for the benchmark gate.

use xtask::bench_report::{Measurement, Measurements, regressions};

fn single(median: f64, margin: f64) -> Measurements {
    let measurement = Measurement {
        median,
        lower: median - margin,
        upper: median + margin,
    };
    Measurements::from([("batch/merc".to_owned(), measurement)])
}

#[test]
fn only_clear_slowdowns_fail() {
    let baseline = single(100.0, 1.0);
    assert!(regressions(&baseline, &single(109.0, 1.0), 10.0).is_empty());
    assert!(regressions(&baseline, &single(50.0, 1.0), 10.0).is_empty());
    // Slower on paper, but the intervals overlap.
    assert!(regressions(&baseline, &single(115.0, 20.0), 10.0).is_empty());
    assert_eq!(regressions(&baseline, &single(112.0, 1.0), 10.0).len(), 1);
}

#[test]
fn missing_benchmarks_fail() {
    assert_eq!(
        regressions(&single(100.0, 1.0), &Measurements::new(), 10.0).len(),
        1
    );
}
