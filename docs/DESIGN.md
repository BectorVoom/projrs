# projrs: Design for a Pure-Rust Port of PROJ

| Field | Value |
| --- | --- |
| Status | Accepted. Phase 0 is implemented, except for the CI run on macOS and Windows. |
| Date | 2026-12-20 |
| Upstream reference | PROJ 9.10.0 development snapshot, `OSGeo/PROJ@be5018c6`, vendored read-only at `PROJ/` |
| Upstream database | Layout 1.7, EPSG v13.111 (2026-12-11), PROJ-data 1.26 |
| Rust toolchain | Edition 2024, MSRV 1.95, `rust-toolchain.toml` pins 1.100.1 |
| Compute stack (optional) | CubeCL `=0.11.4` (resolves to wgpu 30) |
| Error libraries | `thiserror` 2.0.x in libraries; `anyhow` 1.0.x in binaries, tests, benches, and `xtask` |
| License | MIT OR Apache-2.0, with upstream MIT notices retained (see `docs/PROVENANCE.md`) |

The MSRV is set by CubeCL 0.11.4, whose dependency tree declares `rust-version = 1.95`. Without CubeCL the floor would be 1.89, set by `rusqlite` 0.44. The workspace uses one MSRV for all crates.

"Upstream" below always means the vendored snapshot. Paths starting with `PROJ/` refer to it.

## 1. Goals and Non-Goals

### 1.1 Goals

| ID | Goal | Measured by |
| --- | --- | --- |
| G1 | Behavioral equivalence with upstream within the tolerances in section 7.4 | Equivalence suite and upstream `.gie` files |
| G2 | Idiomatic Rust, split into a core, optional features, and optional GPU acceleration | Dependency rules in section 3.2, checked by `xtask check` |
| G3 | `--no-default-features` builds with zero C/C++ dependencies | `xtask check --minimal` rejects any package that sets `links` to a native library or depends on `cc`, `cmake`, or `bindgen` |
| G4 | Correctness verified against reference PROJ | Unit, E2E, and equivalence tests (section 7) |
| G5 | Same CPU results on Linux, macOS, and Windows | Bitwise comparison of CPU outputs between CI platforms |
| G6 | A Rust equivalent for the entire upstream public API: all 294 functions in `proj.h`, all 21 in `geodesic.h`, and the public classes in `PROJ/include/proj/*.hpp` | `xtask api-coverage` (section 2.4) |
| G7 | All 192 operations registered in `PROJ/src/pj_list.h` | Equivalence suite; operations are delivered in the tier order of section 9 |

### 1.2 Non-Goals

- A C ABI. projrs exports no `extern "C"` functions, ships no headers, and is not a drop-in replacement for `libproj`. API coverage means equivalent Rust functions, not the same names or signatures.
- SWIG or other foreign-language bindings.
- Bitwise equality with upstream. The two use different math libraries (section 4.3).
- Modifying `proj.db` from library code. Only `xtask build-db` creates it. As upstream does, the library can generate the SQL `INSERT` statements for a custom object; the caller runs them.

## 2. Mapping PROJ to Rust

### 2.1 Components

| Upstream component | Upstream source | Rust location |
| --- | --- | --- |
| `pj_ctx` (`PJ_CONTEXT`), `projCppContext` | `src/ctx.cpp`, `src/proj_internal.h` | `projrs::Context` (handles), `projrs_core::settings::Settings` (plain data) |
| Search paths, `proj.ini` | `src/filemanager.cpp`, `data/proj.ini` | `projrs_core::settings` |
| CRS, datum, coordinate system, and metadata classes | `src/iso19111/{crs,datum,coordinatesystem,metadata,common}.cpp` | `projrs_core::{crs, datum, coordinate_system, metadata}` |
| WKT1/WKT2 parse and export | `src/iso19111/io.cpp`, `src/wkt{1,2}_grammar.y` | `projrs_core::wkt` (hand-written recursive descent) |
| PROJJSON parse and export | `src/iso19111/io.cpp`, `schemas/v0.7` | `projrs_core::projjson` |
| PROJ string parsing | `src/iso19111/io.cpp`, `src/init.cpp`, `src/param.cpp` | `projrs_core::proj_string` |
| Ellipsoids, units, prime meridians | `src/{ellps,units,ell_set,datums}.cpp` | `projrs_core::{ellipsoid, unit, prime_meridian}` |
| Geodesics | `src/geodesic.c` | `projrs_core::geodesic` |
| `AuthorityFactory`, `DatabaseContext` | `src/iso19111/factory.cpp` | `projrs_core::catalog::Catalog` (trait), `projrs_db::{CompactCatalog, SqliteCatalog}` (implementations) |
| `CoordinateOperationFactory` | `src/iso19111/operation/coordinateoperationfactory.cpp` | `projrs_ops::planner` |
| Conversion and transformation data, method and parameter names, ESRI mappings | `src/iso19111/operation/{parammappings,esriparammappings,conversion,transformation}.cpp` | `projrs_core::conversion`, because a projected CRS contains its conversion |
| Projections (`PJ` objects) | `src/projections/*.cpp` | `projrs_ops::projection::<name>`, one module per upstream file |
| Conversions | `src/conversions/*.cpp` | `projrs_ops::conversion` |
| Transformations | `src/transformations/*.cpp` | `projrs_ops::transformation` |
| Pipelines | `src/pipeline.cpp` | `projrs_ops::pipeline` |
| `proj_create_crs_to_crs` candidate selection | `src/crs_to_crs.cpp`, `src/trans.cpp` | `projrs::Transformer` |
| `proj_trans_bounds`, `proj_factors` | `src/{trans_bounds,factors,deriv}.cpp` | `projrs::bounds`, `projrs::factors` |
| Grid formats | `src/grids.cpp` | `projrs_grids::format::{ntv1, ntv2, ctable2, gtx, geotiff}` |
| Remote files and chunk cache | `src/networkfilemanager.cpp` | `projrs_grids::network`, `projrs_db::chunk_database` |
| `cs2cs`, `proj`, `invproj`, `projinfo`, `cct`, `gie`, `geod`, `projsync` | `src/apps/` | `projrs-cli`, one binary each |

