// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The searches in a catalog for heights: geoid models, and paths over other
//! vertical CRSs.

use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, NameSearch, NameType, OperationCatalog};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{Crs, DatumRef, VerticalCrs};
use projrs_core::datum::{Datum, VerticalDatum};
use projrs_core::object::{Criterion, ObjectProperties};

use super::PlannerError;
use super::database::has_identifiers;
use super::dispatch::{Session, inverted, is_equivalent};
use super::{Operations, arc};

/// The parts of the search that must not call themselves.
#[derive(Clone, Copy, Default)]
pub(super) struct HeightSearches {
    pub geographic_over_vertical: bool,
    pub vertical_over_vertical: bool,
    pub over_other_geographic: bool,
}

/// The geographic CRS with another height axis, if its unit is not the metre.
fn with_height_of(
    session: &Session<'_>,
    operation_source: &Crs,
    geographic: &Crs,
) -> Result<Option<Arc<Crs>>, PlannerError> {
    let Some([_, _, height]) = geographic.coordinate_system().map(|cs| cs.axes()) else {
        return Ok(None);
    };
    if height.unit().conversion_to_si() == 1.0 {
        return Ok(None);
    }
    let flat = operation_source.demote_to_2d(None, session.crs_source())?;
    Ok(Some(arc(flat.promote_with_axis(
        None,
        session.crs_source(),
        height,
    )?)))
}

