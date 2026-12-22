// Upstream: PROJ/src/iso19111/factory.cpp

//! Finding objects by name.
//!
//! Upstream builds the objects while it searches. The result depends only on
//! their name, class, and identifier, and the rows have all of these. So this
//! search gives identifiers, and the objects can be built afterwards.
//!
//! One difference is left: upstream gives a transformation another authority
//! if its grid has a new file name, which moves it in the list. This needs the
//! grids of Phase 2.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use projrs_core::catalog::AuthorityCode;
use projrs_core::metadata::{canonicalize_name, is_closely_equivalent_name, is_equivalent_name};

use crate::DatabaseError;
use crate::object_builder::ensemble_to_datum_name;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::{is_set, row_text, text};

use super::codes::TablePart;
use super::text::contains_ignoring_case;
use super::{NameLists, ObjectType, Search, id_at};

/// How to search for a name.
#[derive(Clone, Copy, Debug)]
pub struct NameQuery<'a> {
    /// The types to search, or all if empty.
    pub types: &'a [ObjectType],
    /// Whether the name can be only a part of the full name.
    pub approximate: bool,
    /// The largest number of results.
    pub limit: Option<usize>,
    /// Whether to look at aliases too.
    pub use_aliases: bool,
}

impl Default for NameQuery<'_> {
    fn default() -> Self {
        Self {
            types: &[],
            approximate: false,
            limit: None,
            use_aliases: true,
        }
    }
}

/// An object found by its name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NameMatch {
    /// The table of the object.
    pub table: TableId,
    /// The identifier.
    pub id: AuthorityCode,
    /// The name of the object. An ensemble found as a datum has its name from
    /// before it was an ensemble.
    pub name: String,
    /// The name that matched. This can be an alias.
    pub matched_name: String,
    /// Whether an ensemble counts as one, and not as a datum.
    pub is_ensemble: bool,
}

