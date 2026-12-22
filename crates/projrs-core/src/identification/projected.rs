// Upstream: PROJ/src/iso19111/crs.cpp lines 4967-5280

//! Finding catalog entries for a projected CRS.

use std::collections::HashSet;
use std::sync::Arc;

use crate::catalog::{AuthorityCode, CatalogError};
use crate::coordinate_system::{AxisOrder, CoordinateSystem};
use crate::crs::{Crs, GeodeticCrs, ProjectedCrs};
use crate::identification::{
    Found, IdentifyCatalog, confidence_for, has_code_for, has_id_for, is_insignificant,
};
use crate::metadata::{Identifier, is_equivalent_name};
use crate::object::{AliasSource, Criterion, ObjectProperties};
use crate::unit::UnitOfMeasure;

impl ProjectedCrs {
    /// Lists catalog entries for this CRS, with a confidence from 0 to 100.
    ///
    /// Without a catalog only the hard-coded UTM answers are found. An
    /// identifier that does not match does not stop the search; other
    /// entries are still tried. Reading one bad entry is skipped, but a
    /// failing catalog is reported.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the catalog cannot be read.
    pub fn identify(
        &self,
        catalog: Option<&dyn IdentifyCatalog>,
    ) -> Result<Vec<Found>, CatalogError> {
        let this_name = self.properties().name();
        let base_res = identify_base(self, catalog)?;
        if base_res.len() == 1
            && base_res[0].confidence >= 70
            && catalog.is_none_or(|catalog| {
                let authority = catalog.authority();
                authority.is_empty() || authority == Identifier::EPSG
            })
            && let Some((zone, north)) = self.conversion().utm_zone()
            && self.coordinate_system().is_equivalent_to(
                &CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
                Criterion::Equivalent,
            )
            && let Some(found) = utm(self, catalog, &base_res[0], zone, north, this_name)?
        {
            return Ok(found);
        }

        let mut res: Vec<(Arc<Self>, u8)> = Vec::new();
        if let Some(catalog) = catalog {
            let aliases = catalog as &dyn AliasSource;
            let this = Crs::Projected(self.clone());
            let mut ctx = AddCtx::new(self, this_name);
            let mut found_name = false;
            if has_code_for(self.properties(), catalog.authority()) {
                for id in self.properties().identifiers() {
                    if !has_id_for(id, catalog.authority()) {
                        continue;
                    }
                    let Some(space) = id.code_space() else {
                        continue;
                    };
                    match catalog.projected_by_id(&AuthorityCode::new(space, id.code())) {
                        Ok(crs) => {
                            let other = Crs::Projected((*crs).clone());
                            let same = this.is_equivalent_to(
                                &other,
                                Criterion::EquivalentExceptAxisOrder,
                                Some(aliases),
                            );
                            res.push((crs, if same { 100 } else { 25 }));
                            if same {
                                return Ok(into_found(res));
                            }
                        }
                        Err(CatalogError::Source(error)) => {
                            return Err(CatalogError::Source(error));
                        }
                        Err(_) => continue,
                    }
                }
                ctx.id_mismatch = true;
            } else if !is_insignificant(this_name) {
                let semi_major = self.base().ellipsoid().semi_major_axis().si_value();
                for approximate in [false, true] {
                    for hit in catalog.projected_ids_by_name(this_name, approximate)? {
                        let crs = match catalog.projected_by_id(&hit.id) {
                            Ok(crs) => crs,
                            Err(CatalogError::Source(error)) => {
                                return Err(CatalogError::Source(error));
                            }
                            Err(_) => continue,
                        };
                        found_name |= is_equivalent_name(this_name, &hit.matched);
                        let candidate_major = crs.base().ellipsoid().semi_major_axis().si_value();
                        if (semi_major - candidate_major).abs() <= 1e-4 * semi_major {
                            let close = is_equivalent_name(this_name, &hit.matched);
                            if add_crs(&mut res, &ctx, Some(aliases), crs, close) == 100 {
                                return Ok(into_found(res));
                            }
                        }
                    }
                    if !res.is_empty() {
                        break;
                    }
                }
            }
            sort(&mut res, this_name);
            if !found_name && (res.is_empty() || res[0].1 < 50) {
                let mut known = HashSet::new();
                for (crs, _) in &res {
                    if let Some(id) = crs.properties().identifiers().first()
                        && let Some(space) = id.code_space()
                    {
                        known.insert((space.to_owned(), id.code().to_owned()));
                    }
                }
                let base_ids = base_ids_for_search(self, catalog)?;
                let close = is_insignificant(this_name);
                for cand_id in catalog.projected_ids_from_existing(self, &base_ids)? {
                    if known.contains(&(cand_id.authority().to_owned(), cand_id.code().to_owned()))
                    {
                        continue;
                    }
                    let crs = match catalog.projected_by_id(&cand_id) {
                        Ok(crs) => crs,
                        Err(CatalogError::Source(error)) => {
                            return Err(CatalogError::Source(error));
                        }
                        Err(_) => continue,
                    };
                    add_crs(&mut res, &ctx, Some(aliases), crs, close);
                }
                sort(&mut res, this_name);
            }
            if res.len() >= 2 {
                let highest = res[0].1;
                res.retain(|pair| pair.1 == highest);
            }
        }
        Ok(into_found(res))
    }
}

