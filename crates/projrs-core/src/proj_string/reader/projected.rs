// Upstream: PROJ/src/iso19111/io.cpp

//! Projected CRSs of a PROJ string.

use crate::conversion::{
    Conversion, MethodMapping, OperationMethod, OperationParameter, OperationParameterValue,
    ParameterMapping, ParameterValue, codes,
};
use crate::coordinate_system::CoordinateSystemKind;
use crate::crs::{Crs, GeodeticCrs, ProjectedCrs};
use crate::float_math;
use crate::number_format::leading_integer;
use crate::object::{Criterion, ObjectProperties};
use crate::parse_error::{ParseError, ParseErrorKind};
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

use super::axes::{Pole, ellipsoidal_system, horizontal_axes, system, topocentric_axes};
use super::datum::prime_meridian;
use super::geodetic::{named, object_error};
use super::parameters::{Parameters, angle, angle_or_zero, error, invalid, number, number_or_zero};
use super::units::projected_unit;

/// A projected step with the steps that change its result.
#[derive(Clone, Copy)]
pub struct Projection<'a> {
    pub parameters: &'a Parameters,
    pub step: usize,
    pub unit_convert: Option<usize>,
    pub axis_swap: Option<usize>,
}

/// What the parameters say about a projection.
struct Choice {
    /// `None` if the method has no name in WKT.
    mapping: Option<&'static MethodMapping>,
    pole: Pole,
    /// The name, if this is the Web Mercator of EPSG.
    web_mercator: Option<String>,
}

impl Choice {
    const fn method(mapping: Option<&'static MethodMapping>) -> Self {
        Self {
            mapping,
            pole: Pole::None,
            web_mercator: None,
        }
    }
}

