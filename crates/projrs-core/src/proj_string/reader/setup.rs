// Upstream: PROJ/src/init.cpp
// Upstream: PROJ/src/ell_set.cpp
// Upstream: PROJ/src/datum_set.cpp
// Upstream: PROJ/src/create.cpp

//! The checks that upstream makes when it creates an operation.
//!
//! Upstream creates the operation of every PROJ string before it reads the CRS.
//! This finds wrong values, and parameters that the operation does not read.
//! Here only the general parameters are checked, not those of one projection.

use std::f64::consts::{FRAC_PI_2, TAU};

use crate::datum::{ELLIPSOIDS, PRIME_MERIDIANS, ProjShape};
use crate::number_format::leading_integer;
use crate::parse_error::ParseErrorKind;
use crate::sexagesimal::{leading_number, parse_angle};
use crate::unit;

use super::operations::own_names;

/// The operations that need no ellipsoid, so a wrong one is no error.
const WITHOUT_ELLIPSOID: [&str; 16] = [
    "affine",
    "axisswap",
    "geocent",
    "geogoffset",
    "gridshift",
    "helmert",
    "hgridshift",
    "molobadekas",
    "noop",
    "pipeline",
    "pop",
    "push",
    "set",
    "unitconvert",
    "vgridshift",
    "xyzgridshift",
];

/// The datums of `+datum`, with their ellipsoids.
const DATUMS: [(&str, &str); 10] = [
    ("WGS84", "WGS84"),
    ("GGRS87", "GRS80"),
    ("NAD83", "GRS80"),
    ("NAD27", "clrk66"),
    ("potsdam", "bessel"),
    ("carthage", "clrk80ign"),
    ("hermannskogel", "bessel"),
    ("ire65", "mod_airy"),
    ("nzgd49", "intl"),
    ("OSGB36", "airy"),
];

/// The squared eccentricity of WGS 84, as upstream calculates it.
const WGS84_ES: f64 = {
    let f = 1.0 / 298.257_223_563;
    f * (2.0 - f)
};

type Check<T> = Result<T, ParseErrorKind>;

const fn invalid(key: &'static str) -> ParseErrorKind {
    ParseErrorKind::InvalidParameter { key }
}

struct Item<'a> {
    key: &'a str,
    value: &'a str,
    is_read: bool,
}

/// The parameters of one operation. Names are compared exactly.
struct List<'a>(Vec<Item<'a>>);

impl<'a> List<'a> {
    /// Finds a parameter, and marks it as read.
    fn find(&mut self, key: &str) -> Option<&'a str> {
        let item = self.0.iter_mut().find(|item| item.key == key)?;
        item.is_read = true;
        Some(item.value)
    }

    /// The value of a parameter, without marking it as read.
    fn value(&self, key: &str) -> Option<&'a str> {
        let item = self.0.iter().find(|item| item.key == key)?;
        Some(item.value)
    }

    fn has(&self, key: &str) -> bool {
        self.value(key).is_some()
    }

    /// Finds the first of some parameters that exists.
    fn find_first(&mut self, keys: &[&'static str]) -> Option<(&'static str, &'a str)> {
        let key = keys.iter().copied().find(|key| self.has(key))?;
        Some((key, self.find(key)?))
    }

    fn push(&mut self, key: &'a str, value: &'a str) {
        self.0.push(Item {
            key,
            value,
            is_read: false,
        });
    }
}

