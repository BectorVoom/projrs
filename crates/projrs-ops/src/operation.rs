// Upstream: PROJ/src/init.cpp
// Upstream: PROJ/src/create.cpp
// Upstream: PROJ/src/datum_set.cpp
// Upstream: PROJ/src/trans.cpp

//! Creating an operation from a PROJ string.

use std::sync::Arc;

use projrs_core::datum::PROJ_DATUMS;
use projrs_core::device_program::{OpCode, Program};
use projrs_core::proj_string::definition_words;
use projrs_core::sexagesimal::leading_number;
use projrs_core::triangulation::TriangleTables;
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::{Coord, Ellipsoid, IoUnits, Operation, TransformError};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles};

use crate::OperationError;
use crate::conversion::Cartesian;
use crate::frame::{Frame, read_ellipsoid};
use crate::parameters::{Parameters, invalid_text};
use crate::pipeline::{Stacks, create_pipeline, is_pipeline};
use crate::projection::{PlaneKernel, Projection};
use crate::registry::find_operation;
use crate::step::{Action, DatumShift, Extras, Kernel, NoProgram, Setup, Step, Units};
use crate::transformation::{HorizontalGridShift, VerticalGridShift};

/// Stops the search for old parameters in operations that stand for them.
const WITHOUT_EXTRAS: &str = "break_cs2cs_recursion";

/// What an operation can load while it is created.
pub trait Resources: Send + Sync {
    /// The parameters that `+init=name` stands for. `name` has the form
    /// `file:section`.
    ///
    /// # Errors
    /// Returns [`OperationError::ResourceNotFound`] if there is no such section.
    fn init_words(&self, name: &str) -> Result<Vec<String>, OperationError> {
        Err(OperationError::ResourceNotFound {
            name: name.to_owned(),
        })
    }

    /// The files with grids. Without them, only the grid `null` can be used.
    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(NoGridFiles::default())
    }

    /// Whether grids are opened for the first point instead of when the operation is
    /// created. A missing grid is an error of the point then.
    fn defers_grids(&self) -> bool {
        false
    }

    /// The object that a text such as `EPSG:2193` stands for, or `None` if it cannot be
    /// read. Without a catalog, only texts with the whole definition can be read.
    fn read_definition(&self, text: &str) -> Option<UserObject> {
        UserInputReader::new().read(text).ok()
    }

    /// Reads the triangulation in the content of a GeoPackage file. That needs a
    /// database library, so it is not possible by default.
    ///
    /// # Errors
    /// Returns a description of the problem.
    fn read_geopackage(&self, _content: &[u8]) -> Result<TriangleTables, String> {
        Err("GeoPackage files cannot be read".to_owned())
    }
}

/// Opens no file.
#[derive(Debug, Default)]
struct NoGridFiles(Arc<BlockCache>);

impl GridFiles for NoGridFiles {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        Err(GridError::NotFound {
            name: name.to_owned(),
        })
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.0
    }
}

/// Finds nothing, so only definitions without files work.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoResources;

impl Resources for NoResources {}

/// Facts about the place where a step is created.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Creation {
    /// The number of pipelines around the step.
    pub(crate) depth: usize,
}

/// A coordinate operation made from a PROJ string.
#[derive(Debug)]
pub struct ProjOperation(Step);

impl ProjOperation {
    /// Treats the angles that `ob_tran` writes around a geographic system as
    /// plane coordinates, so that `+x_0`, `+y_0`, and `+to_meter` apply to them.
    /// Other operations do not change. Upstream's `proj` does this.
    pub fn use_oblique_angles_as_plane(&mut self) {
        if self.name() == "ob_tran" && self.0.setup.output == Units::Any {
            self.0.setup.output = Units::Projected;
        }
    }

    /// Creates the operation of a PROJ string that needs no files.
    ///
    /// # Errors
    /// Returns an error if the string is wrong or needs a file.
    pub fn new(definition: &str) -> Result<Self, OperationError> {
        Self::with_resources(definition, &NoResources)
    }

