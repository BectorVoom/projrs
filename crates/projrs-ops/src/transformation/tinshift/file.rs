// Upstream: PROJ/src/transformations/tinshift_json.hpp
// Upstream: PROJ/src/transformations/tinshift_json_impl.hpp
// Upstream: PROJ/src/transformations/tinshift_json_exceptions.hpp
// Upstream: PROJ/src/transformations/tinshift_gpkg.cpp

//! Reading and checking files with triangulations. An error is the description of the
//! problem.

use projrs_core::triangulation::TriangleTables;
use serde_json::{Map, Value};

/// Distances and weights below this count as zero.
pub(super) const EPS: f64 = 1e-10;

/// What happens to a point outside of all triangles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Fallback {
    None,
    NearestSide,
    NearestCentroid,
}

/// The components that a file changes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Components {
    pub(super) is_horizontal: bool,
    pub(super) is_vertical: bool,
}

/// A checked triangulation.
#[derive(Debug)]
pub(super) struct Triangulation {
    pub(super) fallback: Fallback,
    pub(super) components: Components,
    /// Columns of `vertices`: source x and y, target x and y if there is a horizontal
    /// change, and the height change if there is a vertical one.
    pub(super) column_count: usize,
    pub(super) vertices: Vec<f64>,
    pub(super) triangles: Vec<[u32; 3]>,
    /// The smallest third weight of a point in a triangle.
    pub(super) least_weight: f64,
    /// Triangles with a smaller determinant are not used.
    pub(super) least_determinant: f64,
}

type Object = Map<String, Value>;

impl Triangulation {
    /// Reads a JSON file.
    pub(super) fn from_json(text: &str) -> Result<Self, String> {
        let root = parse(text)?;
        let object = root.as_object().ok_or("not an object")?;
        required_text(object, "file_type")?;
        let version = required_text(object, "format_version")?;
        check_texts(object, &DESCRIPTIVE)?;
        let fallback = read_fallback(object)?;
        if object.contains_key("fallback_strategy") && version != "1.1" {
            return Err("fallback_strategy needs format_version 1.1".to_owned());
        }
        if let Some(authority) = object.get("authority") {
            let authority = authority.as_object().ok_or("authority is not an object")?;
            check_texts(authority, &["name", "url", "address", "email"])?;
        }
        if object.contains_key("links") {
            for link in list(object, "links")? {
                let link = link.as_object().ok_or("a link is not an object")?;
                check_texts(link, &["href", "rel", "type", "title"])?;
            }
        }
        let components = read_components(object)?;

        let names = column_names(object, "vertices_columns")?;
        let columns = Columns::find(&names, components)?;
        let triangle_names = column_names(object, "triangles_columns")?;
        let mut corners = [0; 3];
        for (corner, name) in corners
            .iter_mut()
            .zip(["idx_vertex1", "idx_vertex2", "idx_vertex3"])
        {
            *corner = position(&triangle_names, name)
                .ok_or_else(|| format!("{name} is missing in triangles_columns"))?;
        }

        let rows = list(object, "vertices")?;
        let mut vertices = Vec::with_capacity(columns.count() * rows.len());
        for row in rows {
            let row = row.as_array().ok_or("a vertex is not a list")?;
            if row.len() != names.len() {
                return Err("a vertex has a wrong number of values".to_owned());
            }
            columns.push_vertex(&mut vertices, |column| {
                row.get(column)
                    .and_then(Value::as_f64)
                    .ok_or_else(|| "a value of a vertex is not a number".to_owned())
            })?;
        }
        let mut triangles = Vec::new();
        for row in list(object, "triangles")? {
            let row = row.as_array().ok_or("a triangle is not a list")?;
            if row.len() != triangle_names.len() {
                return Err("a triangle has a wrong number of values".to_owned());
            }
            let mut triangle = [0; 3];
            for (vertex, column) in triangle.iter_mut().zip(corners) {
                let index = row.get(column).and_then(Value::as_u64);
                let index = index.ok_or("a vertex of a triangle is not a whole number")?;
                *vertex = u32::try_from(index)
                    .ok()
                    .filter(|_| index < rows.len() as u64)
                    .ok_or("a triangle has a vertex that does not exist")?;
            }
            triangles.push(triangle);
        }
        Ok(Self {
            fallback,
            components,
            column_count: columns.count(),
            vertices,
            triangles,
            least_weight: 0.0,
            least_determinant: 0.0,
        })
    }

    /// Reads the tables of a GeoPackage file.
    pub(super) fn from_tables(tables: &TriangleTables) -> Result<Self, String> {
        let root = parse(&tables.metadata)?;
        let object = root.as_object().ok_or("the metadata is not an object")?;
        if required_text(object, "file_type")? != "triangulation_file" {
            return Err("the file has another type".to_owned());
        }
        let version = required_text(object, "format_version")?;
        if !version.starts_with("1.") {
            return Err(format!("format_version {version} is not supported"));
        }
        let components = read_components(object)?;
        let number = |key: &str| {
            let value = object.get(key).and_then(Value::as_f64);
            value.ok_or_else(|| format!("{key} is not a number"))
        };
        if components.is_horizontal {
            // Upstream needs these for its search, so files without them are wrong.
            for key in ["min_shift_x", "min_shift_y", "max_shift_x", "max_shift_y"] {
                number(key)?;
            }
        }
        let fallback = read_fallback(object)?;
        if fallback != Fallback::None && number("num_vertices")? < 1.0 {
            return Err("num_vertices is too small".to_owned());
        }
        let names: Vec<_> = tables.columns.iter().map(String::as_str).collect();
        let mut columns = Columns::find(&names, components)?;
        columns.prefer_heights(&names);
        let mut vertices = Vec::new();
        for row in tables.vertices.chunks_exact(names.len()) {
            columns.push_vertex(&mut vertices, |column| {
                let value = row.get(column).copied();
                value.ok_or_else(|| "a vertex has too few values".to_owned())
            })?;
        }
        Ok(Self {
            fallback,
            components,
            column_count: columns.count(),
            vertices,
            triangles: tables.triangles.clone(),
            least_weight: -EPS,
            least_determinant: EPS,
        })
    }
}

