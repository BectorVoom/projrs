// Upstream: PROJ/src/transformations/gridshift.cpp

//! The kinds of grids in a list, and which of them are applied.

use std::sync::Arc;

use projrs_grids::{Generic, Grid, GridError, GridSet};

/// The value of `TYPE` in the metadata of a grid.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GridType {
    Horizontal,
    Geographic3d,
    EllipsoidalHeight,
    VerticalToVertical,
    GeographicToVertical,
}

impl GridType {
    /// The type of a grid, if it is one that `gridshift` can use.
    pub(super) fn of(grid: &Grid<Generic>) -> Option<Self> {
        match purpose(grid) {
            "HORIZONTAL_OFFSET" => Some(Self::Horizontal),
            "GEOGRAPHIC_3D_OFFSET" => Some(Self::Geographic3d),
            "ELLIPSOIDAL_HEIGHT_OFFSET" => Some(Self::EllipsoidalHeight),
            "VERTICAL_OFFSET_VERTICAL_TO_VERTICAL" => Some(Self::VerticalToVertical),
            "VERTICAL_OFFSET_GEOGRAPHIC_TO_VERTICAL" => Some(Self::GeographicToVertical),
            _ => None,
        }
    }
}

fn purpose(grid: &Grid<Generic>) -> &str {
    grid.values().map_or("", |values| values.purpose())
}

/// What the grids of a list are for (`checkGridTypes`).
#[derive(Clone, Copy, Debug)]
pub(super) struct GridTypes {
    /// The type of the first pass.
    pub(super) main: GridType,
    /// The type of a second pass for the heights.
    pub(super) auxiliary: Option<GridType>,
    pub(super) has_horizontal: bool,
    has_geographic_3d: bool,
    /// Whether the last grid has projected coordinates.
    pub(super) is_projected: bool,
    /// A constant that is added after the forward direction, as some projected
    /// grids have it.
    pub(super) offset: [f64; 2],
}

impl GridTypes {
    /// Whether the grids move positions, not only heights.
    pub(super) const fn shifts_positions(&self) -> bool {
        self.has_geographic_3d || self.has_horizontal
    }

    /// Looks at the grids that are in no other one.
    pub(super) fn read(sets: &[Arc<GridSet<Generic>>]) -> Result<Self, GridError> {
        let mut has_horizontal = false;
        let mut has_geographic_3d = false;
        let mut has_ellipsoidal = false;
        let mut has_vertical = false;
        let mut has_to_vertical = false;
        let mut is_projected = false;
        let mut offsets = ["", ""];
        let mut count = 0_usize;
        for set in sets {
            let invalid = |problem| GridError::Invalid {
                name: set.name().to_owned(),
                problem,
            };
            for grid in set.grids() {
                count += 1;
                match GridType::of(grid) {
                    Some(GridType::Horizontal) => {
                        has_horizontal = true;
                        for (sample, offset) in offsets.iter_mut().enumerate() {
                            if offset.is_empty() {
                                *offset = grid.values().map_or("", |values| {
                                    values.metadata("constant_offset", Some(sample))
                                });
                            }
                        }
                    }
                    Some(GridType::Geographic3d) => has_geographic_3d = true,
                    Some(GridType::EllipsoidalHeight) => has_ellipsoidal = true,
                    Some(GridType::VerticalToVertical) => has_vertical = true,
                    Some(GridType::GeographicToVertical) => has_to_vertical = true,
                    None if purpose(grid).is_empty() => {
                        return Err(invalid("a grid has no TYPE"));
                    }
                    None => return Err(invalid("a grid has an unhandled TYPE")),
                }
                is_projected = !grid.extent().is_geographic;
            }
        }

        let mut offset = [0.0; 2];
        if offsets.iter().any(|text| !text.is_empty()) {
            let invalid = |problem| GridError::Invalid {
                name: sets.first().map_or("", |set| set.name()).to_owned(),
                problem,
            };
            if count > 1 {
                return Err(invalid(
                    "a grid with a constant offset must be the only one",
                ));
            }
            for (value, text) in offset.iter_mut().zip(offsets) {
                *value = text
                    .trim_ascii_start()
                    .parse()
                    .ok()
                    .filter(|value: &f64| value.is_finite())
                    .ok_or_else(|| invalid("invalid constant_offset"))?;
            }
        }

        let heights = [has_ellipsoidal, has_vertical, has_to_vertical];
        if heights.into_iter().filter(|has| *has).count() > 1 {
            return Err(GridError::Invalid {
                name: sets.first().map_or("", |set| set.name()).to_owned(),
                problem: "unsupported mix of grid types",
            });
        }
        let height = if has_ellipsoidal {
            Some(GridType::EllipsoidalHeight)
        } else if has_to_vertical {
            Some(GridType::GeographicToVertical)
        } else if has_vertical {
            Some(GridType::VerticalToVertical)
        } else {
            None
        };
        let main = if has_geographic_3d {
            GridType::Geographic3d
        } else if has_horizontal {
            GridType::Horizontal
        } else {
            // A list without any grid gets this type too, and no point is in it.
            height.unwrap_or(GridType::VerticalToVertical)
        };
        Ok(Self {
            main,
            auxiliary: height.filter(|_| has_horizontal),
            has_horizontal,
            has_geographic_3d,
            is_projected,
            offset,
        })
    }
}
