//! Map projections.

mod aea;
mod aeqd;
mod cass;
mod col_urban;
mod eqc;
mod eqearth;
mod laea;
mod lcc;
mod merc;
mod omerc;
mod somerc;
mod stere;
mod sterea;
mod tmerc;

pub use aea::AlbersEqualArea;
pub use aeqd::AzimuthalEquidistant;
pub use cass::Cassini;
pub use col_urban::ColombiaUrban;
pub use eqc::EquidistantCylindrical;
pub use eqearth::EqualEarth;
pub use laea::LambertAzimuthalEqualArea;
pub use lcc::LambertConformalConic;
pub use merc::{Mercator, MercatorScale};
pub use omerc::ObliqueMercator;
pub use somerc::SwissObliqueMercator;
pub use stere::Stereographic;
pub use sterea::ObliqueStereographicAlternative;
pub use tmerc::{TransverseMercator, TransverseMercatorAlgorithm};

use projrs_core::device_program::{OpCode, Program, ProjectionKind};
use projrs_core::{Coord, TransformError};

use crate::OperationError;
use crate::registry::RegisteredOperation;
use crate::step::{Kernel, NoProgram, Setup, Units};

/// The projections that `+proj` can name.
pub(crate) const OPERATIONS: &[RegisteredOperation] = &[
    RegisteredOperation::new("aea", "Albers Equal Area", aea::create),
    RegisteredOperation::new("aeqd", "Azimuthal Equidistant", aeqd::create),
    RegisteredOperation::new("cass", "Cassini", cass::create),
    RegisteredOperation::new("col_urban", "Colombia Urban", col_urban::create),
    RegisteredOperation::new("eqc", "Equidistant Cylindrical (Plate Carree)", eqc::create),
    RegisteredOperation::new("eqearth", "Equal Earth", eqearth::create),
    RegisteredOperation::new("laea", "Lambert Azimuthal Equal Area", laea::create),
    RegisteredOperation::new("leac", "Lambert Equal Area Conic", aea::create_leac),
    RegisteredOperation::new(
        "etmerc",
        "Extended Transverse Mercator",
        tmerc::create_etmerc,
    ),
    RegisteredOperation::new("lcc", "Lambert Conformal Conic", lcc::create),
    RegisteredOperation::new("merc", "Mercator", merc::create),
    RegisteredOperation::new("omerc", "Oblique Mercator", omerc::create),
    RegisteredOperation::new("somerc", "Swiss. Obl. Mercator", somerc::create),
    RegisteredOperation::new("stere", "Stereographic", stere::create),
    RegisteredOperation::new(
        "sterea",
        "Oblique Stereographic Alternative",
        sterea::create,
    ),
    RegisteredOperation::new("tmerc", "Transverse Mercator", tmerc::create),
    RegisteredOperation::new("ups", "Universal Polar Stereographic", stere::create_ups),
    RegisteredOperation::new(
        "utm",
        "Universal Transverse Mercator (UTM)",
        tmerc::create_utm,
    ),
    RegisteredOperation::new(
        "webmerc",
        "Web Mercator / Pseudo Mercator",
        merc::create_web_mercator,
    ),
];

/// The mathematical part of a map projection.
///
/// Longitudes are relative to the central meridian, and plane coordinates are
/// relative to the semi-major axis, without false easting or northing.
pub trait Projection: Send + Sync + std::fmt::Debug {
    /// Projects longitude and latitude to `(x, y)`.
    ///
    /// # Errors
    /// Returns an error if the point is outside the projection domain.
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError>;

    /// Converts `(x, y)` back to longitude and latitude.
    ///
    /// # Errors
    /// Returns an error if the point is outside the projection domain.
    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError>;

    /// Whether [`Projection::unproject`] is available.
    fn has_inverse(&self) -> bool {
        true
    }

    /// The formulas and parameters for a device, or `None` if a device cannot run
    /// this projection. They are for both directions.
    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        None
    }
}

/// A projection as a kernel. It keeps `z` and `t`.
#[derive(Debug)]
pub(crate) struct PlaneKernel<P>(pub(crate) P);

impl<P: Projection> Kernel for PlaneKernel<P> {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let (x, y) = self.0.project(coord.x, coord.y)?;
        Ok(Coord { x, y, ..coord })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let (x, y) = self.0.unproject(coord.x, coord.y)?;
        Ok(Coord { x, y, ..coord })
    }

    fn has_inverse(&self) -> bool {
        self.0.has_inverse()
    }

    fn write_program(&self, is_forward: bool, program: &mut Program) -> Result<(), NoProgram> {
        let (kind, parameters) = self.0.device_form().ok_or_else(NoProgram::default)?;
        program.push(OpCode::Projection { kind, is_forward }, &parameters);
        Ok(())
    }
}

/// The setup of a projection that writes coordinates relative to the semi-major
/// axis. Nearly all projections use this.
pub(crate) fn relative_setup(projection: impl Projection + 'static) -> Setup {
    Setup::new(PlaneKernel(projection), Units::Radians, Units::Relative)
}

/// Checks a scale factor, as upstream does for `k_0`.
fn validate_scale(value: f64) -> Result<f64, OperationError> {
    if value > 0.0 {
        Ok(value)
    } else {
        Err(OperationError::InvalidParameter {
            parameter: "k_0",
            value,
            requirement: "must be positive",
        })
    }
}

/// Checks the latitude of origin, as upstream does for `lat_0`.
fn validate_origin_latitude(value: f64) -> Result<f64, OperationError> {
    if value.abs() <= std::f64::consts::FRAC_PI_2 {
        Ok(value)
    } else {
        Err(OperationError::InvalidParameter {
            parameter: "lat_0",
            value,
            requirement: "must be between -90° and 90°",
        })
    }
}

/// The error for a projection that has no formulas for a sphere.
fn needs_eccentricity() -> OperationError {
    OperationError::InvalidParameter {
        parameter: "es",
        value: 0.0,
        requirement: "must not be zero",
    }
}
