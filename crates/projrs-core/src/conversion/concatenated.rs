// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp

//! Operations that are done one after the other.
//!
//! EPSG does not say in which direction each step is used, and conversions in a
//! chain have no CRSs. [`fix_steps`] finds both, as upstream does.

use std::sync::Arc;

use super::coordinate_operation::operation_name;
use super::epochs::Epochs;
use super::{
    Conversion, ConversionOperation, CoordinateOperation, OperationMethod, Transformation, codes,
};
use crate::CoreError;
use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use crate::crs::{Crs, VerticalCrs};
use crate::metadata::PositionalAccuracy;
use crate::object::{Criterion, ObjectDomain, ObjectProperties};

/// The NADCON5 file with all three differences.
const THREE_DIFFERENCES_FILE: &str = "Latitude, longitude and ellipsoidal height difference file";

/// Several operations, one after the other.
#[derive(Clone, Debug, PartialEq)]
pub struct ConcatenatedOperation {
    properties: ObjectProperties,
    domains: Vec<ObjectDomain>,
    operations: Vec<CoordinateOperation>,
    source: Arc<Crs>,
    target: Arc<Crs>,
    interpolation: Option<Arc<Crs>>,
    accuracies: Vec<PositionalAccuracy>,
    version: Option<String>,
    ballpark: bool,
    pub(super) epochs: Epochs,
    computed_name: bool,
}

impl ConcatenatedOperation {
    /// Chains operations. Each must start with the CRS where the one before it
    /// ends.
    ///
    /// # Errors
    /// Returns an error if there are fewer than 2 operations, if one lacks a
    /// CRS, or if the CRSs do not fit together.
    pub fn new(
        properties: ObjectProperties,
        operations: Vec<CoordinateOperation>,
        accuracies: Vec<PositionalAccuracy>,
    ) -> Result<Self, CoreError> {
        if operations.len() < 2 {
            return Err(invalid(
                "a concatenated operation needs at least 2 operations",
            ));
        }
        let mut last_target: Option<&Arc<Crs>> = None;
        let mut interpolation: Option<&Arc<Crs>> = None;
        let mut is_interpolation_valid = true;
        for operation in &operations {
            if is_interpolation_valid {
                let own = operation.interpolation_crs();
                match (interpolation, own) {
                    (None, _) => interpolation = own,
                    (Some(known), Some(own))
                        if own.is_equivalent_to(known, Criterion::Equivalent, None) => {}
                    _ => {
                        interpolation = None;
                        is_interpolation_valid = false;
                    }
                }
            }
            let (Some(source), Some(target)) = (operation.source_crs(), operation.target_crs())
            else {
                return Err(invalid("an operation lacks a source or target CRS"));
            };
            if last_target.is_some_and(|last| !are_same(source, last)) {
                return Err(invalid("the CRSs of the operations do not chain"));
            }
            last_target = Some(target);
        }
        let (Some(source), Some(target)) = (
            operations.first().and_then(CoordinateOperation::source_crs),
            last_target,
        ) else {
            return Err(invalid("an operation lacks a source or target CRS"));
        };
        // From a height over a geographic CRS to a height, the grids are read in
        // the geographic CRS.
        if interpolation.is_none()
            && matches!(**source, Crs::Vertical(_))
            && matches!(**target, Crs::Vertical(_))
            && let [first, second] = operations.as_slice()
            && let (Some(middle), Some(other)) = (first.target_crs(), second.source_crs())
            && is_geographic(middle)
            && is_geographic(other)
            && middle.is_equivalent_to(other, Criterion::Equivalent, None)
        {
            interpolation = Some(middle);
        }
        let ballpark = operations
            .iter()
            .any(CoordinateOperation::has_ballpark_transformation);
        let (source, target) = (Arc::clone(source), Arc::clone(target));
        let interpolation = interpolation.map(Arc::clone);
        Ok(Self {
            properties,
            domains: Vec::new(),
            operations,
            source,
            target,
            interpolation,
            accuracies,
            version: None,
            ballpark,
            epochs: Epochs::default(),
            computed_name: false,
        })
    }

    /// Gives the operation the name made from its steps. An inverse then
    /// makes its name from the inverted steps.
    #[must_use]
    pub fn with_computed_name(mut self) -> Self {
        self.properties = self
            .properties
            .with_name(concatenated_name(&self.operations));
        self.computed_name = true;
        self
    }

    /// Whether a datum or height change is only guessed.
    #[must_use]
    pub const fn has_ballpark_transformation(&self) -> bool {
        self.ballpark
    }

    pub(super) const fn properties_mut(&mut self) -> &mut ObjectProperties {
        &mut self.properties
    }

