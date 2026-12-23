// Upstream: PROJ/src/iso19111/factory.cpp

//! The searches that the operation planner makes.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use projrs_core::catalog::{
    AuthorityCode, CatalogError, GridFacts, Intermediates, NameCatalog, NameSearch, NameType,
    OperationCatalog, OperationPair, OperationQuery,
};
use projrs_core::conversion::{ConversionOperation, CoordinateOperation};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::metadata::{Extent, GeographicBoundingBox};
use projrs_core::object::Criterion;

use super::{ObjectCatalog, source};
use crate::row::{IndexId, Row, RowSource, TableId, Value};
use crate::search::pseudo_area;
use crate::values::{code_value, is_set, number, row_text, text};

/// The tables of the SQL view `coordinate_operation_view`, in its order, with
/// the names that other tables use for them.
const VIEW: [(TableId, &str); 4] = [
    (TableId::GridTransformation, "grid_transformation"),
    (
        TableId::HelmertTransformationTable,
        "helmert_transformation",
    ),
    (TableId::OtherTransformation, "other_transformation"),
    (TableId::ConcatenatedOperation, "concatenated_operation"),
];

/// A row of `coordinate_operation_view`.
#[derive(Debug)]
pub(super) struct Entry {
    pub(super) table: &'static str,
    pub(super) id: AuthorityCode,
    pub(super) source: AuthorityCode,
    pub(super) target: AuthorityCode,
    pub(super) accuracy: Option<f64>,
    pub(super) deprecated: bool,
}

/// All rows of the view, and where to find those of a CRS.
#[derive(Debug, Default)]
pub(super) struct OperationList {
    pub(super) entries: Vec<Entry>,
    by_source: HashMap<AuthorityCode, Vec<usize>>,
    by_target: HashMap<AuthorityCode, Vec<usize>>,
}

impl OperationList {
    fn read<R: RowSource + ?Sized>(rows: &R) -> Result<Self, CatalogError> {
        let mut list = Self::default();
        for (table, name) in VIEW {
            let at = |column: &str| table.position(column);
            let (source_at, target_at) = (at("source_crs_auth_name"), at("target_crs_auth_name"));
            let (accuracy_at, deprecated_at) = (at("accuracy"), at("deprecated"));
            for row in rows.scan(table).map_err(source)? {
                let entry = Entry {
                    table: name,
                    id: id_at(&row, 0),
                    source: id_at(&row, source_at),
                    target: id_at(&row, target_at),
                    accuracy: number(row.value(accuracy_at)),
                    deprecated: is_set(row.value(deprecated_at)),
                };
                let index = list.entries.len();
                list.by_source
                    .entry(entry.source.clone())
                    .or_default()
                    .push(index);
                list.by_target
                    .entry(entry.target.clone())
                    .or_default()
                    .push(index);
                list.entries.push(entry);
            }
        }
        Ok(list)
    }

    /// The rows with this source CRS, in the order of the view.
    pub(super) fn from(&self, crs: &AuthorityCode) -> impl Iterator<Item = &Entry> {
        self.of(&self.by_source, crs)
    }

    /// The rows with this target CRS, in the order of the view.
    pub(super) fn to(&self, crs: &AuthorityCode) -> impl Iterator<Item = &Entry> {
        self.of(&self.by_target, crs)
    }

    fn of<'a>(
        &'a self,
        index: &'a HashMap<AuthorityCode, Vec<usize>>,
        crs: &AuthorityCode,
    ) -> impl Iterator<Item = &'a Entry> {
        index
            .get(crs)
            .into_iter()
            .flatten()
            .filter_map(|&at| self.entries.get(at))
    }
}

pub(super) fn id_at(row: &Row, column: usize) -> AuthorityCode {
    AuthorityCode::new(text(row.value(column)), row_text(row.value(column + 1)))
}

/// An area of use. `None` if the extent has no bounds.
pub(super) type Area = Option<GeographicBoundingBox>;

