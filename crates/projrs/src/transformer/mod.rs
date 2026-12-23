// Upstream: PROJ/src/trans.cpp
// Upstream: PROJ/src/crs_to_crs.cpp
// Upstream: PROJ/src/iso19111/c_api.cpp

//! Transformations between two CRSs.

mod areas;
pub mod bounds;
mod builder;
pub mod candidates;

use std::sync::Arc;

use projrs_compute::{BatchReport, ComputeError, FallbackReason};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::Crs;
use projrs_core::device_program::{OpCode, Program};
use projrs_core::float_math::hypot;
use projrs_core::geodesic::Geodesic;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::user_input::UserObject;
use projrs_core::{Coord, IoUnits, Operation, TransformError};
use projrs_ops::planner::grid_names;
use projrs_ops::{NoProgram, ProjOperation};

use self::bounds::{Bounds, BoundsTransform, HorizontalAxes};
use self::candidates::{Candidates, LongitudeAxis};
use crate::{Context, Error};

pub use builder::{AreaOfInterest, TransformerBuilder, with_crs_type};

/// From the source to the target, or back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    /// From the source CRS to the target CRS.
    Forward,
    /// From the target CRS to the source CRS.
    Inverse,
}

impl Direction {
    /// The other direction.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Forward => Self::Inverse,
            Self::Inverse => Self::Forward,
        }
    }
}

/// One operation of a [`Transformer`].
#[derive(Clone, Debug)]
pub struct PlannedOperation {
    operation: CoordinateOperation,
    definition: Option<String>,
    runnable: Option<Arc<ProjOperation>>,
    /// The time of all coordinates, in decimal years.
    epoch: Option<f64>,
}

impl PlannedOperation {
    fn new(
        context: &Context,
        operation: CoordinateOperation,
        epoch: Option<f64>,
        force_over: bool,
    ) -> Self {
        let (definition, runnable) = create(context, &operation, force_over);
        Self {
            operation,
            definition,
            runnable,
            epoch,
        }
    }

    /// The description of the operation.
    #[must_use]
    pub const fn operation(&self) -> &CoordinateOperation {
        &self.operation
    }

    /// The name of the operation.
    #[must_use]
    pub fn name(&self) -> String {
        self.operation.properties().name().to_owned()
    }

    /// The PROJ string, if the operation has one.
    #[must_use]
    pub fn definition(&self) -> Option<&str> {
        self.definition.as_deref()
    }

    /// The accuracy in metres, if it is known. A conversion is exact.
    #[must_use]
    pub fn accuracy(&self) -> Option<f64> {
        if matches!(self.operation, CoordinateOperation::Conversion(_)) {
            return Some(0.0);
        }
        let accuracy = self.operation.accuracies().first()?;
        accuracy.value().trim().parse().ok()
    }

    /// Whether the operation can run. It cannot if a grid file is missing.
    #[must_use]
    pub const fn is_usable(&self) -> bool {
        self.runnable.is_some()
    }

    /// The grids of the operation that are not there.
    #[must_use]
    pub fn missing_grids(&self, context: &Context) -> Vec<String> {
        let names = grid_names(&self.operation).into_iter();
        names.filter(|name| !context.has_grid(name)).collect()
    }

    /// Does not touch the counter of an `Arc`, which would slow down several threads.
    fn transform(&self, is_forward: bool, coord: Coord) -> Result<Coord, TransformError> {
        let operation = self.runnable.as_ref();
        let operation = operation.ok_or(TransformError::NoOperation)?;
        let t = self.epoch.unwrap_or(coord.t);
        let coord = Coord { t, ..coord };
        if is_forward {
            operation.forward(coord)
        } else {
            operation.inverse(coord)
        }
    }

    fn runnable(&self) -> Option<Arc<dyn Operation>> {
        let operation = Arc::clone(self.runnable.as_ref()?);
        Some(match self.epoch {
            Some(epoch) => Arc::new(AtEpoch { operation, epoch }),
            None => operation,
        })
    }
}

/// Tells the planner which grids are there.
fn grid_check(context: &Context) -> impl Fn(&str) -> bool + Send + Sync + 'static {
    let context = context.clone();
    move |name| context.has_grid(name)
}

