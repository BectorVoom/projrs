//! Changes of units, axes, and kinds of coordinates.

mod axis_swap;
mod cartesian;
mod geoc;
mod plain;
mod topocentric;
mod unitconvert;

pub use axis_swap::AxisSwap;
pub use cartesian::Cartesian;
pub use geoc::GeocentricLatitude;
pub use topocentric::Topocentric;
pub use unitconvert::{TimeUnit, UnitConvert};

use crate::pipeline::stack_setup;
use crate::registry::RegisteredOperation;

/// The conversions that `+proj` can name.
pub(crate) const OPERATIONS: &[RegisteredOperation] = &[
    RegisteredOperation::without_ellipsoid("axisswap", "Axis ordering", axis_swap::create),
    RegisteredOperation::new("cart", "Geodetic/cartesian conversions", cartesian::create),
    RegisteredOperation::new("geoc", "Geocentric Latitude", geoc::create),
    RegisteredOperation::without_ellipsoid("geocent", "Geocentric", cartesian::create_geocentric),
    RegisteredOperation::new("latlon", LONGLAT, plain::create_longlat),
    RegisteredOperation::new("latlong", LONGLAT, plain::create_longlat),
    RegisteredOperation::new("longlat", LONGLAT, plain::create_longlat),
    RegisteredOperation::new("lonlat", "Lat/long (Geodetic)", plain::create_longlat),
    RegisteredOperation::without_ellipsoid("noop", "No operation", plain::create_noop),
    RegisteredOperation::without_ellipsoid(
        "pop",
        "Retrieve coordinate value from pipeline stack",
        |parameters, _| Ok(stack_setup(parameters, false)),
    ),
    RegisteredOperation::without_ellipsoid(
        "push",
        "Save coordinate value on pipeline stack",
        |parameters, _| Ok(stack_setup(parameters, true)),
    ),
    RegisteredOperation::without_ellipsoid("set", "Set coordinate value", plain::create_set),
    RegisteredOperation::new(
        "topocentric",
        "Geocentric/Topocentric conversion",
        topocentric::create,
    ),
    RegisteredOperation::without_ellipsoid("unitconvert", "Unit conversion", unitconvert::create),
];

const LONGLAT: &str = "Lat/long (Geodetic alias)";
