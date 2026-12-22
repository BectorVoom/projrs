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
| `projrs_core::conversion` | `operation/{singleoperation,conversion,transformation,concatenatedoperation,projbasedoperation,oputils,parammappings,esriparammappings,parametervalue}.cpp` | `Conversion`, `Transformation`, `CoordinateOperation`, `Parameter`, method and parameter name tables |
| `projrs_core::crs` | `crs.cpp` | `Crs` and its variants, builders, editing |
| `projrs_core::coordinate_metadata` | `coordinates.cpp` | `CoordinateMetadata` |
| `projrs_core::wkt` | `io.cpp` | `WktNode` (text to tree), `reader`, `writer`, `WktVersion`, `WktOptions` |
| `projrs_core::projjson` | `io.cpp` | `reader`, `writer` |
| `projrs_core::proj_string` | `io.cpp` | `ProjString` (text to steps), `reader`, `writer` |
| `projrs_core::catalog` | `factory.cpp` | `Catalog` trait, `AuthorityCode`, `ObjectKind`, `CatalogError` |
| `projrs_core::identification` | `crs.cpp` (`identify`) | Finding catalog entries for a CRS |
| `projrs_core::settings` | `ctx.cpp`, `filemanager.cpp` | Settings, search paths, resource files |
| `projrs_core::file_system` | `filemanager.cpp`, `proj.h` | `FileSystem`, `StdFileSystem`, `FileFinder` |
| `projrs_db::row` | none | `TableId`, `Column`, `Value`, `Row`, `RowSource` |
| `projrs_db::sqlite` | `factory.cpp` | `SqliteRows`: feature `sqlite`, all SQL, connection pool |
| `projrs_db::compact` | none | `CompactRows` and `encode`: reading and writing the compact file |
| `projrs_db::object_builder` | `factory.cpp` | Rows to objects, shared by both catalogs |
| `projrs_db::search` | `factory.cpp` | Lists, name search, and area search, shared by both catalogs |
| `projrs_db::insert_statements` | `factory.cpp` | `InsertSession` |
| `projrs_data` | none | The compact catalog as bytes, for `embedded-db` |
| `projrs::context` | `ctx.cpp` | `Context`, `ContextBuilder`, catalog lookup order, and catalog/search access over opened rows |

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

- There is one `CoordinateMetadata` type, in `projrs_core::coordinate_metadata`.
  With a database, upstream also accepts an epoch on a static CRS when the
  database has point motion operations for it (`coordinates.cpp`
  `CoordinateMetadata::create`, 131-159, through
  `AuthorityFactory::getPointMotionOperationsFor`, `factory.cpp` 10573). That
  lookup needs `createGeodeticCRSFromDatum` (part of identification) and point
  motion operations (Phase 2). Until then the catalog refuses an epoch on a
  static CRS. `create_with_epoch_allowing_point_motion` takes the answer of that
  lookup once it exists.
- A `text_definition` is read with `UserInputReader` and the same catalog, as
  upstream reads it with `createFromUserInput`.

## 4. Text formats

- **WKT** is read in two steps. `WktNode::parse` makes a plain tree and knows
  nothing about CRS objects. `wkt::reader` turns the tree into objects. At most 16
  levels may be nested, as in upstream. Errors give the byte position.
- The strict reader, which is the default, refuses small problems. Otherwise they
  become warnings. Upstream checks the order and number of all nodes with a second,
  generated parser. `wkt/grammar.rs` does the same with the rules of its two
  Bison grammars, which are copied to `wkt/grammar/`. When upstream changes a
  grammar, copy its rules again. `WktReader::read_with_report` is upstream's
  `proj_create_from_wkt`: it also gives the grammar error of a reader that is not
  strict, and the problems of the parameters.
- Two small differences for damaged texts: upstream's fast path for short numbers
  accepts two decimal points, as in `.1.0`, and this reader does not. Text after
  the end of the object gives a warning here.
- Not part of the WKT reader in this phase: concatenated operations, point motion
  operations, and methods named `PROJ-based operation method` (2). A conversion
  named `Inverse of ...` stays a plain conversion.
- The identifier of an object has an authority only if the text has a `CITATION`.
- Quotes inside a quoted text are doubled. `docs/design/lean` proves that reading
  a quoted text returns the original.
