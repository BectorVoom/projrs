// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The state of one search, and which way it takes for a pair of CRSs.

use std::collections::HashMap;
use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, NameType, OperationCatalog};
use projrs_core::conversion::{
    Conversion, CoordinateOperation, OperationMethod, OperationParameter, OperationParameterValue,
    ParameterValue, ProjBasedOperation, Transformation,
};
use projrs_core::crs::{Crs, CrsSource};
use projrs_core::metadata::{Extent, PositionalAccuracy};
use projrs_core::object::{AliasSource, Criterion, ObjectProperties};
use projrs_core::unit::{Measure, UnitOfMeasure};

use super::epochs::Epochs;
use super::make::everywhere;
use super::settings::{ExtentUse, Settings};
use super::vertical::HeightSearches;
use super::{Operations, PlannerError};

const MAX_DEPTH: usize = 10;

/// One search. The flags keep the paths over other CRSs from calling
/// themselves.
pub(super) struct Session<'a> {
    pub settings: &'a Settings,
    /// The epochs of the coordinates of the current search.
    pub epochs: Epochs,
    /// The areas of use of the two CRSs.
    pub extents: [Option<Extent>; 2],
    depth: usize,
    pub in_datum_pivot: bool,
    pub in_intermediate: bool,
    pub in_alternative_geographic: bool,
    pub heights: HeightSearches,
    pub in_engineering: bool,
    /// Set while a vertical part of a compound CRS is planned on its own.
    pub skip_horizontal: bool,
    /// The geographic CRSs beside the vertical CRSs that are being planned.
    pub geographic_of_vertical: Vec<Arc<Crs>>,
    pub ids_by_name: HashMap<(NameType, Option<usize>, String), Vec<AuthorityCode>>,
}

/// The inverses of operations.
pub(super) fn inverted(operations: Vec<CoordinateOperation>) -> Operations {
    operations
        .iter()
        .map(|operation| operation.inverse().map_err(PlannerError::from))
        .collect()
}

/// Whether two CRSs are equivalent. As upstream, this does not use aliases:
/// `ETRS89` is an alias of all its national realizations.
pub(super) fn is_equivalent(a: &Crs, b: &Crs) -> bool {
    a.is_equivalent_to(b, Criterion::Equivalent, None)
}

/// The base and the conversion of a derived CRS. A projected CRS is one too.
pub(super) fn derivation(crs: &Crs) -> Option<(Crs, &Conversion)> {
    match crs {
        Crs::Projected(crs) => Some((Crs::Geodetic((**crs.base()).clone()), crs.conversion())),
        Crs::DerivedProjected(crs) => {
            Some((Crs::Projected((**crs.base()).clone()), crs.conversion()))
        }
        Crs::Geodetic(crs) => Some((Crs::Geodetic((**crs.base()?).clone()), crs.conversion()?)),
        Crs::Vertical(crs) => Some((Crs::Vertical((**crs.base()?).clone()), crs.conversion()?)),
        _ => None,
    }
}

impl<'a> Session<'a> {
    pub fn new(settings: &'a Settings, extents: [Option<Extent>; 2]) -> Self {
        Self {
            settings,
            epochs: [settings.source_epoch, settings.target_epoch],
            extents,
            depth: 0,
            in_datum_pivot: false,
            in_intermediate: false,
            in_alternative_geographic: false,
            heights: HeightSearches::default(),
            in_engineering: false,
            skip_horizontal: false,
            geographic_of_vertical: Vec::new(),
            ids_by_name: HashMap::new(),
        }
    }

