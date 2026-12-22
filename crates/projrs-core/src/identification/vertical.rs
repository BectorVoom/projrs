// Upstream: PROJ/src/iso19111/crs.cpp lines 4062-4165

//! Finding catalog entries for a vertical CRS.

use std::sync::Arc;

use crate::catalog::{AuthorityCode, CatalogError};
use crate::crs::{Crs, VerticalCrs};
use crate::identification::{Found, IdentifyCatalog, has_code_for, has_id_for, is_insignificant};
use crate::object::{AliasSource, Criterion};

impl VerticalCrs {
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
            let this = Crs::Vertical(self.clone());
            let this_name = self.properties().name();
            if has_code_for(self.properties(), catalog.authority()) {
                for id in self.properties().identifiers() {
                    if !has_id_for(id, catalog.authority()) {
                        continue;
                    }
                    let Some(space) = id.code_space() else {
                        continue;
                    };
                    match catalog.vertical_by_id(&AuthorityCode::new(space, id.code())) {
                        Ok(crs) => {
                            let other = Crs::Vertical((*crs).clone());
                            let confidence = if this.is_equivalent_to(
                                &other,
                                Criterion::Equivalent,
                                Some(aliases),
                            ) {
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
                    for cand_id in catalog.vertical_ids_by_name(this_name, approximate)? {
                        let crs = match catalog.vertical_by_id(&cand_id) {
                            Ok(crs) => crs,
                            Err(CatalogError::Source(error)) => {
                                return Err(CatalogError::Source(error));
                            }
                            Err(_) => continue,
                        };
                        let other = Crs::Vertical((*crs).clone());
                        if this.is_equivalent_to(&other, Criterion::Equivalent, Some(aliases)) {
                            if crs.properties().name() == this_name {
                                return Ok(vec![Found::new((*crs).clone(), 100)]);
                            }
                            res.push((crs, 90));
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

/// Sorts by confidence, then by exact name, then by name.
fn sort(res: &mut [(Arc<VerticalCrs>, u8)], this_name: &str) {
    res.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| {
                (b.0.properties().name() == this_name).cmp(&(a.0.properties().name() == this_name))
            })
            .then_with(|| a.0.properties().name().cmp(b.0.properties().name()))
    });
}