/// Upstream's `intersects_bbox` and the same test on the extents of a query.
pub(super) fn meets(area: &Area, extents: &[GeographicBoundingBox]) -> bool {
    area.as_ref()
        .is_none_or(|area| extents.iter().all(|extent| area.intersects(extent)))
}

/// The single boxes of extents that are not the whole world.
pub(super) fn boxes(extents: &[Extent]) -> Vec<GeographicBoundingBox> {
    extents
        .iter()
        .filter_map(|extent| match extent.geographic_elements() {
            [only] => Some(only.clone()),
            _ => None,
        })
        .filter(|area| {
            (area.south(), area.west(), area.north(), area.east()) != (-90.0, -180.0, 90.0, 180.0)
        })
        .collect()
}

pub(super) fn key(id: &AuthorityCode) -> [Value; 2] {
    [Value::text(id.authority()), code_value(id.code())]
}

impl<R: RowSource> ObjectCatalog<R> {
    /// The point motions of the CRSs on the datum of a geodetic CRS, in the
    /// order of the view over operations. An empty authority means all.
    ///
    /// Upstream: `getPointMotionOperationsFor`.
    pub(super) fn point_motion_list(
        &self,
        crs: &GeodeticCrs,
        authority: &str,
        use_proj_grid_names: bool,
    ) -> Result<Vec<CoordinateOperation>, CatalogError> {
        let mut ids = Vec::new();
        for datum in self.known_ids_of_datum(&crs.single_datum(), authority)? {
            ids.extend(self.crs_ids_on_datum(authority, &datum)?);
        }
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let candidates: HashSet<&AuthorityCode> = ids.iter().collect();
        let list = self.operation_list()?;
        let mut motions = Vec::new();
        for entry in &list.entries {
            if entry.deprecated
                || entry.source != entry.target
                || !candidates.contains(&entry.source)
                || !(authority.is_empty() || entry.id.authority() == authority)
            {
                continue;
            }
            let operation = self.coordinate_operation(
                entry.id.authority(),
                entry.id.code(),
                use_proj_grid_names,
            )?;
            if matches!(operation, CoordinateOperation::PointMotion(_)) {
                motions.push(operation);
            }
        }
        Ok(motions)
    }

    /// The identifiers of a datum. Without any, those of the only datum in the
    /// catalog with the same name, if it is equivalent.
    fn known_ids_of_datum(
        &self,
        datum: &GeodeticDatum,
        authority: &str,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        let properties = datum.properties();
        if !properties.identifiers().is_empty() {
            return Ok(properties
                .identifiers()
                .iter()
                .filter_map(|id| Some(AuthorityCode::new(id.code_space()?, id.code())))
                .filter(|id| !id.authority().is_empty())
                .collect());
        }
        let name = properties.name();
        if matches!(name, "unknown" | "unnamed") {
            return Ok(Vec::new());
        }
        let search = NameSearch {
            name,
            types: &[NameType::GeodeticDatum],
            is_approximate: false,
            limit: Some(2),
        };
        let hits = self.find_by_name(authority, &search)?;
        let [hit] = hits.as_slice() else {
            return Ok(Vec::new());
        };
        let known = match self.geodetic_datum(hit.id.authority(), hit.id.code()) {
            Ok(known) => known,
            Err(problem @ CatalogError::Source(_)) => return Err(problem),
            Err(_) => return Ok(Vec::new()),
        };
        Ok(
            if datum.is_equivalent_to(&known, Criterion::Equivalent, Some(self)) {
                vec![hit.id.clone()]
            } else {
                Vec::new()
            },
        )
    }

