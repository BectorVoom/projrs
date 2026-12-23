# Phase 2 detailed design: operations and planning

This adds detail to `docs/DESIGN.md` section 9, Phase 2. Grids stay in Phase 3.

## 1. Modules of `projrs-ops`

| Module | Contents | Upstream |
| --- | --- | --- |
| `parameters` | `Parameters`: the words of one operation, read as number, angle, integer, or switch | `param.cpp` |
| `frame` | `Frame`: ellipsoid, central meridian, offsets, units | `init.cpp`, `ell_set.cpp` |
| `step` | `Kernel`, `Setup`, and the changes to input and output that all operations share | `fwd.cpp`, `inv.cpp` |
| `operation` | `ProjOperation`: creates an operation from a PROJ string; `Resources`: files it can load | `init.cpp`, `create.cpp` |
| `pipeline` | Pipelines, and the stacks of `push` and `pop` | `pipeline.cpp` |
| `registry` | The names that `+proj` accepts | `pj_list.h` |
| `projection`, `conversion`, `transformation` | One file per upstream file, and one `OPERATIONS` table per module | `projections/`, `conversions/`, `transformations/` |
| `planner` | Finds the operations between two CRSs | `coordinateoperationfactory.cpp` |

`projrs::Transformer` joins the two halves: it takes the operations of the planner
and creates a `ProjOperation` for each.

## 2. How an operation is made

1. `definition_words` splits the PROJ string.
2. `create_step` expands `+init`, reads the ellipsoid, and fills a `Frame`.
3. The constructor in the registry gets the `Parameters` and the `Frame`. It checks
   its own parameters and returns a `Setup`: the kernel and its units. It can change
   the frame, as `utm` does.
4. Old parameters such as `+towgs84` and `+axis` become extra steps around the
   kernel.

To add an operation, write its file and add one line to the `OPERATIONS` table of its
module. A map projection implements `Projection`; anything else implements `Kernel`.

An operation does not change after it is made, so threads can share it. The stacks of
`push` and `pop` belong to one call.

### Coordinate epochs

Upstream passes the two epochs to every inner search. `planner` keeps the current
pair in its `Session` (`planner/epochs.rs`): `create` keeps it, `create_at` and its
short forms name another one, and a reversed search exchanges it. Each operation of
a result gets the epochs of the search. A change of epoch uses the point motions of
the catalog.

`Transformer` gives the epoch to each point if only one CRS has one.

## 3. Differences from upstream

| Topic | Upstream | projrs |
| --- | --- | --- |
| Values that `push` saved and no `pop` took | Stay for the next point | Gone; every point starts with empty stacks |
| A general angle that cannot be read | Infinity, and the operation is created | `OperationError::InvalidText` |
| Operations that miss a grid, without `only_best` | Not candidates, because `proj.ini` turns the option off; without that file, tried until the first failure | Never candidates, so a result does not depend on earlier points |
| Epoch of a CRS, with several candidates | Not applied on the first try | Applied to every point without a time |
| Area of use for coordinate metadata with a geocentric CRS | Transforms the box as if it held degrees | The same rule as for the CRS alone |
| Best candidate that cannot be created | Fails for the point, then another one is tried | Skipped |
| Area with heights and a result with the latitude first | Compares latitudes with longitudes at the second height, so the result is wrong | The same rule as for areas without heights |
| Area where no point can be transformed | Success, with infinite values | `TransformError::OutsideDomain` |
| Dates of `unitconvert` before 1858-11-17 or after about the year 275000 | Wrong numbers, or a loop that takes very long or does not end | `TransformError::InvalidCoordinate` |
| Default algorithm of `tmerc` | From `proj.ini` | Always Poder/Engsager |
| Epochs in the PROJ string of an inverted operation that is made from a PROJ string, such as `EPSG:8254@2010` to `EPSG:9544@2002` | Exchanged: the string starts with the target epoch | The string starts with the source epoch |
| CRSs on different celestial bodies | Allowed with the environment variable `PROJ_IGNORE_CELESTIAL_BODY` | Allowed with `PlannerBuilder::ignore_celestial_body` |
| `PROJ_FORCE_SEARCH_PIVOT` | An environment variable for debugging | Not there |
| Best operation for a point (`proj_get_suggested_operation`) | An index in a list | `Transformer::best_operation`; with `only_best(true)`, also an operation that misses a grid |
| Names of grid files in a PROJ string | Replaced by the names of PROJ's grids when a formatter with a database writes the string | Replaced when the catalog reads the transformation |
| Factors of a CRS (`proj_factors`) | From the object of any CRS | `CrsFactors` for a projected, derived projected, or compound CRS; `ProjOperation::factors` for an operation |
| Long WKT, such as of `EPSG:8363` | Refused with `MAX_PROPERTY_SIZE reached` when it has many units and names | Read |
| A search that upstream refuses | An exception or an empty list | An error; the texts differ |

## 4. Formal models

| Model | Shows | Link to the Rust code |
| --- | --- | --- |
| `quint/pipeline.qnt` | Going forward and back gives the start; a failed step stops the pipeline; a point sees no stack values of another one | Generated runs in `tests/data/models`, replayed by `crates/projrs-ops/tests/pipeline_model.rs` |
| `quint/operation_choice.qnt` | At most three tries; no operation is tried twice; grids are only skipped if allowed | Generated runs, replayed by `crates/projrs/tests/operation_choice_model.rs` |
| `lean/Projrs/AxisSwap.lean` | The inverse of an axis order gives back the input | Table of all 1- to 4-axis orders written by Lean, checked by `crates/projrs-ops/tests/axis_swap_model.rs` |
| `lean/Projrs/Join.lean` | Leaving out neighbours that undo each other changes no result, and something is always left | Table of all lists of up to 5 operations written by Lean, checked by `join_model.rs` |
| `lean/Projrs/Pipeline.lean` | The inverse of a pipeline is the reversed list of inverses; unit spreading keeps known units | Table of all short unit lists written by Lean, checked by `pipeline_model.rs` |

The generated files say which rules of the model each case uses. The Rust test fails if
a rule has no case, so the cases cover the whole model.

## 5. Tests

- `tests/equivalence/cases/*.toml`: reference points for every Tier 1 operation.
- `.gie` files: a runner in `tests/equivalence` reads them from `PROJ/test/gie`. It
  runs every block whose operations exist, and counts the others. A block may be
  left out only because of a missing operation, a grid, or the network.
- `test_operationfactory.cpp` and `test_operation.cpp`: ported with the planner and the
  conversion constructors.
- 500 fixed pairs of CRSs that need no grids: the planner must return upstream's
  operations in the same order.
- 110 fixed pairs with coordinate epochs (`tests/data/epoch_pairs.txt`): the same check,
  and `Transformer` must give upstream's points.
- All 10,879 operations and conversions of `proj.db`: WKT2:2019, PROJJSON, and PROJ
  string must equal upstream's, for the operation, its inverse, and the operation that
  its WKT gives. `tests/data/reference/operations` holds the hashes, and
  `operation_texts.rs` compares them.
- `test_operationfactory.cpp`: `xtask/reference-driver/recorder` compiles upstream's
  file with a factory that records. Each of the 392 searches gives a record in
  `tests/data/reference/searches` with the CRSs, the options, and the operations.
  `planner_recorded.rs` replays them: names, accuracies, ballpark flags, areas, PROJ
  strings, and the order must be equal. Lists with more than three operations end with
  their length and a hash of all lines. A few CRSs that the tests build in code change
  when they are written as text; their records have the result for the text.
