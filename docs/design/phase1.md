# Phase 1 detailed design: CRS model and database

This document adds detail to `docs/DESIGN.md` sections 2, 5, 6, and 9. If the
two differ, the list in section 9 of this file says which one is right.

## 1. Scope

Phase 1 reads, writes, builds, compares, and looks up coordinate reference
systems (CRS). It does not transform points and does not plan operations.

| In Phase 1 | Later |
| --- | --- |
| CRS, datum, axis, unit, and metadata types | Evaluating a conversion or transformation (2) |
| Conversion and transformation **data**: method, parameters, values | 71 conversion constructors of `proj.h` (2) |
| WKT1, WKT2, PROJJSON, and PROJ strings for CRS objects | The same formats for stand-alone operations (2) |
| Both catalogs, `build-db`, name and area search, identification | Operation search between two CRSs (2), grid availability (3) |

## 2. Modules

| Rust module | Upstream source | Contents |
| --- | --- | --- |
| `projrs_core::unit` | `common.cpp`, `static.cpp`, `units.cpp` | `UnitOfMeasure`, `UnitKind`, `Measure`, unit lists |
| `projrs_core::number_format` | `internal.cpp` | Decimal text of `f64` as upstream writes it |
| `projrs_core::metadata` | `metadata.cpp` | `Identifier`, `Citation`, `Extent`, bounding boxes, name comparison |
| `projrs_core::object` | `common.cpp` | `ObjectProperties`, `ObjectDomain`, `DateTime`, `Criterion`, `AliasSource` |
| `projrs_core::sexagesimal` | `dmstor.cpp` | Reading angles such as `2d20'14.025"E` |
| `projrs_core::datum` | `datum.cpp` | `EllipsoidDefinition`, `PrimeMeridian`, `Datum`, `DatumEnsemble` |
| `projrs_core::coordinate_system` | `coordinatesystem.cpp` | `Axis`, `AxisDirection`, `CoordinateSystem` |
| `projrs_core::conversion` | `operation/{singleoperation,conversion,parammappings,esriparammappings,parametervalue}.cpp` | `Conversion`, `Transformation`, `Parameter`, method and parameter name tables |
| `projrs_core::crs` | `crs.cpp` | `Crs` and its variants, builders, editing |
| `projrs_core::coordinate_metadata` | `coordinates.cpp` | `CoordinateMetadata` |
| `projrs_core::wkt` | `io.cpp` | `WktNode` (text to tree), `reader`, `writer`, `WktVersion`, `WktOptions` |
| `projrs_core::projjson` | `io.cpp` | `reader`, `writer` |
| `projrs_core::proj_string` | `io.cpp` | `ProjString` (text to steps), `reader`, `writer` |
| `projrs_core::catalog` | `factory.cpp` | `Catalog` trait, `AuthorityCode`, `ObjectKind`, `CatalogError` |
| `projrs_core::identification` | `crs.cpp` (`identify`) | Finding catalog entries for a CRS |
| `projrs_core::settings` | `ctx.cpp`, `filemanager.cpp` | Plain settings and search paths |
| `projrs_db::row` | none | `TableId`, `Column`, `Value`, `Row`, `RowSource` |
| `projrs_db::sqlite` | `factory.cpp` | `SqliteRows`: feature `sqlite`, all SQL, connection pool |
| `projrs_db::compact` | none | `CompactRows` and `encode`: reading and writing the compact file |
| `projrs_db::object_builder` | `factory.cpp` | Rows to objects, shared by both catalogs |
| `projrs_db::search` | `factory.cpp` | Lists, name search, and area search, shared by both catalogs |
| `projrs_db::insert_statements` | `factory.cpp` | `InsertSession` |
| `projrs::context` | `ctx.cpp` | `Context`, `ContextBuilder`, catalog lookup order |

## 3. Types

```rust
pub enum Crs {
    Geodetic(GeodeticCrs),       // geographic 2D and 3D, geocentric, spherical
    Projected(ProjectedCrs),
    DerivedProjected(DerivedProjectedCrs),
    Vertical(VerticalCrs),
    Temporal(TemporalCrs),
    Engineering(EngineeringCrs),
    Parametric(ParametricCrs),
    Compound(CompoundCrs),
    Bound(BoundCrs),
}

pub enum Datum {
    Geodetic(GeodeticDatum), Vertical(VerticalDatum), Engineering(EngineeringDatum),
    Temporal(TemporalDatum), Parametric(ParametricDatum),
}
```

- Every named object holds an `ObjectProperties`: name, identifiers, aliases,
  remarks, deprecated flag. Objects with a use also hold `Vec<ObjectDomain>`.
