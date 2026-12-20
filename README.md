# projrs

A pure-Rust port of [PROJ](https://proj.org), the coordinate transformation
library.

**Status: Phase 0 (foundation).** The library has three projections, `merc`,
`tmerc`, and `lcc`, and no CRS support yet. [docs/DESIGN.md](docs/DESIGN.md)
describes the plan.

```rust
use projrs::projection::{MapProjection, ProjectionFrame, TransverseMercator};
use projrs::{Coord, DEG_TO_RAD, Ellipsoid, Operation};

fn main() -> Result<(), projrs::Error> {
    let wgs84 = Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563)?;
    let projection = TransverseMercator::new(&wgs84, 0.0, 0.9996, Default::default())?;
    let utm_zone_32 = ProjectionFrame {
        central_meridian: 9.0 * DEG_TO_RAD,
        false_easting: 500_000.0,
        ..ProjectionFrame::new(wgs84.semi_major())
    };
    let operation = MapProjection::new(projection, utm_zone_32);

    let copenhagen = Coord::from_xy(12.0 * DEG_TO_RAD, 55.0 * DEG_TO_RAD);
    let projected = operation.forward(copenhagen)?;
    assert!((projected.x - 691_875.632).abs() < 0.001);
    assert!((projected.y - 6_098_907.825).abs() < 0.001);
    Ok(())
}
```

## Development

| Command | Purpose |
| --- | --- |
| `cargo nextest run --workspace` | Run all tests |
| `cargo xtask check --clippy` | Lint, and check crate dependencies and the C-free build |
| `cargo xtask lint-source` | Check project rules |
| `cargo xtask api-coverage` | Compare API coverage with the PROJ headers |
| `cargo xtask gen-reference` | Regenerate test references with upstream PROJ (needs podman) |

## License

MIT or Apache-2.0, at your option. Ported code keeps its upstream notices; see
[docs/PROVENANCE.md](docs/PROVENANCE.md).