impl Session<'_> {
    /// Upstream's `createOperationsGeogToVertFromGeoid`: over the geoid models
    /// of the vertical CRS.
    pub fn over_geoid_models(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        let mut results = Vec::new();
        let (Some(catalog), Crs::Vertical(vertical)) = (self.catalog(), &**target) else {
            return Ok(results);
        };
        for model in vertical.geoid_models() {
            let names = self.settings.use_proj_grid_names;
            let properties = model.properties();
            let found = match properties.identifiers().first() {
                Some(id) => {
                    let id = AuthorityCode::new(id.code_space().unwrap_or(""), id.code());
                    vec![catalog.coordinate_operation(&id, names)?]
                }
                None if properties.name().starts_with("PROJ ") => {
                    return Err(PlannerError::Unsupported(
                        "a geoid model from a PROJ.4 grid",
                    ));
                }
                None => catalog.transformations_for_geoid(properties.name(), names)?,
            };
            for operation in found {
                let ends = (
                    operation.source_crs().map(AsRef::as_ref),
                    operation.target_crs().map(AsRef::as_ref),
                );
                let operation = match ends {
                    (Some(Crs::Geodetic(from)), Some(Crs::Vertical(_))) if from.is_geographic() => {
                        operation
                    }
                    (Some(Crs::Vertical(_)), Some(Crs::Geodetic(to))) if to.is_geographic() => {
                        operation.inverse()?
                    }
                    _ => continue,
                };
                results.push(self.reach_wanted_vertical(source, target, operation)?);
            }
        }
        Ok(results)
    }

    /// Adds the change of the height unit of the source and the change from
    /// the vertical CRS of the model to the wanted one.
    fn reach_wanted_vertical(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        operation: CoordinateOperation,
    ) -> Result<CoordinateOperation, PlannerError> {
        let mut steps = Vec::new();
        if let Some(from) = operation.source_crs()
            && matches!(&**from, Crs::Geodetic(from) if from.is_geographic())
            && let Some(own) = with_height_of(self, from, source)?
        {
            let from = Arc::clone(from);
            steps.extend(self.create_without_epochs(&own, &from)?.into_iter().next());
        }
        let reached = operation.target_crs().cloned();
        steps.push(operation);
        if let Some(reached) = reached
            && !is_equivalent(&reached, target)
            && let (Crs::Vertical(from), Crs::Vertical(to)) = (&*reached, &**target)
        {
            let mut between = Vec::new();
            self.vertical_to_vertical(&reached, target, from, to, &mut between)?;
            steps.extend(between.into_iter().next());
        }
        self.chain(steps)
    }

    /// Upstream's `findCandidateVertCRSForDatum`.
    fn vertical_on_datum(
        &self,
        catalog: &dyn OperationCatalog,
        datum: &VerticalDatum,
    ) -> Result<Vec<Arc<Crs>>, PlannerError> {
        let properties = datum.properties();
        let mut ids = Vec::new();
        for id in properties.identifiers() {
            if let Some(authority) = id.code_space().filter(|authority| !authority.is_empty()) {
                ids.push(AuthorityCode::new(authority, id.code()));
            }
        }
        let name = properties.name();
        if properties.identifiers().is_empty() && name != "unknown" && name != "unnamed" {
            let search = NameSearch {
                name,
                types: &[NameType::Datum],
                is_approximate: false,
                limit: Some(2),
            };
            if let [hit] = catalog.find_by_name("", &search)?.as_slice()
                && let Ok(Datum::Vertical(known)) = catalog.datum(&hit.id)
                && datum.is_equivalent_to(&known, Criterion::Equivalent)
            {
                ids.push(hit.id.clone());
            }
        }
        let mut candidates = Vec::new();
        for datum in ids {
            for id in catalog.vertical_ids_on_datum(datum.authority(), &datum)? {
                candidates.push(arc(catalog.crs(&id)?));
            }
        }
        Ok(candidates)
    }

    /// From a geographic CRS over another vertical CRS on the datum of the
    /// target.
    fn over_vertical_from_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        vertical: &VerticalCrs,
    ) -> Operations {
        let mut results = Vec::new();
        let (Some(catalog), DatumRef::Datum(datum)) = (self.catalog(), vertical.datum()) else {
            return Ok(results);
        };
        for candidate in self.vertical_on_datum(catalog, datum)? {
            let firsts = self.create_at_source(source, &candidate)?;
            if firsts.is_empty() {
                continue;
            }
            let Some(second) = self.create(&candidate, target)?.into_iter().next() else {
                continue;
            };
            for first in firsts.into_iter().filter(has_identifiers) {
                if is_equivalent(&candidate, target) {
                    results.push(first);
                } else {
                    results.push(self.chain(vec![first, second.clone()])?);
                }
            }
            if !results.is_empty() {
                break;
            }
        }
        Ok(results)
    }

    /// Between two vertical CRSs over another one on one of their datums.
    fn over_other_vertical(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &VerticalCrs,
        to: &VerticalCrs,
    ) -> Operations {
        let mut results = Vec::new();
        let Some(catalog) = self.catalog() else {
            return Ok(results);
        };
        if let DatumRef::Datum(datum) = to.datum() {
            for candidate in self.vertical_on_datum(catalog, datum)? {
                if is_equivalent(&candidate, target) {
                    continue;
                }
                let firsts = self.create_at_source(source, &candidate)?;
                if firsts.is_empty() {
                    continue;
                }
                let Some(second) = self.create(&candidate, target)?.into_iter().next() else {
                    continue;
                };
                for first in firsts.into_iter().filter(has_identifiers) {
                    self.add_chain(&mut results, vec![first, second.clone()])?;
                }
            }
        }
        if results.is_empty()
            && let DatumRef::Datum(datum) = from.datum()
        {
            for candidate in self.vertical_on_datum(catalog, datum)? {
                if is_equivalent(&candidate, source) {
                    continue;
                }
                let seconds = self.create(&candidate, target)?;
                if seconds.is_empty() {
                    continue;
                }
                let Some(first) = self
                    .create_at_source(source, &candidate)?
                    .into_iter()
                    .next()
                else {
                    continue;
                };
                for second in seconds.into_iter().filter(has_identifiers) {
                    self.add_chain(&mut results, vec![first.clone(), second])?;
                }
            }
        }
        Ok(results)
    }

    /// The operations from any CRS to the target, with the geographic ones
    /// going from the source.
    fn over_other_geographic(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        let mut results = Vec::new();
        for operation in self.direct_to(target)? {
            let Some(from) = operation.source_crs().cloned() else {
                continue;
            };
            if !matches!(&*from, Crs::Geodetic(crs) if crs.is_geographic()) {
                continue;
            }
            match with_height_of(self, &from, source)? {
                Some(own) => {
                    if let Some(first) = self.create_without_epochs(&own, &from)?.into_iter().next()
                    {
                        results.push(self.chain(vec![first, operation])?);
                    }
                }
                None => results.push(operation),
            }
        }
        Ok(results)
    }

    /// Geographic 3D to vertical over the geographic 2D CRS of the same datum.
    /// Returns whether that applies.
    fn over_flat_geographic(
        &mut self,
        geographic: &Arc<Crs>,
        vertical: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<bool, PlannerError> {
        let (Some(catalog), Crs::Geodetic(crs)) = (self.catalog(), &**geographic) else {
            return Ok(false);
        };
        if !crs.is_geographic()
            || crs.coordinate_system().axes().len() != 3
            || !matches!(&**vertical, Crs::Vertical(_))
        {
            return Ok(false);
        }
        for candidate in self.crs_on_datum_of(catalog, crs)? {
            if candidate.is_geographic() && candidate.coordinate_system().axes().len() == 2 {
                let candidate = arc((*candidate).clone());
                *results = self.direct(&candidate, vertical)?.0;
                break;
            }
        }
        Ok(true)
    }

    /// Upstream's `createOperationsFromDatabaseWithVertCRS`.
    pub fn search_heights(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let geographic = |crs: &Crs| matches!(crs, Crs::Geodetic(crs) if crs.is_geographic());
        if results.is_empty() && !self.heights.geographic_over_vertical {
            self.heights.geographic_over_vertical = true;
            let found = match (&**source, &**target) {
                (from, Crs::Vertical(to)) if geographic(from) => {
                    self.over_vertical_from_geographic(source, target, to)
                }
                (Crs::Vertical(from), to) if geographic(to) => self
                    .swapped(|session| session.over_vertical_from_geographic(target, source, from))
                    .and_then(inverted),
                _ => Ok(Vec::new()),
            };
            self.heights.geographic_over_vertical = false;
            *results = found?;
        }
        if results.is_empty()
            && !self.over_flat_geographic(source, target, results)?
            && self.over_flat_geographic(target, source, results)?
        {
            *results = inverted(std::mem::take(results))?;
        }
        if results.is_empty()
            && !self.heights.vertical_over_vertical
            && let (Crs::Vertical(from), Crs::Vertical(to)) = (&**source, &**target)
        {
            self.heights.vertical_over_vertical = true;
            let found = self.over_other_vertical(source, target, from, to);
            self.heights.vertical_over_vertical = false;
            *results = found?;
        }
        if results.is_empty() && !self.heights.over_other_geographic {
            let is_vertical = |crs: &Crs| matches!(crs, Crs::Vertical(_));
            self.heights.over_other_geographic = true;
            let found = if geographic(source) && is_vertical(target) {
                self.over_other_geographic(source, target)
            } else if geographic(target) && is_vertical(source) {
                self.over_other_geographic(target, source)
                    .and_then(inverted)
            } else {
                Ok(Vec::new())
            };
            self.heights.over_other_geographic = false;
            *results = found?;
        }
        Ok(())
    }

    /// Upstream's `createOperationsEngineeringWithIntermediate`.
    pub fn engineering_over_intermediate(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
    ) -> Operations {
        let mut results = Vec::new();
        for first in inverted(self.direct_to(source)?)? {
            let Some(middle) = first.target_crs().cloned() else {
                continue;
            };
            if is_equivalent(&middle, target) {
                continue;
            }
            for second in self.create(&middle, target)? {
                self.add_chain(&mut results, vec![first.clone(), second])?;
            }
        }
        Ok(results)
    }

    /// Tries [`Self::engineering_over_intermediate`] from either side.
    pub fn over_engineering_links(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        if matches!(&**source, Crs::Engineering(_)) {
            *results = self.engineering_over_intermediate(source, target)?;
        }
        if results.is_empty() && matches!(&**target, Crs::Engineering(_)) {
            *results = inverted(
                self.swapped(|session| session.engineering_over_intermediate(target, source))?,
            )?;
        }
        Ok(())
    }

    /// The vertical CRS of the catalog with the name of one without an
    /// identifier.
    pub fn known_vertical(&self, crs: &Arc<Crs>) -> Result<Option<Arc<Crs>>, PlannerError> {
        let Some(catalog) = self.catalog() else {
            return Ok(None);
        };
        let properties: &ObjectProperties = crs.properties();
        let name = properties.name();
        if !properties.identifiers().is_empty() || name == "unnamed" || name == "unknown" {
            return Ok(None);
        }
        let search = NameSearch {
            name,
            types: &[NameType::Crs],
            is_approximate: false,
            limit: Some(2),
        };
        let hits = catalog.find_by_name("", &search)?;
        let [hit] = hits.as_slice() else {
            return Ok(None);
        };
        let known = catalog.crs(&hit.id)?;
        Ok((matches!(known, Crs::Vertical(_))
            && is_equivalent(&known, crs)
            && !known.properties().identifiers().is_empty())
        .then(|| arc(known)))
    }
}
