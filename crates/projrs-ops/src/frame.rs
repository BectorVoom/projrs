// Upstream: PROJ/src/init.cpp
// Upstream: PROJ/src/ell_set.cpp
// Upstream: PROJ/src/adjlon.cpp

//! The general parameters that every operation shares.

use std::f64::consts::{FRAC_PI_2, TAU};

use projrs_core::datum::{ELLIPSOIDS, PRIME_MERIDIANS, ProjShape};
use projrs_core::float_math::sin;
use projrs_core::sexagesimal::{leading_number, parse_angle};
use projrs_core::unit::LINEAR_UNITS;
use projrs_core::{Ellipsoid, EllipsoidParts};

use crate::OperationError;
use crate::parameters::{Parameters, invalid_text};

/// Position, size, and units of the coordinates of an operation.
///
/// The constructor of an operation can change the values. `utm`, for example,
/// sets the central meridian from its zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The ellipsoid, after a change to a sphere by `+R_A` and similar.
    pub ellipsoid: Ellipsoid,
    /// The radius that the inverse direction divides plane coordinates by, if it is
    /// not the semi-major axis. Upstream's `krovak` changes the ellipsoid without
    /// changing `ra`, so its inverse still uses the axis of the given one.
    pub inverse_radius: Option<f64>,
    /// Central meridian in radians (`lon_0`).
    pub central_meridian: f64,
    /// Latitude of origin in radians (`lat_0`).
    pub origin_latitude: f64,
    /// False easting in metres (`x_0`).
    pub false_easting: f64,
    /// False northing in metres (`y_0`).
    pub false_northing: f64,
    /// Offset of heights in metres (`z_0`).
    pub height_offset: f64,
    /// Scale factor (`k_0`).
    pub scale: f64,
    /// Metres per horizontal unit (`to_meter`).
    pub to_metre: f64,
    /// Metres per vertical unit (`vto_meter`).
    pub vertical_to_metre: f64,
    /// Longitude of the prime meridian in radians (`pm`).
    pub prime_meridian: f64,
    /// Center of the range of output longitudes in radians (`lon_wrap`).
    pub longitude_center: Option<f64>,
    /// Keep longitudes outside ±180° (`over`).
    pub keeps_longitude_range: bool,
    /// Latitudes on the outside are geocentric (`geoc`).
    pub has_geocentric_latitude: bool,
}

impl Frame {
    /// Creates a frame in metres, centred on latitude and longitude 0, without
    /// offsets.
    #[must_use]
    pub const fn new(ellipsoid: Ellipsoid) -> Self {
        Self {
            ellipsoid,
            inverse_radius: None,
            central_meridian: 0.0,
            origin_latitude: 0.0,
            false_easting: 0.0,
            false_northing: 0.0,
            height_offset: 0.0,
            scale: 1.0,
            to_metre: 1.0,
            vertical_to_metre: 1.0,
            prime_meridian: 0.0,
            longitude_center: None,
            keeps_longitude_range: false,
            has_geocentric_latitude: false,
        }
    }

    /// The factor that makes plane coordinates relative to the semi-major axis (`ra`).
    pub(crate) fn per_radius(&self) -> f64 {
        1.0 / self.inverse_radius.unwrap_or(self.ellipsoid.semi_major())
    }

    /// Reads the general parameters for an ellipsoid.
    pub(crate) fn read(
        parameters: &Parameters,
        ellipsoid: Ellipsoid,
    ) -> Result<Self, OperationError> {
        let mut frame = Self::new(ellipsoid);
        frame.has_geocentric_latitude =
            !ellipsoid.is_sphere() && parameters.flag("geoc").unwrap_or(false);
        frame.keeps_longitude_range = parameters.flag("over").unwrap_or(false);
        frame.longitude_center = parameters.angle("lon_wrap")?;
        if let Some(center) = frame.longitude_center {
            let is_near = center.abs() < 10.0 * TAU;
            if !is_near {
                return Err(OperationError::InvalidParameter {
                    parameter: "lon_wrap",
                    value: center,
                    requirement: "must be less than 10 turns",
                });
            }
        }
        if let Some(axis) = parameters.text("axis")
            && (axis.len() != 3 || !axis.bytes().all(|letter| b"ewnsud".contains(&letter)))
        {
            return Err(invalid_text("axis", axis));
        }
        frame.central_meridian = parameters.angle("lon_0")?.unwrap_or(0.0);
        frame.origin_latitude = origin_latitude(parameters)?;
        frame.false_easting = parameters.number("x_0").unwrap_or(0.0);
        frame.false_northing = parameters.number("y_0").unwrap_or(0.0);
        frame.height_offset = parameters.number("z_0").unwrap_or(0.0);
        let scale = parameters.number("k_0").or_else(|| parameters.number("k"));
        frame.scale = scale.unwrap_or(1.0);
        if frame.scale <= 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "k_0",
                value: frame.scale,
                requirement: "must be positive",
            });
        }
        frame.to_metre = unit_factor(parameters, "units", "to_meter")?.unwrap_or(1.0);
        frame.vertical_to_metre =
            unit_factor(parameters, "vunits", "vto_meter")?.unwrap_or(frame.to_metre);
        frame.prime_meridian = prime_meridian(parameters)?;
        Ok(frame)
    }
}

