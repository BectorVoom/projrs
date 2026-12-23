// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/oputils.cpp
// Upstream: PROJ/src/iso19111/operation/projbasedoperation.cpp

//! A coordinate operation of any kind, as data.
//!
//! Nothing here computes coordinates. An operation that is used backwards is
//! [`CoordinateOperation::Inverse`], except for the conversions that upstream
//! turns into a conversion with other values.

use std::sync::Arc;

use super::{
    ConcatenatedOperation, Conversion, Epochs, OperationParameterValue, ParameterValue,
    Transformation, codes, inversion, point_motion_inverse, point_motion_name,
};
use crate::CoreError;
use crate::crs::Crs;
use crate::metadata::{Identifier, PositionalAccuracy};
use crate::object::{Criterion, ObjectDomain, ObjectProperties};
use crate::proj_string::writer::{ProjStringWriter, WriterStep};
use crate::unit::{Measure, UnitOfMeasure};

const INVERSE_OF: &str = "Inverse of ";
const AXIS_ORDER_2D: &str = "axis order change (2D)";
const AXIS_ORDER_3D: &str = "axis order change (geographic3D horizontal)";
const BALLPARK_NAMES: [&str; 4] = [
    "Ballpark geocentric translation",
    "Ballpark geographic offset",
    "Null geographic offset",
    "Null geocentric translation",
];

/// Any coordinate operation.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[allow(clippy::large_enum_variant)] // One operation is used at a time.
pub enum CoordinateOperation {
    /// A conversion, with the CRSs that it is used between, if they are known.
    Conversion(ConversionOperation),
    /// A change from one datum to another.
    Transformation(Transformation),
    /// A motion of points over time. Both CRSs are the same.
    PointMotion(Transformation),
    /// An operation that only a PROJ string describes.
    ProjBased(ProjBasedOperation),
    /// Several operations, one after the other.
    Concatenated(ConcatenatedOperation),
    /// Another operation, used backwards.
    Inverse(Box<CoordinateOperation>),
}

