// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Paths over other CRSs on the same datum, or on a member of an ensemble.

use std::sync::Arc;

use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{Crs, DatumRef, GeodeticCrs};
use projrs_core::datum::Datum;
use projrs_core::object::Criterion;

use super::database::has_identifiers;
use super::dispatch::{Session, is_equivalent};
use super::make::{self, is_null_transformation};
use super::measures::steps;
use super::{PlannerError, arc};

/// The kinds that upstream tells apart: geographic 2D, geographic 3D, and
/// geocentric.
#[derive(Clone, Copy, PartialEq)]
enum Nature {
    Flat,
    WithHeight,
    Geocentric,
}

fn nature(crs: &GeodeticCrs) -> Nature {
    if !crs.is_geographic() {
        Nature::Geocentric
    } else if crs.coordinate_system().axes().len() == 2 {
        Nature::Flat
    } else {
        Nature::WithHeight
    }
}

fn is_authority(crs: &Crs, authority: &str) -> bool {
    crs.properties()
        .identifiers()
        .first()
        .is_some_and(|id| id.code_space() == Some(authority))
}

/// Whether every operation has a step of the authority `PROJ`.
fn all_use_proj(operations: &[CoordinateOperation]) -> bool {
    operations.iter().all(|operation| {
        steps(operation).is_some_and(|steps| {
            steps.iter().any(|step| {
                step.properties().identifiers().first().is_some_and(|id| {
                    matches!(
                        id.code_space(),
                        Some("PROJ" | "INVERSE(PROJ)" | "DERIVED_FROM(PROJ)")
                    )
                })
            })
        })
    })
}

fn is_axis_order_reversal(operation: &CoordinateOperation) -> bool {
    match operation {
        CoordinateOperation::Conversion(operation) => {
            matches!(
                operation.conversion().method().epsg_code(),
                Some(9843 | 9844)
            )
        }
        CoordinateOperation::Inverse(forward) => is_axis_order_reversal(forward),
        _ => false,
    }
}

/// The ends of a path over a datum.
struct Path {
    source: Arc<Crs>,
    target: Arc<Crs>,
    has_height: bool,
}

/// A CRS on the datum of the source and one on the datum of the target.
struct Candidates<'a> {
    source: &'a Arc<Crs>,
    target: &'a Arc<Crs>,
    /// From the source of the path to `source`.
    first: &'a CoordinateOperation,
}

