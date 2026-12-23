// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp
// Upstream: PROJ/src/iso19111/operation/oputils.cpp

//! Joining operations into one, with its area and accuracy.

use super::{ConcatenatedOperation, CoordinateOperation};
use crate::error::CoreError;
use crate::metadata::{Extent, PositionalAccuracy};
use crate::number_format::format_number;
use crate::object::{Criterion, ObjectDomain, ObjectProperties};
use crate::proj_string::writer::{ProjStringExport, ProjStringOptions};

impl CoordinateOperation {
    /// Whether this is a conversion, maybe used backwards.
    #[must_use]
    pub fn is_conversion(&self) -> bool {
        match self {
            Self::Conversion(_) => true,
            Self::Inverse(forward) => forward.is_conversion(),
            _ => false,
        }
    }

    /// The steps of a concatenated operation.
    #[must_use]
    pub fn steps(&self) -> Option<&[Self]> {
        match self {
            Self::Concatenated(chain) => Some(chain.operations()),
            _ => None,
        }
    }
}

/// An area of use, or `Disjoint` if the areas of the steps have nothing in
/// common.
pub enum Area {
    /// No step has an area.
    Unknown,
    /// The common area.
    Known(Extent),
    /// The areas have nothing in common.
    Disjoint,
}

impl Area {
    /// The extent, if it is known.
    #[must_use]
    pub fn known(self) -> Option<Extent> {
        match self {
            Self::Known(extent) => Some(extent),
            _ => None,
        }
    }
}

/// Upstream's `getExtent` of an operation. A conversion is used everywhere.
#[must_use]
pub fn area_of(operation: &CoordinateOperation) -> Area {
    if operation.is_conversion() {
        return Area::Known(Extent::world());
    }
    if let Some(domain) = operation.domains().first() {
        return domain
            .domain_of_validity()
            .map_or(Area::Unknown, |extent| Area::Known(extent.clone()));
    }
    operation.steps().map_or(Area::Unknown, common_area)
}

/// The common area of the steps.
#[must_use]
pub fn common_area(operations: &[CoordinateOperation]) -> Area {
    let mut common: Option<Extent> = None;
    for operation in operations {
        match area_of(operation) {
            Area::Disjoint => return Area::Disjoint,
            Area::Unknown => {}
            Area::Known(extent) => {
                common = match common {
                    None => Some(extent),
                    Some(common) => match common.intersection(&extent) {
                        Some(both) => Some(both),
                        None => return Area::Disjoint,
                    },
                }
            }
        }
    }
    common.map_or(Area::Unknown, Area::Known)
}

/// Upstream's `getAccuracy`: in metres, or -1 if it is not known.
#[must_use]
pub fn accuracy(operation: &CoordinateOperation) -> f64 {
    if operation.is_conversion() {
        return 0.0;
    }
    match operation.accuracies().first() {
        Some(accuracy) => accuracy.value().trim().parse().unwrap_or(-1.0),
        None => operation.steps().map_or(-1.0, sum_of_accuracies),
    }
}

/// The accuracy of operations that are used one after the other.
#[must_use]
pub fn sum_of_accuracies(operations: &[CoordinateOperation]) -> f64 {
    const ENSEMBLE_ETRS89: f64 = 0.1;
    let mut total = -1.0;
    let mut next = None;
    let mut rest = operations.iter().peekable();
    while let Some(operation) = rest.next() {
        let own = next.take().unwrap_or_else(|| accuracy(operation));
        if own < 0.0 {
            return -1.0;
        }
        if total < 0.0 {
            total = 0.0;
        }
        if own > 0.0
            && let Some(following) = rest.peek()
        {
            let other = accuracy(following);
            if other >= 0.0 {
                next = Some(other);
            }
            // Two changes between realizations of ETRS89 count once.
            if other > 0.0
                && own.max(other) <= ENSEMBLE_ETRS89
                && is_within_etrs89(operation, following)
                && [operation, following].iter().any(|step| is_noop(step))
            {
                total += own.max(other);
                next = None;
                rest.next();
                continue;
            }
        }
        total += own;
    }
    total
}

fn is_noop(operation: &CoordinateOperation) -> bool {
    let text = operation.to_proj_string(&ProjStringOptions::new());
    text.is_ok_and(|text| text == "+proj=noop")
}

fn is_within_etrs89(first: &CoordinateOperation, second: &CoordinateOperation) -> bool {
    let (Some(from), Some(middle), Some(to)) =
        (first.source_crs(), first.target_crs(), second.target_crs())
    else {
        return false;
    };
    let middle = middle.properties().name();
    (middle == "ETRS89" || middle.starts_with("ETRF"))
        && from.properties().name().starts_with("ETRS89-")
        && to.properties().name().starts_with("ETRS89-")
}

fn is_inverse_pair(
    first: &CoordinateOperation,
    second: &CoordinateOperation,
) -> Result<bool, CoreError> {
    if !first.is_equivalent_to(&second.inverse()?, Criterion::Equivalent) {
        return Ok(false);
    }
    Ok(match (first.source_crs(), second.target_crs()) {
        (Some(from), Some(to)) => from.is_equivalent_to(to, Criterion::Equivalent, None),
        _ => false,
    })
}

/// Upstream's `ConcatenatedOperation::createComputeMetadata`. A single step is
/// returned as it is, and a step that undoes the one before it is left out.
///
/// # Errors
/// Returns an error if steps do not fit together, or, with `check_extent`, if
/// their areas of use have nothing in common.
pub fn join_operations(
    parts: Vec<CoordinateOperation>,
    check_extent: bool,
) -> Result<CoordinateOperation, CoreError> {
    if parts.len() == 1
        && let Some(only) = parts.first()
    {
        return Ok(only.clone());
    }
    let is_ballpark = parts
        .iter()
        .any(CoordinateOperation::has_ballpark_transformation);
    let mut flat = Vec::with_capacity(parts.len());
    for part in parts {
        match part.steps() {
            Some(inner) => flat.extend_from_slice(inner),
            None => flat.push(part),
        }
    }
    if flat.len() > 2 {
        loop {
            let mut pair = None;
            for (i, both) in flat.windows(2).enumerate() {
                if let [first, second] = both
                    && is_inverse_pair(first, second)?
                {
                    pair = Some(i);
                    break;
                }
            }
            let Some(at) = pair else {
                break;
            };
            flat.drain(at..at + 2);
            if flat.len() <= 2 {
                break;
            }
        }
    }
    if flat.len() == 1
        && let Some(only) = flat.first()
    {
        return Ok(only.clone());
    }
    let extent = match common_area(&flat) {
        Area::Disjoint if check_extent => return Err(CoreError::EmptyIntersection),
        area => area.known(),
    };
    let accuracy = sum_of_accuracies(&flat);
    let accuracies = if accuracy >= 0.0 {
        vec![PositionalAccuracy::new(format_number(accuracy))]
    } else {
        Vec::new()
    };
    let mut chain = ConcatenatedOperation::new(ObjectProperties::default(), flat, accuracies)?
        .with_computed_name();
    if let Some(extent) = extent {
        chain = chain.with_domain(ObjectDomain::new(None, Some(extent)));
    }
    let mut operation = CoordinateOperation::Concatenated(chain);
    operation.set_ballpark_transformation(is_ballpark);
    Ok(operation)
}
