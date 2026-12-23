# projrs

A pure-Rust port of [PROJ](https://proj.org), the coordinate transformation
library.

**Status: all operations and programs of PROJ are ported.** There is no release yet. CRSs can be
read, written, and looked up. Points can be transformed between two CRSs, also with grid
files from this computer or from a server, and in batches on threads and GPUs. The programs
`cct`, `cs2cs`, `geod`, `gie`, `proj`, `projinfo`, and `projsync` are in `crates/projrs-cli`. [docs/DESIGN.md](docs/DESIGN.md) describes the plan.

```rust
use projrs::{Coord, DEG_TO_RAD, Operation, ProjOperation};

fn main() -> Result<(), projrs::Error> {
    let operation = ProjOperation::new("+proj=utm +zone=32 +ellps=WGS84")?;

    let copenhagen = Coord::from_xy(12.0 * DEG_TO_RAD, 55.0 * DEG_TO_RAD);
    let projected = operation.forward(copenhagen)?;
    assert!((projected.x - 691_875.632).abs() < 0.001);
    assert!((projected.y - 6_098_907.825).abs() < 0.001);
    Ok(())
}
```

With a database, `Transformer` finds the operations between two CRSs:

```rust,no_run
use projrs::{Context, Coord, Direction, Transformer};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let context = Context::builder().database_path("proj.db").build();
    let transformer = Transformer::new(&context, "EPSG:4326", "EPSG:32632")?;
    // EPSG:4326 has the latitude first.
    let projected = transformer.transform(Direction::Forward, Coord::from_xy(55.0, 12.0))?;
    println!("{} {}", projected.x, projected.y);
    Ok(())
}
```

## Development

| Command | Purpose |
| --- | --- |
| `cargo nextest run --workspace --features projrs/network` | Run all tests |
| `cargo xtask check --clippy` | Lint, and check crate dependencies and the C-free build |
| `cargo xtask lint-source` | Check project rules |
| `cargo xtask api-coverage` | Compare API coverage with the PROJ headers |
| `cargo xtask gen-reference` | Regenerate test references with upstream PROJ (needs podman) |

## License

MIT or Apache-2.0, at your option. Ported code keeps its upstream notices; see
[docs/PROVENANCE.md](docs/PROVENANCE.md).
