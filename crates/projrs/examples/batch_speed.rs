//! Time of one batch on the CPU and on a GPU, for `utm`.
//!
//! ```sh
//! cargo run --release -p projrs --features vulkan --example batch_speed -- 10000000
//! ```

use std::time::{Duration, Instant};

use projrs::{Backend, BackendChoice, ComputeSettings, Context, Coord, Direction, Transformer};

type Failure = Box<dyn std::error::Error>;

/// Points in the zone, from the equator to 80°.
fn points(count: usize) -> Vec<Coord> {
    (0..count)
        .map(|index| {
            let part = index as f64 / count as f64;
            let longitude = 3.0 + 3.0 * (2.0 * (part * 997.0).fract() - 1.0);
            Coord::from_xy(longitude.to_radians(), (80.0 * part).to_radians())
        })
        .collect()
}

fn time(
    backend: Backend,
    input: &[Coord],
    definition: &str,
) -> Result<(Duration, Vec<Coord>), Failure> {
    let settings = ComputeSettings {
        backend: BackendChoice::Named(backend),
        ..ComputeSettings::default()
    };
    let context = Context::builder().compute(settings).build();
    let transformer = Transformer::from_operation(&context, definition)?;
    let mut best = Duration::MAX;
    let mut output = Vec::new();
    // The first run also starts threads, drivers, and compilers.
    for _ in 0..6 {
        output = input.to_vec();
        let start = Instant::now();
        transformer.transform_batch(Direction::Forward, &mut output)?;
        best = best.min(start.elapsed());
    }
    Ok((best, output))
}

fn main() -> Result<(), Failure> {
    let mut arguments = std::env::args().skip(1);
    let count = arguments
        .next()
        .map_or(Ok(1_000_000), |text| text.parse())?;
    let definition = arguments.next();
    let definition = definition
        .as_deref()
        .unwrap_or("+proj=utm +zone=31 +ellps=GRS80");
    let input = points(count);
    let (cpu, expected) = time(Backend::Cpu, &input, definition)?;
    println!("cpu: {cpu:?}");
    for backend in [Backend::Cuda, Backend::Rocm, Backend::Wgpu] {
        match time(backend, &input, definition) {
            Ok((gpu, output)) => {
                let factor = cpu.as_secs_f64() / gpu.as_secs_f64();
                let distances = output.iter().zip(&expected).map(|(a, b)| a.distance_xyz(b));
                let error = distances.fold(0.0, f64::max);
                println!(
                    "{backend:?}: {gpu:?}, {factor:.2} times as fast, largest difference {error:e} m"
                );
            }
            Err(error) => println!("{backend:?}: {error}"),
        }
    }
    Ok(())
}
