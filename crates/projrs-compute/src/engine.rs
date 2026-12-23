use std::panic::{AssertUnwindSafe, catch_unwind};

use projrs_core::compute_settings::{Backend, ComputeSettings};
use projrs_core::device_program::Program;
use projrs_core::{Coord, TransformError};

use crate::cpu::{Threads, Transform, transform_on_cpu};
use crate::dispatch::{
    BatchFacts, Choice, ComputeError, FallbackReason, Unavailable, choose_backend, fall_back,
    may_use_gpu,
};

/// How a batch was transformed.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct BatchReport {
    /// What transformed all points.
    pub backend: Backend,
    /// Why the CPU took over from a GPU, if it did.
    pub fallback: Option<FallbackReason>,
}

impl From<Choice> for BatchReport {
    fn from(choice: Choice) -> Self {
        Self {
            backend: choice.backend,
            fallback: choice.reason,
        }
    }
}

/// The points that failed, by their index, with the reasons.
pub type Failures = Vec<(usize, TransformError)>;

/// Transforms batches with the threads and the devices that it holds. Copies share them.
#[derive(Clone, Debug)]
pub struct Engine {
    settings: ComputeSettings,
    threads: Threads,
    #[cfg(feature = "gpu")]
    devices: crate::Devices,
}

impl Engine {
    /// Starts nothing yet. Threads and drivers start when a batch needs them.
    #[must_use]
    pub fn new(settings: ComputeSettings) -> Self {
        Self {
            settings,
            threads: Threads::new(settings.cpu_threads),
            #[cfg(feature = "gpu")]
            devices: crate::Devices::default(),
        }
    }

    /// The settings.
    #[must_use]
    pub const fn settings(&self) -> &ComputeSettings {
        &self.settings
    }

    /// Transforms all points in place with one backend. A failed point becomes
    /// [`Coord::ERROR`].
    ///
    /// `program` writes the operation for a GPU, or says why there is no kernel. It is
    /// called only if a GPU could be used. `transform` does the same for a single point
    /// on the CPU.
    ///
    /// # Errors
    /// Returns an error if the backend cannot transform the batch and the CPU may not
    /// take over. The points are unchanged then.
    pub fn run(
        &self,
        coords: &mut [Coord],
        program: &dyn Fn() -> Result<Program, FallbackReason>,
        transform: &Transform<'_>,
    ) -> Result<(BatchReport, Failures), ComputeError> {
        #[cfg(feature = "gpu")]
        let gpus = &self.devices;
        #[cfg(not(feature = "gpu"))]
        let gpus = &NoGpus;
        run_batch(
            &self.settings,
            &self.threads,
            gpus,
            coords,
            program,
            transform,
        )
    }
}

/// The GPUs that [`run_batch`] can use. Tests have their own.
#[doc(hidden)]
pub trait Gpus {
    /// Whether the library was built for any GPU.
    fn are_compiled_in(&self) -> bool;

    /// Whether the settings allow the device of a backend.
    ///
    /// # Errors
    /// Returns the reason if not.
    fn availability(&self, backend: Backend, settings: &ComputeSettings)
    -> Result<(), Unavailable>;

    /// The transformed points, and those that failed.
    ///
    /// # Errors
    /// Returns an error if the device cannot transform all points.
    fn transform(
        &self,
        backend: Backend,
        settings: &ComputeSettings,
        threads: &Threads,
        program: &Program,
        coords: &[Coord],
    ) -> Result<(Vec<Coord>, Failures), FallbackReason>;
}

#[cfg(not(feature = "gpu"))]
struct NoGpus;

#[cfg(not(feature = "gpu"))]
impl Gpus for NoGpus {
    fn are_compiled_in(&self) -> bool {
        false
    }

    fn availability(&self, _: Backend, _: &ComputeSettings) -> Result<(), Unavailable> {
        Err(Unavailable::NotCompiled)
    }

    fn transform(
        &self,
        _: Backend,
        _: &ComputeSettings,
        _: &Threads,
        _: &Program,
        _: &[Coord],
    ) -> Result<(Vec<Coord>, Failures), FallbackReason> {
        Err(Unavailable::NotCompiled.into())
    }
}

#[cfg(feature = "gpu")]
impl Gpus for crate::Devices {
    fn are_compiled_in(&self) -> bool {
        true
    }

    fn availability(
        &self,
        backend: Backend,
        settings: &ComputeSettings,
    ) -> Result<(), Unavailable> {
        self.get(backend, settings).map(|_| ())
    }

    fn transform(
        &self,
        backend: Backend,
        settings: &ComputeSettings,
        threads: &Threads,
        program: &Program,
        coords: &[Coord],
    ) -> Result<(Vec<Coord>, Failures), FallbackReason> {
        let device = self.get(backend, settings)?;
        Ok(device.transform(threads, program, coords)?)
    }
}

/// [`Engine::run`] with any GPUs.
///
/// # Errors
/// As [`Engine::run`].
#[doc(hidden)]
pub fn run_batch(
    settings: &ComputeSettings,
    threads: &Threads,
    gpus: &dyn Gpus,
    coords: &mut [Coord],
    program: &dyn Fn() -> Result<Program, FallbackReason>,
    transform: &Transform<'_>,
) -> Result<(BatchReport, Failures), ComputeError> {
    let is_needed = gpus.are_compiled_in() && may_use_gpu(settings, coords.len());
    let (program, obstacle) = match is_needed.then(program) {
        Some(Ok(program)) => (program, None),
        Some(Err(reason)) => (Program::new(), Some(reason)),
        None => (Program::new(), None),
    };
    let facts = BatchFacts {
        points: coords.len(),
        obstacle,
    };
    let available = |backend| gpus.availability(backend, settings);
    let mut choice = choose_backend(settings, &facts, &available)?;
    if choice.backend != Backend::Cpu {
        let points = &*coords;
        let run = || gpus.transform(choice.backend, settings, threads, &program, points);
        // Drivers and `CubeCL` can panic, for example without memory.
        let result = catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| {
            let problem = "the driver panicked".to_owned();
            Err(FallbackReason::DeviceFailed { problem })
        });
        match result {
            Ok((transformed, failures)) => {
                threads.copy_points(&transformed, coords);
                return Ok((choice.into(), failures));
            }
            Err(reason) => choice = fall_back(settings, choice.backend, reason)?,
        }
    }
    let failures = transform_on_cpu(threads, coords, transform);
    Ok((choice.into(), failures))
}

#[cfg(feature = "gpu")]
impl From<crate::DeviceError> for FallbackReason {
    fn from(error: crate::DeviceError) -> Self {
        match error {
            crate::DeviceError::Failed { problem } => Self::DeviceFailed { problem },
            crate::DeviceError::PointOutOfRange => Self::PointOutOfRange,
            crate::DeviceError::Grids { problem } => Self::Grids { problem },
        }
    }
}
