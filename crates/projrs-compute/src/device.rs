use std::collections::{HashMap, VecDeque};
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use cubecl::client::Client;
use cubecl::features::TypeUsage;
use cubecl::ir::{ElemType, FloatKind};
use cubecl::prelude::CubeElement;
use projrs_core::compute_settings::{Backend, BackendChoice, ComputeSettings};
use projrs_core::device_program::{GridTable, OpCode, Program};
use projrs_core::{Coord, TransformError};
use projrs_kernels::{Function, KernelPlan, status};

use crate::buffer::{Buffer, start_function, start_program};
use crate::cpu::Threads;
use crate::dispatch::{Unavailable, is_eligible};
use crate::engine::Failures;

/// Points that one thread group of the GPU takes.
const GROUP_POINTS: u32 = 64;

/// The most points in one buffer.
const MAX_CHUNK_POINTS: usize = 1 << 20;

/// The most chunks that the device has at the same time. This limits its memory.
const MAX_STARTED_CHUNKS: usize = 4;

/// The number of lists of grid tables whose nodes stay on the device.
const KEPT_GRIDS: usize = 4;

/// How a device is built. This decides whether it is likely to be faster than the CPU.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum DeviceKind {
    /// A GPU with its own memory, or any that CUDA or ROCm found.
    Dedicated,
    /// A GPU that is a part of the CPU.
    Integrated,
    /// A GPU of a virtual machine.
    Virtual,
    /// Software such as lavapipe.
    Software,
}

/// Facts about a device.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DeviceInfo {
    /// How the device is reached.
    pub backend: Backend,
    /// The number of the device within the backend.
    pub index: usize,
    /// What kind of device it is.
    pub kind: DeviceKind,
    /// Whether it can calculate with f64 and keep it in buffers.
    pub f64_arithmetic: bool,
    /// The largest buffer.
    pub max_buffer_bytes: u64,
}

/// A device did not finish a batch.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DeviceError {
    /// The driver or the device reported an error.
    #[error("the device failed: {problem}")]
    Failed {
        /// What it reported.
        problem: String,
    },
    /// A point has values that the kernels cannot handle.
    #[error("a point is outside the range of the kernels")]
    PointOutOfRange,
    /// The nodes of the grids do not fit into a buffer of the device.
    #[error("the grids cannot be used on the device: {problem}")]
    Grids {
        /// Why they cannot.
        problem: String,
    },
}

/// Gets the index of a point, and the numbers in [`status`] from there on.
type CheckStatuses<'a> = dyn FnMut(usize, &[u32]) -> Result<(), DeviceError> + 'a;

/// A GPU.
#[derive(Clone)]
pub struct Device {
    client: Client,
    info: DeviceInfo,
    grids: Arc<GridCache>,
}

/// The node buffers of the last lists of tables, by their ids. The newest is last.
#[derive(Default)]
struct GridCache {
    kept: Mutex<VecDeque<(Vec<u64>, Buffer)>>,
    uploads: AtomicUsize,
}

impl GridCache {
    /// The buffer with the nodes of all tables, one after another.
    fn nodes(&self, client: &Client, tables: &[Arc<GridTable>]) -> Buffer {
        let ids: Vec<u64> = tables.iter().map(|table| table.id()).collect();
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let found = kept.iter().position(|(known, _)| *known == ids);
        if let Some((ids, buffer)) = found.and_then(|index| kept.remove(index)) {
            kept.push_back((ids, buffer.clone()));
            return buffer;
        }
        let mut values: Vec<f32> = tables
            .iter()
            .flat_map(|table| table.nodes())
            .copied()
            .collect();
        // A buffer cannot be empty.
        if values.is_empty() {
            values.push(0.0);
        }
        let buffer = Buffer::from_f32(client, values);
        self.uploads.fetch_add(1, Ordering::Relaxed);
        if kept.len() == KEPT_GRIDS {
            kept.pop_front();
        }
        kept.push_back((ids, buffer.clone()));
        buffer
    }
}

impl std::fmt::Debug for Device {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Device")
            .field("info", &self.info)
            .finish_non_exhaustive()
    }
}

impl Device {
    /// Opens a device.
    fn open(backend: Backend, index: usize) -> Result<Self, Unavailable> {
        let (client, kind) = open_client(backend, index)?;
        let properties = client.properties();
        let usage = properties.type_usage(ElemType::Float(FloatKind::F64));
        let info = DeviceInfo {
            backend,
            index,
            kind,
            f64_arithmetic: usage.contains(TypeUsage::Arithmetic)
                && usage.contains(TypeUsage::Buffer),
            max_buffer_bytes: properties.memory.max_page_size,
        };
        let device = Self {
            client,
            info,
            grids: Arc::default(),
        };
        if device.info.f64_arithmetic && !device.keeps_special_values() {
            return Err(Unavailable::WrongResults);
        }
        Ok(device)
    }

