// Upstream: PROJ/src/iso19111/factory.cpp

//! The pairs of operations over a datum.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, Catalog, CatalogError, OperationPair, OperationQuery};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{Crs, DatumRef};
use projrs_core::metadata::{GeographicBoundingBox, Identifier};

use super::planning::{boxes, id_at, invert, key};
use super::planning_joins::{has_needless_pivot, publication_date};
use super::{ObjectCatalog, source};
use crate::row::{RowSource, TableId};
use crate::values::text;

/// A row of the datum based search: an operation with a CRS on the datum of an
/// end.
struct Half {
    id: AuthorityCode,
    table: &'static str,
    /// Whether the operation must be inverted to be used.
    inverted: bool,
    area: GeographicBoundingBox,
}

impl<R: RowSource + Send + Sync> ObjectCatalog<R> {
    /// The geodetic CRSs on the datum of a CRS, or the CRS itself.
    fn crs_on_same_datum(
        &self,
        crs: &Crs,
        id: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        let datum_id = crs.geodetic_crs().and_then(|crs| {
            let properties = match crs.datum() {
                DatumRef::Datum(datum) => datum.properties(),
                DatumRef::Ensemble(ensemble) => ensemble.properties(),
            };
            let first: Option<&Identifier> = properties.identifiers().first();
            first.map(|id| AuthorityCode::new(id.code_space().unwrap_or(""), id.code()))
        });
        let mut ids = Vec::new();
        if let Some(datum) = datum_id {
            ids = self
                .search("")
                .geodetic_ids_from_datum(&datum, "")
                .map_err(source)?;
        }
        if ids.is_empty() {
            ids.push(id.clone());
        }
        Ok(ids)
    }

    /// The operations between a CRS of `list` and a CRS on another datum,
    /// under the key of that datum.
    fn halves(
        &self,
        list: &[AuthorityCode],
        ends_at_list: bool,
        query: &OperationQuery,
        authorities: &[String],
        excluded_names: &[&str],
        halves: &mut BTreeMap<String, Vec<Half>>,
    ) -> Result<(), CatalogError> {
        let operations = self.operation_list()?;
        let wanted: HashSet<&AuthorityCode> = list.iter().collect();
        for entry in &operations.entries {
            let (near, far) = if ends_at_list {
                (&entry.target, &entry.source)
            } else {
                (&entry.source, &entry.target)
            };
            if entry.deprecated
                || !wanted.contains(near)
                || !(authorities.is_empty()
                    || authorities.iter().any(|name| name == entry.id.authority()))
                || !(query.authority.is_empty() || entry.id.authority() == query.authority)
            {
                continue;
            }
            let table = TableId::GeodeticCrs;
            let Some(row) = self.rows.row(table, &key(far)).map_err(source)? else {
                continue;
            };
            if excluded_names.contains(&text(row.value(table.position("name")))) {
                continue;
            }
            let datum = id_at(&row, table.position("datum_auth_name"));
            for area in self.areas(entry.table, &entry.id)? {
                let Some(area) = area else {
                    continue;
                };
                halves.entry(datum.to_string()).or_default().push(Half {
                    id: entry.id.clone(),
                    table: entry.table,
                    inverted: false,
                    area,
                });
            }
        }
        Ok(())
    }