/// Checks the general parameters of an operation. Returns for each parameter
/// whether the operation reads it.
///
/// # Errors
/// Returns an error if the operation does not exist or a value is wrong.
pub fn set_up(operation: &str, parameters: &[(&str, &str)]) -> Check<Vec<bool>> {
    let Some(own_names) = own_names(operation) else {
        return Err(invalid("proj"));
    };
    let mut list = List(Vec::with_capacity(parameters.len() + 1));
    for (key, value) in parameters {
        list.push(key, value);
    }
    let is_pipeline = operation == "pipeline";
    if !is_pipeline {
        add_default_ellipsoid(&mut list);
        if let Some(datum) = list.find("datum") {
            let (_, ellipsoid) = DATUMS
                .iter()
                .find(|(name, _)| *name == datum)
                .ok_or_else(|| invalid("datum"))?;
            list.push("ellps", ellipsoid);
        }
    }
    // A string without a pipeline can repeat `+proj`. Upstream keeps the second.
    list.find("proj");
    list.find("nadgrids");
    list.find("towgs84");
    let es = match squared_eccentricity(&mut list) {
        Err(_) if WITHOUT_ELLIPSOID.contains(&operation) => WGS84_ES,
        result => result?,
    };
    if es != 0.0 {
        list.find("geoc");
    }
    check_coordinates(&mut list)?;
    check_units(&mut list, "units", "to_meter")?;
    check_units(&mut list, "vunits", "vto_meter")?;
    check_prime_meridian(&mut list)?;

    for name in own_names {
        if is_read(operation, name, &list, es == 0.0) {
            list.find(name);
        }
    }
    match operation {
        "axisswap" => check_axis_order(&list)?,
        // These look for `k` even if there is `k_0`.
        "krovak" | "mod_krovak" => {
            list.find("k");
        }
        "ob_tran" => {
            rotated_projection(&mut list)?;
            check_pole(&list)?;
        }
        "topocentric" => check_origin(&list)?,
        "unitconvert" => check_unit_conversion(&list)?,
        _ => {}
    }
    list.0.truncate(parameters.len());
    Ok(list.0.iter().map(|item| item.is_read).collect())
}

fn add_default_ellipsoid(list: &mut List<'_>) {
    const DEFINITIONS: [&str; 8] = ["datum", "ellps", "a", "b", "rf", "f", "e", "es"];
    if list.find("no_defs").is_none() && list.find_first(&DEFINITIONS).is_none() {
        list.push("ellps", "GRS80");
    }
}

/// Reads the number at the start of a text, or 0.
fn number(text: &str) -> f64 {
    leading_number(text).0
}

/// Reads the angle in radians at the start of a text.
fn radians(text: &str, key: &'static str) -> Check<f64> {
    parse_angle(text)
        .map(|(angle, _)| angle)
        .ok_or_else(|| invalid(key))
}

fn from_flattening(f: f64) -> f64 {
    2.0 * f - f * f
}

fn squared_eccentricity(list: &mut List<'_>) -> Check<f64> {
    let positive = |key, value| {
        let value = number(value);
        if value > 0.0 && value.is_finite() {
            Ok(value)
        } else {
            Err(invalid(key))
        }
    };
    if let Some(radius) = list.find("R") {
        return positive("R", radius).map(|_| 0.0);
    }
    let mut size = None;
    let mut es = 0.0;
    if let Some(name) = list.find("ellps") {
        let (_, a, shape, _) = ELLIPSOIDS
            .iter()
            .find(|(id, ..)| *id == name)
            .ok_or_else(|| invalid("ellps"))?;
        size = Some(*a);
        es = from_flattening(match shape {
            ProjShape::InverseFlattening(rf) => 1.0 / rf,
            ProjShape::SemiMinorAxis(b) => (a - b) / a,
        });
    }
    if let Some(value) = list.find("a") {
        size = Some(positive("a", value)?);
    }
    let a = size.ok_or_else(|| invalid("a"))?;

    if let Some((key, value)) = list.find_first(&["rf", "f", "es", "e", "b"]) {
        let number = number(value);
        es = match key {
            "rf" => from_flattening(1.0 / positive(key, value)?),
            "f" => from_flattening(number),
            "es" => number,
            "e" if number >= 0.0 => number * number,
            "b" => from_flattening((a - positive(key, value)?) / a),
            _ => f64::NAN,
        };
        if !(0.0..1.0).contains(&es) || key == "f" && number < 0.0 {
            return Err(invalid(key));
        }
    }

    let spheres = [
        "R_A", "R_V", "R_a", "R_g", "R_h", "R_lat_a", "R_lat_g", "R_C",
    ];
    if let Some((key, value)) = list.find_first(&spheres) {
        if matches!(key, "R_lat_a" | "R_lat_g") && radians(value, key)?.abs() > FRAC_PI_2 {
            return Err(invalid(key));
        }
        return Ok(0.0);
    }
    Ok(es)
}

