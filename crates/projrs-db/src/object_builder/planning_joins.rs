// Upstream: PROJ/src/iso19111/factory.cpp

//! The searches for two operations that are used one after the other.

use std::collections::{HashMap, HashSet, hash_map};
use std::sync::Arc;

use projrs_core::catalog::{
    AuthorityCode, Catalog, CatalogError, Intermediates, OperationPair, OperationQuery,
};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::Crs;
use projrs_core::metadata::GeographicBoundingBox;

use super::planning::{Area, Entry, OperationList, boxes, by_accuracy, id_at, invert, key, meets};
use super::{ObjectCatalog, source};
use crate::row::{RowSource, TableId};
use crate::values::{is_set, row_text, text};

/// How the two operations of a pair are joined.
#[derive(Clone, Copy)]
struct Join {
    /// Whether the first operation is used forwards, so that it starts at the
    /// source. Otherwise it ends there.
    first_forward: bool,
    /// The same for the second operation and the target.
    second_forward: bool,
}

/// The four ways, in upstream's order.
const JOINS: [Join; 4] = [
    Join {
        first_forward: true,
        second_forward: true,
    },
    Join {
        first_forward: true,
        second_forward: false,
    },
    Join {
        first_forward: false,
        second_forward: true,
    },
    Join {
        first_forward: false,
        second_forward: false,
    },
];

/// What limits the pairs.
struct Limits<'a> {
    query: &'a OperationQuery,
    authorities: &'a [String],
    intermediates: &'a [AuthorityCode],
    geographic_only: bool,
    /// The older publication date of the two datums.
    oldest_date: Option<String>,
    extents: Vec<GeographicBoundingBox>,
    any_extent: bool,
}

/// The publication date of the datum of a CRS.
pub(super) fn publication_date(crs: &Crs) -> Option<&str> {
    let datum = crs.geodetic_crs()?.datum().as_datum()?;
    Some(datum.publication_date()?.as_str())
}

/// Whether the steps of an operation go through one of the ends.
pub(super) fn has_needless_pivot(
    operation: &CoordinateOperation,
    ends: [&AuthorityCode; 2],
) -> bool {
    let CoordinateOperation::Concatenated(chain) = operation else {
        return false;
    };
    let steps = chain.operations();
    let count = steps.len().saturating_sub(1);
    steps.iter().take(count).any(|step| {
        step.target_crs().is_some_and(|crs| {
            let [id] = crs.properties().identifiers() else {
                return false;
            };
            ends.iter()
                .any(|end| id.code_space() == Some(end.authority()) && id.code() == end.code())
        })
    })
}

/// The number that follows a prefix of a name, as C's `atoi` reads it.
fn year_after(name: &str, prefix: &str) -> i32 {
    let digits: String = name
        .get(prefix.len()..)
        .unwrap_or("")
        .chars()
        .skip_while(|c| c.is_ascii_whitespace())
        .take_while(char::is_ascii_digit)
        .collect();
    let year = digits.parse().unwrap_or(0);
    if (80..=99).contains(&year) {
        year + 1900
    } else {
        year
    }
}

/// Upstream's `checkPivot`: some CRSs make no sense in the middle.
fn is_useful_pivot(source_name: &str, target_name: &str, middle: Option<&Arc<Crs>>) -> bool {
    let Some(middle) = middle else {
        return true;
    };
    let name = middle.properties().name();
    if source_name.starts_with("ETRF")
        && target_name.starts_with("ETRF")
        && name.starts_with("ITRF")
    {
        let from = year_after(source_name, "ETRF");
        let to = year_after(target_name, "ETRF");
        let between = year_after(name, "ITRF");
        if from > 0 && to > 0 && between > 0 && (between < from.min(to) || between > from.max(to)) {
            return false;
        }
    }
    !(source_name.starts_with("NAD83(CSRS)")
        && target_name.starts_with("NAD83(CSRS)")
        && (name == "NAD83" || name == "WGS 84"))
}

fn ids_of(entries: &[(&Entry, &Entry)], second: bool) -> HashSet<AuthorityCode> {
    entries
        .iter()
        .map(|pair| if second { pair.1 } else { pair.0 })
        .map(|entry| entry.id.clone())
        .collect()
}

