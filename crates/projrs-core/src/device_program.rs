//! Operations as plain data, for devices that transform many points at once.
//!
//! `projrs-ops` writes a [`Program`], and `projrs-kernels` turns it into a kernel.
//! Neither has to know the other. An [`OpCode`] becomes part of the kernel, and the
//! parameters go into a buffer, so programs that only differ in parameters, such as
//! two UTM zones, share one kernel.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::TransformError;

/// The place of each value in the header of a grid in a [`GridTable`].
pub mod grid_header {
    /// Position of the first column.
    pub const WEST: usize = 0;
    /// Position of the first row.
    pub const SOUTH: usize = 1;
    /// Position of the last column.
    pub const EAST: usize = 2;
    /// Position of the last row.
    pub const NORTH: usize = 3;
    /// Distance between columns.
    pub const STEP_X: usize = 4;
    /// Distance between rows.
    pub const STEP_Y: usize = 5;
    /// `1 / step_x`.
    pub const PER_STEP_X: usize = 6;
    /// `1 / step_y`.
    pub const PER_STEP_Y: usize = 7;
    /// How far a point may lie outside.
    pub const TOLERANCE: usize = 8;
    /// 1 if the columns go around the world.
    pub const IS_FULL_CIRCLE: usize = 9;
    /// 1 for the grid `null`.
    pub const IS_NULL: usize = 10;
    /// The number of columns.
    pub const WIDTH: usize = 11;
    /// The number of rows.
    pub const HEIGHT: usize = 12;
    /// The index of the first value of the grid in the nodes.
    pub const FIRST_NODE: usize = 13;
    /// The index of the first grid after this one and all grids inside it.
    pub const NEXT: usize = 14;
    /// The number of values of a header.
    pub const LENGTH: usize = 15;
}

/// The grids of a list of grid files, as numbers for a device.
///
/// The grids are in the order of the search: each grid, then those inside it. The
/// headers are described by [`grid_header`]. A horizontal grid has a longitude and a
/// latitude shift per node, and a vertical grid one value, NaN for no data. Rows
/// follow each other.
pub struct GridTable {
    headers: Vec<f64>,
    count: usize,
    nodes: Vec<f32>,
    id: u64,
}

impl GridTable {
    /// A table with [`grid_header::LENGTH`] numbers per grid in `headers`.
    #[must_use]
    pub fn new(headers: Vec<f64>, nodes: Vec<f32>) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let count = headers.len() / grid_header::LENGTH;
        Self {
            headers,
            count,
            nodes,
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// The headers of all grids.
    #[must_use]
    pub fn headers(&self) -> &[f64] {
        &self.headers
    }

    /// The number of grids.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// The values of all grids.
    #[must_use]
    pub fn nodes(&self) -> &[f32] {
        &self.nodes
    }

    /// A number that no other table of this process has.
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }
}

/// Tables are equal if they are the same one.
impl PartialEq for GridTable {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl fmt::Debug for GridTable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GridTable")
            .field("id", &self.id)
            .field("grids", &self.count)
            .field("values", &self.nodes.len())
            .finish_non_exhaustive()
    }
}