/// Nothing uses these, but they must be texts.
const DESCRIPTIVE: [&str; 7] = [
    "name",
    "version",
    "license",
    "description",
    "publication_date",
    "input_crs",
    "output_crs",
];

/// Where the values of a vertex are.
struct Columns {
    source: [usize; 2],
    target: Option<[usize; 2]>,
    height: Option<Height>,
}

#[derive(Clone, Copy)]
enum Height {
    Offset(usize),
    SourceAndTarget(usize, usize),
}

impl Columns {
    fn find(names: &[&str], components: Components) -> Result<Self, String> {
        let find = |name: &str| {
            position(names, name).ok_or_else(|| format!("{name} is missing in the vertices"))
        };
        let target = if components.is_horizontal {
            Some([find("target_x")?, find("target_y")?])
        } else {
            None
        };
        let height = if !components.is_vertical {
            None
        } else if let Some(offset) = position(names, "offset_z") {
            Some(Height::Offset(offset))
        } else {
            Some(Height::SourceAndTarget(
                find("source_z")?,
                find("target_z")?,
            ))
        };
        Ok(Self {
            source: [find("source_x")?, find("source_y")?],
            target,
            height,
        })
    }

    /// In a GeoPackage, the two heights win over the offset.
    fn prefer_heights(&mut self, names: &[&str]) {
        let heights = position(names, "source_z").zip(position(names, "target_z"));
        if let (Some(height), Some((source, target))) = (&mut self.height, heights) {
            *height = Height::SourceAndTarget(source, target);
        }
    }

    fn count(&self) -> usize {
        2 + 2 * usize::from(self.target.is_some()) + usize::from(self.height.is_some())
    }

    /// Adds the values of a vertex. `value` gives the one in a column.
    fn push_vertex(
        &self,
        vertices: &mut Vec<f64>,
        value: impl Fn(usize) -> Result<f64, String>,
    ) -> Result<(), String> {
        for column in self
            .source
            .into_iter()
            .chain(self.target.into_iter().flatten())
        {
            vertices.push(value(column)?);
        }
        match self.height {
            None => {}
            Some(Height::Offset(offset)) => vertices.push(value(offset)?),
            Some(Height::SourceAndTarget(source, target)) => {
                vertices.push(value(target)? - value(source)?);
            }
        }
        Ok(())
    }
}

/// The last column with a name, as in upstream.
fn position(names: &[&str], name: &str) -> Option<usize> {
    names.iter().rposition(|other| *other == name)
}

/// Reads JSON. Too deep nesting is an error, with the same limit as in upstream.
fn parse(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

fn required_text<'a>(object: &'a Object, key: &str) -> Result<&'a str, String> {
    let value = object.get(key).ok_or_else(|| format!("{key} is missing"))?;
    let text = value.as_str();
    text.ok_or_else(|| format!("{key} is not a text"))
}

/// Checks that values are texts if they are there.
fn check_texts(object: &Object, keys: &[&str]) -> Result<(), String> {
    for key in keys.iter().filter(|key| object.contains_key(**key)) {
        required_text(object, key)?;
    }
    Ok(())
}

fn list<'a>(object: &'a Object, key: &str) -> Result<&'a [Value], String> {
    let value = object.get(key).ok_or_else(|| format!("{key} is missing"))?;
    let list = value.as_array().map(Vec::as_slice);
    list.ok_or_else(|| format!("{key} is not a list"))
}

fn column_names<'a>(object: &'a Object, key: &str) -> Result<Vec<&'a str>, String> {
    let names = list(object, key)?.iter().map(Value::as_str);
    let names: Option<Vec<_>> = names.collect();
    names.ok_or_else(|| format!("a value of {key} is not a text"))
}

fn read_fallback(object: &Object) -> Result<Fallback, String> {
    if !object.contains_key("fallback_strategy") {
        return Ok(Fallback::None);
    }
    match required_text(object, "fallback_strategy")? {
        "nearest_side" => Ok(Fallback::NearestSide),
        "nearest_centroid" => Ok(Fallback::NearestCentroid),
        "none" => Ok(Fallback::None),
        other => Err(format!("fallback_strategy {other} is not known")),
    }
}

fn read_components(object: &Object) -> Result<Components, String> {
    let mut components = Components {
        is_horizontal: false,
        is_vertical: false,
    };
    for name in column_names(object, "transformed_components")? {
        match name {
            "horizontal" => components.is_horizontal = true,
            "vertical" => components.is_vertical = true,
            other => return Err(format!("component {other} is not known")),
        }
    }
    Ok(components)
}
