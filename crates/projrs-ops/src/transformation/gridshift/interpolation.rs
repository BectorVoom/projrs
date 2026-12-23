// Upstream: PROJ/src/transformations/gridshift.cpp

//! The offsets of a grid at a point, bilinear or biquadratic.

use std::f64::consts::PI;

use projrs_core::TransformError;
use projrs_grids::{Generic, GenericValues, Grid};

use super::Settings;
use super::types::GridType;

/// How far a point may lie outside a grid, in cells, is ten times this.
const REL_TOLERANCE: f64 = 1e-5;

/// From arc-seconds to radians.
const ARC_SECOND: f64 = 1.0 / 3600.0 / 180.0 * PI;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Interpolation {
    Bilinear,
    Biquadratic,
}

impl Interpolation {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        match name {
            "bilinear" => Some(Self::Bilinear),
            "biquadratic" => Some(Self::Biquadratic),
            _ => None,
        }
    }
}

/// The offsets at a point.
#[derive(Clone, Copy)]
pub(super) struct Shifted {
    /// Offsets of x, y, and the height, in the units of the coordinates.
    pub(super) shift: [f64; 3],
    pub(super) is_biquadratic: bool,
}

/// What a grid holds.
#[derive(Clone, Copy)]
struct Samples {
    /// The samples with the offsets of x and y.
    position: Option<[usize; 2]>,
    height: Option<usize>,
    is_in_metres: bool,
}

/// Finds the samples of a grid. `None` means that it cannot be used.
fn samples(values: &dyn GenericValues, is_projected: bool, kind: GridType) -> Option<Samples> {
    let mut x = None;
    let mut y = None;
    let mut z = None;
    let mut is_in_metres = false;
    let count = values.sample_count();
    for sample in 0..count {
        let expected = match values.description(sample) {
            "latitude_offset" if !is_projected => {
                y = Some(sample);
                "arc-second"
            }
            "longitude_offset" if !is_projected => {
                x = Some(sample);
                "arc-second"
            }
            "easting_offset" if is_projected => {
                is_in_metres = true;
                x = Some(sample);
                "metre"
            }
            "northing_offset" if is_projected => {
                is_in_metres = true;
                y = Some(sample);
                "metre"
            }
            "ellipsoidal_height_offset"
            | "geoid_undulation"
            | "hydroid_height"
            | "vertical_offset" => {
                z = Some(sample);
                "metre"
            }
            _ => continue,
        };
        let unit = values.unit(sample);
        if !unit.is_empty() && unit != expected {
            return None;
        }
    }
    if count >= 2 && x.is_none() && y.is_none() && kind == GridType::Horizontal {
        // Without descriptions, the latitude comes first.
        if is_projected {
            is_in_metres = true;
            (x, y) = (Some(0), Some(1));
        } else {
            (x, y) = (Some(1), Some(0));
        }
    }
    let position = x.zip(y).map(|(x, y)| [x, y]);
    let needs_position = matches!(kind, GridType::Horizontal | GridType::Geographic3d);
    if needs_position && position.is_none() || kind != GridType::Horizontal && z.is_none() {
        return None;
    }
    Some(Samples {
        position,
        height: z,
        is_in_metres,
    })
}

/// The first node of a cell along one axis, and the position in the cell.
fn cell(position: f64, count: usize) -> Option<(usize, f64)> {
    if count < 2 {
        return None;
    }
    if position.is_nan() {
        return Some((0, position));
    }
    let first = position.floor();
    let fraction = position - first;
    let last = count as f64 - 1.0;
    if first < 0.0 {
        (first == -1.0 && fraction > 1.0 - 10.0 * REL_TOLERANCE).then_some((0, 0.0))
    } else if first + 1.0 > last {
        (first == last && fraction < 10.0 * REL_TOLERANCE).then(|| (count - 2, 1.0))
    } else {
        Some((first as usize, fraction))
    }
}

