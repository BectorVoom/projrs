// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/datum.cpp

//! Reads ellipsoids, prime meridians, and datums.

use super::property::Details;
use super::{Read, State, checked, child_text, error, extension, number, required};
use crate::ParseErrorKind;
use crate::datum::{
    Datum, DatumEnsemble, EARTH, EllipsoidDefinition, EngineeringDatum, GeodeticDatum,
    ParametricDatum, PrimeMeridian, TemporalDatum, VerticalDatum, guess_celestial_body,
};
use crate::metadata::{Identifier, PositionalAccuracy};
use crate::object::{DateTime, ObjectProperties};
use crate::unit::{Measure, UnitKind, UnitOfMeasure};
use crate::wkt::WktNode;

/// Prime meridians that many definitions give in degrees, minutes, and seconds.
const SEXAGESIMAL_MERIDIANS: [(&str, i32, i32, f64); 13] = [
    ("Lisbon", -9, 7, 54.862),
    ("Bogota", -74, 4, 51.3),
    ("Madrid", -3, 41, 14.55),
    ("Rome", 12, 27, 8.4),
    ("Bern", 7, 26, 22.5),
    ("Jakarta", 106, 48, 27.79),
    ("Ferro", -17, 40, 0.0),
    ("Brussels", 4, 22, 4.71),
    ("Stockholm", 18, 3, 29.8),
    ("Athens", 23, 42, 58.815),
    ("Oslo", 10, 43, 22.5),
    ("Paris RGS", 2, 20, 13.95),
    ("Paris_RGS", 2, 20, 13.95),
];

/// A moment, and the name of the model for the motion since then.
type Motion = (Measure, Option<String>);

fn motion(node: &WktNode) -> Read<Motion> {
    let epoch = required(node, &["FRAMEEPOCH"])?;
    let year = epoch
        .children()
        .first()
        .ok_or_else(|| error(epoch, ParseErrorKind::NotEnoughChildren))?;
    let model = node
        .child_of(&["MODEL", "VELOCITYGRID"])
        .and_then(super::only_child)
        .map(|model| model.text().to_owned());
    Ok((Measure::new(number(year)?, UnitOfMeasure::YEAR), model))
}

impl State {
    fn anchor_epoch(&mut self, node: &WktNode) -> Read<Option<Measure>> {
        let Some(epoch) = node.child("ANCHOREPOCH") else {
            return Ok(None);
        };
        let [year] = epoch.children() else {
            self.warn(epoch, ParseErrorKind::WrongChildCount)?;
            return Ok(None);
        };
        Ok(Some(Measure::new(number(year)?, UnitOfMeasure::YEAR)))
    }

    pub(super) fn ellipsoid(&mut self, node: &WktNode) -> Read<EllipsoidDefinition> {
        let [_, axis, flattening, ..] = node.children() else {
            return Err(error(node, ParseErrorKind::NotEnoughChildren));
        };
        let mut unit = self.child_unit(node, UnitKind::Linear)?;
        if unit == UnitOfMeasure::NONE {
            unit = UnitOfMeasure::METRE;
        }
        let axis = Measure::new(number(axis)?, unit);
        let inverse_flattening = if flattening.value() == "\"inf\"" {
            self.warn(flattening, ParseErrorKind::InvalidNumber)?;
            0.0
        } else {
            number(flattening)?
        };
        let properties = self.properties(node)?;
        let body = guess_celestial_body(axis.si_value(), properties.name(), None);
        Ok(EllipsoidDefinition::flattened(
            properties,
            axis,
            inverse_flattening,
            body,
        ))
    }