/// Identifies the base CRS, ignoring a longitude-first axis order.
fn identify_base(
    crs: &ProjectedCrs,
    catalog: Option<&dyn IdentifyCatalog>,
) -> Result<Vec<Found>, CatalogError> {
    let base = crs.base();
    if base.is_geographic() && base.coordinate_system().axis_order() == AxisOrder::LongitudeLatitude
    {
        let unit = base
            .coordinate_system()
            .axes()
            .first()
            .map_or(UnitOfMeasure::DEGREE, |axis| axis.unit().clone());
        let swapped = with_system(base, CoordinateSystem::latitude_longitude(unit))?;
        return swapped.identify(catalog);
    }
    base.identify(catalog)
}

/// The base CRSs that limit the search by shape: the matches of the base CRS
/// and of the same one with the other axis order.
///
/// Upstream: the start of `createProjectedCRSFromExisting`.
fn base_ids_for_search(
    crs: &ProjectedCrs,
    catalog: &dyn IdentifyCatalog,
) -> Result<Vec<AuthorityCode>, CatalogError> {
    let base = crs.base();
    let mut found = base.identify(Some(catalog))?;
    if base.is_geographic() {
        let unit = base
            .coordinate_system()
            .axes()
            .first()
            .map_or(UnitOfMeasure::DEGREE, |axis| axis.unit().clone());
        let other = match base.coordinate_system().axis_order() {
            AxisOrder::LongitudeLatitude => Some(CoordinateSystem::latitude_longitude(unit)),
            AxisOrder::LatitudeLongitude => Some(CoordinateSystem::longitude_latitude(unit)),
            _ => None,
        };
        if let Some(system) = other {
            found.extend(with_system(base, system)?.identify(Some(catalog))?);
        }
    }
    Ok(found
        .iter()
        .filter_map(|found| {
            let id = found.crs.properties().identifiers().first()?;
            Some(AuthorityCode::new(id.code_space()?, id.code()))
        })
        .collect())
}

/// The geographic CRS with other axes.
fn with_system(base: &GeodeticCrs, system: CoordinateSystem) -> Result<GeodeticCrs, CatalogError> {
    GeodeticCrs::new(
        ObjectProperties::new(base.properties().name()),
        base.datum().clone(),
        system,
    )
    .map_err(|problem| CatalogError::Invalid {
        id: AuthorityCode::new("", ""),
        kind: "geodetic CRS",
        reason: problem.to_string(),
    })
}

/// The hard-coded UTM answers, or `None` when the base is not a UTM base.
fn utm(
    crs: &ProjectedCrs,
    catalog: Option<&dyn IdentifyCatalog>,
    base: &Found,
    zone: u32,
    north: bool,
    wanted: &str,
) -> Result<Option<Vec<Found>>, CatalogError> {
    let aliases = catalog.map(|catalog| catalog as &dyn AliasSource);
    let Crs::Geodetic(base_crs) = &base.crs else {
        return Ok(None);
    };
    let (name, code, canonical) =
        if base_crs.is_equivalent_to(&GeodeticCrs::epsg_4326(), Criterion::Equivalent, aliases) {
            (
                format!("WGS 84 / UTM zone {zone}{}", if north { "N" } else { "S" }),
                (if north { 32600 } else { 32700 }) + zone,
                GeodeticCrs::epsg_4326(),
            )
        } else if north
            && ((1..=22).contains(&zone) || zone == 59 || zone == 60)
            && base_crs.is_equivalent_to(&GeodeticCrs::epsg_4267(), Criterion::Equivalent, aliases)
        {
            (
                format!("NAD27 / UTM zone {zone}N"),
                if zone >= 59 {
                    3370 + zone - 59
                } else {
                    26700 + zone
                },
                GeodeticCrs::epsg_4267(),
            )
        } else if north
            && ((1..=23).contains(&zone) || zone == 59 || zone == 60)
            && base_crs.is_equivalent_to(&GeodeticCrs::epsg_4269(), Criterion::Equivalent, aliases)
        {
            (
                format!("NAD83 / UTM zone {zone}N"),
                if zone >= 59 {
                    3372 + zone - 59
                } else {
                    26900 + zone
                },
                GeodeticCrs::epsg_4269(),
            )
        } else {
            return Ok(None);
        };
    let found = ProjectedCrs::new(
        ObjectProperties::epsg(&name, code),
        Arc::new(canonical),
        Arc::new(crs.conversion().identify()),
        crs.coordinate_system().clone(),
    )
    .map_err(|problem| CatalogError::Invalid {
        id: AuthorityCode::new("", ""),
        kind: "projected CRS",
        reason: problem.to_string(),
    })?;
    Ok(Some(vec![Found::new(found, confidence_for(&name, wanted))]))
}

