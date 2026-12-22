// Upstream: PROJ/src/iso19111/io.cpp

//! The datum of a PROJ string.

use crate::datum::{
    EARTH, ELLIPSOIDS, EllipsoidDefinition, GeodeticDatum, PRIME_MERIDIANS, PrimeMeridian,
    ProjShape, guess_celestial_body,
};
use crate::float_math;
use crate::object::{Criterion, ObjectProperties};
use crate::parse_error::ParseError;
use crate::sexagesimal::parse_angle;
use crate::unit::{Measure, UnitOfMeasure};

use super::parameters::{Parameters, angle, invalid, number, to_degrees};

/// A datum of `+datum`. WGS84, NAD83, and NAD27 are not here.
struct KnownDatum {
    key: &'static str,
    name: &'static str,
    code: u32,
    ellipsoid: &'static str,
    ellipsoid_code: u32,
    semi_major_axis: f64,
    inverse_flattening: f64,
}

const KNOWN_DATUMS: [KnownDatum; 7] = [
    KnownDatum {
        key: "GGRS87",
        name: "Greek Geodetic Reference System 1987",
        code: 6121,
        ellipsoid: "GRS 1980",
        ellipsoid_code: 7019,
        semi_major_axis: 6_378_137.0,
        inverse_flattening: 298.257_222_101,
    },
    KnownDatum {
        key: "potsdam",
        name: "Deutsches Hauptdreiecksnetz",
        code: 6314,
        ellipsoid: "Bessel 1841",
        ellipsoid_code: 7004,
        semi_major_axis: 6_377_397.155,
        inverse_flattening: 299.152_812_8,
    },
    KnownDatum {
        key: "carthage",
        name: "Carthage",
        code: 6223,
        ellipsoid: "Clarke 1880 (IGN)",
        ellipsoid_code: 7011,
        semi_major_axis: 6_378_249.2,
        inverse_flattening: 293.466_021_3,
    },
    KnownDatum {
        key: "hermannskogel",
        name: "Militar-Geographische Institut",
        code: 6312,
        ellipsoid: "Bessel 1841",
        ellipsoid_code: 7004,
        semi_major_axis: 6_377_397.155,
        inverse_flattening: 299.152_812_8,
    },
    KnownDatum {
        key: "ire65",
        name: "TM65",
        code: 6299,
        ellipsoid: "Airy Modified 1849",
        ellipsoid_code: 7002,
        semi_major_axis: 6_377_340.189,
        inverse_flattening: 299.324_964_6,
    },
    KnownDatum {
        key: "nzgd49",
        name: "New Zealand Geodetic Datum 1949",
        code: 6272,
        ellipsoid: "International 1924",
        ellipsoid_code: 7022,
        semi_major_axis: 6_378_388.0,
        inverse_flattening: 297.0,
    },
    KnownDatum {
        key: "OSGB36",
        name: "OSGB 1936",
        code: 6277,
        ellipsoid: "Airy 1830",
        ellipsoid_code: 7001,
        semi_major_axis: 6_377_563.396,
        inverse_flattening: 299.324_964_6,
    },
];

fn unknown() -> ObjectProperties {
    ObjectProperties::new("unknown")
}

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

pub fn prime_meridian(parameters: &Parameters, step: usize) -> Result<PrimeMeridian, ParseError> {
    let text = parameters.get(step, "pm");
    if text.is_empty() {
        return Ok(PrimeMeridian::greenwich());
    }
    let with_name = |name: &str, degrees| {
        let longitude = Measure::new(degrees, UnitOfMeasure::DEGREE);
        PrimeMeridian::new(ObjectProperties::new(name), longitude)
    };
    if let Some(degrees) = angle(text) {
        return Ok(with_name("unknown", degrees));
    }
    if text == "paris" {
        return Ok(PrimeMeridian::paris());
    }
    let (id, definition) = PRIME_MERIDIANS
        .iter()
        .find(|(id, _)| *id == text)
        .ok_or_else(|| invalid("pm"))?;
    let (radians, _) = parse_angle(definition).ok_or_else(|| invalid("pm"))?;
    let mut name = (*id).to_owned();
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    Ok(with_name(&name, to_degrees(radians)))
}