    pub(super) fn prime_meridian(
        &mut self,
        node: &WktNode,
        default_unit: &UnitOfMeasure,
    ) -> Read<PrimeMeridian> {
        const TOLERANCE: f64 = 1e-8;
        let [name, longitude, ..] = node.children() else {
            return Err(error(node, ParseErrorKind::NotEnoughChildren));
        };
        let name = name.text();
        let mut unit = self.child_unit(node, UnitKind::Angular)?;
        if unit == UnitOfMeasure::NONE {
            unit = default_unit.clone();
        }
        if unit == UnitOfMeasure::NONE {
            unit = UnitOfMeasure::DEGREE;
        }
        let mut longitude = number(longitude)?;
        if name == "Paris"
            && (longitude - 2.337_229_17).abs() < TOLERANCE
            && unit.is_equivalent_to(&UnitOfMeasure::GRAD)
        {
            // Some definitions give degrees but say that they are grads.
            longitude = 2.596_921_3;
        } else if let Some((_, degrees, minutes, seconds)) = SEXAGESIMAL_MERIDIANS
            .iter()
            .find(|meridian| meridian.0 == name)
        {
            let sign = if *degrees >= 0 { 1.0 } else { -1.0 };
            let whole = f64::from(degrees.abs());
            let minutes = f64::from(*minutes);
            let packed = sign * (whole + minutes / 100.0 + seconds / 10000.0);
            let decimal = sign * (whole + minutes / 60.0 + seconds / 3600.0);
            if [packed, decimal]
                .iter()
                .any(|known| (longitude - known).abs() < TOLERANCE)
            {
                longitude = decimal;
                unit = UnitOfMeasure::DEGREE;
            }
        }
        Ok(PrimeMeridian::new(
            self.properties(node)?,
            Measure::new(longitude, unit),
        ))
    }

    /// Reads a geodetic datum. Without a prime meridian, it is Greenwich on
    /// Earth, and the reference meridian elsewhere.
    pub(super) fn geodetic_datum(
        &mut self,
        node: &WktNode,
        prime_meridian: Option<&PrimeMeridian>,
        dynamic: Option<&WktNode>,
    ) -> Read<GeodeticDatum> {
        let ellipsoid = required(node, &["ELLIPSOID", "SPHEROID"])?;
        let Details {
            properties,
            domains,
            ..
        } = self.details(node)?;
        let name = node.children().first().map_or("", WktNode::text);
        let properties = self.geodetic_datum_properties(name, properties);
        let ellipsoid = self.ellipsoid(ellipsoid)?;
        let meridian = prime_meridian.cloned().unwrap_or_else(|| {
            if ellipsoid.celestial_body() == EARTH {
                PrimeMeridian::greenwich()
            } else {
                PrimeMeridian::reference_meridian()
            }
        });
        if let Some(parameters) = node.child("TOWGS84") {
            self.towgs84 = Some(towgs84(parameters)?);
        }
        if let Some(grids) = extension(node, "PROJ4_GRIDS") {
            self.horizontal_grids = Some(grids.to_owned());
        }
        let mut datum = GeodeticDatum::new(properties, ellipsoid, meridian);
        if let Some(anchor) = child_text(node, "ANCHOR") {
            datum = datum.with_anchor(anchor);
        }
        if let Some(dynamic) = dynamic {
            let (epoch, model) = motion(dynamic)?;
            datum = datum.with_frame_reference_epoch(epoch, model);
        } else if let Some(epoch) = self.anchor_epoch(node)? {
            datum = datum.with_anchor_epoch(epoch);
        }
        Ok(Details::add_domains(
            domains,
            datum,
            GeodeticDatum::with_domain,
        ))
    }

    /// Replaces the names that WKT 1 and Esri use.
    fn geodetic_datum_properties(
        &mut self,
        name: &str,
        properties: ObjectProperties,
    ) -> ObjectProperties {
        const WGS_84: &str = "World Geodetic System 1984";
        const ETRS89: &str = "European Terrestrial Reference System 1989";
        let known = match name {
            "WGS_1984" | "World Geodetic System 1984 ensemble" => Some(WGS_84),
            "European Terrestrial Reference System 1989 ensemble" => Some(ETRS89),
            "Greenland Reference 1996 ensemble" => Some("Greenland 1996"),
            _ => None,
        };
        if let Some(name) = known {
            return properties.with_name(name);
        }
        if !name.starts_with("D_") && !self.is_esri {
            return properties;
        }
        self.is_esri = true;
        let epsg = |name: &str, code: u32| {
            properties
                .clone()
                .with_name(name)
                .replace_id(Identifier::new(Identifier::EPSG, code))
        };
        match name {
            "D_WGS_1984" => epsg(WGS_84, 6326),
            "D_ETRS_1989" => epsg(ETRS89, 6258),
            "D_unknown" => properties.with_name("unknown"),
            "D_Unknown_based_on_WGS_84_ellipsoid" => {
                properties.with_name("Unknown based on WGS 84 ellipsoid")
            }
            _ => properties.with_name(name),
        }
    }

