// Upstream: PROJ/src/iso19111/operation/parammappings.cpp
// Upstream: PROJ/src/iso19111/operation/esriparammappings.cpp
// Upstream: PROJ/src/iso19111/operation/oputils.cpp

//! Finds the names that a method or parameter has in each text format.

use super::codes;
use super::esri_table::ESRI_METHODS;
use super::mapping_table::{METHOD_CODES, OTHER_METHODS, PARAMETER_CODES, PROJECTION_METHODS};
use super::{OperationMethod, OperationParameter};
use crate::metadata::{canonicalize_name, is_equivalent_name};
use crate::unit::UnitKind;

/// The names of one parameter of a method.
#[derive(Debug, PartialEq)]
pub struct ParameterMapping {
    /// The name in WKT 2.
    pub wkt2_name: &'static str,
    /// The EPSG code, or 0.
    pub epsg_code: i32,
    /// The name in WKT 1.
    pub wkt1_name: Option<&'static str>,
    /// The kind of unit that the value has.
    pub kind: UnitKind,
    /// The key in PROJ strings.
    pub proj_name: Option<&'static str>,
}

/// The names of a method and its parameters.
#[derive(Debug, PartialEq)]
pub struct MethodMapping {
    /// The name in WKT 2.
    pub wkt2_name: &'static str,
    /// The EPSG code, or 0.
    pub epsg_code: i32,
    /// The name in WKT 1.
    pub wkt1_name: Option<&'static str>,
    /// The value of `proj` in PROJ strings. `None` if PROJ has no such method.
    pub proj_name: Option<&'static str>,
    /// More text that the PROJ string needs, such as `axis=wsu`.
    pub proj_extra: Option<&'static str>,
    /// The parameters, in order.
    pub parameters: &'static [&'static ParameterMapping],
}

impl MethodMapping {
    /// All projection methods.
    #[must_use]
    pub fn projections() -> &'static [Self] {
        &PROJECTION_METHODS
    }

    /// The methods that are not map projections.
    #[must_use]
    pub fn others() -> &'static [Self] {
        &OTHER_METHODS
    }

    /// The projection method with an EPSG code.
    #[must_use]
    pub fn from_code(code: i32) -> Option<&'static Self> {
        PROJECTION_METHODS
            .iter()
            .find(|mapping| mapping.epsg_code == code)
    }

    /// The method with a name in WKT 2.
    #[must_use]
    pub fn from_wkt2_name(name: &str) -> Option<&'static Self> {
        PROJECTION_METHODS
            .iter()
            .chain(&OTHER_METHODS)
            .find(|mapping| is_equivalent_name(mapping.wkt2_name, name))
    }

    /// The projection method with a name in WKT 1.
    #[must_use]
    pub fn from_wkt1_name(name: &str) -> Option<&'static Self> {
        // OGC 12-063r5 C.4.2 allows this unusual name.
        if starts_with_ignore_case(name, "UTM zone") {
            return Self::from_code(codes::METHOD_TRANSVERSE_MERCATOR);
        }
        PROJECTION_METHODS.iter().find(|mapping| {
            mapping
                .wkt1_name
                .is_some_and(|wkt1_name| is_equivalent_name(wkt1_name, name))
        })
    }

    /// The projection methods that share a value of `proj` in PROJ strings.
    pub fn from_proj_name(name: &str) -> impl Iterator<Item = &'static Self> {
        PROJECTION_METHODS
            .iter()
            .filter(move |mapping| mapping.proj_name == Some(name))
    }

    /// The projection method that has the code or the name of `method`.
    #[must_use]
    pub fn of(method: &OperationMethod) -> Option<&'static Self> {
        let code = method.epsg_code();
        let name = method.properties().name();
        PROJECTION_METHODS.iter().find(|mapping| {
            code == Some(mapping.epsg_code) || is_equivalent_name(mapping.wkt2_name, name)
        })
    }

    /// Some methods have different codes for a sphere and for an ellipsoid.
    /// Returns the one that fits.
    pub(crate) fn for_shape(&'static self, is_sphere: bool) -> &'static Self {
        const PAIRS: [(i32, i32); 3] = [
            (
                codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA_SPHERICAL,
                codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA,
            ),
            (
                codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA_SPHERICAL,
                codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA,
            ),
            (
                codes::METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL,
                codes::METHOD_EQUIDISTANT_CYLINDRICAL,
            ),
        ];
        let code = self.epsg_code;
        PAIRS
            .iter()
            .find(|(sphere, ellipsoid)| code == *sphere || code == *ellipsoid)
            .and_then(|(sphere, ellipsoid)| {
                Self::from_code(if is_sphere { *sphere } else { *ellipsoid })
            })
            .unwrap_or(self)
    }

    /// The names of one of the parameters.
    ///
    /// A code is the best match, then a name, then a name with the same
    /// meaning, such as `Easting at false origin` for `False easting`.
    #[must_use]
    pub fn parameter(&self, parameter: &OperationParameter) -> Option<&'static ParameterMapping> {
        let find = |is_match: &dyn Fn(&ParameterMapping) -> bool| {
            self.parameters
                .iter()
                .copied()
                .find(|mapping| is_match(mapping))
        };
        let code = parameter.epsg_code();
        let name = parameter.properties().name();
        find(&|mapping| code == Some(mapping.epsg_code))
            .or_else(|| find(&|mapping| is_equivalent_name(mapping.wkt2_name, name)))
            .or_else(|| find(&|mapping| are_equivalent_parameters(mapping.wkt2_name, name)))
    }

    /// The names of the parameter with a name in WKT 1.
    #[must_use]
    pub fn parameter_from_wkt1_name(&self, name: &str) -> Option<&'static ParameterMapping> {
        self.parameters.iter().copied().find(|mapping| {
            mapping.wkt1_name.is_some_and(|wkt1_name| {
                is_equivalent_name(wkt1_name, name) || are_equivalent_parameters(wkt1_name, name)
            })
        })
    }
}

