// Upstream: PROJ/src/transformations/tinshift_gpkg.cpp

//! Triangulations in GeoPackage files.

use std::collections::HashMap;
use std::io::Cursor;

use projrs_core::triangulation::TriangleTables;
use rusqlite::{Connection, OptionalExtension, Row};
use thiserror::Error;

/// Bytes of a point: 8 of the GeoPackage, the byte order, the type, and x and y.
const POINT_SIZE: usize = 29;

/// The columns that `tinshift` uses, apart from the position.
const COLUMNS: [&str; 5] = ["target_x", "target_y", "source_z", "target_z", "offset_z"];

/// A failure to read a triangulation.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum GeoPackageError {
    /// The content is no database, or a table is missing.
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    /// The tables do not hold a triangulation.
    #[error("{0}")]
    Invalid(&'static str),
}

/// Reads a triangulation from the content of a GeoPackage file.
///
/// # Errors
/// Returns an error if the content is no such file.
pub fn read_triangulation(content: &[u8]) -> Result<TriangleTables, GeoPackageError> {
    if content.is_empty() {
        return Err(GeoPackageError::Invalid("the file is empty"));
    }
    let mut connection = Connection::open_in_memory()?;
    connection.deserialize_read_exact("main", Cursor::new(content), content.len(), true)?;

    let mut statement = connection
        .prepare("SELECT metadata FROM gpkg_metadata WHERE md_standard_uri = 'https://proj.org'")?;
    let texts = statement.query_map([], |row| row.get::<_, String>(0))?;
    let texts = texts.collect::<Result<Vec<_>, _>>()?;
    let [metadata] = texts.as_slice() else {
        return Err(GeoPackageError::Invalid("the metadata is not one text"));
    };

    let bounds = connection
        .query_row(
            "SELECT min_x < max_x AND min_y < max_y FROM gpkg_contents \
             WHERE table_name = 'vertices'",
            [],
            |row| row.get::<_, Option<bool>>(0),
        )
        .optional()?;
    if bounds.flatten() != Some(true) {
        return Err(GeoPackageError::Invalid(
            "the bounds of the vertices are wrong",
        ));
    }

    let mut statement = connection.prepare("SELECT * FROM vertices")?;
    let known = COLUMNS.map(|name| (name, statement.column_index(name).ok()));
    let known: Vec<_> = known
        .into_iter()
        .filter_map(|(name, index)| Some((name, index?)))
        .collect();
    let mut tables = TriangleTables {
        metadata: metadata.clone(),
        columns: ["source_x", "source_y"].map(str::to_owned).into(),
        ..TriangleTables::default()
    };
    tables
        .columns
        .extend(known.iter().map(|(name, _)| (*name).to_owned()));
    let mut positions = HashMap::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let position = u32::try_from(positions.len())
            .map_err(|_| GeoPackageError::Invalid("there are too many vertices"))?;
        positions.insert(row.get::<_, i64>("fid")?, position);
        tables.vertices.extend(point(row)?);
        for (_, column) in &known {
            // As in upstream, a missing value is 0.
            let value: Option<f64> = row.get(*column)?;
            tables.vertices.push(value.unwrap_or(0.0));
        }
    }

    let mut statement = connection
        .prepare("SELECT idx_vertex1, idx_vertex2, idx_vertex3 FROM triangles_def ORDER BY fid")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let mut triangle = [0; 3];
        for (corner, position) in triangle.iter_mut().enumerate() {
            let id: i64 = row.get(corner)?;
            *position = *positions
                .get(&id)
                .ok_or(GeoPackageError::Invalid("a triangle has no such vertex"))?;
        }
        tables.triangles.push(triangle);
    }
    Ok(tables)
}

fn point(row: &Row<'_>) -> Result<[f64; 2], GeoPackageError> {
    const WRONG: GeoPackageError = GeoPackageError::Invalid("a vertex is not a point");
    let blob: Vec<u8> = row.get("geom")?;
    if blob.len() != POINT_SIZE {
        return Err(WRONG);
    }
    let is_little_endian = blob.get(8) == Some(&1);
    let number = |start: usize| {
        let bytes = blob.get(start..start + 8)?.try_into().ok()?;
        Some(if is_little_endian {
            f64::from_le_bytes(bytes)
        } else {
            f64::from_be_bytes(bytes)
        })
    };
    number(13).zip(number(21)).map(|(x, y)| [x, y]).ok_or(WRONG)
}