impl Session<'_> {
    fn raised(&self, crs: &Arc<Crs>) -> Result<Arc<Crs>, PlannerError> {
        Ok(arc(crs.promote_to_3d(None, self.crs_source())?))
    }

    fn raise_step(&self, step: &CoordinateOperation) -> Result<CoordinateOperation, PlannerError> {
        let (Some(source), Some(target)) = (step.source_crs(), step.target_crs()) else {
            return Ok(step.clone());
        };
        Ok(make::with_crs(
            step,
            &self.raised(source)?,
            &self.raised(target)?,
        ))
    }

    /// The paths that start and end at the path's ends and use one of the
    /// operations between the two candidates.
    fn through(
        &mut self,
        path: &Path,
        candidates: &Candidates<'_>,
        only_direct: bool,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let is_null_first = is_null_transformation(candidates.first.properties().name());
        let (source_changes, target_changes) =
            self.epoch_changes(candidates.source, candidates.target)?;
        let seconds = if only_direct {
            self.direct(candidates.source, candidates.target)?.0
        } else {
            self.create_at_target(candidates.source, candidates.target)?
        };
        let middle = if path.has_height {
            self.raised(candidates.target)?
        } else {
            Arc::clone(candidates.target)
        };
        let Some(third) = self
            .create_at_target(&middle, &path.target)?
            .into_iter()
            .next()
        else {
            return Ok(());
        };
        let is_null_third = is_null_transformation(third.properties().name());
        let changes = source_changes.len().max(target_changes.len()).max(1);
        for change in 0..changes {
            for second in &seconds {
                if !has_identifiers(second) || is_axis_order_reversal(second) {
                    continue;
                }
                let mut second = second.clone();
                if is_null_first || is_null_third {
                    second.mark_derived();
                }
                if path.has_height {
                    second = match steps(&second) {
                        Some(inner) => {
                            let raised = inner
                                .iter()
                                .map(|step| self.raise_step(step))
                                .collect::<Result<Vec<_>, _>>()?;
                            match self.chain(raised) {
                                Ok(chain) => chain,
                                Err(PlannerError::EmptyIntersection) => continue,
                                Err(problem) => return Err(problem),
                            }
                        }
                        None => self.raise_step(&second)?,
                    };
                }
                let mut parts = Vec::new();
                if !is_null_first {
                    parts.push(candidates.first.clone());
                }
                parts.extend(source_changes.get(change).cloned());
                parts.push(second);
                parts.extend(target_changes.get(change).cloned());
                if !is_null_third {
                    parts.push(third.clone());
                }
                let has_source = parts
                    .first()
                    .is_some_and(|part| part.source_crs().is_some());
                if let Some(first) = parts.first_mut()
                    && let Some(to) = first.target_crs().cloned()
                {
                    first.set_crs(Arc::clone(&path.source), to);
                }
                if has_source
                    && let Some(last) = parts.last_mut()
                    && let Some(from) = last.source_crs().cloned()
                {
                    last.set_crs(from, Arc::clone(&path.target));
                }
                self.add_chain(results, parts)?;
            }
        }
        Ok(())
    }

    /// Upstream's `createOperationsWithDatumPivot`.
    pub fn over_datum_pivot(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &GeodeticCrs,
        to: &GeodeticCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Some(catalog) = self.catalog() else {
            return Ok(());
        };
        for crs in [from, to] {
            let datum = crs.single_datum();
            let name = datum.properties().name().to_ascii_lowercase();
            if datum.properties().identifiers().is_empty()
                && (name == "unknown" || name.starts_with("unknown based on "))
            {
                return Ok(());
            }
        }
        let boxed = |list: Vec<Arc<GeodeticCrs>>| -> Vec<Arc<Crs>> {
            list.into_iter().map(|crs| arc((*crs).clone())).collect()
        };
        let sources = boxed(self.crs_on_datum_of(catalog, from)?);
        let targets = boxed(self.crs_on_datum_of(catalog, to)?);
        let path = Path {
            source: Arc::clone(source),
            target: Arc::clone(target),
            has_height: from.coordinate_system().axes().len() == 3
                && to.coordinate_system().axes().len() == 3,
        };
        let is_ignf = is_authority(source, "IGNF") && is_authority(target, "IGNF");
        let passes = if is_ignf { 1 } else { 3 };
        let kind = |crs: &Crs| match crs {
            Crs::Geodetic(crs) => Some(nature(crs)),
            _ => None,
        };
        let name = |crs: &Arc<Crs>| crs.properties().name().to_owned();
        let (source_name, target_name) = (name(source), name(target));
        for pass in 0..passes {
            let only_direct = pass == 0 && passes == 3;
            // First the candidates with the names of the two CRSs.
            for candidate in &sources {
                if name(candidate) != source_name {
                    continue;
                }
                let end = if path.has_height {
                    self.raised(candidate)?
                } else {
                    Arc::clone(candidate)
                };
                for other in &targets {
                    if name(other) != target_name
                        || (pass == 1 && kind(candidate) != kind(other))
                        || (pass == 2 && kind(candidate) == kind(other))
                    {
                        continue;
                    }
                    let Some(first) = self.create_at_source(source, &end)?.into_iter().next()
                    else {
                        continue;
                    };
                    let candidates = Candidates {
                        source: candidate,
                        target: other,
                        first: &first,
                    };
                    self.through(&path, &candidates, only_direct, results)?;
                    if !results.is_empty() && !all_use_proj(results) {
                        return Ok(());
                    }
                }
            }
            for candidate in &sources {
                let has_same_name = name(candidate) == source_name;
                let end = if path.has_height {
                    self.raised(candidate)?
                } else {
                    Arc::clone(candidate)
                };
                let Some(first) = self.create_at_source(source, &end)?.into_iter().next() else {
                    continue;
                };
                for other in &targets {
                    if has_same_name && name(other) == target_name {
                        continue;
                    }
                    let candidates = Candidates {
                        source: candidate,
                        target: other,
                        first: &first,
                    };
                    self.through(&path, &candidates, only_direct, results)?;
                    if !results.is_empty() && !all_use_proj(results) {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }

    /// Upstream's `createOperationsEnsembleCRSToOtherGeodCRS`.
    pub fn over_members(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &GeodeticCrs,
        to: &GeodeticCrs,
    ) -> super::Operations {
        self.in_alternative_geographic = true;
        self.in_intermediate = true;
        self.in_datum_pivot = true;
        let result = self.members(source, target, from, to);
        self.in_alternative_geographic = false;
        self.in_intermediate = false;
        self.in_datum_pivot = false;
        result
    }

    /// The first geodetic CRS of a kind on the datum of a CRS.
    fn sibling(&self, crs: &GeodeticCrs, wanted: Nature) -> Result<Option<Arc<Crs>>, PlannerError> {
        let Some(catalog) = self.catalog() else {
            return Ok(None);
        };
        Ok(self
            .crs_on_datum(catalog, &crs.single_datum(), "")?
            .into_iter()
            .find(|other| nature(other) == wanted)
            .map(|other| arc((*other).clone())))
    }

    fn members(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &GeodeticCrs,
        to: &GeodeticCrs,
    ) -> super::Operations {
        let mut results = Vec::new();
        let (Some(catalog), DatumRef::Ensemble(ensemble)) = (self.catalog(), from.datum()) else {
            return Ok(results);
        };
        let Some(wanted_area) = to
            .domains()
            .first()
            .and_then(|domain| domain.domain_of_validity())
        else {
            return Ok(results);
        };
        let has_height =
            from.coordinate_system().axes().len() == 3 && to.coordinate_system().axes().len() == 3;
        let kinds: &[Nature] = if has_height {
            &[Nature::WithHeight, Nature::Geocentric]
        } else {
            &[Nature::Flat]
        };
        for &wanted in kinds {
            for member in ensemble.members() {
                let Datum::Geodetic(member) = member else {
                    continue;
                };
                let Some(area) = member
                    .domains()
                    .first()
                    .and_then(|domain| domain.domain_of_validity())
                else {
                    continue;
                };
                let area_of_interest = self.settings.area_of_interest.as_ref();
                if !area.intersects(wanted_area)
                    || area_of_interest.is_some_and(|other| !area.intersects(other))
                {
                    continue;
                }
                for candidate in self.crs_on_datum(catalog, member, "")? {
                    if nature(&candidate) != wanted {
                        continue;
                    }
                    let middle = arc((*candidate).clone());
                    self.through_member(source, target, from, to, &middle, &mut results)?;
                }
            }
        }
        Ok(results)
    }

    /// The paths over the CRS of one member of the ensemble of the source.
    fn through_member(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &GeodeticCrs,
        to: &GeodeticCrs,
        middle: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Crs::Geodetic(member) = &**middle else {
            return Ok(());
        };
        let mut operations = Vec::new();
        let mut last = None;
        if nature(member) == Nature::Geocentric
            && nature(to) == Nature::WithHeight
            && let Some(geocentric) = self.sibling(to, Nature::Geocentric)?
        {
            operations = self.create(middle, &geocentric)?;
            last = self
                .create_at_target(&geocentric, target)?
                .into_iter()
                .next();
        }
        if operations.is_empty() {
            last = None;
            operations = self.create(middle, target)?;
        }
        let has_shape_of_source = nature(member) == nature(from)
            && member
                .coordinate_system()
                .is_equivalent_to(from.coordinate_system(), Criterion::Equivalent);
        if has_shape_of_source {
            for operation in operations {
                if operation.has_ballpark_transformation() {
                    continue;
                }
                let mut operation = operation;
                if let Some(interpolation) = operation.interpolation_crs()
                    && is_equivalent(interpolation, middle)
                {
                    operation.set_interpolation_crs(Arc::clone(source));
                }
                if let Some(last) = &last {
                    operation = self.chain(vec![operation, last.clone()])?;
                }
                results.push(make::with_crs(&operation, source, target));
            }
            return Ok(());
        }
        let mut conversion = None;
        let mut firsts = Vec::new();
        if nature(member) == Nature::Geocentric
            && nature(from) == Nature::WithHeight
            && let Some(geocentric) = self.sibling(from, Nature::Geocentric)?
        {
            conversion = self
                .create_at_source(source, &geocentric)?
                .into_iter()
                .next();
            self.in_datum_pivot = false;
            let found = self.create_at_source(&geocentric, middle);
            self.in_datum_pivot = true;
            firsts = found?;
        }
        if firsts.is_empty() {
            conversion = None;
            firsts = self.create_at_source(source, middle)?;
        }
        let Some(first) = firsts
            .into_iter()
            .next()
            .filter(|first| !first.has_ballpark_transformation())
        else {
            return Ok(());
        };
        for operation in operations {
            if operation.has_ballpark_transformation() {
                continue;
            }
            let parts = conversion
                .iter()
                .chain([&first, &operation])
                .chain(last.iter())
                .cloned()
                .collect();
            results.push(self.chain(parts)?);
        }
        Ok(())
    }
}