/// The parabola through `f` at 0, 1, and 2 (`qterp` of NOAA).
fn quadratic(x: f64, f: [f64; 3]) -> f64 {
    let df0 = f[1] - f[0];
    let df1 = f[2] - f[1];
    let d2f0 = df1 - df0;
    f[0] + x * df0 + 0.5 * x * (x - 1.0) * d2f0
}

/// The offsets at a point (`grid_interpolate`). `None` means that the grid gives
/// none there: outside, no data, or samples that cannot be used.
pub(super) fn interpolate(
    grid: &Grid<Generic>,
    kind: GridType,
    settings: Settings,
    point: [f64; 2],
) -> Result<Option<Shifted>, TransformError> {
    let Some(values) = grid.values() else {
        return Ok(None);
    };
    let extent = grid.extent();
    let Some(mut samples) = samples(values, !extent.is_geographic, kind) else {
        return Ok(None);
    };
    let interpolation = match settings.interpolation {
        Some(interpolation) => interpolation,
        None => match values.metadata("interpolation_method", None) {
            "" => Interpolation::Bilinear,
            name => match Interpolation::from_name(name) {
                Some(interpolation) => interpolation,
                None => return Ok(None),
            },
        },
    };
    let is_biquadratic =
        interpolation == Interpolation::Biquadratic && grid.width() >= 3 && grid.height() >= 3;
    if settings.skips_height {
        samples.height = None;
    }

    let (Some((mut column, mut x)), Some((mut row, mut y))) = (
        cell((point[0] - extent.west) / extent.step_x, grid.width()),
        cell((point[1] - extent.south) / extent.step_y, grid.height()),
    ) else {
        return Ok(None);
    };
    let size = if is_biquadratic { 3 } else { 2 };
    if is_biquadratic {
        // The window of 3 by 3 nodes has the point near its middle.
        if (x <= 0.5 && column > 0) || column + 2 == grid.width() {
            column = column.saturating_sub(1);
            x += 1.0;
        }
        if (y <= 0.5 && row > 0) || row + 2 == grid.height() {
            row = row.saturating_sub(1);
            y += 1.0;
        }
    }

    // Grids often hold latitude before longitude. Reading in that order is faster.
    let is_swapped = samples.position == Some([1, 0]);
    let mut wanted = [0; 3];
    let mut channels = 0;
    let position = samples
        .position
        .map(|p| if is_swapped { [0, 1] } else { p });
    for sample in position.into_iter().flatten().chain(samples.height) {
        wanted[channels] = sample;
        channels += 1;
    }
    let mut result = [0.0; 3];
    if channels > 0 {
        let mut nodes = Vec::with_capacity(size * size * channels);
        let is_complete =
            values.values_at([column, row], [size, size], &wanted[..channels], &mut nodes)?;
        if !is_complete {
            return Ok(None);
        }
        if nodes.len() != size * size * channels {
            return Err(TransformError::UnusableGrid);
        }
        for (channel, value) in result.iter_mut().take(channels).enumerate() {
            let node = |i: usize, j: usize| f64::from(nodes[(j * size + i) * channels + channel]);
            *value = if is_biquadratic {
                let rows = [0, 1, 2].map(|j| quadratic(x, [node(0, j), node(1, j), node(2, j)]));
                quadratic(y, rows)
            } else {
                let (other_x, other_y) = (1.0 - x, 1.0 - y);
                let (m00, m10) = (other_x * other_y, x * other_y);
                let (m01, m11) = (other_x * y, x * y);
                m00 * node(0, 0) + m10 * node(1, 0) + m01 * node(0, 1) + m11 * node(1, 1)
            };
        }
    }

    let mut shift = [0.0; 3];
    if samples.position.is_some() {
        shift = result;
        if !samples.is_in_metres {
            shift[0] *= ARC_SECOND;
            shift[1] *= ARC_SECOND;
        }
        if is_swapped {
            shift.swap(0, 1);
        }
    } else {
        shift[2] = result[0];
    }
    Ok(Some(Shifted {
        shift,
        is_biquadratic,
    }))
}
