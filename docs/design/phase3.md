# Phase 3 detailed design: grids and network

This adds detail to `docs/DESIGN.md` sections 6.2 and 9, Phase 3.

## 1. Modules of `projrs-grids`

| Module | Contents | Upstream |
| --- | --- | --- |
| `file` | `GridFile`: an open file that threads can share; `GridFiles`: opens files by name and holds the cache | `filemanager.cpp` |
| `cache` | `BlockCache`: the blocks that were used last, up to a number of bytes, for all grids of a context | the caches in `grids.cpp` |
| `grid` | `Grid<K>` with `K` = `Horizontal`, `Vertical`, or `Generic`; `Hierarchy` puts grids inside each other | `grids.cpp` |
| `list` | `GridList<K>`: the files of one `+grids` parameter; it opens a file again after a change | `grids.cpp` |
| `format` | One file per format. `format::geotiff` has its own reader for TIFF, because upstream leaves that to libtiff | `grids.cpp` |
| `interpolation` | Values between the nodes | `grids.cpp` |
| `vfs` | Files of this computer that are mapped into memory | `filemanager.cpp` |
| `network` | `NetworkClient`, remote files, and the chunk cache in memory | `networkfilemanager.cpp` |

`projrs-ops` gets the files through `Resources::grid_files`. An operation that reads
files has an entry `RegisteredOperation::with_files`. `projrs::Context` implements
`Resources`. It finds files by their names: search paths, then old and new names of the
database, then the network.

## 2. Rules

- A grid never changes. If its file changes on the server, `GridFile::has_changed`
  becomes true, the value is thrown away, and `GridList::retry_after_change` opens the
  file again. After 8 changes during one point, the point fails.
- Opening a grid reads its header only. All values go through the `BlockCache`. Its key
  contains a number that is new for every opened file, so old blocks are never seen.
- No lock is held while a file is read, apart from the lock of that file.
- `value_at` and its relatives check the node and return an error. They never panic,
  because sizes come from files that can be damaged.
- Sizes from a header are checked before memory is reserved.
- An operation keeps nothing from one point to the next, apart from open files. So the
  order of the points and the number of threads never change a result.
- `ContextBuilder::mmap_grids` is off by default. A mapped file that another program makes
  shorter ends this program. It has no effect with a file system of the caller.

## 3. Network

`NetworkClient` stands for upstream's callbacks. `HttpClient` is the default, with the
feature `network`. A remote file is read in chunks of 16 KiB. Chunks are kept in memory
(64 of them), and in a `ChunkStore` if there is one. `projrs-db` has the SQL for a store
in `projrs_cache.db`, and `projrs` connects the two, because `projrs-grids` must not
depend on `projrs-db`.

The store locks its file only while it reads or writes. If another program has the lock for
more than a second, the chunk is loaded from the server. An error of the store is never an
error of a point.

`Context::download_file` loads whole files. It writes them under a temporary name first, so
other programs never see a part of a file.

An error of the network ends the search for an operation in `Transformer`, as in upstream.
Otherwise a less accurate operation would hide the problem.

## 4. Differences from upstream

| Topic | Upstream | projrs |
| --- | --- | --- |
| A file that cannot be read during the inverse of a horizontal shift | The first guess is the result | An error |
| A file that changed and cannot be opened again | A result from the old file, or no grid | An error; the next point tries again |
| `parent_grid_name` equal to `grid_name` in a GeoTIFF | The grid is lost | The extents decide |
| `+t_final=now` | Local time | UTC |
| `GEOGRAPHIC_3D_OFFSET` and `HORIZONTAL_OFFSET` grids in one `gridshift` list | After a point outside the first kind, no point uses it again, and only that one point gets the heights that belong to the second kind | Each point starts again |
| A grid without a usable type in `gridshift` | An error for the first point, then other results | An error for every point |
| A triangulation in a GeoPackage without a triangle at the point | Looks for the nearest triangle in a growing area, and can miss a nearer one | Looks at all triangles |
| Time functions of `defmodel` at exactly the year 0 | 0 for the first point | The value of the function |
| A longitude of minus infinity, with a grid around the whole globe | Column 0 on x86-64, and then NaN without an error | An error |
| A longitude more than 1000 turns away in `defmodel` | Adds turns, without an end for infinite values | An error |
| Compression of GeoTIFF files | What libtiff was built with | None, LZW, and Deflate |
| LZW of files before TIFF 5.0 | Can be read | An error |
| Progress of `download_file` | Not called for the first part of a file with several parts | Called after every part |
| Environment variables for upstream's tests, such as `PROJ_LOCK_MAX_ITERS` | Change the network layer | No effect |

## 5. Formal models

| Model | Shows | Link to the Rust code |
| --- | --- | --- |
| `quint/block_cache.qnt` | The cache stays within its limit, returns only what was loaded for a key, and removes the block that was not used for the longest time | Generated runs, replayed by `crates/projrs-grids/tests/block_cache_model.rs` |
| `quint/remote_file.qnt` | A result never mixes two versions of a remote file; a stable file always gives a result | Generated runs, replayed by `crates/projrs-grids/tests/remote_file_model.rs` |
| `lean/Projrs/Bilinear.lean` | The weights add up to one, a node gives its own value, and neighboring cells agree on their common edge | Table of exact values, checked by `crates/projrs-grids/tests/bilinear_model.rs` |
| `lean/Projrs/GridTree.lean` | The search for the finest grid returns a grid that covers the point, and none of its children does | Table of small trees, checked by `crates/projrs-grids/tests/grid_tree_model.rs` |

## 6. Tests

- `geotiff_grids.gie`, `gridshift.gie`, `deformation.gie`, `defmodel.gie`, and
  `tinshift.gie` run in `tests/equivalence`. Only one block of `gridshift.gie` waits, for
  the projection `krovak` of Tier 2.
- `test_grids.cpp`, `test_network.cpp`, `test_defmodel.cpp`, and `test_tinshift.cpp` are
  listed in `docs/test-coverage.toml`. Network tests use a server on this machine.
- `tests/equivalence/cases/grid.toml` has reference points of every grid operation from
  upstream's compiled code, with points on nodes, edges, corners, seams of subgrids, and
  outside. `tests/data/grids` has deformation models with what upstream's files lack.
- `tests/data/reference/tiff` has files that libtiff wrote, with all kinds of blocks.
- `crates/projrs-grids/tests/memory_limit.rs` reads a grid that is ten times as large as
  the cache, and checks the peak of the memory.