    /// Reads a datum ensemble. Its members are geodetic or vertical datums.
    pub(super) fn ensemble(
        &mut self,
        node: &WktNode,
        prime_meridian: Option<&PrimeMeridian>,
        is_geodetic: bool,
    ) -> Read<DatumEnsemble> {
        let ellipsoid = if is_geodetic {
            Some(self.ellipsoid(required(node, &["ELLIPSOID", "SPHEROID"])?)?)
        } else {
            None
        };
        let Details {
            properties,
            domains,
            ..
        } = self.details(node)?;
        let mut members = Vec::new();
        for member in node.children_named("MEMBER") {
            if member.children().is_empty() {
                return Err(error(member, ParseErrorKind::NotEnoughChildren));
            }
            let properties = self.properties(member)?;
            members.push(match &ellipsoid {
                Some(ellipsoid) => Datum::Geodetic(GeodeticDatum::new(
                    properties,
                    ellipsoid.clone(),
                    prime_meridian
                        .cloned()
                        .unwrap_or_else(PrimeMeridian::greenwich),
                )),
                None => Datum::Vertical(VerticalDatum::new(properties)),
            });
        }
        if members.is_empty() {
            return Err(error(node, ParseErrorKind::EmptyEnsemble));
        }
        let accuracy = required(node, &["ENSEMBLEACCURACY"])?;
        let accuracy = accuracy
            .children()
            .first()
            .ok_or_else(|| error(accuracy, ParseErrorKind::NotEnoughChildren))?;
        let accuracy = PositionalAccuracy::new(accuracy.value());
        let ensemble = checked(node, DatumEnsemble::new(properties, members, accuracy))?;
        Ok(Details::add_domains(
            domains,
            ensemble,
            DatumEnsemble::with_domain,
        ))
    }

    pub(super) fn vertical_datum(
        &mut self,
        node: &WktNode,
        dynamic: Option<&WktNode>,
    ) -> Read<VerticalDatum> {
        if node.children().is_empty() {
            self.warn(node, ParseErrorKind::NotEnoughChildren)?;
        }
        let details = self.details(node)?;
        let mut datum = VerticalDatum::new(details.properties);
        if let Some(anchor) = child_text(node, "ANCHOR") {
            datum = datum.with_anchor(anchor);
        }
        if let Some(dynamic) = dynamic {
            let (epoch, model) = motion(dynamic)?;
            datum = datum.with_frame_reference_epoch(epoch, model);
        } else {
            if let Some(epoch) = self.anchor_epoch(node)? {
                datum = datum.with_anchor_epoch(epoch);
            }
            if node.is_one_of(&["VERT_DATUM"])
                && let Some(wkt1_type) = node.children().get(1)
            {
                datum = datum.with_wkt1_type(wkt1_type.value());
            }
        }
        Ok(Details::add_domains(
            details.domains,
            datum,
            VerticalDatum::with_domain,
        ))
    }

    pub(super) fn temporal_datum(&mut self, node: &WktNode) -> Read<TemporalDatum> {
        let details = self.details(node)?;
        let calendar = child_text(node, "CALENDAR").unwrap_or(TemporalDatum::PROLEPTIC_GREGORIAN);
        let origin = child_text(node, "TIMEORIGIN").unwrap_or_default();
        Ok(Details::add_domains(
            details.domains,
            TemporalDatum::new(details.properties, DateTime::new(origin), calendar),
            TemporalDatum::with_domain,
        ))
    }

    pub(super) fn engineering_datum(&mut self, node: &WktNode) -> Read<EngineeringDatum> {
        let details = self.details(node)?;
        let mut datum = EngineeringDatum::new(details.properties);
        if let Some(anchor) = child_text(node, "ANCHOR") {
            datum = datum.with_anchor(anchor);
        }
        Ok(Details::add_domains(
            details.domains,
            datum,
            EngineeringDatum::with_domain,
        ))
    }

    pub(super) fn parametric_datum(&mut self, node: &WktNode) -> Read<ParametricDatum> {
        let details = self.details(node)?;
        let mut datum = ParametricDatum::new(details.properties);
        if let Some(anchor) = child_text(node, "ANCHOR") {
            datum = datum.with_anchor(anchor);
        }
        Ok(Details::add_domains(
            details.domains,
            datum,
            ParametricDatum::with_domain,
        ))
    }
}

fn towgs84(node: &WktNode) -> Read<[f64; 7]> {
    let count = node.children().len();
    if count != 3 && count != 7 {
        return Err(error(node, ParseErrorKind::WrongChildCount));
    }
    let mut parameters = [0.0; 7];
    for (parameter, child) in parameters.iter_mut().zip(node.children()) {
        *parameter = number(child)?;
    }
    Ok(parameters)
}