impl CoordinateOperation {
    /// The CRS of the input.
    #[must_use]
    pub fn source_crs(&self) -> Option<&Arc<Crs>> {
        match self {
            Self::Conversion(operation) => operation.source.as_ref(),
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                Some(operation.source_crs())
            }
            Self::ProjBased(operation) => operation.source.as_ref(),
            Self::Concatenated(operation) => Some(operation.source_crs()),
            Self::Inverse(forward) => forward.target_crs(),
        }
    }

    /// The CRS of the output.
    #[must_use]
    pub fn target_crs(&self) -> Option<&Arc<Crs>> {
        match self {
            Self::Conversion(operation) => operation.target.as_ref(),
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                Some(operation.target_crs())
            }
            Self::ProjBased(operation) => operation.target.as_ref(),
            Self::Concatenated(operation) => Some(operation.target_crs()),
            Self::Inverse(forward) => forward.source_crs(),
        }
    }

    /// The CRS in which grids are read.
    #[must_use]
    pub fn interpolation_crs(&self) -> Option<&Arc<Crs>> {
        match self {
            Self::Conversion(operation) => operation.conversion.interpolation_crs(),
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.interpolation_crs()
            }
            Self::ProjBased(operation) => operation.interpolation.as_ref(),
            Self::Concatenated(operation) => operation.interpolation_crs(),
            Self::Inverse(forward) => forward.interpolation_crs(),
        }
    }

    /// The name, identifiers, and remarks. Those of an inverse are made from
    /// the forward operation.
    #[must_use]
    pub fn properties(&self) -> ObjectProperties {
        match self {
            Self::Conversion(operation) => operation.conversion.properties().clone(),
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.properties().clone()
            }
            Self::ProjBased(operation) => operation.properties.clone(),
            Self::Concatenated(operation) => operation.properties().clone(),
            Self::Inverse(forward) => forward.inverse_properties(),
        }
    }

    /// What the operation is used for, and where.
    #[must_use]
    pub fn domains(&self) -> &[ObjectDomain] {
        match self {
            Self::Conversion(operation) => operation.conversion.domains(),
            Self::Transformation(operation) | Self::PointMotion(operation) => operation.domains(),
            Self::ProjBased(operation) => &operation.domains,
            Self::Concatenated(operation) => operation.domains(),
            Self::Inverse(forward) => forward.domains(),
        }
    }

    /// The accuracies. A conversion has none.
    #[must_use]
    pub fn accuracies(&self) -> &[PositionalAccuracy] {
        match self {
            Self::Conversion(_) => &[],
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.accuracies()
            }
            Self::ProjBased(operation) => &operation.accuracies,
            Self::Concatenated(operation) => operation.accuracies(),
            Self::Inverse(forward) => forward.accuracies(),
        }
    }

    /// The version of the operation. An inverse has none.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        match self {
            Self::Conversion(operation) => operation.version.as_deref(),
            Self::Transformation(operation) | Self::PointMotion(operation) => operation.version(),
            Self::ProjBased(operation) => operation.version.as_deref(),
            Self::Concatenated(operation) => operation.version(),
            Self::Inverse(_) => None,
        }
    }

    pub(super) fn epochs(&self) -> Epochs {
        match self {
            Self::Conversion(operation) => operation.epochs,
            Self::Transformation(operation) | Self::PointMotion(operation) => operation.epochs(),
            Self::ProjBased(operation) => operation.epochs,
            Self::Concatenated(operation) => operation.epochs,
            Self::Inverse(forward) => forward.epochs().swapped(),
        }
    }

    /// The epoch of the source coordinates as a decimal year, if it is known.
    #[must_use]
    pub fn source_epoch(&self) -> Option<f64> {
        self.epochs().source
    }

    /// The epoch of the target coordinates as a decimal year, if it is known.
    #[must_use]
    pub fn target_epoch(&self) -> Option<f64> {
        self.epochs().target
    }

    /// Sets the epochs of the source and the target coordinates, as decimal
    /// years. An inverse gives them to its forward operation.
    pub fn set_epochs(&mut self, source: Option<f64>, target: Option<f64>) {
        let epochs = Epochs { source, target };
        match self {
            Self::Conversion(operation) => operation.epochs = epochs,
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.set_epochs(epochs);
            }
            Self::ProjBased(operation) => operation.epochs = epochs,
            Self::Concatenated(operation) => operation.epochs = epochs,
            Self::Inverse(forward) => forward.set_epochs(target, source),
        }
    }

    /// Returns the operation between two epochs, which are decimal years.
    /// A point motion also gets them added to its name.
    ///
    /// Upstream: `PointMotionOperation::cloneWithEpochs`.
    #[must_use]
    pub fn between_epochs(&self, source: f64, target: f64) -> Self {
        let mut operation = self.clone();
        operation.set_epochs(Some(source), Some(target));
        // Upstream's `cloneWithEpochs` names the copy after the whole name.
        if let Self::PointMotion(motion) = &mut operation {
            let named = point_motion_name(motion.properties().name(), source, target);
            *motion.properties_mut() = motion.properties().clone().with_name(named);
        }
        operation
    }

    /// The operations that a planner put together into this one, in the order
    /// in which they are used. Only an operation from a PROJ string can have
    /// them: the steps of a chain are in [`Self::Concatenated`].
    ///
    /// They tell where the operation comes from. A chain of them need not give
    /// the same coordinates.
    ///
    /// # Errors
    /// Returns an error if one of them cannot be inverted.
    pub fn constituents(&self) -> Result<Vec<Self>, CoreError> {
        let Self::ProjBased(operation) = self else {
            return Ok(Vec::new());
        };
        if operation.has_inverse_constituents {
            let backwards = operation.constituents.iter().rev();
            backwards.map(Self::inverse).collect()
        } else {
            Ok(operation.constituents.clone())
        }
    }

    /// The transformation, in the form that a [`BoundCrs`] can hold. The
    /// inverse of a Helmert transformation with 7 parameters gets the negated
    /// parameters, which is not exact.
    ///
    /// [`BoundCrs`]: crate::crs::BoundCrs
    #[must_use]
    pub fn bound_transformation(&self) -> Option<Transformation> {
        match self {
            Self::Transformation(operation) => Some(operation.clone()),
            Self::Inverse(forward) => match &**forward {
                Self::Transformation(operation) => {
                    inversion::approximate_inverse(operation, self.properties())
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The conversion, also of an inverse conversion.
    #[must_use]
    pub fn as_conversion(&self) -> Option<&Conversion> {
        match self {
            Self::Conversion(operation) => Some(&operation.conversion),
            Self::Inverse(forward) => forward.as_conversion(),
            _ => None,
        }
    }

    /// Whether a datum or height change is only guessed.
    #[must_use]
    pub fn has_ballpark_transformation(&self) -> bool {
        match self {
            Self::Conversion(operation) => operation.ballpark,
            Self::Transformation(operation) | Self::PointMotion(operation) => operation.ballpark(),
            Self::ProjBased(operation) => operation.ballpark,
            Self::Concatenated(operation) => operation.has_ballpark_transformation(),
            Self::Inverse(forward) => forward.has_ballpark_transformation(),
        }
    }

    /// Marks whether a datum or height change is only guessed.
    pub fn set_ballpark_transformation(&mut self, ballpark: bool) {
        match self {
            Self::Conversion(operation) => operation.ballpark = ballpark,
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.set_ballpark(ballpark);
            }
            Self::ProjBased(operation) => operation.ballpark = ballpark,
            Self::Concatenated(operation) => operation.set_ballpark_transformation(ballpark),
            Self::Inverse(forward) => forward.set_ballpark_transformation(ballpark),
        }
    }

    /// Returns the operation in the other direction.
    ///
    /// # Errors
    /// Returns an error if a change of unit has the factor 0.
    pub fn inverse(&self) -> Result<Self, CoreError> {
        Ok(match self {
            Self::Inverse(forward) => (**forward).clone(),
            // Upstream swaps the epochs and rewrites the name.
            Self::PointMotion(motion) => Self::PointMotion(point_motion_inverse(motion)),
            Self::Conversion(operation) => match self.inverse_conversion(operation)? {
                Some(inverse) => Self::Conversion(inverse),
                None => Self::Inverse(Box::new(self.clone())),
            },
            Self::Transformation(forward) => {
                match inversion::inverse_transformation(forward, self.inverse_properties()) {
                    Some(inverse) => Self::Transformation(inverse),
                    None => Self::Inverse(Box::new(self.clone())),
                }
            }
            Self::ProjBased(forward) => {
                match inversion::inverse_proj_based(forward, self.inverse_properties()) {
                    Some(inverse) => Self::ProjBased(inverse),
                    None => Self::Inverse(Box::new(self.clone())),
                }
            }
            Self::Concatenated(forward) => {
                let mut steps = forward
                    .operations()
                    .iter()
                    .map(Self::inverse)
                    .collect::<Result<Vec<_>, _>>()?;
                steps.reverse();
                Self::Concatenated(forward.reversed(self.inverse_properties(), steps))
            }
        })
    }

    /// Sets the CRS in which grids are read. An inverse gives it to its
    /// forward operation. A concatenated operation keeps its own.
    pub fn set_interpolation_crs(&mut self, crs: Arc<Crs>) {
        match self {
            Self::Conversion(operation) => {
                operation.conversion.interpolation_crs = Some(crs);
            }
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.set_interpolation_crs(crs);
            }
            Self::ProjBased(operation) => operation.interpolation = Some(crs),
            Self::Concatenated(_) => {}
            Self::Inverse(forward) => forward.set_interpolation_crs(crs),
        }
    }

    /// Marks the only identifier as `DERIVED_FROM(authority)`, for an
    /// operation that was changed. An inverse marks its forward operation.
    pub fn mark_derived(&mut self) {
        let properties = match self {
            Self::Conversion(operation) => &mut operation.conversion.properties,
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.properties_mut()
            }
            Self::ProjBased(operation) => &mut operation.properties,
            Self::Concatenated(operation) => operation.properties_mut(),
            Self::Inverse(forward) => return forward.mark_derived(),
        };
        let [id] = properties.identifiers() else {
            return;
        };
        let authority = id.code_space().unwrap_or("");
        if authority.contains("DERIVED_FROM") {
            return;
        }
        let marked = Identifier::new(format!("DERIVED_FROM({authority})"), id.code());
        *properties = std::mem::take(properties).replace_id(marked);
    }

    /// Compares methods, values, and steps, but not CRSs, as upstream does.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        match (self, other) {
            (Self::Conversion(a), Self::Conversion(b)) => {
                a.conversion.is_equivalent_to(&b.conversion, criterion)
            }
            (Self::Transformation(a), Self::Transformation(b))
            | (Self::PointMotion(a), Self::PointMotion(b)) => a.is_equivalent_to(b, criterion),
            (Self::ProjBased(a), Self::ProjBased(b)) => {
                a.text == b.text
                    && (criterion != Criterion::Strict
                        || a.properties.name() == b.properties.name())
            }
            (Self::Concatenated(a), Self::Concatenated(b)) => {
                a.operations().len() == b.operations().len()
                    && a.operations()
                        .iter()
                        .zip(b.operations())
                        .all(|(a, b)| a.is_equivalent_to(b, criterion))
            }
            // Upstream compares the names of inverses as well, so transformations
            // with the same values between other CRSs stay apart.
            (Self::Inverse(a), Self::Inverse(b)) => {
                self.properties()
                    .is_equivalent_to(&other.properties(), criterion)
                    && a.is_equivalent_to(b, criterion)
            }
            _ => false,
        }
    }

    /// Gives an operation other CRSs. An inverse gives its forward operation
    /// the CRSs in the other order.
    pub fn set_crs(&mut self, source: Arc<Crs>, target: Arc<Crs>) {
        match self {
            Self::Conversion(operation) => {
                operation.source = Some(source);
                operation.target = Some(target);
            }
            Self::Transformation(operation) | Self::PointMotion(operation) => {
                operation.set_crs(source, target);
            }
            Self::ProjBased(operation) => {
                operation.source = Some(source);
                operation.target = Some(target);
            }
            Self::Concatenated(operation) => operation.set_crs(source, target),
            Self::Inverse(forward) => forward.set_crs(target, source),
        }
    }

    /// The conversions that are inverted by changing their values.
    fn inverse_conversion(
        &self,
        operation: &ConversionOperation,
    ) -> Result<Option<ConversionOperation>, CoreError> {
        let conversion = &operation.conversion;
        let method = conversion.method();
        let is_latitude = method.properties().name() == "Geographic latitude / Geocentric latitude";
        let mut values = conversion.values().to_vec();
        let mut properties = None;
        match method.epsg_code() {
            Some(codes::METHOD_CHANGE_VERTICAL_UNIT) => {
                let factor = conversion
                    .measure(codes::PARAMETER_UNIT_CONVERSION_SCALAR)
                    .map_or(0.0, Measure::si_value);
                if factor == 0.0 {
                    return Err(CoreError::InvalidOperation {
                        reason: "invalid conversion factor",
                    });
                }
                for value in &mut values {
                    if value.parameter.epsg_code() == Some(codes::PARAMETER_UNIT_CONVERSION_SCALAR)
                    {
                        value.value = ParameterValue::Measure(Measure::new(
                            1.0 / factor,
                            UnitOfMeasure::SCALE_UNITY,
                        ));
                    }
                }
            }
            Some(
                codes::METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR
                | codes::METHOD_GEOGRAPHIC_GEOCENTRIC
                | codes::METHOD_HEIGHT_DEPTH_REVERSAL,
            ) => {}
            Some(code @ (AXIS_ORDER_REVERSAL_2D | AXIS_ORDER_REVERSAL_3D)) => {
                let (name, id) = if code == AXIS_ORDER_REVERSAL_2D {
                    (AXIS_ORDER_2D, 15498)
                } else {
                    (AXIS_ORDER_3D, 15499)
                };
                let named =
                    ObjectProperties::new(name).with_id(Identifier::new(Identifier::EPSG, id));
                properties = Some(named);
                values = Vec::<OperationParameterValue>::new();
            }
            _ if is_latitude => {}
            _ => return Ok(None),
        }
        let properties = properties.unwrap_or_else(|| self.inverse_properties());
        let mut inverse = Conversion::new(properties, method.clone(), values);
        for domain in conversion.domains() {
            inverse = inverse.with_domain(domain.clone());
        }
        if let Some(crs) = conversion.interpolation_crs() {
            inverse = inverse.with_interpolation_crs(Arc::clone(crs));
        }
        Ok(Some(ConversionOperation {
            conversion: inverse,
            source: operation.target.clone(),
            target: operation.source.clone(),
            version: None,
            ballpark: operation.ballpark,
            // Upstream makes the inverse without epochs.
            epochs: Epochs::NONE,
        }))
    }

    /// Upstream's `createPropertiesForInverse` of this operation.
    fn inverse_properties(&self) -> ObjectProperties {
        let forward = self.properties();
        let mut inverse = ObjectProperties::new(self.inverse_name(forward.name()))
            .with_remarks(forward.remarks());
        for id in forward.identifiers() {
            let space = id.code_space().unwrap_or("");
            let space = match space
                .strip_prefix("INVERSE(")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                Some(original) => original.to_owned(),
                None => format!("INVERSE({space})"),
            };
            inverse = inverse.with_id(Identifier::new(space, id.code()));
        }
        inverse
    }

    fn inverse_name(&self, forward: &str) -> String {
        let is_transformation = matches!(self, Self::Transformation(_));
        let kind = if let Some(ballpark) = BALLPARK_NAMES
            .iter()
            .find(|start| forward.starts_with(**start))
        {
            ballpark
        } else if is_transformation || forward.starts_with("Transformation from ") {
            "Transformation"
        } else if matches!(self, Self::Conversion(_)) {
            "Conversion"
        } else {
            "Operation"
        };
        let (source, target) = (self.source_crs(), self.target_crs());
        let is_chain = !is_transformation
            && !matches!(self, Self::Concatenated(_))
            && (forward.starts_with(INVERSE_OF) || forward.contains(" + "));
        let mut name = String::new();
        if forward.is_empty() {
        } else if is_chain {
            for part in split_chain(forward).iter().rev() {
                if !name.is_empty() {
                    name.push_str(" + ");
                }
                if let Some(rest) = part.strip_prefix(INVERSE_OF) {
                    name.push_str(rest);
                } else {
                    if part != AXIS_ORDER_2D && part != AXIS_ORDER_3D {
                        name.push_str(INVERSE_OF);
                    }
                    name.push_str(part);
                }
            }
        } else if !matches!((source, target), (Some(source), Some(target))
            if forward == operation_name(kind, source, target))
        {
            name = if forward.contains(" + ") {
                format!("{INVERSE_OF}'{forward}'")
            } else if let Some(rest) = forward.strip_prefix(INVERSE_OF) {
                rest.strip_prefix('\'')
                    .and_then(|rest| rest.strip_suffix('\''))
                    .unwrap_or(rest)
                    .to_owned()
            } else {
                format!("{INVERSE_OF}{forward}")
            };
        }
        match (source, target) {
            (Some(source), Some(target)) if name.is_empty() => operation_name(kind, target, source),
            _ => name,
        }
    }
}