impl<'a> Projection<'a> {
    fn name(&self) -> &'a str {
        self.parameters.name(self.step)
    }

    fn get(&self, key: &str) -> &'a str {
        self.parameters.get(self.step, key)
    }

    fn has(&self, key: &str) -> bool {
        self.parameters.has(self.step, key)
    }

    fn scale(&self) -> &'a str {
        self.parameters.scale(self.step)
    }

    /// Whether the string gives a scale other than 1.
    fn has_other_scale(&self) -> bool {
        let scale = self.scale();
        !scale.is_empty() && number_or_zero(scale) != 1.0
    }

    /// Whether a later `axisswap` step has an order.
    fn has_order(&self, order: &str) -> bool {
        self.axis_swap
            .is_some_and(|swap| swap > 0 && self.parameters.get(swap, "order") == order)
    }

    /// Builds the CRS on top of `base`.
    pub fn build(&self, base: GeodeticCrs) -> Result<Crs, ParseError> {
        let parameters = self.parameters;
        let meridian = prime_meridian(parameters, self.step)?;
        let (own, of_base) = (meridian.longitude(), base.prime_meridian().longitude());
        if !Criterion::Equivalent.are_equivalent(own, of_base) {
            return Err(invalid("pm"));
        }
        let choice = self.choose(&base)?;
        let unit = projected_unit(parameters, self.step, self.unit_convert)?;

        let conversion = match choice.mapping {
            _ if self.name() == "utm" => self.utm()?,
            Some(mapping) => self.mapped(mapping, &base, &unit)?,
            None => {
                let conversion = self.unnamed()?;
                if is_rotated_geographic(&conversion) && base.is_geographic() {
                    let system = ellipsoidal_system(
                        parameters,
                        self.step,
                        self.unit_convert,
                        self.axis_swap,
                        false,
                    )?;
                    let crs = GeodeticCrs::derived(named(""), base, conversion, system);
                    return Ok(crs.map_err(object_error)?.into());
                }
                conversion
            }
        };

        let mut axes = horizontal_axes(
            parameters,
            self.step,
            &unit,
            self.axis_swap,
            choice.pole,
            false,
        )?;
        axes.extend(base.coordinate_system().axes().get(2).cloned());
        if self.name() == "topocentric" {
            axes = topocentric_axes(&unit);
        }
        let system = system(CoordinateSystemKind::Cartesian, axes)?;
        let crs = match &choice.web_mercator {
            Some(name) => ProjectedCrs::new(
                ObjectProperties::new(name),
                GeodeticCrs::epsg_4326(),
                web_mercator_conversion()?,
                system,
            ),
            None => ProjectedCrs::new(named(&parameters.title), base, conversion, system),
        };
        // A PROJ string never gives the axes. Upstream marks the CRS as such.
        let crs = crs.map_err(object_error)?.with_implicit_axes(true);
        Ok(if parameters.has_unread(self.step) {
            crs.with_proj_extension(&parameters.text).into()
        } else {
            crs.into()
        })
    }

    /// The method from the name of the projection, before looking at rules that
    /// only some projections have.
    fn named_mapping(&self, base: &GeodeticCrs) -> Option<&'static MethodMapping> {
        let mappings: Vec<_> = MethodMapping::from_proj_name(self.name()).collect();
        if mappings.len() >= 2 {
            let has_extra = |extra: &str| match extra.split_once('=') {
                Some((key, value)) => self.get(key) == value,
                None => self.has(extra),
            };
            let exact = mappings
                .iter()
                .find(|mapping| mapping.proj_extra.is_some_and(has_extra));
            if exact.is_some() || mappings.iter().all(|mapping| mapping.proj_extra.is_some()) {
                return exact.copied();
            }
        }
        let is_sphere = base.ellipsoid().is_sphere();
        mappings.first().map(|mapping| mapping.for_shape(is_sphere))
    }

    fn choose(&self, base: &GeodeticCrs) -> Result<Choice, ParseError> {
        let from_code = |code| Choice::method(MethodMapping::from_code(code));
        let from_name = |name| Choice::method(MethodMapping::from_wkt2_name(name));
        let default = Choice::method(self.named_mapping(base));
        Ok(match self.name() {
            "tmerc"
                if self.axis_swap.is_none() && self.get("axis") == "wsu"
                    || self.has_order("-1,-2") =>
            {
                from_code(codes::METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED)
            }
            "etmerc" => from_code(codes::METHOD_TRANSVERSE_MERCATOR),
            "lcc" => from_code(self.conic_code()),
            "aeqd" if self.has("guam") => from_name("Guam Projection"),
            "geos" if self.get("sweep") == "x" => from_name("Geostationary Satellite (Sweep X)"),
            "geos" => from_name("Geostationary Satellite (Sweep Y)"),
            "omerc" => self.oblique_mercator(),
            "somerc" => {
                // The longitude is the one of the centre.
                self.has("lon_0");
                from_code(codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B)
            }
            "krovak" if self.has_krovak_axes() => from_code(codes::METHOD_KROVAK),
            "mod_krovak" if self.has_krovak_axes() => from_code(codes::METHOD_KROVAK_MODIFIED),
            "merc" => self.mercator(base)?,
            "stere" => self.stereographic()?,
            "laea" => Choice {
                pole: self.pole(),
                ..default
            },
            "ortho"
                if self.has_other_scale()
                    || self.has("alpha") && number_or_zero(self.get("alpha")) != 0.0 =>
            {
                from_name("Local Orthographic")
            }
            _ => default,
        })
    }

    /// The code for a conic projection with one or two standard parallels.
    fn conic_code(&self) -> i32 {
        let [origin, first, second] = ["lat_0", "lat_1", "lat_2"].map(|key| self.get(key));
        if second.is_empty() && !origin.is_empty() && !first.is_empty() {
            if angle_or_zero(origin) == angle_or_zero(first) {
                codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP
            } else {
                codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP_VARIANT_B
            }
        } else if self.has_other_scale() {
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP_MICHIGAN
        } else {
            codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP
        }
    }

    fn oblique_mercator(&self) -> Choice {
        Choice::method(if self.has("no_rot") {
            None
        } else if self.has("no_uoff") || self.has("no_off") {
            MethodMapping::from_code(codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A)
        } else if ["lat_1", "lon_1", "lat_2", "lon_2"]
            .iter()
            .all(|key| self.has(key))
        {
            MethodMapping::from_wkt2_name("Hotine Oblique Mercator Two Point Natural Origin")
        } else {
            MethodMapping::from_code(codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B)
        })
    }

    /// Whether the axes point south and west, as the original Krovak needs.
    fn has_krovak_axes(&self) -> bool {
        let is_czech = || self.has("czech");
        if self.axis_swap.is_none() {
            self.get("axis") == "swu" && !is_czech() || is_czech() && !self.has("axis")
        } else {
            self.has_order("-2,-1") && !is_czech()
        }
    }

    fn mercator(&self, base: &GeodeticCrs) -> Result<Choice, ParseError> {
        let is_sphere = base.ellipsoid().is_sphere();
        let code = if self.has("a")
            && self.has("b")
            && self.get("a") == self.get("b")
            && (!self.has("lat_ts") || angle_or_zero(self.get("lat_ts")) == 0.0)
            && number_or_zero(self.scale()) == 1.0
            && self.get("nadgrids") == "@null"
        {
            self.parameters.ignores_nadgrids.set(true);
            let is_epsg_3857 = number_or_zero(self.get("a")) == 6_378_137.0
                && ["lon_0", "lat_0", "x_0", "y_0"]
                    .iter()
                    .all(|key| angle_or_zero(self.get(key)) == 0.0);
            if is_epsg_3857 {
                let name = "WGS 84 / Pseudo-Mercator";
                return Ok(Choice {
                    web_mercator: Some(match self.get("units") {
                        "m" => name.to_owned(),
                        unit if self.has("units") => format!("{name} (unit {unit})"),
                        _ => name.to_owned(),
                    }),
                    ..Choice::method(MethodMapping::from_code(
                        codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR,
                    ))
                });
            }
            codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR
        } else if self.has("lat_ts") {
            // On an ellipsoid, the spherical formulas allow no other parallel.
            if self.has("R_C") && !is_sphere && angle_or_zero(self.get("lat_ts")) != 0.0 {
                return Err(invalid("lat_ts"));
            }
            codes::METHOD_MERCATOR_VARIANT_B
        } else if !self.has("R_C") {
            codes::METHOD_MERCATOR_VARIANT_A
        } else if !self.has_other_scale() {
            codes::METHOD_MERCATOR_SPHERICAL
        } else if is_sphere {
            codes::METHOD_MERCATOR_VARIANT_A
        } else {
            return Err(invalid("k_0"));
        };
        Ok(Choice::method(MethodMapping::from_code(code)))
    }

    /// The pole that `+lat_0` names, if any.
    fn pole(&self) -> Pole {
        let latitude = angle_or_zero(self.get("lat_0"));
        if (latitude.abs() - 90.0).abs() >= 1e-10 {
            Pole::None
        } else if latitude > 0.0 {
            Pole::North
        } else {
            Pole::South
        }
    }

    fn stereographic(&self) -> Result<Choice, ParseError> {
        let pole = self.pole();
        if pole == Pole::None {
            return Ok(Choice::method(MethodMapping::from_wkt2_name(
                "Stereographic",
            )));
        }
        let latitude = angle_or_zero(self.get("lat_0"));
        let (parallel, scale) = (self.get("lat_ts"), self.scale());
        let difference = (number_or_zero(scale) - 1.0).abs();
        if !parallel.is_empty()
            && (angle_or_zero(parallel) - latitude).abs() > 1e-10
            && !scale.is_empty()
            && difference > 1e-10
        {
            return Err(invalid("lat_ts"));
        }
        let code = if !parallel.is_empty() && (scale.is_empty() || difference < 1e-10) {
            codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B
        } else {
            codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A
        };
        Ok(Choice {
            pole,
            ..Choice::method(MethodMapping::from_code(code))
        })
    }

    fn utm(&self) -> Result<Conversion, ParseError> {
        let zone = leading_integer(self.get("zone")).unwrap_or(0);
        let zone = u32::try_from(zone).map_err(|_| invalid("zone"))?;
        let conversion = Conversion::utm(ObjectProperties::default(), zone, !self.has("south"))
            .map_err(object_error)?;
        if !self.has("approx") {
            return Ok(conversion);
        }
        Ok(Conversion::new(
            conversion.properties().clone(),
            conversion.method().clone().with_approx(true),
            conversion.values().to_vec(),
        ))
    }

    /// A conversion with the names of WKT.
    fn mapped(
        &self,
        mapping: &'static MethodMapping,
        base: &GeodeticCrs,
        unit: &UnitOfMeasure,
    ) -> Result<Conversion, ParseError> {
        let values = mapping
            .parameters
            .iter()
            .map(|parameter| {
                let value = self.value(parameter, base)?;
                let (value, unit) = match parameter.kind {
                    UnitKind::Angular => (value, UnitOfMeasure::DEGREE),
                    UnitKind::Linear => {
                        let metres = Measure::new(value, UnitOfMeasure::METRE);
                        (metres.convert_to(unit), unit.clone())
                    }
                    UnitKind::Scale => (value, UnitOfMeasure::SCALE_UNITY),
                    _ => (value, UnitOfMeasure::NONE),
                };
                let is_whole = (value - value.round()).abs() < 1e-8;
                Ok(Measure::new(
                    if is_whole { value.round() } else { value },
                    unit,
                ))
            })
            .collect::<Result<_, ParseError>>()?;
        let conversion =
            Conversion::from_mapping(named(""), mapping, values).map_err(object_error)?;
        if self.name() != "tmerc" || !self.has("approx") {
            return Ok(conversion);
        }
        Ok(Conversion::new(
            conversion.properties().clone(),
            conversion.method().clone().with_approx(true),
            conversion.values().to_vec(),
        ))
    }

    /// The value of one parameter in degrees or metres, or its default.
    fn value(&self, parameter: &ParameterMapping, base: &GeodeticCrs) -> Result<f64, ParseError> {
        let key = parameter.proj_name.unwrap_or_default();
        let text = match key {
            "" => "",
            "k" | "k_0" => self.scale(),
            _ => self.get(key),
        };
        if !text.is_empty() {
            return if parameter.kind == UnitKind::Angular {
                angle(text).ok_or_else(|| invalid(key))
            } else {
                number(text, key)
            };
        }
        Ok(match (self.name(), key) {
            ("omerc", "gamma") => angle_or_zero(self.get("alpha")),
            ("krovak" | "mod_krovak", _) => match parameter.epsg_code {
                codes::PARAMETER_LATITUDE_PROJECTION_CENTRE => 49.5,
                codes::PARAMETER_LONGITUDE_OF_ORIGIN => 24.833_333_333_333_332,
                codes::PARAMETER_COLATITUDE_CONE_AXIS => 30.288_139_752_777_78,
                codes::PARAMETER_LATITUDE_PSEUDO_STANDARD_PARALLEL => 78.5,
                codes::PARAMETER_SCALE_FACTOR_PSEUDO_STANDARD_PARALLEL => 0.9999,
                _ => 0.0,
            },
            ("cea", "lat_ts") => self.parallel_from_scale(base)?,
            ("peirce_q", "lat_0") => 90.0,
            _ if parameter.kind == UnitKind::Scale => 1.0,
            _ => 0.0,
        })
    }

    /// The standard parallel of `+proj=cea` with a scale at the equator.
    fn parallel_from_scale(&self, base: &GeodeticCrs) -> Result<f64, ParseError> {
        let text = self.scale();
        if text.is_empty() {
            return Ok(0.0);
        }
        let k = number(text, "k_0")?;
        if !(0.0..=1.0).contains(&k) {
            return Err(invalid("k_0"));
        }
        let es = base.ellipsoid().squared_eccentricity();
        if es < 0.0 || es == 1.0 {
            return Err(invalid("es"));
        }
        let parallel = float_math::acos(k * ((1.0 - es) / (1.0 - k * k * es)).sqrt());
        Ok(Measure::new(parallel, UnitOfMeasure::RADIAN).convert_to(&UnitOfMeasure::DEGREE))
    }

    /// A conversion that WKT has no name for. Its name contains the parameters
    /// that are not numbers.
    fn unnamed(&self) -> Result<Conversion, ParseError> {
        const NOT_OF_THE_METHOD: [&str; 17] = [
            "wktext",
            "no_defs",
            "datum",
            "ellps",
            "a",
            "b",
            "R",
            "f",
            "rf",
            "towgs84",
            "nadgrids",
            "geoidgrids",
            "units",
            "to_meter",
            "vunits",
            "vto_meter",
            "type",
        ];
        let mut name = format!("PROJ {}", self.name());
        let mut values = Vec::new();
        for (key, text) in self.parameters.entries(self.step) {
            if NOT_OF_THE_METHOD.contains(&key) {
                continue;
            }
            if text.is_empty() {
                name.push(' ');
                name.push_str(key);
                continue;
            }
            // `+gores` can be a number or a word.
            if key == "gores" || text.starts_with(|first: char| first.is_ascii_alphabetic()) {
                name.push_str(&format!(" {key}={text}"));
                continue;
            }
            let number = || number(text, "").map_err(|_| error(ParseErrorKind::InvalidNumber));
            let value = match key {
                "x_0" | "y_0" | "h" | "h_0" => Measure::new(number()?, UnitOfMeasure::METRE),
                "k" | "k_0" | "north_square" | "south_square" | "n" | "m" | "q" | "path"
                | "lsat" | "W" | "M" => Measure::new(number()?, UnitOfMeasure::SCALE_UNITY),
                _ => {
                    let angle = angle(text).ok_or_else(|| error(ParseErrorKind::InvalidNumber))?;
                    Measure::new(angle, UnitOfMeasure::DEGREE)
                }
            };
            values.push(OperationParameterValue {
                parameter: OperationParameter::new(ObjectProperties::new(key)),
                value: ParameterValue::Measure(value),
            });
        }
        let method = OperationMethod::new(ObjectProperties::new(name));
        Ok(Conversion::new(named(""), method, values))
    }
}

/// Whether a conversion only rotates longitudes and latitudes.
fn is_rotated_geographic(conversion: &Conversion) -> bool {
    let name = conversion.method().properties().name();
    name.strip_prefix("PROJ ob_tran o_proj=")
        .is_some_and(|rest| {
            ["longlat", "lonlat", "latlon"]
                .iter()
                .any(|name| rest.starts_with(name))
        })
}

fn web_mercator_conversion() -> Result<Conversion, ParseError> {
    let degrees = Measure::new(0.0, UnitOfMeasure::DEGREE);
    let metres = Measure::new(0.0, UnitOfMeasure::METRE);
    Conversion::from_method_code(
        named(""),
        codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR,
        vec![degrees.clone(), degrees, metres.clone(), metres],
    )
    .map_err(object_error)
}
