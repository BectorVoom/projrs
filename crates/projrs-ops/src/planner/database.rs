// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The order of the searches in a catalog.

use std::sync::Arc;

use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{Crs, DatumRef, GeodeticCrs};
use projrs_core::datum::Datum;

use super::PlannerError;
use super::dispatch::{Session, inverted};
use super::filter::{Filtered, has_too_small_areas};
use super::make::{self, is_exportable};
use super::measures::{accuracy, requires_input_time, steps};
use super::settings::IntermediateUse;

/// Upstream's `hasIdentifiers`.
pub(super) fn has_identifiers(operation: &CoordinateOperation) -> bool {
    !operation.properties().identifiers().is_empty()
        || steps(operation).is_some_and(|steps| steps.iter().any(has_identifiers))
}

/// Whether a geodetic datum is a member of an ensemble of the other CRS.
fn is_in_ensemble(crs: &GeodeticCrs, other: &GeodeticCrs) -> bool {
    let (DatumRef::Datum(datum), DatumRef::Ensemble(ensemble)) = (crs.datum(), other.datum())
    else {
        return false;
    };
    ensemble.members().iter().any(|member| {
        matches!(member, Datum::Geodetic(member) if datum.is_equivalent_to(
            member,
            projrs_core::object::Criterion::Equivalent,
            None,
        ))
    })
}

/// Whether every operation has a `PROJ` step between a datum and its ensemble.
fn only_over_ensemble_members(operations: &[CoordinateOperation]) -> bool {
    operations.iter().all(|operation| {
        steps(operation).is_some_and(|steps| {
            steps.iter().any(|step| {
                let properties = step.properties();
                let is_proj = matches!(
                    properties.identifiers(),
                    [only] if only.code_space().is_some_and(|name| name.contains("PROJ"))
                );
                let geodetic =
                    |crs: Option<&Arc<Crs>>| crs.and_then(|crs| crs.geodetic_crs()).cloned();
                match (geodetic(step.source_crs()), geodetic(step.target_crs())) {
                    (Some(a), Some(b)) if is_proj => {
                        is_in_ensemble(&a, &b) || is_in_ensemble(&b, &a)
                    }
                    _ => false,
                }
            })
        })
    })
}