- Objects are values and do not change after creation. Editing functions such as
  `with_name` return a new value. Shared parts (`Datum`, base CRS) use `Arc`.
- A geographic CRS is a `GeodeticCrs` with an ellipsoidal coordinate system.
  `is_geographic()` replaces the upstream subclass.
- A derived CRS is usually of the same kind as its base: a derived geographic CRS
  works wherever a geographic one does. So `base()` and `conversion()` of these
  kinds return `Some` for a derived CRS, and there is no `Crs::Derived`. Only a
  CRS derived from a projected one has its own kind, because it is not a map
  projection.
- `DatumRef` is either a datum or an ensemble. Upstream checks at run time that
  exactly one of the two is given.
- A conversion does not know its CRS. Functions that need the ellipsoid, such as
  `Conversion::is_equivalent_on`, get it as an argument.
- `CrsSource` finds the 2D or 3D form of a CRS. `projrs-db` will implement it.
- `EllipsoidDefinition` keeps the parameters as given, because exports must repeat
  them: semi-major axis plus one of inverse flattening, semi-minor axis, or sphere.
  `shape()` returns the numeric `Ellipsoid` that projections use.
- Comparison: `is_equivalent_to(&self, other, Criterion)`, with `Strict`,
  `Equivalent`, and `EquivalentExceptAxisOrder`. `==` compares all fields.
- Builders check coordinate systems against the CRS kind and return
  `CoreError::UnsuitableCoordinateSystem { .. }`.
- `Crs::demote_to_2d` also covers upstream's `stripVerticalComponent`. It always
  removes the height from the base CRS too, so that both stay consistent.
- Upstream accepts a derived temporal, parametric, or engineering CRS on the right
  side of a comparison with one that is not derived, but not on the left. The port
  keeps this.

## 4. Text formats

- **WKT** is read in two steps. `WktNode::parse` makes a plain tree and knows
  nothing about CRS objects. `wkt::reader` turns the tree into objects. At most 16
  levels may be nested, as in upstream. Errors give the byte position.
- The strict reader, which is the default, refuses small problems. Otherwise they
  become warnings. Upstream checks the order and number of all nodes with a second,
  generated parser. This reader has none, so it accepts some texts that only that
  parser refuses. `crates/projrs-core/tests/text_samples.rs` lists them.
- Not part of the WKT reader in this phase: concatenated operations, point motion
  operations, and methods named `PROJ-based operation method` (2). A conversion
  named `Inverse of ...` stays a plain conversion.
- The identifier of an object has an authority only if the text has a `CITATION`.
- Quotes inside a quoted text are doubled. `docs/design/lean` proves that reading
  a quoted text returns the original.
- **PROJJSON** uses `serde_json` with key order kept. The writer follows upstream's
  key order, indentation, and number format, because the text must match exactly.
- **Numbers** use 15 significant digits, or 14 if the 15-digit text contains
  `9999999999`. `number_format` is the only place that does this.
- **Warnings** (`Outcome<T>`) replace upstream's parser warning list.

## 5. Catalogs

### 5.1 Row access is the only difference

```rust
pub trait RowSource: Send + Sync {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError>;
    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError>;
    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError>;
}
```

`SqliteRows` and `CompactRows` implement this trait. Everything above it (objects,
search, ordering, identification) is shared. The two catalogs can therefore differ
only if a row or the row order differs, and one test compares all rows.

Row order is fixed by the trait, not by the source: ascending key order, where
`Null < Integer < Text`, integers compare by value, and text compares by bytes.
This is SQLite's `BINARY` order. Columns declared `INTEGER_OR_TEXT` store a code
such as `4326` as an integer, so the compact file keeps the type of every value.

### 5.2 Compact file, format version 1

All numbers are little-endian. Offsets count from the start of the file.

| Part | Contents |
| --- | --- |
| Header, 128 bytes | magic `PROJRSC\0`; format version `u32`; table count `u32`; index count `u32`; padding `u32`; file length `u64`; string area offset and length `u64` each; directory offset `u64`; SQL MD5, 16 bytes; SHA-256 of all other bytes of the file, 32 bytes; zeros |
| Directory | Per table: id `u32`, column count `u32`, row count `u64`, offset `u64`. Per index: id `u32`, padding `u32`, entry count `u64`, offset `u64` |
| Tables | Rows in key order. One cell is a tag byte (0 null, 1 integer, 2 real, 3 text) and 8 bytes: `i64`, `f64` bits, or text offset `u32` and length `u32` |
| Indexes | Row numbers `u32`, sorted by the index columns, then by row number |
| String area | UTF-8 text, each different text stored once, in order of first use |