impl<R: RowSource + Send + Sync> ObjectCatalog<R> {
    /// The datum of a geographic CRS row, if it is a datum and no ensemble.
    fn datum_date(&self, crs: &AuthorityCode) -> Result<Option<String>, CatalogError> {
        let table = TableId::GeodeticCrs;
        let Some(row) = self.rows.row(table, &key(crs)).map_err(source)? else {
            return Ok(None);
        };
        if !text(row.value(table.position("type"))).starts_with("geographic") {
            return Ok(None);
        }
        let datum = id_at(&row, table.position("datum_auth_name"));
        let table = TableId::GeodeticDatum;
        let Some(row) = self.rows.row(table, &key(&datum)).map_err(source)? else {
            return Ok(None);
        };
        if is_set(row.value(table.position("ensemble_accuracy"))) {
            return Ok(None);
        }
        let date = row_text(row.value(table.position("publication_date")));
        Ok((!date.is_empty()).then_some(date))
    }

    /// Whether a CRS is geographic, on a datum that is not older than `date`.
    fn is_usable_geographic(
        &self,
        crs: &AuthorityCode,
        date: Option<&str>,
    ) -> Result<bool, CatalogError> {
        let table = TableId::GeodeticCrs;
        let Some(row) = self.rows.row(table, &key(crs)).map_err(source)? else {
            return Ok(false);
        };
        let kind = text(row.value(table.position("type")));
        if kind != "geographic 2D" && kind != "geographic 3D" {
            return Ok(false);
        }
        let Some(date) = date else {
            return Ok(true);
        };
        let datum = id_at(&row, table.position("datum_auth_name"));
        let table = TableId::GeodeticDatum;
        let Some(row) = self.rows.row(table, &key(&datum)).map_err(source)? else {
            return Ok(false);
        };
        let published = row_text(row.value(table.position("publication_date")));
        Ok(published.is_empty() || published.as_str() >= date)
    }

    /// Whether two operations have areas of use that fit the limits.
    fn areas_fit(&self, first: &[Area], second: &[Area], limits: &Limits<'_>) -> bool {
        first.iter().any(|a| {
            second.iter().any(|b| {
                let meet_each_other =
                    limits.any_extent || matches!((a, b), (Some(a), Some(b)) if a.intersects(b));
                meet_each_other && meets(a, &limits.extents) && meets(b, &limits.extents)
            })
        })
    }

