# Working on projrs

Read `docs/DESIGN.md` first. It explains the architecture and the reasons for
the rules below. `docs/design/phase1.md` has the details of the current phase.

## Before you finish a change

```sh
cargo fmt --all
cargo xtask lint-source
cargo xtask api-coverage
cargo xtask test-coverage
cargo xtask check --clippy
cargo nextest run --workspace --features projrs/network
cargo nextest run --package projrs-compute --package projrs --features projrs/vulkan
cargo test --workspace --doc
```

## Rules

- `PROJ/` is upstream code. Read it, but never change it.
- No C ABI, and no C or C++ in the build without default features.
- In `projrs-kernels`, follow `docs/design/phase4.md` section 3 instead: every
  multiply-add is an `fma`, and NaN is found by its bits.
- Use `projrs_core::float_math` for transcendental functions, never the `f64`
  methods. Their results differ between platforms.
- Keep the order of floating-point operations from upstream. Do not simplify
  expressions, and do not use `mul_add`.
- Start each ported file with `// Upstream: PROJ/src/...` lines, and add them to
  `docs/PROVENANCE.md`.
- Tests belong in `tests/` directories, not in `src/`.
- No `unwrap`, `expect`, or `panic!` in library crates.
- Crates may depend only on the crates listed in `docs/DESIGN.md` section 3.2.

## Porting an operation

1. Port the code and add unit tests for its parameters and round trips.
2. Add cases to `tests/equivalence/cases/` and run `cargo xtask gen-reference`.
3. Run `cargo run --release -p projrs-equivalence --example measure`.
4. If a result exceeds its limit, find the cause. Change the limit only with an
   entry in `docs/TOLERANCES.md`.
5. Mark the covered functions as `done` in `docs/api-coverage.toml`.