impl Session<'_> {
    /// Whether an operation of accuracy 0 covers the area.
    pub fn has_perfect_result(&self, operations: &[CoordinateOperation]) -> bool {
        Filtered::new(self.settings, &self.extents, operations, true)
            .operations
            .iter()
            .any(|operation| accuracy(operation) == 0.0)
    }

    /// Upstream's `createOperationsFromDatabase`. Returns whether the result
    /// is complete.
    pub fn search_catalog(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<bool, PlannerError> {
        let geographic = |crs: &Crs| matches!(crs, Crs::Geodetic(crs) if crs.is_geographic());
        if geographic(source) && matches!(&**target, Crs::Vertical(_)) {
            let complete =
                self.swapped(|session| session.search_catalog(target, source, results))?;
            *results = inverted(std::mem::take(results))?;
            if !results.is_empty() {
                return Ok(true);
            }
            // Upstream goes on with the CRSs in their own order.
            let _ = complete;
        } else if geographic(target) && matches!(&**source, Crs::Vertical(_)) {
            *results = inverted(
                self.without_epochs(|session| session.over_geoid_models(target, source))?,
            )?;
            if !results.is_empty() {
                if let Crs::Vertical(from) = &**source {
                    self.vertical_to_geographic_guessed(source, target, from, results)?;
                }
                return Ok(true);
            }
        }

        if let (Crs::Geodetic(from), Crs::Geodetic(to)) = (&**source, &**target)
            && self.over_point_motions(source, target, from, to, results)?
        {
            return Ok(true);
        }

        let (found, mut had_direct) = self.direct(source, target)?;
        *results = found;
        if self.has_perfect_result(results) {
            return Ok(true);
        }
        let mut check_perfect = false;
        let mut same_datum = false;
        let vertical = |crs: &Crs| matches!(crs, Crs::Vertical(_));
        let geodetic = match (&**source, &**target) {
            (Crs::Geodetic(from), Crs::Geodetic(to)) => Some((from, to)),
            _ => None,
        };
        if vertical(source) || vertical(target) {
            if results.is_empty() {
                // Upstream's second search overwrites the flag.
                if let Some(found) = self.direct_with_height(source, target, results)? {
                    had_direct = found;
                }
            }
            if results.is_empty() {
                self.search_heights(source, target, results)?;
            }
        } else if let Some((from, to)) = geodetic {
            same_datum = self.is_same_datum(&from.single_datum(), &to.single_datum());
            if results.is_empty() && !same_datum && !self.in_datum_pivot {
                self.in_datum_pivot = true;
                let done = self.over_datum_pivot(source, target, from, to, results);
                self.in_datum_pivot = false;
                done?;
                check_perfect = !results.is_empty();
            }
        } else if results.is_empty()
            && !self.in_engineering
            && self.settings.intermediate_use != IntermediateUse::Never
        {
            self.in_engineering = true;
            let done = self.over_engineering_links(source, target, results);
            self.in_engineering = false;
            done?;
        }

        let mut has_instantiable = results.len() > 1;
        if let [only] = results.as_slice() {
            has_instantiable = is_exportable(only);
            had_direct &= has_instantiable;
        }
        let use_intermediates = self.settings.intermediate_use;
        if !same_datum
            && !self.in_intermediate
            && (((results.is_empty() || !has_instantiable)
                && !had_direct
                && use_intermediates == IntermediateUse::IfNoDirect)
                || use_intermediates == IntermediateUse::Always)
        {
            let found = self.with_intermediates(source, target, false)?;
            results.extend(found);
            check_perfect = !results.is_empty();
        }

        let mut tried_datums = false;
        if !self.in_datum_pivot
            && !self.in_intermediate
            && geodetic.is_some()
            && !same_datum
            && self.settings.intermediates.is_empty()
            && use_intermediates != IntermediateUse::Never
        {
            let is_replaced = |operation: &CoordinateOperation| {
                operation.properties().remarks().contains("Replaced by")
            };
            let only_replaced = had_direct && results.iter().all(is_replaced);
            if !had_direct || only_replaced {
                let too_small = has_too_small_areas(results, self.settings, &self.extents);
                let is_static = |crs: &Arc<Crs>| !crs.is_dynamic(false);
                if results.is_empty()
                    || only_replaced
                    || too_small
                    // Only time-dependent operations between static CRSs.
                    || (results.iter().all(requires_input_time)
                        && is_static(source)
                        && is_static(target))
                    || only_over_ensemble_members(results)
                {
                    tried_datums = true;
                    let mut found = self.with_intermediates(source, target, true)?;
                    if too_small && !results.is_empty() {
                        let names: Vec<String> = results
                            .iter()
                            .map(|operation| operation.properties().name().to_owned())
                            .collect();
                        found.retain(|operation| {
                            !names
                                .iter()
                                .any(|name| name == operation.properties().name())
                        });
                    }
                    results.extend(found);
                    check_perfect = !results.is_empty();
                }
            }
        }

        if let Some((from, to)) = geodetic
            && !tried_datums
            && !self.in_alternative_geographic
            && !self.in_intermediate
            && !self.in_datum_pivot
            && !same_datum
        {
            let is_ensemble = |crs: &GeodeticCrs| crs.datum().as_ensemble().is_some();
            let (a, b) = (from.properties().name(), to.properties().name());
            let is_australian = |name: &str| name == "GDA94" || name == "GDA2020";
            if is_ensemble(from) != is_ensemble(to)
                && !is_in_ensemble(to, from)
                && !is_in_ensemble(from, to)
                && !(is_australian(a) && b == "WGS 84")
                && !(a == "WGS 84" && is_australian(b))
            {
                if is_ensemble(from) && !to.domains().is_empty() {
                    results.extend(self.over_members(source, target, from, to)?);
                } else if is_ensemble(to) && !from.domains().is_empty() {
                    let found =
                        self.swapped(|session| session.over_members(target, source, to, from))?;
                    results.extend(inverted(found)?);
                }
                check_perfect = !results.is_empty();
            }
        }
        Ok(check_perfect && self.has_perfect_result(results))
    }

    /// For a geographic 2D CRS and a vertical CRS, the operations of the
    /// geographic 3D CRS. `None` for other pairs.
    fn direct_with_height(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<Option<bool>, PlannerError> {
        let is_flat = |crs: &Crs| {
            matches!(
                crs,
                Crs::Geodetic(crs)
                    if crs.is_geographic() && crs.coordinate_system().axes().len() == 2
            )
        };
        let raised = |session: &Self, crs: &Crs| -> Result<Crs, PlannerError> {
            Ok(crs.promote_to_3d(None, session.crs_source())?)
        };
        let (found, had_direct) = if is_flat(source) && matches!(&**target, Crs::Vertical(_)) {
            let source = raised(self, source)?;
            self.direct(&source, target)?
        } else if is_flat(target) && matches!(&**source, Crs::Vertical(_)) {
            let target = raised(self, target)?;
            self.direct(source, &target)?
        } else {
            return Ok(None);
        };
        results.extend(
            found
                .iter()
                .map(|operation| make::with_crs(operation, source, target)),
        );
        Ok(Some(had_direct))
    }
}
