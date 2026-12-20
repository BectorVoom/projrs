// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Reads conversions and transformations.

use std::sync::Arc;

use super::property::Details;
use super::{Read, State, child_text, error, number, only_child, required};
use crate::ParseErrorKind;
use crate::conversion::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    Transformation, codes, parameter_name,
};
use crate::coordinate_system::{AxisDirection, CoordinateSystem};
use crate::crs::{BoundCrs, Crs, VerticalCrs, with_greenwich};
use crate::metadata::{Identifier, PositionalAccuracy, is_equivalent_name};
use crate::number_format::leading_integer;
use crate::object::ObjectProperties;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};
use crate::wkt::WktNode;

/// Parameters that have fixed units in an abridged transformation.
static ABRIDGED_PARAMETERS: [(i32, UnitOfMeasure); 7] = [
    (codes::PARAMETER_X_AXIS_TRANSLATION, UnitOfMeasure::METRE),
    (codes::PARAMETER_Y_AXIS_TRANSLATION, UnitOfMeasure::METRE),
    (codes::PARAMETER_Z_AXIS_TRANSLATION, UnitOfMeasure::METRE),
    (codes::PARAMETER_X_AXIS_ROTATION, UnitOfMeasure::ARC_SECOND),
    (codes::PARAMETER_Y_AXIS_ROTATION, UnitOfMeasure::ARC_SECOND),
    (codes::PARAMETER_Z_AXIS_ROTATION, UnitOfMeasure::ARC_SECOND),
    (
        codes::PARAMETER_SCALE_DIFFERENCE,
        UnitOfMeasure::PARTS_PER_MILLION,
    ),
];

/// Parameters whose value is the code of a CRS.
const CODE_PARAMETERS: [i32; 2] = [
    codes::PARAMETER_EPSG_CODE_FOR_INTERPOLATION_CRS,
    codes::PARAMETER_EPSG_CODE_FOR_HORIZONTAL_CRS,
];

static NO_UNIT: UnitOfMeasure = UnitOfMeasure::NONE;

/// The units of parameters that do not give one.
pub(super) struct DefaultUnits<'a> {
    pub linear: &'a UnitOfMeasure,
    pub angular: &'a UnitOfMeasure,
}

impl DefaultUnits<'_> {
    const NONE: DefaultUnits<'static> = DefaultUnits {
        linear: &NO_UNIT,
        angular: &NO_UNIT,
    };

    /// Guesses the unit of a parameter from its name.
    pub fn guess(&self, name: &str) -> UnitOfMeasure {
        const ANGLES: [&str; 8] = [
            "latitude",
            "longitude",
            "meridian",
            "parallel",
            "azimuth",
            "angle",
            "heading",
            "rotation",
        ];
        let name = name.to_ascii_lowercase();
        let has_any = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if has_any(&["scale", "scaling factor"]) {
            UnitOfMeasure::SCALE_UNITY
        } else if has_any(&ANGLES) {
            self.angular.clone()
        } else if has_any(&["easting", "northing", "height"]) {
            self.linear.clone()
        } else {
            UnitOfMeasure::new("", 1.0, UnitKind::Unknown)
        }
    }
}

/// Reads the CRS that is the only child of a node.
fn wrapped_crs(state: &mut State, node: &WktNode, keyword: &'static str) -> Read<Crs> {
    let wrapper = required(node, &[keyword])?;
    let inner =
        only_child(wrapper).ok_or_else(|| error(wrapper, ParseErrorKind::WrongChildCount))?;
    state
        .crs(inner)?
        .ok_or_else(|| error(inner, ParseErrorKind::UnexpectedContent))
}

