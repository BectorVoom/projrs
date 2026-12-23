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
| `crates/projrs-cli/src/cct.rs` | `PROJ/src/apps/cct.cpp` | |
| `crates/projrs-cli/src/cs2cs.rs` | `PROJ/src/apps/cs2cs.cpp` | |
| `crates/projrs-cli/src/geod.rs` | `PROJ/src/apps/geod.cpp` | |
| `crates/projrs-cli/src/geod.rs` | `PROJ/src/apps/geod_set.cpp` | |
| `crates/projrs-cli/src/geod.rs` | `PROJ/src/apps/geod_interface.cpp` | |
| `crates/projrs-cli/src/gie/mod.rs` | `PROJ/src/apps/gie.cpp` | © 2017 Thomas Knudsen, SDFE. |
| `crates/projrs-cli/src/gie/reader.rs` | `PROJ/src/apps/gie.cpp` | © 2017 Thomas Knudsen, SDFE. Commands and numbers. |
| `crates/projrs-cli/src/gie/reader.rs` | `PROJ/src/dmstor.cpp` | Degrees, minutes, and seconds in input. |
| `crates/projrs-cli/src/gie/compare.rs` | `PROJ/src/apps/gie.cpp` | © 2017 Thomas Knudsen, SDFE. Tolerances and distances. |
| `crates/projrs-cli/src/gie/runner.rs` | `PROJ/src/apps/gie.cpp` | © 2017 Thomas Knudsen, SDFE. |
| `crates/projrs-cli/src/gie/runner.rs` | `PROJ/src/trans.cpp` | Round trips. |
| `crates/projrs-cli/tests/gie_reader.rs` | `PROJ/src/apps/gie.cpp` | © 2017 Thomas Knudsen, SDFE. Tests for the `.gie` reader. |
| `crates/projrs-cli/tests/gie_files.rs` | `PROJ/test/CMakeLists.txt` | |
| `crates/projrs-cli/src/proj.rs` | `PROJ/src/apps/proj.cpp` | |
| `crates/projrs-cli/src/proj.rs` | `PROJ/src/pr_list.cpp` | |
| `crates/projrs-cli/src/projinfo/mod.rs` | `PROJ/src/apps/projinfo.cpp`, `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/areas.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/completion.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/crs_list.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/database.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/export.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/identification.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/object_input.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/operations.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/options.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/report.rs` | `PROJ/src/apps/projinfo_lib.cpp` | |
| `crates/projrs-cli/src/projinfo/insert_sql.rs` | `PROJ/src/apps/projinfo_lib.cpp`, `PROJ/src/iso19111/factory.cpp` | |
| `crates/projrs-cli/src/projinfo/export_errors.rs` | `PROJ/src/iso19111/crs.cpp`, `PROJ/src/iso19111/operation/transformation.cpp`, `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | |
| `crates/projrs-cli/src/projsync/mod.rs` | `PROJ/src/apps/projsync.cpp` | |
| `crates/projrs-cli/src/projsync/options.rs` | `PROJ/src/apps/projsync.cpp` | |
| `crates/projrs-cli/src/projsync/selection.rs` | `PROJ/src/apps/projsync.cpp` | |
| `crates/projrs-cli/tests/projinfo.rs` | `PROJ/test/cli/test_projinfo.sh`, `PROJ/test/cli/test_projinfo_out.dist` | |
| `crates/projrs-cli/tests/projsync.rs` | `PROJ/test/cli/test_projsync.sh` | |
| `crates/projrs-cli/tests/upstream_cases.rs` | `PROJ/test/cli/run_cli_test.py` | |
| `crates/projrs-cli/tests/data_directory/mod.rs` | `PROJ/data/CMakeLists.txt` | |
| `crates/projrs-core/src/wkt/messages.rs` | `PROJ/src/iso19111/io.cpp`, `PROJ/src/wkt_parser.cpp` | |
| `crates/projrs-cli/src/cs2cs/areas.rs` | `PROJ/src/apps/cs2cs.cpp` | |
| `crates/projrs-cli/src/cs2cs/command_line.rs` | `PROJ/src/apps/cs2cs.cpp` | |
| `crates/projrs-cli/src/messages.rs` | `PROJ/src/apps/emess.cpp` | |
| `crates/projrs-cli/src/messages.rs` | `PROJ/src/strerrno.cpp` | |
| `crates/projrs-cli/src/messages.rs` | `PROJ/src/release.cpp` | |
| `crates/projrs-cli/src/number_output.rs` | `PROJ/src/apps/utils.cpp` | |
| `crates/projrs-cli/src/input.rs` | `PROJ/src/dmstor.cpp` | |
| `crates/projrs-cli/src/listings.rs` | `PROJ/src/apps/proj.cpp` | |
| `crates/projrs-cli/src/listings.rs` | `PROJ/src/apps/cs2cs.cpp` | |
| `crates/projrs-cli/src/listings.rs` | `PROJ/src/apps/geod.cpp` | |
| `crates/projrs-cli/src/list_tables.rs` | `PROJ/src/pj_list.h` | Names and descriptions of the operations. |
| `crates/projrs-cli/src/list_tables.rs` | `PROJ/src/ellps.cpp` | Texts of the ellipsoids. |
| `crates/projrs-cli/src/cct_usage.txt` | `PROJ/src/apps/cct.cpp` | The usage text. |
| `crates/projrs-cli/src/options.rs` | `PROJ/src/apps/optargpm.h` | |
| `crates/projrs-cli/src/numbers.rs` | `PROJ/src/apps/proj_strtod.cpp` | |
| `crates/projrs-cli/src/numbers.rs` | `PROJ/src/coordinates.cpp` | Degrees and radians. |
| `crates/projrs-cli/tests/cct.rs` | `PROJ/src/apps/cct.cpp` | Cases with the output of upstream's program. |
| `crates/projrs-cli/tests/cs2cs.rs` | `PROJ/src/apps/cs2cs.cpp` | Cases with the output of upstream's program. |
| `crates/projrs-cli/tests/geod.rs` | `PROJ/src/apps/geod.cpp` | Cases with the output of upstream's program. |
| `crates/projrs-cli/tests/proj.rs` | `PROJ/src/apps/proj.cpp` | Cases with the output of upstream's program. |
| `crates/projrs-cli/tests/cs2cs_locale.rs` | `PROJ/test/cli/test_cs2cs_locale.sh` | |
| `crates/projrs-core/src/datum/proj_datum.rs` | `PROJ/src/datums.cpp` | |
| `crates/projrs-ops/src/parameters.rs` | `PROJ/src/param.cpp` | |
| `crates/projrs-ops/src/frame.rs` | `PROJ/src/init.cpp` | |
| `crates/projrs-ops/src/frame.rs` | `PROJ/src/ell_set.cpp` | |
| `crates/projrs-ops/src/step.rs` | `PROJ/src/fwd.cpp` | |
| `crates/projrs-ops/src/step.rs` | `PROJ/src/inv.cpp` | |
| `crates/projrs-ops/src/step.rs` | `PROJ/src/internal.cpp` | |
| `crates/projrs-ops/src/step.rs` | `PROJ/src/conversions/geoc.cpp` | |
| `crates/projrs-ops/src/pipeline.rs` | `PROJ/src/pipeline.cpp` | |
| `crates/projrs-ops/src/operation.rs` | `PROJ/src/init.cpp` | |
| `crates/projrs-ops/src/operation.rs` | `PROJ/src/create.cpp` | |
| `crates/projrs-ops/src/operation.rs` | `PROJ/src/datum_set.cpp` | |
| `crates/projrs-ops/src/operation.rs` | `PROJ/src/trans.cpp` | |
| `crates/projrs-ops/src/registry.rs` | `PROJ/src/pj_list.h` | |
| `crates/projrs-ops/src/registry.rs` | `PROJ/src/list.cpp` | |
| `crates/projrs-ops/src/conversion/plain.rs` | `PROJ/src/projections/latlong.cpp` | |
| `crates/projrs-ops/src/conversion/plain.rs` | `PROJ/src/conversions/noop.cpp` | |
| `crates/projrs-ops/src/conversion/plain.rs` | `PROJ/src/conversions/set.cpp` | |
| `crates/projrs-ops/src/conversion/cartesian.rs` | `PROJ/src/conversions/cart.cpp` | |
| `crates/projrs-ops/src/conversion/cartesian.rs` | `PROJ/src/conversions/geocent.cpp` | |
| `crates/projrs-ops/src/conversion/axis_swap.rs` | `PROJ/src/conversions/axisswap.cpp` | |
| `crates/projrs/src/resources.rs` | `PROJ/src/init.cpp` | |
| `crates/projrs-core/src/chunk_store.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-db/src/chunk_database.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-db/tests/chunk_database.rs` | `PROJ/test/unit/test_network.cpp` | © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/geotiff/blocks.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/geotiff/decode.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/geotiff/georef.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/geotiff/mod.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/geotiff/tiff.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/geotiff/values.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/network/cache.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-grids/src/network/client.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-grids/src/network/http.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-grids/src/network/mod.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-grids/src/network/remote.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-grids/tests/network.rs` | `PROJ/test/unit/test_network.cpp` | © 2019 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/evaluator.rs` | `PROJ/src/transformations/defmodel.hpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/evaluator.rs` | `PROJ/src/transformations/defmodel_impl.hpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/file.rs` | `PROJ/src/transformations/defmodel.hpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/file.rs` | `PROJ/src/transformations/defmodel_impl.hpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/file.rs` | `PROJ/src/transformations/defmodel_exceptions.hpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/grid.rs` | `PROJ/src/transformations/defmodel.cpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/mod.rs` | `PROJ/src/transformations/defmodel.cpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/time.rs` | `PROJ/src/transformations/defmodel.hpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/defmodel/time.rs` | `PROJ/src/transformations/defmodel_impl.hpp` | © 2020 Even Rouault. |
| `crates/projrs/src/network.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs/tests/network.rs` | `PROJ/test/unit/test_network.cpp` | © 2019 Even Rouault. |
| `crates/projrs-core/src/longitude.rs` | `PROJ/src/adjlon.cpp` | |
| `crates/projrs-core/src/network_settings.rs` | `PROJ/src/filemanager.cpp` | © 2019 Even Rouault. |
| `crates/projrs-core/src/network_settings.rs` | `PROJ/src/ctx.cpp` | © 2010 Frank Warmerdam. |
| `crates/projrs-core/src/network_settings.rs` | `PROJ/data/proj.ini` | |
| `crates/projrs-grids/src/device_table.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/extent.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/extent.rs` | `PROJ/src/grids.hpp` | © 2019 Even Rouault. |
| `crates/projrs-grids/src/file.rs` | `PROJ/src/filemanager.hpp` | © 2019 Even Rouault. |
| `crates/projrs-grids/src/file.rs` | `PROJ/src/filemanager.cpp` | © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/ctable2.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/gtx.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/mod.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/ntv1.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/ntv2.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/format/rows.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/grid.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/grid.rs` | `PROJ/src/grids.hpp` | © 2019 Even Rouault. |
| `crates/projrs-grids/src/interpolation/horizontal.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/interpolation/three_samples.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/interpolation/vertical.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/src/list.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-grids/tests/upstream_grids.rs` | `PROJ/test/unit/test_grids.cpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/grid_shift.rs` | `PROJ/src/transformations/hgridshift.cpp` | |
| `crates/projrs-ops/src/transformation/grid_shift.rs` | `PROJ/src/transformations/vgridshift.cpp` | |
| `crates/projrs-ops/src/transformation/grid_shift.rs` | `PROJ/src/param.cpp` | |
| `crates/projrs-test-support/src/data_files.rs` | `PROJ/data/CMakeLists.txt` | |
| `crates/projrs/src/grid_files.rs` | `PROJ/src/filemanager.cpp` | © 2019 Even Rouault. |
| `crates/projrs/src/grid_files.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. |
| `crates/projrs/src/grid_files.rs` | `PROJ/src/networkfilemanager.cpp` | © 2019-2020 Even Rouault. |
| `crates/projrs-ops/src/frame.rs` | `PROJ/src/adjlon.cpp` | |
| `crates/projrs/src/info.rs` | `PROJ/src/info.cpp` | |
| `crates/projrs/src/info.rs` | `PROJ/src/grids.cpp` | |
| `crates/projrs/src/transformer/bounds.rs` | `PROJ/src/trans_bounds.cpp` | |
| `crates/projrs/src/transformer/mod.rs` | `PROJ/src/trans.cpp` | |
| `crates/projrs/src/transformer/mod.rs` | `PROJ/src/crs_to_crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs/src/transformer/mod.rs` | `PROJ/src/iso19111/c_api.cpp` | © 2018 Even Rouault. |
| `crates/projrs/src/transformer/builder.rs` | `PROJ/src/crs_to_crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs/src/transformer/areas.rs` | `PROJ/src/crs_to_crs.cpp` | © 2018 Even Rouault. |
| `crates/projrs/src/transformer/areas.rs` | `PROJ/src/coord_operation.cpp` | |
| `crates/projrs/src/transformer/candidates.rs` | `PROJ/src/trans.cpp` | |
| `crates/projrs/src/transformer/candidates.rs` | `PROJ/src/coord_operation.cpp` | |
| `crates/projrs-ops/src/conversion/unitconvert.rs` | `PROJ/src/conversions/unitconvert.cpp` | |
| `crates/projrs-ops/src/conversion/topocentric.rs` | `PROJ/src/conversions/topocentric.cpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/conversion/geoc.rs` | `PROJ/src/conversions/geoc.cpp` | © 2017 SDFE, Thomas Knudsen. |
| `crates/projrs-ops/src/transformation/helmert.rs` | `PROJ/src/transformations/helmert.cpp` | © 2016 Thomas Knudsen / SDFE. |
| `crates/projrs-ops/src/transformation/helmert.rs` | `PROJ/src/datum_set.cpp` | |
| `crates/projrs-kernels/src/helmert.rs` | `PROJ/src/transformations/helmert.cpp` | © 2016 Thomas Knudsen / SDFE. |
| `crates/projrs-kernels/src/projection/merc.rs` | `PROJ/src/projections/merc.cpp` | |
| `crates/projrs-kernels/src/projection/tmerc.rs` | `PROJ/src/projections/tmerc.cpp` | Poder/Engsager part based on code by K. Poder and K. Engsager, used upstream by permission of KMS, Denmark |
| `crates/projrs-kernels/src/conversion.rs` | `PROJ/src/conversions/cart.cpp` | |
| `crates/projrs-kernels/src/conversion.rs` | `PROJ/src/conversions/axisswap.cpp` | |
| `crates/projrs-kernels/src/conversion.rs` | `PROJ/src/fwd.cpp` | |
| `crates/projrs-kernels/src/conversion.rs` | `PROJ/src/inv.cpp` | |
| `crates/projrs-kernels/src/latitude.rs` | `PROJ/src/latitudes.cpp` | © 2025 Javier Jimenez Shaw. Series from C. F. F. Karney (2024). |
| `crates/projrs-kernels/src/latitude.rs` | `PROJ/src/phi2.cpp` | Algorithm from GeographicLib, C. F. F. Karney |
| `crates/projrs-kernels/src/latitude.rs` | `PROJ/src/tsfn.cpp` | |
| `crates/projrs-ops/src/transformation/molodensky.rs` | `PROJ/src/transformations/molodensky.cpp` | © 2017 Kristian Evers / SDFE. |
| `crates/projrs-ops/src/transformation/affine.rs` | `PROJ/src/transformations/affine.cpp` | © 2018 Even Rouault. |
| `crates/projrs-ops/src/transformation/vertoffset.rs` | `PROJ/src/transformations/vertoffset.cpp` | © 2022 Even Rouault. |
| `crates/projrs-ops/src/transformation/horner.rs` | `PROJ/src/transformations/horner.cpp` | © 2016 SDFE / Thomas Knudsen / Karsten Engsager. Algorithms by K. Poder and K. Engsager. |
| `crates/projrs-ops/src/transformation/gridshift/mod.rs` | `PROJ/src/transformations/gridshift.cpp` | © 2022 Even Rouault. |
| `crates/projrs-ops/src/transformation/gridshift/mod.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. Search by grid type. |
| `crates/projrs-ops/src/transformation/gridshift/types.rs` | `PROJ/src/transformations/gridshift.cpp` | © 2022 Even Rouault. |
| `crates/projrs-ops/src/transformation/gridshift/interpolation.rs` | `PROJ/src/transformations/gridshift.cpp` | © 2022 Even Rouault. |
| `crates/projrs-ops/src/transformation/xyzgridshift.rs` | `PROJ/src/transformations/xyzgridshift.cpp` | © 2019 Even Rouault. |
| `crates/projrs-ops/src/transformation/deformation.rs` | `PROJ/src/transformations/deformation.cpp` | © 2017 Kristian Evers. |
| `crates/projrs-ops/src/transformation/deformation.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. Errors of the separate grids. |
| `crates/projrs-ops/src/transformation/tinshift/mod.rs` | `PROJ/src/transformations/tinshift.cpp` | © 2020 Even Rouault. |
| `crates/projrs-ops/src/transformation/tinshift/file.rs` | `PROJ/src/transformations/tinshift_json.hpp`, `PROJ/src/transformations/tinshift_json_impl.hpp`, `PROJ/src/transformations/tinshift_json_exceptions.hpp`, `PROJ/src/transformations/tinshift_gpkg.cpp` | © 2020, 2025 Even Rouault. |
| `crates/projrs-ops/src/transformation/tinshift/evaluator.rs` | `PROJ/src/transformations/tinshift_json_impl.hpp`, `PROJ/src/transformations/tinshift_gpkg.cpp`, `PROJ/src/transformations/tinshift_iface.hpp` | © 2020, 2025 Even Rouault. |
| `crates/projrs-core/src/triangulation.rs` | `PROJ/src/transformations/tinshift_gpkg.hpp` | © 2025 Even Rouault. |
| `crates/projrs-db/src/geopackage.rs` | `PROJ/src/transformations/tinshift_gpkg.cpp` | © 2025 Even Rouault. |
| `crates/projrs-ops/src/transformation/tinshift/quadtree.rs` | `PROJ/src/quadtree.hpp` | © 1999-2008 Frank Warmerdam, © 2008-2020 Even Rouault. |
| `crates/projrs-core/src/ellipsoid.rs` | `PROJ/src/ell_set.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/latitudes.cpp` | © 2025 Javier Jimenez Shaw. Series from C. F. F. Karney (2024). |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/mlfn.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/msfn.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/tsfn.cpp` | |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/phi2.cpp` | Algorithm from GeographicLib, C. F. F. Karney |
| `crates/projrs-core/src/geodesic/mod.rs` | `PROJ/src/geodesic.h` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/mod.rs` | `PROJ/src/geodesic.c` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/series.rs` | `PROJ/src/geodesic.c` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/inverse.rs` | `PROJ/src/geodesic.c` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/lines.rs` | `PROJ/src/geodesic.h` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/lines.rs` | `PROJ/src/geodesic.c` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/polygons.rs` | `PROJ/src/geodesic.h` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/polygons.rs` | `PROJ/src/geodesic.c` | Algorithms by C. F. F. Karney. |
| `crates/projrs-core/src/geodesic/mod.rs` | `PROJ/src/dist.cpp` | Distance wrappers. |
| `crates/projrs-core/src/coord.rs` | `PROJ/src/dist.cpp` | Distance wrappers. |
| `crates/projrs-core/tests/geodesic.rs` | `PROJ/src/tests/geodtest.c` | Expected values from upstream. |
| `crates/projrs-core/tests/geodesic_points.rs` | `PROJ/src/geodesic.c` | Expected values computed with upstream's code. |
| `crates/projrs-core/tests/geodesic_lines.rs` | `PROJ/src/tests/geodtest.c` | Expected values from upstream. |
| `crates/projrs-core/tests/geodesic_polygons.rs` | `PROJ/src/tests/geodtest.c` | Expected values from upstream. |
| `crates/projrs-core/tests/geodesic_distances.rs` | `PROJ/src/dist.cpp` | Distance wrappers. |
| `crates/projrs-core/tests/geodesic_distances.rs` | `PROJ/src/tests/geodtest.c` | Expected values from upstream. |
| `crates/projrs-core/src/latitude.rs` | `PROJ/src/aasincos.cpp` | |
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
| `crates/projrs-core/src/conversion/constructors/transformations.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. Constructors. |
| `crates/projrs-core/src/conversion/normalize.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Axis order for visualization. |
| `crates/projrs-core/src/conversion/normalize.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Axis order for visualization. |
| `crates/projrs-core/src/conversion/validate.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/src/identification/mod.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Rules, confidence, and catalog interface of identify. |
| `crates/projrs-core/src/identification/mod.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Candidate searches of identify. |
| `crates/projrs-core/tests/identify.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Identify without a catalog. |
| `crates/projrs-core/tests/identify.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Identify without a catalog. |
| `crates/projrs-db/tests/identify.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Identify with a catalog. |
| `crates/projrs-db/tests/identify.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Identify with a catalog. |
| `crates/projrs-core/tests/concatenated_operation.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Chains of operations. |
| `crates/projrs-core/tests/transformation_constructors.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Constructors of transformations. |
| `crates/projrs-core/tests/inverse_texts.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Texts of inverses. |
| `crates/projrs-core/tests/sexagesimal.rs` | `PROJ/test/unit/gie_self_tests.cpp` | Angles as texts. |
| `crates/projrs-core/tests/proj_tables.rs` | `PROJ/src/ellps.cpp` | Read by the test. |
| `crates/projrs-core/tests/proj_tables.rs` | `PROJ/src/units.cpp` | Read by the test. |
| `crates/projrs-core/tests/proj_tables.rs` | `PROJ/src/datums.cpp` | Read by the test. |
| `crates/projrs-db/tests/normalize_axis_order.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Axis order for visualization. |
| `crates/projrs-db/tests/planner_options.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Options of the planner. |
| `crates/projrs-db/tests/planner_parts.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Parts of operations. |
| `crates/projrs-db/tests/bound_to_wgs84.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Bound CRSs to WGS 84. |
| `crates/projrs-db/tests/bound_to_wgs84.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Bound CRSs to WGS 84. |
| `crates/projrs/tests/info.rs` | `PROJ/test/unit/gie_self_tests.cpp` | Version and init files. |
| `crates/projrs/tests/transform_bounds.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Areas. |
| `crates/projrs/tests/transformer.rs` | `PROJ/test/unit/gie_self_tests.cpp` | Transformations between CRSs. |
| `crates/projrs/tests/transformer.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Transformations between CRSs. |
| `crates/projrs/tests/transformer_pairs.rs` | `PROJ/src/crs_to_crs.cpp` | © 2018 Even Rouault. Compares 500 pairs of CRSs. |
| `crates/projrs/tests/transformer_pairs.rs` | `PROJ/src/trans.cpp` | Compares 500 pairs of CRSs. |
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
| `crates/projrs-core/src/sexagesimal.rs` | `PROJ/src/rtodms.cpp` | |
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
| `crates/projrs-ops/src/projection/lcc.rs` | `PROJ/src/projections/lcc.cpp` | |
| `crates/projrs-ops/src/projection/meridian_series.rs` | `PROJ/src/proj_mdist.cpp` | |
| `crates/projrs-ops/src/projection/merc.rs` | `PROJ/src/projections/merc.cpp` | |
| `crates/projrs-ops/src/projection/airy.rs` | `PROJ/src/projections/airy.cpp` | |
| `crates/projrs-ops/src/projection/aitoff.rs` | `PROJ/src/projections/aitoff.cpp` | |
| `crates/projrs-ops/src/projection/bacon.rs` | `PROJ/src/projections/bacon.cpp` | |
| `crates/projrs-ops/src/projection/bertin1953.rs` | `PROJ/src/projections/bertin1953.cpp` | |
| `crates/projrs-ops/src/projection/bipc.rs` | `PROJ/src/projections/bipc.cpp` | |
| `crates/projrs-ops/src/projection/calcofi.rs` | `PROJ/src/projections/calcofi.cpp` | |
| `crates/projrs-ops/src/projection/chamb.rs` | `PROJ/src/projections/chamb.cpp` | |
| `crates/projrs-ops/src/projection/gstmerc.rs` | `PROJ/src/projections/gstmerc.cpp` | |
| `crates/projrs-ops/src/projection/imw_p.rs` | `PROJ/src/projections/imw_p.cpp` | |
| `crates/projrs-ops/src/projection/lcca.rs` | `PROJ/src/projections/lcca.cpp` | |
| `crates/projrs-ops/src/projection/mod_ster.rs` | `PROJ/src/projections/mod_ster.cpp` | |
| `crates/projrs-ops/src/projection/nsper.rs` | `PROJ/src/projections/nsper.cpp` | |
| `crates/projrs-ops/src/projection/ocea.rs` | `PROJ/src/projections/ocea.cpp` | |
| `crates/projrs-ops/src/projection/oea.rs` | `PROJ/src/projections/oea.cpp` | |
| `crates/projrs-ops/src/projection/rouss.rs` | `PROJ/src/projections/rouss.cpp` | |
| `crates/projrs-ops/src/projection/sch.rs` | `PROJ/src/projections/sch.cpp` | |
| `crates/projrs-ops/src/projection/sconics.rs` | `PROJ/src/projections/sconics.cpp` | |
| `crates/projrs-ops/src/projection/som.rs` | `PROJ/src/projections/som.cpp` | |
| `crates/projrs-ops/src/projection/tpeqd.rs` | `PROJ/src/projections/tpeqd.cpp` | |
| `crates/projrs-ops/src/projection/august.rs` | `PROJ/src/projections/august.cpp` | |
| `crates/projrs-ops/src/projection/boggs.rs` | `PROJ/src/projections/boggs.cpp` | |
| `crates/projrs-ops/src/projection/cc.rs` | `PROJ/src/projections/cc.cpp` | |
| `crates/projrs-ops/src/projection/ccon.rs` | `PROJ/src/projections/ccon.cpp` | |
| `crates/projrs-ops/src/projection/collg.rs` | `PROJ/src/projections/collg.cpp` | |
| `crates/projrs-ops/src/projection/comill.rs` | `PROJ/src/projections/comill.cpp` | |
| `crates/projrs-ops/src/projection/crast.rs` | `PROJ/src/projections/crast.cpp` | |
| `crates/projrs-ops/src/projection/denoy.rs` | `PROJ/src/projections/denoy.cpp` | |
| `crates/projrs-ops/src/projection/eck1.rs` | `PROJ/src/projections/eck1.cpp` | |
| `crates/projrs-ops/src/projection/eck2.rs` | `PROJ/src/projections/eck2.cpp` | |
| `crates/projrs-ops/src/projection/eck3.rs` | `PROJ/src/projections/eck3.cpp` | |
| `crates/projrs-ops/src/projection/eck4.rs` | `PROJ/src/projections/eck4.cpp` | |
| `crates/projrs-ops/src/projection/eck5.rs` | `PROJ/src/projections/eck5.cpp` | |
| `crates/projrs-ops/src/projection/fahey.rs` | `PROJ/src/projections/fahey.cpp` | |
| `crates/projrs-ops/src/projection/fouc_s.rs` | `PROJ/src/projections/fouc_s.cpp` | |
| `crates/projrs-ops/src/projection/gall.rs` | `PROJ/src/projections/gall.cpp` | |
| `crates/projrs-ops/src/projection/gins8.rs` | `PROJ/src/projections/gins8.cpp` | |
| `crates/projrs-ops/src/projection/hatano.rs` | `PROJ/src/projections/hatano.cpp` | |
| `crates/projrs-ops/src/projection/lagrng.rs` | `PROJ/src/projections/lagrng.cpp` | |
| `crates/projrs-ops/src/projection/larr.rs` | `PROJ/src/projections/larr.cpp` | |
| `crates/projrs-ops/src/projection/lask.rs` | `PROJ/src/projections/lask.cpp` | |
| `crates/projrs-ops/src/projection/loxim.rs` | `PROJ/src/projections/loxim.cpp` | |
| `crates/projrs-ops/src/projection/mbt_fps.rs` | `PROJ/src/projections/mbt_fps.cpp` | |
| `crates/projrs-ops/src/projection/mbtfpp.rs` | `PROJ/src/projections/mbtfpp.cpp` | |
| `crates/projrs-ops/src/projection/mbtfpq.rs` | `PROJ/src/projections/mbtfpq.cpp` | |
| `crates/projrs-ops/src/projection/adams.rs` | `PROJ/src/projections/adams.cpp` | |
| `crates/projrs-ops/src/projection/airocean.rs` | `PROJ/src/projections/airocean.cpp` | |
| `crates/projrs-ops/src/projection/airocean_faces.rs` | `PROJ/src/projections/airocean.cpp` | |
| `crates/projrs-ops/src/projection/gn_sinu.rs` | `PROJ/src/projections/gn_sinu.cpp` | |
| `crates/projrs-ops/src/projection/goode.rs` | `PROJ/src/projections/goode.cpp` | |
| `crates/projrs-ops/src/projection/healpix.rs` | `PROJ/src/projections/healpix.cpp` | |
| `crates/projrs-ops/src/projection/hourglass.rs` | `PROJ/src/projections/hourglass.cpp` | |
| `crates/projrs-ops/src/projection/igh.rs` | `PROJ/src/projections/igh.cpp` | |
| `crates/projrs-ops/src/projection/igh_o.rs` | `PROJ/src/projections/igh_o.cpp` | |
| `crates/projrs-ops/src/projection/imoll.rs` | `PROJ/src/projections/imoll.cpp` | |
| `crates/projrs-ops/src/projection/imoll_o.rs` | `PROJ/src/projections/imoll_o.cpp` | |
| `crates/projrs-ops/src/projection/interrupted.rs` | `PROJ/src/projections/interrupted.cpp` | |
| `crates/projrs-ops/src/projection/moll.rs` | `PROJ/src/projections/moll.cpp` | |
| `crates/projrs-ops/src/projection/polyhedral/conway.rs` | `PROJ/src/projections/polyhedral/conway.h` | |
| `crates/projrs-ops/src/projection/polyhedral/mod.rs` | `PROJ/src/projections/polyhedral.cpp` | |
| `crates/projrs-ops/src/projection/polyhedral/nets.rs` | `PROJ/src/projections/polyhedral/nets/parent_tree.h` | |
| `crates/projrs-ops/src/projection/polyhedral/nets.rs` | `PROJ/src/projections/polyhedral/nets/tsea/tsea.h` | |
| `crates/projrs-ops/src/projection/polyhedral/nets.rs` | `PROJ/src/projections/polyhedral/nets/dsea/dsea.h` | |
| `crates/projrs-ops/src/projection/polyhedral/nets.rs` | `PROJ/src/projections/polyhedral/nets/isea/isea.h` | |
| `crates/projrs-ops/src/projection/polyhedral/polyhedra.rs` | `PROJ/src/projections/polyhedral/polyhedra/tetrahedron.h` | |
| `crates/projrs-ops/src/projection/polyhedral/polyhedra.rs` | `PROJ/src/projections/polyhedral/polyhedra/dodecahedron.h` | |
| `crates/projrs-ops/src/projection/polyhedral/polyhedra.rs` | `PROJ/src/projections/polyhedral/polyhedra/icosahedron.h` | |
| `crates/projrs-ops/src/projection/polyhedral/snyder.rs` | `PROJ/src/projections/polyhedral/snyder.h` | |
| `crates/projrs-ops/src/projection/polyhedral/sphere.rs` | `PROJ/src/sphere.h` | |
| `crates/projrs-ops/src/projection/polyhedral/state.rs` | `PROJ/src/projections/polyhedral/state.h` | |
| `crates/projrs-ops/src/projection/polyhedral/unfold.rs` | `PROJ/src/projections/polyhedral/unfold.h` | |
| `crates/projrs-ops/src/projection/polyhedral/vec3.rs` | `PROJ/src/vec3.h` | |
| `crates/projrs-ops/src/projection/qsc.rs` | `PROJ/src/projections/qsc.cpp` | |
| `crates/projrs-ops/src/projection/s2.rs` | `PROJ/src/projections/s2.cpp` | |
| `crates/projrs-ops/src/projection/spilhaus.rs` | `PROJ/src/projections/spilhaus.cpp` | |
| `crates/projrs-ops/src/projection/zone.rs` | `PROJ/src/projections/igh.cpp` | |
| `crates/projrs-ops/src/projection/zone.rs` | `PROJ/src/projections/imoll.cpp` | |
| `crates/projrs-ops/src/projection/hammer.rs` | `PROJ/src/projections/hammer.cpp` | |
| `crates/projrs-ops/src/projection/mill.rs` | `PROJ/src/projections/mill.cpp` | |
| `crates/projrs-ops/src/projection/natearth.rs` | `PROJ/src/projections/natearth.cpp` | |
| `crates/projrs-ops/src/projection/natearth2.rs` | `PROJ/src/projections/natearth2.cpp` | |
| `crates/projrs-ops/src/projection/nell.rs` | `PROJ/src/projections/nell.cpp` | |
| `crates/projrs-ops/src/projection/nell_h.rs` | `PROJ/src/projections/nell_h.cpp` | |
| `crates/projrs-ops/src/projection/nicol.rs` | `PROJ/src/projections/nicol.cpp` | |
| `crates/projrs-ops/src/projection/patterson.rs` | `PROJ/src/projections/patterson.cpp` | |
| `crates/projrs-ops/src/projection/putp2.rs` | `PROJ/src/projections/putp2.cpp` | |
| `crates/projrs-ops/src/projection/putp3.rs` | `PROJ/src/projections/putp3.cpp` | |
| `crates/projrs-ops/src/projection/putp4p.rs` | `PROJ/src/projections/putp4p.cpp` | |
| `crates/projrs-ops/src/projection/putp5.rs` | `PROJ/src/projections/putp5.cpp` | |
| `crates/projrs-ops/src/projection/putp6.rs` | `PROJ/src/projections/putp6.cpp` | |
| `crates/projrs-ops/src/projection/robin.rs` | `PROJ/src/projections/robin.cpp` | |
| `crates/projrs-ops/src/projection/rpoly.rs` | `PROJ/src/projections/rpoly.cpp` | |
| `crates/projrs-ops/src/projection/sts.rs` | `PROJ/src/projections/sts.cpp` | |
| `crates/projrs-ops/src/projection/tcc.rs` | `PROJ/src/projections/tcc.cpp` | |
| `crates/projrs-ops/src/projection/tcea.rs` | `PROJ/src/projections/tcea.cpp` | |
| `crates/projrs-ops/src/projection/times.rs` | `PROJ/src/projections/times.cpp` | |
| `crates/projrs-ops/src/projection/tobmerc.rs` | `PROJ/src/projections/tobmerc.cpp` | |
| `crates/projrs-ops/src/projection/urm5.rs` | `PROJ/src/projections/urm5.cpp` | |
| `crates/projrs-ops/src/projection/urmfps.rs` | `PROJ/src/projections/urmfps.cpp` | |
| `crates/projrs-ops/src/projection/vandg.rs` | `PROJ/src/projections/vandg.cpp` | |
| `crates/projrs-ops/src/projection/vandg2.rs` | `PROJ/src/projections/vandg2.cpp` | |
| `crates/projrs-ops/src/projection/vandg4.rs` | `PROJ/src/projections/vandg4.cpp` | |
| `crates/projrs-ops/src/projection/wag2.rs` | `PROJ/src/projections/wag2.cpp` | |
| `crates/projrs-ops/src/projection/wag3.rs` | `PROJ/src/projections/wag3.cpp` | |
| `crates/projrs-ops/src/projection/wag7.rs` | `PROJ/src/projections/wag7.cpp` | |
| `crates/projrs-ops/src/projection/wink1.rs` | `PROJ/src/projections/wink1.cpp` | |
| `crates/projrs-ops/src/projection/wink2.rs` | `PROJ/src/projections/wink2.cpp` | |
| `crates/projrs-ops/src/projection/bonne.rs` | `PROJ/src/projections/bonne.cpp` | |
| `crates/projrs-ops/src/projection/cea.rs` | `PROJ/src/projections/cea.cpp` | |
| `crates/projrs-ops/src/projection/eqdc.rs` | `PROJ/src/projections/eqdc.cpp` | |
| `crates/projrs-ops/src/projection/geos.rs` | `PROJ/src/projections/geos.cpp` | |
| `crates/projrs-ops/src/projection/gnom.rs` | `PROJ/src/projections/gnom.cpp` | |
| `crates/projrs-ops/src/projection/krovak.rs` | `PROJ/src/projections/krovak.cpp` | |
| `crates/projrs-ops/src/projection/labrd.rs` | `PROJ/src/projections/labrd.cpp` | |
| `crates/projrs-ops/src/projection/nzmg.rs` | `PROJ/src/projections/nzmg.cpp` | |
| `crates/projrs-ops/src/projection/ortho.rs` | `PROJ/src/projections/ortho.cpp` | |
| `crates/projrs-ops/src/projection/poly.rs` | `PROJ/src/projections/poly.cpp` | |
| `crates/projrs-ops/src/projection/tmerczoned.rs` | `PROJ/src/projections/tmerczoned.cpp` | |
| `crates/projrs-ops/src/projection/ob_tran.rs` | `PROJ/src/projections/ob_tran.cpp` | |
| `crates/projrs-ops/src/projection/newton.rs` | `PROJ/src/generic_inverse.cpp` | |
| `crates/projrs-ops/src/projection/complex_polynomial.rs` | `PROJ/src/zpoly1.cpp` | |
| `crates/projrs-ops/src/projection/tmerc.rs` | `PROJ/src/projections/tmerc.cpp` | Poder/Engsager part based on code by K. Poder and K. Engsager, used upstream by permission of KMS, Denmark |
| `crates/projrs-ops/src/projection/aea.rs` | `PROJ/src/projections/aea.cpp` | |
| `crates/projrs-ops/src/projection/aeqd.rs` | `PROJ/src/projections/aeqd.cpp` | |
| `crates/projrs-ops/src/projection/cass.rs` | `PROJ/src/projections/cass.cpp` | |
| `crates/projrs-ops/src/projection/col_urban.rs` | `PROJ/src/projections/col_urban.cpp` | |
| `crates/projrs-ops/src/projection/eqc.rs` | `PROJ/src/projections/eqc.cpp` | |
| `crates/projrs-ops/src/projection/eqearth.rs` | `PROJ/src/projections/eqearth.cpp` | Equal Earth projection from L. Šavrič, B. Jenny, D. Patterson, D. Hurni, and L. Hurni |
| `crates/projrs-ops/src/projection/laea.rs` | `PROJ/src/projections/laea.cpp` | |
| `crates/projrs-ops/src/projection/omerc.rs` | `PROJ/src/projections/omerc.cpp` | |
| `crates/projrs-ops/src/projection/somerc.rs` | `PROJ/src/projections/somerc.cpp` | |
| `crates/projrs-ops/src/projection/stere.rs` | `PROJ/src/projections/stere.cpp` | |
| `crates/projrs-kernels/src/projection/stere.rs` | `PROJ/src/projections/stere.cpp` | |
| `crates/projrs-kernels/src/projection/lcc.rs` | `PROJ/src/projections/lcc.cpp` | |
| `crates/projrs-kernels/src/projection/aea.rs` | `PROJ/src/projections/aea.cpp` | |
| `crates/projrs-kernels/src/projection/laea.rs` | `PROJ/src/projections/laea.cpp` | |
| `crates/projrs-kernels/src/grid.rs` | `PROJ/src/grids.cpp` | © 2000 Frank Warmerdam, © 2019 Even Rouault. |
| `crates/projrs-kernels/src/grid.rs` | `PROJ/src/transformations/hgridshift.cpp` | |
| `crates/projrs-kernels/src/grid.rs` | `PROJ/src/transformations/vgridshift.cpp` | |
| `crates/projrs-ops/src/projection/sterea.rs` | `PROJ/src/projections/sterea.cpp` | |
| `crates/projrs-ops/src/projection/sterea.rs` | `PROJ/src/gauss.cpp` | |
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
| `crates/projrs/tests/operation_info.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs/tests/crs_factors.rs` | `PROJ/test/unit/gie_self_tests.cpp` | `gie.proj_factors` with a CRS. |
| `crates/projrs-core/tests/wkt_reader.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_reader_upstream.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/proj_string_reader_upstream.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_writer.rs` | `PROJ/test/unit/test_crs.cpp`, `test_datum.cpp`, `test_c_api.cpp` | © 2018 Even Rouault. |
| `crates/projrs-core/tests/wkt_extension_upstream.rs` | `PROJ/test/unit/test_crs.cpp`, `test_io.cpp` | © 2018 Even Rouault. `EXTENSION` nodes of WKT 1. |
| `crates/projrs-db/tests/proj_string_init.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. `io.projparse_init`. |
| `crates/projrs-core/tests/proj_string_writer.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. `io.projstringformatter*`. |
| `crates/projrs-core/tests/proj_string_writer_crs.rs` | `PROJ/test/unit/test_crs.cpp`, `test_datum.cpp` | © 2018 Even Rouault. PROJ string exports. |
| `crates/projrs-ops/tests/conversion.rs` | `PROJ/test/unit/gie_self_tests.cpp`, `PROJ/test/gie/` | Values of the `unitconvert`, `topocentric`, and `geoc` tests. |
| `crates/projrs-ops/tests/transformation.rs` | `PROJ/test/gie/` | Values of the transformation tests. |
| `crates/projrs-ops/tests/horner.rs` | `PROJ/test/unit/gie_self_tests.cpp` | © 2017 Thomas Knudsen, © 2017 SDFE. Coefficients and values. |
| `tests/equivalence/cases/transformation.toml` | `PROJ/test/unit/gie_self_tests.cpp`, `PROJ/test/gie/` | Coefficients and parameters of the cases. |
| `tests/data/reference/text/` | `PROJ/test/unit/*.cpp` | © 2018 Even Rouault. The WKT and PROJJSON texts of the tests. |
| `tests/data/grids/*.json` | `PROJ/data/tests/simple_model_metre_3d.json` | © 2020 Even Rouault. Changed: other components. |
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
| `tests/data/reference/tiff/*.tif` | Written by libtiff in the same container, with `xtask/reference-driver/tiff_writer.c`. |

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
| `crates/projrs-core/src/conversion/constructors.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Conversion constructors and shared argument groups. |
| `crates/projrs-core/src/conversion/constructors/projections.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Projection conversion constructors. |
| `crates/projrs-core/src/conversion/constructors/projections_more.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Projection conversion constructors. |
| `crates/projrs-core/src/conversion/constructors/other.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Non-projection conversion constructors. |
| `crates/projrs-core/tests/conversion_constructors.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Ported `*_export` conversion tests. |
| `crates/projrs-core/tests/conversion_constructors_crs.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Conversion tests with a whole CRS. |
| `crates/projrs-core/tests/conversion_constructors_other.rs` | `PROJ/test/unit/test_operation.cpp`, `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Ported constructor and pole rotation tests. |
| `crates/projrs-core/src/conversion/coordinate_operation.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | © 2018 Even Rouault. Operations of any kind and their inverses. |
| `crates/projrs-core/src/conversion/coordinate_operation.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. Names of inverses. |
| `crates/projrs-core/src/conversion/coordinate_operation.rs` | `PROJ/src/iso19111/operation/projbasedoperation.cpp` | © 2018 Even Rouault. PROJ-based operations. |
| `crates/projrs-core/src/conversion/inversion.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. Inverses with other values. |
| `crates/projrs-core/src/conversion/inversion.rs` | `PROJ/src/iso19111/operation/projbasedoperation.cpp` | © 2018 Even Rouault. Inverse PROJ strings. |
| `crates/projrs-core/src/conversion/concatenated.rs` | `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | © 2018 Even Rouault. Checks and step directions. |
| `crates/projrs-core/src/conversion/grid_names.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Grid names of PROJ. |
| `crates/projrs-core/src/conversion/epochs.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Epochs and point motions. |
| `crates/projrs-core/src/conversion/epochs.rs` | `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | © 2018 Even Rouault. Epochs of operations. |
| `crates/projrs-core/src/conversion/epochs.rs` | `PROJ/src/iso19111/operation/projbasedoperation.cpp` | © 2018 Even Rouault. Epochs of operations. |
| `crates/projrs-core/src/conversion/epochs.rs` | `PROJ/src/iso19111/internal.cpp` | © 2018 Even Rouault. Epochs of operations. |
| `crates/projrs-core/tests/point_motion.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Point motion tests. |
| `crates/projrs-core/tests/point_motion.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. Point motion tests. |
| `crates/projrs-db/src/object_builder/operation.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Coordinate operations. |
| `crates/projrs-db/tests/factory_operations.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |
| `crates/projrs-db/tests/factory_concatenated.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |
| `crates/projrs-db/tests/operation_data.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |
| `crates/projrs-db/tests/operation_helpers/mod.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Operation tests. |
| `crates/projrs-ops/src/factors.rs` | `PROJ/src/factors.cpp` | Scale and distortion at a point. |
| `crates/projrs-ops/src/factors.rs` | `PROJ/src/deriv.cpp` | Numeric derivatives. |
| `crates/projrs/src/crs_factors.rs` | `PROJ/src/factors.cpp` | `proj_factors` with a CRS. |
| `crates/projrs-ops/tests/factors.rs` | `PROJ/test/unit/gie_self_tests.cpp` | `gie.proj_factors` without a CRS. |
| `crates/projrs-ops/tests/operation.rs` | `PROJ/test/unit/gie_self_tests.cpp` | `gie.cart_selftest` and `gie.io_predicates` without a CRS. |
| `crates/projrs-ops/src/planner/bound.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/combine.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/to_wgs84.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Bound CRSs to WGS 84. |
| `crates/projrs-ops/src/planner/identify.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Entries for a bound CRS. |
| `crates/projrs-ops/src/planner/compound.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/compound_pairs.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/vertical.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/database.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/dispatch.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/epochs.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/filter.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/geodetic.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/make.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/measures.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/measures.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/mod.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/pivot.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/registry.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/resolve.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/settings.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/src/planner/sort.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | © 2018 Even Rouault. Operation planner. |
| `crates/projrs-ops/tests/planner.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner_pairs.rs` | `PROJ/src/iso19111/operation/coordinateoperationfactory.cpp` | Expected operations computed with upstream. |
| `crates/projrs-db/tests/planner_geographic.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner_geocentric.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner/mod.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner_compound.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner_epochs.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner_epochs_compound.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner_geoid_grids.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/planner_geoid_grids.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-core/src/catalog/operations.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Lookup of operations. |
| `crates/projrs-core/src/proj_string/writer/operation.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/operation.rs` | `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/operation.rs` | `PROJ/src/iso19111/operation/projbasedoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/datum.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/datum.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/grid.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/grid.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/model.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/point_motion.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-db/tests/point_motion.rs` | `PROJ/test/unit/test_factory.cpp` | © 2018 Even Rouault. Point motion tests. |
| `crates/projrs-db/tests/point_motion.rs` | `PROJ/test/unit/test_coordinates.cpp` | © 2018 Even Rouault. Point motion tests. |
| `crates/projrs-db/tests/point_motion.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Point motion tests. |
| `crates/projrs-core/src/proj_string/writer/shift/mod.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/mod.rs` | `PROJ/src/iso19111/operation/transformation.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-core/src/proj_string/writer/shift/mod.rs` | `PROJ/src/iso19111/crs.cpp` | © 2018 Even Rouault. Export of operations. |
| `crates/projrs-db/src/object_builder/planning.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Lookup of operations. |
| `crates/projrs-db/src/object_builder/planning_datums.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Lookup of operations. |
| `crates/projrs-db/src/object_builder/planning_joins.rs` | `PROJ/src/iso19111/factory.cpp` | © 2018 Even Rouault. Lookup of operations. |
| `crates/projrs-core/src/conversion/inverse_form.rs` | `PROJ/src/iso19111/operation/conversion.cpp` | |
| `crates/projrs-core/src/conversion/inverse_form.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | |
| `crates/projrs-core/src/conversion/inverse_form.rs` | `PROJ/src/iso19111/io.cpp` | |
| `crates/projrs-core/src/wkt/writer/operation.rs` | `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | |
| `crates/projrs-core/src/wkt/writer/operation.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp` | |
| `crates/projrs-core/src/projjson/writer/operation.rs` | `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | |
| `crates/projrs-core/tests/operation_texts.rs` | `PROJ/test/unit/test_io.cpp` | Expected values from upstream. |
| `crates/projrs-db/tests/factory_search.rs` | `PROJ/test/unit/test_factory.cpp` | Expected values from upstream. |
| `crates/projrs-db/tests/factory_fake.rs` | `PROJ/test/unit/test_factory.cpp` | Expected values from upstream. |
| `crates/projrs-db/tests/crs_operations.rs` | `PROJ/test/unit/test_crs.cpp` | © 2018 Even Rouault. Expected values from upstream. |
| `crates/projrs-db/tests/proj_string_operations.rs` | `PROJ/test/unit/test_io.cpp` | © 2018 Even Rouault. Expected values from upstream. |
| `crates/projrs-db/tests/fake_database/mod.rs` | `PROJ/test/unit/test_factory.cpp` | Expected values from upstream. |

## Data in published packages

`crates/projrs-data/data/projrs.catalog` is not in Git. `cargo xtask build-db`
makes it from `PROJ/data/sql`, and the published package `projrs-data` contains
it. Its rows come from the EPSG dataset (IOGP terms of use) and from the other
sources of `proj.db`; see `PROJ/COPYING`. Before the first release, the package
needs the notices that these terms ask for.
| `crates/projrs-core/src/conversion/join.rs` | `PROJ/src/iso19111/operation/concatenatedoperation.cpp` | © 2018 Even Rouault. Joining operations. |
| `crates/projrs-core/src/conversion/join.rs` | `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. Area and accuracy of joined operations. |
| `crates/projrs-core/tests/c_api_operations.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/c_api_operations.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs/tests/c_api_operations.rs` | `PROJ/test/unit/test_c_api.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/transformations_to_proj.rs` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. Ported tests. |
| `crates/projrs-db/tests/data/etrs89_to_nap.wkt` | `PROJ/test/unit/test_operationfactory.cpp` | © 2018 Even Rouault. A text of a ported test. |
| `crates/projrs-db/tests/planner_recorded.rs`, `tests/data/reference/searches/` | `PROJ/test/unit/test_operationfactory.cpp` | Searches of the unit tests, recorded with upstream. |
| `crates/projrs-core/tests/operation_upstream.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Expected values from upstream. |
| `crates/projrs-core/tests/operation_upstream_more.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Expected values from upstream. |
| `crates/projrs-core/tests/operation_upstream_wkt.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Expected values from upstream. |
| `crates/projrs-core/src/conversion/input_time.rs` | `PROJ/src/iso19111/operation/singleoperation.cpp`, `PROJ/src/iso19111/operation/concatenatedoperation.cpp`, `PROJ/src/iso19111/operation/oputils.cpp` | © 2018 Even Rouault. |
| `crates/projrs-db/tests/operation_upstream.rs` | `PROJ/test/unit/test_operation.cpp` | © 2018 Even Rouault. Expected values from upstream. |

## Polynomials of the kernels

`crates/projrs-kernels/src/transcendental/` has the coefficients of FreeBSD's `msun`,
the same that the `libm` crate uses. Its notice: © 1993 by Sun Microsystems, Inc. All
rights reserved. Developed at SunSoft, a Sun Microsystems, Inc. business. Permission to
use, copy, modify, and distribute this software is freely granted, provided that this
notice is preserved.
