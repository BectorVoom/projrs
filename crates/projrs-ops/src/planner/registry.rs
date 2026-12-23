// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Looking up the operations that a catalog lists for two CRSs.

use std::sync::Arc;

use projrs_core::catalog::{
    AuthorityCode, CatalogError, Intermediates, NameSearch, NameType, ObjectKind, OperationCatalog,
    OperationQuery,
};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::object::Criterion;

use super::dispatch::{Session, inverted, is_equivalent};
use super::filter::{Filtered, without_missing_grids};
use super::{Operations, PlannerError, arc};

/// The identifiers of a CRS.
fn own_ids(crs: &Crs) -> impl Iterator<Item = AuthorityCode> {
    crs.properties().identifiers().iter().filter_map(|id| {
        let authority = id.code_space().filter(|authority| !authority.is_empty())?;
        Some(AuthorityCode::new(authority, id.code()))
    })
}

/// A catalog result, with `None` for an object that is missing or broken.
fn found<T>(result: Result<T, CatalogError>) -> Result<Option<T>, PlannerError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(problem @ CatalogError::Source(_)) => Err(problem.into()),
        Err(_) => Ok(None),
    }
}

/// Whether the datum of a geodetic CRS is one that nothing is known about.
fn has_unknown_datum(crs: &Crs) -> bool {
    let Crs::Geodetic(crs) = crs else {
        return false;
    };
    let datum = crs.single_datum();
    let properties = datum.properties();
    let name = properties.name().to_ascii_lowercase();
    properties.identifiers().is_empty()
        && (name == "unknown" || name.starts_with("unknown based on "))
}