/// What names a datum, besides its ellipsoid.
#[derive(Clone)]
struct DatumName<'a> {
    title: &'a str,
    /// Tells that a transformation to WGS 84 is given, so that two such datums
    /// are not equal.
    suffix: String,
    /// The EPSG code, or 0. Upstream keeps the code of a known datum even if
    /// numbers replace its ellipsoid.
    code: u32,
    meridian: PrimeMeridian,
}

impl DatumName<'_> {
    fn based_on(&self, ellipsoid: &str) -> ObjectProperties {
        let suffix = &self.suffix;
        let name = if !self.title.is_empty() {
            self.title.to_owned()
        } else if ellipsoid == "unknown" {
            format!("unknown{suffix}")
        } else {
            format!("Unknown based on {ellipsoid} ellipsoid{suffix}")
        };
        match self.code {
            0 => ObjectProperties::new(name),
            code => ObjectProperties::epsg(&name, code),
        }
    }

    /// A datum with the ellipsoid of `+ellps`.
    fn with_known(self, name: &str, ellipsoid: EllipsoidDefinition) -> GeodeticDatum {
        GeodeticDatum::new(self.based_on(name), ellipsoid, self.meridian)
    }

    /// A datum with an ellipsoid from numbers.
    fn with(self, ellipsoid: EllipsoidDefinition) -> GeodeticDatum {
        let properties = self.based_on(ellipsoid.properties().name());
        let is_default = self.meridian == PrimeMeridian::greenwich();
        let meridian = if is_default && ellipsoid.celestial_body() != EARTH {
            PrimeMeridian::reference_meridian()
        } else {
            self.meridian
        };
        GeodeticDatum::new(properties, ellipsoid, meridian)
    }

    /// A known datum. With another meridian, only its ellipsoid remains.
    fn with_meridian_of(self, datum: GeodeticDatum) -> GeodeticDatum {
        let greenwich = PrimeMeridian::greenwich();
        if self
            .meridian
            .is_equivalent_to(&greenwich, Criterion::Strict)
        {
            return datum;
        }
        let ellipsoid = datum.ellipsoid().clone();
        let properties = ObjectProperties::new(format!(
            "Unknown based on {} ellipsoid{}",
            ellipsoid.properties().name(),
            self.suffix
        ));
        GeodeticDatum::new(properties, ellipsoid, self.meridian)
    }

    /// The datum of `+datum`.
    fn with_datum(self, key: &str) -> Option<GeodeticDatum> {
        Some(match key {
            "WGS84" => self.with_meridian_of(GeodeticDatum::epsg_6326()),
            "NAD83" => self.with_meridian_of(GeodeticDatum::epsg_6269()),
            "NAD27" => self.with_meridian_of(GeodeticDatum::epsg_6267()),
            _ => {
                let known = KNOWN_DATUMS.iter().find(|datum| datum.key == key)?;
                let ellipsoid = EllipsoidDefinition::flattened(
                    ObjectProperties::epsg(known.ellipsoid, known.ellipsoid_code),
                    metres(known.semi_major_axis),
                    known.inverse_flattening,
                    EARTH,
                );
                let properties = ObjectProperties::epsg(known.name, known.code);
                GeodeticDatum::new(properties, ellipsoid, self.meridian)
            }
        })
    }

    /// The datum of `+ellps`.
    fn with_ellipsoid(self, key: &str) -> Option<GeodeticDatum> {
        Some(match key {
            "WGS84" => self.with_known("WGS 84", EllipsoidDefinition::wgs84()),
            "GRS80" => self.with_known("GRS 1980", EllipsoidDefinition::grs1980()),
            _ => {
                let (_, a, shape, name) = ELLIPSOIDS.iter().find(|(id, ..)| *id == key)?;
                let properties = ObjectProperties::new(*name);
                let ellipsoid = match shape {
                    ProjShape::SemiMinorAxis(b) => {
                        EllipsoidDefinition::two_axis(properties, metres(*a), metres(*b), EARTH)
                    }
                    ProjShape::InverseFlattening(rf) => {
                        EllipsoidDefinition::flattened(properties, metres(*a), *rf, EARTH)
                    }
                };
                self.with_known(name, ellipsoid)
            }
        })
    }
}

