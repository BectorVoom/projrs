// Upstream: PROJ/src/transformations/tinshift_gpkg.hpp

//! Triangulations from a database file.

/// The tables of a GeoPackage file with a triangulation, as `tinshift` needs them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriangleTables {
    /// The JSON text with the facts about the file.
    pub metadata: String,
    /// The names of the vertex columns. The first two are `source_x` and `source_y`.
    pub columns: Vec<String>,
    /// The vertices, one after the other, with all columns.
    pub vertices: Vec<f64>,
    /// The positions of the three corners of each triangle in the list of vertices.
    pub triangles: Vec<[u32; 3]>,
}