### 2.2 Translation Principles

| Upstream pattern | Rust rule |
| --- | --- |
| `NNPtr`/`shared_ptr` object graphs | Owned values. `Arc` only where objects are genuinely shared, such as a datum used by many CRSs. No `Weak` back-references; pass the parent as an argument. |
| Virtual class hierarchies | Enums for closed sets (`Crs`, `Datum`); traits for open sets (`Operation`, `Catalog`, `GridSource`). All traits require `Send + Sync`. |
| `void *opaque` plus function pointers in `PJconsts` | One struct per operation implementing `Operation`. Parameters are validated in the constructor, and the struct is immutable afterwards. |
| `errno` on the context or `PJ` | `Result`. Batch calls also return a per-point status. |
| `pj_log` warnings | `Warning` values collected in `Outcome<T> { value, warnings }` and mirrored to `tracing`. A warning never becomes an error. |
| Global tables and caches, environment reads at arbitrary points | No global mutable state. Settings, search paths, grid caches, and database handles live in `Context`. Only `Context::from_env()` reads the environment. |
| Mutexes around shared caches | Interior mutability only in `GridCache`, `ChunkCache`, and the SQLite connection pool, because these are written while shared between threads. |

`Context` is `Clone + Send + Sync`; a clone shares the same caches through `Arc`. Upstream's "one context per thread" rule does not apply.

### 2.3 Core Traits

```rust
// projrs_core::operation
pub trait Operation: Send + Sync + std::fmt::Debug {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError>;
    /// Returns `TransformError::NoInverse` if the operation is one-way.
    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError>;
    fn has_inverse(&self) -> bool;
    fn input_units(&self) -> IoUnits;
    fn output_units(&self) -> IoUnits;
}

// projrs_core::catalog
pub trait Catalog: Send + Sync {
    fn crs(&self, id: &AuthorityCode) -> Result<Crs, CatalogError>;
    fn operations_between(
        &self, source: &AuthorityCode, target: &AuthorityCode,
    ) -> Result<Vec<OperationRecord>, CatalogError>;
    fn grid_info(&self, name: &str) -> Result<Option<GridInfo>, CatalogError>;
    fn metadata(&self, key: &str) -> Result<Option<String>, CatalogError>;
}

// projrs_grids::source
pub trait GridSource: Send + Sync {
    fn open(&self, name: &str) -> Result<std::sync::Arc<dyn GridSet>, GridError>;
    fn is_available(&self, name: &str) -> bool;
}
```

`Coord` is `#[repr(C)] struct Coord { x: f64, y: f64, z: f64, t: f64 }`. The fixed layout is for copying batches to GPU buffers, not for C callers. `TransformError` is `Copy` and does not allocate, because it is created in the per-point path.

### 2.4 Public API Coverage

Every public upstream function has a Rust equivalent. The table groups the 294 functions in `proj.h` and the 21 in `geodesic.h`.

| Upstream API group | Functions | Rust API | Phase |
| --- | --- | --- | --- |
| Lifetime: `proj_*_destroy`, `proj_clone`, `proj_context_clone`, `proj_assign_context`, `proj_cleanup` | 17 | `Drop` and `Clone`; `Transformer::with_context` | 1 |
| Errors and logging: `proj_errno*`, `proj_context_errno*`, `proj_log_*` | 9 | `Result`, `Error::upstream_code`, `tracing` | 1 |
| Context, files, network, and grid cache: `proj_context_*`, `proj_grid_cache_*`, `proj_download_file` | 21 | `Context::builder()`, traits `FileSystem` and `NetworkClient`, `Context::{is_download_needed, download_file}` | 1 (files), 3 (network, cache) |
| Database settings: `proj_context_*_database_*`, `proj_context_set_sqlite3_vfs_name` | 6 | `Context::{database_info, database_structure}`, `ContextBuilder::{database_path, sqlite_vfs}` | 1 |
| Database queries, identification, and insert statements | 17 | `Context::catalog()`, `Crs::identify`, `InsertSession` | 1 |
| Object inspection and export: `proj_get_*`, `proj_crs_*`, `proj_cs_*`, `proj_coordoperation_*`, `proj_as_*` | 61 | Methods on `Crs`, `Datum`, `CoordinateSystem`, `Ellipsoid`, `CoordinateOperation` | 1 (CRS), 2 (operations) |
| Object construction and editing: `proj_create_*_crs`, `proj_create_cs`, `proj_alter_*`, `proj_crs_promote_to_3D`, and similar | 35 | Builders such as `ProjectedCrs::builder()`, and `Crs::{with_name, with_id, promote_to_3d, demote_to_2d}` | 1 |
| Conversion constructors: `proj_create_conversion_*` | 71 | One constructor each on `Conversion`, such as `Conversion::transverse_mercator(params)` | 2 |
| Operation planning: `proj_create_operations`, `proj_operation_factory_context_*` | 16 | `OperationPlanner::builder()`, returning `Vec<CoordinateOperation>` | 2, 3 (grid-aware) |
| Transformation: `proj_create`, `proj_create_crs_to_crs`, `proj_trans*`, `proj_area_*`, `proj_factors`, `proj_roundtrip` | 21 | `Transformer`, `AreaOfInterest`, `Transformer::{transform, transform_batch, transform_bounds, factors, round_trip}` | 2 |
| Distances: `proj_lp_dist`, `proj_geod`, and similar | 6 | `projrs::geodesic`, `Coord::distance_xy`, `Coord::distance_xyz` | 2 |
| Information, lists, and angle formatting: `proj_info`, `proj_grid_info`, `proj_list_*`, `proj_dmstor`, `proj_rtodms2` | 14 | `projrs::info`, `projrs::registry`, `projrs::angle` | 2, 3 (grid info) |
| Geodesics: `geod_*` | 21 | `projrs::geodesic::{Geodesic, GeodesicLine, GeodesicPolygon}` | 2 |