- `WktReader` and `ProjJsonReader` take an optional `NameCatalog`
  (`with_catalog`). It gives official names for Esri and WKT 1 names, ensemble
  members, axes that the text leaves out, interpolation CRSs, and the sign of
  `TOWGS84` rotations. A missing object is ignored; a database that fails is an
  error. Without a catalog the readers use only the text. `WktOptions::with_source`
  and `ProjJsonOptions::with_source` give the writers a catalog, for names that
  only the database knows.
- `user_input::UserInputReader` is upstream's `createFromUserInput`;
  `Context::create_from_user_input` gives it the catalog and the settings.
  Coordinate operations are read by code, URN, and name. A URN that joins
  operations (`urn:ogc:def:coordinateOperation,...`), and an epoch on a static
  CRS with point motion operations, need Phase 2.
- **PROJ strings** are read in two steps too. `ProjString` splits the text into
  steps, and `proj_string::reader` makes the CRS.
- Upstream creates the operation before it reads the CRS, and so finds wrong values.
  `reader/setup.rs` has the checks that all operations share. The checks inside one
  projection, such as a wrong height of `+proj=geos`, come with the projections (2).
  Until then this reader accepts some strings that upstream refuses.
- The parameters that one operation reads are in `reader/operations.rs`. A single
  step drops all others, as upstream does.
- A PROJ string in the `EXTENSION["PROJ4", ...]` of WKT 1 gives the conversion, as in
  upstream. The WKT 1 writer of GDAL adds this node back, and also adds one for
  projections that WKT 1 cannot describe (`proj_string/writer/extension.rs`).
- `+init=epsg:` and `+init=IGNF:` need the PROJ4 init rules. An init file with that
  name in the search paths comes before the catalog. `ProjStringReader` takes an
  optional `Catalog` and `Settings`; `Context::read_proj_string` gives both.
  Differences from upstream: init files are not searched in a user folder unless
  it is a search path, `~` is not expanded, and nothing is cached or downloaded.
- `cargo xtask gen-reference` asks upstream about the PROJ strings of its unit tests
  and of `tests/data/text_samples.txt`. `text_samples.rs` compares the answers.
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
The sort is stable: rows with equal keys keep the order of the database, the
main database first, then each additional one, each by `rowid`. Tables without
a key keep that database order for all rows. `SqliteRows` reads tables that
have a `rowid` with `ORDER BY rowid`; the 31 `WITHOUT ROWID` tables have unique
keys. `CompactRows` keeps the order of its file, whose writer stored the same
order. `rows_by` gives table order: index entries with equal keys stay ordered
by row number.

### 5.2 Compact file, format version 2

All numbers are little-endian. Offsets count from the start of the file.

| Part | Contents |
| --- | --- |
| Header, 128 bytes | magic `PROJRSC\0`; format version `u32`; table count `u32`; index count `u32`; padding `u32`; file length `u64`; string area offset and length `u64` each; directory offset `u64`; SQL MD5, 16 bytes; SHA-256 of all other bytes of the file, 32 bytes; zeros |
| Directory | Per table: id `u32`, column count `u32`, row count `u64`, offset `u64`. Per index: id `u32`, padding `u32`, entry count `u64`, offset `u64` |
| Tables | Rows in key order, with rows of equal keys in database order. One cell is a tag byte (0 null, 1 integer, 2 real, 3 text) and 8 bytes: `i64`, `f64` bits, or text offset `u32` and length `u32` |
| Indexes | Row numbers `u32`, sorted by the index columns, then by row number |
| String area | UTF-8 text, each different text stored once, in order of first use |

The EPSG version is a row of the `metadata` table. Opening checks the magic,
version, length, checksum, that every part lies inside the file, that text is
UTF-8, and that rows and indexes are sorted. A read after that cannot leave the
file, and still returns an error instead of panicking if a check was wrong.

### 5.3 Finding the catalog

`docs/design/quint/catalog_lookup.qnt` is the model for these rules.

1. An explicit path is used alone. If it is missing or damaged, that is an error.
2. Otherwise the file finder is asked for `proj.db` and then for
   `projrs.catalog`. A path that it gives is tried, and replaces the search paths
   for that name, also if nothing is there (`pj_open_lib_internal`).
3. Then each search path is tried in order, for the names that the finder did not
   answer. In one path, `proj.db` is tried before `projrs.catalog`. Without the
   `sqlite` feature, `proj.db` is ignored.