impl Session<'_> {
    /// Upstream's `buildCRSIds`: the identifiers of the catalog objects that
    /// the CRS is.
    pub fn crs_ids(
        &mut self,
        catalog: &dyn OperationCatalog,
        crs: &Crs,
    ) -> Result<Vec<AuthorityCode>, PlannerError> {
        let mut ids = Vec::new();
        for id in own_ids(crs) {
            if let Some(known) = found(catalog.crs(&id))?
                && known.is_equivalent_to(crs, Criterion::EquivalentExceptAxisOrder, None)
            {
                ids.push(id);
            }
        }
        let name = crs.properties().name();
        if !ids.is_empty() || name.eq_ignore_ascii_case("unknown") {
            return Ok(ids);
        }
        let (name_type, axes) = match crs {
            Crs::Geodetic(geodetic) if geodetic.is_geographic() => {
                if geodetic.single_datum().properties().name() == "unknown" {
                    return Ok(ids);
                }
                (
                    NameType::Crs,
                    Some(geodetic.coordinate_system().axes().len()),
                )
            }
            Crs::Projected(_) => (NameType::ProjectedCrs, None),
            Crs::Vertical(_) => (NameType::Crs, None),
            _ => return Ok(ids),
        };
        let key = (name_type, axes, name.to_owned());
        if let Some(known) = self.ids_by_name.get(&key) {
            return Ok(known.clone());
        }
        let authority = match self.settings.authority.as_str() {
            "any" => "",
            authority => authority,
        };
        let search = NameSearch {
            name,
            types: &[name_type],
            is_approximate: false,
            limit: None,
        };
        let mut matches = Vec::new();
        for hit in catalog.find_by_name(authority, &search)? {
            let Some(other) = found(catalog.crs(&hit.id))? else {
                continue;
            };
            let same_kind = match (&other, crs) {
                (Crs::Geodetic(other), Crs::Geodetic(_)) => {
                    hit.kind == Some(ObjectKind::GeodeticCrs)
                        && other.is_geographic()
                        && Some(other.coordinate_system().axes().len()) == axes
                }
                (Crs::Projected(_), Crs::Projected(_)) | (Crs::Vertical(_), Crs::Vertical(_)) => {
                    true
                }
                _ => false,
            };
            if same_kind {
                matches.push((hit.id, other));
            }
        }
        if let [(_, only)] = matches.as_slice()
            && is_equivalent(crs, only)
        {
            ids.extend(own_ids(only).take(1));
        }
        self.ids_by_name.insert(key, ids.clone());
        Ok(ids)
    }

    /// Upstream's `getCandidateAuthorities`. An empty text means all.
    fn candidate_authorities(
        &self,
        catalog: &dyn OperationCatalog,
        source: &str,
        target: &str,
    ) -> Result<Vec<String>, PlannerError> {
        let any_as_empty = |name: &str| {
            if name == "any" {
                String::new()
            } else {
                name.to_owned()
            }
        };
        if !self.settings.authority.is_empty() {
            return Ok(vec![any_as_empty(&self.settings.authority)]);
        }
        let mut authorities: Vec<String> = catalog
            .allowed_authorities(source, target)?
            .iter()
            .map(|name| any_as_empty(name))
            .collect();
        if authorities.is_empty() {
            authorities.push(String::new());
        }
        Ok(authorities)
    }

    pub fn query(&self, authority: String) -> OperationQuery {
        OperationQuery {
            authority,
            use_proj_grid_names: self.settings.use_proj_grid_names,
            discard_superseded: self.settings.discard_superseded,
            extents: self.extents.iter().flatten().cloned().collect(),
        }
    }

    fn filtered(&self, operations: &[CoordinateOperation]) -> Vec<CoordinateOperation> {
        Filtered::new(self.settings, &self.extents, operations, false).operations
    }

    /// Upstream's `findOpsInRegistryDirect`. The second value says whether the
    /// catalog had operations before they were filtered.
    pub fn direct(
        &mut self,
        source: &Crs,
        target: &Crs,
    ) -> Result<(Vec<CoordinateOperation>, bool), PlannerError> {
        let Some(catalog) = self.catalog() else {
            return Ok((Vec::new(), false));
        };
        let is_unknown = |crs: &Crs| {
            crs.properties().identifiers().is_empty()
                && crs.properties().name().eq_ignore_ascii_case("unknown")
        };
        if is_unknown(source) || is_unknown(target) {
            return Ok((Vec::new(), false));
        }
        let source_ids = self.crs_ids(catalog, source)?;
        let target_ids = self.crs_ids(catalog, target)?;
        for from in &source_ids {
            for to in &target_ids {
                let authorities =
                    self.candidate_authorities(catalog, from.authority(), to.authority())?;
                let mut operations = Vec::new();
                for authority in authorities {
                    let is_proj = authority == "PROJ";
                    let found = catalog.operations(Some(from), to, &self.query(authority))?;
                    operations.extend(without_missing_grids(self.settings, found)?);
                    if !is_proj && !operations.is_empty() {
                        return Ok((self.filtered(&operations), true));
                    }
                }
            }
        }
        Ok((Vec::new(), false))
    }

    /// Upstream's `findOpsInRegistryDirectTo`: the operations from any CRS to
    /// the target.
    pub fn direct_to(&mut self, target: &Crs) -> Result<Vec<CoordinateOperation>, PlannerError> {
        let Some(catalog) = self.catalog() else {
            return Ok(Vec::new());
        };
        for to in &self.crs_ids(catalog, target)? {
            let authorities =
                self.candidate_authorities(catalog, to.authority(), to.authority())?;
            let mut operations = Vec::new();
            for authority in authorities {
                let is_proj = authority == "PROJ";
                let mut query = self.query(authority);
                query.extents = self.extents.iter().flatten().cloned().collect();
                let found = catalog.operations(None, to, &query)?;
                operations.extend(without_missing_grids(self.settings, found)?);
                if !is_proj && !operations.is_empty() {
                    return Ok(self.filtered(&operations));
                }
            }
        }
        Ok(Vec::new())
    }

    /// The geodetic CRSs on a datum, as upstream's
    /// `createGeodeticCRSFromDatum` finds them.
    pub fn crs_on_datum(
        &self,
        catalog: &dyn OperationCatalog,
        datum: &GeodeticDatum,
        preferred_authority: &str,
    ) -> Result<Vec<Arc<GeodeticCrs>>, PlannerError> {
        let factory = match self.settings.authority.as_str() {
            "any" => "",
            authority => authority,
        };
        let properties = datum.properties();
        let mut ids: Vec<(AuthorityCode, &str)> = Vec::new();
        for id in properties.identifiers() {
            let Some(authority) = id.code_space().filter(|authority| !authority.is_empty()) else {
                continue;
            };
            let restriction = if preferred_authority == authority {
                authority
            } else {
                factory
            };
            ids.push((AuthorityCode::new(authority, id.code()), restriction));
        }
        let name = properties.name();
        if properties.identifiers().is_empty() && name != "unknown" && name != "unnamed" {
            let search = NameSearch {
                name,
                types: &[NameType::GeodeticDatum],
                is_approximate: false,
                limit: Some(2),
            };
            if let [hit] = catalog.find_by_name(factory, &search)?.as_slice()
                && let Some(known) = found(catalog.geodetic_datum(&hit.id))?
                && datum.is_equivalent_to(&known, Criterion::Equivalent, self.aliases())
            {
                let restriction = if preferred_authority == hit.id.authority() {
                    hit.id.authority().to_owned()
                } else {
                    factory.to_owned()
                };
                let ids = catalog.geodetic_ids_on_datum(&restriction, &hit.id)?;
                return load(catalog, &ids);
            }
        }
        let mut result = Vec::new();
        for (datum, restriction) in ids {
            let ids = catalog.geodetic_ids_on_datum(restriction, &datum)?;
            result.extend(load(catalog, &ids)?);
        }
        Ok(result)
    }

    pub fn crs_on_datum_of(
        &self,
        catalog: &dyn OperationCatalog,
        crs: &GeodeticCrs,
    ) -> Result<Vec<Arc<GeodeticCrs>>, PlannerError> {
        let preferred = match crs.properties().identifiers() {
            [only] => only.code_space().unwrap_or(""),
            _ => "",
        };
        self.crs_on_datum(catalog, &crs.single_datum(), preferred)
    }

    /// Upstream's `findsOpsInRegistryWithIntermediate`.
    pub fn with_intermediates(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        over_datums: bool,
    ) -> Operations {
        let Some(catalog) = self.catalog() else {
            return Ok(Vec::new());
        };
        for crs in [source, target] {
            if has_unknown_datum(crs) || matches!(&**crs, Crs::Bound(_)) {
                return Ok(Vec::new());
            }
        }
        let source_ids = self.crs_ids(catalog, source)?;
        if source_ids.is_empty() {
            return match &**source {
                Crs::Geodetic(geodetic) => {
                    self.over_candidates(catalog, source, geodetic, target, over_datums)
                }
                _ => Ok(Vec::new()),
            };
        }
        let target_ids = self.crs_ids(catalog, target)?;
        if target_ids.is_empty() {
            return inverted(self.with_intermediates(target, source, over_datums)?);
        }
        for from in &source_ids {
            for to in &target_ids {
                let authorities =
                    self.candidate_authorities(catalog, from.authority(), to.authority())?;
                let is_any = self.settings.authority == "any";
                let restriction = match authorities.as_slice() {
                    [only] if !is_any => only.clone(),
                    _ => String::new(),
                };
                let allowed = if !is_any && authorities.len() > 1 {
                    authorities
                } else {
                    Vec::new()
                };
                let query = self.query(restriction);
                let any_extent = !self.check_extent();
                let operations = if over_datums {
                    let pairs =
                        catalog.operations_over_datums(from, to, &query, &allowed, any_extent)?;
                    let mut operations = Vec::with_capacity(pairs.len());
                    for (first, second) in pairs {
                        operations.push(self.link(source, first, second, target)?);
                    }
                    operations
                } else {
                    let geographic =
                        |crs: &Crs| matches!(crs, Crs::Geodetic(crs) if crs.is_geographic());
                    let pairs = catalog.operations_with_intermediates(
                        from,
                        to,
                        &query,
                        &allowed,
                        Intermediates {
                            only: &self.settings.intermediates,
                            geographic_only: self.settings.intermediates.is_empty()
                                && geographic(source)
                                && geographic(target),
                        },
                        any_extent,
                    )?;
                    let mut operations = Vec::with_capacity(pairs.len());
                    for (first, second) in pairs {
                        operations.push(super::make::concatenate(vec![first, second], false)?);
                    }
                    operations
                };
                let operations = without_missing_grids(self.settings, operations)?;
                if !operations.is_empty() {
                    return Ok(self.filtered(&operations));
                }
            }
        }
        Ok(Vec::new())
    }

    /// Joins the two operations of a path over a datum with the ends and with
    /// each other.
    fn link(
        &self,
        source: &Arc<Crs>,
        first: CoordinateOperation,
        second: CoordinateOperation,
        target: &Arc<Crs>,
    ) -> Result<CoordinateOperation, PlannerError> {
        // Upstream uses a factory without database here.
        let without_catalog = |from: &Crs, to: &Crs| -> Result<_, PlannerError> {
            let planner = super::OperationPlanner::builder().build();
            planner
                .operations(from, to)?
                .into_iter()
                .next()
                .ok_or(PlannerError::Unsupported("a path over two unrelated CRSs"))
        };
        let (Some(first_source), Some(first_target), Some(second_source), Some(second_target)) = (
            first.source_crs().cloned(),
            first.target_crs().cloned(),
            second.source_crs().cloned(),
            second.target_crs().cloned(),
        ) else {
            return Err(PlannerError::Unsupported("an operation without CRSs"));
        };
        let mut steps = Vec::new();
        if !is_equivalent(source, &first_source) {
            steps.push(without_catalog(source, &first_source)?);
        }
        steps.push(first);
        if !is_equivalent(&first_target, &second_source) {
            steps.push(without_catalog(&first_target, &second_source)?);
        }
        steps.push(second);
        if !is_equivalent(&second_target, target) {
            steps.push(without_catalog(&second_target, target)?);
        }
        super::make::concatenate(steps, false)
    }

    /// The paths from a CRS that the catalog does not have, over the CRSs that
    /// it has on the same datum.
    fn over_candidates(
        &mut self,
        catalog: &dyn OperationCatalog,
        source: &Arc<Crs>,
        geodetic: &GeodeticCrs,
        target: &Arc<Crs>,
        over_datums: bool,
    ) -> Operations {
        let mut results = Vec::new();
        let originating = source.originating_authority().unwrap_or("");
        for candidate in self.crs_on_datum_of(catalog, geodetic)? {
            let ids = candidate.properties().identifiers();
            let is_other_authority = !originating.is_empty()
                && match ids {
                    [only] => only.code_space() != Some(originating),
                    [] => true,
                    _ => false,
                };
            if is_other_authority
                || candidate.coordinate_system().axes().len()
                    != geodetic.coordinate_system().axes().len()
                || candidate.is_geographic() != geodetic.is_geographic()
            {
                continue;
            }
            if let Crs::Geodetic(to) = &**target
                && self.is_same_datum(&candidate.single_datum(), &to.single_datum())
            {
                continue;
            }
            let candidate = arc((*candidate).clone());
            let seconds = self.with_intermediates(&candidate, target, over_datums)?;
            if seconds.is_empty() {
                continue;
            }
            self.in_intermediate = true;
            let firsts = self.create_without_epochs(source, &candidate);
            self.in_intermediate = false;
            for first in firsts? {
                for second in &seconds {
                    self.add_chain(&mut results, vec![first.clone(), second.clone()])?;
                }
            }
            if !results.is_empty() {
                break;
            }
        }
        Ok(results)
    }
}

fn load(
    catalog: &dyn OperationCatalog,
    ids: &[AuthorityCode],
) -> Result<Vec<Arc<GeodeticCrs>>, PlannerError> {
    let mut list = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(crs) = found(catalog.geodetic_crs(id))? {
            list.push(crs);
        }
    }
    Ok(list)
}