Rules:

- **C++ API.** The public classes in `PROJ/include/proj/*.hpp` (`crs`, `datum`, `coordinatesystem`, `coordinateoperation`, `coordinates`, `metadata`, `common`, `io`, `util`) are covered by the types in `projrs-core` and `projrs-ops`. Coverage is tracked per public method. `nn.hpp` is pointer plumbing and maps to ownership.
- **Deprecated functions** map to the same Rust API as their replacement.
- **Callbacks** such as `proj_context_set_fileapi` and `proj_context_set_network_callbacks` become the traits `FileSystem` and `NetworkClient`. A custom `NetworkClient` works without the `network` feature.
- **Feature limits.** `sqlite_vfs`, `database_structure`, and running queries on a custom `proj.db` need the `sqlite` feature. Insert statements do not.

**Enforcement.** `docs/api-coverage.toml` has one entry per upstream function or public method, with its Rust path, phase, status, and test name. A function replaced by a language feature, such as `proj_destroy`, has the status `language` and a one-line reason. `cargo xtask api-coverage` reads the upstream headers and fails if a declaration has no entry, an entry names a Rust path that does not exist, or an item due in a finished phase is not done. A named test must run, must not be empty, and must use the item. The check runs in the `lint` job, so an upstream update that adds a function cannot go unnoticed. `cargo xtask test-coverage` does the same for upstream's unit tests with `docs/test-coverage.toml`.

## 3. Workspace and Module Architecture

### 3.1 Layout

```text
projrs/
├── Cargo.toml              # virtual workspace; exclude = ["PROJ"]
├── rust-toolchain.toml
├── clippy.toml
├── AGENTS.md               # contributor and agent rules, xtask commands
├── docs/                   # DESIGN.md, PROVENANCE.md, TOLERANCES.md, api-coverage.toml,
│                           # test-coverage.toml, design/ (phase details, Quint, Lean)
├── crates/
│   ├── projrs-core/
│   ├── projrs-data/        # the compact catalog for `embedded-db`
│   ├── projrs-db/
│   ├── projrs-grids/
│   ├── projrs-ops/
│   ├── projrs-kernels/
│   ├── projrs-compute/
│   ├── projrs/             # facade
│   ├── projrs-cli/
│   └── projrs-test-support/
├── tests/
│   ├── equivalence/        # workspace package
│   └── data/               # generated references and MANIFEST.json
├── benches/                # workspace package
├── xtask/
└── PROJ/                   # upstream, read-only, not a workspace member
```

`PROJ/` keeps its existing upper-case name. `xtask lint-source` fails if a change touches `PROJ/` without also updating the snapshot hash in `docs/PROVENANCE.md`.

### 3.2 Crates and Dependencies

| Crate | Responsibility | Internal dependencies |
| --- | --- | --- |
| `projrs-core` | CRS model, WKT, PROJJSON, PROJ strings, geodesics, scalar math, `Operation` and `Catalog` traits, settings | none |
| `projrs-data` | The compact catalog as bytes, for `embedded-db` (`docs/design/phase1.md` section 5.8) | none |
| `projrs-db` | `Catalog` implementations: `CompactCatalog` (pure Rust, always built) and `SqliteCatalog` (feature `sqlite`); all SQL lives here | `projrs-core` |
| `projrs-grids` | Grid formats, interpolation, virtual file system, caches | `projrs-core` |
| `projrs-ops` | Projections, conversions, transformations, pipelines, operation planner | `projrs-core`, `projrs-grids` |
| `projrs-kernels` | CubeCL kernels and f64 transcendentals; no device management | `projrs-core` |
| `projrs-compute` | Threads for batches on the CPU, device probing, dispatch, buffers, fallback | `projrs-core`; `projrs-kernels` is optional |
| `projrs` | Facade: `Context`, `Transformer`, `Error`, re-exports | all of the above except `projrs-kernels`; `projrs-data` is optional |
| `projrs-cli` | Command-line programs | `projrs` |
| `projrs-test-support` | Reference loader, comparators; never published | `projrs-core` |

`projrs-ops` depends on the `Catalog` trait, not on `projrs-db`. The planner therefore works the same with either catalog. `xtask check` compares `cargo metadata` with this table and fails on any extra edge.

**Package names.** The crates use the `projrs` prefix because `proj` and `proj-core` on crates.io belong to other projects (`georust/proj` and `roteiro-gis/proj-rust`). The command-line programs keep upstream's names, such as `cs2cs` and `projinfo`. All crates set `publish = false` until the first release.

### 3.3 Unsafe Code

Every library crate sets `#![deny(unsafe_code)]`. Only these modules may use `#[allow(unsafe_code)]`:

| Module | Reason | Conditions |
| --- | --- | --- |
| `projrs_grids::vfs::mmap` | `memmap2::Mmap::map` is unsafe because another process may truncate the file | Feature `mmap` only; read-only mapping; documented in `Context::builder().mmap_grids(bool)` |
| `projrs_compute::buffer` | CubeCL's `from_raw_parts` constructors for kernel arguments are unsafe | Lengths come from the allocation being bound; launches use the checked mode |

`projrs-core` has no exceptions. Each unsafe block needs a `// SAFETY:` comment, enforced by `clippy::undocumented_unsafe_blocks`. `xtask lint-source` rejects `allow(unsafe_code)` outside these two modules.

### 3.4 Feature Matrix (`projrs` Facade)

| Feature | Default | Enables | Native code |
| --- | --- | --- | --- |
| `sqlite` | yes | `SqliteCatalog` through `rusqlite` with `bundled`, which reads `proj.db` and `PROJ_AUX_DB`; GeoPackage TIN shift files | C (SQLite) |
| `geotiff` | yes | GeoTIFF grids through `tiff` with only `deflate` and `lzw` | none |
| `mmap` | yes | Memory-mapped local grids | none |
| `parallel` | yes | `rayon` for CPU batches | none |
| `embedded-db` | no | The compact catalog compiled into the binary | none |
| `network` | no | HTTP range reads through `ureq` and `rustls` | C and assembly (TLS crypto) |
| `vulkan` | no | `projrs-compute` with `cubecl/vulkan` | system Vulkan driver |
| `metal` | no | `projrs-compute` with `cubecl/metal` | system Metal framework |
| `cuda` | no | `projrs-compute` with `cubecl/cuda` | CUDA toolkit |
| `rocm` | no | `projrs-compute` with `cubecl/rocm` | ROCm/HIP |
| `testing` | no | `#[doc(hidden)] pub mod testing` | none |

