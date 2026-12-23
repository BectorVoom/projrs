use thiserror::Error;

use crate::coordinate_system::{AxisProblem, CoordinateSystemKind};
use crate::crs::CrsKind;
use crate::datum::EnsembleProblem;

/// Errors from creating core objects.
#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy, Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum CoreError {
    /// The areas of use of joined operations have nothing in common.
    #[error("the areas of use of the operations have nothing in common")]
    EmptyIntersection,
    /// The semi-major axis is not a positive finite number.
    #[error("semi-major axis {semi_major} must be positive and finite")]
    InvalidSemiMajorAxis {
        /// The rejected value, in metres.
        semi_major: f64,
    },
    /// The shape parameter does not describe an oblate ellipsoid or sphere.
    #[error("squared eccentricity {eccentricity_squared} must be in [0, 1)")]
    InvalidEccentricity {
        /// The squared eccentricity that resulted from the parameters.
        eccentricity_squared: f64,
    },
    /// A bound is NaN, or the southern bound is above the northern one.
    #[error("invalid bounding box: west {west}, south {south}, east {east}, north {north}")]
    InvalidBoundingBox {
        /// Western bound in degrees.
        west: f64,
        /// Southern bound in degrees.
        south: f64,
        /// Eastern bound in degrees.
        east: f64,
        /// Northern bound in degrees.
        north: f64,
    },
    /// The datums do not fit together.
    #[error("invalid datum ensemble: {problem}")]
    InvalidDatumEnsemble {
        /// The reason.
        problem: EnsembleProblem,
    },
    /// The axes do not fit the kind of coordinate system.
    #[error("invalid {} coordinate system: {problem}", kind.name())]
    InvalidCoordinateSystem {
        /// The kind that was requested.
        kind: CoordinateSystemKind,
        /// The reason.
        problem: AxisProblem,
    },
    /// The coordinate system does not fit the kind of CRS.
    #[error("a {} cannot have a {} coordinate system", crs.name(), system.name())]
    UnsuitableCoordinateSystem {
        /// The kind of CRS.
        crs: CrsKind,
        /// The kind of coordinate system.
        system: CoordinateSystemKind,
    },
    /// The datum ensemble contains datums of the wrong kind.
    #[error("a {} cannot use this datum ensemble", crs.name())]
    UnsuitableDatumEnsemble {
        /// The kind of CRS.
        crs: CrsKind,
    },
    /// A compound CRS needs at least two components.
    #[error("a compound CRS needs at least 2 components, not {count}")]
    TooFewComponents {
        /// The number of components.
        count: usize,
    },
    /// The components of a compound CRS do not fit together.
    #[error("a compound CRS cannot combine a {} and a {}", first.name(), second.name())]
    UnsuitableComponents {
        /// The kind of the first component.
        first: CrsKind,
        /// The kind of the second component.
        second: CrsKind,
    },
    /// The height of a compound CRS refers to another geographic CRS.
    #[error("the geographic CRS of the height differs from that of the horizontal part")]
    DifferentGeographicCrs,
    /// The axes of this kind of CRS have no order to reverse.
    #[error("the axis order of a {} cannot be reversed", crs.name())]
    NoAxisOrder {
        /// The kind of CRS.
        crs: CrsKind,
    },
    /// The projection method has no known EPSG code.
    #[error("unknown projection method EPSG:{code}")]
    UnknownMethod {
        /// The code.
        code: i32,
    },
    /// The number of parameter values does not fit the method.
    #[error("expected {expected} parameter values, got {actual}")]
    WrongParameterCount {
        /// The number that the method needs.
        expected: usize,
        /// The number that was given.
        actual: usize,
    },
    /// There is no such UTM zone.
    #[error("UTM zone {zone} must be in 1..=60")]
    InvalidUtmZone {
        /// The rejected zone.
        zone: u32,
    },
    /// The transformation does not work between these kinds of CRS.
    #[error("no Helmert transformation from a {} to a {}", source_crs.name(), target_crs.name())]
    UnsuitableTransformation {
        /// The kind of the source CRS.
        source_crs: CrsKind,
        /// The kind of the target CRS.
        target_crs: CrsKind,
    },
    /// The CRS does not contain a geodetic CRS.
    #[error("a {} contains no geodetic CRS", crs.name())]
    NoGeodeticCrs {
        /// The kind of CRS.
        crs: CrsKind,
    },
    /// A conversion was to follow a projection, but there is none.
    #[error("a {} contains no projected CRS", crs.name())]
    NotProjected {
        /// The kind of the CRS.
        crs: CrsKind,
    },
    /// The base of a 3D projection is of another kind.
    #[error("the base CRS is not a geographic 3D CRS")]
    NotGeographic3d,
    /// A dynamic CRS has no coordinate epoch.
    #[error("a dynamic CRS needs a coordinate epoch")]
    MissingEpoch,
    /// A static CRS has a coordinate epoch.
    #[error("a static CRS takes no coordinate epoch")]
    UnexpectedEpoch,
    /// The parts of a coordinate operation do not fit together.
    #[error("invalid coordinate operation: {reason}")]
    InvalidOperation {
        /// The reason.
        reason: &'static str,
    },
    /// The text format cannot hold the object.
    #[error("cannot write this object: {problem}")]
    CannotExport {
        /// The reason.
        problem: ExportProblem,
    },
}

