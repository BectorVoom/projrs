/// A four-dimensional coordinate.
///
/// Geographic coordinates hold longitude in `x` and latitude in `y`, in
/// radians. The layout is fixed so that batches can be copied to GPU buffers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Coord {
    /// Easting, longitude, or geocentric X.
    pub x: f64,
    /// Northing, latitude, or geocentric Y.
    pub y: f64,
    /// Height or geocentric Z.
    pub z: f64,
    /// Time, as a decimal year.
    pub t: f64,
}

impl Coord {
    /// The value upstream returns for a failed point: `+∞` in every component.
    pub const ERROR: Self = Self::new(f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::INFINITY);

    /// Creates a coordinate from all four components.
    #[must_use]
    pub const fn new(x: f64, y: f64, z: f64, t: f64) -> Self {
        Self { x, y, z, t }
    }

    /// Creates a horizontal coordinate with zero height and time.
    #[must_use]
    pub const fn from_xy(x: f64, y: f64) -> Self {
        Self::new(x, y, 0.0, 0.0)
    }

    /// Returns true if any component is NaN.
    #[must_use]
    pub fn has_nan(&self) -> bool {
        self.x.is_nan() || self.y.is_nan() || self.z.is_nan() || self.t.is_nan()
    }
}