Features are additive: enabling one never removes an API or changes a CPU result. `--all-features` is not supported, because no single OS has every GPU SDK. `xtask check` runs these sets instead:

| Set | Linux | macOS | Windows |
| --- | --- | --- | --- |
| minimal | `--no-default-features`, with and without `embedded-db` | same | same |
| default | default features | same | same |
| full | default, `embedded-db,network,testing` | same | same |
| GPU | default, `vulkan,testing` | same | same |
| vendor | `cuda,rocm`: only the types, which needs no SDK | same | same |

**What the minimal build does.** It parses WKT, PROJJSON, and PROJ strings; runs pipelines; reads NTv1, NTv2, CTable2, and GTX grids; and resolves codes such as `EPSG:4326` through `CompactCatalog`. The catalog file is found on the search paths. `--no-default-features --features embedded-db` needs no data file at run time and is still free of C. A build from this repository needs `cargo xtask build-db` first. If no catalog is found, code lookups return `Error::CatalogUnavailable`. The minimal build cannot read `proj.db`, `PROJ_AUX_DB`, or GeoPackage files.

### 3.5 Naming and Lints

```toml
# Cargo.toml
[workspace.lints.rust]
unsafe_code = "deny"
missing_docs = "warn"

[workspace.lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
upper_case_acronyms = "deny"
wrong_self_convention = "deny"
fn_params_excessive_bools = "deny"
undocumented_unsafe_blocks = "deny"
disallowed_names = "deny"
disallowed_methods = "deny"

# clippy.toml
upper-case-acronyms-aggressive = true
avoid-breaking-exported-api = false
max-fn-params-bools = 1
disallowed-names = ["foo", "bar", "baz", "tmp", "data2", "stuff"]
disallowed-methods = [
  { path = "f64::sin", reason = "use projrs_core::float_math" },
  # Same entry for every other transcendental, and for f64::mul_add.
]
```

Every crate inherits the workspace lints. Test, bench, CLI, and `xtask` crates relax `unwrap_used`, `expect_used`, and `panic` with a crate-level `#![allow]`, because Cargo does not let a crate override individual inherited lints in its manifest.

`xtask lint-source` covers what Clippy cannot:

- Rejects modules named `util`, `utils`, `helper`, `helpers`, `common`, `misc`, or `shared`.
- Rejects `#[test]` and `#[cfg(test)]` under any `src/`.
- Requires an `// Upstream: PROJ/src/...` header in each ported file.
- Rejects `a * b + c` patterns in `projrs-kernels` (section 4.4). This rule is added in Phase 4, with the first kernel.

Types use `Crs`, `Wkt`, and `Utm`, not `CRS`, `WKT`, and `UTM`.

## 4. Compute and Precision Strategy

### 4.1 Boundary Between Plain Rust and CubeCL

| Work | Implementation | Reason |
| --- | --- | --- |
| CRS parsing and export, planning, database lookup | Plain Rust | Branching, strings, and I/O |
| Pipeline compilation | Plain Rust | Runs once per transformer |
| Single-point transforms | Plain Rust (`Operation`) | Device launch costs far more than one point |
| Batches on CPU | Plain Rust, `rayon` chunks of 4,096 points | Same code as single-point, so same bits |
| Large arrays and rasters on GPU | CubeCL kernels in `projrs-kernels` | One kernel source for CUDA, ROCm, and Vulkan |

The `cpu` backend is the plain Rust path, not CubeCL's CPU runtime, which brings in LLVM. CI tests the kernels with Mesa's lavapipe on machines without a GPU.

A pipeline runs on a GPU only if every step has a kernel. Pipelines are not split between devices. The first kernel set is `unitconvert`, `axisswap`, `cart`, `helmert`, `tmerc`/`utm`, `lcc`, `merc`/`webmerc`, `laea`, `aea`, `stere`, `hgridshift`, and `vgridshift`.

### 4.2 Capability Probing

CubeCL exposes `DeviceProperties`, but not everything needed here. `projrs-compute` defines its own `DeviceInfo` and fills it from `DeviceProperties` plus small probe kernels that run once per device:

```rust
#[non_exhaustive]
pub struct DeviceInfo {
    pub backend: Backend,          // Wgpu, Cuda, Rocm
    pub index: usize,
    pub kind: DeviceKind,          // Dedicated, Integrated, Virtual, Software
    pub f64_arithmetic: bool,      // TypeUsage::Arithmetic and TypeUsage::Buffer for f64
    pub max_buffer_bytes: u64,
}
```

A probe also checks that NaN, infinities, and -0 pass through a kernel unchanged. A device that changes them is not used at all.

### 4.3 Numeric Rules

| Topic | Rule |
| --- | --- |
| Fast-math | Never used. Kernels do not set CubeCL's `fast_math` attribute; `xtask lint-source` rejects it. |
| CPU transcendentals | All calls go through `projrs_core::float_math`, backed by the `libm` crate. Results do not depend on the system math library. |
| CPU FMA | Not used. Rust does not contract `a * b + c`, and `f64::mul_add` is disallowed. |
| Reference build | Upstream is compiled with `-ffp-contract=off`. GCC contracts by default on targets with FMA, which would make references depend on the architecture. |
| GPU transcendentals | Implemented in `projrs_kernels::transcendental` from f64 `+ - * /`, `sqrt`, and `fma`. Backend built-ins are not used for f64. |
| Iteration | Iteration limits and stopping tests match upstream exactly, for example 5 Newton steps in `pj_sinhpsi2tanphi` (`PROJ/src/phi2.cpp`). Kernels use the same limits with a per-point "done" mask. |