fn origin_latitude(parameters: &Parameters) -> Result<f64, OperationError> {
    let latitude = parameters.angle("lat_0")?.unwrap_or(0.0);
    if latitude.abs() > FRAC_PI_2 {
        return Err(OperationError::InvalidParameter {
            parameter: "lat_0",
            value: latitude,
            requirement: "must be between -90° and 90°",
        });
    }
    Ok(latitude)
}

/// Reads a unit by its name, or by a number or ratio such as `1200/3937`.
fn unit_factor(
    parameters: &Parameters,
    name_key: &'static str,
    factor_key: &'static str,
) -> Result<Option<f64>, OperationError> {
    let (key, text) = if let Some(name) = parameters.text(name_key) {
        let unit = LINEAR_UNITS.iter().find(|unit| unit.id == name);
        let unit = unit.ok_or_else(|| invalid_text(name_key, name))?;
        (name_key, unit.to_meter)
    } else if let Some(text) = parameters.text(factor_key) {
        (factor_key, text)
    } else {
        return Ok(None);
    };
    let (mut factor, length) = leading_number(text);
    if let Some(divisor) = text.get(length..).and_then(|rest| rest.strip_prefix('/')) {
        let divisor = leading_number(divisor).0;
        if divisor == 0.0 {
            return Err(invalid_text(key, text));
        }
        factor /= divisor;
    }
    if factor <= 0.0 {
        return Err(invalid_text(key, text));
    }
    Ok(Some(factor))
}

fn prime_meridian(parameters: &Parameters) -> Result<f64, OperationError> {
    let Some(name) = parameters.text("pm") else {
        return Ok(0.0);
    };
    let known = PRIME_MERIDIANS.iter().find(|(id, _)| *id == name);
    if let Some((longitude, _)) = known.and_then(|(_, definition)| parse_angle(definition)) {
        return Ok(longitude);
    }
    match parse_angle(name) {
        Some((longitude, length))
            if length == name.len() && (longitude != 0.0 || name.starts_with('0')) =>
        {
            Ok(longitude)
        }
        _ => Err(invalid_text("pm", name)),
    }
}

/// Reads the ellipsoid of the parameters, such as `ellps=GRS80` or `a=6378137
/// rf=298.25`. There is no default.
///
/// Upstream: `pj_ell_set`.
///
/// # Errors
/// Returns an error if the parameters give no valid ellipsoid.
pub fn read_ellipsoid(parameters: &Parameters) -> Result<Ellipsoid, OperationError> {
    if let Some(radius) = parameters.number("R") {
        let radius = positive("R", radius)?;
        return Ok(Ellipsoid::sphere(radius)?);
    }
    let mut parts = EllipsoidParts::default();
    if let Some(name) = parameters.text("ellps") {
        let known = ELLIPSOIDS.iter().find(|(id, ..)| *id == name);
        let (_, semi_major, shape, _) = known.ok_or_else(|| invalid_text("ellps", name))?;
        parts.semi_major = *semi_major;
        match shape {
            ProjShape::InverseFlattening(value) => set_flattening(&mut parts, 1.0 / value),
            ProjShape::SemiMinorAxis(value) => set_semi_minor(&mut parts, *value),
        }
    }
    if let Some(semi_major) = parameters.number("a") {
        parts.semi_major = positive("a", semi_major)?;
    }
    if parts.semi_major == 0.0 {
        return Err(OperationError::MissingParameter { parameter: "a" });
    }
    read_shape(parameters, &mut parts)?;
    let ellipsoid = Ellipsoid::from_parts(parts)?;
    Ok(match sphere_radius(parameters, &ellipsoid)? {
        Some(radius) => Ellipsoid::sphere(radius)?,
        None => ellipsoid,
    })
}