/// The formulas of a map projection.
///
/// The parameters are listed in the order in which a program holds them. Both
/// directions have the same parameters.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum ProjectionKind {
    /// `merc` on an ellipsoid: scale, eccentricity.
    Mercator,
    /// `merc` on a sphere, and `webmerc`: scale.
    MercatorSphere,
    /// `tmerc` on a sphere: latitude of origin, scale.
    TransverseMercatorSphere,
    /// `tmerc` with the series of Evenden and Snyder: scale, squared eccentricity,
    /// squared second eccentricity, distance of the origin, radius of the rectifying
    /// sphere, 6 coefficients to the rectifying latitude, 6 from it.
    TransverseMercatorApproximate,
    /// `tmerc` and `utm` with the series of Poder and Engsager: scale of the meridian,
    /// northing of the origin, and 6 coefficients each for conformal to geographic,
    /// geographic to conformal, rectifying to conformal, and conformal to rectifying
    /// latitude.
    TransverseMercatorExact,
    /// `tmerc +algo=auto`: the parameters of the approximate and of the exact form.
    TransverseMercatorAuto,
    /// `stere` and `ups` on an ellipsoid: scale, sine and cosine of the center,
    /// latitude of origin, eccentricity.
    Stereographic(Aspect),
    /// `stere` on a sphere, with the same parameters.
    StereographicSphere(Aspect),
    /// `lcc` on an ellipsoid: scale, eccentricity, cone constant, radius at the origin,
    /// radius factor, sign of the cone constant.
    LambertConformal,
    /// `lcc` on a sphere: as on an ellipsoid, but without the eccentricity.
    LambertConformalSphere,
    /// `aea` and `leac` on an ellipsoid: cone, constant, unit, radius at the origin, `q`
    /// that counts as a pole, and `AuthalicCoefficients::parts`.
    Albers {
        /// Whether the ellipsoid is round enough for the series.
        has_series: bool,
    },
    /// `aea` and `leac` on a sphere: cone, constant, unit, radius at the origin, doubled
    /// cone.
    AlbersSphere,
    /// `laea` on an ellipsoid: scaled radius, factors for the distance, `x`, and `y`,
    /// sine and cosine of the authalic latitude of origin, latitude of origin, and
    /// `AuthalicCoefficients::parts`.
    AzimuthalEqualArea {
        /// Where the plane touches.
        aspect: Aspect,
        /// Whether the ellipsoid is round enough for the series.
        has_series: bool,
    },
    /// `laea` on a sphere: sine and cosine of the latitude of origin, and that latitude.
    AzimuthalEqualAreaSphere(Aspect),
}

/// Where the plane of an azimuthal projection touches.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Aspect {
    /// At the north pole.
    NorthPole,
    /// At the south pole.
    SouthPole,
    /// Between a pole and the equator.
    Oblique,
    /// At the equator.
    Equatorial,
}

/// The formulas of a Helmert or Molodensky-Badekas transformation.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum HelmertForm {
    /// Only a translation that does not change: 3 translations.
    Translation,
    /// Values that do not change: factor of the scale, 3 translations, 3
    /// coordinates of the reference point, 9 entries of the matrix by rows.
    Space,
    /// Values that depend on the time of the point: 3 translations, 3 rotations,
    /// the scale in ppm, the changes per year of these 7 values, the reference
    /// epoch, 3 coordinates of the reference point.
    SpaceWithRates {
        /// The exact rotation matrix, not the one for small angles.
        is_exact: bool,
        /// The angles rotate the point, not the axes.
        is_position_vector: bool,
        /// Whether it is never a plain translation.
        has_rotation: bool,
    },
    /// The 2D form: the factors of the cosine and sine, 2 translations.
    Plane,
    /// The 2D form with rates: angle, its change per year, scale, its change per
    /// year, the reference epoch, 2 translations.
    PlaneWithRates,
}

/// What an instruction does with a point.
///
/// Parameters are listed in the order in which a program holds them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum OpCode {
    /// Replaces the time: time.
    SetTime,
    /// A point with a NaN becomes NaN in every component, and is ready.
    PassNan,
    /// Fails if `x`, `y`, or `z` is `+∞`.
    RequireFinite(TransformError),
    /// Fails with [`TransformError::OutsideDomain`] if `x` is `+∞`.
    RequireFiniteX,
    /// Checks a longitude and a latitude in radians, and corrects small excesses.
    CheckGeographic {
        /// Longitudes beyond ±180° stay as they are.
        keeps_range: bool,
    },
    /// Brings the longitude into the range from -π to π.
    NormalizeLongitude,
    /// Brings the longitude into the range around a center: center.
    CenterLongitude,
    /// Changes between geographic and geocentric latitude: factor of the tangent.
    ScaleLatitude,
    /// `scale * (value + offset)` for `x`, `y`, and `z`: 3 offsets, 3 scales.
    AddThenScale,
    /// `scale * value + offset` for `x`, `y`, and `z`: 3 scales, 3 offsets.
    ScaleThenAdd,
    /// An infinite time becomes 0.
    ZeroInfiniteTime,
    /// Takes each component from the axis with this number, counted from 1. A
    /// negative number changes the sign.
    SwapAxes([i8; 4]),
    /// Saves a component.
    Save {
        /// Number of the component, from 0 for `x` to 3 for `t`.
        component: u8,
        /// Where it is saved.
        slot: u8,
    },
    /// Takes a saved component.
    Load {
        /// Number of the component, from 0 for `x` to 3 for `t`.
        component: u8,
        /// Where it was saved.
        slot: u8,
    },
    /// Geographic to geocentric coordinates: semi-major axis, squared eccentricity.
    CartesianForward,
    /// Geocentric to geographic coordinates: semi-major axis, squared eccentricity,
    /// flattening, squared second eccentricity.
    CartesianInverse,
    /// A Helmert transformation. The parameters depend on the form.
    Helmert {
        /// The formulas.
        form: HelmertForm,
        /// From the source to the target of the transformation.
        is_forward: bool,
    },
    /// A map projection between radians and coordinates relative to the semi-major
    /// axis. The parameters depend on the kind.
    Projection {
        /// The formulas.
        kind: ProjectionKind,
        /// From longitude and latitude to the plane.
        is_forward: bool,
    },
    /// Shifts longitudes and latitudes by grids: time of the event, or 0.
    HorizontalShift {
        /// Adds the shift of the grids. Otherwise, finds the point that has it added.
        is_forward: bool,
        /// Only points with a time before the event are shifted.
        has_limit: bool,
    },
    /// Shifts heights by grids: time of the event or 0, factor of the values.
    VerticalShift {
        /// Adds the value. Otherwise, subtracts it.
        is_forward: bool,
        /// Only points with a time before the event are shifted.
        has_limit: bool,
    },
}

