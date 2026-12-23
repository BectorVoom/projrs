# Phase 5 detailed design: programs and the remaining operations

This adds detail to `docs/DESIGN.md` section 9, Phase 5.

## 1. Programs

Each program is a function in `projrs-cli` that gets its name, its arguments, and its streams (`Streams`), and returns the exit code. The files in `src/bin` only pass it to `run`.

| Module | Contents |
| --- | --- |
| `cct`, `cs2cs`, `geod`, `gie`, `proj`, `projinfo`, `projsync` | One program each. `invproj` and `invgeod` are `proj` and `geod`, which look at their own name |
| `options` | Upstream's `optargpm.h`: options, and the words that start with `+` |
| `numbers`, `number_output` | Upstream's `proj_strtod`, `atof`, and the formats of `printf` |
| `messages` | Texts of upstream's errors and of `--version` |
| `listings`, `list_tables` | `proj -l` and similar lists |

`projsync` needs the feature `network`, which is on by default.

## 2. Operations

All 192 operations of `pj_list.h` are registered. `crates/projrs-ops/tests/registry.rs` compares names and descriptions with upstream's source.

- `spherical_setup` is for projections that upstream calculates on a sphere, and `relative_setup` for the others. Setting `es` to 0 does not change the other parameters of the ellipsoid, as in upstream.
- Composite projections (`goode`, `igh`, `imoll`, and similar) are lists of `Zone`s.
- The last digit of an angle decides which zone has a point on a border. So the programs convert degrees as upstream does, with a product and a division (`numbers::to_radians`), and not with one factor.

## 3. Formal models

| Model | Shows | Link to the Rust code |
| --- | --- | --- |
| `quint/gie_run.qnt` | Every check of a `.gie` file is counted once; a failed operation does not affect the next one; `expect failure` accepts exactly the named error | 111 generated runs, replayed by `crates/projrs-cli/tests/gie_model.rs`. Upstream's `gie` gives the same counts for all of them |
| `lean/Projrs/OptionList.lean` | Reading a command line loses no word; the words of an operation are exactly those that start with `+` | Table of 2,800 lists written by Lean, checked by `crates/projrs-cli/tests/option_list_model.rs` |

```sh
cd docs/design/quint
quint verify --invariant=safe --max-steps=5 gie_run.qnt
```

## 4. Tests

- `tests/upstream_cases.rs` runs every case of `PROJ/test/cli/*.yaml`. One file needs the server of PROJ and runs with `PROJRS_TEST_NETWORK=1`.
- `tests/gie_files.rs` runs every file of `PROJ/test/gie` and `PROJ/test/gigs` with our `gie`. Three of them need that server as well.
- `tests/cct.rs` and its neighbors have what upstream's program wrote for options that upstream does not test.
- `tests/equivalence/cases` has reference points for every new operation.

## 5. Random comparison with upstream's program

Random definitions and points went through our `cct` and upstream's, with 12 decimals: every projection, both directions, also inside `ob_tran`. This is not part of the test suite, because it needs upstream's program. Of about 730,000 lines, only the following differ by more than 1e-9 of the value (forward) or 1e-7 of the radius (inverse):

| Projection | Reason |
| --- | --- |
| `adams_ws1`, `adams_ws2`, `peirce_q`, `tpeqd`, `vandg2` | Up to 2e-8 of the radius at poles, at ±180°, and at corners (`docs/TOLERANCES.md`) |
| `wintri`, `rouss`, `labrd`, `poly`, inverse | Points outside of the map, where the iteration does not converge |
| `ocea` with `lat_1=0` | The sign of the cosine of 90° chooses the pole, and that is a rounding error |
| `tmerczoned` without `width` | Upstream divides by zero and converts infinity to an `int` |
| `ob_tran` with an operation that is not a map projection, such as `sch`, `cart`, or `geoc` | Upstream refuses some of them and gives results without meaning for others. We refuse another set |

## 6. Known differences

- `cct` writes "Point outside of projection domain" where upstream sets no error number and writes "((null))".
- The sign of a NaN can differ in the output.
- `gie`: `-o` creates the file also without checks; a strict section does not change how the next file is read; the exit code is at most 255.
- `cct +init=epsg:…` for a missing file ends with code 1029, not 1025.
- `cs2cs` ignores `PROJ_USE_ENV_LOCALE`, and reads no hexadecimal numbers.
- `projinfo`: SQL of compound CRSs and of CRSs with `nadgrids`, the order of ambiguous names, some texts of errors, and no data folder that is compiled in.
- `projsync` keeps its state in `projrs_cache.db`. It was compared with upstream's source and `PROJ/test/cli`, not with a running program.
- Some lines of the log are missing, because the library writes no log.