Two properties of CubeCL 0.11.4 drive the GPU rules:

1. **f64 trigonometry on Vulkan is unavailable.** `cubecl-spirv` lowers `sin`, `cos`, and similar operations to `GLSL.std.450` instructions, which are defined only for 16-bit and 32-bit floats. The device can still report f64 support.
2. **Contraction cannot be turned off.** `cubecl-cuda` passes no `--fmad` option to NVRTC and `cubecl-hip` passes no `-ffp-contract` option, so the compiler defaults apply, and both defaults allow contraction. `cubecl-spirv` emits no `NoContraction` decoration.

### 4.4 FMA in Kernels

Because contraction cannot be disabled, kernels leave the compiler nothing to contract:

- Write every multiply-add as an explicit `fma(a, b, c)`.
- Write `a * b - c * d` as `fma(a, b, -(c * d))`.
- Do not use error-free product transforms. Vulkan allows `Fma` to be a separate multiply and add, and the driver RADV does that.

GPU results therefore differ from CPU results in the last bits. That difference is covered by tolerance class `gpu-strict` in section 7.4.

### 4.5 Precision Modes

| Mode | Behavior |
| --- | --- |
| `strict` (default) | f64 only. A device without f64 arithmetic is not eligible. |
| `reduced` | Allows f32 kernels. For display use only, with class `gpu-reduced` tolerances. Must be requested explicitly. There are no such kernels yet, so it now works like `strict`. |

Metal has no f64, so `strict` on macOS always runs on the CPU. An f32 value near 10,000,000 m has a spacing of 1 m, so f32 can never meet the strict tolerances.

### 4.6 Dispatch and Fallback

| Variable | Values | Default | Effect |
| --- | --- | --- | --- |
| `PROJRS_COMPUTE_BACKEND` | `auto`, `cpu`, `wgpu`, `cuda`, `rocm` | `auto` | Backend choice. `wgpu` means Vulkan on Linux and Windows, Metal on macOS. |
| `PROJRS_COMPUTE_DEVICE` | device index | `0` | Device within the backend |
| `PROJRS_COMPUTE_FALLBACK` | `cpu`, `error` | `cpu` for `auto`; `error` for a named backend | Action when the backend cannot run the pipeline |
| `PROJRS_COMPUTE_MIN_POINTS` | integer | `65536` | Smallest batch that `auto` sends to a GPU |
| `PROJRS_COMPUTE_PRECISION` | `strict`, `reduced` | `strict` | Section 4.5 |
| `PROJRS_CPU_THREADS` | integer | all logical cores | Size of the `rayon` pool owned by the context |

Rules, in order:

1. Builder settings override environment variables. An invalid value is an error, not a warning.
2. `auto` tries `cuda`, `rocm`, `wgpu`, then `cpu`, and takes the first that is compiled in, present, eligible for the precision mode, and has kernels for every step. It leaves out Vulkan devices that are software or a part of the CPU, because the CPU path is faster (`docs/design/phase4.md` section 9).
3. The choice depends only on settings, device capabilities, the pipeline, and the point count. It never depends on timing or load.
4. The choice is made once per batch. If a device fails mid-batch, the whole batch is rerun on the CPU or returns an error, according to the fallback setting. Output never mixes backends.
5. Each batch result reports the backend used and, if it fell back, the reason.

The default of 65,536 points is a starting value. It needs a measurement on a GPU with its own memory, which Phase 4 did not have.

Upstream variables keep their names and meaning: `PROJ_DATA`, `PROJ_LIB`, `PROJ_AUX_DB`, `PROJ_NETWORK`, `PROJ_NETWORK_ENDPOINT`, `PROJ_USER_WRITABLE_DIRECTORY`, `PROJ_ONLY_BEST_DEFAULT`, and `PROJ_DEBUG`. The CLI programs get no compute flags, so their options stay the same as upstream.

## 5. Error Handling

Each library crate has one public `#[non_exhaustive]` error enum. Small domain enums such as `CatalogError` and `TransformError` are nested inside it when they cross a trait boundary.

```rust
// projrs-grids
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GridError {
    #[error("grid `{name}` was not found in {searched} locations")]
    NotFound { name: String, searched: usize },
    #[error("{format:?} grid has an invalid header at byte {offset}")]
    InvalidHeader { format: GridFormat, offset: u64 },
    #[error("cannot read grid `{name}`")]
    Read { name: String, #[source] source: std::io::Error },
    #[error(transparent)]
    Core(#[from] projrs_core::CoreError),
}

// projrs (facade)
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error(transparent)]
    Core(#[from] projrs_core::CoreError),
    #[error(transparent)]
    Grid(#[from] projrs_grids::GridError),
    #[error(transparent)]
    Operation(#[from] projrs_ops::OperationError),
    #[error(transparent)]
    Database(#[from] projrs_db::DatabaseError),
    #[cfg(any(feature = "vulkan", feature = "metal", feature = "cuda", feature = "rocm"))]
    #[error(transparent)]
    Compute(#[from] projrs_compute::ComputeError),
    #[error("cannot resolve {id}: no CRS catalog was found")]
    CatalogUnavailable { id: projrs_core::AuthorityCode },
}
```

| Rule | Detail |
| --- | --- |
| Structured fields | Variants carry data, never a message that was formatted earlier. `xtask lint-source` rejects variants whose only field is `message: String`. |
| `#[from]` direction | Only along the edges in section 3.2 |
| No panics in libraries | `unwrap_used`, `expect_used`, and `panic` are denied. Broken internal invariants return `Internal { invariant: &'static str }`. |
| Batches | One bad point does not fail the batch. The result holds a `PointStatus` per point, and failed coordinates are set to `+∞`, as upstream does with `HUGE_VAL`. |
| Upstream codes | `Error::upstream_code() -> Option<i32>` returns the matching `PROJ_ERR_*` value: 1024 range for invalid operations, 2048 range for coordinate errors, 4096 range for others. Tests compare these codes. |

