// Upstream: PROJ/src/iso19111/datum.cpp
// Upstream: PROJ/src/iso19111/coordinatesystem.cpp

//! Writes ellipsoids, datums, and axes.

use super::{WktExport, WktWriter, Written, esri_name};
use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem};
use crate::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, EngineeringDatum, GeodeticDatum, ParametricDatum,
    PrimeMeridian, TemporalDatum, VerticalDatum,
};
use crate::error::ExportProblem;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};
use crate::wkt::WktAxisRule;
use crate::{CoreError, number_format};

/// The type that WKT 1 gives to a vertical datum for ellipsoidal heights.
pub(super) const ELLIPSOIDAL_HEIGHT_TYPE: &str = "2002";

const GREENWICH: &str = "Greenwich";

fn name_or_unnamed(name: &str) -> &str {
    if name.is_empty() { "unnamed" } else { name }
}

impl WktWriter<'_> {
    fn year(&mut self, keyword: &str, epoch: &Measure) -> Written {
        self.number_node(keyword, epoch.convert_to(&UnitOfMeasure::YEAR))
    }

    fn motion(&mut self, epoch: Option<&Measure>, model: Option<&str>) -> Written {
        let Some(epoch) = epoch.filter(|_| self.is_2019()) else {
            return Ok(());
        };
        self.node("DYNAMIC", false, |w| {
            w.year("FRAMEEPOCH", epoch)?;
            match model {
                Some(model) if !model.is_empty() => w.text_node("MODEL", model),
                _ => Ok(()),
            }
        })
    }

    fn anchor(&mut self, anchor: Option<&str>, epoch: Option<&Measure>) -> Written {
        if let Some(anchor) = anchor {
            self.text_node("ANCHOR", anchor)?;
        }
        match epoch.filter(|_| self.is_2019()) {
            Some(epoch) => self.number_node(
                "ANCHOREPOCH",
                number_format::round_epoch(epoch.convert_to(&UnitOfMeasure::YEAR)),
            ),
            None => Ok(()),
        }
    }

    fn axis(&mut self, axis: &Axis, order: usize, omits_abbreviation: bool) -> Written {
        let properties = axis.properties();
        let has_id = !properties.identifiers().is_empty();
        self.node("AXIS", has_id, |w| {
            let is_wkt2 = w.is_wkt2();
            if is_wkt2 {
                w.quoted(&wkt2_axis_name(axis, order, omits_abbreviation));
                w.raw(axis.direction().name());
            } else {
                w.quoted(match properties.name() {
                    "Geodetic latitude" => "Latitude",
                    "Geodetic longitude" => "Longitude",
                    name => name,
                });
                w.raw(wkt1_direction(axis.direction()));
            }
            if let Some(meridian) = axis.meridian().filter(|_| is_wkt2) {
                w.node("MERIDIAN", false, |w| {
                    w.number(meridian.value());
                    w.unit(meridian.unit(), Some("ANGLEUNIT"))
                })?;
            }
            if is_wkt2 && !w.is_simplified() && order > 0 {
                w.node("ORDER", false, |w| {
                    w.raw(&order.to_string());
                    Ok(())
                })?;
            }
            if w.writes_unit && axis.unit().kind() != UnitKind::None {
                w.unit(axis.unit(), None)?;
            }
            if w.is_2019() {
                if let Some(minimum) = axis.minimum() {
                    w.number_node("AXISMINVALUE", minimum)?;
                }
                if let Some(maximum) = axis.maximum() {
                    w.number_node("AXISMAXVALUE", maximum)?;
                }
                if let (Some(_), Some(_), Some(meaning)) =
                    (axis.minimum(), axis.maximum(), axis.range_meaning())
                {
                    w.node("RANGEMEANING", false, |w| {
                        w.raw(meaning.name());
                        Ok(())
                    })?;
                }
            }
            w.ids_if_needed(properties)
        })
    }

    pub(super) fn coordinate_system(&mut self, system: &CoordinateSystem) -> Written {
        if self.axis_rule != WktAxisRule::Always {
            return Ok(());
        }
        let is_wkt2 = self.is_wkt2();
        let axes = system.axes();
        let omits_abbreviation = matches!(axes, [a, b, c]
            if a.properties().name() == "Latitude"
                && b.properties().name() == "Longitude"
                && c.properties().name() == "Ellipsoidal height");
        // Units are compared by name, as in upstream.
        let common_unit = axes
            .first()
            .map(Axis::unit)
            .filter(|unit| axes.iter().all(|axis| axis.unit().name() == unit.name()))
            .filter(|_| is_wkt2 && self.is_simplified());
        let contents = |w: &mut Self| {
            let old = std::mem::replace(&mut w.writes_unit, is_wkt2 && common_unit.is_none());
            for (index, axis) in axes.iter().enumerate() {
                let order = if is_wkt2 && axes.len() > 1 {
                    index + 1
                } else {
                    0
                };
                w.axis(axis, order, omits_abbreviation)?;
            }
            if let Some(unit) = common_unit {
                w.unit(unit, None)?;
            }
            w.writes_unit = old;
            Ok(())
        };
        if !is_wkt2 {
            return contents(self);
        }
        let has_id = !system.properties().identifiers().is_empty();
        self.node("CS", has_id, |w| {
            let kind = system.kind();
            w.raw(if w.is_2019() {
                kind.name()
            } else {
                kind.wkt2_2015_name()
            });
            w.raw(&axes.len().to_string());
            Ok(())
        })?;
        self.node("", false, contents)
    }

    /// Writes a datum that stands for an ensemble, or the ensemble itself.
    pub(super) fn ensemble(&mut self, ensemble: &DatumEnsemble) -> Written {
        if !self.is_2019() {
            return ensemble.as_datum().write_wkt(self);
        }
        self.node("ENSEMBLE", false, |w| {
            w.quoted(name_or_unnamed(ensemble.properties().name()));
            for member in ensemble.members() {
                let properties = member.properties();
                w.node("MEMBER", !properties.identifiers().is_empty(), |w| {
                    w.quoted(name_or_unnamed(properties.name()));
                    w.ids_if_needed(properties)
                })?;
            }
            if let Some(Datum::Geodetic(first)) = ensemble.members().first() {
                first.ellipsoid().write_wkt(w)?;
            }
            w.node("ENSEMBLEACCURACY", false, |w| {
                w.raw(ensemble.positional_accuracy().value());
                Ok(())
            })?;
            w.ids_if_needed(ensemble.properties())
        })
    }
}