const AXIS_ORDER_REVERSAL_2D: i32 = 9843;
const AXIS_ORDER_REVERSAL_3D: i32 = 9844;

/// Splits a name at ` + ` outside of quotes.
fn split_chain(name: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut is_quoted = false;
    let mut rest = name;
    while let Some(next) = rest.chars().next() {
        if !is_quoted && rest.len() > 3 && rest.starts_with(" + ") {
            parts.push(std::mem::take(&mut part));
            rest = rest.get(3..).unwrap_or_default();
            continue;
        }
        is_quoted ^= next == '\'';
        part.push(next);
        rest = rest.get(next.len_utf8()..).unwrap_or_default();
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// Upstream's `buildOpName`, such as `Conversion from A to B`.
#[must_use]
pub fn operation_name(kind: &str, source: &Crs, target: &Crs) -> String {
    let (from, to) = (source.properties().name(), target.properties().name());
    let (mut of_source, mut of_target) = ("", "");
    if from == to {
        (of_source, of_target) = (qualifier(source), qualifier(target));
        if of_source == of_target {
            (of_source, of_target) = ("", "");
        }
    }
    format!("{kind} from {from}{of_source} to {to}{of_target}")
}

fn qualifier(crs: &Crs) -> &'static str {
    match crs {
        Crs::Geodetic(crs) if crs.is_geocentric() => " (geocentric)",
        Crs::Geodetic(crs) if crs.is_geographic() => {
            if crs.coordinate_system().axes().len() == 2 {
                " (geog2D)"
            } else {
                " (geog3D)"
            }
        }
        _ => "",
    }
}

/// A conversion that is used on its own, not as a part of a CRS.
#[derive(Clone, Debug, PartialEq)]
pub struct ConversionOperation {
    conversion: Conversion,
    source: Option<Arc<Crs>>,
    target: Option<Arc<Crs>>,
    version: Option<String>,
    ballpark: bool,
    epochs: Epochs,
}

impl ConversionOperation {
    /// Creates the operation of a conversion, without CRSs.
    #[must_use]
    pub const fn new(conversion: Conversion) -> Self {
        Self {
            conversion,
            source: None,
            target: None,
            version: None,
            ballpark: false,
            epochs: Epochs::NONE,
        }
    }

    /// Sets the CRSs of the input and the output.
    #[must_use]
    pub fn with_crs(mut self, source: Arc<Crs>, target: Arc<Crs>) -> Self {
        self.source = Some(source);
        self.target = Some(target);
        self
    }

    /// Sets the version of the operation.
    #[must_use]
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// The method and the values.
    #[must_use]
    pub const fn conversion(&self) -> &Conversion {
        &self.conversion
    }
}

/// An operation that a PROJ string describes, usually a pipeline.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjBasedOperation {
    pub(super) properties: ObjectProperties,
    pub(super) domains: Vec<ObjectDomain>,
    pub(super) text: String,
    /// The steps before they were shortened, to write them again as upstream
    /// writes the parts of an operation.
    pub(super) steps: Option<Vec<WriterStep>>,
    pub(super) source: Option<Arc<Crs>>,
    pub(super) target: Option<Arc<Crs>>,
    pub(super) interpolation: Option<Arc<Crs>>,
    pub(super) accuracies: Vec<PositionalAccuracy>,
    pub(super) version: Option<String>,
    pub(super) ballpark: bool,
    pub(super) epochs: Epochs,
    /// What the operation was made from, before any inversion.
    pub(super) constituents: Vec<CoordinateOperation>,
    pub(super) has_inverse_constituents: bool,
}

