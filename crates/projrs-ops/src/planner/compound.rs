// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Operations of compound CRSs: a horizontal and a vertical part.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_system::{Axis, CoordinateSystem};
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs, VerticalCrs};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::unit::UnitOfMeasure;

use super::combine::{
    as_transformation, horizontal_around_vertical, horizontal_then_vertical, parts_of,
    use_the_same_transformations,
};
use super::database::has_identifiers;
use super::dispatch::{Session, derivation, inverted, is_equivalent};
use super::filter::grid_state;
use super::make;
use super::measures::{accuracy, grid_names, steps};
use super::settings::GridUse;
use super::{Operations, PlannerError, arc};

pub(super) const BALLPARK_VERTICAL: &str = "ballpark vertical transformation";

// Upstream compares CRSs and datums here without its database, so two names of
// one datum are not the same.

/// The geographic CRS under a part of a compound CRS.
pub(super) fn geographic_of(crs: &Crs) -> Option<&GeodeticCrs> {
    match crs {
        Crs::Bound(bound) => bound.base().geographic_crs(),
        _ => crs.geographic_crs(),
    }
}

pub(super) fn as_bound(crs: &Arc<Crs>) -> Option<&BoundCrs> {
    match &**crs {
        Crs::Bound(bound) => Some(bound),
        _ => None,
    }
}

pub(super) fn vertical_of(crs: &Crs) -> Option<&VerticalCrs> {
    match crs {
        Crs::Bound(bound) => bound.base().vertical_crs(),
        _ => crs.vertical_crs(),
    }
}

pub(super) fn has_identifier(crs: &Crs) -> bool {
    !crs.properties().identifiers().is_empty()
}

pub(super) fn compound_of(name: String, parts: Vec<Arc<Crs>>) -> Result<Arc<Crs>, PlannerError> {
    Ok(arc(CompoundCrs::new(ObjectProperties::new(name), parts)?))
}

pub(super) fn joined_name(parts: &[Arc<Crs>]) -> String {
    let names: Vec<&str> = parts.iter().map(|part| part.properties().name()).collect();
    names.join(" + ")
}

pub(super) fn is_ballpark(operation: &CoordinateOperation) -> bool {
    operation.has_ballpark_transformation()
}

pub(super) fn is_ballpark_height(operation: &CoordinateOperation) -> bool {
    operation.properties().name().contains(BALLPARK_VERTICAL)
}

/// The best accuracy and the number of its steps in a list of chains.
#[derive(Clone, Copy)]
pub(super) struct Best {
    accuracy: f64,
    steps: usize,
}

impl Best {
    pub(super) const NONE: Self = Self {
        accuracy: -1.0,
        steps: 0,
    };

    pub(super) fn is_better_than(self, other: Self) -> bool {
        self.accuracy >= 0.0
            && (other.accuracy < 0.0
                || self.accuracy < other.accuracy
                || (self.accuracy == other.accuracy && self.steps < other.steps))
    }

    pub(super) fn include(&mut self, operation: &CoordinateOperation) {
        let found = Self {
            accuracy: accuracy(operation),
            steps: steps(operation).map_or(1, <[_]>::len),
        };
        if found.is_better_than(*self) {
            *self = found;
        }
    }
}