    /// Whether the CRS has a point motion operation.
    ///
    /// Upstream: `proj_crs_has_point_motion_operation`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    pub fn has_point_motion(&self, crs: &Crs) -> Result<bool, CatalogError> {
        let Some(geodetic) = crs.geodetic_crs() else {
            return Ok(false);
        };
        Ok(!self.point_motion_list(geodetic, "", false)?.is_empty())
    }

    pub(super) fn operation_list(&self) -> Result<&OperationList, CatalogError> {
        if let Some(list) = self.operations.get() {
            return Ok(list);
        }
        let list = OperationList::read(&*self.rows)?;
        Ok(self.operations.get_or_init(|| list))
    }

    /// The areas of use of an object: one for each usage with a known extent.
    pub(super) fn areas(&self, table: &str, id: &AuthorityCode) -> Result<Vec<Area>, CatalogError> {
        let [authority, code] = key(id);
        let usages = self
            .rows
            .rows_by(
                IndexId::UsageByObject,
                &[Value::text(table), authority, code],
            )
            .map_err(source)?;
        let mut areas = Vec::new();
        for usage in &usages {
            let extent = self
                .rows
                .row(TableId::Extent, &key(&id_at(usage, 5)))
                .map_err(source)?;
            if let Some(extent) = extent {
                let bound = |column| number(extent.value(TableId::Extent.position(column)));
                let area = match (
                    bound("west_lon"),
                    bound("south_lat"),
                    bound("east_lon"),
                    bound("north_lat"),
                ) {
                    (Some(west), Some(south), Some(east), Some(north)) => {
                        GeographicBoundingBox::new(west, south, east, north).ok()
                    }
                    _ => None,
                };
                areas.push(area);
            }
        }
        Ok(areas)
    }

    /// The operations that replace an operation of the same table and CRSs.
    pub(super) fn replacing(
        &self,
        table: &str,
        id: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        let [authority, code] = key(id);
        let rows = self
            .rows
            .rows_by(
                IndexId::SupersessionByObject,
                &[Value::text(table), authority, code],
            )
            .map_err(source)?;
        Ok(rows
            .iter()
            .filter(|row| text(row.value(3)) == table && is_set(row.value(7)))
            .map(|row| id_at(row, 4))
            .collect())
    }

    /// Whether a replacement is a grid transformation whose grid PROJ does
    /// not know.
    fn needs_unknown_grid(&self, id: &AuthorityCode) -> Result<bool, CatalogError> {
        let table = TableId::GridTransformation;
        let Some(row) = self.rows.row(table, &key(id)).map_err(source)? else {
            return Ok(false);
        };
        let name = row.value(table.position("grid_name")).clone();
        let known = self
            .rows
            .row(TableId::GridAlternatives, &[name])
            .map_err(source)?;
        Ok(known.is_none())
    }

    pub(super) fn operation_of(
        &self,
        id: &AuthorityCode,
        query: &OperationQuery,
    ) -> Result<CoordinateOperation, CatalogError> {
        self.coordinate_operation(id.authority(), id.code(), query.use_proj_grid_names)
    }

    /// The conversion of a projected CRS, if `source` is its base.
    fn deriving_conversion(
        &self,
        source_id: Option<&AuthorityCode>,
        target: &AuthorityCode,
        authority: &str,
    ) -> Option<CoordinateOperation> {
        // Upstream ignores a target that it cannot build.
        let Ok(crs) = self.projected_crs(target.authority(), target.code()) else {
            return None;
        };
        let base = crs.base();
        if let Some(wanted) = source_id {
            let id = base.properties().identifiers().first()?;
            if id.code_space() != Some(wanted.authority()) || id.code() != wanted.code() {
                return None;
            }
        }
        let conversion = crs.conversion();
        if !authority.is_empty() {
            let id = conversion.properties().identifiers().first()?;
            if id.code_space() != Some(authority) {
                return None;
            }
        }
        let operation = ConversionOperation::new((**conversion).clone()).with_crs(
            Arc::new(Crs::Geodetic((**base).clone())),
            Arc::new(Crs::Projected((*crs).clone())),
        );
        Some(CoordinateOperation::Conversion(operation))
    }

    fn direct(
        &self,
        source_id: Option<&AuthorityCode>,
        target: &AuthorityCode,
        query: &OperationQuery,
    ) -> Result<Vec<CoordinateOperation>, CatalogError> {
        if let Some(conversion) = self.deriving_conversion(source_id, target, &query.authority) {
            return Ok(vec![conversion]);
        }
        let list = self.operation_list()?;
        let allowed = |entry: &&Entry| {
            !entry.deprecated
                && (query.authority.is_empty() || entry.id.authority() == query.authority)
        };
        let found: Vec<&Entry> = match source_id {
            Some(from) => list
                .entries
                .iter()
                .filter(|entry| {
                    (&entry.source == from && &entry.target == target)
                        || (&entry.source == target && &entry.target == from)
                })
                .filter(allowed)
                .collect(),
            None => list
                .entries
                .iter()
                .filter(|entry| &entry.source == target || &entry.target == target)
                .filter(allowed)
                .collect(),
        };
        // One candidate for each usage, and for each replacement.
        let mut candidates: Vec<(Option<f64>, &Entry, Area, Option<AuthorityCode>)> = Vec::new();
        for entry in &found {
            let replacements = if query.discard_superseded {
                self.replacing(entry.table, &entry.id)?
            } else {
                Vec::new()
            };
            for area in self.areas(entry.table, &entry.id)? {
                let size = area
                    .as_ref()
                    .map(|a| pseudo_area(a.south(), a.west(), a.north(), a.east()));
                if replacements.is_empty() {
                    candidates.push((size, entry, area, None));
                } else {
                    for replacement in &replacements {
                        candidates.push((size, entry, area.clone(), Some(replacement.clone())));
                    }
                }
            }
        }
        // Larger areas first, unknown ones last, then better accuracy.
        candidates.sort_by(|a, b| {
            let area = match (a.0, b.0) {
                (Some(x), Some(y)) => y.total_cmp(&x),
                (x, y) => y.is_some().cmp(&x.is_some()),
            };
            area.then_with(|| by_accuracy(a.1.accuracy, b.1.accuracy))
        });
        let ids: HashSet<&AuthorityCode> = candidates.iter().map(|c| &c.1.id).collect();
        let mut kept = Vec::new();
        for (_, entry, area, replacement) in &candidates {
            if let Some(replacement) = replacement
                && ids.contains(replacement)
                && !self.needs_unknown_grid(replacement)?
            {
                continue;
            }
            let extents: Vec<GeographicBoundingBox> = query
                .extents
                .iter()
                .filter_map(|extent| match extent.geographic_elements() {
                    [only] => Some(only.clone()),
                    _ => None,
                })
                .collect();
            kept.push((*entry, meets(area, &extents)));
        }
        let only_intersecting = source_id.is_none() || kept.iter().any(|(_, meets)| *meets);
        let mut operations = Vec::new();
        for (entry, meets) in kept {
            if only_intersecting && !meets {
                continue;
            }
            let operation = self.operation_of(&entry.id, query)?;
            let is_reversed = match source_id {
                Some(from) => &entry.source != from,
                None => &entry.target != target,
            };
            operations.push(if is_reversed {
                invert(&operation)?
            } else {
                operation
            });
        }
        Ok(operations)
    }
}

