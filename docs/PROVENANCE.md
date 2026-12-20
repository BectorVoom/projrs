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
| `crates/projrs-core/src/unit.rs` | `PROJ/src/iso19111/common.cpp` | © 2018 Even Rouault. `UnitOfMeasure` and `Measure`. |
| `crates/projrs-core/src/unit.rs` | `PROJ/src/iso19111/static.cpp` | © 2018 Even Rouault. Unit constants. |
| `crates/projrs-core/src/unit.rs` | `PROJ/src/units.cpp` | Linear and angular unit tables. |
| `crates/projrs-ops/src/projection/frame.rs` | `PROJ/src/fwd.cpp` | © 2000 Frank Warmerdam, © 2018 Thomas Knudsen / SDFE |
| `crates/projrs-ops/src/projection/frame.rs` | `PROJ/src/inv.cpp` | © 2000 Frank Warmerdam, © 2018 Thomas Knudsen / SDFE |
| `crates/projrs-ops/src/projection/frame.rs` | `PROJ/src/adjlon.cpp` | |
| `crates/projrs-ops/src/projection/lcc.rs` | `PROJ/src/projections/lcc.cpp` | |
| `crates/projrs-ops/src/projection/merc.rs` | `PROJ/src/projections/merc.cpp` | |
| `crates/projrs-ops/src/projection/tmerc.rs` | `PROJ/src/projections/tmerc.cpp` | Poder/Engsager part based on code by K. Poder and K. Engsager, used upstream by permission of KMS, Denmark |

## Test data

| Files | Origin |
| --- | --- |
| `tests/data/reference/*.txt` | Output of the upstream snapshot, made by `cargo xtask gen-reference` from `tests/equivalence/cases/`. `tests/data/MANIFEST.json` records the compiler, glibc, and file hashes. |
