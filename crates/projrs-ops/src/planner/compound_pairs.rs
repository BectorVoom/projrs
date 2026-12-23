// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Operations between two compound CRSs, and from a bound CRS to one.

use std::collections::BTreeSet;
use std::sync::Arc;

use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs, VerticalCrs};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::unit::UnitOfMeasure;

use super::bound::has_same_vertical_datum;
use super::combine::{horizontal_around_vertical, horizontal_without_vertical};
use super::compound::{
    Best, as_bound, compound_of, geographic_of, has_identifier, is_ballpark, is_ballpark_height,
    joined_name, vertical_of,
};
use super::dispatch::{Session, is_equivalent};
use super::filter::grid_state;
use super::make::everywhere;
use super::measures::grid_names;
use super::{PlannerError, arc};

// Upstream compares CRSs and datums here without its database, so two names of
// one datum are not the same.

impl Session<'_> {
    pub fn compound_to_compound(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &CompoundCrs,
        to: &CompoundCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let (parts, others) = (from.components(), to.components());
        if parts.len() != others.len() {
            return Ok(());
        }
        let (Some(horizontal), Some(other)) = (parts.first(), others.first()) else {
            return Ok(());
        };
        let (Some(own), Some(wanted)) = (geographic_of(horizontal), geographic_of(other)) else {
            return Ok(());
        };
        let (own, wanted) = (own.clone(), wanted.clone());
        let is_same_geographic = own.is_equivalent_to(&wanted, Criterion::Equivalent, None);
        let own = arc(own);
        let wanted = arc(wanted);
        let own3d = self.in_3d(&own)?;
        let wanted3d = if is_same_geographic {
            Arc::clone(&own3d)
        } else {
            self.in_3d(&wanted)?
        };
        let geographics = self.create(&own3d, &wanted3d)?;
        if is_same_geographic
            && self.compound_over_point_motion(source, target, &own, &own3d, results)?
        {
            return Ok(());
        }

        if let ([first, height], [last, other_height]) = (parts, others)
            && let (Some(a), Some(_), Some(c), Some(_)) = (
                as_bound(first),
                as_bound(height),
                as_bound(last),
                as_bound(other_height),
            )
            && is_equivalent(a.hub(), c.hub())
            && !is_equivalent(height, other_height)
        {
            let hub = self.in_3d(a.hub())?;
            let firsts = self.create_at_source(source, &hub)?;
            let lasts = self.create_at_target(&hub, target)?;
            return self.add_products(results, &[&firsts, &lasts]);
        }

        let mut verticals = Vec::new();
        let mut has_tried_verticals = false;
        let mut through_geographic = false;
        if let (Some(height), Some(other_height)) = (parts.get(1), others.get(1))
            && let (Some(a), Some(b)) = (vertical_of(height), vertical_of(other_height))
            && !height.is_equivalent_to(other_height, Criterion::Equivalent, None)
        {
            if uses_geoid_model(a, b) {
                through_geographic = true;
            } else {
                has_tried_verticals = true;
                verticals = self.create(height, other_height)?;
                let same_datum = has_same_vertical_datum(a, b);
                if !same_datum {
                    through_geographic = matches!(verticals.as_slice(), [only] if is_ballpark(only))
                        || (!is_same_geographic
                            && has_identifier(&own3d)
                            && has_identifier(&wanted3d)
                            && geographics.first().is_some_and(|op| !is_ballpark(op)));
                }
            }
        }

        if through_geographic {
            // A horizontal part that is bound to the other one.
            let middle = match (as_bound(horizontal), as_bound(other)) {
                (Some(bound), None) if is_equivalent(bound.hub(), other) => {
                    Some(self.in_3d(other)?)
                }
                (None, Some(bound)) if is_equivalent(bound.hub(), horizontal) => {
                    Some(self.in_3d(horizontal)?)
                }
                _ => None,
            };
            if let Some(middle) = middle {
                let firsts = self.create_at_source(source, &middle)?;
                let lasts = self.create_at_target(&middle, target)?;
                self.add_products(results, &[&firsts, &lasts])?;
                if !results.is_empty() {
                    return Ok(());
                }
            }
            self.over_both_geographic(
                source,
                target,
                (&own3d, &wanted3d),
                (&own, &wanted),
                &geographics,
                is_same_geographic,
                results,
            )?;
            if !results.is_empty() {
                return Ok(());
            }
            if !has_tried_verticals && let (Some(a), Some(b)) = (parts.get(1), others.get(1)) {
                verticals = self.create(a, b)?;
            }
        }

        self.around_verticals(
            source, target, parts, others, &own, &wanted, &verticals, results,
        )?;

        if verticals.is_empty() {
            let found = self.create_without_epochs(horizontal, other)?;
            results.extend(Self::with_other_ends(&found, source, target));
        }
        Ok(())
    }

    /// Chains of one operation of each list, without height guesses. The first
    /// pass also leaves out other guesses.
    fn chains_without_guesses(
        &self,
        firsts: &[CoordinateOperation],
        middle: Option<&[CoordinateOperation]>,
        lasts: &[CoordinateOperation],
    ) -> Result<(Vec<CoordinateOperation>, Best), PlannerError> {
        let mut chains = Vec::new();
        let mut best = Best::NONE;
        for strict in [true, false] {
            let usable = |operation: &&CoordinateOperation| {
                !(strict && is_ballpark(operation)) && !is_ballpark_height(operation)
            };
            for first in firsts.iter().filter(usable) {
                let middles: Vec<Option<&CoordinateOperation>> = match middle {
                    Some(middle) => middle.iter().map(Some).collect(),
                    None => vec![None],
                };
                for between in middles {
                    for last in lasts.iter().filter(usable) {
                        let mut steps = vec![first.clone()];
                        steps.extend(between.cloned());
                        steps.push(last.clone());
                        let before = chains.len();
                        self.add_chain(&mut chains, steps)?;
                        if let Some(added) = chains.get(before) {
                            best.include(added);
                        }
                    }
                }
            }
            if !chains.is_empty() {
                break;
            }
        }
        Ok((chains, best))
    }

    /// Whether the first operation is more than a guess, or has a grid that
    /// can be had.
    fn is_useful(&self, operations: &[CoordinateOperation]) -> Result<bool, PlannerError> {
        let Some(first) = operations.first() else {
            return Ok(false);
        };
        if !is_ballpark(first) {
            return Ok(true);
        }
        for name in grid_names(first) {
            if grid_state(self.settings, &name, true)?.is_available {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Over the geographic 3D CRSs of the two horizontal parts.
    #[allow(clippy::too_many_arguments)]
    fn over_both_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        (own3d, wanted3d): (&Arc<Crs>, &Arc<Crs>),
        (own, wanted): (&Arc<Crs>, &Arc<Crs>),
        geographics: &[CoordinateOperation],
        is_same_geographic: bool,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let firsts = self.create_at_source(source, own3d)?;
        let lasts = self.create_at_target(wanted3d, target)?;
        let useful_first = self.is_useful(&firsts)?;
        let useful_last = self.is_useful(&lasts)?;
        let mut best = Best::NONE;
        if useful_first && useful_last {
            let middle = (!is_same_geographic).then_some(geographics);
            (*results, best) = self.chains_without_guesses(&firsts, middle, &lasts)?;
        }
        if !results.is_empty() && has_identifier(own3d) && has_identifier(wanted3d) {
            return Ok(());
        }
        if has_identifier(own) && has_identifier(wanted3d) && useful_last {
            let direct = self.create_without_epochs(source, wanted3d)?;
            if self.is_useful(&direct)? {
                let (chains, found) = self.chains_without_guesses(&direct, None, &lasts)?;
                if found.is_better_than(best) {
                    best = found;
                    *results = chains;
                }
            }
        }
        if has_identifier(wanted) && has_identifier(own3d) && useful_first {
            let direct = self.create_without_epochs(own3d, target)?;
            if self.is_useful(&direct)? {
                let (chains, found) = self.chains_without_guesses(&firsts, None, &direct)?;
                if found.is_better_than(best) {
                    *results = chains;
                }
            }
        }
        Ok(())
    }

    /// The pipelines around each height operation, and the paths over the
    /// interpolation CRSs.
    #[allow(clippy::too_many_arguments)]
    fn around_verticals(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        parts: &[Arc<Crs>],
        others: &[Arc<Crs>],
        own: &Arc<Crs>,
        wanted: &Arc<Crs>,
        verticals: &[CoordinateOperation],
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let (Some(horizontal), Some(other)) = (parts.first(), others.first()) else {
            return Ok(());
        };
        let mut seen = BTreeSet::new();
        let mut interpolations = Vec::new();
        for vertical in verticals {
            let mut interpolation = Arc::clone(own);
            if let Some(named) = vertical.interpolation_crs() {
                interpolation = Arc::clone(named);
                if seen.insert(named.properties().name().to_owned()) {
                    let raised = self.in_3d(named)?;
                    if has_identifier(&raised) {
                        interpolations.push(raised);
                    }
                }
            } else {
                match (as_bound(horizontal), as_bound(other)) {
                    (Some(a), Some(b))
                        if a.hub().geographic_crs().is_some()
                            && is_equivalent(a.hub(), b.hub()) =>
                    {
                        interpolation = Arc::clone(a.hub());
                    }
                    (Some(a), None) if is_equivalent(a.hub(), wanted) => {
                        interpolation = Arc::clone(wanted);
                    }
                    _ => {}
                }
            }
            if let Some(named) = self.nad83_interpolation(own, wanted, vertical)? {
                interpolation = named;
            }
            let before = self.create_without_epochs(horizontal, &interpolation)?;
            let after = self.create_without_epochs(&interpolation, other)?;
            for first in &before {
                for last in &after {
                    match horizontal_around_vertical(
                        source,
                        target,
                        first,
                        vertical,
                        last,
                        &interpolation,
                        self.check_extent(),
                    ) {
                        Ok(operation) => results.push(operation),
                        Err(PlannerError::EmptyIntersection | PlannerError::Core(_)) => {}
                        Err(problem) => return Err(problem),
                    }
                }
            }
            if verticals.len() == 1
                && is_ballpark_height(vertical)
                && self.catalog().is_some()
                && matches!(&**horizontal, Crs::Projected(_))
                && matches!(&**other, Crs::Projected(_))
            {
                let mut found = Vec::new();
                self.without_epochs(|session| {
                    session.search_catalog(horizontal, other, &mut found)
                })?;
                for operation in found {
                    results.push(horizontal_without_vertical(
                        source, target, &operation, vertical,
                    )?);
                }
            }
        }
        for interpolation in interpolations {
            let mut firsts = self.create_at_source(source, &interpolation)?;
            firsts.retain(|op| !is_ballpark(op));
            if firsts.is_empty() {
                continue;
            }
            let mut lasts = self.create_at_target(&interpolation, target)?;
            lasts.retain(|op| !is_ballpark(op));
            self.add_products(results, &[&firsts, &lasts])?;
        }
        Ok(())
    }

    /// Upstream's `createOperationsBoundToCompound`.
    pub fn bound_to_compound(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        bound: &BoundCrs,
        compound: &CompoundCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let others = compound.components();
        let base = Arc::clone(bound.base());
        let hub = Arc::clone(bound.hub());
        if let [horizontal, height, ..] = others
            && let (Some(geographic), Some(first), Some(second)) =
                (base.geodetic_crs(), as_bound(horizontal), as_bound(height))
            && let (Crs::Geodetic(second_hub), Some(first_geographic)) =
                (&**second.hub(), geographic_of(horizontal))
            && second_hub.is_geographic()
            && second.base().vertical_crs().is_some()
            && self.same_datum_of(geographic, second_hub)
            && self.same_datum_of(first_geographic, second_hub)
        {
            let _ = first;
            let inner = vec![Arc::clone(horizontal), Arc::clone(height)];
            let new = compound_of(joined_name(&inner), inner)?;
            let found = self.create(&base, &new)?;
            results.extend(Self::with_other_ends(&found, source, target));
            return Ok(());
        }
        if let Some(horizontal) = others.first() {
            if let Some(first) = as_bound(horizontal)
                && let (Crs::Geodetic(a), Crs::Geodetic(b)) = (&*hub, &**first.hub())
                && a.is_geographic()
                && b.is_geographic()
                && a.single_datum()
                    .is_equivalent_to(&b.single_datum(), Criterion::Equivalent, None)
            {
                let cs = CoordinateSystem::latitude_longitude_height(
                    UnitOfMeasure::DEGREE,
                    UnitOfMeasure::METRE,
                );
                let middle = arc(GeodeticCrs::new(
                    ObjectProperties::new(a.properties().name()),
                    a.datum().clone(),
                    cs,
                )?
                .with_domain(everywhere()));
                let firsts = self.create(source, &middle)?;
                let lasts = self.create(&middle, target)?;
                for first in &firsts {
                    for last in &lasts {
                        let ends = (first.target_crs(), last.source_crs());
                        if let (Some(from), Some(to)) = ends
                            && !is_equivalent(from, to)
                        {
                            let (from, to) = (Arc::clone(from), Arc::clone(to));
                            if let Some(between) = self.create(&from, &to)?.into_iter().next() {
                                self.add_chain(
                                    results,
                                    vec![first.clone(), between, last.clone()],
                                )?;
                            }
                        } else {
                            self.add_chain(results, vec![first.clone(), last.clone()])?;
                        }
                    }
                }
                return Ok(());
            }
            let is_3d = |crs: &Crs| {
                crs.coordinate_system()
                    .is_some_and(|cs| cs.axes().len() == 3)
            };
            if is_3d(&base)
                && is_3d(&hub)
                && let (Some(own), Some(over), Some(wanted)) = (
                    geographic_of(source),
                    hub.geographic_crs(),
                    geographic_of(horizontal),
                )
                && !self.same_datum_of(own, wanted)
                && self.same_datum_of(over, wanted)
            {
                let firsts = self.create(source, &hub)?;
                let lasts = self.create(&hub, target)?;
                self.add_products(results, &[&firsts, &lasts])?;
                if !results.is_empty() {
                    return Ok(());
                }
            }
        }
        *results = self.create(&base, target)?;
        Ok(())
    }
}

/// Whether the two vertical CRSs are planned over their geoid models.
fn uses_geoid_model(a: &VerticalCrs, b: &VerticalCrs) -> bool {
    if a.geoid_models().is_empty() && b.geoid_models().is_empty() {
        return false;
    }
    // Upstream plans these pairs of Canadian heights directly.
    let is_direct = |old: &VerticalCrs, new: &VerticalCrs| {
        let model = old.geoid_models().first().map(|m| m.properties().name());
        ["1997", "2002", "2010"].iter().any(|year| {
            old.properties().name() == "CGVD28 height"
                && model.is_some_and(|model| model == format!("HT2_{year}"))
                && new.properties().name() == format!("CGVD2013a({year}) height")
                && new.geoid_models().is_empty()
        })
    };
    !is_direct(a, b) && !is_direct(b, a)
}