The EPSG version is a row of the `metadata` table. Opening checks the magic,
version, length, checksum, that every part lies inside the file, that text is
UTF-8, and that rows and indexes are sorted. A read after that cannot leave the
file, and still returns an error instead of panicking if a check was wrong.

### 5.3 Finding the catalog

`docs/design/quint/catalog_lookup.qnt` is the model for these rules.

1. An explicit path is used alone. If it is missing or damaged, that is an error.
2. Otherwise each search path is tried in order. In one path, `proj.db` is tried
   before `projrs.catalog`. Without the `sqlite` feature, `proj.db` is ignored.
3. The first file that exists is used. If it is damaged, that is an error: a later
   file could have different data, and the user would not notice.
4. If no file exists, the embedded copy is used, if it was built in.
5. Otherwise lookups return `Error::CatalogUnavailable`.

The search happens once, at the first lookup. Clones of a `Context` share the
result.

### 5.4 Connection pool

`connection_pool.qnt` is the model. A connection is in the pool or with one user,
never both. The pool opens connections on demand up to a limit and then waits.
`Pool::with` gives a connection to a closure and takes it back afterwards, also
after an error or a panic. A guard object would need unsafe code or a panic.

### 5.5 Insert statements

`insert_session.qnt` is the model. `Context::insert_session()` returns an owned
`InsertSession`, so upstream's errors for starting twice or not starting cannot
happen. The session remembers the objects it wrote, reuses them, and never gives
out the same code twice. It works on rows, so it needs no SQLite.

## 6. Errors

| Enum | Crate | Cases |
| --- | --- | --- |
| `CoreError` | core | Invalid parameters, bounding box, datum ensemble, coordinate system, or compound CRS; unknown method; unsuitable transformation; export not possible in this format |
| `ParseError` | core | Format, byte position, and a `ParseErrorKind` |
| `CatalogError` | core | `NotFound { id }`, `WrongKind { id, expected }`, `Invalid { id, .. }`, `Source(Box<dyn Error>)` |
| `DatabaseError` | db | `Open`, `UnsupportedLayout`, `MissingLayout`, `Query`, `Structure`, `InvalidKey`; with the compact file also `Damaged { part }`, `UnsupportedFormat`, and `TooLarge` |

## 7. Formal models

| Model | Shows | Link to the Rust code |
| --- | --- | --- |
| `quint/catalog_lookup.qnt` | Damaged files are never skipped; order is kept; the result never changes | Example runs replayed by `crates/projrs/tests/catalog_lookup.rs` |
| `quint/connection_pool.qnt` | No connection has two users; the limit holds; none is lost | Example runs replayed by `crates/projrs-db/tests/connection_pool.rs` |
| `quint/insert_session.qnt` | No code is used twice; parents are written before children | Example runs replayed by `crates/projrs-db/tests/insert_statements.rs` |
| `lean/Projrs/Quoting.lean` | Reading a quoted text returns the original | `proptest` on the same statement |
| `lean/Projrs/Lookup.lean` | Search by halves finds a key exactly when a full scan does | Comparison of both catalogs, and `proptest` against a scan |
| `lean/Projrs/Bounds.lean` | A checked part is inside the file, without number overflow | Damaged-file tests |

The proofs are about the design. They do not prove the Rust code; the tests in the
last column connect the two.

## 8. Tests

1. **API items.** `cargo xtask api-coverage` checks all items of a phase.
2. **Upstream tests.** `docs/test-coverage.toml` lists the tests of nine upstream
   files. `cargo xtask test-coverage` checks it.
3. **Reference results.** `tests/data/reference/crs/` holds one SHA-256 of the
   WKT2:2019 text and one of the PROJJSON text for each current EPSG CRS. The full
   text is too large for the repository and stays in `target/`.
   `tests/data/reference/text/` holds every WKT and PROJJSON text of upstream's unit tests, with
   hashes of what upstream writes for it in six versions.
4. **Lines.** `cargo llvm-cov`; at least 90% in `projrs-core`, 85% in `projrs-db`.
5. **Round trips.** 100,000 `proptest` cases per format, in release mode.

## 9. Changes to `docs/DESIGN.md`

| Section | Change | Reason |
| --- | --- | --- |
| 2.1 | Method, parameter, and ESRI name tables move from `projrs_ops::method` to `projrs_core::conversion` | A projected CRS contains its conversion, and `projrs-core` cannot depend on `projrs-ops` |
| 2.1 | `BoundCrs` holds a `Transformation` from `projrs_core::conversion` | Same |
| 6.1 | A damaged file stops the lookup | Not stated before |
| 6.1 | `pseudo_area_from_swne` and `intersects_bbox` are Rust functions in `projrs_db::search`, not SQL functions | Search is shared by both catalogs |