/// Creates what runs an operation, and its PROJ string.
fn create(
    context: &Context,
    operation: &CoordinateOperation,
    force_over: bool,
) -> (Option<String>, Option<Arc<ProjOperation>>) {
    let Ok(definition) = operation.to_proj_string(&ProjStringOptions::new()) else {
        return (None, None);
    };
    let runnable = if force_over {
        // General parameters of a pipeline hold for all of its steps.
        const PIPELINE: &str = "+proj=pipeline";
        let text = match definition.strip_prefix(PIPELINE) {
            Some(steps) => format!("{PIPELINE} +over{steps}"),
            None => format!("{definition} +over"),
        };
        ProjOperation::with_resources(&text, context)
    } else {
        ProjOperation::with_resources(&definition, context)
    };
    // With the network, a missing grid shows only at the first point.
    let runnable = runnable.ok().filter(|_| {
        let has_network = context.uses_network();
        !has_network
            || grid_names(operation)
                .iter()
                .all(|name| context.can_use_grid(name))
    });
    (Some(definition), runnable.map(Arc::new))
}

/// An operation whose coordinates all have the same time.
#[derive(Debug)]
struct AtEpoch {
    operation: Arc<ProjOperation>,
    epoch: f64,
}

impl AtEpoch {
    const fn at_epoch(&self, coord: Coord) -> Coord {
        Coord {
            t: self.epoch,
            ..coord
        }
    }
}

impl Operation for AtEpoch {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.operation.forward(self.at_epoch(coord))
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.operation.inverse(self.at_epoch(coord))
    }

    fn has_inverse(&self) -> bool {
        self.operation.has_inverse()
    }

    fn input_units(&self) -> IoUnits {
        self.operation.input_units()
    }

    fn output_units(&self) -> IoUnits {
        self.operation.output_units()
    }
}

/// A batch is not completely transformed.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum BatchError {
    /// Some points failed. All others are transformed.
    #[error("{failed} points cannot be transformed")]
    Points {
        /// The number of points that failed.
        failed: usize,
        /// The reason, if it is the same for all of these points.
        reason: Option<TransformError>,
        /// How the batch was transformed.
        report: BatchReport,
    },
    /// The chosen backend cannot run the batch, and the CPU may not take over. All
    /// points are unchanged.
    #[error(transparent)]
    Compute(#[from] ComputeError),
}

impl BatchError {
    /// The `PROJ_ERR_*` value that upstream reports for the same failure.
    #[must_use]
    pub const fn upstream_code(&self) -> i32 {
        match self {
            Self::Points {
                reason: Some(reason),
                ..
            } => reason.upstream_code(),
            // `PROJ_ERR_COORD_TRANSFM`.
            Self::Points { .. } => 2048,
            // `PROJ_ERR_OTHER`, because upstream has no GPUs.
            Self::Compute(_) => 4096,
        }
    }
}

#[derive(Clone, Debug)]
enum Choice {
    /// The operation is used for all points, wherever they are.
    Single,
    /// The best operation is chosen for each point. The list is as long as the
    /// one of the operations.
    Several(Candidates),
}

/// Transforms coordinates from one CRS to another, or with one operation.
///
/// Coordinates have the axis order and the units of the CRSs, so `EPSG:4326`
/// means latitude and longitude in degrees. Use
/// [`Self::normalize_axis_order`] for longitude and latitude.
///
/// A transformer does not change after it is made, so threads can share it.
#[derive(Clone, Debug)]
pub struct Transformer {
    context: Context,
    operations: Vec<Arc<PlannedOperation>>,
    choice: Choice,
    force_over: bool,
}

impl Transformer {
    /// Finds the operations between two CRSs, with the usual options.
    ///
    /// The texts can be anything that [`Context::create_from_user_input`]
    /// reads as a CRS.
    ///
    /// # Errors
    /// As [`TransformerBuilder::between`].
    pub fn new(context: &Context, source: &str, target: &str) -> Result<Self, Error> {
        Self::builder(context).between(source, target)
    }

    /// Starts with the usual options.
    #[must_use]
    pub fn builder(context: &Context) -> TransformerBuilder {
        TransformerBuilder::new(context)
    }