impl ProjBasedOperation {
    /// Creates an operation from the text of a PROJ string.
    ///
    /// # Errors
    /// Returns an error if the text is not a PROJ string.
    pub fn new(
        properties: ObjectProperties,
        text: impl Into<String>,
        source: Arc<Crs>,
        target: Arc<Crs>,
    ) -> Result<Self, CoreError> {
        let operation = Self::without_crs(properties, text)?;
        Ok(Self {
            source: Some(source),
            target: Some(target),
            ..operation
        })
    }

    /// As [`Self::new`], for a text whose CRSs are not known.
    ///
    /// # Errors
    /// Returns an error if the text is not a PROJ string.
    pub fn without_crs(
        properties: ObjectProperties,
        text: impl Into<String>,
    ) -> Result<Self, CoreError> {
        let text = text.into();
        if crate::proj_string::ProjString::parse(&text).is_err() {
            return Err(CoreError::InvalidOperation {
                reason: "not a PROJ string",
            });
        }
        let properties = if properties.name().is_empty() {
            properties.with_name("PROJ-based coordinate operation")
        } else {
            properties
        };
        Ok(Self {
            properties,
            domains: Vec::new(),
            text,
            steps: None,
            source: None,
            target: None,
            interpolation: None,
            accuracies: Vec::new(),
            version: None,
            ballpark: false,
            epochs: Epochs::NONE,
            constituents: Vec::new(),
            has_inverse_constituents: false,
        })
    }