    /// The rows of one of the four joins, in the order of the query.
    fn join_rows<'a>(
        &self,
        list: &'a OperationList,
        join: Join,
        ends: [&AuthorityCode; 2],
        limits: &Limits<'_>,
    ) -> Result<Vec<(&'a Entry, &'a Entry)>, CatalogError> {
        let [from, to] = ends;
        let allowed = |entry: &Entry| {
            !entry.deprecated
                && (limits.authorities.is_empty()
                    || limits
                        .authorities
                        .iter()
                        .any(|name| name == entry.id.authority()))
                && (limits.query.authority.is_empty()
                    || entry.id.authority() == limits.query.authority)
        };
        let firsts: Vec<&Entry> = if join.first_forward {
            list.from(from).filter(|entry| allowed(entry)).collect()
        } else {
            list.to(from).filter(|entry| allowed(entry)).collect()
        };
        let mut usable: HashMap<&AuthorityCode, bool> = HashMap::new();
        let mut areas: HashMap<(&str, &AuthorityCode), Vec<Area>> = HashMap::new();
        let mut rows = Vec::new();
        for first in firsts {
            let middle = if join.first_forward {
                &first.target
            } else {
                &first.source
            };
            if !limits.intermediates.is_empty() && !limits.intermediates.contains(middle) {
                continue;
            }
            if limits.geographic_only {
                let is_usable = match usable.get(middle) {
                    Some(is_usable) => *is_usable,
                    None => {
                        let is_usable =
                            self.is_usable_geographic(middle, limits.oldest_date.as_deref())?;
                        usable.insert(middle, is_usable);
                        is_usable
                    }
                };
                if !is_usable {
                    continue;
                }
            }
            let seconds: Vec<&Entry> = if join.second_forward {
                list.from(middle)
                    .filter(|entry| &entry.target == to && allowed(entry))
                    .collect()
            } else {
                list.to(middle)
                    .filter(|entry| &entry.source == to && allowed(entry))
                    .collect()
            };
            for second in seconds {
                for entry in [first, second] {
                    if let hash_map::Entry::Vacant(slot) = areas.entry((entry.table, &entry.id)) {
                        slot.insert(self.areas(entry.table, &entry.id)?);
                    }
                }
                let (Some(a), Some(b)) = (
                    areas.get(&(first.table, &first.id)),
                    areas.get(&(second.table, &second.id)),
                ) else {
                    continue;
                };
                if self.areas_fit(a, b, limits) {
                    rows.push((first, second));
                }
            }
        }
        // Rows without accuracy last, then by the sum of the accuracies.
        rows.sort_by(|a, b| {
            let unknown = |pair: &(&Entry, &Entry)| {
                usize::from(pair.0.accuracy.is_none()) + usize::from(pair.1.accuracy.is_none())
            };
            let sum = |pair: &(&Entry, &Entry)| Some(pair.0.accuracy? + pair.1.accuracy?);
            unknown(a)
                .cmp(&unknown(b))
                .then_with(|| by_accuracy(sum(a), sum(b)))
        });
        Ok(rows)
    }

    /// Leaves out the pairs with an operation that another one in the list
    /// replaces.
    fn without_superseded<'a>(
        &self,
        rows: Vec<(&'a Entry, &'a Entry)>,
    ) -> Result<Vec<(&'a Entry, &'a Entry)>, CatalogError> {
        let firsts = ids_of(&rows, false);
        let seconds = ids_of(&rows, true);
        let mut kept = Vec::new();
        for (first, second) in rows {
            let is_current = |entry: &Entry, present: &HashSet<AuthorityCode>| {
                let replacements = self.replacing(entry.table, &entry.id)?;
                Ok::<_, CatalogError>(
                    replacements.is_empty() || replacements.iter().any(|id| !present.contains(id)),
                )
            };
            if is_current(first, &firsts)? && is_current(second, &seconds)? {
                kept.push((first, second));
            }
        }
        Ok(kept)
    }

    #[allow(clippy::too_many_arguments)] // The arguments of the trait method.
    pub(super) fn joined(
        &self,
        from: &AuthorityCode,
        to: &AuthorityCode,
        query: &OperationQuery,
        authorities: &[String],
        intermediates: Intermediates<'_>,
        any_extent: bool,
    ) -> Result<Vec<OperationPair>, CatalogError> {
        let Intermediates {
            only: intermediates,
            geographic_only,
        } = intermediates;
        let list = self.operation_list()?;
        let has_operations = |crs| list.from(crs).next().is_some() || list.to(crs).next().is_some();
        if from == to || !has_operations(from) || !has_operations(to) {
            return Ok(Vec::new());
        }
        let source_crs = self.crs(from)?;
        let target_crs = self.crs(to)?;
        let (source_name, target_name) = (
            source_crs.properties().name(),
            target_crs.properties().name(),
        );
        let oldest_date = match (self.datum_date(from)?, self.datum_date(to)?) {
            (Some(a), Some(b)) if geographic_only => Some(a.min(b)),
            _ => None,
        };
        let limits = Limits {
            query,
            authorities,
            intermediates,
            geographic_only,
            oldest_date,
            extents: boxes(&query.extents),
            any_extent,
        };
        let mut pairs = Vec::new();
        for join in JOINS {
            let mut rows = self.join_rows(list, join, [from, to], &limits)?;
            if query.discard_superseded {
                rows = self.without_superseded(rows)?;
            }
            // One row for each pair is enough.
            let mut seen = HashSet::new();
            for (first, second) in rows {
                if !seen.insert((&first.id, &second.id)) {
                    continue;
                }
                let first = self.operation_of(&first.id, query)?;
                if has_needless_pivot(&first, [from, to]) {
                    continue;
                }
                // The CRS in the middle, as the first operation has it.
                let middle = if join.first_forward {
                    first.target_crs()
                } else {
                    first.source_crs()
                };
                if !is_useful_pivot(source_name, target_name, middle) {
                    continue;
                }
                let second = self.operation_of(&second.id, query)?;
                if has_needless_pivot(&second, [from, to]) {
                    continue;
                }
                let first = if join.first_forward {
                    first
                } else {
                    invert(&first)?
                };
                let second = if join.second_forward {
                    second
                } else {
                    invert(&second)?
                };
                pairs.push((first, second));
            }
        }
        Ok(pairs)
    }
}