    pub fn catalog(&self) -> Option<&'a dyn OperationCatalog> {
        self.settings.catalog.as_deref()
    }

    pub fn aliases(&self) -> Option<&'a dyn AliasSource> {
        self.catalog().map(|catalog| catalog as &dyn AliasSource)
    }

    pub fn crs_source(&self) -> Option<&'a dyn CrsSource> {
        self.catalog().map(|catalog| catalog as &dyn CrsSource)
    }

    /// Whether the areas of the steps of a path must overlap.
    pub fn check_extent(&self) -> bool {
        self.settings.extent_use != ExtentUse::None
    }

    /// Chains operations.
    pub fn chain(
        &self,
        steps: Vec<CoordinateOperation>,
    ) -> Result<CoordinateOperation, PlannerError> {
        super::make::concatenate(steps, self.check_extent())
    }

    /// Adds the chain of the steps, unless their areas have nothing in common.
    pub fn add_chain(
        &self,
        results: &mut Vec<CoordinateOperation>,
        steps: Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        match self.chain(steps) {
            Ok(operation) => results.push(operation),
            Err(PlannerError::EmptyIntersection) => {}
            Err(problem) => return Err(problem),
        }
        Ok(())
    }

    /// Upstream's `createOperations` of the private class, with the current
    /// epochs.
    pub fn create(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        if self.depth == MAX_DEPTH {
            return Err(PlannerError::TooDeep);
        }
        self.depth += 1;
        let result = self.dispatch(source, target);
        self.depth -= 1;
        result
    }

    fn dispatch(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        let bound_source = match &**source {
            Crs::Bound(bound) => Some(bound),
            _ => None,
        };
        let bound_target = match &**target {
            Crs::Bound(bound) => Some(bound),
            _ => None,
        };
        let extension = |crs: &Arc<Crs>| match &**crs {
            Crs::Bound(bound) => !bound.base().proj_extension().is_empty(),
            _ => !crs.proj_extension().is_empty(),
        };
        if extension(source) || extension(target) {
            return proj_extension_operations(source, target);
        }

        let derived_source = derivation(source);
        let derived_target = derivation(target);
        let is_base_of = |derived: &Option<(Crs, &Conversion)>, other: &Crs| {
            derived
                .as_ref()
                .is_some_and(|(base, _)| is_equivalent(base, other))
        };
        let mut found = Vec::new();
        if self.catalog().is_some()
            && !is_base_of(&derived_source, target)
            && !is_base_of(&derived_target, source)
            && self.search_catalog(source, target, &mut found)?
        {
            return Ok(found);
        }

        let geodetic = |crs: &Arc<Crs>| matches!(&**crs, Crs::Geodetic(_));
        if let Crs::Geodetic(crs) = &**source
            && crs.is_spherical_planetocentric()
        {
            self.operations_from_planetocentric(source, target, &mut found)?;
            return Ok(found);
        }
        if let Crs::Geodetic(crs) = &**target
            && crs.is_spherical_planetocentric()
        {
            return self.reverse(source, target);
        }
        if let (Crs::Geodetic(from), Crs::Geodetic(to)) = (&**source, &**target)
            && derived_source.is_none()
            && derived_target.is_none()
        {
            self.without_epochs(|session| {
                session.geodetic_to_geodetic(source, target, from, to, &mut found, false)
            })?;
            return Ok(found);
        }

        let is_planetocentric = |crs: &Arc<Crs>| matches!(&**crs, Crs::Geodetic(crs) if crs.is_spherical_planetocentric());
        if let Some(bound) = bound_source {
            if is_planetocentric(bound.base()) {
                self.without_epochs(|session| {
                    session.operations_from_bound_planetocentric(source, target, bound, &mut found)
                })?;
                return Ok(found);
            }
        } else if bound_target.is_some_and(|bound| is_planetocentric(bound.base())) {
            return self.reverse(source, target);
        }
        if let Some((base, conversion)) = derived_source {
            self.operations_from_derived(source, &Arc::new(base), conversion, target, &mut found)?;
            return Ok(found);
        }
        if derived_target.is_some() {
            return self.reverse(source, target);
        }

        let is_geographic =
            |crs: &Arc<Crs>| matches!(&**crs, Crs::Geodetic(crs) if crs.is_geographic());
        let vertical = |crs: &Arc<Crs>| matches!(&**crs, Crs::Vertical(_));
        let compound = |crs: &Arc<Crs>| matches!(&**crs, Crs::Compound(_));
        match (bound_source, bound_target) {
            (Some(bound), _) if is_geographic(target) => {
                self.without_epochs(|session| {
                    session.bound_to_geographic(source, target, bound, &mut found)
                })?;
                return Ok(found);
            }
            (Some(_), _) if geodetic(target) => {
                self.operations_to_geodetic(source, target, &mut found)?;
                return Ok(found);
            }
            (_, Some(_)) if geodetic(source) => return self.reverse(source, target),
            (Some(bound), _) if vertical(target) => {
                return self.without_epochs(|session| session.bound_to_vertical(target, bound));
            }
            (_, Some(_)) if vertical(source) => return self.reverse(source, target),
            _ => {}
        }
        if let (Crs::Vertical(from), Crs::Vertical(to)) = (&**source, &**target) {
            self.vertical_to_vertical(source, target, from, to, &mut found)?;
            return Ok(found);
        }
        if let Crs::Vertical(from) = &**source
            && is_geographic(target)
        {
            self.vertical_to_geographic(source, target, from, &mut found)?;
            return Ok(found);
        }
        if vertical(target) && is_geographic(source) {
            return self.reverse(source, target);
        }
        if let (Some(from), Some(to)) = (bound_source, bound_target) {
            self.without_epochs(|session| {
                session.bound_to_bound(source, target, from, to, &mut found)
            })?;
            return Ok(found);
        }
        if let Crs::Compound(from) = &**source {
            if is_geographic(target) {
                self.compound_to_geographic(source, target, from, &mut found)?;
                return Ok(found);
            }
            if geodetic(target) {
                self.operations_to_geodetic(source, target, &mut found)?;
                return Ok(found);
            }
        }
        if geodetic(source) && compound(target) {
            return self.reverse(source, target);
        }
        if let (Crs::Compound(from), Crs::Compound(to)) = (&**source, &**target) {
            self.compound_to_compound(source, target, from, to, &mut found)?;
            return Ok(found);
        }
        if let (Some(from), Crs::Compound(to)) = (bound_source, &**target) {
            self.without_epochs(|session| {
                session.bound_to_compound(source, target, from, to, &mut found)
            })?;
            return Ok(found);
        }
        if bound_target.is_some() && compound(source) {
            return self.reverse(source, target);
        }

        if matches!(&**source, Crs::Engineering(_)) && is_equivalent(source, target) {
            found.push(engineering_identity(source, target)?);
        }
        Ok(found)
    }
}