4. The first file that exists is used. If it is damaged, or the file system
   cannot say whether it exists, that is an error: a later file could have
   different data, and the user would not notice.
5. If no file exists, the embedded copy is used, if it was built in.
6. Otherwise lookups return `Error::CatalogUnavailable`.

The search happens once, at the first lookup. Clones of a `Context` share the
result. The Quint model has no finder; without one, it describes the whole
search.

### 5.4 Search

`ObjectCatalog::search(authority)` gives a `Search`. An empty authority means
all. It was compared with upstream on 31,507 questions: all names and aliases,
their parts, areas, bodies, and lists. These points are different or easy to
get wrong:

- A name search gives identifiers and names. Objects are built only when asked
  for.
- `_` and `%` in names of areas are wildcards, as in SQL. `_` is one character,
  not one byte, and only ASCII letters ignore case.
- The CRS list merges all versions of an authority such as `IAU`, as upstream's
  C function does. The C++ function does not.
- Upstream reads limits of areas and factors of units with 15 digits. Here they
  keep their full precision, so the last digits can differ.
- Upstream gives a transformation with a replaced grid name the authority
  `DERIVED_FROM(...)`. This changes the order of 29 results in the comparison.
  The search does not replace grid names; only the operation builder does.

`ObjectCatalog::coordinate_operation` builds an operation as data, as upstream's
`createCoordinateOperation` does. Grid names are replaced only if the caller
asks for it. All operations of the database were compared with upstream: names,
identifiers, remarks, scopes, areas, CRS names, accuracies, methods, parameters,
and steps are equal. A conversion used backwards can keep its data as
`CoordinateOperation::Inverse`; Phase 2 computes such an operation in the other
direction.

### 5.5 Connection pool

`connection_pool.qnt` is the model. A connection is in the pool or with one user,
never both. The pool opens connections on demand up to a limit and then waits.
`Pool::with` gives a connection to a closure and takes it back afterwards, also
after an error or a panic. A guard object would need unsafe code or a panic.

### 5.6 Insert statements

`insert_session.qnt` is the model. `Context::insert_session()` returns an owned
`InsertSession`, so upstream's errors for starting twice or not starting cannot
happen. The session remembers the objects it wrote, reuses them, and never gives
out the same code twice. It works on rows, so it needs no SQLite.

### 5.7 Files

`FileSystem` stands for upstream's `PROJ_FILE_API`. An open file is `Read`,
`Write`, and `Seek`, and closes when dropped; the trait has `open`, `exists`,
`create_dir`, `remove_file`, `rename`, and `read` (a whole file). Only `open`
and `exists` must be written. The other three say that the files are read only.
The trait is `Send + Sync`, and every open file is a separate value. The default
is `StdFileSystem`. It is set with `ContextBuilder::file_system` and kept in
`Settings`, so that readers in `projrs-core` and later the grid code get it.

The file finder is a setting of its own (`ContextBuilder::file_finder`), not a
method of the trait. Upstream sets and removes the two separately, and a caller
who only wants to say where files are should not have to write all file
operations. Any `Fn(&str) -> Option<PathBuf>` is a finder.

Phase 1 reads these through the two:

| File | Finder | File system |
| --- | --- | --- |
| `proj.db` on the finder or the search paths | yes | only `exists` |
| `projrs.catalog` | yes | `exists`, `read` |
| Explicit database path | no | `exists`; `read` without `sqlite` |
| Auxiliary databases | no | no |
| Init files of `+init=` | yes | `read` |

`proj.ini` is not read: it has no settings of this phase. `Context::from_env`
looks for the `share/proj` folder with `std`, before a file system can be set.

**A custom file system and `proj.db`.** `SQLite` opens its files itself, as in
upstream, where `FileManager` only finds `proj.db` and `sqlite3_open_v2` reads
it. The file system decides which path is found. `SQLite` must be able to open
the same path: either it is a real file, or the caller registers an `SQLite` VFS
and names it with `ContextBuilder::sqlite_vfs`. Otherwise opening fails, and the
search does not go on. Files that exist only in a custom file system can be a
`projrs.catalog`, which needs no `SQLite`.

Later phases add:

- Phase 2: the other resource files that operations read through the same
  finder and search paths, such as the data files of `+init=` pipelines, and
  upstream's cache of found names if lookups repeat.