/// The value that Esri gives to a parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EsriValue {
    /// The value always comes from the definition.
    Required,
    /// The value to use if the definition has none.
    Default(&'static str),
    /// The only value that fits the method.
    Fixed(&'static str),
}

/// The names of one parameter in the WKT of Esri.
#[derive(Debug, PartialEq)]
pub struct EsriParameter {
    /// The name that Esri uses.
    pub esri_name: &'static str,
    /// The name in WKT 2. `None` if only Esri has the parameter.
    pub wkt2_name: Option<&'static str>,
    /// The EPSG code, or 0.
    pub epsg_code: i32,
    /// Where the value comes from.
    pub value: EsriValue,
}

/// The names of a method in the WKT of Esri.
#[derive(Debug, PartialEq)]
pub struct EsriMethod {
    /// The name that Esri uses.
    pub esri_name: &'static str,
    /// The name in WKT 2.
    pub wkt2_name: &'static str,
    /// The EPSG code, or 0.
    pub epsg_code: i32,
    /// The parameters, in order.
    pub parameters: &'static [EsriParameter],
}

impl EsriMethod {
    /// All methods.
    #[must_use]
    pub fn all() -> &'static [Self] {
        &ESRI_METHODS
    }

    /// The methods with a name that Esri uses. Case matters little: names are
    /// compared as in WKT.
    pub fn from_name(name: &str) -> impl Iterator<Item = &'static Self> {
        ESRI_METHODS
            .iter()
            .filter(move |method| method.esri_name.eq_ignore_ascii_case(name))
    }
}

/// The EPSG name of a method.
#[must_use]
pub fn method_name(code: i32) -> Option<&'static str> {
    name_of(&METHOD_CODES, code)
}

/// The EPSG name of a parameter.
#[must_use]
pub fn parameter_name(code: i32) -> Option<&'static str> {
    name_of(&PARAMETER_CODES, code)
}

pub(super) fn method_code(name: &str) -> Option<i32> {
    code_of(&METHOD_CODES, name)
}

pub(super) fn parameter_code(name: &str) -> Option<i32> {
    code_of(&PARAMETER_CODES, name)
}

fn name_of(table: &[(&'static str, i32)], code: i32) -> Option<&'static str> {
    let (name, _) = table.iter().find(|(_, other)| *other == code)?;
    Some(name)
}

fn code_of(table: &[(&'static str, i32)], name: &str) -> Option<i32> {
    let (_, code) = table
        .iter()
        .find(|(other, _)| is_equivalent_name(name, other))?;
    Some(*code)
}

pub(super) fn starts_with_ignore_case(text: &str, prefix: &str) -> bool {
    text.as_bytes()
        .get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes()))
}

/// Names of parameters with the same meaning in different methods.
const EQUIVALENT_PARAMETERS: [&[&str]; 12] = [
    &["latitude_of_point_1", "Latitude_Of_1st_Point"],
    &["longitude_of_point_1", "Longitude_Of_1st_Point"],
    &["latitude_of_point_2", "Latitude_Of_2nd_Point"],
    &["longitude_of_point_2", "Longitude_Of_2nd_Point"],
    &["satellite_height", "height"],
    &[
        "False easting",
        "Easting at false origin",
        "Easting at projection centre",
    ],
    &[
        "False northing",
        "Northing at false origin",
        "Northing at projection centre",
    ],
    &[
        "Scale factor at natural origin",
        "scale_factor",
        "Scale factor on initial line",
        "Scale factor at projection centre",
        "Scale factor on pseudo standard parallel",
    ],
    &[
        "latitude_of_origin",
        "latitude_of_center",
        "Latitude of natural origin",
        "Latitude of false origin",
        "Latitude of projection centre",
        "Central_Parallel",
    ],
    &[
        "central_meridian",
        "longitude_of_center",
        "Longitude of natural origin",
        "Longitude of false origin",
        "Longitude of projection centre",
        "Longitude of origin",
    ],
    &["Azimuth of initial line", "Azimuth at projection centre"],
    &["pseudo_standard_parallel_1", "standard_parallel_1"],
];

/// Returns whether two different names mean the same parameter.
pub(crate) fn are_equivalent_parameters(a: &str, b: &str) -> bool {
    let (a, b) = (canonicalize_name(a), canonicalize_name(b));
    a != b
        && EQUIVALENT_PARAMETERS.iter().any(|names| {
            let contains = |name: &str| names.iter().any(|other| canonicalize_name(other) == name);
            contains(&a) && contains(&b)
        })
}
