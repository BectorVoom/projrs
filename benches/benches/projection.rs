//! Single-point and batch throughput of projections.

#![allow(clippy::unwrap_used, missing_docs)]

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use projrs_core::{Coord, DEG_TO_RAD, Operation};
use projrs_equivalence::build_operation;

const DEFINITIONS: [(&str, &str); 3] = [
    ("merc", "+proj=merc +a=6378137 +rf=298.257223563"),
    (
        "tmerc",
        "+proj=tmerc +a=6378137 +rf=298.257223563 +k_0=0.9996 +lon_0=3 +x_0=500000",
    ),
    (
        "lcc",
        "+proj=lcc +a=6378137 +rf=298.257222101 +lat_0=46.5 +lon_0=3 +lat_1=49 +lat_2=44",
    ),
];

/// Points spread over 0° to 6° east and 40° to 60° north.
fn inputs(count: u32) -> Vec<Coord> {
    (0..count)
        .map(|index| {
            let fraction = f64::from(index) / f64::from(count);
            let longitude = 6.0 * (fraction * 97.0).fract();
            let latitude = 40.0 + 20.0 * fraction;
            Coord::from_xy(longitude * DEG_TO_RAD, latitude * DEG_TO_RAD)
        })
        .collect()
}

fn transform_all(operation: &dyn Operation, is_forward: bool, points: &[Coord]) -> f64 {
    let mut sum = 0.0;
    for &point in points {
        let result = if is_forward {
            operation.forward(point)
        } else {
            operation.inverse(point)
        };
        sum += result.unwrap().x;
    }
    sum
}

fn projections(criterion: &mut Criterion) {
    for (group_name, count) in [("single", 1), ("batch", 1_000), ("batch", 100_000)] {
        for (name, definition) in DEFINITIONS {
            let operation = build_operation(definition).unwrap();
            let geographic = inputs(count);
            let projected: Vec<_> = geographic
                .iter()
                .map(|&point| operation.forward(point).unwrap())
                .collect();
            for (direction, points) in [("forward", &geographic), ("inverse", &projected)] {
                let mut group =
                    criterion.benchmark_group(format!("{group_name}/{name}/{direction}"));
                group.throughput(Throughput::Elements(u64::from(count)));
                group.bench_with_input(
                    BenchmarkId::new("cpu", count),
                    points,
                    |bencher, points| {
                        bencher.iter(|| {
                            transform_all(
                                operation.as_ref(),
                                direction == "forward",
                                black_box(points),
                            )
                        });
                    },
                );
                group.finish();
            }
        }
    }
}

criterion_group!(benches, projections);
criterion_main!(benches);
