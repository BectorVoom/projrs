// Upstream: PROJ/src/iso19111/crs.cpp lines 2877-3186

//! Finding catalog entries for a geodetic CRS.

use std::sync::Arc;

use crate::catalog::{AuthorityCode, CatalogError};
use crate::coordinate_system::CoordinateSystem;
use crate::crs::GeodeticCrs;
use crate::identification::{
    Found, IdentifyCatalog, geodetic_type_of, has_code_for, has_id_for, is_insignificant,
};
use crate::metadata::{Identifier, is_equivalent_name};
use crate::object::{AliasSource, Criterion};

impl GeodeticCrs {
    /// Lists catalog entries for this CRS, with a confidence from 0 to 100.
    ///
    /// Without a catalog only the hard-coded answers for `EPSG:4326`,
    /// `EPSG:4267`, and `EPSG:4269` are found. A wrong identifier stops the
    /// search. Reading one bad entry is skipped, but a failing catalog is
    /// reported.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the catalog cannot be read.
    pub fn identify(
        &self,
        catalog: Option<&dyn IdentifyCatalog>,
    ) -> Result<Vec<Found>, CatalogError> {
        let this_name = self.properties().name();
        let implicit = self.has_implicit_axes();
        let criterion = if implicit {
            Criterion::EquivalentExceptAxisOrder
        } else {
            Criterion::Equivalent
        };
        if catalog.is_none_or(|catalog| {
            let authority = catalog.authority();
            authority.is_empty() || authority == Identifier::EPSG
        }) {
            let known = [Self::epsg_4326(), Self::epsg_4267(), Self::epsg_4269()];
            for crs in &known {
                let name_match = is_equivalent_name(this_name, crs.properties().name());
                let name_equal = this_name == crs.properties().name();
                let aliases = catalog.map(|catalog| catalog as &dyn AliasSource);
                let is_same = self.is_equivalent_to(crs, criterion, aliases);
                if name_match && is_same && (catalog.is_none() || name_equal) {
                    return Ok(vec![Found::new(
                        crs.clone(),
                        if name_equal { 100 } else { 90 },
                    )]);
                }
                if catalog.is_none() {
                    if name_equal && !is_same {
                        return Ok(vec![Found::new(crs.clone(), 25)]);
                    }
                    if is_same {
                        return Ok(vec![Found::new(crs.clone(), 70)]);
                    }
                }
            }
        }
        let Some(catalog) = catalog else {
            return Ok(Vec::new());
        };
        let aliases = catalog as &dyn AliasSource;
        let crs_type = geodetic_type_of(self);
        let this_datum = self.single_datum();
        let mut res: Vec<(Arc<Self>, u8)> = Vec::new();

        if is_insignificant(this_name) {
            search_by_datum_or_ellipsoid(self, catalog, &this_datum, crs_type, &mut res)?;
        } else if has_code_for(self.properties(), catalog.authority()) {
            for id in self.properties().identifiers() {
                if !has_id_for(id, catalog.authority()) {
                    continue;
                }
                let Some(space) = id.code_space() else {
                    continue;
                };
                match catalog.geodetic_by_id(&AuthorityCode::new(space, id.code())) {
                    Ok(crs) => {
                        let confidence = if self.is_equivalent_to(&crs, criterion, Some(aliases)) {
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
        } else {
            let mut found_better = false;
            for approximate in [false, true] {
                for cand_id in catalog.geodetic_ids_by_name(this_name, approximate)? {
                    let crs = match catalog.geodetic_by_id(&cand_id) {
                        Ok(crs) => crs,
                        Err(CatalogError::Source(error)) => {
                            return Err(CatalogError::Source(error));
                        }
                        Err(_) => continue,
                    };
                    if self.is_equivalent_to(&crs, criterion, Some(aliases)) {
                        if crs.properties().name() == this_name {
                            return Ok(vec![Found::new((*crs).clone(), 100)]);
                        }
                        let close = is_equivalent_name(this_name, crs.properties().name());
                        res.push((crs, if close { 90 } else { 70 }));
                        found_better = true;
                    } else {
                        res.push((crs, 25));
                    }
                }
                if !res.is_empty() {
                    break;
                }
            }
            if !found_better {
                search_by_datum_or_ellipsoid(self, catalog, &this_datum, crs_type, &mut res)?;
            }
        }

        sort(
            &mut res,
            this_name,
            self.coordinate_system(),
            &this_datum,
            Some(aliases),
        );
        if res.len() >= 2 && res[0].1 == 90 {
            res.retain(|pair| pair.1 == 90);
        }
        Ok(res
            .into_iter()
            .map(|(crs, confidence)| Found::new((*crs).clone(), confidence))
            .collect())
    }
}

/// Looks for entries on the datum, or on the ellipsoid if it has none.
fn search_by_datum_or_ellipsoid(
    crs: &GeodeticCrs,
    catalog: &dyn IdentifyCatalog,
    datum: &Arc<crate::datum::GeodeticDatum>,
    crs_type: &str,
    res: &mut Vec<(Arc<GeodeticCrs>, u8)>,
) -> Result<(), CatalogError> {
    if !datum.properties().identifiers().is_empty() {
        search_by_datum(crs, catalog, datum, crs_type, res)?;
        return Ok(());
    }
    let mut changed = false;
    for candidate in catalog.geodetic_datums_by_name(datum.properties().name())? {
        changed |= search_by_datum(crs, catalog, &candidate, crs_type, res)?;
    }
    if !changed {
        search_by_ellipsoid(crs, catalog, datum, crs_type, res)?;
    }
    Ok(())
}

/// Looks for entries on the identifiers of a datum.
fn search_by_datum(
    crs: &GeodeticCrs,
    catalog: &dyn IdentifyCatalog,
    datum: &Arc<crate::datum::GeodeticDatum>,
    crs_type: &str,
    res: &mut Vec<(Arc<GeodeticCrs>, u8)>,
) -> Result<bool, CatalogError> {
    let criterion = if crs.has_implicit_axes() {
        Criterion::EquivalentExceptAxisOrder
    } else {
        Criterion::Equivalent
    };
    let aliases = catalog as &dyn AliasSource;
    let mut changed = false;
    for id in datum.properties().identifiers() {
        let Some(space) = id.code_space() else {
            continue;
        };
        for cand_id in
            catalog.geodetic_ids_from_datum(&AuthorityCode::new(space, id.code()), crs_type)?
        {
            let crs_found = match catalog.geodetic_by_id(&cand_id) {
                Ok(crs_found) => crs_found,
                Err(CatalogError::Source(error)) => return Err(CatalogError::Source(error)),
                Err(_) => continue,
            };
            if crs.is_equivalent_to(&crs_found, criterion, Some(aliases)) {
                res.push((crs_found, 70));
                changed = true;
            }
        }
    }
    Ok(changed)
}

/// Looks for entries on the shape of the ellipsoid.
fn search_by_ellipsoid(
    crs: &GeodeticCrs,
    catalog: &dyn IdentifyCatalog,
    datum: &Arc<crate::datum::GeodeticDatum>,
    crs_type: &str,
    res: &mut Vec<(Arc<GeodeticCrs>, u8)>,
) -> Result<(), CatalogError> {
    let ellipsoid = datum.ellipsoid();
    let prime_meridian = datum.prime_meridian();
    let implicit = crs.has_implicit_axes();
    let ids: Vec<AuthorityCode> = if ellipsoid.properties().identifiers().is_empty() {
        catalog.ellipsoid_ids_like(ellipsoid)?
    } else {
        ellipsoid
            .properties()
            .identifiers()
            .iter()
            .filter_map(|id| {
                id.code_space()
                    .map(|space| AuthorityCode::new(space, id.code()))
            })
            .collect()
    };
    for ell_id in &ids {
        for cand_id in catalog.geodetic_ids_from_ellipsoid(ell_id, crs_type)? {
            let found = match catalog.geodetic_by_id(&cand_id) {
                Ok(found) => found,
                Err(CatalogError::Source(error)) => return Err(CatalogError::Source(error)),
                Err(_) => continue,
            };
            let found_datum = found.single_datum();
            if found_datum
                .ellipsoid()
                .is_equivalent_to(ellipsoid, Criterion::Equivalent)
                && found_datum
                    .prime_meridian()
                    .is_equivalent_to(prime_meridian, Criterion::Equivalent)
                && (implicit
                    || crs
                        .coordinate_system()
                        .is_equivalent_to(found.coordinate_system(), Criterion::Equivalent))
            {
                res.push((found, 60));
            }
        }
    }
    Ok(())
}

/// Sorts by confidence, then by name, datum, axes, and ellipsoid name.
fn sort(
    res: &mut [(Arc<GeodeticCrs>, u8)],
    this_name: &str,
    this_system: &CoordinateSystem,
    datum: &Arc<crate::datum::GeodeticDatum>,
    aliases: Option<&dyn AliasSource>,
) {
    res.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| {
                (b.0.properties().name() == this_name).cmp(&(a.0.properties().name() == this_name))
            })
            .then_with(|| {
                let a_same =
                    datum.is_equivalent_to(&a.0.single_datum(), Criterion::Equivalent, aliases);
                let b_same =
                    datum.is_equivalent_to(&b.0.single_datum(), Criterion::Equivalent, aliases);
                b_same.cmp(&a_same)
            })
            .then_with(|| {
                let a_same =
                    this_system.is_equivalent_to(a.0.coordinate_system(), Criterion::Equivalent);
                let b_same =
                    this_system.is_equivalent_to(b.0.coordinate_system(), Criterion::Equivalent);
                b_same.cmp(&a_same)
            })
            .then_with(|| {
                let count = this_system.axes().len();
                (b.0.coordinate_system().axes().len() == count)
                    .cmp(&(a.0.coordinate_system().axes().len() == count))
            })
            .then_with(|| {
                let a_name = is_equivalent_name(
                    a.0.single_datum().ellipsoid().properties().name(),
                    a.0.properties().name(),
                );
                let b_name = is_equivalent_name(
                    b.0.single_datum().ellipsoid().properties().name(),
                    b.0.properties().name(),
                );
                b_name.cmp(&a_name)
            })
            .then_with(|| a.0.properties().name().cmp(b.0.properties().name()))
    });
}