    /// Creates the operation of a PROJ string.
    ///
    /// # Errors
    /// Returns an error if the string is wrong or a file is missing.
    pub fn with_resources(
        definition: &str,
        resources: &dyn Resources,
    ) -> Result<Self, OperationError> {
        let words = definition_words(definition);
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        create_step(&words, resources, Creation::default()).map(Self)
    }

    /// The parameters of a PROJ string that is no pipeline, with the defaults
    /// that are added to them, and whether the operation reads them.
    ///
    /// Upstream prints this with `proj -v` (`pj_pr_list`).
    ///
    /// # Errors
    /// As [`Self::with_resources`].
    pub fn parameter_usage(
        definition: &str,
        resources: &dyn Resources,
    ) -> Result<Vec<(String, bool)>, OperationError> {
        let words = definition_words(definition);
        let mut words: Vec<_> = words.iter().map(String::as_str).collect();
        let init = words.iter().find_map(|word| word.strip_prefix("init="));
        let expansion = match init {
            Some(name) => resources.init_words(name)?,
            None => Vec::new(),
        };
        words.extend(expansion.iter().map(String::as_str));
        let mut parameters = Parameters::from_words(words.iter().copied());
        create_from_parameters(&mut parameters, &words, resources, Creation::default())?;
        let mut usage = parameters.usage();
        // `ob_tran` gives its parameters to the projection that it turns, which
        // reads more of them.
        if usage.iter().any(|(word, _)| word == "proj=ob_tran") {
            let inner: Vec<_> = words
                .iter()
                .filter(|word| !matches!(**word, "proj=ob_tran" | "inv"))
                .map(|word| match word.strip_prefix("o_proj=") {
                    Some(name) => format!("proj={name}"),
                    None => (*word).to_owned(),
                })
                .collect();
            let inner = Self::parameter_usage(&inner.join(" "), resources)?;
            for (word, is_used) in &mut usage {
                *is_used |= inner.iter().any(|(other, used)| *used && other == word);
            }
        }
        Ok(usage)
    }

    /// Creates the operation of a map projection.
    #[must_use]
    pub fn from_projection(projection: impl Projection + 'static, frame: Frame) -> Self {
        Self(Step {
            name: "projection",
            frame,
            setup: Setup::new(PlaneKernel(projection), Units::Radians, Units::Relative),
            extras: Extras::default(),
        })
    }

    /// The name of the operation, such as `utm` or `pipeline`.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.0.name
    }

    /// The ellipsoid of the operation.
    #[must_use]
    pub const fn ellipsoid(&self) -> &Ellipsoid {
        &self.0.frame.ellipsoid
    }

    /// One direction as instructions for a device.
    ///
    /// # Errors
    /// Returns an error if a step has no instructions.
    pub fn program(&self, is_forward: bool) -> Result<Program, NoProgram> {
        let mut program = Program::new();
        program.push(OpCode::PassNan, &[]);
        self.0.write_program(is_forward, &mut program)?;
        Ok(program)
    }

    pub(crate) const fn step(&self) -> &Step {
        &self.0
    }

    fn transform(&self, is_forward: bool, coord: Coord) -> Result<Coord, TransformError> {
        if coord.has_nan() {
            return Ok(Coord::NAN);
        }
        self.0.transform(is_forward, coord, &mut Stacks::default())
    }
}

impl Operation for ProjOperation {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.transform(true, coord)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.transform(false, coord)
    }

    fn has_inverse(&self) -> bool {
        self.0.has_direction(false)
    }

    fn input_units(&self) -> IoUnits {
        self.0.setup.input.into()
    }

    fn output_units(&self) -> IoUnits {
        self.0.setup.output.into()
    }
}