fn positive(parameter: &'static str, value: f64) -> Result<f64, OperationError> {
    if value > 0.0 && value.is_finite() {
        Ok(value)
    } else {
        Err(OperationError::InvalidParameter {
            parameter,
            value,
            requirement: "must be positive and finite",
        })
    }
}

fn set_flattening(parts: &mut EllipsoidParts, flattening: f64) {
    parts.flattening = flattening;
    parts.eccentricity_squared = 2.0 * flattening - flattening * flattening;
}

fn set_semi_minor(parts: &mut EllipsoidParts, semi_minor: f64) {
    parts.semi_minor = semi_minor;
    if semi_minor != parts.semi_major {
        set_flattening(parts, (parts.semi_major - semi_minor) / parts.semi_major);
    }
}

/// Reads the first shape parameter. It replaces the shape of a named ellipsoid.
fn read_shape(parameters: &Parameters, parts: &mut EllipsoidParts) -> Result<(), OperationError> {
    const KEYS: [&str; 5] = ["rf", "f", "es", "e", "b"];
    let given = KEYS
        .iter()
        .find_map(|key| parameters.number(key).map(|value| (*key, value)));
    let Some((key, value)) = given else {
        if parts.eccentricity_squared == 0.0 {
            parts.flattening = 0.0;
            parts.semi_minor = parts.semi_major;
        }
        return Ok(());
    };
    *parts = EllipsoidParts {
        semi_major: parts.semi_major,
        ..EllipsoidParts::default()
    };
    let in_unit_range = |value: f64| {
        if (0.0..1.0).contains(&value) {
            Ok(value)
        } else {
            Err(OperationError::InvalidParameter {
                parameter: key,
                value,
                requirement: "must be at least 0 and less than 1",
            })
        }
    };
    match key {
        "rf" => set_flattening(parts, 1.0 / positive(key, value)?),
        "f" => set_flattening(parts, in_unit_range(value)?),
        "es" => parts.eccentricity_squared = in_unit_range(value)?,
        "e" => {
            parts.eccentricity = in_unit_range(value)?;
            parts.eccentricity_squared = value * value;
        }
        _ => set_semi_minor(parts, positive(key, value)?),
    }
    Ok(())
}

/// The radius of the sphere that `+R_A` and similar parameters ask for.
fn sphere_radius(
    parameters: &Parameters,
    ellipsoid: &Ellipsoid,
) -> Result<Option<f64>, OperationError> {
    const SIXTH: f64 = 1.0 / 6.0;
    const RA4: f64 = 17.0 / 360.0;
    const RA6: f64 = 67.0 / 3024.0;
    const RV4: f64 = 5.0 / 72.0;
    const RV6: f64 = 55.0 / 1296.0;
    const KEYS: [&str; 8] = [
        "R_A", "R_V", "R_a", "R_g", "R_h", "R_lat_a", "R_lat_g", "R_C",
    ];
    let Some(key) = KEYS.into_iter().find(|key| parameters.has(key)) else {
        return Ok(None);
    };
    let (a, b) = (ellipsoid.semi_major(), ellipsoid.semi_minor());
    let es = ellipsoid.eccentricity_squared();
    let radius = match key {
        "R_A" => a * (1.0 - es * (SIXTH + es * (RA4 + es * RA6))),
        "R_V" => a * (1.0 - es * (SIXTH + es * (RV4 + es * RV6))),
        "R_a" => (a + b) / 2.0,
        "R_g" => (a * b).sqrt(),
        "R_h" => (2.0 * a * b) / (a + b),
        _ => {
            // Upstream reads `lat_0` only after the ellipsoid, so `R_C` always
            // takes the radius at the equator.
            let latitude = if key == "R_C" {
                0.0
            } else {
                parameters.angle(key)?.unwrap_or(0.0)
            };
            if latitude.abs() > FRAC_PI_2 {
                return Err(OperationError::InvalidParameter {
                    parameter: key,
                    value: latitude,
                    requirement: "must be between -90° and 90°",
                });
            }
            let sin = sin(latitude);
            let t = 1.0 - es * sin * sin;
            if key == "R_lat_a" {
                a * ((1.0 - es + t) / (2.0 * t * t.sqrt()))
            } else {
                a * ((1.0 - es).sqrt() / t)
            }
        }
    };
    Ok(Some(radius))
}