pub(super) fn invert(operation: &CoordinateOperation) -> Result<CoordinateOperation, CatalogError> {
    operation
        .inverse()
        .map_err(|error| CatalogError::Source(Box::new(error)))
}

/// Upstream orders operations without accuracy last.
pub(super) fn by_accuracy(a: Option<f64>, b: Option<f64>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (x, y) => y.is_some().cmp(&x.is_some()),
    }
}

impl<R: RowSource + Send + Sync> OperationCatalog for ObjectCatalog<R> {
    fn allowed_authorities(
        &self,
        source_authority: &str,
        target: &str,
    ) -> Result<Vec<String>, CatalogError> {
        let pairs = [
            (source_authority, target),
            (source_authority, "any"),
            ("any", target),
            ("any", "any"),
        ];
        for (from, to) in pairs {
            let row = self
                .rows
                .row(
                    TableId::AuthorityToAuthorityPreference,
                    &[Value::text(from), Value::text(to)],
                )
                .map_err(source)?;
            if let Some(row) = row {
                return Ok(text(row.value(2)).split(',').map(str::to_owned).collect());
            }
        }
        Ok(Vec::new())
    }

    fn operations(
        &self,
        source_id: Option<&AuthorityCode>,
        target: &AuthorityCode,
        query: &OperationQuery,
    ) -> Result<Vec<CoordinateOperation>, CatalogError> {
        self.direct(source_id, target, query)
    }