    pub(super) const fn set_ballpark_transformation(&mut self, ballpark: bool) {
        self.ballpark = ballpark;
    }

    /// This chain backwards, with the given steps.
    pub(super) fn reversed(
        &self,
        properties: ObjectProperties,
        operations: Vec<CoordinateOperation>,
    ) -> Self {
        let properties = if self.computed_name {
            properties.with_name(concatenated_name(&operations))
        } else {
            properties
        };
        Self {
            properties,
            domains: self.domains.clone(),
            operations,
            source: Arc::clone(&self.target),
            target: Arc::clone(&self.source),
            interpolation: self.interpolation.clone(),
            accuracies: self.accuracies.clone(),
            version: None,
            ballpark: self.ballpark,
            epochs: self.epochs.swapped(),
            computed_name: self.computed_name,
        }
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

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// What the operation is used for, and where.
    #[must_use]
    pub fn domains(&self) -> &[ObjectDomain] {
        &self.domains
    }

    /// The steps, in order.
    #[must_use]
    pub fn operations(&self) -> &[CoordinateOperation] {
        &self.operations
    }

    /// The CRS of the input.
    #[must_use]
    pub const fn source_crs(&self) -> &Arc<Crs> {
        &self.source
    }

    /// The CRS of the output.
    #[must_use]
    pub const fn target_crs(&self) -> &Arc<Crs> {
        &self.target
    }

    /// The CRS in which all grids are read.
    #[must_use]
    pub const fn interpolation_crs(&self) -> Option<&Arc<Crs>> {
        self.interpolation.as_ref()
    }

    /// The accuracies.
    #[must_use]
    pub fn accuracies(&self) -> &[PositionalAccuracy] {
        &self.accuracies
    }

    /// The version of the operation.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    /// Upstream's `setCRSsUpdateInverse`: the first and last steps follow.
    pub(super) fn set_crs(&mut self, source: Arc<Crs>, target: Arc<Crs>) {
        if let Some(first) = self.operations.first_mut()
            && let Some(first_target) = first.target_crs().map(Arc::clone)
        {
            first.set_crs(Arc::clone(&source), first_target);
        }
        if let Some(last) = self.operations.last_mut()
            && let Some(last_source) = last.source_crs().map(Arc::clone)
        {
            last.set_crs(last_source, Arc::clone(&target));
        }
        self.source = source;
        self.target = target;
    }
}

/// Upstream's `computeConcatenatedName`.
fn concatenated_name(operations: &[CoordinateOperation]) -> String {
    let names: Vec<String> = operations
        .iter()
        .map(|operation| {
            let properties = operation.properties();
            match properties.name() {
                "" => "unnamed".to_owned(),
                name => name.to_owned(),
            }
        })
        .collect();
    names.join(" + ")
}

const fn invalid(reason: &'static str) -> CoreError {
    CoreError::InvalidOperation { reason }
}

/// Upstream's `areCRSMoreOrLessEquivalent`.
fn are_same(a: &Crs, b: &Crs) -> bool {
    if let ([first], [second]) = (a.properties().identifiers(), b.properties().identifiers())
        && first.code() == second.code()
        && first.code_space() == second.code_space()
    {
        return true;
    }
    if a.is_equivalent_to(b, Criterion::Equivalent, None) {
        return true;
    }
    // A compound CRS stands for its height here.
    match (a, b) {
        (Crs::Compound(a), b) if !matches!(b, Crs::Compound(_)) => {
            a.components().get(1).is_some_and(|a| are_same(a, b))
        }
        (a, Crs::Compound(b)) if !matches!(a, Crs::Compound(_)) => {
            b.components().get(1).is_some_and(|b| are_same(a, b))
        }
        _ => false,
    }
}

fn is_geographic(crs: &Crs) -> bool {
    matches!(crs, Crs::Geodetic(crs) if crs.is_geographic())
}

fn is_geocentric(crs: &Crs) -> bool {
    matches!(crs, Crs::Geodetic(crs) if crs.is_geocentric())
}

/// Whether one CRS is geographic and the other geocentric.
fn differ_in_space(a: &Crs, b: &Crs) -> bool {
    is_geographic(a) && is_geocentric(b) || is_geocentric(a) && is_geographic(b)
}

/// The base and the conversion of a derived or projected CRS, also inside a
/// compound CRS.
fn derived(crs: &Crs) -> Option<(Crs, &Conversion)> {
    match crs {
        Crs::Projected(crs) => Some((Crs::Geodetic((**crs.base()).clone()), crs.conversion())),
        Crs::DerivedProjected(crs) => {
            Some((Crs::Projected((**crs.base()).clone()), crs.conversion()))
        }
        Crs::Geodetic(crs) => Some((
            Crs::Geodetic((**crs.base()?).clone()),
            crs.conversion()?.as_ref(),
        )),
        Crs::Vertical(crs) => Some((
            Crs::Vertical((**crs.base()?).clone()),
            crs.conversion()?.as_ref(),
        )),
        Crs::Temporal(crs) => Some((
            Crs::Temporal((**crs.base()?).clone()),
            crs.conversion()?.as_ref(),
        )),
        Crs::Engineering(crs) => Some((
            Crs::Engineering((**crs.base()?).clone()),
            crs.conversion()?.as_ref(),
        )),
        Crs::Parametric(crs) => Some((
            Crs::Parametric((**crs.base()?).clone()),
            crs.conversion()?.as_ref(),
        )),
        Crs::Compound(crs) => derived(crs.components().first()?),
        Crs::Bound(_) => None,
    }
}

fn is_axis_order_reversal(operation: &CoordinateOperation) -> bool {
    operation.source_crs().is_none()
        && operation.target_crs().is_none()
        && operation
            .as_conversion()
            .is_some_and(|conversion| matches!(conversion.method().epsg_code(), Some(9843 | 9844)))
}

fn geographic_geocentric(source: Arc<Crs>, target: Arc<Crs>) -> CoordinateOperation {
    let name = operation_name("Conversion", &source, &target);
    let method = OperationMethod::from_code(codes::METHOD_GEOGRAPHIC_GEOCENTRIC)
        .unwrap_or_else(|| OperationMethod::new(ObjectProperties::default()));
    let conversion = Conversion::new(ObjectProperties::new(name), method, Vec::new());
    CoordinateOperation::Conversion(ConversionOperation::new(conversion).with_crs(source, target))
}

fn invert(operation: &mut CoordinateOperation) -> Result<(), CoreError> {
    *operation = operation.inverse()?;
    Ok(())
}

fn source_of(operations: &[CoordinateOperation], i: usize) -> Option<Arc<Crs>> {
    operations.get(i)?.source_crs().map(Arc::clone)
}

fn target_of(operations: &[CoordinateOperation], i: usize) -> Option<Arc<Crs>> {
    operations.get(i)?.target_crs().map(Arc::clone)
}

/// Gives the steps of a concatenated operation their CRSs and directions.
///
/// With `may_invert`, the database did not give the directions.
///
/// # Errors
/// Returns an error if the steps do not lead from `source` to `target`.
pub fn fix_steps(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    operations: &mut Vec<CoordinateOperation>,
    may_invert: bool,
) -> Result<(), CoreError> {
    fix_ends(source, target, operations, may_invert)?;
    let mut i = 0;
    // Steps can be inserted while this runs.
    while i < operations.len() {
        fix_step(source, target, operations, i, may_invert)?;
        i += 1;
    }
    check_ends(source, target, operations)
}

/// An axis order change at an end, and a first or last step that is backwards.
fn fix_ends(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    operations: &mut [CoordinateOperation],
    may_invert: bool,
) -> Result<(), CoreError> {
    let count = operations.len();
    if let Some(first) = operations.first_mut()
        && is_axis_order_reversal(first)
    {
        let reversed = Arc::new(source.swap_axes_for_visualization()?);
        first.set_crs(Arc::clone(source), reversed);
    }
    if count >= 2
        && let Some(last) = operations.last_mut()
        && is_axis_order_reversal(last)
    {
        let reversed = Arc::new(target.swap_axes_for_visualization()?);
        last.set_crs(reversed, Arc::clone(target));
    }
    if !may_invert || count < 2 {
        return Ok(());
    }
    if let Some(first) = operations.first_mut()
        && let (Some(from), Some(to)) = (first.source_crs(), first.target_crs())
        && !are_same(from, source)
        && are_same(to, source)
    {
        invert(first)?;
    }
    if let Some(last) = operations.last_mut()
        && let (Some(from), Some(to)) = (last.source_crs(), last.target_crs())
        && !are_same(to, target)
        && are_same(from, target)
    {
        invert(last)?;
    }
    Ok(())
}

fn fix_step(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    operations: &mut Vec<CoordinateOperation>,
    i: usize,
    may_invert: bool,
) -> Result<(), CoreError> {
    let count = operations.len();
    let Some(operation) = operations.get(i) else {
        return Ok(());
    };
    let is_conversion = operation.as_conversion().is_some();
    let own = operation
        .source_crs()
        .map(Arc::clone)
        .zip(operation.target_crs().map(Arc::clone));
    let has_no_crs = operation.source_crs().is_none() && operation.target_crs().is_none();

    if is_conversion && i == 0 && has_no_crs {
        fix_first_conversion(source, operations, may_invert)
    } else if is_conversion && i + 1 == count && has_no_crs {
        fix_last_conversion(target, operations, may_invert)
    } else if is_conversion && i > 0 && i + 1 < count {
        fix_middle_conversion(operations, i, may_invert)
    } else if let (false, Some((from, to))) = (is_conversion, own) {
        fix_transformation(source, target, operations, i, (&from, &to), may_invert)
    } else {
        Ok(())
    }
}

fn fix_first_conversion(
    source: &Arc<Crs>,
    operations: &mut [CoordinateOperation],
    may_invert: bool,
) -> Result<(), CoreError> {
    let mut next_source = source_of(operations, 1);
    let next_target = target_of(operations, 1);
    let has_next = operations.len() > 1;
    let Some(operation) = operations.first_mut() else {
        return Ok(());
    };
    let Some((base, _)) = derived(source) else {
        if let Some(next) = next_source {
            operation.set_crs(Arc::clone(source), next);
        }
        return Ok(());
    };
    if has_next {
        // The next step may itself be backwards.
        if let (Some(from), Some(to)) = (&next_source, &next_target)
            && !are_same(from, &base)
            && are_same(to, &base)
        {
            next_source = Some(Arc::clone(to));
        }
    }
    let next = next_source.unwrap_or_else(|| Arc::new(base));
    if matches!(operation, CoordinateOperation::Inverse(_)) {
        operation.set_crs(Arc::clone(source), next);
    } else if may_invert {
        operation.set_crs(next, Arc::clone(source));
        invert(operation)?;
    }
    Ok(())
}

fn fix_last_conversion(
    target: &Arc<Crs>,
    operations: &mut [CoordinateOperation],
    may_invert: bool,
) -> Result<(), CoreError> {
    let Some(last) = operations.len().checked_sub(1) else {
        return Ok(());
    };
    let previous = last.checked_sub(1);
    let mut from = previous.and_then(|i| target_of(operations, i));
    if let Some((base, _)) = derived(target) {
        // The previous step may itself be backwards.
        if let Some(i) = previous
            && let Some(found) = &from
            && !are_same(found, &base)
            && let Some(other) = source_of(operations, i)
            && are_same(&other, &base)
        {
            from = Some(other);
            if let Some(operation) = operations.get_mut(i) {
                invert(operation)?;
            }
        }
        let from = from.unwrap_or_else(|| Arc::new(base));
        if let Some(operation) = operations.get_mut(last) {
            operation.set_crs(from, Arc::clone(target));
        }
    } else if let Some(from) = from
        && let Some(operation) = operations.get_mut(last)
    {
        if may_invert
            && let Some((_, deriving)) = derived(&from)
            && let CoordinateOperation::Conversion(own) = operation
            && own
                .conversion()
                .is_equivalent_to(deriving, Criterion::Equivalent)
        {
            invert(operation)?;
        }
        operation.set_crs(from, Arc::clone(target));
    }
    Ok(())
}

fn fix_middle_conversion(
    operations: &mut [CoordinateOperation],
    i: usize,
    may_invert: bool,
) -> Result<(), CoreError> {
    let from = target_of(operations, i - 1);
    let to = source_of(operations, i + 1);
    let Some(from) = from else {
        return Ok(());
    };
    if let Some(to) = to {
        // From a projected to a geographic CRS, the projection is backwards.
        if may_invert && matches!(*from, Crs::Projected(_)) && is_geographic(&to) {
            if let Some(operation) = operations.get_mut(i) {
                invert(operation)?;
                operation.set_crs(from, to);
            }
            return Ok(());
        }
        let Some(operation) = operations.get_mut(i) else {
            return Ok(());
        };
        operation.set_crs(Arc::clone(&from), to);
        // Such as "NAVD88 height to NAVD88 depth" before "LMSL to NAVD88
        // depth": the next step must be backwards.
        let name = operation.properties();
        let Some((_, converted)) = name.name().split_once(" to ") else {
            return Ok(());
        };
        let Some(next) = operations.get_mut(i + 1) else {
            return Ok(());
        };
        let next_name = next.properties();
        if may_invert
            && let Some((next_from, next_to)) = next_name.name().split_once(" to ")
            && next_to.contains(converted)
            && !next_from.contains(converted)
            && next.source_crs().is_some()
        {
            invert(next)?;
            let next_source = next.source_crs().map(Arc::clone);
            if let (Some(to), Some(operation)) = (next_source, operations.get_mut(i)) {
                operation.set_crs(from, to);
            }
        }
    } else if let Some(operation) = operations.get_mut(i)
        && operation
            .as_conversion()
            .and_then(|conversion| conversion.method().epsg_code())
            == Some(codes::METHOD_HEIGHT_DEPTH_REVERSAL)
        && let Some(depth) = depth_of(&from)?
    {
        operation.set_crs(from, Arc::new(depth));
    }
    Ok(())
}

/// The depth CRS of a vertical CRS whose name ends with ` height`.
fn depth_of(crs: &Crs) -> Result<Option<Crs>, CoreError> {
    let Crs::Vertical(height) = crs else {
        return Ok(None);
    };
    let Some(name) = height.properties().name().strip_suffix(" height") else {
        return Ok(None);
    };
    let Some(axis) = height.coordinate_system().axes().first() else {
        return Ok(None);
    };
    if axis.direction() != AxisDirection::Up {
        return Ok(None);
    }
    let depth = Axis::new(
        ObjectProperties::new("Gravity-related depth"),
        "D",
        AxisDirection::Down,
        axis.unit().clone(),
    );
    let system = CoordinateSystem::new(
        CoordinateSystemKind::Vertical,
        ObjectProperties::default(),
        vec![depth],
    )?;
    let properties = ObjectProperties::new(format!("{name} depth"));
    Ok(Some(
        VerticalCrs::new(properties, height.datum().clone(), system)?.into(),
    ))
}

/// A transformation that EPSG gives in the other direction, or with other CRSs
/// than its neighbors.
fn fix_transformation(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    operations: &mut Vec<CoordinateOperation>,
    i: usize,
    (from, to): (&Arc<Crs>, &Arc<Crs>),
    may_invert: bool,
) -> Result<(), CoreError> {
    let previous = match i.checked_sub(1) {
        None => Arc::clone(source),
        Some(before) => target_of(operations, before)
            .ok_or_else(|| invalid("cannot determine the target CRS of a step"))?,
    };
    let has_same_name = |a: &Crs, b: &Crs| a.properties().name() == b.properties().name();
    if are_same(from, &previous) {
    } else if may_invert && are_same(to, &previous) {
        if let Some(operation) = operations.get_mut(i) {
            invert(operation)?;
        }
    } else if has_same_name(from, &previous) && differ_in_space(from, &previous) {
        // EPSG:9103 chains a geographic and a geocentric CRS.
        operations.insert(i, geographic_geocentric(previous, Arc::clone(from)));
    } else if has_same_name(to, &previous) && differ_in_space(to, &previous) {
        operations.insert(i, geographic_geocentric(previous, Arc::clone(to)));
    } else if i + 1 == operations.len()
        && has_same_name(from, &previous)
        && has_same_name(to, target)
        && is_geographic(target)
        && axis_count(&previous) == Some(3)
        && axis_count(from) == Some(2)
        && axis_count(to) == Some(2)
    {
        // NADCON5 (3D) is registered between the 2D CRSs.
        if let Some(operation) = operations.get_mut(i)
            && let CoordinateOperation::Transformation(transformation) = operation
            && is_three_dimensional(transformation)
        {
            operation.set_crs(previous, Arc::clone(target));
        }
    }
    Ok(())
}

/// The number of axes of a geographic CRS.
fn axis_count(crs: &Crs) -> Option<usize> {
    match crs {
        Crs::Geodetic(crs) if crs.is_geographic() => Some(crs.coordinate_system().axes().len()),
        _ => None,
    }
}

fn is_three_dimensional(transformation: &Transformation) -> bool {
    transformation.method().epsg_code() == Some(1075)
        || transformation
            .operation()
            .value_by_name(THREE_DIFFERENCES_FILE)
            .is_some()
}

fn check_ends(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
    operations: &mut Vec<CoordinateOperation>,
) -> Result<(), CoreError> {
    let first = operations.first().and_then(CoordinateOperation::source_crs);
    if first.is_some_and(|first| !are_same(first, source)) {
        return Err(invalid(
            "the source CRS of the first step is not that of the concatenated operation",
        ));
    }
    let Some(last) = operations.last().and_then(CoordinateOperation::target_crs) else {
        return Ok(());
    };
    if are_same(last, target) {
        return Ok(());
    }
    if last.properties().name() == target.properties().name() && differ_in_space(last, target) {
        let added = geographic_geocentric(Arc::clone(last), Arc::clone(target));
        operations.push(added);
        return Ok(());
    }
    Err(invalid(
        "the target CRS of the last step is not that of the concatenated operation",
    ))
}