    /// Creates an operation from the steps that a writer has collected. An
    /// operation that contains it writes these steps, not those of the text.
    ///
    /// # Errors
    /// Returns an error if the steps do not give a PROJ string.
    pub fn from_writer(
        properties: ObjectProperties,
        writer: ProjStringWriter,
        source: Arc<Crs>,
        target: Arc<Crs>,
    ) -> Result<Self, CoreError> {
        let steps = writer.raw_steps().to_vec();
        let mut operation = Self::new(properties, writer.finish(), source, target)?;
        operation.steps = Some(steps);
        Ok(operation)
    }

    /// Sets the CRS in which grids are read.
    #[must_use]
    pub fn with_interpolation_crs(mut self, crs: Arc<Crs>) -> Self {
        self.interpolation = Some(crs);
        self
    }

    /// Sets the operations that this one was made from, in the order in which
    /// they are used.
    #[must_use]
    pub fn with_constituents(mut self, constituents: Vec<CoordinateOperation>) -> Self {
        self.constituents = constituents;
        self.has_inverse_constituents = false;
        self
    }

    /// Adds an accuracy.
    #[must_use]
    pub fn with_accuracy(mut self, accuracy: PositionalAccuracy) -> Self {
        self.accuracies.push(accuracy);
        self
    }

    /// Sets the version of the operation.
    #[must_use]
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Adds a use of the operation.
    #[must_use]
    pub fn with_domain(mut self, domain: ObjectDomain) -> Self {
        self.domains.push(domain);
        self
    }

    /// The PROJ string.
    #[must_use]
    pub fn proj_string(&self) -> &str {
        &self.text
    }

    pub(crate) fn steps(&self) -> Option<&[WriterStep]> {
        self.steps.as_deref()
    }
}