    /// Reads one operation: a PROJ string, WKT, PROJJSON, or a code.
    ///
    /// # Errors
    /// Returns an error if the text is wrong, does not describe an operation,
    /// or describes one that cannot run.
    pub fn from_operation(context: &Context, text: &str) -> Result<Self, Error> {
        context.compute_settings()?;
        let operation = match context.create_from_user_input(text)? {
            UserObject::Operation(operation) => operation,
            UserObject::Transformation(operation) => CoordinateOperation::Transformation(operation),
            UserObject::Conversion(conversion) => CoordinateOperation::Conversion(
                projrs_core::conversion::ConversionOperation::new(conversion),
            ),
            _ => {
                return Err(Error::WrongObject {
                    expected: "coordinate operation",
                    text: text.to_owned(),
                });
            }
        };
        let definition = operation.to_proj_string(&ProjStringOptions::new())?;
        let runnable = ProjOperation::with_resources(&definition, context)?;
        let planned = PlannedOperation {
            operation,
            definition: Some(definition),
            runnable: Some(Arc::new(runnable)),
            epoch: None,
        };
        Ok(Self::single(context, Arc::new(planned), false))
    }

    fn single(context: &Context, operation: Arc<PlannedOperation>, force_over: bool) -> Self {
        Self {
            context: context.clone(),
            operations: vec![operation],
            choice: Choice::Single,
            force_over,
        }
    }

    /// The operations, in the order of the planner. An operation whose area of
    /// use crosses the antimeridian is there twice.
    pub fn operations(&self) -> impl ExactSizeIterator<Item = &PlannedOperation> {
        self.operations.iter().map(|operation| &**operation)
    }

    fn first(&self) -> Option<&PlannedOperation> {
        self.operations.first().map(|operation| &**operation)
    }

    /// The CRS of the input, if it is known.
    #[must_use]
    pub fn source_crs(&self) -> Option<&Crs> {
        self.first()?.operation.source_crs().map(|crs| &**crs)
    }

    /// The CRS of the output, if it is known.
    #[must_use]
    pub fn target_crs(&self) -> Option<&Crs> {
        self.first()?.operation.target_crs().map(|crs| &**crs)
    }

    /// Transforms a point.
    ///
    /// # Errors
    /// Returns an error if no operation can transform the point.
    pub fn transform(&self, direction: Direction, coord: Coord) -> Result<Coord, TransformError> {
        Ok(self.transform_with_operation(direction, coord)?.0)
    }

    /// Transforms a point, and says which operation did it.
    ///
    /// # Errors
    /// Returns an error if no operation can transform the point.
    pub fn transform_with_operation(
        &self,
        direction: Direction,
        coord: Coord,
    ) -> Result<(Coord, &PlannedOperation), TransformError> {
        let is_forward = direction == Direction::Forward;
        let (index, coord) = match &self.choice {
            Choice::Several(candidates) => candidates.transform(is_forward, coord)?,
            Choice::Single => {
                let first = self.first().ok_or(TransformError::NoOperation)?;
                (0, first.transform(is_forward, coord)?)
            }
        };
        let operation = self.operations.get(index);
        Ok((coord, operation.ok_or(TransformError::NoOperation)?))
    }

    /// The best operation for a point, or `None` if the point is outside all
    /// areas of use. The operation may be one that cannot run, because its grids
    /// are missing.
    ///
    /// Such operations are only in the list with
    /// [`TransformerBuilder::only_best`].
    ///
    /// Upstream: `proj_get_suggested_operation`.
    #[must_use]
    pub fn best_operation(&self, direction: Direction, coord: Coord) -> Option<&PlannedOperation> {
        let index = match &self.choice {
            Choice::Several(candidates) => {
                candidates.suggested(direction == Direction::Forward, coord)?
            }
            Choice::Single => 0,
        };
        self.operations.get(index).map(|operation| &**operation)
    }

