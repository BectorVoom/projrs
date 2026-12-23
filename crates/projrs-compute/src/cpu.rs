use projrs_core::{Coord, TransformError};

/// The number of points that one thread takes at a time.
pub const CHUNK_POINTS: usize = 4_096;

/// Transforms a point in place, or says why that is not possible.
pub type Transform<'a> = dyn Fn(Coord) -> Result<Coord, TransformError> + Sync + 'a;

/// The threads for batches. Copies share them.
///
/// They start with the first batch that has more than one chunk.
#[derive(Clone, Debug, Default)]
pub struct Threads {
    #[cfg(feature = "parallel")]
    count: Option<usize>,
    #[cfg(feature = "parallel")]
    pool: std::sync::Arc<std::sync::OnceLock<Option<rayon::ThreadPool>>>,
}

impl Threads {
    /// Uses `count` threads, or one for each logical core. Without the feature
    /// `parallel`, there is always one.
    #[must_use]
    pub fn new(count: Option<usize>) -> Self {
        #[cfg(not(feature = "parallel"))]
        let _ = count;
        Self {
            #[cfg(feature = "parallel")]
            count,
            #[cfg(feature = "parallel")]
            pool: std::sync::Arc::default(),
        }
    }

    #[cfg(feature = "parallel")]
    fn pool(&self) -> Option<&rayon::ThreadPool> {
        if self.count == Some(1) {
            return None;
        }
        let start = || {
            rayon::ThreadPoolBuilder::new()
                .num_threads(self.count.unwrap_or(0))
                .thread_name(|index| format!("projrs-{index}"))
                .build()
                .ok()
        };
        // Without more threads, the thread of the caller does all the work.
        self.pool.get_or_init(start).as_ref()
    }
}

impl Threads {
    /// Calls `work` with parts of both lists that belong together: `a` elements of the
    /// first list for each `b` elements of the second one.
    fn copy<A: Sync, B: Send>(
        &self,
        [a, b]: [usize; 2],
        from: &[A],
        to: &mut [B],
        work: impl Fn(&[A], &mut [B]) + Sync,
    ) {
        #[cfg(feature = "parallel")]
        if from.len() > a * CHUNK_POINTS
            && let Some(pool) = self.pool()
        {
            use rayon::prelude::*;
            pool.install(|| {
                let from = from.par_chunks(a * CHUNK_POINTS);
                let to = to.par_chunks_mut(b * CHUNK_POINTS);
                from.zip(to).for_each(|(from, to)| work(from, to));
            });
            return;
        }
        let _ = [a, b];
        work(from, to);
    }

    /// Copies points.
    pub(crate) fn copy_points(&self, from: &[Coord], to: &mut [Coord]) {
        self.copy([1, 1], from, to, |from, to| to.copy_from_slice(from));
    }

    /// The numbers of all points, four for each.
    #[cfg(feature = "gpu")]
    pub(crate) fn numbers(&self, points: &[Coord]) -> Vec<f64> {
        let mut numbers = vec![0.0; 4 * points.len()];
        self.copy([1, 4], points, &mut numbers, |points, numbers| {
            for (point, numbers) in points.iter().zip(numbers.as_chunks_mut::<4>().0) {
                *numbers = [point.x, point.y, point.z, point.t];
            }
        });
        numbers
    }

    /// Reads points from their numbers, four for each.
    #[cfg(feature = "gpu")]
    pub(crate) fn read_points(&self, numbers: &[f64], points: &mut [Coord]) {
        self.copy([4, 1], numbers, points, |numbers, points| {
            for (point, [x, y, z, t]) in points.iter_mut().zip(numbers.as_chunks::<4>().0) {
                *point = Coord::new(*x, *y, *z, *t);
            }
        });
    }
}

/// Transforms all points in place. `failed` gets the errors in the order of the
/// points; a failed point becomes [`Coord::ERROR`].
///
/// The number of threads never changes a result.
pub fn transform_on_cpu(
    threads: &Threads,
    coords: &mut [Coord],
    transform: &Transform<'_>,
) -> Vec<(usize, TransformError)> {
    #[cfg(feature = "parallel")]
    if coords.len() > CHUNK_POINTS
        && let Some(pool) = threads.pool()
    {
        use rayon::prelude::*;
        let chunks = coords.par_chunks_mut(CHUNK_POINTS).enumerate();
        let failed: Vec<_> = pool.install(|| {
            chunks
                .map(|(index, chunk)| run_chunk(index * CHUNK_POINTS, chunk, transform))
                .collect()
        });
        return failed.concat();
    }
    #[cfg(not(feature = "parallel"))]
    let _ = threads;
    run_chunk(0, coords, transform)
}

fn run_chunk(
    start: usize,
    coords: &mut [Coord],
    transform: &Transform<'_>,
) -> Vec<(usize, TransformError)> {
    let mut failed = Vec::new();
    for (index, coord) in coords.iter_mut().enumerate() {
        *coord = transform(*coord).unwrap_or_else(|error| {
            failed.push((start + index, error));
            Coord::ERROR
        });
    }
    failed
}
