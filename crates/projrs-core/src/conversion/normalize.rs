// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/crs.cpp

//! Operations whose CRSs have the axis that points east first.

use std::sync::Arc;

use super::{ConcatenatedOperation, Conversion, ConversionOperation, CoordinateOperation};
use crate::CoreError;
use crate::crs::Crs;
use crate::metadata::Identifier;
use crate::object::ObjectProperties;

const NORMALIZED: &str = " (with axis order normalized for visualization)";

/// Upstream's `hasNoHorizontalAxes`.
fn has_only_heights(crs: &Crs) -> bool {
    match crs {
        Crs::Vertical(_) => true,
        Crs::Compound(crs) => crs
            .components()
            .first()
            .is_some_and(|crs| has_only_heights(crs)),
        _ => false,
    }
}

fn reversal(source: Arc<Crs>, target: Arc<Crs>) -> Result<CoordinateOperation, CoreError> {
    let name = ObjectProperties::new("axis order change (2D)");
    let conversion = Conversion::axis_order_reversal(name, false)?;
    let operation = ConversionOperation::new(conversion).with_crs(source, target);
    Ok(CoordinateOperation::Conversion(operation))
}

/// The properties of an operation that was made from another one.
fn derived_properties(operation: &CoordinateOperation) -> ObjectProperties {
    let old = operation.properties();
    let mut new = ObjectProperties::new(if old.name().is_empty() {
        String::new()
    } else {
        format!("{}{NORMALIZED}", old.name())
    });
    for id in old.identifiers() {
        let authority = id.code_space().unwrap_or("");
        new = new.with_id(Identifier::new(
            format!("DERIVED_FROM({authority})"),
            id.code(),
        ));
    }
    new.with_remarks(old.remarks())
}

impl CoordinateOperation {
    /// Returns the operation between CRSs with longitude before latitude, or
    /// easting before northing.
    ///
    /// # Errors
    /// Returns an error if the operation has no source or target CRS.
    pub fn normalize_axis_order(&self) -> Result<Self, CoreError> {
        let (Some(source), Some(target)) = (self.source_crs(), self.target_crs()) else {
            return Err(CoreError::InvalidOperation {
                reason: "the operation has no source or target CRS",
            });
        };
        let mut swaps_source = source.needs_axis_swap();
        let mut swaps_target = target.needs_axis_swap();
        // Without horizontal axes, the axes of the other CRS go through.
        match (has_only_heights(source), has_only_heights(target)) {
            (false, true) => swaps_target = swaps_source,
            (true, false) => swaps_source = swaps_target,
            _ => {}
        }
        if !swaps_source && !swaps_target {
            return Ok(self.clone());
        }
        let mut steps = Vec::new();
        if swaps_source {
            let normalized = Arc::new(source.normalize_axis_order()?);
            steps.push(reversal(normalized, Arc::clone(source))?);
        }
        match self {
            Self::Concatenated(chain) => steps.extend_from_slice(chain.operations()),
            _ => steps.push(self.clone()),
        }
        if swaps_target {
            let normalized = Arc::new(target.normalize_axis_order()?);
            steps.push(reversal(Arc::clone(target), normalized)?);
        }
        let accuracies = self.accuracies().to_vec();
        let mut operation =
            ConcatenatedOperation::new(derived_properties(self), steps, accuracies)?;
        for domain in self.domains() {
            operation = operation.with_domain(domain.clone());
        }
        // Upstream keeps the epochs of the operation.
        operation.epochs = self.epochs();
        Ok(Self::Concatenated(operation))
    }
}