/// A name in the database, with the row of its object.
struct Candidate {
    table: TableId,
    object: Row,
    name: String,
    is_alias: bool,
    is_deprecated: bool,
}

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// Finds objects by name, shorter names first.
    ///
    /// Case never matters. If the name ends with ` (deprecated)`, only
    /// deprecated objects are found. Otherwise they are only found if there is
    /// no other object.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn objects_by_name(
        &self,
        name: &str,
        query: &NameQuery<'_>,
    ) -> Result<Vec<NameMatch>, DatabaseError> {
        let (plain, only_deprecated) = match name.strip_suffix(" (deprecated)") {
            Some(plain) => (plain, true),
            None => (name, false),
        };
        let canonical = canonicalize_name(plain);
        if canonical.len() <= 1 {
            return Ok(Vec::new());
        }
        let parts = searched_parts(query.types, name.starts_with("D_"));
        let is_similar = |found: &str| {
            contains_ignoring_case(found, plain)
                || contains_ignoring_case(&canonicalize_name(found), &canonical)
        };
        let mut matches = if query.types == [ObjectType::GeodeticDatum]
            && query.approximate
            && self.authority.is_empty()
        {
            let all = self.candidates(&parts, only_deprecated, query, |_| true)?;
            self.similar_datums(all, &canonical, query, is_similar)?
        } else if query.approximate {
            let found = self.candidates(&parts, only_deprecated, query, is_similar)?;
            self.select(found, name, query)?
        } else {
            let mut found = self.candidates(&parts, only_deprecated, query, |found| {
                found.eq_ignore_ascii_case(plain)
            })?;
            found.truncate(query.limit.unwrap_or(usize::MAX));
            self.select(found, name, query)?
        };
        matches.sort_by_cached_key(|found| {
            let id = &found.id;
            (
                found.name.len(),
                id.authority().to_owned(),
                id.code().to_owned(),
            )
        });
        Ok(matches)
    }

    /// The names that `is_wanted` accepts, best first.
    fn candidates(
        &self,
        parts: &[TablePart],
        only_deprecated: bool,
        query: &NameQuery<'_>,
        is_wanted: impl Fn(&str) -> bool,
    ) -> Result<Vec<Candidate>, DatabaseError> {
        let mut found = Vec::new();
        let mut add = |part: &TablePart, object: &Row, name: &str, is_alias: bool| {
            let is_deprecated = is_set(object.value(part.table.position("deprecated")));
            if self.allows(text(object.value(0)))
                && part.contains(object)
                && (is_deprecated || !only_deprecated)
            {
                found.push(Candidate {
                    table: part.table,
                    object: object.clone(),
                    name: name.to_owned(),
                    is_alias,
                    is_deprecated,
                });
            }
        };
        for part in parts {
            let list = NameLists::get(self.names, self.rows, part.table)?;
            for row in &list.objects {
                let name = text(row.value(2));
                if is_wanted(name) {
                    add(part, row, name, false);
                }
            }
            if query.use_aliases {
                for (name, row) in &list.aliases {
                    if is_wanted(name) {
                        add(part, row, name, true);
                    }
                }
            }
        }
        found.sort_by(Candidate::compare);
        // The same name can come from several sources or parts.
        found.dedup_by(|a, b| a.compare(b).is_eq());
        Ok(found)
    }

    /// Selects from candidates that are already in order.
    fn select(
        &self,
        found: Vec<Candidate>,
        name: &str,
        query: &NameQuery<'_>,
    ) -> Result<Vec<NameMatch>, DatabaseError> {
        let keep_ensembles =
            query.types.is_empty() || query.types.contains(&ObjectType::DatumEnsemble);
        let first_is_deprecated = found.first().is_some_and(|first| first.is_deprecated);
        let mut matches: Vec<NameMatch> = Vec::new();
        let mut classes = HashSet::new();
        let mut seen = HashSet::new();
        for candidate in &found {
            if !seen.insert(id_at(&candidate.object, 0)) {
                continue;
            }
            if candidate.is_deprecated && !first_is_deprecated {
                break;
            }
            let found = candidate.to_match(keep_ensembles);
            classes.insert(candidate.class(found.is_ensemble));
            matches.push(found);
            if Some(matches.len()) == query.limit {
                break;
            }
        }
        // With exact matches of only one class, the others do not count.
        if !query.approximate && classes.len() == 1 {
            let is_exact = |found: &str| is_closely_equivalent_name(found, name);
            if matches.iter().any(|found| is_exact(&found.name)) {
                matches.retain(|found| is_exact(&found.name));
            } else if matches.iter().any(|found| is_exact(&found.matched_name)) {
                matches.retain(|found| {
                    is_equivalent_name(&found.name, name)
                        || is_equivalent_name(&found.matched_name, name)
                });
            }
        }
        Ok(matches)
    }

    /// Selects geodetic datums for a name, which has its own rules in upstream.
    ///
    /// Datums with the same canonical name come first. Only if there are none,
    /// the name can be a part of the full name.
    ///
    /// Upstream keeps the rows of its first search of this kind. So there, the
    /// result for a name with ` (deprecated)` depends on earlier searches. Here it
    /// is always that of a first search.
    fn similar_datums(
        &self,
        all: Vec<Candidate>,
        canonical: &str,
        query: &NameQuery<'_>,
        is_similar: impl Fn(&str) -> bool,
    ) -> Result<Vec<NameMatch>, DatabaseError> {
        let mut by_name: BTreeMap<String, Vec<Candidate>> = BTreeMap::new();
        for candidate in all {
            let same_name = by_name
                .entry(canonicalize_name(&candidate.name))
                .or_default();
            // A deprecated datum counts only without a current one.
            let has_current = same_name.first().is_some_and(|first| !first.is_deprecated);
            if !(candidate.is_deprecated && has_current) {
                same_name.push(candidate);
            }
        }
        let found = match by_name.remove(canonical) {
            Some(same_name) => same_name,
            None => by_name
                .into_values()
                .flatten()
                .filter(|candidate| is_similar(&candidate.name))
                .collect(),
        };
        let mut seen = HashSet::new();
        Ok(found
            .iter()
            .filter(|candidate| seen.insert(id_at(&candidate.object, 0)))
            .take(query.limit.unwrap_or(usize::MAX))
            .map(|candidate| candidate.to_match(false))
            .collect())
    }
}

