// Upstream: PROJ/src/transformations/defmodel.hpp
// Upstream: PROJ/src/transformations/defmodel_impl.hpp

//! The sum of the components of a model at a point, and its inverse.

use std::f64::consts::TAU;

use projrs_core::float_math::{cos, sin};
use projrs_core::{Coord, DEG_TO_RAD, Ellipsoid, TransformError};

use super::file::{
    Component, Displacement, HorizontalMethod, HorizontalUnit, Interpolation, MasterFile,
    in_coordinate_units,
};
use crate::conversion::Cartesian;
use crate::step::Kernel;

/// The inverse stops after this many steps.
const MAX_ITERATIONS: usize = 10;

/// More turns than this do not bring a longitude into a usable extent.
const MAX_TURNS: usize = 1000;

/// Where the nodes of a grid are.
#[derive(Clone, Copy, Debug)]
pub struct GridGeometry {
    /// The position of the first node, in radians if geographic.
    pub origin: [f64; 2],
    /// The distance between nodes.
    pub step: [f64; 2],
    /// The number of columns and rows.
    pub size: [usize; 2],
}

/// The values of one grid of a component.
pub trait ComponentGrid {
    /// Where the nodes are.
    fn geometry(&self) -> GridGeometry;

    /// The change of longitude and latitude at a node, in radians.
    ///
    /// # Errors
    /// Returns an error if the grid has no such value.
    fn long_lat_offset(&self, x: usize, y: usize) -> Result<[f64; 2], TransformError>;

    /// The change to the east and north at a node, in metres.
    ///
    /// # Errors
    /// Returns an error if the grid has no such value.
    fn easting_northing_offset(&self, x: usize, y: usize) -> Result<[f64; 2], TransformError>;

    /// The change of the height at a node, in metres.
    ///
    /// # Errors
    /// Returns an error if the grid has no such value.
    fn z_offset(&self, x: usize, y: usize) -> Result<f64, TransformError>;
}

/// Finds the grids of the components.
pub trait ComponentGrids {
    /// Calls `action` with the grid of a component at a point, and returns `None` if
    /// no grid covers it. `index` is the number of the component in the model.
    ///
    /// # Errors
    /// Returns the error of `action`, or an error if the grids cannot be read.
    fn with_grid<T>(
        &self,
        index: usize,
        component: &Component,
        point: [f64; 2],
        action: impl Fn(&dyn ComponentGrid) -> Result<T, TransformError>,
    ) -> Result<Option<T>, TransformError>;
}

/// What one component adds at a point, before the factor of the time.
struct Offsets {
    /// Longitude and latitude, or east and north.
    horizontal: Option<[f64; 2]>,
    height: Option<f64>,
}

/// A model with the facts about its CRS.
#[derive(Debug)]
pub struct Evaluator {
    model: MasterFile,
    cartesian: Cartesian,
    semi_major: f64,
    semi_minor: f64,
    is_geographic: bool,
}

impl Evaluator {
    /// Prepares a model. `is_geographic` says whether its definition CRS is.
    ///
    /// # Errors
    /// Returns a description of the problem if the model needs a geographic CRS.
    pub fn new(
        model: MasterFile,
        ellipsoid: &Ellipsoid,
        is_geographic: bool,
    ) -> Result<Self, String> {
        let incompatible = |what| {
            Err(format!(
                "definition_crs = projected CRS does not allow {what}"
            ))
        };
        if !is_geographic {
            if model.horizontal_offset_unit == Some(HorizontalUnit::Degree) {
                return incompatible("horizontal_offset_unit = degree");
            }
            // Without the member, upstream takes the method for geocentric.
            if model.horizontal_offset_method != Some(HorizontalMethod::Addition) {
                return incompatible("horizontal_offset_method = geocentric");
            }
            if model
                .components
                .iter()
                .any(|component| component.interpolation != Interpolation::Bilinear)
            {
                return incompatible("interpolation_method = geocentric_bilinear");
            }
        }
        Ok(Self {
            model,
            cartesian: Cartesian::new(ellipsoid),
            semi_major: ellipsoid.semi_major(),
            semi_minor: ellipsoid.semi_minor(),
            is_geographic,
        })
    }

    /// The model.
    #[must_use]
    pub const fn model(&self) -> &MasterFile {
        &self.model
    }

    /// Whether the definition CRS is geographic.
    #[must_use]
    pub const fn is_geographic(&self) -> bool {
        self.is_geographic
    }

