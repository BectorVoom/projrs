# Phase 4 detailed design: batches on threads and GPUs

This adds detail to `docs/DESIGN.md` sections 4 and 9, Phase 4.

## 1. The path of a batch

`Transformer::transform_batch` gives three things to `projrs_compute::Engine`: the points, a function that writes the operation for a GPU, and a function for a single point on the CPU.

| Part | Contents |
| --- | --- |
| `projrs_core::compute_settings` | `ComputeSettings` and the `PROJRS_*` variables |
| `projrs_core::device_program` | `Program`: an operation as a list of instructions with numbers. Plain data, so `projrs-ops` does not know CubeCL |
| `projrs_ops::ProjOperation::program` | Writes the program, or says which operation has no kernel |
| `projrs_kernels::KernelPlan` | Splits a program into its shape and its numbers |
| `projrs_kernels::run_program` | The one kernel for all operations |
| `projrs_compute::dispatch` | All rules for the choice of a backend, as pure functions |
| `projrs_compute::engine` | Follows the rules, and lets the CPU take over |
| `projrs_compute::device` | Opens devices, and sends chunks to them |

The builder of a context never fails. If a `PROJRS_*` variable has a wrong value, creating a `Transformer` returns `Error::InvalidVariable`. Calling `ContextBuilder::compute` replaces all variables, also wrong ones.

## 2. Programs

CubeCL compiles kernels at run time. The shape of a program, which is the list of its instructions, is a compile-time argument of the kernel. The numbers are in a buffer. So all zones of `utm` share one compiled kernel, and a pipeline runs as one kernel without a pass over the points for each step.

`push` and `pop` become `Save` and `Load` with a fixed slot. A program that needs more than 16 slots has no kernel. `lean/Projrs/SavedSlots.lean` proves that this gives the point of the stacks on the CPU.

An instruction that adds to only one coordinate adds `-0.0` to the others. `0.0` would change `-0.0`, and `atan2` turns that into half a turn.

A transformer that chooses between several operations for each point has no program.

## 3. Rules for kernels

Each rule comes from something that went wrong on a real driver.

- Every multiply-add is an `fma` (`docs/DESIGN.md` section 4.4). `xtask lint-source` checks this.
- A kernel finds NaN and infinity by their bits (`bits.rs`). Drivers assume that `x != x` is false.
- No error-free products: `fma` is not fused with RADV.
- `sin` and similar functions come from `transcendental`, never from CubeCL.
- A structure in CubeCL holds a `let mut` variable, not its value. `point::snapshot` copies a point before it is assigned.
- An odd function returns `x` itself for `x == 0`, because the sum of a series loses the sign of `-0.0`.
- What depends only on the parameters is calculated on the CPU, or is a different `ProjectionKind`.
- A kernel gives NaN for a value that it cannot handle, such as the sine of more than 100,000 radians. The point then gets the status `NEEDS_CPU`, and the whole batch goes to the CPU.

## 4. Running a batch

On the CPU, threads take chunks of 4,096 points. The number of threads never changes a result, and errors keep the order of the points.

A device gets chunks of at most 2^20 points, and at most four at the same time. Threads copy the points of the next chunk while the device works. The points of the caller change only when all chunks are done. If a chunk fails, the CPU can still start from the input.

These end the work of a device: an error or a panic of the driver, a point with `NEEDS_CPU`, and a result with a wrong length. The CPU then transforms the whole batch, or the caller gets `BatchError::Compute` with the input unchanged.

## 5. Points that go to the CPU

Some steps make a rounding error much larger, such as the arcsine of a number close to 1. There, the result of the CPU is itself mostly noise in its last digits, and no kernel can match it. The kernels leave these points to the CPU. One of them sends its whole batch there, so the areas are small:

| Operation | Points |
| --- | --- |
| all | Longitudes beyond 1,000 radians, and other angles beyond 100,000 radians |
| `stere`, not from a pole | Within 29 km of the antipode |
| `laea`, not from a pole | Within 130 km of the antipode; inverse within 9 km of a pole |
| `laea` from a pole | Within about 2 km of that pole, but not the pole itself; inverse at the rim of the map |
| `aea`, `leac` | Forward where the cone has its tip; inverse within 9 km of a pole, but not the pole itself |
| `aea`, `laea` with a flattening above about 1/50 | Inverse within 6 km of a pole |
| `vgridshift` | In a cell with missing nodes, where the others have a weight below 1e-6 |