/// Converts scored entries into results.
fn into_found(res: Vec<(Arc<ProjectedCrs>, u8)>) -> Vec<Found> {
    res.into_iter()
        .map(|(crs, confidence)| Found::new((*crs).clone(), confidence))
        .collect()
}

/// Sorts by confidence, then by exact name, then by name.
fn sort(res: &mut [(Arc<ProjectedCrs>, u8)], this_name: &str) {
    res.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| {
                (b.0.properties().name() == this_name).cmp(&(a.0.properties().name() == this_name))
            })
            .then_with(|| a.0.properties().name().cmp(b.0.properties().name()))
    });
}

/// Data of this CRS that scoring needs.
struct AddCtx<'a> {
    /// The CRS to identify.
    this: &'a ProjectedCrs,
    /// The name of the CRS.
    name: &'a str,
    /// Whether the axes were not given.
    implicit: bool,
    /// Whether the datum name is worth comparing.
    datum_counts: bool,
    /// Whether no entry has an identifier that the CRS gives.
    id_mismatch: bool,
}

impl<'a> AddCtx<'a> {
    /// Collects the data.
    fn new(this: &'a ProjectedCrs, name: &'a str) -> Self {
        let datum = this.base().single_datum();
        let datum_name = datum.properties().name();
        Self {
            this,
            name,
            implicit: Crs::Projected(this.clone()).has_implicit_axes(),
            datum_counts: !datum_name.to_ascii_lowercase().starts_with("unknown")
                && datum_name != "unnamed",
            id_mismatch: false,
        }
    }
}

/// Scores a candidate, following upstream's `addCRS`.
fn add_crs(
    res: &mut Vec<(Arc<ProjectedCrs>, u8)>,
    ctx: &AddCtx,
    aliases: Option<&dyn AliasSource>,
    crs: Arc<ProjectedCrs>,
    close_name: bool,
) -> u8 {
    let this = ctx.this;
    let this_crs = Crs::Projected(this.clone());
    let other_crs = Crs::Projected((*crs).clone());
    let axis_unit = this
        .coordinate_system()
        .axes()
        .first()
        .map(|axis| axis.unit());
    let unit_same = axis_unit.is_some_and(|unit| {
        crs.coordinate_system()
            .axes()
            .first()
            .is_some_and(|axis| unit.is_equivalent_to(axis.unit()))
    });
    let base_datum = this.base().single_datum();
    let other_base_datum = crs.base().single_datum();
    let unknown_mix = (base_datum.properties().name() == "unknown")
        != (other_base_datum.properties().name() == "unknown");
    let whole =
        this_crs.is_equivalent_to(&other_crs, Criterion::EquivalentExceptAxisOrder, aliases);
    let implicit_same = ctx.implicit
        && unit_same
        && this
            .base()
            .is_equivalent_to(crs.base(), Criterion::EquivalentExceptAxisOrder, aliases)
        && this.conversion().is_equivalent_on(
            Some(this.base().ellipsoid()),
            crs.conversion(),
            Some(crs.base().ellipsoid()),
            Criterion::Equivalent,
        );
    if (whole || implicit_same) && !unknown_mix {
        if crs.properties().name() == ctx.name {
            res.clear();
            res.push((crs, if ctx.id_mismatch { 70 } else { 100 }));
        } else {
            res.push((crs, if close_name { 90 } else { 70 }));
        }
    } else if this
        .base()
        .ellipsoid()
        .is_equivalent_to(crs.base().ellipsoid(), Criterion::Equivalent)
        && this.conversion().is_equivalent_on(
            Some(this.base().ellipsoid()),
            crs.conversion(),
            Some(crs.base().ellipsoid()),
            Criterion::Equivalent,
        )
    {
        if (ctx.implicit && unit_same)
            || this
                .coordinate_system()
                .is_equivalent_to(crs.coordinate_system(), Criterion::Equivalent)
        {
            if !ctx.datum_counts
                || this.base().single_datum().is_equivalent_to(
                    &crs.base().single_datum(),
                    Criterion::Equivalent,
                    None,
                )
            {
                res.push((crs, 70));
            } else {
                res.push((crs, 60));
            }
        } else {
            res.push((crs, 50));
        }
    } else {
        res.push((crs, 25));
    }
    res.last().map_or(0, |pair| pair.1)
}
