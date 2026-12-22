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
| `crates/projrs-core/src/conversion/validate.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/identification/mod.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Rules, confidence, and catalog interface of identify. |
| `crates/projrs-core/src/identification/mod.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Candidate searches of identify. |
| `crates/projrs-core/tests/identify.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Identify without a catalog. |
| `crates/projrs-core/tests/identify.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Identify without a catalog. |
| `crates/projrs-db/tests/identify.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Identify with a catalog. |
| `crates/projrs-db/tests/identify.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Identify with a catalog. |
| `crates/projrs-db/tests/identify.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Identify with a catalog. |
| `crates/projrs-db/tests/identify.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Identify with a catalog. |
| `crates/projrs-db/tests/identify_compound.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Identify of compound and bound CRSs. |
| `crates/projrs-db/tests/identify_projected.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Identify of projected CRSs. |
| `crates/projrs-core/src/identification/geodetic.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Geodetic identify. |
| `crates/projrs-core/src/identification/vertical.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Vertical identify. |
| `crates/projrs-core/src/identification/projected.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Projected identify. |
| `crates/projrs-core/src/identification/compound.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Compound identify. |
| `crates/projrs-core/src/identification/bound.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Bound identify without the operation search. |
| `crates/projrs-core/src/identification/crs.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Identify of any kind. |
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
| `crates/projrs-core/src/proj_string/reader/axes.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Axes of PROJ strings. |
| `crates/projrs-core/src/proj_string/reader/datum.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `buildDatum`, `buildPrimeMeridian`, ellipsoids. |
| `crates/projrs-core/src/proj_string/reader/geodetic.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `buildGeodeticCRS`, `buildGeocentricCRS`, `buildBoundOrCompoundCRSIfNeeded`. |
| `crates/projrs-core/src/proj_string/reader/init.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `+init=` in `createFromPROJString`, and codes in `createFromUserInput`. |
| `crates/projrs-core/src/proj_string/reader/init.rs` | `PROJ/src/init.cpp` | © 1995 Gerald Evenden, © 2002 Frank Warmerdam. `get_init_string`. |
| `crates/projrs-core/src/proj_string/reader/init.rs` | `PROJ/src/param.cpp` | © 1995 Gerald Evenden. `pj_mkparam_ws`. |
| `crates/projrs-core/src/proj_string/reader/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `createFromPROJString`. |
| `crates/projrs-core/src/proj_string/reader/operations.rs` | `PROJ/src/pj_list.h` | Names of operations, and the parameters that each one reads. |
| `crates/projrs-core/src/proj_string/reader/parameters.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Values of steps. |
| `crates/projrs-core/src/proj_string/reader/projected.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `buildProjectedCRS`. |
| `crates/projrs-core/src/proj_string/reader/setup.rs` | `PROJ/src/create.cpp` | Order of the checks. |
| `crates/projrs-core/src/proj_string/reader/setup.rs` | `PROJ/src/datum_set.cpp` | Checks of datums. |
| `crates/projrs-core/src/proj_string/reader/setup.rs` | `PROJ/src/ell_set.cpp` | Checks of ellipsoids. |
| `crates/projrs-core/src/proj_string/reader/setup.rs` | `PROJ/src/init.cpp` | Checks of general parameters. |
| `crates/projrs-core/src/proj_string/reader/units.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `buildUnit` and units of steps. |
| `crates/projrs-core/src/proj_string/steps.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `Step`, `PROJStringSyntaxParser`. |
| `crates/projrs-core/src/proj_string/writer/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `PROJStringFormatter`, options. |
| `crates/projrs-core/src/proj_string/writer/formatter.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `PROJStringFormatter` steps and rendering. |
| `crates/projrs-core/src/proj_string/writer/generic.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Generic conversion export. |
| `crates/projrs-core/src/proj_string/writer/simplify.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `PROJStringFormatter::toString` merges. |
| `crates/projrs-core/src/proj_string/writer/shorten.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `PROJStringFormatter::toString` grid shifts. |
| `crates/projrs-core/src/proj_string/writer/datum.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. Ellipsoid and prime meridian export. |
| `crates/projrs-core/src/proj_string/writer/crs.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. CRS export. |
| `crates/projrs-core/src/proj_string/writer/conversion.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Conversion export. |
| `crates/projrs-core/src/proj_string/writer/conversion.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Grid names. |
| `crates/projrs-core/src/proj_string/writer/conversion.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. TOWGS84 and grids. |
| `crates/projrs-core/src/proj_string/writer/mapped.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Mapped parameters. |
| `crates/projrs-core/src/proj_string/writer/helmert.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Helmert merges. |
| `crates/projrs-core/src/proj_string/writer/linked.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Linked conversion export. |
| `crates/projrs-core/src/proj_string/writer/linked.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Grid names. |
| `crates/projrs-core/src/proj_string/writer/linked.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. TOWGS84 and grids. |
| `crates/projrs-core/src/proj_string/writer/extension.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. `addWKTExtensionNode`. |
| `crates/projrs-core/src/proj_string/writer/units.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Unit and axis export. |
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
| `crates/projrs-core/src/coordinate_metadata.rs` | `PROJ/src/iso19111/coordinates.cpp` | © 2023 Even Rouault. No PROJ string export, as upstream has none. |
| `crates/projrs-core/src/error.rs` | `PROJ/src/iso19111/coordinates.cpp` | © 2023 Even Rouault. `MissingEpoch`, `UnexpectedEpoch`. |
| `crates/projrs-core/src/file_system.rs` | `PROJ/src/filemanager.cpp` | `PROJ_FILE_API` as a trait, the file finder. © 2019 Even Rouault. |
| `crates/projrs-core/src/file_system.rs` | `PROJ/src/proj.h` | Open modes and callbacks. |
| `crates/projrs-core/src/settings.rs` | `PROJ/src/ctx.cpp` | Settings and search paths. |
| `crates/projrs-core/src/settings.rs` | `PROJ/src/filemanager.cpp` | Search paths, path lists, `proj.ini` lines, user writable directory. © 2019 Even Rouault. |
| `crates/projrs-core/src/settings.rs` | `PROJ/data/proj.ini` | Line shapes only: no key is a setting of this phase. |
| `crates/projrs-core/src/wkt/reader/coordinate_metadata.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/wkt/writer/coordinate_metadata.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/reader/coordinate_metadata.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/projjson/writer/coordinate_metadata.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. |
| `crates/projrs/src/context.rs` | `PROJ/src/ctx.cpp` | Single-lookup catalog search. |
| `crates/projrs/src/context.rs` | `PROJ/src/filemanager.cpp` | Search order. © 2019 Even Rouault. |
| `crates/projrs/tests/context_catalog.rs` | `PROJ/src/ctx.cpp`, `PROJ/src/iso19111/factory.cpp`, `PROJ/test/unit/test_c_api.cpp` | Context gives catalog and search access over opened rows. `CApi.use_proj4_init_rules*`. |
| `crates/projrs-db/src/row.rs` | `PROJ/data/sql/proj_db_table_defs.sql` | Table and column names |
| `crates/projrs-db/src/sqlite.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Opening, layout check, additional databases. |
| `crates/projrs-core/src/catalog.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Catalog, authority codes, object kinds. |
| `crates/projrs-db/src/object_builder/mod.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Row to object catalog, caches, versioned names. |
| `crates/projrs-db/src/object_builder/base.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Extents, units, prime meridians, ellipsoids. |
| `crates/projrs-db/src/object_builder/datum.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Datums and datum ensembles. |
| `crates/projrs-db/src/object_builder/system.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Coordinate systems and conversions. |
| `crates/projrs-db/src/object_builder/crs.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Geodetic, vertical, and engineering CRSs. |
| `crates/projrs-db/src/object_builder/projected.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Projected, derived, and compound CRSs. |
| `crates/projrs-db/src/object_builder/meta.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Coordinate metadata, objects, versioned names. |
| `crates/projrs-db/src/object_builder/source.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. CrsSource and AliasSource on rows. |
| `crates/projrs-db/src/search/mod.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. The factory of one authority. |
| `crates/projrs-db/src/search/aliases.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Aliases, official names, replacements, allowed authorities. |
| `crates/projrs-db/src/search/candidates.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Candidate entries for identify. |
| `crates/projrs-db/src/search/candidates_projected.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Projected candidates for identify. |
| `crates/projrs-db/src/identify.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Catalog view for identify. |
| `crates/projrs-db/src/identify.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Catalog view for identify. |
| `crates/projrs-db/src/search/codes.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Codes, descriptions, geoid models. |
| `crates/projrs-db/src/search/crs_list.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. List of CRSs. |
| `crates/projrs-db/src/search/crs_list.rs` | `PROJ/src/iso19111/c_api.cpp` | © 2018 Even Rouault. Filters and merging of versions. |
| `crates/projrs-db/src/search/lists.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Authorities, metadata, units, bodies, areas. |
| `crates/projrs-db/src/search/names.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Search by name. |
| `crates/projrs-db/src/search/text.rs` | `PROJ/src/iso19111/internal.cpp` | © 2018 Even Rouault. Name patterns. |
| `crates/projrs-db/src/search/versions.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Versioned authorities. |
| `crates/projrs-db/src/insert/mod.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Object kinds and insert entry point. |
| `crates/projrs-db/src/insert/session.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Insert session rows over a row source. |
| `crates/projrs-db/src/insert/format.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Statement formatting. |
| `crates/projrs-db/src/insert/codes.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Suggested and free codes. |
| `crates/projrs-db/src/insert/identify.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Finding objects before insert. |
| `crates/projrs-db/src/insert/objects.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Prime meridians, ellipsoids, usages, top function. |
| `crates/projrs-db/src/insert/datum.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Datums and datum ensembles. |
| `crates/projrs-db/src/insert/units_cs.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Units and coordinate systems. |
| `crates/projrs-db/src/insert/crs.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Geodetic and projected CRSs. |
| `crates/projrs-db/src/insert/vertical.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Vertical CRSs. |
| `crates/projrs-db/src/insert/compound.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Compound CRSs. |
| `crates/projrs-db/src/insert/conversion.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Conversions. |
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
| `crates/projrs-core/tests/round_trip_cases.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Expected texts of upstream's library. |
| `crates/projrs-core/tests/round_trip_cases.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. Expected texts of upstream's library. |
| `crates/projrs-core/tests/crs_round_trip/limits.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. What a format cannot hold. |
| `crates/projrs-core/tests/crs_round_trip/limits.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. What a format cannot hold. |
| `crates/projrs-core/tests/crs_round_trip/limits.rs` | `PROJ/src/wkt2_grammar.y` | © 2018 Even Rouault. What a format cannot hold. |
| `crates/projrs-core/tests/projjson.rs` | `PROJ/test/unit/test_datum.cpp`, `test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_node.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/string_parsing_upstream.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. Syntax-level cases from `io.wkt_parsing`, `io.projparse_longlat_title`, and `io.projparse_init`. |
| `crates/projrs-core/tests/coordinate_metadata.rs` | `PROJ/test/unit/test_coordinates.cpp` | © 2023 Even Rouault. |
| `crates/projrs-core/tests/settings.rs` | `PROJ/test/unit/test_c_api.cpp` | Search paths and `proj.ini` lines. |
| `crates/projrs/tests/catalog_lookup.rs` | `PROJ/test/unit/test_c_api.cpp` | Context, database path, and database metadata tests. Search steps replay `docs/design/quint/catalog_lookup.qnt`. |
| `crates/projrs/tests/from_env.rs` | `PROJ/src/filemanager.cpp` | Environment rules: search paths, user writable directory. © 2019 Even Rouault. |
| `crates/projrs/tests/from_env.rs` | `PROJ/src/ctx.cpp` | Environment rules: `PROJ_USE_PROJ4_INIT_RULES`. |
| `crates/projrs/tests/from_env.rs` | `PROJ/src/iso19111/factory.cpp` | Environment rules: `PROJ_AUX_DB`. © 2018 Even Rouault. |
| `crates/projrs/tests/data/mini-proj.db` | `PROJ/data/sql/` | Tiny fixture with a `metadata` table for the catalog tests. |
| `crates/projrs/tests/data/mini-aux.db` | `PROJ/data/sql/` | Tiny auxiliary fixture for the catalog tests. |
| `crates/projrs-core/tests/wkt_reader.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_reader_upstream.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/proj_string_reader_upstream.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_writer.rs` | `PROJ/test/unit/test_crs.cpp`, `test_datum.cpp`, `test_c_api.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_extension_upstream.rs` | `PROJ/test/unit/test_crs.cpp`, `test_io.cpp` | © 2018 Even Rouault. `EXTENSION` nodes of WKT 1. |
| `crates/projrs-db/tests/proj_string_init.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. `io.projparse_init`. |
| `crates/projrs-core/tests/proj_string_writer.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. `io.projstringformatter*`. |
| `crates/projrs-core/tests/proj_string_writer_crs.rs` | `PROJ/test/unit/test_crs.cpp`, `test_datum.cpp` | © 2018 Even Rouault. PROJ string exports. |
| `tests/data/reference/text/` | `PROJ/test/unit/*.cpp` | © 2018 Even Rouault. The WKT and PROJJSON texts of the tests. |
| `crates/projrs-core/tests/string_parsing_upstream.rs` | `PROJ/test/unit/gie_self_tests.cpp` | © 2017 Thomas Knudsen, © 2017 SDFE. `pj_shrink` normalization from `gie.info_functions`. |
| `crates/projrs-db/tests/catalog.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Object tests of the factory. |
| `crates/projrs-db/tests/search.rs` | `PROJ/test/unit/test_factory.cpp`, `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Lists and search by name. |
| `crates/projrs-db/tests/object_builder.rs` | `PROJ/test/unit/test_factory.cpp`, `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Every current EPSG CRS against the reference hashes. |
| `crates/projrs-core/src/crs/build.rs` | `PROJ/src/iso19111/c_api.cpp` | © 2018 Even Rouault. Making CRSs from CRSs. |
| `crates/projrs-core/src/crs/build.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Making CRSs from CRSs. |
| `crates/projrs-core/src/crs/build.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. Geoid grid transformation. |
| `crates/projrs-core/src/object.rs` | `PROJ/src/iso19111/c_api.cpp` | © 2018 Even Rouault. Names marked as deprecated. |
| `crates/projrs-core/src/datum/mod.rs` | `PROJ/src/iso19111/c_api.cpp` | © 2018 Even Rouault. Celestial body of a datum. |
| `crates/projrs-db/src/search/grids.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Grid records. |
| `crates/projrs-db/src/object_builder/datum_name.rs` | `PROJ/src/iso19111/c_api.cpp` | © 2018 Even Rouault. Official datum names. |
| `crates/projrs-core/tests/c_api/mod.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |
| `crates/projrs-core/tests/c_api_text/mod.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |
| `crates/projrs-core/tests/c_api_inspect.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |
| `crates/projrs-core/tests/c_api_build.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |
| `crates/projrs-db/tests/c_api_text/mod.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |
| `crates/projrs-db/tests/c_api_objects.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |
| `crates/projrs-db/tests/c_api_build.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |
| `crates/projrs-db/tests/c_api_database.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. C API tests of objects. |

## Test data

| Files | Origin |
| --- | --- |
| `tests/data/reference/*.txt` | Output of the upstream snapshot, made by `cargo xtask gen-reference` from `tests/equivalence/cases/`. `tests/data/MANIFEST.json` records the compiler, glibc, and file hashes. |

| `crates/projrs-db/tests/insert_statements.rs` | `PROJ/test/unit/test_factory.cpp`, `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Model replay, upstream `objectInsertion` blocks with exact SQL, and SQLite round trips. |
| `crates/projrs-core/src/catalog/names.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. What reading a text asks of a catalog. |
| `crates/projrs-core/src/catalog/lookup.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Catalog answers while a text is read. |
| `crates/projrs-core/src/wkt/reader/catalog.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Uses of the database in `WKTParser`. |
| `crates/projrs-core/src/projjson/reader/catalog.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Uses of the database in `JSONParser`. |
| `crates/projrs-core/src/user_input/mod.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `createFromUserInput`. |
| `crates/projrs-core/src/user_input/codes.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Codes in `createFromUserInput`. |
| `crates/projrs-core/src/user_input/names.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Name search of `createFromUserInput`. |
| `crates/projrs-core/src/user_input/urn.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. URNs and URLs. |
| `crates/projrs-core/src/user_input/wms.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. `importFromWMSAUTO`. |
| `crates/projrs-db/src/object_builder/names.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Name lookups of the parsers, and `toWGS84AutocorrectWrongValues`. |
| `crates/projrs-db/tests/identify_projected_wkt.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Identify of WKT read with the catalog. |
| `crates/projrs-db/tests/wkt_database_names.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. WKT read with the catalog. |
| `crates/projrs-db/tests/wkt_database_crs.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. WKT read with the catalog. |
| `crates/projrs-db/tests/wkt_database_esri.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. WKT read with the catalog. |
| `crates/projrs-db/tests/user_input.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. `io.createFromUserInput`. |
| `crates/projrs-db/tests/user_input_more.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. `createFromUserInput` and `json_import` tests. |
| `crates/projrs-core/src/crs/source.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. What the writers look up. |
| `crates/projrs-core/src/crs/source.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. What the writers look up. |
| `crates/projrs-core/src/wkt/writer/esri.rs` | `PROJ/src/iso19111/io.cpp` | © 2018 Even Rouault. Names and definitions of Esri from a catalog. |
| `crates/projrs-core/src/wkt/writer/esri.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Names and definitions of Esri from a catalog. |
| `crates/projrs-core/src/wkt/writer/esri.rs` | `PROJ/src/iso19111/datum.cpp` | © 2018 Even Rouault. Names and definitions of Esri from a catalog. |
| `crates/projrs-db/src/search/name_lists.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Names kept between searches. |
| `crates/projrs-core/src/wkt/grammar.rs` | `PROJ/src/wkt1_parser.cpp` | © 2013 Even Rouault. Lexer. |
| `crates/projrs-core/src/wkt/grammar.rs` | `PROJ/src/wkt2_parser.cpp` | © 2018 Even Rouault. Lexer. |
| `crates/projrs-core/src/wkt/grammar/wkt1.txt` | `PROJ/src/wkt1_grammar.y` | © 2013-2018 Even Rouault. Rules, without comments. |
| `crates/projrs-core/src/wkt/grammar/wkt2.txt` | `PROJ/src/wkt2_grammar.y` | © 2018 Even Rouault. Rules, without comments. |
| `crates/projrs-db/src/search/towgs84.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Signs of TOWGS84 rotations. |
| `crates/projrs-db/src/object_builder/crs.rs` | `PROJ/src/crs_to_crs.cpp` | © 2018 Even Rouault. Adds the type to a PROJ string definition. |
| `crates/projrs-core/tests/crs_upstream_text.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-core/tests/crs_upstream_text.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/c_api_wkt.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/c_api_wkt.rs` | `PROJ/src/iso19111/c_api.cpp` | © 2018 Even Rouault. |
| `crates/projrs-db/tests/export_esri.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/export_reread.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/export_gdal.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/export_versions.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/export_versions.rs` | `PROJ/src/iso19111/metadata.cpp` | © 2018 Even Rouault. Versioned authorities. |
| `crates/projrs-db/tests/change.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/factory.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/tmp_database.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/data/fake_epsg.sql` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/data/custom_geodetic_crs.sql` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/data/custom_projected_crs.sql` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-core/src/conversion/coordinate_operation.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Operations of any kind and their inverses. |
| `crates/projrs-core/src/conversion/coordinate_operation.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. Names of inverses. |
| `crates/projrs-core/src/conversion/coordinate_operation.rs` | `PROJ/src/iso19111/operation/projbasedoperation.cpp` | © 2018 Even Rouault. PROJ-based operations. |
| `crates/projrs-core/src/conversion/inversion.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. Inverses with other values. |
| `crates/projrs-core/src/conversion/inversion.rs` | `PROJ/src/iso19111/operation/projbasedoperation.cpp` | © 2018 Even Rouault. Inverse PROJ strings. |
| `crates/projrs-core/src/conversion/concatenated.rs` | `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | © 2018 Even Rouault. Checks and step directions. |
| `crates/projrs-core/src/conversion/grid_names.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Grid names of PROJ. |
| `crates/projrs-db/src/object_builder/operation.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Coordinate operations. |
| `crates/projrs-db/tests/factory_operations.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |
| `crates/projrs-db/tests/factory_concatenated.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |
| `crates/projrs-db/tests/operation_data.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |
| `crates/projrs-db/tests/operation_helpers/mod.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |

## Data in published packages

`crates/projrs-data/data/projrs.catalog` is not in Git. `cargo xtask build-db`
makes it from `PROJ/data/sql`, and the published package `projrs-data` contains
it. Its rows come from the EPSG dataset (IOGP terms of use) and from the other
sources of `proj.db`; see `PROJ/COPYING`. Before the first release, the package
needs the notices that these terms ask for.