    pub(super) fn over_datums(
        &self,
        from: &AuthorityCode,
        to: &AuthorityCode,
        query: &OperationQuery,
        authorities: &[String],
        any_extent: bool,
    ) -> Result<Vec<OperationPair>, CatalogError> {
        if from == to {
            return Ok(Vec::new());
        }
        let source_crs = self.crs(from)?;
        let target_crs = self.crs(to)?;
        if source_crs.geodetic_crs().is_none() || target_crs.geodetic_crs().is_none() {
            return Ok(Vec::new());
        }
        let is_nad83_csrs = source_crs.properties().name().starts_with("NAD83(CSRS)")
            && target_crs.properties().name().starts_with("NAD83(CSRS)");
        let excluded: &[&str] = if is_nad83_csrs {
            &["NAD83", "WGS 84"]
        } else {
            &[]
        };
        let source_list = self.crs_on_same_datum(&source_crs, from)?;
        let target_list = self.crs_on_same_datum(&target_crs, to)?;

        // The parts of upstream's `UNION ALL`, in its order.
        let mut of_source = BTreeMap::new();
        let mut of_target = BTreeMap::new();
        for ends_at_list in [true, false] {
            for (list, is_source) in [(&source_list, true), (&target_list, false)] {
                let mut found = BTreeMap::new();
                self.halves(list, ends_at_list, query, authorities, excluded, &mut found)?;
                let all = if is_source {
                    &mut of_source
                } else {
                    &mut of_target
                };
                for (datum, halves) in found {
                    let halves = halves.into_iter().map(|half| Half {
                        // The first step must start at the source, the second
                        // one must end at the target.
                        inverted: ends_at_list == is_source,
                        ..half
                    });
                    all.entry(datum).or_insert_with(Vec::new).extend(halves);
                }
            }
        }

        let extents = boxes(&query.extents);
        let mut built: HashMap<(&str, AuthorityCode), Option<CoordinateOperation>> = HashMap::new();
        let mut candidates = Vec::new();
        let mut seen = HashSet::new();
        for (datum, firsts) in &of_source {
            let Some(seconds) = of_target.get(datum) else {
                continue;
            };
            for first in firsts {
                if !extents.iter().all(|extent| extent.intersects(&first.area)) {
                    continue;
                }
                for second in seconds {
                    if !any_extent && !first.area.intersects(&second.area) {
                        continue;
                    }
                    if !extents.iter().all(|extent| extent.intersects(&second.area)) {
                        continue;
                    }
                    let mut usable = true;
                    for half in [first, second] {
                        let at = (half.table, half.id.clone());
                        if !built.contains_key(&at) {
                            let operation = self.operation_of(&half.id, query)?;
                            let kept =
                                (!has_needless_pivot(&operation, [from, to])).then_some(operation);
                            built.insert(at.clone(), kept);
                        }
                        if built.get(&at).is_none_or(Option::is_none) {
                            usable = false;
                            break;
                        }
                    }
                    let pair = (
                        (first.table, first.id.clone(), first.inverted),
                        (second.table, second.id.clone(), second.inverted),
                    );
                    if usable && seen.insert(pair.clone()) {
                        candidates.push(pair);
                    }
                }
            }
        }

        // Operations that another candidate replaces.
        let mut superseded = HashSet::new();
        if query.discard_superseded {
            let all: HashSet<&AuthorityCode> =
                candidates.iter().flat_map(|(a, b)| [&a.1, &b.1]).collect();
            for (a, b) in &candidates {
                for (table, id, _) in [a, b] {
                    if self.replacing(table, id)?.iter().any(|by| all.contains(by)) {
                        superseded.insert((*table, id.clone()));
                    }
                }
            }
        }

        let dates = [publication_date(&source_crs), publication_date(&target_crs)];
        let oldest = dates.into_iter().flatten().min();
        const CUT_OFF: &str = "1900-01-01";
        let is_too_old = |crs: Option<&Arc<Crs>>| {
            oldest.is_some_and(|oldest| oldest > CUT_OFF)
                && crs
                    .and_then(|crs| publication_date(crs))
                    .is_some_and(|date| date < CUT_OFF)
        };

        let mut pairs = Vec::new();
        for (first, second) in &candidates {
            let mut steps = Vec::with_capacity(2);
            for (table, id, inverted) in [first, second] {
                if superseded.contains(&(*table, id.clone())) {
                    break;
                }
                let Some(Some(operation)) = built.get(&(*table, id.clone())) else {
                    break;
                };
                steps.push(if *inverted {
                    invert(operation)?
                } else {
                    operation.clone()
                });
            }
            let Ok([first, second]) = <[CoordinateOperation; 2]>::try_from(steps) else {
                continue;
            };
            if [&first, &second]
                .into_iter()
                .any(|step| is_too_old(step.source_crs()) || is_too_old(step.target_crs()))
            {
                continue;
            }
            pairs.push((first, second));
        }
        Ok(pairs)
    }
}