fn wkt2_axis_name(axis: &Axis, order: usize, omits_abbreviation: bool) -> String {
    let name = axis.properties().name();
    let abbreviation = axis.abbreviation();
    let is_short = match axis.direction() {
        AxisDirection::GeocentricX | AxisDirection::GeocentricY | AxisDirection::GeocentricZ => {
            !abbreviation.is_empty()
        }
        _ => matches!(
            (order, name, abbreviation),
            (1, "Easting", "E") | (2, "Northing", "N")
        ),
    };
    if is_short {
        return format!("({abbreviation})");
    }
    let mut text = name.to_owned();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_lowercase();
    }
    if !omits_abbreviation && !matches!(name, "Latitude" | "Longitude") && !abbreviation.is_empty()
    {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&format!("({abbreviation})"));
    }
    text
}

const fn wkt1_direction(direction: AxisDirection) -> &'static str {
    match direction {
        AxisDirection::North | AxisDirection::GeocentricZ => "NORTH",
        AxisDirection::South => "SOUTH",
        AxisDirection::East => "EAST",
        AxisDirection::West => "WEST",
        AxisDirection::Up => "UP",
        AxisDirection::Down => "DOWN",
        _ => "OTHER",
    }
}

impl WktExport for CoordinateSystem {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        writer.coordinate_system(self)
    }
}

impl WktExport for Axis {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        writer.axis(self, 0, false)
    }
}

impl WktExport for PrimeMeridian {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let properties = self.properties();
        let name = match properties.name() {
            "" => GREENWICH,
            name => name,
        };
        if w.is_simplified() && name == GREENWICH {
            return Ok(());
        }
        w.node("PRIMEM", !properties.identifiers().is_empty(), |w| {
            let longitude = self.longitude();
            if w.is_esri() {
                w.quoted(&esri_name(name));
            } else {
                w.quoted(name);
            }
            if w.is_wkt2() {
                w.number(longitude.value());
                let unit = longitude.unit();
                if !w.is_simplified() || unit.name() != w.angular_unit.name() {
                    w.unit(unit, Some("ANGLEUNIT"))?;
                }
            } else {
                w.number(longitude.convert_to(&UnitOfMeasure::DEGREE));
            }
            w.ids_if_needed(properties)
        })
    }
}

impl WktExport for EllipsoidDefinition {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let is_wkt2 = w.is_wkt2();
        let keyword = if is_wkt2 { "ELLIPSOID" } else { "SPHEROID" };
        let properties = self.properties();
        w.node(keyword, !properties.identifiers().is_empty(), |w| {
            match properties.name() {
                "WGS 84" if w.is_esri() => w.quoted("WGS_1984"),
                name if w.is_esri() && !name.is_empty() => w.quoted(&esri_name(name)),
                name => w.quoted(name_or_unnamed(name)),
            }
            let axis = self.semi_major_axis();
            w.number(if is_wkt2 {
                axis.value()
            } else {
                axis.si_value()
            });
            w.number(self.computed_inverse_flattening());
            let is_metre = axis.unit().name() == UnitOfMeasure::METRE.name();
            if is_wkt2 && !(w.is_simplified() && is_metre) {
                w.unit(axis.unit(), Some("LENGTHUNIT"))?;
            }
            w.ids_if_needed(properties)
        })
    }
}