- Phase 3: grids read with `open` and `Seek`; the chunk cache and downloads use
  `Access::Update` and `Access::Create`, `create_dir`, `remove_file`, and
  `rename`; `proj.ini`; the user writable folder; remote names (`http://`),
  which upstream does not send to the file API; the database fallback for old
  and new grid names. Memory mapping needs a real file, so it cannot be used
  with a custom file system.

### 5.8 Embedded catalog

With `embedded-db`, the package `projrs-data` compiles the compact catalog into
the binary. `Context` reads the bytes in place, without a copy.

The data file is not in Git. `cargo xtask build-db` writes it to
`crates/projrs-data/data/`, `cargo xtask check` runs that first, and the build
script of `projrs-data` stops with the name of the command if the file is not
there. The crate is empty without its feature `catalog`, so builds without
`embedded-db` need no file. The published package contains the file, so it
builds without `PROJ/` and without network. Publish it with
`cargo package -p projrs-data --features catalog`, which fails without the file.

Other methods, and why not:

- A path in an environment variable: a user of the published crate would have to
  make the file, from sources that the crate does not have.
- The file inside the package `projrs`: every user would download it, also
  without the feature.
- The file in Git: 13.9 MB of generated data for each EPSG update.

Measured on 2026-12-22 (EPSG v13.111):

| What | Size |
| --- | --- |
| `projrs.catalog` | 13,858,358 bytes |
| with `gzip -9` | 1,630,455 bytes |
| with `xz -9` | 974,684 bytes |
| package `projrs-data` | 1,630,794 bytes (limit of crates.io: 10 MB) |

Opening does the same checks as for a file: about 27 ms in a release build on
x86-64 with SHA instructions, of which SHA-256 is about 6 ms and the checks of
rows and indexes are the rest. It happens once per `Context`, at the first
lookup. Skipping the checks for the embedded bytes is possible, because every
later read checks its bounds, but is not done.

## 6. Errors

| Enum | Crate | Cases |
| --- | --- | --- |
| `CoreError` | core | Invalid parameters, bounding box, datum ensemble, coordinate system, or compound CRS; unknown method; unsuitable transformation; export not possible in this format |
| `ParseError` | core | Format, byte position, and a `ParseErrorKind` |
| `CatalogError` | core | `NotFound { id }`, `WrongKind { id, expected }`, `Invalid { id, .. }`, `Source(Box<dyn Error>)` |
| `DatabaseError` | db | `Open`, `UnsupportedLayout`, `MissingLayout`, `Query`, `Structure`, `InvalidKey`, `UnknownTable`, `InvalidArea`, `NoMatch`, `SeveralMatches`; with the compact file also `Damaged { part }`, `UnsupportedFormat`, and `TooLarge` |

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
5. **Round trips.** `crates/projrs-core/tests/round_trips.rs` writes random
   CRSs, reads them, and writes them again, for each format.
   `damaged_texts.rs` gives every reader random, damaged, and very long texts.
   The normal test run uses 256 fixed cases each. This command runs 100,000 new
   random cases each, the formats at the same time:

   ```sh
   PROPTEST_CASES=100000 cargo nextest run --release -p projrs-core \
       --test round_trips --test damaged_texts
   ```

   A failure prints the case. Keep a fixed one as a small test, such as in
   `round_trip_cases.rs`; no `proptest-regressions` files are written. What a
   format cannot hold, or loses in upstream too, is in
   `tests/crs_round_trip/limits.rs` and `losses.rs`.

## 9. Changes to `docs/DESIGN.md`

| Section | Change | Reason |
| --- | --- | --- |
| 2.1 | Method, parameter, and ESRI name tables move from `projrs_ops::method` to `projrs_core::conversion` | A projected CRS contains its conversion, and `projrs-core` cannot depend on `projrs-ops` |
| 2.1 | `BoundCrs` holds a `Transformation` from `projrs_core::conversion` | Same |
| 6.1 | A damaged file stops the lookup | Not stated before |
| 3.1, 3.2 | New package `projrs-data` | Holds the data of `embedded-db` (section 5.8) |
| 6.1 | The file finder comes before the search paths | As upstream (section 5.3) |
| 6.1 | `pseudo_area_from_swne` is a Rust function in `projrs_db::search` and `intersects_bbox` is `GeographicBoundingBox::intersects`, not SQL functions | Search is shared by both catalogs |
