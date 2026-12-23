//! The rules for the choice of a backend (`docs/DESIGN.md` section 4.6).

use projrs_core::compute_settings::{Backend, BackendChoice, ComputeSettings, Fallback, Precision};

/// The order in which [`BackendChoice::Auto`] tries the GPUs.
const AUTO_ORDER: [Backend; 3] = [Backend::Cuda, Backend::Rocm, Backend::Wgpu];

/// Why a backend cannot be used at all.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum Unavailable {
    /// The library was built without it.
    #[error("the library was built without this backend")]
    NotCompiled,
    /// There is no device with the number of the settings.
    #[error("there is no such device")]
    NoDevice,
    /// The device cannot calculate with f64.
    #[error("the device has no f64 arithmetic")]
    NoDoublePrecision,
    /// The device is software, which is slower than the code for the CPU. It can be used
    /// if the settings name its backend.
    #[error("the device is software that runs on the CPU")]
    Software,
    /// The GPU is a part of the CPU. Such GPUs are slow with f64, so the CPU is faster. It
    /// can be used if the settings name its backend.
    #[error("the GPU is a part of the CPU, which is faster")]
    Integrated,
    /// The device changes NaN or infinities, so its results could be wrong.
    #[error("the device does not keep NaN and infinities")]
    WrongResults,
}

/// Why the CPU transformed a batch in place of a GPU.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum FallbackReason {
    /// The backend cannot be used.
    #[error(transparent)]
    Unavailable(#[from] Unavailable),
    /// An operation has no kernel.
    #[error("no kernel for `{operation}`")]
    NoKernel {
        /// The name of the operation.
        operation: &'static str,
    },
    /// The grids of an operation cannot be put on the device.
    #[error("the grids cannot be used on the device: {problem}")]
    Grids {
        /// Why they cannot.
        problem: String,
    },
    /// The points may need different operations, so that each needs a choice.
    #[error("several operations are possible")]
    SeveralOperations,
    /// The device failed.
    #[error("the device failed: {problem}")]
    DeviceFailed {
        /// What the driver or the device reported.
        problem: String,
    },
    /// A point has values that the kernels cannot handle, such as an angle of a
    /// million radians.
    #[error("a point is outside the range of the kernels")]
    PointOutOfRange,
}

/// No backend may transform the batch.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{backend:?} cannot transform the batch: {reason}")]
pub struct ComputeError {
    /// The backend that the settings name.
    pub backend: Backend,
    /// Why it cannot.
    pub reason: FallbackReason,
}

/// What the choice depends on, apart from the settings and the devices.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchFacts {
    /// The number of points.
    pub points: usize,
    /// Why no GPU can run the operation, or `None` if one can.
    pub obstacle: Option<FallbackReason>,
}

/// The backend of a batch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Choice {
    /// Where the batch runs.
    pub backend: Backend,
    /// Why the CPU took over, if a GPU was asked for or would have been used.
    pub reason: Option<FallbackReason>,
}

impl Choice {
    const fn cpu(reason: Option<FallbackReason>) -> Self {
        Self {
            backend: Backend::Cpu,
            reason,
        }
    }
}

/// Whether the settings allow a GPU for a batch of this size.
#[must_use]
pub fn may_use_gpu(settings: &ComputeSettings, points: usize) -> bool {
    match settings.backend {
        BackendChoice::Named(backend) => backend != Backend::Cpu,
        BackendChoice::Auto => points >= settings.min_points,
    }
}

/// Chooses the backend of a batch. `availability` tells whether a backend can be used;
/// it is only asked if the answer matters, because the first question starts a driver.
///
/// # Errors
/// Returns an error if the chosen backend cannot run the batch and the settings do not
/// allow the CPU to take over.
pub fn choose_backend(
    settings: &ComputeSettings,
    facts: &BatchFacts,
    availability: &dyn Fn(Backend) -> Result<(), Unavailable>,
) -> Result<Choice, ComputeError> {
    if !may_use_gpu(settings, facts.points) {
        return Ok(Choice::cpu(None));
    }
    let named = match settings.backend {
        BackendChoice::Named(backend) => Some(backend),
        BackendChoice::Auto => None,
    };
    let mut reason = facts.obstacle.clone();
    if reason.is_none() {
        let candidates = named.as_ref().map_or(&AUTO_ORDER[..], std::slice::from_ref);
        for backend in candidates {
            match availability(*backend) {
                Ok(()) => {
                    return Ok(Choice {
                        backend: *backend,
                        reason: None,
                    });
                }
                // For `auto`, the most useful reason is that of a backend that was
                // compiled in.
                Err(problem) if reason.is_none() || problem != Unavailable::NotCompiled => {
                    reason = Some(problem.into());
                }
                Err(_) => {}
            }
        }
    }
    let reason = reason.unwrap_or(FallbackReason::Unavailable(Unavailable::NoDevice));
    if named.is_none() && reason == FallbackReason::Unavailable(Unavailable::NotCompiled) {
        // A library without any GPU has nothing to fall back from.
        return match settings.resolved_fallback() {
            Fallback::Cpu => Ok(Choice::cpu(None)),
            Fallback::Error => Err(ComputeError {
                backend: Backend::Wgpu,
                reason,
            }),
        };
    }
    fall_back(settings, named.unwrap_or(Backend::Wgpu), reason)
}

/// What happens if `backend` cannot run a batch, or failed while it did.
///
/// # Errors
/// Returns an error if the settings do not allow the CPU to take over.
pub fn fall_back(
    settings: &ComputeSettings,
    backend: Backend,
    reason: FallbackReason,
) -> Result<Choice, ComputeError> {
    match settings.resolved_fallback() {
        Fallback::Cpu => Ok(Choice::cpu(Some(reason))),
        Fallback::Error => Err(ComputeError { backend, reason }),
    }
}

/// Whether a device is good enough for the settings.
///
/// There are no f32 kernels yet, so [`Precision::Reduced`] needs f64 as well.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
pub(crate) const fn is_eligible(_precision: Precision, has_f64: bool) -> bool {
    has_f64
}