/// Creates one operation or pipeline from its words.
pub(crate) fn create_step(
    words: &[&str],
    resources: &dyn Resources,
    creation: Creation,
) -> Result<Step, OperationError> {
    let count = |start: &str| words.iter().filter(|word| word.starts_with(start)).count();
    let pipelines = words.iter().filter(|word| **word == "proj=pipeline");
    match pipelines.count() {
        0 if count("init=") > 1 => {
            return Err(OperationError::InvalidDefinition {
                problem: "more than one `init`",
            });
        }
        0 | 1 => {}
        _ => {
            return Err(OperationError::InvalidDefinition {
                problem: "a pipeline inside a pipeline",
            });
        }
    }
    if words.is_empty() {
        return Err(OperationError::MissingParameter { parameter: "proj" });
    }
    // Steps of a pipeline are expanded when they are created.
    let init = words.iter().find_map(|word| word.strip_prefix("init="));
    if let Some(name) = init.filter(|_| !is_pipeline(words)) {
        let expansion = resources.init_words(name)?;
        // The given parameters come first, so they win.
        let expansion = expansion.iter().map(String::as_str);
        let all: Vec<_> = words.iter().copied().chain(expansion).collect();
        return create_expanded(&all, resources, creation);
    }
    create_expanded(words, resources, creation)
}

fn create_expanded(
    words: &[&str],
    resources: &dyn Resources,
    creation: Creation,
) -> Result<Step, OperationError> {
    let mut parameters = Parameters::from_words(words.iter().copied());
    create_from_parameters(&mut parameters, words, resources, creation)
}

fn create_from_parameters(
    parameters: &mut Parameters,
    words: &[&str],
    resources: &dyn Resources,
    creation: Creation,
) -> Result<Step, OperationError> {
    let name = parameters.text("proj").map(str::to_owned);
    // Free text is not a PROJ string at all, as `createFromUserInput` reports
    // with a syntax error. A parameter list without `proj` misses an argument.
    let Some(name) = name else {
        if words.iter().any(|word| word.contains('=')) {
            return Err(OperationError::MissingParameter { parameter: "proj" });
        }
        return Err(OperationError::InvalidDefinition {
            problem: "not a list of parameters",
        });
    };
    let name = name.as_str();
    if name == "pipeline" {
        return create_pipeline(words, resources, creation);
    }
    let entry = find_operation(name).ok_or_else(|| OperationError::UnknownOperation {
        name: name.to_owned(),
    })?;
    add_default_ellipsoid(parameters);
    add_datum(parameters)?;
    let ellipsoid = match read_ellipsoid(parameters) {
        Ok(ellipsoid) => ellipsoid,
        Err(error) if entry.needs_ellipsoid => return Err(error),
        Err(_) => Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563)?,
    };
    let mut frame = Frame::read(parameters, ellipsoid)?;
    let setup = entry.create(parameters, &mut frame, resources)?;
    let extras = if parameters.has(WITHOUT_EXTRAS) {
        Extras::default()
    } else {
        create_extras(parameters, &setup, ellipsoid, resources, creation)?
    };
    Ok(Step {
        name: entry.name,
        frame,
        setup,
        extras,
    })
}

/// An operation without the changes that all share, for use inside another one.
pub(crate) struct Part {
    pub(crate) kernel: Box<dyn Kernel>,
    /// Units that the kernel reads in the forward direction.
    pub(crate) input: Units,
    /// Units that the kernel writes in the forward direction.
    pub(crate) output: Units,
}

/// Creates an operation from the words of another one that contains it.
pub(crate) fn create_part(
    words: &[String],
    resources: &dyn Resources,
) -> Result<Part, OperationError> {
    let words = [WITHOUT_EXTRAS]
        .into_iter()
        .chain(words.iter().map(String::as_str));
    let words: Vec<_> = words.collect();
    let step = create_step(&words, resources, Creation::default())?;
    match step.setup.action {
        Action::Calculate(kernel) => Ok(Part {
            kernel,
            input: step.setup.input,
            output: step.setup.output,
        }),
        Action::Push(_) | Action::Pop(_) => Err(OperationError::InvalidDefinition {
            problem: "a stack step cannot be a part of another operation",
        }),
    }
}

