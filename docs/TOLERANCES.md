# Measured Tolerances

The limits are defined in `docs/DESIGN.md` section 7.4. This file records how
close projrs is to upstream, and lists every operation that needs a looser limit.

## Exceptions

| Operation | Limit | Reason |
| --- | --- | --- |
| `topocentric` | The relative term of the linear limit uses the largest coordinate, not the compared one | The rotation adds and subtracts all three components. A point 1e12 m away with a result of 6.4e6 m in `z` differs by 1.2e-4 m: one unit in the last place of 1e12, from sines and cosines of `libm` and glibc |
| The references listed in `SINGULAR` of `tests/equivalence/tests/reference.rs` | A fixed number of points in each file may be up to 1e-7 of a unit sphere, or of the largest coordinate, away | The points are at the poles, at ±180°, and at corners of the maps, where the formulas take the arcsine or arccosine of a value near 1. One unit in the last place of that value is an angle of 1.5e-8. With the sines of glibc instead of `libm`, the points of the composite projections match within the usual limits, except one pole of `spilhaus`, where longitude has no meaning. The largest distance is 7.3e-8 (`qsc`) |
| `wintri`, the 7 points listed in `DIVERGENT` of the same file | Any result | The inputs are 30 000 km and more from the centre, outside of the map. Upstream's iteration diverges there and returns where it stopped, such as a latitude of 1e64, without an error. A last digit decides where that is |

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

## Phase 2 measurement

Measured on x86-64 Linux with
`cargo run --release -p projrs-equivalence --example measure`, against the
references described in `tests/data/MANIFEST.json`.

**Result:** the largest forward deviation is 180 nm, and the largest inverse
deviation is 7.4e-13°. No result uses more than 1% of its limit. The
differences come from rounding in the `libm` crate and in glibc; `hypot` in
`projrs_core::float_math` is correctly rounded so that pole singularities
agree with upstream bit for bit.

