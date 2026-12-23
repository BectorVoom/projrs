//! Batches of points on every backend. `PROJRS_BENCH_LARGE` adds 10,000,000 points.

#![allow(clippy::unwrap_used, missing_docs)]

use std::hint::black_box;

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use projrs::{
    Backend, BackendChoice, ComputeSettings, Context, Coord, DEG_TO_RAD, Direction, Transformer,
};

const OPERATIONS: [(&str, &str); 3] = [
    ("utm", "+proj=utm +zone=31 +ellps=GRS80"),
    (
        "lcc",
        "+proj=lcc +lat_1=49 +lat_2=44 +lat_0=46.5 +lon_0=3 +ellps=GRS80",
    ),
    (
        "helmert",
        "+proj=pipeline +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=100 +y=20 +z=-3 +rx=0.1 +convention=position_vector +step +inv +proj=cart +ellps=intl",
    ),
];

const BACKENDS: [(Backend, &str); 4] = [
    (Backend::Cpu, "cpu"),
    (Backend::Cuda, "cuda"),
    (Backend::Rocm, "rocm"),
    (Backend::Wgpu, "wgpu"),
];

/// Points spread over 0° to 6° east and 40° to 60° north.
fn inputs(count: usize) -> Vec<Coord> {
    (0..count)
        .map(|index| {
            let fraction = index as f64 / count as f64;
            let longitude = 6.0 * (fraction * 97.0).fract();
            let latitude = 40.0 + 20.0 * fraction;
            Coord::from_xy(longitude * DEG_TO_RAD, latitude * DEG_TO_RAD)
        })
        .collect()
}

fn point_counts() -> Vec<usize> {
    let mut counts = vec![1_000, 65_536, 1_000_000];
    if std::env::var_os("PROJRS_BENCH_LARGE").is_some() {
        counts.push(10_000_000);
    }
    counts
}

fn transformer(
    backend: Backend,
    definition: &str,
) -> Result<Transformer, Box<dyn std::error::Error>> {
    let settings = ComputeSettings {
        backend: BackendChoice::Named(backend),
        ..ComputeSettings::default()
    };
    let context = Context::builder().compute(settings).build();
    Ok(Transformer::from_operation(&context, definition)?)
}

fn can_run(transformer: &Transformer, direction: Direction) -> Result<(), String> {
    let mut probe = inputs(10);
    match transformer.transform_batch(direction, &mut probe) {
        Ok(_) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

fn batches(criterion: &mut Criterion) {
    let counts = point_counts();
    for (operation, definition) in OPERATIONS {
        let cpu = match transformer(Backend::Cpu, definition) {
            Ok(transformer) => transformer,
            Err(error) => {
                eprintln!("batch/{operation}: cannot build cpu transformer: {error}");
                continue;
            }
        };

        for (direction_name, direction) in [
            ("forward", Direction::Forward),
            ("inverse", Direction::Inverse),
        ] {
            let mut inputs_by_count: Vec<(usize, Vec<Coord>)> = Vec::new();
            for &count in &counts {
                let mut input = inputs(count);
                if direction == Direction::Inverse {
                    cpu.transform_batch(Direction::Forward, &mut input).unwrap();
                }
                inputs_by_count.push((count, input));
            }

            let mut group =
                criterion.benchmark_group(format!("batch/{operation}/{direction_name}"));
            for &(count, ref input) in &inputs_by_count {
                group.throughput(Throughput::Elements(count as u64));
                if count >= 1_000_000 {
                    group.sample_size(10);
                }
                for (backend, backend_name) in BACKENDS {
                    let transformer = match transformer(backend, definition) {
                        Ok(transformer) => transformer,
                        Err(error) => {
                            eprintln!(
                                "batch/{operation}/{direction_name}/{backend_name}/{count}: skipped: {error}"
                            );
                            continue;
                        }
                    };
                    if let Err(reason) = can_run(&transformer, direction) {
                        eprintln!(
                            "batch/{operation}/{direction_name}/{backend_name}/{count}: skipped: {reason}"
                        );
                        continue;
                    }

                    group.bench_with_input(
                        BenchmarkId::new(backend_name, count),
                        input,
                        |bencher, input| {
                            bencher.iter_batched_ref(
                                || input.clone(),
                                |points| {
                                    black_box(transformer.transform_batch(direction, points))
                                        .unwrap();
                                },
                                BatchSize::LargeInput,
                            );
                        },
                    );
                }
            }
            group.finish();
        }
    }
}

criterion_group!(benches, batches);
criterion_main!(benches);