    /// Moves a point to where it is at `time`, a decimal year. Geographic
    /// coordinates are longitude and latitude in radians.
    ///
    /// # Errors
    /// Returns an error if the point is outside the model, or a grid cannot be used.
    pub fn forward(
        &self,
        grids: &impl ComponentGrids,
        point: [f64; 3],
        time: f64,
    ) -> Result<[f64; 3], TransformError> {
        self.apply(grids, point, time, false)
    }

    /// Finds the point that [`Evaluator::forward`] moves to `target`.
    ///
    /// # Errors
    /// As [`Evaluator::forward`], or if the iteration does not converge.
    pub fn inverse(
        &self,
        grids: &impl ComponentGrids,
        target: [f64; 3],
        time: f64,
    ) -> Result<[f64; 3], TransformError> {
        let mut out = target;
        for _ in 0..MAX_ITERATIONS {
            let new = self.apply(grids, out, time, true)?;
            let dx = new[0] - target[0];
            let dy = new[1] - target[1];
            let dz = new[2] - target[2];
            out[0] -= dx;
            out[1] -= dy;
            out[2] -= dz;
            // `std::max`: a NaN in `dx` stays.
            let largest = if dx.abs() < dy.abs() {
                dy.abs()
            } else {
                dx.abs()
            };
            if largest < 1e-12 && dz.abs() < 1e-3 {
                return Ok(out);
            }
        }
        Err(TransformError::GridNotConverged)
    }

    /// The margin of the extents.
    const fn epsilon(&self) -> f64 {
        if self.is_geographic { 1e-10 } else { 1e-5 }
    }

    /// The position in the turn of the extent of the model, if it is inside.
    fn inside_model(&self, point: [f64; 2], for_inverse: bool) -> Result<[f64; 2], TransformError> {
        let eps = self.epsilon();
        let extent = in_coordinate_units(self.model.extent, self.is_geographic);
        let [mut x, y] = point;
        if self.is_geographic {
            x = turn_until(x, TAU, |x| x < extent[0] - eps)?;
            x = turn_until(x, -TAU, |x| x > extent[2] + eps)?;
        }
        // The iteration of the inverse may leave the model a little.
        let margin = for_inverse.then_some(if self.is_geographic {
            0.1 * DEG_TO_RAD
        } else {
            10000.0
        });
        clamp_to([x, y], extent, eps, margin).ok_or(TransformError::OutsideGrid)
    }

    fn apply(
        &self,
        grids: &impl ComponentGrids,
        point: [f64; 3],
        time: f64,
        for_inverse: bool,
    ) -> Result<[f64; 3], TransformError> {
        let [x, y] = self.inside_model([point[0], point[1]], for_inverse)?;
        let [first, last] = &self.model.time_extent;
        if time < first.year || time > last.year {
            return Err(TransformError::OutsideDomain);
        }
        let mut horizontal = [0.0; 2];
        let mut dz = 0.0;
        for (index, component) in self.model.components.iter().enumerate() {
            if component.displacement == Displacement::None {
                continue;
            }
            let eps = self.epsilon();
            let extent = in_coordinate_units(component.extent, self.is_geographic);
            let margin = for_inverse.then_some(0.0);
            let Some(inside) = clamp_to([x, y], extent, eps, margin) else {
                continue;
            };
            let place = clamp_into(inside, extent);
            let factor = component.time_function.value_at(time);
            if factor == 0.0 {
                continue;
            }
            let offsets = grids.with_grid(index, component, place, |grid| {
                self.offsets(grid, component, place, y)
            })?;
            let Some(Some(offsets)) = offsets else {
                continue;
            };
            if let Some(height) = offsets.height {
                dz += factor * height;
            }
            if let Some(offset) = offsets.horizontal {
                horizontal[0] += factor * offset[0];
                horizontal[1] += factor * offset[1];
            }
        }
        let [x_out, y_out] = self.add_horizontal([point[0], point[1]], [x, y], horizontal)?;
        Ok([x_out, y_out, point[2] + dz])
    }

