# Measured Tolerances

The limits are defined in `docs/DESIGN.md` section 7.4. This file records how
close projrs is to upstream, and lists every operation that needs a looser limit.

## Exceptions

None.

## Phase 0 measurement

Measured on x86-64 Linux with
`cargo run --release -p projrs-equivalence --example measure`, against the
references described in `tests/data/MANIFEST.json`.

**Result:** the largest forward deviation is 15 nm, and the largest inverse
deviation is 1.0e-13°. No result uses more than 0.5% of its limit. The
differences come from rounding in the `libm` crate and in glibc.

| Reference | Finite points | Largest deviation | Share of limit |
| --- | --- | --- | --- |
| `lcc-one-parallel.forward` | 1037 | 3.0e-9 m | 0.19% |
| `lcc-one-parallel.inverse` | 1049 | 5.1e-14° | 0.05% |
| `lcc-south.forward` | 1036 | 4.2e-9 m | 0.42% |
| `lcc-south.inverse` | 1048 | 1.0e-13° | 0.10% |
| `lcc-sphere.forward` | 1037 | 3.7e-9 m | 0.14% |
| `lcc-sphere.inverse` | 1049 | 2.5e-14° | 0.03% |
| `lcc-two-parallels.forward` | 1099 | 1.5e-8 m | 0.47% |
| `lcc-two-parallels.inverse` | 1111 | 1.0e-13° | 0.10% |
| `merc-sphere.forward` | 891 | 0.0e0 m | 0.00% |
| `merc-sphere.inverse` | 902 | 0.0e0° | 0.00% |
| `merc-true-scale.forward` | 891 | 9.3e-10 m | 0.02% |
| `merc-true-scale.inverse` | 902 | 1.3e-14° | 0.01% |
| `merc-wgs84.forward` | 1041 | 1.9e-9 m | 0.02% |
| `merc-wgs84.inverse` | 1052 | 1.3e-14° | 0.01% |
| `tmerc-auto.forward` | 1102 | 1.9e-9 m | 0.03% |
| `tmerc-auto.inverse` | 1108 | 1.3e-14° | 0.01% |
| `tmerc-evenden-snyder.forward` | 1100 | 1.2e-10 m | 0.01% |
| `tmerc-evenden-snyder.inverse` | 1110 | 3.2e-15° | 0.00% |
| `tmerc-narrow.forward` | 737 | 1.4e-9 m | 0.14% |
| `tmerc-narrow.inverse` | 743 | 1.3e-14° | 0.01% |
| `tmerc-sphere.forward` | 1379 | 3.7e-9 m | 0.06% |
| `tmerc-sphere.inverse` | 1388 | 2.5e-14° | 0.03% |
| `tmerc-wgs84.forward` | 1232 | 3.7e-9 m | 0.05% |
| `tmerc-wgs84.inverse` | 1238 | 1.3e-14° | 0.01% |