## 6. Catalog and Grid Data

### 6.1 CRS Catalog

There are two sources for the same data: upstream's `proj.db`, and `projrs.catalog`, a compact read-only file generated from it.

- `xtask build-db` joins the SQL files in the order given by `PROJ/data/sql_filelist.cmake` and runs them with `rusqlite`. It checks the MD5 of the SQL against `PROJ/data/sql/proj.db.sql.expected.md5`, using upstream's rule of skipping `metadata` inserts.
- `projrs-db` accepts layout major 1 with minor 7 or later. Anything else returns `DatabaseError::UnsupportedLayout { found, required }`.
- `xtask build-db` then writes `projrs.catalog` from the finished `proj.db`. The file has a magic number, a format version, the source SQL MD5, the EPSG version, and a checksum, followed by sorted tables with indexes for authority code, name, and bounding box. The same input always gives the same bytes.
- `CompactCatalog` reads that file in safe Rust with bounds checks. It rejects an unknown format version or a bad checksum.
- Both catalogs must return the same records in the same order when built from the same data. This keeps the `sqlite` feature from changing results. Both only give access to rows; the code that turns rows into objects and searches them is shared (`docs/design/phase1.md` section 5).
- Lookup order: explicit path, then a path from the file finder, then each search path, then the embedded copy. Within one search path, `proj.db` comes before `projrs.catalog` when `sqlite` is enabled. The first file that exists is used, and a damaged one is an error rather than a reason to continue, because a later file could hold different data. `Context::database_info()` reports the source and the EPSG version.
- SQLite connections are read-only and pooled, because a `rusqlite::Connection` is `Send` but not `Sync`.
- Upstream's two SQL functions, `pseudo_area_from_swne` and `intersects_bbox`, are Rust functions in the shared search code.

### 6.2 Grids

- A grid opens by reading its header only. Values load on demand through mmap, or in blocks through a byte-bounded LRU cache. `Context::builder().grid_cache_bytes(u64)` sets the limit, 256 MiB by default.
- Remote files use upstream's 16 KiB chunks and the `proj.ini` defaults: 300 MB on disk and a TTL of 86,400 s. Network access is off by default.
- The on-disk chunk cache uses its own file, `projrs_cache.db`, so it never shares locks or schema with an installed PROJ.

## 7. Testing and Equivalence Verification

### 7.1 Layout and Runners

All tests live outside `src/`. They run with `cargo nextest run` and must also pass with `cargo test`. Doctests run with `cargo test --doc`, since nextest does not run them. Tests that need crate-private items use `#[doc(hidden)] pub mod testing`, which is compiled only with the `testing` feature and is exempt from semver.

| Layer | Location | Contents |
| --- | --- | --- |
| Unit | `crates/*/tests/` | Behavior of each module. `proptest` round trips for WKT2, PROJJSON, PROJ strings, and pipelines; forward and inverse round trips inside each projection's domain. |
| E2E | `crates/projrs-cli/tests` | CLI runs driven by `PROJ/test/cli/*.yaml`, and `gie` runs of upstream's `.gie` files, read directly from `PROJ/test/`. Cargo builds programs only for the tests of their own package |
| Equivalence | `tests/equivalence` | Generated references from `tests/data` |
| Kernel | `crates/projrs-compute/tests/` | Each kernel against the Rust CPU path, on every available backend |

The `.gie` and GIGS files hold about 7,600 `expect` checks. They are necessary but not sufficient: their most common tolerances range from 0.1 mm to 5 cm, so a port could pass them and still drift. The generated references apply the tighter limits in section 7.4.

### 7.2 Reference Generation

`cargo xtask gen-reference` is the only step that builds C++ PROJ, and developers run it by hand. CI never does.

1. Build `PROJ/` on x86-64 Linux with `-O2 -ffp-contract=off`, inside a podman container. The base image is pinned by digest and its packages by a dated Debian snapshot.
2. Compile the small C driver in `xtask/reference-driver/`, which calls the public PROJ API.
3. Run the case lists in `tests/equivalence/cases/*.toml`.
4. Write results to `tests/data/reference/`, with each float as the 16 hexadecimal digits of its bits, so that no digits are lost.
5. Update `tests/data/MANIFEST.json` with the SHA-256 of each file, the upstream commit, the compiler version, and the glibc version.

CI verifies the manifest hashes. Case lists cover each operation's interior, domain edges, poles, the antimeridian, and NaN and ±∞ inputs.

### 7.3 Fixture Limits and Provenance

| Limit | Value |
| --- | --- |
| One generated reference file | 256 KiB |
| One binary grid fixture in `tests/data` | 512 KiB |
| All of `tests/data` | 26 MiB |

`xtask lint-source` enforces these limits. Larger grids already in `PROJ/data/tests` are read in place, not copied. `docs/PROVENANCE.md` records, for every ported source file and fixture, the upstream path, commit, copyright holders, and license.

### 7.4 Tolerances

`max_decimal_digits(T)` is `T::DIGITS`, the number of decimal digits that `T` always preserves.

| `T` | `max_decimal_digits(T)` | `tol(T) = 10^-(max_decimal_digits(T) - 3)` |
| --- | --- | --- |
| `f64` | 15 | 1e-12 |
| `f32` | 6 | 1e-3 |

How values are compared:

- **Dimensionless values** (scale factors, series coefficients): `|actual - expected| <= tol(T) * max(1, |expected|)`.
- **Linear coordinates:** `|actual - expected| <= max(linear limit, tol(f64) * |expected|)`. The second term takes over above 1,000 km for `closed-form`, where it allows 10 µm at 10,000 km.
- **Angular coordinates:** the absolute limit only. Longitudes are compared modulo 360° only when the expected value is within the limit of ±180°. Longitude is not compared when the expected latitude is within the limit of ±90°, because it has no meaning at a pole.
- **Non-finite values:** the positions of NaN, +∞, and -∞ must match exactly before any finite values are compared.