fn add_default_ellipsoid(parameters: &mut Parameters) {
    const KEYS: [&str; 9] = ["no_defs", "datum", "ellps", "a", "b", "rf", "f", "e", "es"];
    if !KEYS.iter().any(|key| parameters.is_given(key)) {
        parameters.push("ellps=GRS80");
    }
}

/// Adds the ellipsoid and the datum shift of `+datum`.
fn add_datum(parameters: &mut Parameters) -> Result<(), OperationError> {
    let Some(name) = parameters.text("datum") else {
        return Ok(());
    };
    let known = PROJ_DATUMS.iter().find(|datum| datum.id == name);
    let datum = known.ok_or_else(|| invalid_text("datum", name))?;
    parameters.push(&format!("ellps={}", datum.ellipsoid));
    parameters.push(datum.definition);
    Ok(())
}

/// Creates the changes for the parameters that `cs2cs` always had
/// (`cs2cs_emulation_setup`).
fn create_extras(
    parameters: &Parameters,
    setup: &Setup,
    ellipsoid: Ellipsoid,
    resources: &dyn Resources,
    creation: Creation,
) -> Result<Extras, OperationError> {
    let mut extras = Extras::default();
    let create = |definition: &str| {
        let words = [WITHOUT_EXTRAS].into_iter().chain(definition.split(' '));
        let words: Vec<_> = words.collect();
        match create_step(&words, resources, creation)?.setup.action {
            Action::Calculate(kernel) => Ok(kernel),
            Action::Push(_) | Action::Pop(_) => Err(OperationError::InvalidDefinition {
                problem: "a stack step cannot stand for a parameter",
            }),
        }
    };
    if let Some(axis) = parameters.text("axis")
        && !setup.skips_finish
    {
        extras.axis_swap = Some(create(&format!("proj=axisswap axis={axis}"))?);
    }
    // An empty list of grids is no shift.
    let grid_names = |key| {
        let names = parameters.text(key).filter(|names| !names.is_empty());
        names.filter(|_| !parameters.has("disable_grid_presence_check"))
    };
    if let Some(names) = grid_names("geoidgrids") {
        extras.geoid_shift = Some(Box::new(VerticalGridShift::from_geoid(names, resources)?));
    }
    if let Some(names) = grid_names("nadgrids") {
        extras.grid_shift = Some(Box::new(HorizontalGridShift::new(names, resources)?));
    }
    let helmert = if extras.grid_shift.is_some() {
        None
    } else {
        parameters.text("towgs84")
    };
    let mut changes_ellipsoid = false;
    let mut shift: Option<Box<dyn Kernel>> = None;
    if let Some(values) = helmert {
        let is_zero = |value: &str| leading_number(value).0 == 0.0;
        if values.split(',').take(7).all(is_zero) {
            let is_wgs84 = (ellipsoid.semi_major() - 6_378_137.0).abs() < 1e-8
                && (ellipsoid.eccentricity_squared() - 0.006_694_379_990_141_3).abs() < 1e-15;
            changes_ellipsoid = !is_wgs84;
        } else {
            shift = Some(create(&format!(
                "proj=helmert exact towgs84={values} convention=position_vector"
            ))?);
        }
    }
    let local = Cartesian::new(&ellipsoid);
    if setup.is_geocentric {
        extras.geocentric = Some(local);
    }
    if shift.is_some() || changes_ellipsoid && !setup.is_geocentric {
        let wgs84 = Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563)?;
        extras.datum_shift = Some(DatumShift {
            local,
            // Upstream does not create this for `geocent`.
            wgs84: (!setup.is_geocentric).then(|| Cartesian::new(&wgs84)),
            helmert: shift,
        });
    }
    Ok(extras)
}