    /// Interpolates the values of a grid. `None` if the point is outside it.
    /// `latitude` is that of the point, not moved into the extent of the component.
    fn offsets(
        &self,
        grid: &dyn ComponentGrid,
        component: &Component,
        place: [f64; 2],
        latitude: f64,
    ) -> Result<Option<Offsets>, TransformError> {
        let GridGeometry { origin, step, size } = grid.geometry();
        let [width, height] = size;
        if width < 2 || height < 2 {
            return Err(TransformError::UnusableGrid);
        }
        let eps = self.epsilon();
        let ix = (place[0] - origin[0]) / step[0];
        let iy = (place[1] - origin[1]) / step[1];
        if ix < -eps
            || iy < -eps
            || ix + 1.0 >= width as f64 + eps
            || iy + 1.0 >= height as f64 + eps
        {
            return Ok(None);
        }
        // Towards zero, so a point just outside belongs to the first cell.
        let column = (ix as usize).min(width - 2);
        let row = (iy as usize).min(height - 2);
        let frct_x = ix - column as f64;
        let frct_y = iy - row as f64;
        let (other_x, other_y) = (1.0 - frct_x, 1.0 - frct_y);
        // The nodes and weights are in the order 00, 10, 01, 11.
        let weights = [
            other_x * other_y,
            frct_x * other_y,
            other_x * frct_y,
            frct_x * frct_y,
        ];
        let nodes = [
            (column, row),
            (column + 1, row),
            (column, row + 1),
            (column + 1, row + 1),
        ];
        let is_degree = self.model.horizontal_offset_unit == Some(HorizontalUnit::Degree);
        let has_horizontal = component.displacement != Displacement::Vertical;
        let has_height = component.displacement != Displacement::Horizontal;
        let mut horizontal = [[0.0; 2]; 4];
        let mut heights = [0.0; 4];
        for (((x, y), offset), z) in nodes.into_iter().zip(&mut horizontal).zip(&mut heights) {
            if has_horizontal {
                *offset = if is_degree {
                    grid.long_lat_offset(x, y)?
                } else {
                    grid.easting_northing_offset(x, y)?
                };
            }
            if has_height {
                *z = grid.z_offset(x, y)?;
            }
        }
        // Upstream adds the nodes in the order 00, 01, 10, 11.
        let sum = |v: [f64; 4]| {
            v[0] * weights[0] + v[2] * weights[2] + v[1] * weights[1] + v[3] * weights[3]
        };
        let horizontal = has_horizontal.then(|| {
            if is_degree || component.interpolation == Interpolation::Bilinear {
                [sum(horizontal.map(|v| v[0])), sum(horizontal.map(|v| v[1]))]
            } else {
                let cell = Cell {
                    south: origin[1] + row as f64 * step[1],
                    step,
                };
                cell.geocentric_bilinear(horizontal, weights, frct_x, latitude)
            }
        });
        Ok(Some(Offsets {
            horizontal,
            height: has_height.then(|| sum(heights)),
        }))
    }

    /// Adds the sum of the horizontal offsets. `point` is the input, and `adjusted`
    /// the same in the extent of the model.
    fn add_horizontal(
        &self,
        point: [f64; 2],
        adjusted: [f64; 2],
        offset: [f64; 2],
    ) -> Result<[f64; 2], TransformError> {
        let [de, dn] = offset;
        let [x, y] = adjusted;
        if self.model.horizontal_offset_unit == Some(HorizontalUnit::Degree) {
            return Ok([point[0] + de, point[1] + dn]);
        }
        let is_addition = self.model.horizontal_offset_method == Some(HorizontalMethod::Addition);
        if is_addition && !self.is_geographic {
            return Ok([point[0] + de, point[1] + dn]);
        }
        if is_addition {
            let cosphi = cos(y);
            let (a, b) = (self.semi_major, self.semi_minor);
            let es = 1.0 - (b * b) / (a * a);
            let one_minus_x = es * (1.0 - cosphi * cosphi);
            let big_x = 1.0 - one_minus_x;
            let sqrt_x = big_x.sqrt();
            let dlam = de * sqrt_x / (a * cosphi);
            let dphi = dn * a * sqrt_x * big_x / (b * b);
            return Ok([point[0] + dlam, point[1] + dphi]);
        }
        let sinphi = sin(y);
        let cosphi = cos(y);
        let sinlam = sin(x);
        let coslam = cos(x);
        let dn_sinphi = dn * sinphi;
        let dx = -de * sinlam - dn_sinphi * coslam;
        let dy = de * coslam - dn_sinphi * sinlam;
        let dz = dn * cosphi;
        let mut geocentric = self.cartesian.forward(Coord::new(x, y, 0.0, 0.0))?;
        geocentric.x += dx;
        geocentric.y += dy;
        geocentric.z += dz;
        let moved = self.cartesian.inverse(geocentric)?;
        Ok([moved.x, moved.y])
    }
}