| Class | Applies to | Compared with | Linear limit | Angular limit |
| --- | --- | --- | --- | --- |
| `exact` | Parsing, export, decoded grid samples, `axisswap`, `noop` | Upstream | 0 | 0 |
| `closed-form` | Forward projections, `cart` forward, `helmert`, forward grid shifts | Upstream | 1e-6 m | 1e-11° |
| `iterative` | Iterative inverses, inverse grid shifts, `horner` inverse | Upstream | 1e-5 m | 1e-10° |
| `gpu-strict` | f64 kernels | Rust CPU | 1e-5 m | 1e-10° |
| `gpu-reduced` | f32 kernels | Rust CPU | 5 m | 5e-5° |

On the ground, 1e-11° is about 1 µm. `tol(f32)` applies only to dimensionless f32 values, never to coordinates.

Phase 0 measured `merc`, `tmerc`, and `lcc` against these limits. The largest deviations were 15 nm and 1.0e-13°, less than 0.5% of the limit (`docs/TOLERANCES.md`). The limits stay as they are until Phase 2 measures the remaining Tier 1 operations. An operation that needs a looser limit gets an entry in `docs/TOLERANCES.md` giving the cause and the measured error. Loosening a limit without that entry fails review.

## 8. Performance Benchmarks

Benchmarks use `criterion` 0.8 in `benches/`. IDs follow `<group>/<operation>/<direction>/<backend>/<points>`, for example `batch/utm/forward/cuda/1000000`.

| Group | Operations | Points | Backends |
| --- | --- | --- | --- |
| `single` | `merc`, `utm`, `lcc`, `helmert`, EPSG:4326 to EPSG:3857 | 1 | `cpu`, `upstream` |
| `batch` | Same, plus a four-step datum-shift pipeline | 1e3, 1e5, 1e6, 1e7 | all |
| `grid` | `hgridshift` on NTv2, `vgridshift` on GTX, each with cold and warm cache | 1e5, 1e6 | all |
| `setup` | Context creation, `EPSG:` lookup, operation planning | not applicable | `cpu`, `upstream` |

`upstream` numbers come from `xtask bench-upstream`, which uses the same driver as `gen-reference` on the same machine. They are for comparison and are not a gate.

`cargo xtask bench-report --baseline <file> --max-regression 10` compares medians with a baseline recorded on the same runner. It exits non-zero if any benchmark is more than 10% slower and the 95% confidence interval excludes zero change. The gate runs only on dedicated hardware, because shared runners are too noisy for a 10% limit.

## 9. Delivery Phases

| Phase | Scope | Exit criteria |
| --- | --- | --- |
| **0. Foundation** | Workspace, lints, `xtask`, CI, reference pipeline, `float_math`, `merc`/`tmerc`/`lcc` as trials | `xtask check` and `lint-source` pass on three OSes. `gen-reference` run twice gives identical files. Tolerances are measured for the three trial projections. The minimal build has no native dependencies. |
| **1. CRS model and database** | CRS types, WKT1/WKT2, PROJJSON, PROJ strings, `projrs-db` with both catalogs, `build-db` | Every non-deprecated EPSG CRS loads. Its WKT2:2019 and PROJJSON match upstream exactly. 100,000 `proptest` round trips pass for each format. `build-db` reproduces upstream's SQL MD5. `CompactCatalog` and `SqliteCatalog` return identical results for every object in the database and for the fixed name and bounding-box queries. The minimal build resolves `EPSG:4326` on all three OSes. |
| **2. Projections and pipelines** | Tier 1 operations, pipelines, `Transformer`, planner without grids | Every Tier 1 operation meets its tolerance class. Every `.gie` case that uses only Tier 1 operations passes. For 500 fixed CRS pairs that need no grids, the planner returns upstream's operations in the same order. |
| **3. Datum grids and network** | All grid formats, shift operations, VFS, chunk cache, grid-aware planning | `geotiff_grids.gie`, `gridshift.gie`, `deformation.gie`, `defmodel.gie`, and `tinshift.gie` pass. Network tests pass against a local HTTP server. Peak memory stays within the cache limit plus 64 MiB when scanning a grid 10 times that limit. |
| **4. GPU batch kernels** | `projrs-kernels`, `projrs-compute`, dispatch | The first kernel set meets `gpu-strict` on CUDA, ROCm, and Vulkan. Every fallback rule has a test. At 1e7 points, `utm` forward on the reference GPU is at least 5 times faster than the CPU path using all cores. |
| **5. CLI and full equivalence** | All CLI programs, Tiers 2 and 3, remaining public API | All of `PROJ/test/cli/*.yaml`, `test/gie`, and `test/gigs` pass with no skipped cases. All 192 registered operations are ported. `xtask api-coverage` reports 100% for `proj.h`, `geodesic.h`, and the C++ headers. |

Phases 1 to 4 also require every API item assigned to that phase in `docs/api-coverage.toml` to be done.

**Operation tiers** set the order of work. All three tiers are required.

| Tier | Contents |
| --- | --- |
| 1 | `pipeline`, `push`, `pop`, `set`, `noop`, `axisswap`, `unitconvert`, `longlat` and aliases, `cart`, `geocent`, `helmert`, `molodensky`, `molobadekas`, `affine`, `merc`, `webmerc`, `tmerc`, `etmerc`, `utm`, `lcc`, `omerc`, `somerc`, `cass`, `stere`, `ups`, `sterea`, `aea`, `laea`, `aeqd`, `col_urban`, `eqc`, `eqearth` |
| 2 | `krovak`, `mod_krovak`, `poly`, `bonne`, `cea`, `nzmg`, `labrd`, `geos`, `ortho`, `gnom`, `ob_tran`, `topocentric`, `horner`, `vertoffset`, `geogoffset`, and the grid-based operations delivered in Phase 3 |
| 3 | Everything else in `pj_list.h`, mostly world-map projections |

Tier 1 is chosen from usage. `PROJ/data/sql/conversion.sql` defines 4,170 EPSG conversions with 57 methods. Transverse Mercator and the 1SP and 2SP forms of Lambert Conic Conformal alone account for 87.2% of them, and Tier 1 covers about 99%.

