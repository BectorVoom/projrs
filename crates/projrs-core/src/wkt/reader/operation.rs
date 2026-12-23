// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Reads conversions and transformations.

use std::sync::Arc;

use super::property::Details;
use super::{Read, State, WktObject, checked, child_text, error, number, only_child, required};
use crate::conversion::{
    ConcatenatedOperation, Conversion, ConversionOperation, CoordinateOperation, Epochs,
    OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    ProjBasedOperation, Transformation, codes, epochs_from_name, fix_steps, is_crs_code_parameter,
    only_epsg_code, parameter_name,
};
use crate::crs::{BoundCrs, Crs};
use crate::metadata::{Identifier, PositionalAccuracy, is_equivalent_name};
use crate::number_format::leading_integer;
use crate::object::ObjectProperties;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};
use crate::wkt::WktNode;
use crate::{CoreError, ParseErrorKind};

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
fn wrapped_crs(state: &mut State<'_>, node: &WktNode, keyword: &'static str) -> Read<Crs> {
    let wrapper = required(node, &[keyword])?;
    let inner =
        only_child(wrapper).ok_or_else(|| error(wrapper, ParseErrorKind::WrongChildCount))?;
    state
        .crs(inner)?
        .ok_or_else(|| error(inner, ParseErrorKind::UnexpectedContent))
}

impl State<'_> {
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
        let mut values = self.parameter_values(node, false, &DefaultUnits { linear, angular })?;
        let interpolation = self
            .lookup
            .and_then(|lookup| lookup.take_interpolation_crs(&mut values));
        let details = self.details(node)?;
        let mut conversion = Conversion::new(details.properties, method, values);
        if let Some(crs) = interpolation {
            conversion = conversion.with_interpolation_crs(Arc::new(crs));
        }
        Ok(Details::add_domains(
            details.domains,
            conversion,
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
            only_epsg_code(&properties) == Some(code)
                || parameter_name(code)
                    .is_some_and(|name| is_equivalent_name(properties.name(), name))
        };
        let abridged = ABRIDGED_PARAMETERS
            .iter()
            .find(|(code, _)| is_abridged && has_code(*code));
        let is_code = is_crs_code_parameter(&properties);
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
        let mut values = self.parameter_values(node, false, &DefaultUnits::NONE)?;
        let interpolation = interpolation.or_else(|| {
            self.lookup
                .and_then(|lookup| lookup.take_interpolation_crs(&mut values))
        });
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

    /// Reads a point motion: a transformation whose source and target CRS are
    /// the same. The epochs come from the end of the name, as upstream's
    /// `PointMotionOperation::create` reads them.
    pub(super) fn point_motion(&mut self, node: &WktNode) -> Read<Transformation> {
        let method = self.method(node, &["METHOD"])?;
        let source = Arc::new(wrapped_crs(self, node, "SOURCECRS")?);
        let values = self.parameter_values(node, false, &DefaultUnits::NONE)?;
        let details = self.details(node)?;
        let (source_epoch, target_epoch) = epochs_from_name(details.properties.name());
        let mut transformation = Transformation::new(
            details.properties,
            Arc::clone(&source),
            source,
            method,
            values,
        )
        .with_epochs(Epochs::new(source_epoch, target_epoch));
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

    /// Reads a chain of operations, and gives its steps their CRSs and
    /// directions.
    pub(super) fn concatenated(&mut self, node: &WktNode) -> Read<ConcatenatedOperation> {
        let source = Arc::new(wrapped_crs(self, node, "SOURCECRS")?);
        let target = Arc::new(wrapped_crs(self, node, "TARGETCRS")?);
        let mut steps = Vec::new();
        for child in node.children_named("STEP") {
            let step =
                only_child(child).ok_or_else(|| error(child, ParseErrorKind::WrongChildCount))?;
            steps.push(match self.object(step)? {
                WktObject::Conversion(conversion) => {
                    CoordinateOperation::Conversion(ConversionOperation::new(conversion))
                }
                WktObject::InverseConversion(operation) => operation,
                WktObject::Transformation(operation) => {
                    CoordinateOperation::Transformation(operation)
                }
                WktObject::ProjBased(operation) => CoordinateOperation::ProjBased(operation),
                WktObject::PointMotion(operation) => CoordinateOperation::PointMotion(operation),
                WktObject::ConcatenatedOperation(chain) => CoordinateOperation::Concatenated(chain),
                _ => return Err(error(step, ParseErrorKind::UnexpectedContent)),
            });
        }
        checked(node, fix_steps(&source, &target, &mut steps, true))?;
        let accuracies = child_text(node, "OPERATIONACCURACY")
            .map(PositionalAccuracy::new)
            .into_iter()
            .collect();
        let details = self.details(node)?;
        let chain = ConcatenatedOperation::new(details.properties, steps, accuracies);
        let mut chain = checked(node, chain)?;
        if let Some(version) = details.version {
            chain = chain.with_version(version);
        }
        Ok(Details::add_domains(
            details.domains,
            chain,
            ConcatenatedOperation::with_domain,
        ))
    }

    pub(super) fn bound_crs(&mut self, node: &WktNode) -> Read<BoundCrs> {
        let abridged = required(node, &["ABRIDGEDTRANSFORMATION"])?;
        let method = self.method(abridged, &["METHOD"])?;
        let base = wrapped_crs(self, node, "SOURCECRS")?;
        let hub = Arc::new(wrapped_crs(self, node, "TARGETCRS")?);
        let mut values = self.parameter_values(abridged, true, &DefaultUnits::NONE)?;
        let interpolation = self
            .lookup
            .and_then(|lookup| lookup.take_interpolation_crs(&mut values));
        let details = self.details(abridged)?;
        let transformation =
            Transformation::to_hub(details.properties, &base, Arc::clone(&hub), method, values);
        let mut transformation = checked(node, transformation)?;
        if let Some(version) = details.version {
            transformation = transformation.with_version(version);
        }
        if let Some(crs) = interpolation {
            transformation = transformation.with_interpolation_crs(Arc::new(crs));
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

/// Upstream reads a transformation whose method holds a PROJ string as an
/// operation of that string. Only the CRSs and the accuracies are kept.
pub(super) fn proj_based(
    operation: &Transformation,
) -> Result<Option<ProjBasedOperation>, CoreError> {
    let name = operation.method().properties().name();
    let text = [
        "PROJ-based operation method: ",
        "PROJ-based operation method (approximate): ",
    ]
    .iter()
    .find_map(|prefix| name.strip_prefix(prefix));
    let Some(text) = text else {
        return Ok(None);
    };
    let mut based = ProjBasedOperation::new(
        ObjectProperties::new(""),
        text,
        Arc::clone(operation.source_crs()),
        Arc::clone(operation.target_crs()),
    )?;
    for accuracy in operation.accuracies() {
        based = based.with_accuracy(accuracy.clone());
    }
    Ok(Some(based))
}