    fn operations_with_intermediates(
        &self,
        source_id: &AuthorityCode,
        target: &AuthorityCode,
        query: &OperationQuery,
        authorities: &[String],
        intermediates: Intermediates<'_>,
        any_extent: bool,
    ) -> Result<Vec<OperationPair>, CatalogError> {
        self.joined(
            source_id,
            target,
            query,
            authorities,
            intermediates,
            any_extent,
        )
    }

    fn operations_over_datums(
        &self,
        source_id: &AuthorityCode,
        target: &AuthorityCode,
        query: &OperationQuery,
        authorities: &[String],
        any_extent: bool,
    ) -> Result<Vec<OperationPair>, CatalogError> {
        self.over_datums(source_id, target, query, authorities, any_extent)
    }

    fn geodetic_ids_on_datum(
        &self,
        authority: &str,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        let mut ids = self.crs_ids_on_datum(authority, datum)?;
        ids.sort_by(|a, b| {
            a.authority()
                .cmp(b.authority())
                .then_with(|| code_value(a.code()).compare(&code_value(b.code())))
        });
        Ok(ids)
    }

    fn vertical_ids_on_datum(
        &self,
        authority: &str,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.search(authority)
            .vertical_ids_from_datum(datum)
            .map_err(source)
    }

    fn transformations_for_geoid(
        &self,
        model: &str,
        use_proj_grid_names: bool,
    ) -> Result<Vec<CoordinateOperation>, CatalogError> {
        let mut operations = Vec::new();
        for row in self.rows.scan(TableId::GeoidModel).map_err(source)? {
            if text(row.value(0)) == model {
                let id = id_at(&row, 1);
                operations.push(self.coordinate_operation(
                    id.authority(),
                    id.code(),
                    use_proj_grid_names,
                )?);
            }
        }
        Ok(operations)
    }

    fn transformations_for_grid(
        &self,
        name: &str,
    ) -> Result<Vec<CoordinateOperation>, CatalogError> {
        let alternatives = self
            .rows
            .rows_by(IndexId::GridByProjName, &[Value::text(name)])
            .map_err(source)?;
        let mut names: HashSet<&str> = alternatives.iter().map(|row| text(row.value(0))).collect();
        names.insert(name);
        let position = TableId::GridTransformation.position("grid_name");
        let mut operations = Vec::new();
        for row in self
            .rows
            .scan(TableId::GridTransformation)
            .map_err(source)?
        {
            if names.contains(text(row.value(position))) {
                let id = id_at(&row, 0);
                operations.push(self.coordinate_operation(id.authority(), id.code(), true)?);
            }
        }
        Ok(operations)
    }

    fn point_motions_for(
        &self,
        crs: &GeodeticCrs,
        authority: &str,
        use_proj_grid_names: bool,
    ) -> Result<Vec<CoordinateOperation>, CatalogError> {
        self.point_motion_list(crs, authority, use_proj_grid_names)
    }

    fn grid_facts(&self, name: &str) -> Result<Option<GridFacts>, CatalogError> {
        let found = self.search("").grid(name, &|_| None).map_err(source)?;
        Ok(found.map(|grid| GridFacts {
            package_name: grid.package_name,
            url: grid.url,
            open_license: grid.open_license,
        }))
    }
}