/// Why a text format cannot hold an object.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[non_exhaustive]
pub enum ExportProblem {
    /// WKT 1 has no such objects.
    #[error("it needs WKT 2")]
    NeedsWkt2,
    /// WKT 2 has had such objects only since 2019.
    #[error("it needs WKT 2 from 2019")]
    NeedsWkt2_2019,
    /// WKT 1 has no geographic 3D CRS.
    #[error("WKT 1 has no geographic 3D CRS")]
    Geographic3d,
    /// WKT has had projected 3D CRSs only since 2019.
    #[error("a projected 3D CRS needs WKT 2 from 2019")]
    Projected3d,
    /// The WKT of Esri has no geocentric CRS.
    #[error("the WKT of Esri has no geocentric CRS")]
    GeocentricInEsriWkt,
    /// WKT 1 allows only transformations to WGS 84.
    #[error("WKT 1 needs WGS 84 as the hub")]
    UnsuitableHub,
    /// The transformation has no parameters for `TOWGS84`.
    #[error("the transformation does not fit TOWGS84")]
    NoTowgs84,
    /// The projection method has no name in WKT 1.
    #[error("WKT 1 has no name for the method {name}")]
    UnsupportedMethod {
        /// The name of the method in WKT 2.
        name: &'static str,
    },
    /// WKT 1 needs 0 as the latitude of natural origin of this method.
    #[error("the latitude of natural origin must be 0")]
    LatitudeOfOrigin,
    /// A unit has no conversion factor.
    #[error("a unit has no conversion factor")]
    UnitWithoutFactor,
    /// WKT has no values for yes or no.
    #[error("a parameter is yes or no")]
    BooleanParameter,
    /// The CRS has no PROJ string form.
    #[error("this CRS cannot be written as a PROJ string")]
    UnsupportedCrs,
    /// The conversion method has no PROJ string form.
    #[error("this conversion cannot be written as a PROJ string")]
    UnsupportedConversion,
}

impl From<ExportProblem> for CoreError {
    fn from(problem: ExportProblem) -> Self {
        Self::CannotExport { problem }
    }
}

/// Errors from transforming one coordinate.
///
/// The type is `Copy` and never allocates, because it is created per point.
#[derive(Clone, Copy, Debug, Eq, Error, Hash, PartialEq)]
#[non_exhaustive]
pub enum TransformError {
    /// The input is not a valid coordinate, such as a latitude above 90°.
    #[error("invalid coordinate")]
    InvalidCoordinate,
    /// The point cannot be represented by the projection.
    #[error("point is outside the projection domain")]
    OutsideDomain,
    /// The operation works in one direction only.
    #[error("operation has no inverse")]
    NoInverse,
    /// Newton's method for the geographic latitude did not converge.
    #[error("latitude iteration did not converge")]
    LatitudeNotConverged,
    /// None of the operations between two CRSs can be used for the point.
    #[error("no operation can transform the point")]
    NoOperation,
    /// The iteration for the inverse of a polynomial did not converge.
    #[error("polynomial iteration did not converge")]
    PolynomialNotConverged,
    /// No grid of the operation covers the point.
    #[error("point is outside the grids")]
    OutsideGrid,
    /// The grid has no values around the point.
    #[error("the grid has no value at the point")]
    GridWithoutValue,
    /// An iteration of a grid operation did not converge.
    #[error("grid iteration did not converge")]
    GridNotConverged,
    /// The operation depends on time, but the point has none.
    #[error("the point needs a time")]
    MissingTime,
    /// A grid file is missing, damaged, or not usable for the operation.
    #[error("a grid file cannot be used")]
    UnusableGrid,
    /// Part of a remote grid could not be loaded.
    #[error("a remote grid cannot be read")]
    NetworkFailure,
}

impl TransformError {
    /// The `PROJ_ERR_*` value that upstream reports for the same failure.
    #[must_use]
    pub const fn upstream_code(self) -> i32 {
        match self {
            Self::InvalidCoordinate => 2049,
            Self::OutsideDomain => 2050,
            Self::NoOperation => 2051,
            Self::NoInverse => 4098,
            // Upstream reports `PROJ_ERR_INVALID_OP_ILLEGAL_ARG_VALUE` here,
            // not `PROJ_ERR_COORD_TRANSFM_NO_CONVERGENCE`.
            Self::LatitudeNotConverged => 1027,
            // `PROJ_ERR_COORD_TRANSFM`.
            Self::PolynomialNotConverged => 2048,
            Self::OutsideGrid => 2052,
            Self::GridWithoutValue => 2053,
            Self::GridNotConverged => 2054,
            Self::MissingTime => 2055,
            Self::UnusableGrid => 1029,
            Self::NetworkFailure => 4099,
        }
    }
}
