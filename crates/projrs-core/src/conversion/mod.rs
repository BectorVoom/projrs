// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Conversions and transformations that belong to the definition of a CRS.
//!
//! A conversion only holds data: a method and the values of its parameters. The
//! crates with the operations compute coordinates from it.

pub mod codes;
mod concatenated;
mod constructors;
mod coordinate_operation;
mod epochs;
mod equivalence;
mod esri_table;
mod grid_names;
mod input_time;
mod inverse_form;
mod inversion;
pub mod join;
mod mapping;
mod mapping_table;
mod normalize;
mod other_method;
mod parameter;
mod transformation;
mod validate;

pub use concatenated::{ConcatenatedOperation, fix_steps};
pub use constructors::{
    FalseCoordinates, MolodenskyParameters, NaturalOriginPoints, TimeDependentHelmert,
};
pub use coordinate_operation::{
    ConversionOperation, CoordinateOperation, ProjBasedOperation, operation_name,
};
pub(crate) use epochs::{
    Epochs, epochs_from_name, is_point_motion_method, missing_source_epoch, missing_target_epoch,
    missing_velocity_grid, point_motion_inverse, point_motion_name, proj4_point_motion,
    velocity_grid_file,
};
pub use grid_names::{GridAlternative, substitute_grid_names, substitute_velocity_grid};
pub(crate) use mapping::are_equivalent_parameters;
pub use mapping::{
    EsriMethod, EsriParameter, EsriValue, MethodMapping, ParameterMapping, method_name,
    parameter_name,
};
pub use parameter::{OperationMethod, OperationParameter, OperationParameterValue, ParameterValue};
pub(crate) use parameter::{is_crs_code_parameter, only_epsg_code};
pub(crate) use transformation::is_geographic_3d_to_height;
pub use transformation::{HelmertConvention, Transformation};

use std::sync::Arc;

use crate::crs::Crs;

use crate::CoreError;
use crate::metadata::{Identifier, is_equivalent_name};
use crate::number_format::leading_integer;
use crate::object::{ObjectDomain, ObjectProperties};
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

const UTM_SCALE_FACTOR: f64 = 0.9996;
const UTM_FALSE_EASTING: f64 = 500_000.0;
const UTM_SOUTH_FALSE_NORTHING: f64 = 10_000_000.0;

/// A method and the values of its parameters.
///
/// A conversion does not change the datum, so its parameters are exact.
#[derive(Clone, Debug, PartialEq)]
pub struct Conversion {
    properties: ObjectProperties,
    domains: Vec<ObjectDomain>,
    method: OperationMethod,
    values: Vec<OperationParameterValue>,
    interpolation_crs: Option<Arc<Crs>>,
}