fn check_coordinates(list: &mut List<'_>) -> Check<()> {
    list.find("over");
    list.find("geoidgrids");
    if let Some(center) = list.find("lon_wrap")
        && radians(center, "lon_wrap")?.abs() >= 10.0 * TAU
    {
        return Err(invalid("lon_wrap"));
    }
    if let Some(axes) = list.find("axis") {
        // Opposite directions such as `e` and `w` are the same axis.
        let mut numbers: Vec<_> = axes
            .bytes()
            .filter_map(|letter| b"ewnsud".iter().position(|known| *known == letter))
            .map(|position| position / 2)
            .collect();
        numbers.sort_unstable();
        if axes.len() != 3 || numbers != [0, 1, 2] {
            return Err(invalid("axis"));
        }
    }
    list.find("lon_0");
    if let Some(latitude) = list.find("lat_0")
        && radians(latitude, "lat_0")?.abs() > FRAC_PI_2
    {
        return Err(invalid("lat_0"));
    }
    for key in ["x_0", "y_0", "z_0", "t_0"] {
        list.find(key);
    }
    if let Some((key, scale)) = list.find_first(&["k_0", "k"])
        && number(scale) <= 0.0
    {
        return Err(invalid(key));
    }
    Ok(())
}

/// `name` is the parameter with the name of a unit, `factor` the one with a
/// number or a ratio such as `1200/3937`.
fn check_units(list: &mut List<'_>, name: &'static str, factor: &'static str) -> Check<()> {
    if let Some(unit) = list.find(name) {
        if unit::LINEAR_UNITS.iter().any(|known| known.id == unit) {
            return Ok(());
        }
        return Err(invalid(name));
    }
    if let Some(text) = list.find(factor) {
        let (mut value, length) = leading_number(text);
        if let Some(divisor) = text.get(length..).and_then(|rest| rest.strip_prefix('/')) {
            value /= number(divisor);
        }
        if !(value > 0.0 && value.is_finite()) {
            return Err(invalid(factor));
        }
    }
    Ok(())
}

fn check_prime_meridian(list: &mut List<'_>) -> Check<()> {
    let Some(name) = list.find("pm") else {
        return Ok(());
    };
    let is_angle = || {
        parse_angle(name).is_some_and(|(angle, length)| {
            length == name.len() && (angle != 0.0 || name.starts_with('0'))
        })
    };
    if PRIME_MERIDIANS.iter().any(|(id, _)| *id == name) || is_angle() {
        Ok(())
    } else {
        Err(invalid("pm"))
    }
}

/// Whether an operation reads one of its own parameters. Some depend on others.
fn is_read(operation: &str, key: &str, list: &List<'_>, is_sphere: bool) -> bool {
    let has = |key| list.has(key);
    match (operation, key) {
        ("tmerc" | "utm", "algo") => !has("approx"),
        ("omerc", "lonc") => has("alpha") || has("gamma"),
        ("omerc", "lat_1" | "lon_1" | "lat_2" | "lon_2") => !has("alpha") && !has("gamma"),
        ("omerc", "no_off" | "no_uoff") => has("alpha") || has("gamma"),
        ("ocea", "lonc") => has("alpha"),
        ("ocea", "lat_1" | "lon_1" | "lat_2" | "lon_2") => !has("alpha"),
        ("aeqd", "guam") | ("cass", "hyperbolic") => !is_sphere,
        ("peirce_q", "scrollx") => list.value("shape") == Some("horizontal"),
        ("peirce_q", "scrolly") => list.value("shape") == Some("vertical"),
        ("dsea", "net") => !has("dual"),
        ("ob_tran", "o_lat_c" | "o_lon_c") => has("o_alpha"),
        ("ob_tran", "o_lon_p") => !has("o_alpha") && has("o_lat_p"),
        ("ob_tran", "o_lat_p") => !has("o_alpha"),
        ("ob_tran", "o_lat_1" | "o_lon_1" | "o_lat_2" | "o_lon_2") => {
            !has("o_alpha") && !has("o_lat_p")
        }
        _ => true,
    }
}

