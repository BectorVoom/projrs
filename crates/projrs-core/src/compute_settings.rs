//! Settings for where batches of points are transformed.
//!
//! Nothing here reads the environment; see `Context::from_env` of the facade.

use thiserror::Error;

/// Something that can transform a batch.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Backend {
    /// The Rust code that also transforms single points.
    Cpu,
    /// A GPU with Vulkan, or with Metal on macOS.
    Wgpu,
    /// A GPU of NVIDIA.
    Cuda,
    /// A GPU of AMD with ROCm.
    Rocm,
}

/// Which backend a batch uses.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BackendChoice {
    /// The first of CUDA, ROCm, and wgpu that can run the batch, or else the CPU.
    #[default]
    Auto,
    /// This one.
    Named(Backend),
}

/// What happens to a batch that the backend cannot run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fallback {
    /// The CPU transforms it.
    Cpu,
    /// It is an error.
    Error,
}

/// How exact the numbers of a kernel are.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Precision {
    /// Only f64. A device without it is not used.
    #[default]
    Strict,
    /// Also f32, with errors of some metres. For display only.
    Reduced,
}

/// Where batches are transformed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComputeSettings {
    /// The backend.
    pub backend: BackendChoice,
    /// The number of the device within the backend, from 0.
    pub device: usize,
    /// What happens if the backend cannot run a batch. Without a value, the CPU takes
    /// over for [`BackendChoice::Auto`], and it is an error for a named backend.
    pub fallback: Option<Fallback>,
    /// The smallest batch that [`BackendChoice::Auto`] sends to a GPU.
    pub min_points: usize,
    /// The precision.
    pub precision: Precision,
    /// The number of threads of the CPU. `None` is one for each logical core.
    pub cpu_threads: Option<usize>,
}

impl Default for ComputeSettings {
    fn default() -> Self {
        Self {
            backend: BackendChoice::Auto,
            device: 0,
            fallback: None,
            min_points: 65_536,
            precision: Precision::Strict,
            cpu_threads: None,
        }
    }
}

/// A variable of the environment has a value that it cannot have.
#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("`{variable}` cannot be `{value}`; it must be {expected}")]
pub struct InvalidVariable {
    /// The name of the variable.
    pub variable: &'static str,
    /// Its value.
    pub value: String,
    /// The values that it can have.
    pub expected: &'static str,
}

impl ComputeSettings {
    /// The variables that [`Self::set_variable`] knows.
    pub const VARIABLES: [&'static str; 6] = [
        "PROJRS_COMPUTE_BACKEND",
        "PROJRS_COMPUTE_DEVICE",
        "PROJRS_COMPUTE_FALLBACK",
        "PROJRS_COMPUTE_MIN_POINTS",
        "PROJRS_COMPUTE_PRECISION",
        "PROJRS_CPU_THREADS",
    ];

    /// What happens if the backend cannot run a batch.
    #[must_use]
    pub const fn resolved_fallback(&self) -> Fallback {
        match (self.fallback, self.backend) {
            (Some(fallback), _) => fallback,
            (None, BackendChoice::Auto) => Fallback::Cpu,
            (None, BackendChoice::Named(_)) => Fallback::Error,
        }
    }

    /// Takes over the value of a variable. Other names change nothing.
    ///
    /// # Errors
    /// Returns an error if the variable cannot have this value.
    pub fn set_variable(&mut self, name: &str, value: &str) -> Result<(), InvalidVariable> {
        let Some(variable) = Self::VARIABLES.into_iter().find(|known| *known == name) else {
            return Ok(());
        };
        let error = |expected| InvalidVariable {
            variable,
            value: value.to_owned(),
            expected,
        };
        let number = || value.parse::<usize>().ok();
        match name {
            "PROJRS_COMPUTE_BACKEND" => {
                self.backend = match value {
                    "auto" => BackendChoice::Auto,
                    "cpu" => BackendChoice::Named(Backend::Cpu),
                    "wgpu" => BackendChoice::Named(Backend::Wgpu),
                    "cuda" => BackendChoice::Named(Backend::Cuda),
                    "rocm" => BackendChoice::Named(Backend::Rocm),
                    _ => return Err(error("`auto`, `cpu`, `wgpu`, `cuda`, or `rocm`")),
                }
            }
            "PROJRS_COMPUTE_DEVICE" => {
                self.device = number().ok_or_else(|| error("a number from 0"))?;
            }
            "PROJRS_COMPUTE_FALLBACK" => {
                self.fallback = Some(match value {
                    "cpu" => Fallback::Cpu,
                    "error" => Fallback::Error,
                    _ => return Err(error("`cpu` or `error`")),
                });
            }
            "PROJRS_COMPUTE_MIN_POINTS" => {
                self.min_points = number().ok_or_else(|| error("a number from 0"))?;
            }
            "PROJRS_COMPUTE_PRECISION" => {
                self.precision = match value {
                    "strict" => Precision::Strict,
                    "reduced" => Precision::Reduced,
                    _ => return Err(error("`strict` or `reduced`")),
                }
            }
            _ => {
                let threads = number().filter(|threads| *threads > 0);
                self.cpu_threads = Some(threads.ok_or_else(|| error("a number from 1"))?);
            }
        }
        Ok(())
    }
}
