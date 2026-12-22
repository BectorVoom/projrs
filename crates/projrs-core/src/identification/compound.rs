// Upstream: PROJ/src/iso19111/crs.cpp lines 5704-5892

//! Finding catalog entries for a compound CRS.

use std::collections::HashSet;
use std::sync::Arc;

use crate::catalog::{AuthorityCode, CatalogError};
use crate::crs::{CompoundCrs, Crs};
use crate::identification::{Found, IdentifyCatalog, has_code_for, has_id_for, is_insignificant};
use crate::metadata::is_equivalent_name;
use crate::object::{AliasSource, Criterion};

impl CompoundCrs {
    /// Lists catalog entries for this CRS, with a confidence from 0 to 100.
    ///
    /// Without a catalog the list is empty. A wrong identifier stops the
    /// search. Reading one bad entry is skipped, but a failing catalog is
    /// reported.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the catalog cannot be read.
    pub fn identify(
        &self,
        catalog: Option<&dyn IdentifyCatalog>,
    ) -> Result<Vec<Found>, CatalogError> {
        let mut res: Vec<(Arc<Self>, u8)> = Vec::new();
        if let Some(catalog) = catalog {
            let aliases = catalog as &dyn AliasSource;
            let this = Crs::Compound(self.clone());
            let this_name = self.properties().name();
            let criterion = implicit_criterion(self);
            let mut found_name = false;
            if has_code_for(self.properties(), catalog.authority()) {
                for id in self.properties().identifiers() {
                    if !has_id_for(id, catalog.authority()) {
                        continue;
                    }
                    let Some(space) = id.code_space() else {
                        continue;
                    };
                    match catalog.compound_by_id(&AuthorityCode::new(space, id.code())) {
                        Ok(crs) => {
                            let other = Crs::Compound((*crs).clone());
                            let confidence =
                                if this.is_equivalent_to(&other, criterion, Some(aliases)) {
                                    100
                                } else {
                                    25
                                };
                            return Ok(vec![Found::new((*crs).clone(), confidence)]);
                        }
                        Err(CatalogError::Source(error)) => {
                            return Err(CatalogError::Source(error));
                        }
                        Err(_) => continue,
                    }
                }
            } else if !is_insignificant(this_name) {
                for approximate in [false, true] {
                    for cand_id in catalog.compound_ids_by_name(this_name, approximate)? {
                        let crs = match catalog.compound_by_id(&cand_id) {
                            Ok(crs) => crs,
                            Err(CatalogError::Source(error)) => {
                                return Err(CatalogError::Source(error));
                            }
                            Err(_) => continue,
                        };
                        found_name |= is_equivalent_name(this_name, crs.properties().name());
                        let other = Crs::Compound((*crs).clone());
                        if this.is_equivalent_to(&other, criterion, Some(aliases)) {
                            if crs.properties().name() == this_name {
                                return Ok(vec![Found::new((*crs).clone(), 100)]);
                            }
                            let close = is_equivalent_name(this_name, crs.properties().name());
                            res.push((crs, if close { 90 } else { 70 }));
                        } else {
                            res.push((crs, 25));
                        }
                    }
                    if !res.is_empty() {
                        break;
                    }
                }
            }
            sort(&mut res, this_name);
            if self.properties().identifiers().is_empty()
                && !found_name
                && (res.is_empty() || res[0].1 < 50)
            {
                let mut known = HashSet::new();
                for (crs, _) in &res {
                    if let Some(id) = crs.properties().identifiers().first()
                        && let Some(space) = id.code_space()
                    {
                        known.insert((space.to_owned(), id.code().to_owned()));
                    }
                }
                let parts = self.components();
                if parts.len() == 2 {
                    let horizontal = parts[0].identify(Some(catalog))?;
                    let vertical = parts[1].identify(Some(catalog))?;
                    let horizontal_ids = ids_of(&horizontal);
                    let vertical_ids = ids_of(&vertical);
                    if !(horizontal_ids.is_empty() && vertical_ids.is_empty()) {
                        for cand_id in
                            catalog.compound_ids_from_existing(&horizontal_ids, &vertical_ids)?
                        {
                            if known.contains(&(
                                cand_id.authority().to_owned(),
                                cand_id.code().to_owned(),
                            )) {
                                continue;
                            }
                            let crs = match catalog.compound_by_id(&cand_id) {
                                Ok(crs) => crs,
                                Err(CatalogError::Source(error)) => {
                                    return Err(CatalogError::Source(error));
                                }
                                Err(_) => continue,
                            };
                            let other = Crs::Compound((*crs).clone());
                            if this.is_equivalent_to(&other, criterion, Some(aliases)) {
                                res.push((crs, if is_insignificant(this_name) { 90 } else { 70 }));
                            } else {
                                res.push((crs, 25));
                            }
                        }
                        sort(&mut res, this_name);
                        if res.len() == 1
                            && res[0].1 == 90
                            && res[0].0.properties().name() == this_name
                        {
                            res[0].1 = 100;
                        }
                    }
                }
            }
            if self.properties().identifiers().is_empty()
                && res.is_empty()
                && self.components().len() == 2
            {
                let parts = self.components();
                let horizontal = parts[0].identify(Some(catalog))?;
                let vertical = parts[1].identify(Some(catalog))?;
                if horizontal.len() == 1
                    && vertical.len() == 1
                    && horizontal[0].confidence >= 70
                    && vertical[0].confidence >= 70
                {
                    let crs = CompoundCrs::from_components(vec![
                        Arc::new(horizontal[0].crs.clone()),
                        Arc::new(vertical[0].crs.clone()),
                    ])
                    .map_err(|problem| CatalogError::Invalid {
                        id: AuthorityCode::new("", ""),
                        kind: "compound CRS",
                        reason: problem.to_string(),
                    })?;
                    let confidence = core::cmp::min(
                        if crs.properties().name() == this_name {
                            100
                        } else if is_equivalent_name(this_name, crs.properties().name()) {
                            90
                        } else {
                            70
                        },
                        core::cmp::min(horizontal[0].confidence, vertical[0].confidence),
                    );
                    res.push((Arc::new(crs), confidence));
                }
            }
            if res.len() >= 2 {
                let highest = res[0].1;
                res.retain(|pair| pair.1 == highest);
            }
        }
        Ok(res
            .into_iter()
            .map(|(crs, confidence)| Found::new((*crs).clone(), confidence))
            .collect())
    }
}

