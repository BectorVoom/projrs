// Upstream: PROJ/src/apps/projsync.cpp

//! The files of the index that the command line asks for.

use std::collections::BTreeSet;

use serde_json::Value;

use super::options::Options;
use super::{Done, warn};
use crate::Streams;

/// A file to download.
pub(super) struct Selected {
    pub name: String,
    pub size: u64,
}

/// One value of `--source-id`, `--area-of-use`, or `--file`.
#[derive(Default)]
struct Query {
    /// The values of the index.
    known: BTreeSet<String>,
    is_found: bool,
}

impl Query {
    /// Whether a value has the wanted text, and remembers it.
    fn matches(&mut self, value: &str, wanted: &str, takes_all: bool) -> bool {
        let has_text = value.contains(wanted);
        self.is_found |= !wanted.is_empty() && has_text;
        takes_all || has_text
    }
}

pub(super) struct Selection<'a> {
    options: &'a Options,
    /// `PROJ_DATA.VERSION` of the database.
    version: Option<String>,
    source_ids: Query,
    areas: Query,
    files: Query,
}

/// A number at the start of a text, as C's `atoi` reads it.
fn leading_integer(text: &str) -> i64 {
    let text = text.trim_start();
    let end = text
        .char_indices()
        .find(|&(index, letter)| {
            !(letter.is_ascii_digit() || index == 0 && matches!(letter, '+' | '-'))
        })
        .map_or(text.len(), |(index, _)| index);
    text.get(..end).and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// The major and minor number of a version.
fn version_numbers(version: &str) -> Option<(i64, i64)> {
    let (major, rest) = version.split_once('.')?;
    let minor = rest.split('.').next().unwrap_or_default();
    Some((leading_integer(major), leading_integer(minor)))
}

/// The west, south, east, and north edge of the coordinates of a geometry.
fn bounds(coordinates: &Value) -> Option<[f64; 4]> {
    let items: Vec<&Value> = match coordinates {
        Value::Array(items) => items.iter().collect(),
        Value::Object(members) => members.values().collect(),
        _ => return None,
    };
    if let [first, second] = items.as_slice()
        && let (Some(x), Some(y)) = (first.as_f64(), second.as_f64())
    {
        return Some([x, y, x, y]);
    }
    items
        .into_iter()
        .filter(|item| item.is_array())
        .filter_map(bounds)
        .reduce(union)
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// The bounds of polygons, which may be cut at the date line.
#[allow(clippy::float_cmp)] // The index writes these values exactly.
fn multipolygon_bounds(polygons: &[Value]) -> Option<[f64; 4]> {
    let mut found_minus_180 = false;
    let mut found_plus_180 = false;
    let boxes: Vec<[f64; 4]> = polygons
        .iter()
        .filter(|polygon| polygon.is_array())
        .filter_map(bounds)
        .inspect(|edges| {
            if edges[0] == -180.0 {
                found_minus_180 = true;
            } else if edges[2] == 180.0 {
                found_plus_180 = true;
            }
        })
        .collect();
    let is_cut = found_minus_180 && found_plus_180;
    boxes
        .into_iter()
        .map(|mut edges| {
            if is_cut && edges[0] == -180.0 {
                edges[0] = 180.0;
                edges[2] += 360.0;
            }
            edges
        })
        .reduce(union)
}

impl<'a> Selection<'a> {
    pub(super) fn new(options: &'a Options, version: Option<String>) -> Self {
        Self {
            options,
            version,
            source_ids: Query::default(),
            areas: Query::default(),
            files: Query::default(),
        }
    }

    /// The files to download. With `--list-files`, writes them instead.
    pub(super) fn select(
        &mut self,
        features: &[Value],
        streams: &mut Streams<'_>,
    ) -> Result<Vec<Selected>, Done> {
        let options = self.options;
        let mut selected = Vec::new();
        for feature in features {
            let Some(properties) = feature.get("properties").filter(|value| value.is_object())
            else {
                continue;
            };
            let text = |key: &str| properties.get(key).and_then(Value::as_str);
            let Some(name) = text("name") else {
                continue;
            };
            if self.is_for_another_version(name, properties, streams)? {
                continue;
            }
            self.files.known.insert(name.to_owned());

            let Some(source_id) = text("source_id") else {
                continue;
            };
            self.source_ids.known.insert(source_id.to_owned());
            let area = text("area_of_use");
            if let Some(area) = area {
                self.areas.known.insert(area.to_owned());
            }
            let area = area.unwrap_or_default();
            let size = properties.get("file_size").and_then(Value::as_u64);
            let size = size.unwrap_or(0);

            let all = options.takes_all;
            let has_source = self.source_ids.matches(source_id, &options.source_id, all);
            let has_area = self.areas.matches(area, &options.area_of_use, all);
            let has_name = self.files.matches(name, &options.file, all);
            let is_inside = self.is_inside(feature);
            if !(has_name && has_source && has_area && is_inside) {
                continue;
            }
            if options.lists_files {
                writeln!(streams.output, "{name},{area},{source_id},{size}")?;
                continue;
            }
            selected.push(Selected {
                name: name.to_owned(),
                size,
            });
        }
        Ok(selected)
    }

    /// Whether the file is of no use with the data of this database.
    fn is_for_another_version(
        &self,
        name: &str,
        properties: &Value,
        streams: &mut Streams<'_>,
    ) -> Result<bool, Done> {
        let Some(ours) = self.version.as_deref() else {
            return Ok(false);
        };
        let Some(numbers @ (major, _)) = version_numbers(ours) else {
            return Ok(false);
        };
        if !self.options.filters_versions || major <= 0 {
            return Ok(false);
        }
        for (key, is_removal) in [("version_added", false), ("version_removed", true)] {
            let Some(version) = properties.get(key).and_then(Value::as_str) else {
                continue;
            };
            let Some(limit) = version_numbers(version) else {
                continue;
            };
            let is_outside = if is_removal {
                numbers >= limit
            } else {
                numbers < limit
            };
            if is_outside {
                if self.options.is_verbose {
                    let why = if is_removal { "no longer" } else { "only" };
                    writeln!(
                        streams.output,
                        "Skipping {name} as it is {why} useful starting with PROJ-data {version} \
                         and we are targeting {ours}"
                    )?;
                }
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the area of the file fits `--bbox` and `--all`.
    fn is_inside(&self, feature: &Value) -> bool {
        let options = self.options;
        let all = options.takes_all;
        if !all && options.bbox.is_none() {
            return true;
        }
        let Some(geometry) = feature.get("geometry").filter(|value| value.is_object()) else {
            return all;
        };
        let Some(coordinates @ Value::Array(items)) = geometry.get("coordinates") else {
            return false;
        };
        let Some(kind) = geometry.get("type").and_then(Value::as_str) else {
            return false;
        };
        let edges = if kind == "MultiPolygon" {
            multipolygon_bounds(items)
        } else {
            bounds(coordinates)
        };
        let Some([mut west, south, mut east, north]) = edges else {
            return false;
        };
        let wanted = options.bbox;
        if east - west > 359.0 && north - south > 179.0 {
            if !options.includes_world {
                return false;
            }
            west = -f64::MAX;
            east = f64::MAX;
        } else if east > 180.0 && wanted.is_some_and(|wanted| wanted.west < -180.0) {
            west -= 360.0;
            east -= 360.0;
        }
        if all {
            return true;
        }
        wanted.is_some_and(|wanted| {
            if options.intersects {
                wanted.west < east
                    && west < wanted.east
                    && wanted.south < north
                    && south < wanted.north
            } else {
                west >= wanted.west
                    && south >= wanted.south
                    && east <= wanted.east
                    && north <= wanted.north
            }
        })
    }

    /// Fails if a value of the command line is nowhere in the index.
    pub(super) fn check_values(&self, streams: &mut Streams<'_>) -> Result<(), Done> {
        let options = self.options;
        for (option, wanted, query) in [
            ("--source-id", &options.source_id, &self.source_ids),
            ("--area-of-use", &options.area_of_use, &self.areas),
            ("--file", &options.file, &self.files),
        ] {
            if wanted.is_empty() || query.is_found {
                continue;
            }
            warn(
                streams,
                &format!("Warning: '{wanted}' is a unknown value for {option}."),
            )?;
            warn(streams, "Known values are:")?;
            for value in &query.known {
                warn(streams, &format!("  {value}"))?;
            }
            return Err(Done::Failed);
        }
        Ok(())
    }
}