    /// Whether NaN, infinities, and -0 reach a kernel and come back. Kernels find them by
    /// their bits, so a device that changes them would give wrong results.
    fn keeps_special_values(&self) -> bool {
        let mut program = Program::new();
        program.push(OpCode::PassNan, &[]);
        program.push(OpCode::RequireFiniteX, &[]);
        let usual = Coord::new(1.5, -0.0, f64::NEG_INFINITY, f64::INFINITY);
        let input = [
            Coord {
                t: f64::NAN,
                ..usual
            },
            Coord {
                x: f64::INFINITY,
                ..usual
            },
            usual,
        ];
        match self.transform(&Threads::default(), &program, &input) {
            Ok((output, failed)) => {
                output.first().is_some_and(|first| first.x.is_nan())
                    && output.last() == Some(&usual)
                    // `==` does not see the sign of a zero.
                    && output.last().is_some_and(|last| last.y.is_sign_negative())
                    && failed == [(1, TransformError::OutsideDomain)]
            }
            Err(_) => false,
        }
    }

    /// The values of a function for pairs of numbers. This is for tests.
    ///
    /// # Errors
    /// Returns an error if the device failed.
    #[doc(hidden)]
    pub fn evaluate(
        &self,
        function: Function,
        pairs: &[[f64; 2]],
    ) -> Result<Vec<f64>, DeviceError> {
        let mut values = Vec::with_capacity(pairs.len());
        for chunk in pairs.chunks(MAX_CHUNK_POINTS) {
            let buffer = Buffer::from_f64(&self.client, chunk.concat());
            let groups = chunk.len().div_ceil(GROUP_POINTS as usize) as u32;
            start_function(&self.client, [groups, GROUP_POINTS], &buffer, function);
            let content = self.client.read_one(buffer.into_handle());
            let content = content.map_err(failed)?;
            values.extend(f64::from_bytes(&content).iter().step_by(2));
        }
        Ok(values)
    }

    /// Facts about the device.
    #[must_use]
    pub const fn info(&self) -> &DeviceInfo {
        &self.info
    }

    /// How often nodes of grids were copied to the device. This is for tests.
    #[doc(hidden)]
    #[must_use]
    pub fn node_uploads(&self) -> usize {
        self.grids.uploads.load(Ordering::Relaxed)
    }

    /// Transforms all points and returns them, with the errors in the order of the
    /// points. A failed point becomes [`Coord::ERROR`]. The input stays as it is, so
    /// that the CPU can take over.
    ///
    /// # Errors
    /// Returns an error if the device failed or cannot handle a point.
    pub fn transform(
        &self,
        threads: &Threads,
        program: &Program,
        coords: &[Coord],
    ) -> Result<(Vec<Coord>, Failures), DeviceError> {
        let mut failures = Vec::new();
        let transformed = self.run(threads, program, coords, &mut |start, statuses| {
            for (index, code) in (start..).zip(statuses) {
                if *code != status::READY && *code != status::NAN_INPUT {
                    let error = status::error(*code).ok_or(DeviceError::PointOutOfRange)?;
                    failures.push((index, error));
                }
            }
            Ok(())
        })?;
        Ok((transformed, failures))
    }

    /// Runs a program. `check` gets the index of a point and the numbers in [`status`]
    /// from there on, for all points in order. An error of it ends the batch.
    ///
    /// # Errors
    /// Returns an error if the device failed or `check` found one.
    #[doc(hidden)]
    pub fn run(
        &self,
        threads: &Threads,
        program: &Program,
        coords: &[Coord],
        check: &mut CheckStatuses<'_>,
    ) -> Result<Vec<Coord>, DeviceError> {
        let plan = KernelPlan::new(program);
        let parameters = Buffer::from_f64(&self.client, plan.parameters().to_vec());
        let bytes = usize::try_from(self.info.max_buffer_bytes).unwrap_or(usize::MAX);
        let values: usize = plan.grids().iter().map(|table| table.nodes().len()).sum();
        if values.saturating_mul(size_of::<f32>()) > bytes {
            let problem = "they are larger than a buffer of the device".to_owned();
            return Err(DeviceError::Grids { problem });
        }
        let nodes = self.grids.nodes(&self.client, plan.grids());
        let chunk_points = (bytes / size_of::<Coord>()).clamp(1, MAX_CHUNK_POINTS);
        let mut transformed = vec![Coord::default(); coords.len()];
        let mut results = transformed.chunks_mut(chunk_points);
        let mut done = 0;
        let mut finish = |[numbers, statuses]: [Buffer; 2]| {
            let content = self
                .client
                .read(vec![numbers.into_handle(), statuses.into_handle()])
                .map_err(failed)?;
            let result = results.next().unwrap_or_default();
            let [numbers, statuses] = content.as_slice() else {
                return Err(failed("a result is missing"));
            };
            let (numbers, statuses) = (f64::from_bytes(numbers), u32::from_bytes(statuses));
            if numbers.len() != 4 * result.len() || statuses.len() != result.len() {
                return Err(failed("the result has another length"));
            }
            check(done, statuses)?;
            threads.read_points(numbers, result);
            done += result.len();
            Ok(())
        };
        let mut started = VecDeque::new();
        for chunk in coords.chunks(chunk_points) {
            if started.len() == MAX_STARTED_CHUNKS
                && let Some(oldest) = started.pop_front()
            {
                finish(oldest)?;
            }
            let numbers = Buffer::from_f64(&self.client, threads.numbers(chunk));
            let statuses = Buffer::empty::<u32>(&self.client, chunk.len());
            // At most `MAX_CHUNK_POINTS / GROUP_POINTS`.
            let groups = chunk.len().div_ceil(GROUP_POINTS as usize) as u32;
            start_program(
                &self.client,
                [groups, GROUP_POINTS],
                &numbers,
                &statuses,
                &parameters,
                &nodes,
                plan.shape(),
            );
            // The device works while the next chunk is prepared.
            self.client.flush().map_err(failed)?;
            started.push_back([numbers, statuses]);
        }
        started.into_iter().try_for_each(finish)?;
        Ok(transformed)
    }
}