/// One step of a [`Program`].
#[derive(Clone, Debug, PartialEq)]
pub struct Instruction {
    /// What to do.
    pub code: OpCode,
    /// The numbers for it, as [`OpCode`] lists them.
    pub parameters: Vec<f64>,
    /// The grids of a shift.
    pub grids: Option<Arc<GridTable>>,
}

/// An operation that a device can run: instructions without jumps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    instructions: Vec<Instruction>,
    stacks: [Vec<u8>; 4],
    slots: u8,
}

impl Program {
    /// The most components that can be saved at the same time.
    pub const MAX_SLOTS: u8 = 16;

    /// A program that does nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The instructions in their order.
    #[must_use]
    pub fn instructions(&self) -> &[Instruction] {
        &self.instructions
    }

    /// The number of places for saved components.
    #[must_use]
    pub const fn slots(&self) -> u8 {
        self.slots
    }

    /// Adds an instruction at the end.
    pub fn push(&mut self, code: OpCode, parameters: &[f64]) {
        self.instructions.push(Instruction {
            code,
            parameters: parameters.to_vec(),
            grids: None,
        });
    }

    /// Adds an instruction with grids at the end.
    pub fn push_with_grids(&mut self, code: OpCode, parameters: &[f64], grids: Arc<GridTable>) {
        self.instructions.push(Instruction {
            code,
            parameters: parameters.to_vec(),
            grids: Some(grids),
        });
    }

    /// Puts an instruction before all others.
    pub fn push_front(&mut self, code: OpCode, parameters: &[f64]) {
        let parameters = parameters.to_vec();
        let instruction = Instruction {
            code,
            parameters,
            grids: None,
        };
        self.instructions.insert(0, instruction);
    }

    /// Saves the components in `mask` on their stacks. Returns false if there is no
    /// place left.
    #[must_use]
    pub fn save(&mut self, mask: [bool; 4]) -> bool {
        for (component, _) in (0u8..).zip(mask).filter(|(_, is_used)| *is_used) {
            let is_free = |slot: &u8| !self.stacks.iter().flatten().any(|used| used == slot);
            let Some(slot) = (0..Self::MAX_SLOTS).find(is_free) else {
                return false;
            };
            self.stacks[usize::from(component)].push(slot);
            self.slots = self.slots.max(slot + 1);
            self.push(OpCode::Save { component, slot }, &[]);
        }
        true
    }

    /// Takes the components in `mask` from their stacks. A component with an empty
    /// stack stays as it is.
    pub fn restore(&mut self, mask: [bool; 4]) {
        for (component, _) in (0u8..).zip(mask).filter(|(_, is_used)| *is_used) {
            if let Some(slot) = self.stacks[usize::from(component)].pop() {
                self.push(OpCode::Load { component, slot }, &[]);
            }
        }
    }
}