impl Session<'_> {
    /// The CRS with a height axis instead of its own.
    fn raised_with(&self, crs: &Crs, axis: &Axis) -> Result<Arc<Crs>, PlannerError> {
        let flat = crs.demote_to_2d(None, self.crs_source())?;
        Ok(arc(flat.promote_with_axis(
            None,
            self.crs_source(),
            axis,
        )?))
    }

    pub(super) fn in_3d(&self, crs: &Crs) -> Result<Arc<Crs>, PlannerError> {
        Ok(arc(crs.promote_to_3d(None, self.crs_source())?))
    }

    fn flat(&self, crs: &Crs) -> Result<Crs, PlannerError> {
        Ok(crs.demote_to_2d(None, self.crs_source())?)
    }

    pub(super) fn same_datum_of(&self, a: &GeodeticCrs, b: &GeodeticCrs) -> bool {
        a.single_datum()
            .is_equivalent_to(&b.single_datum(), Criterion::Equivalent, None)
    }

    /// Every chain of one operation of each list.
    pub(super) fn add_products(
        &self,
        results: &mut Vec<CoordinateOperation>,
        lists: &[&[CoordinateOperation]],
    ) -> Result<(), PlannerError> {
        let mut chains: Vec<Vec<CoordinateOperation>> = vec![Vec::new()];
        for list in lists {
            chains = chains
                .iter()
                .flat_map(|chain| {
                    list.iter().map(|next| {
                        let mut longer = chain.clone();
                        longer.push(next.clone());
                        longer
                    })
                })
                .collect();
        }
        for chain in chains {
            self.add_chain(results, chain)?;
        }
        Ok(())
    }

    /// Through an intermediate CRS, taking the first way to it.
    fn after_first(
        &mut self,
        source: &Arc<Crs>,
        middle: &Arc<Crs>,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Some(first) = self.create_at_source(source, middle)?.into_iter().next() else {
            return Ok(());
        };
        for last in self.create(middle, target)? {
            self.add_chain(results, vec![first.clone(), last])?;
        }
        Ok(())
    }

    pub(super) fn with_other_ends(
        operations: &[CoordinateOperation],
        source: &Arc<Crs>,
        target: &Arc<Crs>,
    ) -> Vec<CoordinateOperation> {
        operations
            .iter()
            .map(|operation| make::with_crs(operation, source, target))
            .collect()
    }

    /// The cases of upstream's `createOperationsCompoundToGeog` with a
    /// derived horizontal part, and with parts that are both bound.
    fn special_compound_to_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        parts: &[Arc<Crs>],
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<bool, PlannerError> {
        let [horizontal, vertical] = parts else {
            return Ok(false);
        };
        // A derived or projected horizontal part goes to its base first.
        let base = match as_bound(horizontal) {
            Some(bound) => derivation(bound.base()).map(|(base, _)| {
                arc(BoundCrs::new(
                    ObjectProperties::new(base.properties().name()),
                    base,
                    Arc::clone(bound.hub()),
                    (**bound.transformation()).clone(),
                ))
            }),
            None => derivation(horizontal).map(|(base, _)| arc(base)),
        };
        if let Some(base) = base {
            let inner = vec![base, Arc::clone(vertical)];
            let middle = compound_of(joined_name(&inner), inner)?;
            self.after_first(source, &middle, target, results)?;
            return Ok(true);
        }
        if self.nad83_compound_to_geographic(source, target, horizontal, vertical, results)? {
            return Ok(true);
        }

        let (Some(first), Some(second)) = (as_bound(horizontal), as_bound(vertical)) else {
            return Ok(false);
        };
        let (Some(own), Some(wanted)) = (geographic_of(horizontal), geographic_of(target)) else {
            return Ok(false);
        };
        let own = own.clone();
        let own_crs = arc(own.clone());
        if !is_equivalent(&self.flat(second.hub())?, &own_crs) || self.same_datum_of(&own, wanted) {
            return Ok(false);
        }
        let hub = Arc::clone(second.hub());
        let inner = compound_of(
            String::new(),
            vec![Arc::clone(first.base()), Arc::clone(vertical)],
        )?;
        let firsts = self.create_without_epochs(&inner, &hub)?;
        let hub3d = self.in_3d(first.hub())?;
        let bound = arc(BoundCrs::new(
            ObjectProperties::new(own.properties().name()),
            own_crs,
            Arc::clone(first.hub()),
            (**first.transformation()).clone(),
        ));
        let bound = self.in_3d(&bound)?;
        let seconds = self.create_without_epochs(&bound, &hub3d)?;
        let thirds = self.create_without_epochs(&hub3d, target)?;
        let firsts = Self::with_other_ends(&firsts, source, &hub);
        let seconds = Self::with_other_ends(&seconds, &hub, &hub3d);
        self.add_products(results, &[&firsts, &seconds, &thirds])?;
        Ok(!results.is_empty())
    }

    /// Whether one of the registered operations has all its grids.
    fn has_usable_grids(&self, operation: &CoordinateOperation) -> Result<bool, PlannerError> {
        if self.settings.grid_use == GridUse::Ignore {
            return Ok(true);
        }
        let consider_known = self.settings.grid_use == GridUse::KnownAvailable;
        for name in grid_names(operation) {
            if !grid_state(self.settings, &name, consider_known)?.is_available {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether the list has a registered operation with all its grids, and
    /// whether it has a registered one at all.
    fn registered(&self, operations: &[CoordinateOperation]) -> Result<(bool, bool), PlannerError> {
        let mut has_registered = false;
        if self.catalog().is_some() {
            for operation in operations.iter().filter(|op| has_identifiers(op)) {
                has_registered = true;
                if self.has_usable_grids(operation)? {
                    return Ok((true, true));
                }
            }
        }
        Ok((false, has_registered))
    }

    /// Plans the vertical part on its own.
    fn vertical_part(&mut self, vertical: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        let was_skipping = self.skip_horizontal;
        self.skip_horizontal = true;
        let found = self.create_without_epochs(vertical, target);
        self.skip_horizontal = was_skipping;
        found
    }

    pub fn compound_to_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        compound: &CompoundCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let parts = compound.components();
        let Some(horizontal) = parts.first() else {
            return Ok(());
        };
        if self.special_compound_to_geographic(source, target, parts, results)? {
            return Ok(());
        }
        let axes = target.coordinate_system().map_or(0, |cs| cs.axes().len());
        if axes <= 2 {
            let found = self.create(horizontal, target)?;
            results.extend(Self::with_other_ends(&found, source, target));
            return Ok(());
        }
        let own = geographic_of(horizontal).cloned();
        let horizontals = match own {
            Some(_) => self.create(horizontal, target)?,
            None => Vec::new(),
        };

        let mut verticals = Vec::new();
        if let Some(vertical) = parts.get(1).filter(|part| vertical_of(part).is_some()) {
            let own_crs = own.clone().map(arc);
            let pushed = own_crs.is_some();
            self.geographic_of_vertical.extend(own_crs);
            let found = self.compound_verticals(source, target, vertical, own.as_ref(), results);
            let found = found.and_then(|mut found| {
                self.over_horizontal_steps(
                    source,
                    target,
                    vertical,
                    &horizontals,
                    &found,
                    results,
                )?;
                Ok(std::mem::take(&mut found))
            });
            if pushed {
                self.geographic_of_vertical.pop();
            }
            verticals = found?;
        }

        if horizontals.is_empty() || verticals.is_empty() {
            *results = horizontals;
            return Ok(());
        }
        self.combine_parts(
            source,
            target,
            horizontal,
            &horizontals,
            &verticals,
            results,
        )
    }

    /// The operations of the height, also to the datum of the source with the
    /// height of the target.
    fn compound_verticals(
        &mut self,
        _source: &Arc<Crs>,
        target: &Arc<Crs>,
        vertical: &Arc<Crs>,
        own: Option<&GeodeticCrs>,
        _results: &mut [CoordinateOperation],
    ) -> Operations {
        let mut verticals = self.vertical_part(vertical, target)?;
        let (Some(own), Some(wanted)) = (own, geographic_of(target)) else {
            return Ok(verticals);
        };
        if own.is_equivalent_to(wanted, Criterion::Equivalent, None) || own.is_2d_part_of(wanted) {
            return Ok(verticals);
        }
        let Some([_, _, height]) = target.coordinate_system().map(CoordinateSystem::axes) else {
            return Ok(verticals);
        };
        let middle = self.raised_with(&Crs::Geodetic(own.clone()), height)?;
        let (usable, _) = self.registered(&verticals)?;
        let others = self.vertical_part(vertical, &middle)?;
        let (other_usable, other_registered) = self.registered(&others)?;
        if other_usable && !usable {
            verticals = others;
        } else if other_registered {
            verticals.extend(others);
        }
        Ok(verticals)
    }

    /// If no height operation is more than a guess, goes over the CRSs that
    /// the horizontal operations reach.
    fn over_horizontal_steps(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        vertical: &Arc<Crs>,
        horizontals: &[CoordinateOperation],
        verticals: &[CoordinateOperation],
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        if !verticals.iter().all(is_ballpark) {
            return Ok(());
        }
        let mut candidates = BTreeMap::new();
        for operation in horizontals.iter().filter(|op| !is_ballpark(op)) {
            for step in steps(operation).unwrap_or(&[]) {
                if let Some(reached) = step.target_crs() {
                    let raised = self.in_3d(reached)?;
                    if has_identifier(&raised) && !is_equivalent(&raised, target) {
                        candidates
                            .entry(raised.properties().name().to_owned())
                            .or_insert(raised);
                    }
                }
            }
        }
        for middle in candidates.values() {
            if self
                .create_without_epochs(vertical, middle)?
                .iter()
                .all(is_ballpark)
            {
                continue;
            }
            let mut firsts = self.create_without_epochs(source, middle)?;
            let mut seconds = self.create_without_epochs(middle, target)?;
            firsts.retain(|op| !is_ballpark(op));
            seconds.retain(|op| !is_ballpark(op));
            self.add_products(results, &[&firsts, &seconds])?;
        }
        Ok(())
    }

    /// Upstream's `getInterpolationGeogCRS`.
    fn interpolation_of(
        &self,
        vertical: &CoordinateOperation,
    ) -> Result<Option<Arc<Crs>>, PlannerError> {
        let mut transformations = parts_of(vertical)
            .iter()
            .filter(|step| as_transformation(step).is_some());
        let (Some(step), None) = (transformations.next(), transformations.next()) else {
            return Ok(None);
        };
        if is_ballpark(step) {
            return Ok(None);
        }
        let crs = step.interpolation_crs().or_else(|| step.target_crs());
        let Some(crs) = crs.filter(|crs| crs.geographic_crs().is_some()) else {
            return Ok(None);
        };
        if !matches!(&**crs, Crs::Geodetic(_)) {
            return Ok(None);
        }
        Ok(Some(
            if crs
                .coordinate_system()
                .is_some_and(|cs| cs.axes().len() == 3)
            {
                arc(self.flat(crs)?)
            } else {
                Arc::clone(crs)
            },
        ))
    }

    /// From the horizontal part to the interpolation CRS, and from there to
    /// the target.
    fn around_interpolation(
        &mut self,
        horizontal: &Arc<Crs>,
        interpolation: &Arc<Crs>,
        target: &Arc<Crs>,
    ) -> Result<(Vec<CoordinateOperation>, Vec<CoordinateOperation>), PlannerError> {
        let before = self.create_without_epochs(horizontal, interpolation)?;
        if let Some(bound) = as_bound(horizontal)
            && is_equivalent(bound.base(), &self.flat(target)?)
            && is_equivalent(bound.hub(), &self.flat(interpolation)?)
        {
            let after = inverted(before.clone())?;
            return Ok((before, after));
        }
        let height = match target.coordinate_system().map(CoordinateSystem::axes) {
            Some([_, _, height]) => height.clone(),
            _ => CoordinateSystem::latitude_longitude_height(
                UnitOfMeasure::DEGREE,
                UnitOfMeasure::METRE,
            )
            .axes()
            .get(2)
            .cloned()
            .ok_or(PlannerError::Unsupported("a height axis"))?,
        };
        let middle = self.raised_with(interpolation, &height)?;
        let mut after = self.create_without_epochs(&middle, target)?;
        after.retain(|operation| {
            steps(operation).is_some()
                || as_transformation(operation).is_none_or(|transformation| {
                    !transformation
                        .method()
                        .properties()
                        .name()
                        .contains("HORIZONTAL_SHIFT_GTIFF")
                })
        });
        Ok((before, after))
    }

    /// The names of the datums that the transformations of an operation join.
    fn datums_of(operation: &CoordinateOperation) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for step in parts_of(operation) {
            if as_transformation(step).is_none() {
                continue;
            }
            for crs in [step.source_crs(), step.target_crs()].into_iter().flatten() {
                if let Some(crs) = crs.geodetic_crs() {
                    names.insert(crs.single_datum().properties().name().to_owned());
                }
            }
        }
        names
    }

    fn combine_parts(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        horizontal: &Arc<Crs>,
        horizontals: &[CoordinateOperation],
        verticals: &[CoordinateOperation],
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let mut cache: HashMap<String, (Vec<_>, Vec<_>)> = HashMap::new();
        let mut has_interpolated = false;
        for vertical in verticals {
            let Some(interpolation) = self.interpolation_of(vertical)? else {
                continue;
            };
            let key = interpolation
                .properties()
                .identifiers()
                .first()
                .map(|id| format!("{}:{}", id.code_space().unwrap_or(""), id.code()));
            let cached = key.as_ref().and_then(|key| cache.get(key)).cloned();
            let (before, after) = match cached {
                Some(found) => found,
                None => {
                    let found = self.around_interpolation(horizontal, &interpolation, target)?;
                    if let Some(key) = key {
                        cache.insert(key, found.clone());
                    }
                    found
                }
            };
            let is_same = is_equivalent(horizontal, &self.flat(target)?);
            let is_only = before.len() == 1 && after.len() == 1;
            for first in &before {
                for last in &after {
                    if !is_only
                        && ((is_same && Self::datums_of(first) != Self::datums_of(last))
                            || !use_the_same_transformations(first, last)?)
                    {
                        continue;
                    }
                    match horizontal_around_vertical(
                        source,
                        target,
                        first,
                        vertical,
                        last,
                        &interpolation,
                        self.check_extent(),
                    ) {
                        Ok(operation) => {
                            results.push(operation);
                            has_interpolated = true;
                        }
                        Err(PlannerError::EmptyIntersection | PlannerError::Core(_)) => {}
                        Err(problem) => return Err(problem),
                    }
                }
            }
        }
        for vertical in verticals {
            if self.interpolation_of(vertical)?.is_some()
                || (has_interpolated && !is_ballpark(vertical))
            {
                continue;
            }
            for first in horizontals {
                match horizontal_then_vertical(source, target, first, vertical, self.check_extent())
                {
                    Ok(operation) => results.push(operation),
                    Err(PlannerError::EmptyIntersection | PlannerError::Core(_)) => {}
                    Err(problem) => return Err(problem),
                }
            }
        }
        Ok(())
    }
}