impl WktExport for GeodeticDatum {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        w.motion(self.frame_reference_epoch(), self.deformation_model_name())?;
        let properties = self.properties();
        w.node("DATUM", !properties.identifiers().is_empty(), |w| {
            let name = name_or_unnamed(properties.name());
            if w.is_wkt2() {
                w.quoted(name);
            } else if w.is_esri() {
                w.quoted(&esri_datum_name(name));
            } else {
                w.quoted(&gdal_datum_name(self, name));
            }
            self.ellipsoid().write_wkt(w)?;
            if w.is_wkt2() {
                w.anchor(self.anchor(), self.anchor_epoch())?;
            } else {
                if w.towgs84.len() == 7 {
                    let parameters = w.towgs84.clone();
                    w.node("TOWGS84", false, |w| {
                        for parameter in parameters {
                            w.number_with(parameter, 12);
                        }
                        Ok(())
                    })?;
                }
                if !w.horizontal_grids.is_empty() {
                    let grids = w.horizontal_grids.clone();
                    w.extension("PROJ4_GRIDS", &grids)?;
                }
            }
            w.ids_if_needed(properties)
        })?;
        if w.depth == 0 && w.groups == 0 && self.prime_meridian().properties().name() != GREENWICH {
            self.prime_meridian().write_wkt(w)?;
        }
        Ok(())
    }
}

fn esri_datum_name(name: &str) -> String {
    if name == "World Geodetic System 1984" {
        return "D_WGS_1984".to_owned();
    }
    let name = esri_name(name);
    if name.starts_with("D_") {
        name
    } else {
        format!("D_{name}")
    }
}

fn gdal_datum_name(datum: &GeodeticDatum, name: &str) -> String {
    let name = match datum.properties().identifiers() {
        [id] if id.code_space() == Some("EPSG") => esri_name(name),
        _ => name.to_owned(),
    };
    if name == "World_Geodetic_System_1984" {
        "WGS_1984".to_owned()
    } else {
        name
    }
}

impl WktExport for VerticalDatum {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        w.motion(self.frame_reference_epoch(), self.deformation_model_name())?;
        let properties = self.properties();
        let keyword = if w.is_wkt2() || w.is_esri() {
            "VDATUM"
        } else {
            "VERT_DATUM"
        };
        w.node(keyword, !properties.identifiers().is_empty(), |w| {
            match properties.name() {
                name if w.is_esri() && !name.is_empty() => w.quoted(&esri_name(name)),
                name => w.quoted(name_or_unnamed(name)),
            }
            if w.is_wkt2() {
                w.anchor(self.anchor(), self.anchor_epoch())?;
            } else if !w.is_esri() {
                w.raw(self.wkt1_type());
                if !w.vertical_grids.is_empty() {
                    let grids = w.vertical_grids.clone();
                    w.extension("PROJ4_GRIDS", &grids)?;
                }
            }
            w.ids_if_needed(properties)
        })
    }
}

impl WktExport for TemporalDatum {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        if !w.is_wkt2() {
            return Err(ExportProblem::NeedsWkt2.into());
        }
        let properties = self.properties();
        // Upstream does not write the identifiers of these datums.
        w.node("TDATUM", !properties.identifiers().is_empty(), |w| {
            w.quoted(properties.name());
            if w.is_2019() {
                w.text_node("CALENDAR", self.calendar())?;
            }
            if self.origin().as_str().is_empty() {
                return Ok(());
            }
            w.node("TIMEORIGIN", false, |w| {
                w.date(self.origin());
                Ok(())
            })
        })
    }
}

impl WktExport for EngineeringDatum {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let properties = self.properties();
        let keyword = if w.is_wkt2() { "EDATUM" } else { "LOCAL_DATUM" };
        w.node(keyword, !properties.identifiers().is_empty(), |w| {
            w.quoted(properties.name());
            if w.is_wkt2() {
                w.anchor(self.anchor(), None)
            } else {
                w.raw("32767");
                Ok(())
            }
        })
    }
}

impl WktExport for ParametricDatum {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        if !w.is_wkt2() {
            return Err(ExportProblem::NeedsWkt2.into());
        }
        let properties = self.properties();
        w.node("PDATUM", !properties.identifiers().is_empty(), |w| {
            w.quoted(properties.name());
            w.anchor(self.anchor(), None)
        })
    }
}

impl WktExport for Datum {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        match self {
            Self::Geodetic(datum) => datum.write_wkt(w),
            Self::Vertical(datum) => datum.write_wkt(w),
            Self::Engineering(datum) => datum.write_wkt(w),
            Self::Temporal(datum) => datum.write_wkt(w),
            Self::Parametric(datum) => datum.write_wkt(w),
        }
    }
}

impl WktExport for DatumEnsemble {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        w.ensemble(self)
    }
}