## 6. Grids

`GridList::device_table` makes a `GridTable` from the files of a list: a header of 15 numbers for each grid, and all nodes as `f32`. The grids are in depth-first order, and each header has the index behind the grids inside it. So a kernel finds the finest grid without a stack.

The headers go into the buffer of parameters, and the nodes into one of their own. The shape of a program does not depend on the grids. A device keeps the nodes of the last four operations.

These have no table, and the batch goes to the CPU with `FallbackReason::Grids`: remote files, which would be loaded completely; grids that are not geographic; and more than 64 million values. A table that could not be made is not tried again.

The longitude at a pole has no meaning, and a kernel can give another one than the CPU. If a vertical grid had different values along its row at the pole, the heights would differ as well. Real grids have one value there.

## 7. Formal models

| Model | Shows | Link to the Rust code |
| --- | --- | --- |
| `quint/batch_run.qnt` | One backend writes all points; an error leaves the points alone; a driver starts only if it could be used; the reason is reported exactly if the CPU took over | Generated runs, replayed by `crates/projrs-compute/tests/models.rs` with GPUs that fail as the model says |
| `lean/Projrs/SavedSlots.lean` | Slots that are chosen while a program is written give the same point as stacks | Table of all short lists of `push` and `pop`, checked by the same file |
| `lean/Projrs/Chunks.lean` | Chunks lose no point and report the same failures in the same order as one loop; the groups of a device reach every point | `threads_do_not_change_results`, `chunks_keep_their_order` |
| `lean/Projrs/FlatGrids.lean` | The search without a stack finds the grid that the CPU finds | The grid tests of `crates/projrs-compute/tests/device` |

No run of `batch_run.qnt` has more than ten steps, so this checks all of them:

```sh
cd docs/design/quint
quint verify --invariant=safe --max-steps=10 batch_run.qnt
```

## 8. Tests

- `tests/device/functions.rs` compares every function of `transcendental` with `float_math`: random points in several ranges, neighbors of the places where the formula changes, and special values. `PROJRS_TEST_POINTS` sets the number of points. With 10,000,000 points for each function, the largest error is 5 units in the last place, and 16 for `pow`.
- `tests/device/programs.rs` compares whole operations in both directions with the CPU, against `gpu-strict`, on every device of the machine. Errors must be the same as well.
- The error of a longitude counts as the distance on the ground: it is multiplied by the cosine of the latitude. At a pole, any longitude is right.
- For large coordinates, the limit is 1e-12 of the value if that is more than `gpu-strict`.
- `tests/device/grids.rs` does the same for grids, with files of `PROJ/data` and made ones: nested grids, missing nodes, and grids around the world.
- All of these run on every Vulkan device, also on software. Its `fma` is fused and that of RADV is not, so each finds errors that the other hides.
- `tests/dispatch.rs` has a test for every rule of `docs/DESIGN.md` section 4.6.

## 9. Speed

Measured with `crates/projrs/examples/batch_speed.rs`: `utm` forward, the best of six runs, 16 threads against the integrated GPU of the same chip (Radeon 860M, Vulkan).

| Points | CPU | GPU | GPU against CPU |
| --- | --- | --- | --- |
| 16,384 | 1.2 ms | 0.44 ms | 2.8 |
| 65,536 | 1.5 ms | 1.5 ms | 1.0 |
| 1,000,000 | 15 ms | 17 ms | 0.90 |
| 10,000,000 | 146 ms | 268 ms | 0.54 |

This GPU has one f64 unit for 16 f32 units, so `auto` leaves such GPUs to users who name `wgpu`. For small batches, the CPU loses time while its threads start to work.

The exit criterion of 5 times the speed of the CPU needs a GPU with its own memory. It is not verified.

## 10. Not verified

- CUDA and ROCm: `xtask check` checks the types. No kernel ran there. `tests/device` runs on every device of these backends, so `cargo test -p projrs-compute --features cuda --test device` is the missing step.
- Metal: it has no f64, so every batch goes to the CPU. Only the CI job tests that.
- `reduced` precision has no f32 kernels and works like `strict`.