impl State {
    fn method(&mut self, node: &WktNode, keywords: &[&'static str]) -> Read<OperationMethod> {
        let method = required(node, keywords)?;
        if method.children().is_empty() {
            return Err(error(method, ParseErrorKind::NotEnoughChildren));
        }
        Ok(OperationMethod::new(self.properties(method)?))
    }

    /// Reads a conversion. The units are for parameters that do not give one.
    pub(super) fn conversion(
        &mut self,
        node: &WktNode,
        linear: &UnitOfMeasure,
        angular: &UnitOfMeasure,
    ) -> Read<Conversion> {
        let method = self.method(node, &["METHOD", "PROJECTION"])?;
        let values = self.parameter_values(node, false, &DefaultUnits { linear, angular })?;
        let details = self.details(node)?;
        Ok(Details::add_domains(
            details.domains,
            Conversion::new(details.properties, method, values),
            Conversion::with_domain,
        ))
    }

    /// Reads the conversion that a derived CRS is based on.
    pub(super) fn deriving_conversion(&mut self, node: &WktNode) -> Read<Conversion> {
        self.conversion(required(node, &["DERIVINGCONVERSION"])?, &NO_UNIT, &NO_UNIT)
    }

    fn parameter_values(
        &mut self,
        node: &WktNode,
        is_abridged: bool,
        units: &DefaultUnits<'_>,
    ) -> Read<Vec<OperationParameterValue>> {
        let mut values = Vec::new();
        for child in node.children() {
            let is_file = child.is_one_of(&["PARAMETERFILE"]);
            if !is_file && !child.is_one_of(&["PARAMETER"]) {
                continue;
            }
            let [_, value, ..] = child.children() else {
                return Err(error(child, ParseErrorKind::NotEnoughChildren));
            };
            let properties = self.properties(child)?;
            values.push(if is_file {
                OperationParameterValue {
                    parameter: OperationParameter::new(properties),
                    value: ParameterValue::FileName(value.text().to_owned()),
                }
            } else if value.value().starts_with('"') {
                self.warn(value, ParseErrorKind::InvalidNumber)?;
                OperationParameterValue {
                    parameter: OperationParameter::new(properties),
                    value: ParameterValue::Text(value.text().to_owned()),
                }
            } else {
                self.numeric_value(child, value, properties, is_abridged, units)?
            });
        }
        Ok(values)
    }

    fn numeric_value(
        &mut self,
        node: &WktNode,
        value: &WktNode,
        properties: ObjectProperties,
        is_abridged: bool,
        units: &DefaultUnits<'_>,
    ) -> Read<OperationParameterValue> {
        let mut number = number(value)?;
        let mut unit = self.child_unit(node, UnitKind::Unknown)?;
        if unit == UnitOfMeasure::NONE {
            unit = units.guess(properties.name());
        }
        let has_code = |code: i32| {
            own_epsg_code(&properties) == Some(code)
                || parameter_name(code)
                    .is_some_and(|name| is_equivalent_name(properties.name(), name))
        };
        let abridged = ABRIDGED_PARAMETERS
            .iter()
            .find(|(code, _)| is_abridged && has_code(*code));
        let is_code = CODE_PARAMETERS.iter().any(|code| {
            own_epsg_code(&properties) == Some(*code)
                || parameter_name(*code) == Some(properties.name())
        });
        let mut properties = properties;
        if let Some((code, fixed_unit)) = abridged {
            if *code == codes::PARAMETER_SCALE_DIFFERENCE {
                number = (number - 1.0) * 1e6;
            }
            unit = fixed_unit.clone();
            if properties.identifiers().is_empty() {
                properties = properties.with_id(Identifier::new(Identifier::EPSG, *code));
            }
        }
        let value = if is_code {
            let code = leading_integer(value.value());
            ParameterValue::Integer(
                code.ok_or_else(|| error(value, ParseErrorKind::InvalidNumber))?,
            )
        } else {
            ParameterValue::Measure(Measure::new(number, unit))
        };
        Ok(OperationParameterValue {
            parameter: OperationParameter::new(properties),
            value,
        })
    }

    pub(super) fn transformation(&mut self, node: &WktNode) -> Read<Transformation> {
        let method = self.method(node, &["METHOD"])?;
        let source = wrapped_crs(self, node, "SOURCECRS")?;
        let target = wrapped_crs(self, node, "TARGETCRS")?;
        let interpolation = match node.child("INTERPOLATIONCRS").and_then(only_child) {
            Some(crs) => self.crs(crs)?,
            None => None,
        };
        let values = self.parameter_values(node, false, &DefaultUnits::NONE)?;
        let details = self.details(node)?;
        let mut transformation = Transformation::new(
            details.properties,
            source.into(),
            target.into(),
            method,
            values,
        );
        if let Some(crs) = interpolation {
            transformation = transformation.with_interpolation_crs(Arc::new(crs));
        }
        if let Some(accuracy) = child_text(node, "OPERATIONACCURACY") {
            transformation = transformation.with_accuracy(PositionalAccuracy::new(accuracy));
        }
        if let Some(version) = details.version {
            transformation = transformation.with_version(version);
        }
        Ok(Details::add_domains(
            details.domains,
            transformation,
            Transformation::with_domain,
        ))
    }

    pub(super) fn bound_crs(&mut self, node: &WktNode) -> Read<BoundCrs> {
        let abridged = required(node, &["ABRIDGEDTRANSFORMATION"])?;
        let method = self.method(abridged, &["METHOD"])?;
        let base = wrapped_crs(self, node, "SOURCECRS")?;
        let hub = Arc::new(wrapped_crs(self, node, "TARGETCRS")?);
        let values = self.parameter_values(abridged, true, &DefaultUnits::NONE)?;
        let details = self.details(abridged)?;
        let source =
            Arc::new(transformation_source(&base, &hub).map_err(|kind| error(node, kind))?);
        let mut transformation =
            Transformation::new(details.properties, source, Arc::clone(&hub), method, values);
        if let Some(reversed) = transformation.with_height_to_ellipsoid() {
            transformation = reversed;
        }
        if let Some(version) = details.version {
            transformation = transformation.with_version(version);
        }
        let transformation =
            Details::add_domains(details.domains, transformation, Transformation::with_domain);
        let details = self.details(node)?;
        Ok(Details::add_domains(
            details.domains,
            BoundCrs::new(details.properties.with_name(""), base, hub, transformation),
            BoundCrs::with_domain,
        ))
    }
}

fn own_epsg_code(properties: &ObjectProperties) -> Option<i32> {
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

/// The CRS from which the transformation of a bound CRS starts: a geographic CRS
/// with the meridian of Greenwich, or a height in metres.
pub(super) fn transformation_source(base: &Crs, hub: &Crs) -> Result<Crs, ParseErrorKind> {
    if !matches!(hub, Crs::Geodetic(crs) if crs.is_geographic()) {
        return Ok(base.clone());
    }
    if let Some(crs) = base.geographic_crs() {
        let is_greenwich = crs.prime_meridian().longitude().si_value() == 0.0;
        return Ok(if is_greenwich || crs.datum().as_datum().is_none() {
            crs.clone().into()
        } else {
            with_greenwich(crs, crs.coordinate_system().clone()).into()
        });
    }
    let Crs::Vertical(vertical) = base else {
        return Err(ParseErrorKind::UnexpectedContent);
    };
    let is_metre_up = vertical
        .coordinate_system()
        .axes()
        .first()
        .is_some_and(|axis| {
            *axis.unit() == UnitOfMeasure::METRE && axis.direction() == AxisDirection::Up
        });
    if is_metre_up {
        return Ok(base.clone());
    }
    let name = vertical.properties().name();
    let name = name.strip_suffix(" (ftUS)").unwrap_or(name);
    let name = name.strip_suffix(" depth").unwrap_or(name);
    let suffix = if name.ends_with(" height") {
        ""
    } else {
        " height"
    };
    VerticalCrs::new(
        ObjectProperties::new(format!("{name}{suffix}")),
        vertical.datum().clone(),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .map(Crs::from)
    .map_err(ParseErrorKind::Object)
}