impl Conversion {
    /// Creates a conversion with any method and parameters.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        method: OperationMethod,
        values: Vec<OperationParameterValue>,
    ) -> Self {
        Self {
            properties,
            domains: Vec::new(),
            method,
            values,
            interpolation_crs: None,
        }
    }

    /// Creates a conversion from the known names of a method. The values follow
    /// the order of [`MethodMapping::parameters`].
    ///
    /// If `properties` has no name, the conversion is named after the method.
    ///
    /// # Errors
    /// Returns an error if the number of values is wrong.
    pub fn from_mapping(
        properties: ObjectProperties,
        mapping: &MethodMapping,
        values: Vec<Measure>,
    ) -> Result<Self, CoreError> {
        if mapping.parameters.len() != values.len() {
            return Err(CoreError::WrongParameterCount {
                expected: mapping.parameters.len(),
                actual: values.len(),
            });
        }
        let with_code = |name: &str, code: i32| {
            let properties = ObjectProperties::new(name);
            if code == 0 {
                properties
            } else {
                properties.with_id(Identifier::new(Identifier::EPSG, code))
            }
        };
        let values = mapping
            .parameters
            .iter()
            .zip(values)
            .map(|(parameter, value)| OperationParameterValue {
                parameter: OperationParameter::new(with_code(
                    parameter.wkt2_name,
                    parameter.epsg_code,
                )),
                value: ParameterValue::Measure(value),
            })
            .collect();
        let properties = if properties.name().is_empty() {
            properties.with_name(mapping.wkt2_name)
        } else {
            properties
        };
        let method = OperationMethod::new(with_code(mapping.wkt2_name, mapping.epsg_code));
        Ok(Self::new(properties, method, values))
    }

    /// Creates a conversion with the EPSG code of a projection method.
    ///
    /// # Errors
    /// Returns an error if the method is unknown or the number of values is
    /// wrong.
    pub fn from_method_code(
        properties: ObjectProperties,
        code: i32,
        values: Vec<Measure>,
    ) -> Result<Self, CoreError> {
        let mapping = MethodMapping::from_code(code).ok_or(CoreError::UnknownMethod { code })?;
        Self::from_mapping(properties, mapping, values)
    }

    /// Creates an affine conversion of 2 axes from `A0`, `A1`, `A2`, `B0`,
    /// `B1`, and `B2`. `A0` and `B0` are lengths, the others are scales.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn affine(properties: ObjectProperties, values: [Measure; 6]) -> Result<Self, CoreError> {
        Self::affine_method(properties, "Affine parametric transformation", &values)
    }

    /// Creates an affine conversion of 3 axes from `A0` to `A3`, `B0` to `B3`,
    /// and `C0` to `C3`. `A0`, `B0`, and `C0` are lengths, the others are
    /// scales.
    ///
    /// # Errors
    /// Never, as long as the method is in the table of methods.
    pub fn affine_3d(
        properties: ObjectProperties,
        values: [Measure; 12],
    ) -> Result<Self, CoreError> {
        Self::affine_method(properties, "3D Affine parametric transformation", &values)
    }

    fn affine_method(
        properties: ObjectProperties,
        method: &str,
        values: &[Measure],
    ) -> Result<Self, CoreError> {
        let mapping = MethodMapping::from_wkt2_name(method).ok_or(CoreError::UnknownMethod {
            code: codes::METHOD_AFFINE_PARAMETRIC_TRANSFORMATION,
        })?;
        Self::from_mapping(properties, mapping, values.to_vec())
    }

    /// Creates the conversion of a UTM zone. Without a name in `properties`, it
    /// gets the name and code from EPSG.
    ///
    /// # Errors
    /// Returns an error if the zone is not in 1..=60.
    pub fn utm(properties: ObjectProperties, zone: u32, is_north: bool) -> Result<Self, CoreError> {
        if !(1..=60).contains(&zone) {
            return Err(CoreError::InvalidUtmZone { zone });
        }
        let properties = if properties.name().is_empty() {
            utm_properties(zone, is_north)
        } else {
            properties
        };
        let degrees = |value| Measure::new(value, UnitOfMeasure::DEGREE);
        let metres = |value| Measure::new(value, UnitOfMeasure::METRE);
        let northing = if is_north {
            0.0
        } else {
            UTM_SOUTH_FALSE_NORTHING
        };
        Self::from_method_code(
            properties,
            codes::METHOD_TRANSVERSE_MERCATOR,
            vec![
                degrees(0.0),
                degrees(f64::from(zone) * 6.0 - 183.0),
                Measure::new(UTM_SCALE_FACTOR, UnitOfMeasure::SCALE_UNITY),
                metres(UTM_FALSE_EASTING),
                metres(northing),
            ],
        )
    }

    /// Adds a use of the conversion.
    #[must_use]
    pub fn with_domain(mut self, domain: ObjectDomain) -> Self {
        self.domains.push(domain);
        self
    }

    /// Returns the conversion with another name. Identifiers, values, and
    /// uses stay the same.
    #[must_use]
    pub fn with_name(&self, name: &str) -> Self {
        let mut renamed = Self::new(
            self.properties.clone().with_name(name),
            self.method.clone(),
            self.values.clone(),
        );
        renamed.domains.clone_from(&self.domains);
        renamed
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// What the conversion is used for, and where.
    #[must_use]
    pub fn domains(&self) -> &[ObjectDomain] {
        &self.domains
    }

    /// Sets the CRS in which the parameters are interpolated.
    #[must_use]
    pub fn with_interpolation_crs(mut self, crs: Arc<Crs>) -> Self {
        self.interpolation_crs = Some(crs);
        self
    }

    /// The CRS in which the parameters are interpolated.
    #[must_use]
    pub const fn interpolation_crs(&self) -> Option<&Arc<Crs>> {
        self.interpolation_crs.as_ref()
    }

    /// `crs`, the interpolation CRS, as a parameter. There is none if the CRS
    /// has no EPSG code or a parameter for it exists.
    pub(crate) fn interpolation_parameter(
        &self,
        crs: Option<&Crs>,
    ) -> Option<OperationParameterValue> {
        let crs_code = crs?.properties().epsg_code()?;
        let is_present = self.values.iter().any(|value| {
            matches!(
                value.parameter.epsg_code(),
                Some(
                    codes::PARAMETER_EPSG_CODE_FOR_INTERPOLATION_CRS
                        | codes::PARAMETER_EPSG_CODE_FOR_HORIZONTAL_CRS
                )
            )
        });
        let code = match self.method.epsg_code() {
            Some(codes::METHOD_VERTICAL_OFFSET_AND_SLOPE) => {
                codes::PARAMETER_EPSG_CODE_FOR_HORIZONTAL_CRS
            }
            _ => codes::PARAMETER_EPSG_CODE_FOR_INTERPOLATION_CRS,
        };
        if is_present || crs_code == 0 {
            return None;
        }
        Some(OperationParameterValue {
            parameter: OperationParameter::from_code(code)?,
            value: ParameterValue::Integer(crs_code),
        })
    }

    /// The method.
    #[must_use]
    pub const fn method(&self) -> &OperationMethod {
        &self.method
    }

    /// The parameters and their values, in order.
    #[must_use]
    pub fn values(&self) -> &[OperationParameterValue] {
        &self.values
    }

    /// The value of the parameter with an EPSG code.
    #[must_use]
    pub fn value(&self, code: i32) -> Option<&ParameterValue> {
        self.find(|parameter| parameter.epsg_code() == Some(code))
    }

    /// The value of the parameter with a name. Names with the same meaning, such
    /// as `Easting at false origin` for `False easting`, also match.
    #[must_use]
    pub fn value_by_name(&self, name: &str) -> Option<&ParameterValue> {
        self.find(|parameter| is_equivalent_name(name, parameter.properties().name()))
            .or_else(|| {
                self.find(|parameter| {
                    mapping::are_equivalent_parameters(name, parameter.properties().name())
                })
            })
    }

    /// The number of the parameter with an EPSG code.
    #[must_use]
    pub fn measure(&self, code: i32) -> Option<&Measure> {
        self.value(code)?.as_measure()
    }

    fn find(&self, is_match: impl Fn(&OperationParameter) -> bool) -> Option<&ParameterValue> {
        self.values
            .iter()
            .find(|value| is_match(&value.parameter))
            .map(|value| &value.value)
    }

    /// The UTM zone, and whether it is in the north.
    #[must_use]
    pub fn utm_zone(&self) -> Option<(u32, bool)> {
        const TOLERANCE: f64 = 1e-10;
        if self.method.epsg_code() != Some(codes::METHOD_TRANSVERSE_MERCATOR) {
            return None;
        }
        let is_near = |measure: &Measure, value: f64| (measure.value() - value).abs() < TOLERANCE;
        let is_metre = |measure: &Measure| measure.unit().is_equivalent_to(&UnitOfMeasure::METRE);

        let latitude = self.measure(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)?;
        let longitude = self
            .measure(codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN)
            .or_else(|| self.measure(codes::PARAMETER_LONGITUDE_OF_ORIGIN))?;
        let scale = self.measure(codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN)?;
        let easting = self.measure(codes::PARAMETER_FALSE_EASTING)?;
        let northing = self.measure(codes::PARAMETER_FALSE_NORTHING)?;

        #[allow(clippy::float_cmp)] // Upstream compares the easting exactly.
        let has_utm_constants = is_near(latitude, 0.0)
            && scale.unit().is_equivalent_to(&UnitOfMeasure::SCALE_UNITY)
            && is_near(scale, UTM_SCALE_FACTOR)
            && easting.value() == UTM_FALSE_EASTING
            && is_metre(easting)
            && is_metre(northing);
        if !has_utm_constants || !longitude.unit().is_equivalent_to(&UnitOfMeasure::DEGREE) {
            return None;
        }
        let is_north = is_near(northing, 0.0);
        if !is_north && !is_near(northing, UTM_SOUTH_FALSE_NORTHING) {
            return None;
        }
        (1..=60_u32)
            .find(|zone| {
                let exact = (longitude.value() + 183.0) / 6.0;
                (exact - f64::from(*zone)).abs() < TOLERANCE
            })
            .map(|zone| (zone, is_north))
    }

    /// Returns the conversion with the name and code from EPSG if it is that of
    /// a UTM zone, and an unchanged copy otherwise.
    #[must_use]
    pub fn identify(&self) -> Self {
        let mut conversion = self.clone();
        if let Some((zone, is_north)) = self.utm_zone() {
            let found = utm_properties(zone, is_north);
            conversion.properties = match found.identifiers().first() {
                Some(id) => self
                    .properties
                    .clone()
                    .with_name(found.name())
                    .replace_id(id.clone()),
                None => found,
            };
        }
        conversion
    }

    /// Returns the conversion with another unit for all lengths.
    ///
    /// `converts_values` decides whether the numbers change too. If they do not,
    /// the lengths change. Any change removes the name and identifiers.
    #[must_use]
    pub fn with_linear_unit(&self, unit: &UnitOfMeasure, converts_values: bool) -> Self {
        let mut is_changed = false;
        let values = self
            .values
            .iter()
            .map(|entry| match &entry.value {
                ParameterValue::Measure(measure)
                    if measure.unit().kind() == UnitKind::Linear
                        && !measure.unit().is_equivalent_to(unit) =>
                {
                    is_changed = true;
                    let value = if converts_values {
                        measure.convert_to(unit)
                    } else {
                        measure.value()
                    };
                    OperationParameterValue {
                        parameter: entry.parameter.clone(),
                        value: ParameterValue::Measure(Measure::new(value, unit.clone())),
                    }
                }
                _ => entry.clone(),
            })
            .collect();
        if is_changed {
            Self::new(
                ObjectProperties::new("unknown"),
                self.method.clone(),
                values,
            )
        } else {
            self.clone()
        }
    }
}

fn utm_properties(zone: u32, is_north: bool) -> ObjectProperties {
    let (letter, base) = if is_north { ('N', 16000) } else { ('S', 16100) };
    ObjectProperties::epsg(&format!("UTM zone {zone}{letter}"), base + zone)
}

/// Old versions of PROJ wrote a wrong code for the conversions of southern UTM
/// zones.
pub(crate) fn southern_utm_code(name: &str) -> Option<String> {
    const PREFIX: &str = "UTM Zone ";
    let start = name.get(..PREFIX.len())?;
    if !start.eq_ignore_ascii_case(PREFIX) || !name.contains('S') {
        return None;
    }
    let zone = leading_integer(name.get(PREFIX.len()..)?)?;
    (1..=60).contains(&zone).then(|| (16100 + zone).to_string())
}