## 10. CI Matrix

Phase 0 provides `lint` and `test-cpu`. The GPU jobs start in Phase 4 with the first kernel, and `bench` starts when a dedicated runner exists.

| Job | Linux | macOS | Windows | Trigger | Command |
| --- | --- | --- | --- | --- | --- |
| `lint` | yes | no | no | Every PR | `cargo fmt --check`; `cargo xtask lint-source`; `cargo xtask api-coverage`; `cargo xtask test-coverage`; `cargo xtask check --clippy` |
| `test-cpu` | x86-64, arm64 | arm64 | x86-64 | Every PR | `cargo xtask check --minimal`; `cargo nextest run`; `cargo test --doc`; on MSRV and the pinned toolchain |
| `test-wgpu` | Mesa lavapipe | no | GPU runner, nightly | Every PR (Linux) | Kernel tests with `--features vulkan` |
| `test-metal` | no | arm64 | no | Every PR | `--features metal`; checks `gpu-reduced` and the strict fallback to CPU |
| `test-cuda` | self-hosted | no | no | Nightly, and PRs labeled `gpu` | Kernel tests with `--features cuda` |
| `test-rocm` | self-hosted | no | no | Nightly, and PRs labeled `gpu` | Kernel tests with `--features rocm` |
| `bench` | dedicated | no | no | Nightly, and PRs labeled `perf` | `cargo bench`; `cargo xtask bench-report --max-regression 10` |

- GPU jobs set `PROJRS_COMPUTE_FALLBACK=error`, so a missing device fails the job instead of silently testing the CPU. `test-metal` changes this only for its fallback tests.
- `test-cuda` and `test-rocm` are one job, `test-vendor-gpu`. It runs only if the repository variable `GPU_RUNNERS` is `true`, because there are no such runners yet.
- `test-cpu` uploads a hash of all CPU equivalence outputs. A final step compares the hashes across platforms (goal G5).
- Self-hosted runners do not run code from forks without maintainer approval.

## 11. Risks, Decisions, and Open Questions

### 11.1 Risks and Mitigations

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Results drift between system math libraries | Platform-dependent output | Use the `libm` crate everywhere on CPU; compare hashes across platforms; keep the remaining difference from glibc within section 7.4 |
| `libm` is slower than the system library | Slower single-point transforms | Track it in the `single` benchmarks. `float_math` is the only place to change if a replacement is needed. |
| EPSG updates change results | References go stale | Pin the database to the upstream snapshot; change snapshot, database, and references in one PR |
| The embedded catalog makes binaries 13.9 MB larger, and may grow | Large programs; a package over the crates.io limit of 10 MB | `embedded-db` is off by default. The data is its own package, `projrs-data`, 1.6 MB packed (`docs/design/phase1.md` section 5.8). |
| The two catalogs return different results | The `sqlite` feature changes behavior | Full comparison in CI; both are generated from the same `build-db` run |
| Full API coverage grows the scope, especially the C++ classes | Later phases slip | Track progress with `xtask api-coverage`; assign each item to a phase before that phase starts |
| CubeCL API churn (0.12 is in pre-release) | Kernel rewrites | Pin `=0.11.4`; only `projrs-kernels` and `projrs-compute` may import CubeCL; upgrade in separate PRs with full GPU runs |
| Contraction cannot be disabled in CubeCL | GPU results vary by driver | Rules in section 4.4; propose a compiler-option setting to CubeCL |
| Custom f64 transcendentals are wrong in rare cases | Silent GPU errors | Test against `float_math` on 10 million points per function, with extra points near range-reduction boundaries |
| Large grids exhaust memory | Failures on small machines | On-demand loading and a byte-bounded cache (section 6.2) |
| Operation planning has many undocumented rules (8,456 lines in one upstream file) | Different operation chosen, with errors of metres | Port `test_operationfactory.cpp` cases along with the code; compare ordered candidate lists, not only coordinates |
| Porting errors in licensing | Legal exposure | File-level `docs/PROVENANCE.md`; `lint-source` checks upstream headers; keep upstream copyright notices |

### 11.2 Decisions Taken

| ID | Decision | Reason |
| --- | --- | --- |
| D1 | Port from source instead of binding to `libproj` | Required by goal G3 |
| D2 | One scalar implementation in plain Rust and one kernel implementation in CubeCL | Single-point calls must not depend on CubeCL. The cost is two versions of each accelerated operation, kept in line by kernel tests. |
| D3 | `rusqlite` with bundled SQLite in the default build | `proj.db` is an SQLite file and upstream's queries can be reused |
| D4 | Hand-written WKT parser instead of translating the Bison grammars | Better error positions and no generator step |
| D5 | Strict precision never falls back to f32 | A silent loss of metres is worse than a slower result |
| D6 | Environment is read only in `Context::from_env()` | Libraries stay predictable and tests can run in parallel |
| D7 | Upstream test files are read from `PROJ/`, not copied | One source of truth and a smaller repository |
| D8 | Crates are named `projrs` and `projrs-*` | `proj` and `proj-core` are taken on crates.io |
| D9 | The minimal build resolves authority codes through `CompactCatalog` | Code lookup is needed without C. The cost is a second catalog implementation, kept in line by the comparison in Phase 1. |
| D10 | No C ABI, in any phase | Not needed. The public API can follow Rust conventions without keeping C-compatible layouts. |
| D11 | Cover the whole upstream public API | Users can move any PROJ-based code to Rust. The cost is a larger Phase 1 and Phase 5. |

### 11.3 Open Questions

| ID | Question | Recommendation | Decide by |
| --- | --- | --- | --- |
| Q1 | Is f32-pair arithmetic worth adding to give Metal near-f64 precision? | Wait for demand. It needs proof that the Metal compiler preserves error-free transforms. | End of Phase 4 |
| Q2 | How often should the upstream snapshot be updated? | At each upstream release, starting with the final 9.10.0 | End of Phase 0 |