impl Candidate {
    /// The order of a name search: current objects, then official names, then
    /// short names.
    fn compare(&self, other: &Self) -> Ordering {
        let id = |column| {
            self.object
                .value(column)
                .compare(other.object.value(column))
        };
        self.is_deprecated
            .cmp(&other.is_deprecated)
            .then(self.is_alias.cmp(&other.is_alias))
            .then_with(|| self.name.chars().count().cmp(&other.name.chars().count()))
            .then_with(|| self.name.cmp(&other.name))
            .then_with(|| self.table.view_name().cmp(other.table.view_name()))
            .then_with(|| id(0))
            .then_with(|| id(1))
    }

    fn has(&self, column: &str) -> bool {
        let position = self.table.position(column);
        *self.object.value(position) != Value::Null
    }

    fn to_match(&self, keep_ensembles: bool) -> NameMatch {
        let name = text(self.object.value(2));
        let is_ensemble = self.has("ensemble_accuracy");
        let name = if is_ensemble && !keep_ensembles {
            ensemble_to_datum_name(name).unwrap_or(name)
        } else {
            name
        };
        NameMatch {
            table: self.table,
            id: id_at(&self.object, 0),
            name: name.to_owned(),
            matched_name: self.name.clone(),
            is_ensemble: is_ensemble && keep_ensembles,
        }
    }

    /// The name of the class that upstream has for the object.
    fn class(&self, is_ensemble: bool) -> &'static str {
        let value = |column: &str| row_text(self.object.value(self.table.position(column)));
        match self.table {
            _ if is_ensemble => "ensemble",
            TableId::GeodeticDatum if self.has("frame_reference_epoch") => "dynamic geodetic",
            TableId::VerticalDatum if self.has("frame_reference_epoch") => "dynamic vertical",
            TableId::GeodeticCrs if value("type").starts_with("geographic") => "geographic",
            TableId::GridTransformation if value("method_name").starts_with("Point motion") => {
                "point motion"
            }
            TableId::GridTransformation | TableId::HelmertTransformationTable => "transformation",
            TableId::OtherTransformation => {
                let (authority, code) = (value("method_auth_name"), value("method_code"));
                match (authority.as_str(), code.as_str()) {
                    ("PROJ", "PROJString") => "PROJ string",
                    // Changes of axis order, unit, or direction.
                    ("EPSG", "9843" | "9844" | "1069" | "1104" | "1068") => "conversion",
                    _ => "transformation",
                }
            }
            table => table.view_name(),
        }
    }
}

/// The tables to search.
///
/// Names of ESRI that start with `D_` are for geodetic datums, so these do not
/// find a vertical one, unless its type is asked for.
fn searched_parts(types: &[ObjectType], is_esri_datum: bool) -> Vec<TablePart> {
    use ObjectType::{CoordinateOperation, Crs, Datum, Ellipsoid, PrimeMeridian};
    let is_hidden = |table, with_engineering| {
        is_esri_datum
            && (table == TableId::VerticalDatum
                || with_engineering && table == TableId::EngineeringDatum)
    };
    if types.is_empty() {
        let all = [PrimeMeridian, Ellipsoid, Datum, Crs, CoordinateOperation];
        let parts = all.into_iter().flat_map(ObjectType::parts);
        return parts.filter(|part| !is_hidden(part.table, false)).collect();
    }
    let mut parts = Vec::new();
    for &kind in types {
        let is_datum = kind == Datum;
        parts.extend(
            kind.parts()
                .into_iter()
                .filter(|part| !(is_datum && is_hidden(part.table, true))),
        );
    }
    parts
}
