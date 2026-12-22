// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/parametervalue.cpp
// Upstream: PROJ/src/iso19111/operation/oputils.cpp

use super::{codes, mapping};
use crate::metadata::{Identifier, is_equivalent_name};
use crate::number_format::leading_integer;
use crate::object::{Criterion, ObjectProperties};
use crate::unit::{Measure, UnitOfMeasure};

/// Values that differ relatively by this much still count as equivalent.
const MAX_RELATIVE_ERROR: f64 = 2e-10;

/// A method of an operation, such as `Transverse Mercator`.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationMethod {
    properties: ObjectProperties,
    approx: bool,
}

impl OperationMethod {
    /// Creates a method.
    #[must_use]
    pub const fn new(properties: ObjectProperties) -> Self {
        Self {
            properties,
            approx: false,
        }
    }

    /// Sets whether PROJ strings ask for the approximate form of the method.
    #[must_use]
    pub const fn with_approx(mut self, approx: bool) -> Self {
        self.approx = approx;
        self
    }

    /// Whether PROJ strings ask for the approximate form of the method.
    #[must_use]
    pub const fn is_approx(&self) -> bool {
        self.approx
    }

    /// The method with an EPSG code, if its name is known.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        Some(Self::new(known(mapping::method_name(code)?, code)))
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// The EPSG code. Without an identifier, the name decides.
    #[must_use]
    pub fn epsg_code(&self) -> Option<i32> {
        own_code(&self.properties).or_else(|| {
            let name = self.properties.name();
            mapping::method_code(name.strip_suffix(" (3D)").unwrap_or(name))
        })
    }
}

/// A parameter of a method, such as `False easting`.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationParameter {
    properties: ObjectProperties,
}

impl OperationParameter {
    /// Creates a parameter.
    #[must_use]
    pub const fn new(properties: ObjectProperties) -> Self {
        Self { properties }
    }

    /// The parameter with an EPSG code, if its name is known.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        Some(Self::new(known(mapping::parameter_name(code)?, code)))
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// The EPSG code. Without an identifier, the name decides.
    #[must_use]
    pub fn epsg_code(&self) -> Option<i32> {
        let name = self.properties.name();
        own_code(&self.properties)
            .or_else(|| mapping::parameter_code(name))
            .or_else(|| {
                if is_equivalent_name(name, "Latitude of origin") {
                    Some(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)
                } else if is_equivalent_name(name, "Scale factor") {
                    Some(codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN)
                } else {
                    None
                }
            })
    }

    /// Compares two parameters. Only [`Criterion::Strict`] needs the same name;
    /// otherwise the same EPSG code is enough.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.properties
            .is_equivalent_to(&other.properties, criterion)
            || criterion != Criterion::Strict
                && self.epsg_code().is_some()
                && self.epsg_code() == other.epsg_code()
    }
}

fn known(name: &str, code: i32) -> ObjectProperties {
    ObjectProperties::new(name).with_id(Identifier::new(Identifier::EPSG, code))
}

fn own_code(properties: &ObjectProperties) -> Option<i32> {
    properties.epsg_code().filter(|code| *code != 0)
}

/// Parameters whose value is the code of a CRS.
const CRS_CODE_PARAMETERS: [i32; 2] = [
    codes::PARAMETER_EPSG_CODE_FOR_INTERPOLATION_CRS,
    codes::PARAMETER_EPSG_CODE_FOR_HORIZONTAL_CRS,
];

/// Returns whether the value of a parameter is the EPSG code of a CRS.
pub(crate) fn is_crs_code_parameter(properties: &ObjectProperties) -> bool {
    CRS_CODE_PARAMETERS.iter().any(|code| {
        only_epsg_code(properties) == Some(*code)
            || mapping::parameter_name(*code) == Some(properties.name())
    })
}

/// The EPSG code, if it is the only identifier.
pub(crate) fn only_epsg_code(properties: &ObjectProperties) -> Option<i32> {
    match properties.identifiers() {
        [id] if id
            .code_space()
            .is_some_and(|space| space.eq_ignore_ascii_case(Identifier::EPSG)) =>
        {
            leading_integer(id.code())
        }
        _ => None,
    }
}

/// The value of a parameter.
#[derive(Clone, Debug, PartialEq)]
pub enum ParameterValue {
    /// A number with a unit.
    Measure(Measure),
    /// A text.
    Text(String),
    /// The name of a file, such as a grid.
    FileName(String),
    /// An integer.
    Integer(i32),
    /// Yes or no.
    Boolean(bool),
}

impl ParameterValue {
    /// The number, if the value is one.
    #[must_use]
    pub const fn as_measure(&self) -> Option<&Measure> {
        match self {
            Self::Measure(measure) => Some(measure),
            _ => None,
        }
    }

    /// Compares two values. Values of different kinds are never equivalent.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        match (self, other) {
            (Self::Measure(a), Self::Measure(b)) => {
                criterion.are_equivalent_within(a, b, MAX_RELATIVE_ERROR)
            }
            _ => self == other,
        }
    }
}

/// A parameter together with its value.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationParameterValue {
    /// The parameter.
    pub parameter: OperationParameter,
    /// Its value.
    pub value: ParameterValue,
}

impl OperationParameterValue {
    /// Compares two parameters and their values.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        if !self.parameter.is_equivalent_to(&other.parameter, criterion) {
            return false;
        }
        if self.value.is_equivalent_to(&other.value, criterion) {
            return true;
        }
        // Angles of oblique projections repeat after a full turn.
        criterion != Criterion::Strict
            && matches!(
                self.parameter.epsg_code(),
                Some(
                    codes::PARAMETER_AZIMUTH_PROJECTION_CENTRE
                        | codes::PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID
                )
            )
            && match (&self.value, &other.value) {
                (ParameterValue::Measure(a), ParameterValue::Measure(b)) => {
                    let in_turn = |angle: &Measure| {
                        (angle.convert_to(&UnitOfMeasure::DEGREE) + 360.0) % 360.0
                    };
                    let (a, b) = (in_turn(a), in_turn(b));
                    (a - b).abs() <= 1e-10 * a.abs()
                }
                _ => false,
            }
    }
}