/// Upstream needs either `+order` or `+axis`. Each axis may occur once.
fn check_axis_order(list: &List<'_>) -> Check<()> {
    let Some(order) = list.value("order") else {
        return if list.has("axis") {
            Ok(())
        } else {
            Err(invalid("order"))
        };
    };
    let mut axes: Vec<_> = order
        .strip_suffix(',')
        .unwrap_or(order)
        .split(',')
        .take(4)
        .map(|axis| leading_integer(axis).map(i32::abs))
        .collect();
    axes.sort_unstable();
    let is_valid = !list.has("axis")
        && order.bytes().all(|byte| b"1234-,".contains(&byte))
        && axes.len() >= 2
        && axes.iter().copied().eq((1..).take(axes.len()).map(Some));
    if is_valid {
        Ok(())
    } else {
        Err(invalid("order"))
    }
}

fn check_unit_conversion(list: &List<'_>) -> Check<()> {
    const TIME_UNITS: [&str; 4] = ["mjd", "decimalyear", "gps_week", "yyyymmdd"];
    // Whether the unit is linear. `None` if it has no name.
    let is_linear = |key: &'static str| {
        let Some(text) = list.value(key) else {
            return Ok(None);
        };
        let has = |units: &[unit::ProjUnit]| units.iter().any(|unit| unit.id == text);
        let factor = number(text);
        if has(unit::LINEAR_UNITS) {
            Ok(Some(true))
        } else if has(unit::ANGULAR_UNITS) {
            Ok(Some(false))
        } else if factor != 0.0 && factor.is_finite() {
            Ok(None)
        } else {
            Err(invalid(key))
        }
    };
    for (from, to) in [("xy_in", "xy_out"), ("z_in", "z_out")] {
        if let (Some(from), Some(to_is_linear)) = (is_linear(from)?, is_linear(to)?)
            && from != to_is_linear
        {
            return Err(invalid(to));
        }
    }
    for key in ["t_in", "t_out"] {
        if list
            .value(key)
            .is_some_and(|unit| !TIME_UNITS.contains(&unit))
        {
            return Err(invalid(key));
        }
    }
    Ok(())
}

/// Checks the projection inside `ob_tran`, which gets the same parameters.
fn rotated_projection(list: &mut List<'_>) -> Check<()> {
    let Some(name) = list.find("o_proj").filter(|name| *name != "ob_tran") else {
        return Err(invalid("o_proj"));
    };
    let parameters: Vec<_> = list.0.iter().map(|item| (item.key, item.value)).collect();
    for (item, is_read) in list.0.iter_mut().zip(set_up(name, &parameters)?) {
        item.is_read |= is_read;
    }
    Ok(())
}

/// The new pole of `ob_tran` comes from an azimuth, from its coordinates, or from
/// two points on the new equator.
fn check_pole(list: &List<'_>) -> Check<()> {
    const LIMIT: f64 = 1e-10;
    let latitude = |key| radians(list.value(key).unwrap_or_default(), key);
    if list.has("o_alpha") {
        let center = latitude("o_lat_c")?;
        return if (center.abs() - FRAC_PI_2).abs() <= LIMIT {
            Err(invalid("o_lat_c"))
        } else {
            Ok(())
        };
    }
    if list.has("o_lat_p") {
        return Ok(());
    }
    let (first, second) = (latitude("o_lat_1")?, latitude("o_lat_2")?);
    if first.abs() > FRAC_PI_2 - LIMIT || first.abs() < LIMIT {
        Err(invalid("o_lat_1"))
    } else if second.abs() > FRAC_PI_2 - LIMIT || (first - second).abs() < LIMIT {
        Err(invalid("o_lat_2"))
    } else {
        Ok(())
    }
}

/// The origin of `topocentric` is either geocentric or geographic.
fn check_origin(list: &List<'_>) -> Check<()> {
    let [x, y, z, longitude, latitude, height] =
        ["X_0", "Y_0", "Z_0", "lon_0", "lat_0", "h_0"].map(|key| list.has(key));
    let is_geocentric = x && y && z && !(longitude || latitude || height);
    let is_geographic = longitude && latitude && !(x || y || z);
    if is_geocentric || is_geographic {
        Ok(())
    } else {
        Err(invalid(if x { "X_0" } else { "lon_0" }))
    }
}