    /// Transforms all points in place, with several threads or on a GPU.
    ///
    /// [`crate::ContextBuilder::compute`] chooses where. A point that fails gets
    /// infinite components, and the other points are still transformed. The report
    /// says what transformed the points, and why the CPU took over from a GPU.
    ///
    /// # Errors
    /// Returns an error if a point failed, or if the chosen backend cannot run the batch.
    pub fn transform_batch(
        &self,
        direction: Direction,
        coords: &mut [Coord],
    ) -> Result<BatchReport, BatchError> {
        let program = || self.program(direction);
        let transform = |coord| self.transform(direction, coord);
        let (report, failures) = self.context.engine().run(coords, &program, &transform)?;
        let Some((_, first)) = failures.first() else {
            return Ok(report);
        };
        let is_same = failures.iter().all(|(_, reason)| reason == first);
        Err(BatchError::Points {
            failed: failures.len(),
            reason: is_same.then_some(*first),
            report,
        })
    }

    /// The operation for a GPU, or why there is none.
    fn program(&self, direction: Direction) -> Result<Program, FallbackReason> {
        if matches!(self.choice, Choice::Several(_)) {
            return Err(FallbackReason::SeveralOperations);
        }
        let planned = self.first();
        let runnable = planned.and_then(|planned| planned.runnable.as_ref());
        // Without an operation, each point has its own error.
        let runnable = runnable.ok_or(FallbackReason::NoKernel { operation: "" })?;
        let program = runnable.program(direction == Direction::Forward);
        let mut program = program.map_err(|error| match error {
            NoProgram::NoKernel { operation } => FallbackReason::NoKernel { operation },
            NoProgram::Grids { problem } => FallbackReason::Grids { problem },
        })?;
        if let Some(epoch) = planned.and_then(|planned| planned.epoch) {
            program.push_front(OpCode::SetTime, &[epoch]);
        }
        Ok(program)
    }

    /// Goes there and back `count` times, and returns the distance to the start
    /// in metres, or in the units of the input if these are not angles.
    ///
    /// # Errors
    /// Returns an error if the point cannot be transformed.
    pub fn round_trip(
        &self,
        direction: Direction,
        count: u32,
        coord: Coord,
    ) -> Result<f64, TransformError> {
        let mut last = coord;
        for _ in 0..count {
            last = self.transform(direction, last)?;
            last = self.transform(direction.opposite(), last)?;
        }
        if coord.has_nan() && last.x.is_nan() && last.y.is_nan() {
            return Ok(0.0);
        }
        let runnable = self.first().and_then(|first| first.runnable.as_ref());
        let horizontal = match runnable {
            Some(run) if units(run, direction) == IoUnits::Radians => {
                let ellipsoid = run.ellipsoid();
                Geodesic::new(ellipsoid.semi_major(), ellipsoid.flattening())
                    .lp_distance(coord, last)
            }
            _ => hypot(coord.x - last.x, coord.y - last.y),
        };
        Ok(hypot(horizontal, coord.z - last.z))
    }

    /// The area that a transformed area covers.
    ///
    /// Each edge gets `points` extra points, because a straight edge can become
    /// a curve; 21 is a good number. The heights of the area are only used if
    /// `has_height`.
    ///
    /// # Errors
    /// Returns an error if the area or the number of points is wrong, or if no
    /// point of the area can be transformed.
    pub fn transform_bounds(
        &self,
        direction: Direction,
        area: Bounds,
        has_height: bool,
        points: usize,
    ) -> Result<Bounds, Error> {
        let runnable = self.first().and_then(|first| first.runnable.as_ref());
        if matches!(self.choice, Choice::Single)
            && runnable.is_some_and(|runnable| runnable.name() == "noop")
        {
            return Ok(area);
        }
        let forward = |coord| self.transform(direction, coord);
        let inverse = |coord| self.transform(direction.opposite(), coord);
        BoundsTransform {
            forward: &forward,
            inverse: &inverse,
            input: self.axes(direction)?,
            output: self.axes(direction.opposite())?,
        }
        .transform(area, has_height, points)
    }