/// The datum of a step.
///
/// `+R` wins over everything. Other numbers replace those of `+datum` or
/// `+ellps`, and the datum then loses its name.
pub fn datum(
    parameters: &Parameters,
    step: usize,
    title: &str,
) -> Result<GeodeticDatum, ParseError> {
    const SHAPES: [&str; 5] = ["b", "rf", "f", "e", "es"];
    let get = |key| parameters.get(step, key);
    let mut ellipsoid_key = get("ellps");
    let datum_key = get("datum");
    let radius = get("R");
    let semi_major_axis = get("a");
    let shapes = SHAPES.map(get);
    let has_numbers = [radius, semi_major_axis]
        .iter()
        .chain(&shapes)
        .any(|text| !text.is_empty());
    if !has_numbers
        && ellipsoid_key.is_empty()
        && datum_key.is_empty()
        && matches!(parameters.name(step), "krovak" | "mod_krovak")
    {
        ellipsoid_key = "bessel";
    }

    let meridian = prime_meridian(parameters, step)?;
    let (nadgrids, towgs84) = (get("nadgrids"), get("towgs84"));
    let mut name = DatumName {
        title,
        suffix: if !nadgrids.is_empty() {
            format!(" using nadgrids={nadgrids}")
        } else if !towgs84.is_empty() {
            format!(" using towgs84={towgs84}")
        } else {
            String::new()
        },
        code: 0,
        meridian,
    };

    let sphere = |radius| {
        let body = guess_celestial_body(radius, "", None);
        EllipsoidDefinition::sphere(unknown(), metres(radius), body)
    };
    if !radius.is_empty() {
        return Ok(name.with(sphere(number(radius, "R")?)));
    }

    if !has_numbers && datum_key.is_empty() && ellipsoid_key.is_empty() {
        return Ok(name.with_meridian_of(GeodeticDatum::epsg_6326()));
    }

    // Values below 0 are not known.
    let (mut a, mut b, mut rf) = (-1.0, -1.0, -1.0);
    if !datum_key.is_empty() || !ellipsoid_key.is_empty() {
        let is_datum = !datum_key.is_empty();
        let (known, key) = if is_datum {
            (name.clone().with_datum(datum_key), "datum")
        } else {
            (name.clone().with_ellipsoid(ellipsoid_key), "ellps")
        };
        let known = known.ok_or_else(|| invalid(key))?;
        if !has_numbers {
            return Ok(known);
        }
        if is_datum && let Some(datum) = KNOWN_DATUMS.iter().find(|datum| datum.key == datum_key) {
            name.code = datum.code;
        }
        let ellipsoid = known.ellipsoid();
        a = ellipsoid.semi_major_axis().si_value();
        match ellipsoid.semi_minor_axis() {
            Some(minor) if !is_datum => b = minor.si_value(),
            _ => rf = ellipsoid.computed_inverse_flattening(),
        }
    }
    if !semi_major_axis.is_empty() {
        a = number(semi_major_axis, "a")?;
    }
    if a < 0.0 {
        // A shape without a size means nothing.
        return Err(invalid("a"));
    }

    let body = guess_celestial_body(a, "", None);
    let flattened =
        |rf, body| EllipsoidDefinition::flattened(unknown(), metres(a), rf, body).identify();
    let inverse = |f: f64| if f == 0.0 { 0.0 } else { 1.0 / f };
    let [b_text, rf_text, f_text, e_text, es_text] = shapes;
    let ellipsoid = if b > 0.0 || !b_text.is_empty() {
        if !b_text.is_empty() {
            b = number(b_text, "b")?;
        }
        EllipsoidDefinition::two_axis(unknown(), metres(a), metres(b), body).identify()
    } else if rf >= 0.0 || !rf_text.is_empty() {
        if !rf_text.is_empty() {
            rf = number(rf_text, "rf")?;
        }
        flattened(rf, body)
    } else if !f_text.is_empty() {
        flattened(inverse(number(f_text, "f")?), body)
    } else if !e_text.is_empty() {
        let angular_eccentricity = float_math::asin(number(e_text, "e")?);
        flattened(inverse(1.0 - float_math::cos(angular_eccentricity)), body)
    } else if !es_text.is_empty() {
        flattened(inverse(1.0 - (1.0 - number(es_text, "es")?).sqrt()), body)
    } else {
        sphere(a)
    };
    Ok(name.with(ellipsoid))
}
