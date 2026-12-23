// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/oputils.cpp
// Upstream: PROJ/src/iso19111/io.cpp

//! The texts of an inverse. WKT and PROJJSON have no node for an inverse: it
//! is written as a conversion or transformation of its own, mostly with names
//! that start with `Inverse of`.

use std::sync::Arc;

use super::inversion::approximate_inverse;
use super::{
    Conversion, ConversionOperation, CoordinateOperation, OperationMethod, ProjBasedOperation,
    Transformation,
};
use crate::CoreError;
use crate::metadata::Identifier;
use crate::object::ObjectProperties;
use crate::proj_string::writer::{ProjStringExport, ProjStringOptions};

const INVERSE_OF: &str = "Inverse of ";

/// The identifier space without `INVERSE(...)`.
fn original_space(space: &str) -> Option<&str> {
    space
        .strip_prefix("INVERSE(")
        .and_then(|rest| rest.strip_suffix(')'))
}

/// The properties with another name and other identifier spaces.
fn renamed(
    properties: &ObjectProperties,
    name: String,
    space: impl Fn(&str) -> String,
) -> ObjectProperties {
    properties.identifiers().iter().fold(
        ObjectProperties::new(name).with_remarks(properties.remarks()),
        |renamed, id| {
            let space = space(id.code_space().unwrap_or(""));
            renamed.with_id(Identifier::new(space, id.code()))
        },
    )
}

/// Upstream's `createPropertiesForInverse` of a method.
fn inverted_method(method: &OperationMethod) -> OperationMethod {
    let properties = method.properties();
    let name = properties.name();
    let name = match name.strip_prefix(INVERSE_OF) {
        Some(forward) => forward.to_owned(),
        None if name.is_empty() => String::new(),
        None => format!("{INVERSE_OF}{name}"),
    };
    let space = |space: &str| match original_space(space) {
        Some(original) => original.to_owned(),
        None => format!("INVERSE({space})"),
    };
    OperationMethod::new(renamed(properties, name, space))
}

/// What upstream removes from the names and identifiers when it reads an
/// inverse conversion.
fn forward_properties(properties: &ObjectProperties) -> ObjectProperties {
    let name = properties.name();
    let name = name.strip_prefix(INVERSE_OF).unwrap_or(name).to_owned();
    renamed(properties, name, |space| {
        original_space(space).unwrap_or(space).to_owned()
    })
    .with_deprecated(properties.is_deprecated())
}

/// Upstream's `InverseTransformation`: the same values the other way round.
fn used_backwards(forward: &Transformation, properties: ObjectProperties) -> Transformation {
    let mut inverse = Transformation::new(
        properties,
        Arc::clone(forward.target_crs()),
        Arc::clone(forward.source_crs()),
        inverted_method(forward.method()),
        forward.values().to_vec(),
    );
    if let Some(crs) = forward.interpolation_crs() {
        inverse = inverse.with_interpolation_crs(Arc::clone(crs));
    }
    for accuracy in forward.accuracies() {
        inverse = inverse.with_accuracy(accuracy.clone());
    }
    for domain in forward.domains() {
        inverse = inverse.with_domain(domain.clone());
    }
    inverse
}

/// Copies the uses and the interpolation CRS.
fn with_rest(mut conversion: Conversion, from: &Conversion) -> Conversion {
    for domain in from.domains() {
        conversion = conversion.with_domain(domain.clone());
    }
    if let Some(crs) = from.interpolation_crs() {
        conversion = conversion.with_interpolation_crs(Arc::clone(crs));
    }
    conversion
}

impl CoordinateOperation {
    /// The operation that WKT and PROJJSON hold for an inverse. `None` for
    /// other operations, and for an inverse that upstream cannot write.
    pub(crate) fn written_inverse(&self) -> Option<Self> {
        let Self::Inverse(forward) = self else {
            return None;
        };
        match forward.as_ref() {
            Self::Conversion(forward) => {
                let forward = forward.conversion();
                let inverse = Conversion::new(
                    self.properties(),
                    inverted_method(forward.method()),
                    forward.values().to_vec(),
                );
                let inverse = with_rest(inverse, forward);
                Some(Self::Conversion(ConversionOperation::new(inverse)))
            }
            Self::Transformation(forward) => {
                let inverse = approximate_inverse(forward, self.properties())
                    .unwrap_or_else(|| used_backwards(forward, self.properties()));
                Some(Self::Transformation(inverse))
            }
            Self::ProjBased(forward) => {
                let text = self.to_proj_string(&ProjStringOptions::new()).ok()?;
                let properties = self.properties();
                Some(Self::ProjBased(forward.written_backwards(properties, text)))
            }
            _ => None,
        }
    }

    /// The operation of a conversion that was read as a step. Names of the
    /// conversion and its method that start with `Inverse of` mean an inverse.
    ///
    /// # Errors
    /// Returns an error if the inverse cannot be made.
    pub(crate) fn from_written_conversion(conversion: Conversion) -> Result<Self, CoreError> {
        let is_inverse = |name: &str| name.starts_with(INVERSE_OF);
        if !is_inverse(conversion.properties().name())
            || !is_inverse(conversion.method().properties().name())
        {
            return Ok(Self::Conversion(ConversionOperation::new(conversion)));
        }
        let method = OperationMethod::new(forward_properties(conversion.method().properties()));
        let forward = Conversion::new(
            forward_properties(conversion.properties()),
            method,
            conversion.values().to_vec(),
        );
        let forward = with_rest(forward, &conversion);
        Self::Conversion(ConversionOperation::new(forward)).inverse()
    }
}

impl ProjBasedOperation {
    /// The method that holds the PROJ string in WKT and PROJJSON.
    fn written_method(&self) -> OperationMethod {
        // Upstream marks the text that it collected from other operations.
        let mark = if self.steps.is_some() {
            " (approximate)"
        } else {
            ""
        };
        let name = format!("PROJ-based operation method{mark}: {}", self.proj_string());
        OperationMethod::new(ObjectProperties::new(name))
    }

    /// The operation of the inverse, whose PROJ string is `text`.
    fn written_backwards(&self, properties: ObjectProperties, text: String) -> Self {
        Self {
            properties,
            text,
            source: self.target.clone(),
            target: self.source.clone(),
            ..self.clone()
        }
    }

    /// The conversion that texts hold for an operation without CRSs.
    pub(crate) fn as_conversion(&self) -> Conversion {
        Conversion::new(self.properties.clone(), self.written_method(), Vec::new())
    }

    /// The transformation that texts hold for an operation with two CRSs.
    pub(crate) fn as_transformation(&self) -> Option<Transformation> {
        let mut transformation = Transformation::new(
            self.properties.clone(),
            Arc::clone(self.source.as_ref()?),
            Arc::clone(self.target.as_ref()?),
            self.written_method(),
            Vec::new(),
        );
        if let Some(crs) = &self.interpolation {
            transformation = transformation.with_interpolation_crs(Arc::clone(crs));
        }
        for accuracy in &self.accuracies {
            transformation = transformation.with_accuracy(accuracy.clone());
        }
        if let Some(version) = &self.version {
            transformation = transformation.with_version(version.clone());
        }
        for domain in &self.domains {
            transformation = transformation.with_domain(domain.clone());
        }
        Some(transformation)
    }
}