/// The cell of a geographic grid around a point.
struct Cell {
    /// The latitude of the southern nodes.
    south: f64,
    step: [f64; 2],
}

impl Cell {
    /// Interpolates east and north offsets as geocentric vectors, which also works
    /// near a pole (`getBilinearGeocentric`). Longitudes count from the middle of the
    /// cell.
    fn geocentric_bilinear(
        &self,
        offsets: [[f64; 2]; 4],
        weights: [f64; 4],
        frct_x: f64,
        latitude: f64,
    ) -> [f64; 2] {
        let [res_x, res_y] = self.step;
        let sinhalf = sin(res_x / 2.0);
        let coshalf = cos(res_x / 2.0);
        let sinphi0 = sin(self.south);
        let cosphi0 = cos(self.south);
        let sinres = sin(res_y);
        let cosres = cos(res_y);
        let sinphi1 = sinphi0 * cosres + cosphi0 * sinres;
        let cosphi1 = cosphi0 * cosres - sinphi0 * sinres;
        let vector = |[de, dn]: [f64; 2], sinlam: f64, sinphi: f64, cosphi: f64| {
            let dn_sinphi = dn * sinphi;
            [
                -de * sinlam - dn_sinphi * coshalf,
                de * coshalf - dn_sinphi * sinlam,
                dn * cosphi,
            ]
        };
        let v00 = vector(offsets[0], -sinhalf, sinphi0, cosphi0);
        let v10 = vector(offsets[1], sinhalf, sinphi0, cosphi0);
        let v01 = vector(offsets[2], -sinhalf, sinphi1, cosphi1);
        let v11 = vector(offsets[3], sinhalf, sinphi1, cosphi1);
        let [m00, m10, m01, m11] = weights;
        let [dx, dy, dz] =
            [0, 1, 2].map(|i| m00 * v00[i] + m01 * v01[i] + m10 * v10[i] + m11 * v11[i]);

        let lam = (frct_x - 0.5) * res_x;
        // Small angles need no `sin` and `cos` if the cell is less than a degree.
        let (sinlam, coslam) = if res_x < DEG_TO_RAD {
            (
                lam * (1.0 - (1. / 6.) * (lam * lam)),
                1.0 - 0.5 * (lam * lam),
            )
        } else {
            (sin(lam), cos(lam))
        };
        [
            -dx * sinlam + dy * coslam,
            (-dx * coslam - dy * sinlam) * sin(latitude) + dz * cos(latitude),
        ]
    }
}

/// Adds whole turns while `is_outside` holds.
fn turn_until(
    mut x: f64,
    turn: f64,
    is_outside: impl Fn(f64) -> bool,
) -> Result<f64, TransformError> {
    for _ in 0..MAX_TURNS {
        if !is_outside(x) {
            return Ok(x);
        }
        x += turn;
    }
    Err(TransformError::OutsideGrid)
}

/// Checks a point against an extent of west, south, east, and north (`bboxCheck`).
/// With a margin, a coordinate that far outside moves to the edge.
fn clamp_to(point: [f64; 2], extent: [f64; 4], eps: f64, margin: Option<f64>) -> Option<[f64; 2]> {
    let [x, y] = point;
    let [west, south, east, north] = extent;
    if !(x < west - eps || x > east + eps || y < south - eps || y > north + eps) {
        return Some(point);
    }
    let margin = margin?;
    let axis = |v: f64, low: f64, high: f64| {
        if v >= low - eps && v <= high + eps {
            Some(v)
        } else if v > low - margin && v < low {
            Some(low)
        } else if v < high + margin && v > high {
            Some(high)
        } else {
            None
        }
    };
    Some([axis(x, west, east)?, axis(y, south, north)?])
}

/// Moves a point that is within the margin onto the extent. A NaN stays.
fn clamp_into(point: [f64; 2], extent: [f64; 4]) -> [f64; 2] {
    let [west, south, east, north] = extent;
    let axis = |v: f64, low: f64, high: f64| {
        let v = if v < low { low } else { v };
        if high < v { high } else { v }
    };
    [axis(point[0], west, east), axis(point[1], south, north)]
}