fn failed(problem: impl ToString) -> DeviceError {
    DeviceError::Failed {
        problem: problem.to_string(),
    }
}

type Opened = HashMap<(Backend, usize), Result<Device, Unavailable>>;

/// The devices that were used. Copies share them.
#[derive(Clone, Debug, Default)]
pub struct Devices(Arc<Mutex<Opened>>);

impl Devices {
    /// The device of a backend that the settings name. The first call opens it.
    ///
    /// # Errors
    /// Returns an error if there is no such device or it is not good enough.
    pub fn get(&self, backend: Backend, settings: &ComputeSettings) -> Result<Device, Unavailable> {
        let mut opened = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let device = opened
            .entry((backend, settings.device))
            .or_insert_with(|| {
                // Without its driver library, a backend can panic.
                let open = || Device::open(backend, settings.device);
                catch_unwind(open).unwrap_or(Err(Unavailable::NoDevice))
            })
            .clone()?;
        if !is_eligible(settings.precision, device.info.f64_arithmetic) {
            Err(Unavailable::NoDoublePrecision)
        } else {
            match (settings.backend, device.info.kind) {
                (BackendChoice::Auto, DeviceKind::Software) => Err(Unavailable::Software),
                (BackendChoice::Auto, DeviceKind::Integrated) => Err(Unavailable::Integrated),
                _ => Ok(device),
            }
        }
    }
}

/// The client of a device, and whether the device is software.
fn open_client(backend: Backend, index: usize) -> Result<(Client, DeviceKind), Unavailable> {
    match backend {
        #[cfg(any(feature = "vulkan", feature = "metal"))]
        Backend::Wgpu => open_wgpu(index),
        #[cfg(feature = "cuda")]
        Backend::Cuda => match cubecl::Device::cuda(index) {
            Ok(device) => Ok((device.client(), DeviceKind::Dedicated)),
            Err(_) => Err(Unavailable::NoDevice),
        },
        #[cfg(feature = "rocm")]
        Backend::Rocm => match cubecl::Device::rocm(index) {
            Ok(device) => Ok((device.client(), DeviceKind::Dedicated)),
            Err(_) => Err(Unavailable::NoDevice),
        },
        _ => {
            let _ = index;
            Err(Unavailable::NotCompiled)
        }
    }
}

/// Counts real GPUs first, and then software such as lavapipe.
#[cfg(any(feature = "vulkan", feature = "metal"))]
fn open_wgpu(index: usize) -> Result<(Client, DeviceKind), Unavailable> {
    use cubecl::device::WgpuDeviceKind as Kind;
    let open = |kind| {
        #[cfg(feature = "metal")]
        let device = cubecl::Device::metal_msl(kind);
        #[cfg(not(feature = "metal"))]
        let device = cubecl::Device::vulkan(kind);
        device.ok()
    };
    type OfIndex = fn(usize) -> Kind;
    let kinds: [(OfIndex, DeviceKind); 3] = [
        (Kind::DiscreteGpu, DeviceKind::Dedicated),
        (Kind::IntegratedGpu, DeviceKind::Integrated),
        (Kind::VirtualGpu, DeviceKind::Virtual),
    ];
    let real = kinds.into_iter().flat_map(|(kind, name)| {
        let devices = (0..).map(kind).map_while(open);
        devices.map(|device| (device, name)).collect::<Vec<_>>()
    });
    let software = open(Kind::Cpu).map(|device| (device, DeviceKind::Software));
    let (device, kind) = real
        .chain(software)
        .nth(index)
        .ok_or(Unavailable::NoDevice)?;
    Ok((device.client(), kind))
}