fn engineering_identity(
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> Result<CoordinateOperation, PlannerError> {
    const CARTESIAN_GRID_OFFSETS: i32 = 9656;
    const EASTING_OFFSET: i32 = 8728;
    const NORTHING_OFFSET: i32 = 8729;
    let unknown = PlannerError::Unsupported("an unknown method");
    let method = OperationMethod::from_code(CARTESIAN_GRID_OFFSETS).ok_or(unknown)?;
    let values = [EASTING_OFFSET, NORTHING_OFFSET]
        .into_iter()
        .filter_map(|code| {
            Some(OperationParameterValue {
                parameter: OperationParameter::from_code(code)?,
                value: ParameterValue::Measure(Measure::new(0.0, UnitOfMeasure::METRE)),
            })
        })
        .collect();
    let name = format!(
        "Identity transformation from {} to {}",
        source.properties().name(),
        target.properties().name()
    );
    let operation = Transformation::new(
        ObjectProperties::new(name),
        Arc::clone(source),
        Arc::clone(target),
        method,
        values,
    )
    .with_domain(everywhere())
    .with_accuracy(PositionalAccuracy::new("0"));
    Ok(CoordinateOperation::Transformation(operation))
}

/// Upstream's `createOperationsFromProj4Ext`: the PROJ strings of the two CRSs
/// one after the other.
fn proj_extension_operations(source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
    use projrs_core::proj_string::writer::{ProjStringOptions, ProjStringWriter};

    let mut writer = ProjStringWriter::new(&ProjStringOptions::new());
    writer.set_legacy_context(true);
    // The units and axis order that the coordinates of a geographic CRS have.
    let write = |crs: &Arc<Crs>, writer: &mut ProjStringWriter| -> Result<(), PlannerError> {
        super::make::write_steps(crs, writer)?;
        let base = match &**crs {
            Crs::Bound(bound) => bound.base(),
            _ => crs,
        };
        if let Crs::Geodetic(geographic) = &**base
            && geographic.is_geographic()
        {
            writer.add_geographic_units_and_order(geographic);
        }
        Ok(())
    };
    writer.start_inversion();
    write(source, &mut writer)?;
    writer.stop_inversion();
    write(target, &mut writer)?;
    let name = format!(
        "Transformation from {} to {}",
        source.properties().name(),
        target.properties().name()
    );
    let operation = ProjBasedOperation::from_writer(
        ObjectProperties::new(name),
        writer,
        Arc::clone(source),
        Arc::clone(target),
    )?;
    Ok(vec![CoordinateOperation::ProjBased(operation)])
}