/// The criterion, ignoring axis order when the axes were not given.
fn implicit_criterion(crs: &CompoundCrs) -> Criterion {
    let first = crs.components().first().map(Arc::as_ref);
    let mut implicit = first.is_some_and(|crs| crs.has_implicit_axes());
    if !implicit && let Some(Crs::Projected(projected)) = first {
        implicit = Crs::Projected(projected.clone()).has_implicit_axes()
            || projected.base().has_implicit_axes();
    }
    if implicit {
        Criterion::EquivalentExceptAxisOrder
    } else {
        Criterion::Equivalent
    }
}

/// The first identifiers of found entries, using the base of bound ones.
fn ids_of(found: &[Found]) -> Vec<AuthorityCode> {
    found
        .iter()
        .filter_map(|pair| {
            let crs = match &pair.crs {
                Crs::Bound(bound) => bound.base(),
                crs => crs,
            };
            crs.properties().identifiers().first().and_then(|id| {
                id.code_space()
                    .map(|space| AuthorityCode::new(space, id.code()))
            })
        })
        .collect()
}

/// Sorts by confidence, then by exact name, then by name.
fn sort(res: &mut [(Arc<CompoundCrs>, u8)], this_name: &str) {
    res.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| {
                (b.0.properties().name() == this_name).cmp(&(a.0.properties().name() == this_name))
            })
            .then_with(|| a.0.properties().name().cmp(b.0.properties().name()))
    });
}