| Reference | Finite points | Largest deviation | Share of limit |
| --- | --- | --- | --- |
| `aea-flat-ellipsoid.forward` | 331 | 3.0e-9 m | 0.16% |
| `aea-flat-ellipsoid.inverse` | 334 | 5.1e-14° | 0.05% |
| `aea-grs80.forward` | 331 | 2.8e-9 m | 0.14% |
| `aea-grs80.inverse` | 334 | 5.1e-14° | 0.05% |
| `aea-sphere.forward` | 331 | 0.0e0 m | 0.00% |
| `aea-sphere.inverse` | 343 | 4.1e-13° | 0.41% |
| `aeqd-equatorial.forward` | 331 | 3.7e-9 m | 0.05% |
| `aeqd-equatorial.inverse` | 341 | 5.1e-14° | 0.05% |
| `aeqd-guam-false.forward` | 331 | 3.7e-9 m | 0.11% |
| `aeqd-guam-false.inverse` | 341 | 2.5e-14° | 0.03% |
| `aeqd-guam.forward` | 331 | 0.0e0 m | 0.00% |
| `aeqd-guam.inverse` | 341 | 2.0e-16° | 0.00% |
| `aeqd-north-sphere.forward` | 314 | 0.0e0 m | 0.00% |
| `aeqd-north-sphere.inverse` | 315 | 1.3e-14° | 0.01% |
| `aeqd-north.forward` | 331 | 0.0e0 m | 0.00% |
| `aeqd-north.inverse` | 341 | 1.3e-14° | 0.01% |
| `aeqd-oblique.forward` | 331 | 1.9e-9 m | 0.05% |
| `aeqd-oblique.inverse` | 341 | 5.1e-14° | 0.05% |
| `aeqd-south.forward` | 331 | 0.0e0 m | 0.00% |
| `aeqd-south.inverse` | 341 | 1.3e-14° | 0.01% |
| `aeqd-sphere.forward` | 329 | 4.4e-16 m | 0.00% |
| `aeqd-sphere.inverse` | 330 | 2.5e-14° | 0.03% |
| `affine-general.forward` | 749 | 0.0e0 m | 0.00% |
| `affine-general.inverse` | 763 | 0.0e0 m | 0.00% |
| `axisswap-signs.forward` | 749 | 0.0e0 m | 0.00% |
| `axisswap-signs.inverse` | 763 | 0.0e0 m | 0.00% |
| `cart-sphere.forward` | 263 | 9.3e-10 m | 0.03% |
| `cart-sphere.inverse` | 277 | 6.4e-15° | 0.01% |
| `cart-wgs84.forward` | 263 | 9.3e-10 m | 0.03% |
| `cart-wgs84.inverse` | 277 | 6.4e-15° | 0.01% |
| `cass-airy.forward` | 331 | 2.9e-11 m | 0.00% |
| `cass-airy.inverse` | 331 | 2.5e-14° | 0.03% |
| `cass-grs80.forward` | 331 | 1.9e-9 m | 0.04% |
| `cass-grs80.inverse` | 334 | 1.3e-14° | 0.01% |
| `cass-hyperbolic.forward` | 331 | 7.3e-12 m | 0.00% |
| `cass-hyperbolic.inverse` | 331 | 0.0e0° | 0.00% |
| `cass-sphere.forward` | 331 | 1.9e-9 m | 0.04% |
| `cass-sphere.inverse` | 341 | 2.5e-14° | 0.03% |
| `col-urban-iogp.forward` | 331 | 0.0e0 m | 0.00% |
| `col-urban-iogp.inverse` | 341 | 0.0e0° | 0.00% |
| `col-urban-sphere.forward` | 331 | 0.0e0 m | 0.00% |
| `col-urban-sphere.inverse` | 341 | 0.0e0° | 0.00% |
| `eqc-origin.forward` | 331 | 0.0e0 m | 0.00% |
| `eqc-origin.inverse` | 341 | 0.0e0° | 0.00% |
| `eqc-parallel.forward` | 331 | 0.0e0 m | 0.00% |
| `eqc-parallel.inverse` | 341 | 0.0e0° | 0.00% |
| `eqc-sphere.forward` | 331 | 0.0e0 m | 0.00% |
| `eqc-sphere.inverse` | 341 | 0.0e0° | 0.00% |
| `eqc-wgs84.forward` | 331 | 0.0e0 m | 0.00% |
| `eqc-wgs84.inverse` | 341 | 0.0e0° | 0.00% |
| `eqearth-flat-ellipsoid.forward` | 331 | 1.9e-9 m | 0.03% |
| `eqearth-flat-ellipsoid.inverse` | 342 | 2.5e-14° | 0.03% |
| `eqearth-sphere.forward` | 331 | 3.7e-9 m | 0.03% |
| `eqearth-sphere.inverse` | 342 | 2.5e-14° | 0.03% |
| `eqearth-wgs84.forward` | 331 | 3.7e-9 m | 0.03% |
| `eqearth-wgs84.inverse` | 342 | 1.3e-14° | 0.01% |
| `geoc-grs80.forward` | 97 | 0.0e0° | 0.00% |
| `geoc-grs80.inverse` | 107 | 3.2e-15° | 0.00% |
| `geogoffset.forward` | 263 | 0.0e0° | 0.00% |
| `geogoffset.inverse` | 277 | 0.0e0° | 0.00% |
| `helmert-exact-rates.forward` | 749 | 0.0e0 m | 0.00% |
| `helmert-exact-rates.inverse` | 763 | 0.0e0 m | 0.00% |
| `helmert-exact.forward` | 259 | 0.0e0 m | 0.00% |
| `helmert-exact.inverse` | 273 | 0.0e0 m | 0.00% |
| `helmert-plane-rates.forward` | 161 | 0.0e0 m | 0.00% |
| `helmert-plane-rates.inverse` | 175 | 0.0e0 m | 0.00% |
| `helmert-plane.forward` | 299 | 0.0e0 m | 0.00% |
| `helmert-plane.inverse` | 309 | 0.0e0 m | 0.00% |
| `helmert-rates.forward` | 749 | 0.0e0 m | 0.00% |
| `helmert-rates.inverse` | 763 | 0.0e0 m | 0.00% |
| `helmert-seven.forward` | 259 | 0.0e0 m | 0.00% |
| `helmert-seven.inverse` | 273 | 0.0e0 m | 0.00% |
| `helmert-towgs84-direct.forward` | 259 | 0.0e0 m | 0.00% |
| `helmert-towgs84-direct.inverse` | 273 | 0.0e0 m | 0.00% |
| `helmert-towgs84-three.forward` | 263 | 1.9e-14° | 0.28% |
| `helmert-towgs84-three.inverse` | 277 | 1.3e-14° | 0.02% |
| `helmert-towgs84.forward` | 263 | 1.3e-14° | 0.19% |
| `helmert-towgs84.inverse` | 277 | 2.5e-14° | 0.07% |
| `helmert-translation.forward` | 259 | 0.0e0 m | 0.00% |
| `helmert-translation.inverse` | 273 | 0.0e0 m | 0.00% |
| `horner-complex-iterated.forward` | 124 | 0.0e0 m | 0.00% |
| `horner-complex-iterated.inverse` | 123 | 0.0e0 m | 0.00% |
| `horner-complex.forward` | 121 | 0.0e0 m | 0.00% |
| `horner-complex.inverse` | 121 | 0.0e0 m | 0.00% |
| `horner-real-iterated.forward` | 126 | 0.0e0 m | 0.00% |
| `horner-real-iterated.inverse` | 129 | 0.0e0 m | 0.00% |
| `horner-real.forward` | 121 | 0.0e0 m | 0.00% |
| `horner-real.inverse` | 121 | 0.0e0 m | 0.00% |
| `laea-equatorial.forward` | 329 | 1.9e-9 m | 0.03% |
| `laea-equatorial.inverse` | 334 | 3.8e-14° | 0.04% |
| `laea-flat-ellipsoid.forward` | 329 | 2.3e-10 m | 0.02% |
| `laea-flat-ellipsoid.inverse` | 334 | 1.3e-14° | 0.01% |
| `laea-north.forward` | 314 | 1.4e-9 m | 0.06% |
| `laea-north.inverse` | 319 | 1.3e-14° | 0.01% |
| `laea-oblique.forward` | 329 | 6.0e-8 m | 0.47% |
| `laea-oblique.inverse` | 334 | 1.5e-13° | 0.15% |
| `laea-south.forward` | 313 | 2.2e-16 m | 0.00% |
| `laea-south.inverse` | 314 | 2.5e-14° | 0.03% |
| `laea-sphere.forward` | 329 | 1.4e-9 m | 0.04% |
| `laea-sphere.inverse` | 334 | 3.2e-14° | 0.03% |
| `leac-north.forward` | 331 | 0.0e0 m | 0.00% |
| `leac-north.inverse` | 335 | 2.5e-14° | 0.03% |
| `leac-south.forward` | 331 | 0.0e0 m | 0.00% |
| `leac-south.inverse` | 335 | 2.5e-14° | 0.03% |
| `molobadekas-exact.forward` | 259 | 0.0e0 m | 0.00% |
| `molobadekas-exact.inverse` | 273 | 0.0e0 m | 0.00% |
| `molobadekas.forward` | 259 | 0.0e0 m | 0.00% |
| `molobadekas.inverse` | 273 | 0.0e0 m | 0.00% |
| `molodensky-abridged.forward` | 263 | 9.7e-20° | 0.00% |
| `molodensky-abridged.inverse` | 277 | 0.0e0° | 0.00% |
| `molodensky-standard.forward` | 263 | 9.7e-20° | 0.00% |
| `molodensky-standard.inverse` | 277 | 0.0e0° | 0.00% |
| `omerc-antimeridian.forward` | 331 | 7.5e-9 m | 0.21% |
| `omerc-antimeridian.inverse` | 340 | 5.1e-14° | 0.05% |
| `omerc-azimuth.forward` | 331 | 5.6e-9 m | 0.14% |
| `omerc-azimuth.inverse` | 340 | 7.4e-13° | 0.74% |
| `omerc-gamma-no-off.forward` | 331 | 9.3e-9 m | 0.51% |
| `omerc-gamma-no-off.inverse` | 340 | 7.4e-13° | 0.74% |
| `omerc-no-rot.forward` | 331 | 3.7e-9 m | 0.10% |
| `omerc-no-rot.inverse` | 340 | 7.6e-14° | 0.08% |
| `omerc-obtuse-azimuth.forward` | 331 | 3.7e-9 m | 0.35% |
| `omerc-obtuse-azimuth.inverse` | 340 | 1.0e-13° | 0.10% |
| `omerc-south-azimuth.forward` | 331 | 3.7e-9 m | 0.24% |
| `omerc-south-azimuth.inverse` | 340 | 5.1e-14° | 0.05% |
| `omerc-two-point.forward` | 331 | 3.7e-9 m | 0.10% |
| `omerc-two-point.inverse` | 340 | 7.6e-14° | 0.08% |
| `pipeline-datum.forward` | 263 | 2.5e-14° | 0.28% |
| `pipeline-datum.inverse` | 264 | 2.5e-14° | 0.03% |
| `pipeline-keeps-height.forward` | 263 | 2.5e-14° | 0.25% |
| `pipeline-keeps-height.inverse` | 267 | 2.5e-14° | 0.03% |
| `pipeline-units.forward` | 267 | 9.3e-10 m | 0.02% |
| `pipeline-units.inverse` | 278 | 1.8e-15 m | 0.00% |
| `somerc-bern.forward` | 331 | 4.2e-9 m | 0.31% |
| `somerc-bern.inverse` | 342 | 3.2e-14° | 0.03% |
| `somerc-grs80.forward` | 329 | 2.6e-9 m | 0.23% |
| `somerc-grs80.inverse` | 338 | 2.5e-14° | 0.03% |
| `somerc-sphere.forward` | 329 | 1.9e-9 m | 0.04% |
| `somerc-sphere.inverse` | 338 | 2.5e-14° | 0.03% |
| `stere-north.forward` | 331 | 1.5e-8 m | 0.04% |
| `stere-north.inverse` | 343 | 2.5e-14° | 0.03% |
| `stere-oblique.forward` | 329 | 7.5e-9 m | 0.03% |
| `stere-oblique.inverse` | 340 | 2.5e-14° | 0.03% |
| `stere-south-scale.forward` | 331 | 1.5e-8 m | 0.04% |
| `stere-south-scale.inverse` | 343 | 2.5e-14° | 0.03% |
| `stere-south.forward` | 331 | 1.5e-8 m | 0.04% |
| `stere-south.inverse` | 343 | 2.5e-14° | 0.03% |
| `stere-sphere.forward` | 329 | 3.7e-9 m | 0.03% |
| `stere-sphere.inverse` | 340 | 3.8e-14° | 0.04% |
| `stere-true-scale.forward` | 331 | 4.7e-10 m | 0.03% |
| `stere-true-scale.inverse` | 343 | 1.3e-14° | 0.01% |
| `sterea-grs80.forward` | 331 | 1.8e-7 m | 0.23% |
| `sterea-grs80.inverse` | 342 | 7.6e-14° | 0.08% |
| `sterea-north.forward` | 331 | 7.5e-8 m | 0.14% |
| `sterea-north.inverse` | 342 | 3.8e-14° | 0.04% |
| `sterea-sphere.forward` | 329 | 3.7e-9 m | 0.03% |
| `sterea-sphere.inverse` | 340 | 3.8e-14° | 0.04% |
| `topocentric-geocentric.forward` | 259 | 1.9e-9 m | 0.02% |
| `topocentric-geocentric.inverse` | 273 | 1.2e-7 m | 0.04% |
| `topocentric-geographic.forward` | 259 | 3.7e-9 m | 0.07% |
| `topocentric-geographic.inverse` | 273 | 1.2e-7 m | 0.03% |
| `unitconvert-dates.forward` | 288 | 0.0e0 m | 0.00% |
| `unitconvert-dates.inverse` | 300 | 0.0e0 m | 0.00% |
| `unitconvert-degrees.forward` | 267 | 0.0e0 m | 0.00% |
| `unitconvert-degrees.inverse` | 281 | 0.0e0 m | 0.00% |
| `unitconvert-from-dates.forward` | 288 | 0.0e0 m | 0.00% |
| `unitconvert-from-dates.inverse` | 300 | 0.0e0 m | 0.00% |
| `unitconvert-lengths.forward` | 1335 | 0.0e0 m | 0.00% |
| `unitconvert-lengths.inverse` | 1347 | 0.0e0 m | 0.00% |
| `unitconvert-numbers.forward` | 749 | 0.0e0 m | 0.00% |
| `unitconvert-numbers.inverse` | 763 | 0.0e0 m | 0.00% |
| `unitconvert-radians.forward` | 267 | 0.0e0 m | 0.00% |
| `unitconvert-radians.inverse` | 281 | 0.0e0° | 0.00% |
| `ups-north.forward` | 331 | 1.5e-8 m | 0.05% |
| `ups-north.inverse` | 343 | 2.5e-14° | 0.03% |
| `ups-south.forward` | 331 | 1.5e-8 m | 0.05% |
| `ups-south.inverse` | 343 | 2.5e-14° | 0.03% |
| `vertoffset.forward` | 263 | 0.0e0° | 0.00% |
| `vertoffset.inverse` | 277 | 0.0e0° | 0.00% |

## Phase 5 measurement

Measured like Phase 2, with 446 references and 107,233 points.

**Result:** apart from the 22 references in `SINGULAR` and `DIVERGENT` (see above), no
result uses more than 2.9% of its limit (`qsc-front.inverse`). 173 references match
exactly.