    /// The meaning of the coordinates that go in for `direction`.
    fn axes(&self, direction: Direction) -> Result<HorizontalAxes, Error> {
        let Some(first) = self.first() else {
            return Ok(HorizontalAxes::Other);
        };
        let crs = match direction {
            Direction::Forward => self.source_crs(),
            Direction::Inverse => self.target_crs(),
        };
        if matches!(crs, Some(Crs::Geodetic(crs)) if crs.is_geocentric()) {
            return Ok(HorizontalAxes::Geocentric);
        }
        // An operation without its grids has no units, but its CRSs have.
        let mut usable = self
            .operations
            .iter()
            .filter_map(|one| one.runnable.as_ref());
        let is_degrees = usable
            .next()
            .is_some_and(|runnable| units(runnable, direction) == IoUnits::Degrees);
        if !is_degrees {
            return Ok(HorizontalAxes::Other);
        }
        let is_longitude_first = match crs {
            Some(crs) => {
                let horizontal = match crs {
                    Crs::Compound(crs) => crs.components().first().map(|crs| &**crs),
                    _ => Some(crs),
                };
                let axes = horizontal
                    .and_then(Crs::coordinate_system)
                    .map(CoordinateSystem::axes);
                axes.and_then(|axes| axes.first())
                    .map(|axis| matches!(axis.abbreviation(), "lon" | "Lon"))
            }
            None => first.definition().and_then(|text| order(text, direction)),
        };
        match is_longitude_first {
            Some(true) => Ok(HorizontalAxes::LongitudeLatitude),
            Some(false) => Ok(HorizontalAxes::LatitudeLongitude),
            None => Err(Error::InvalidBounds("the axis order is unknown")),
        }
    }

    /// Returns the transformer for longitude before latitude, and easting before
    /// northing.
    ///
    /// # Errors
    /// Returns an error if the CRSs of an operation are not known.
    pub fn normalize_axis_order(&self) -> Result<Self, Error> {
        let mut normalized = self.clone();
        for planned in &mut normalized.operations {
            let operation = planned.operation.normalize_axis_order()?;
            *planned = Arc::new(PlannedOperation::new(
                &self.context,
                operation,
                planned.epoch,
                self.force_over,
            ));
        }
        if let Choice::Several(candidates) = &mut normalized.choice {
            let planned = self.operations.iter().zip(&normalized.operations);
            for (candidate, (old, new)) in candidates.list.iter_mut().zip(planned) {
                let ends = [
                    (&mut candidate.source, old.operation.source_crs()),
                    (&mut candidate.target, old.operation.target_crs()),
                ];
                for (extent, crs) in ends {
                    if crs.is_some_and(|crs| crs.needs_axis_swap()) {
                        extent.min.swap(0, 1);
                        extent.max.swap(0, 1);
                        extent.longitude = match extent.longitude {
                            LongitudeAxis::None => LongitudeAxis::None,
                            LongitudeAxis::First => LongitudeAxis::Second,
                            LongitudeAxis::Second => LongitudeAxis::First,
                        };
                    }
                }
                candidate.operation = new.runnable();
            }
        }
        Ok(normalized)
    }
}

/// The units that go in for `direction`.
fn units(operation: &ProjOperation, direction: Direction) -> IoUnits {
    match direction {
        Direction::Forward => operation.input_units(),
        Direction::Inverse => operation.output_units(),
    }
}

/// Whether the input for `direction` of a PROJ string has the longitude first.
/// Only the usual pipelines are known.
fn order(definition: &str, direction: Direction) -> Option<bool> {
    let [longitude_first, latitude_first] = match direction {
        Direction::Forward => [
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad",
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad",
        ],
        Direction::Inverse => [
            "+step +proj=unitconvert +xy_in=rad +xy_out=deg",
            "+step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1",
        ],
    };
    let is = |part: &str| match direction {
        Direction::Forward => definition.starts_with(part),
        Direction::Inverse => definition.ends_with(part),
    };
    if is(longitude_first) {
        Some(true)
    } else if is(latitude_first) {
        Some(false)
    } else {
        None
    }
}

impl Operation for Transformer {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.transform(Direction::Forward, coord)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.transform(Direction::Inverse, coord)
    }

    fn has_inverse(&self) -> bool {
        let mut usable = self
            .operations
            .iter()
            .filter_map(|one| one.runnable.as_ref());
        usable.any(|operation| operation.has_inverse())
    }

    fn input_units(&self) -> IoUnits {
        let first = self.first().and_then(|first| first.runnable.as_ref());
        first.map_or(IoUnits::Any, |first| first.input_units())
    }

    fn output_units(&self) -> IoUnits {
        let first = self.first().and_then(|first| first.runnable.as_ref());
        first.map_or(IoUnits::Any, |first| first.output_units())
    }
}
