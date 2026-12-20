# Provenance

projrs is derived from PROJ. This file records where ported code and test data
come from. `cargo xtask lint-source` checks it.

## Upstream snapshot

| Field | Value |
| --- | --- |
| Project | PROJ, https://github.com/OSGeo/PROJ |
| Commit | `be5018c6` |
| Version | 9.10.0 (development) |
| Location | `PROJ/`, unmodified |
| Git tree in this repository | `d5708b1eb319fe7eed4a41afcae1ab0ce4f640a561dd858d4b9396726940ae1b` |
| License | MIT, see `PROJ/COPYING` |

## Ported source files

Copyright holders are those named in the header of each upstream file. Files
without a notice fall under `PROJ/COPYING`.

| Rust file | Upstream file | Notes |
| --- | --- | --- |
| `crates/projrs-core/src/ellipsoid.rs` | `PROJ/src/ell_set.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/latitudes.cpp` | © 2025 Javier Jimenez Shaw. Series from C. F. F. Karney (2024). |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/mlfn.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/msfn.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/tsfn.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/phi2.cpp` | Algorithm from GeographicLib, C. F. F. Karney |
| `crates/projrs-core/src/conversion/codes.rs` | `PROJ/src/proj_constants.h` | © 2018 Even Rouault. EPSG codes. |
| `crates/projrs-core/src/conversion/equivalence.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/esri_table.rs` | `PROJ/src/iso19111/operation/esriparammappings.cpp` | © 2019 Even Rouault. Method and parameter names. |
| `crates/projrs-core/src/conversion/mapping.rs` | `PROJ/src/iso19111/operation/parammappings.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/mapping.rs` | `PROJ/src/iso19111/operation/esriparammappings.cpp` | © 2019 Even Rouault. |
| `crates/projrs-core/src/conversion/mapping.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/mapping_table.rs` | `PROJ/src/iso19111/operation/parammappings.cpp` | © 2018 Even Rouault. Method and parameter names. |
| `crates/projrs-core/src/conversion/mod.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/mod.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/other_method.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/parameter.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/parameter.rs` | `PROJ/src/iso19111/operation/parametervalue.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/parameter.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/conversion/transformation.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/axis_order.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/bound.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/change.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/compound.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/dimension.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/equivalence.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/geodetic.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/mod.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/other.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/projected.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/crs/vertical.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/coordinate_system.rs` | `PROJ/src/iso19111/coordinatesystem.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/coordinate_system.rs` | `PROJ/src/iso19111/static.cpp` | © 2018 Even Rouault. Axis names and directions. |
| `crates/projrs-core/src/datum/mod.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/datum/alias.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/datum/ellipsoid.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/datum/ellipsoid_table.rs` | `PROJ/src/ellps.cpp` | |
| `crates/projrs-core/src/datum/ensemble.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/datum/prime_meridian.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/datum/prime_meridian.rs` | `PROJ/src/datums.cpp` | © 2000 Frank Warmerdam. Prime meridians. |
| `crates/projrs-core/src/metadata/extent.rs` | `PROJ/src/iso19111/metadata.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/metadata/identifier.rs` | `PROJ/src/iso19111/metadata.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/metadata/name.rs` | `PROJ/src/iso19111/metadata.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/number_format.rs` | `PROJ/src/iso19111/internal.cpp` | © 2018 Even Rouault. `toString`. |
| `crates/projrs-core/src/object.rs` | `PROJ/src/iso19111/common.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/sexagesimal.rs` | `PROJ/src/dmstor.cpp` | |
| `crates/projrs-core/src/proj_string/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/proj_string/steps.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `Step`, `PROJStringSyntaxParser`. |
| `crates/projrs-core/src/proj_string/steps.rs` | `PROJ/src/internal.cpp` | © 2016, 2017, 2018, Thomas Knudsen/SDFE. `pj_chomp`, `pj_shrink`, `pj_trim_argc`, `pj_trim_argv`, `unquote_string`, `pj_double_quote_string_param_if_needed`. |
| `crates/projrs-core/src/unit.rs` | `PROJ/src/iso19111/common.cpp` | © 2018 Even Rouault. `UnitOfMeasure` and `Measure`. |
| `crates/projrs-core/src/unit.rs` | `PROJ/src/iso19111/static.cpp` | © 2018 Even Rouault. Unit constants. |
| `crates/projrs-core/src/unit.rs` | `PROJ/src/units.cpp` | Linear and angular unit tables. |
| `crates/projrs-core/src/projjson/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/options.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/reader/crs.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/reader/datum.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/reader/member.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/reader/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/reader/operation.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/crs.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/datum.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/datum.rs` | `PROJ/src/iso19111/coordinatesystem.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/mod.rs` | `PROJ/src/iso19111/common.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/mod.rs` | `PROJ/src/iso19111/metadata.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/mod.rs` | `PROJ/src/proj_json_streaming_writer.cpp` | © 2019, Even Rouault <even.rouault at spatialys.com> |
| `crates/projrs-core/src/projjson/writer/operation.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/operation.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/operation.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/node.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `WKTNode`. |
| `crates/projrs-core/src/proj_string/web_mercator.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. `createPROJExtensionFromCustomProj`, web Mercator. |
| `crates/projrs-core/src/wkt/dialect.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `guessDialect`. |
| `crates/projrs-core/src/wkt/dialect.rs` | `PROJ/src/iso19111/static.cpp` | © 2018 Even Rouault. Keywords. |
| `crates/projrs-core/src/wkt/options.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `WKTFormatter` settings. |
| `crates/projrs-core/src/wkt/reader/coordinate_system.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/crs.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/datum.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/datum.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/operation.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/operation.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/projection.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/reader/property.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/conversion.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/conversion.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/conversion.rs` | `PROJ/src/iso19111/operation/parametervalue.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/conversion.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/crs.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/datum.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/datum.rs` | `PROJ/src/iso19111/coordinatesystem.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/mod.rs` | `PROJ/src/iso19111/common.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/mod.rs` | `PROJ/src/iso19111/metadata.cpp` | © 2018 Even Rouault. |
| `crates/projrs-db/src/row.rs` | `PROJ/data/sql/proj_db_table_defs.sql` | Table and column names |
| `crates/projrs-db/src/sqlite.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Opening, layout check, additional databases. |
| `crates/projrs-ops/src/projection/frame.rs` | `PROJ/src/fwd.cpp` | © 2000 Frank Warmerdam, © 2018 Thomas Knudsen / SDFE |
| `crates/projrs-ops/src/projection/frame.rs` | `PROJ/src/inv.cpp` | © 2000 Frank Warmerdam, © 2018 Thomas Knudsen / SDFE |
| `crates/projrs-ops/src/projection/frame.rs` | `PROJ/src/adjlon.cpp` | |
| `crates/projrs-ops/src/projection/lcc.rs` | `PROJ/src/projections/lcc.cpp` | |
| `crates/projrs-ops/src/projection/merc.rs` | `PROJ/src/projections/merc.cpp` | |
| `crates/projrs-ops/src/projection/tmerc.rs` | `PROJ/src/projections/tmerc.cpp` | Poder/Engsager part based on code by K. Poder and K. Engsager, used upstream by permission of KMS, Denmark |
| `xtask/src/build_db.rs` | `PROJ/data/generate_proj_db.cmake` | |

## Ported tests

| Rust file | Upstream file | Notes |
| --- | --- | --- |
| `crates/projrs-core/tests/projjson.rs` | `PROJ/test/unit/test_datum.cpp`, `test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_node.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/string_parsing_upstream.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. Syntax-level cases from `io.wkt_parsing`, `io.projparse_longlat_title`, and `io.projparse_init`. |
| `crates/projrs-core/tests/wkt_reader.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_writer.rs` | `PROJ/test/unit/test_crs.cpp`, `test_datum.cpp`, `test_c_api.cpp` | © 2018 Even Rouault. |
| `tests/data/reference/text/` | `PROJ/test/unit/*.cpp` | © 2018 Even Rouault. The WKT and PROJJSON texts of the tests. |
| `crates/projrs-core/tests/string_parsing_upstream.rs` | `PROJ/test/unit/gie_self_tests.cpp` | © 2017 Thomas Knudsen, © 2017 SDFE. `pj_shrink` normalization from `gie.info_functions`. |

## Test data

| Files | Origin |
| --- | --- |
| `tests/data/reference/*.txt` | Output of the upstream snapshot, made by `cargo xtask gen-reference` from `tests/equivalence/cases/`. `tests/data/MANIFEST.json` records the compiler, glibc, and file hashes. |
