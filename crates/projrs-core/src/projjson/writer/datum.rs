// Upstream: PROJ/src/iso19111/datum.cpp
// Upstream: PROJ/src/iso19111/coordinatesystem.cpp

//! Writes ellipsoids, datums, and axes.

use super::{ProjJsonExport, ProjJsonWriter, has_id};
use crate::coordinate_system::{Axis, CoordinateSystem};
use crate::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, EngineeringDatum, GeodeticDatum, ParametricDatum,
    PrimeMeridian, TemporalDatum, VerticalDatum,
};
use crate::number_format::round_epoch;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

const GREENWICH: &str = "Greenwich";

impl ProjJsonWriter<'_> {
    fn anchor(&mut self, anchor: Option<&str>, epoch: Option<&Measure>) {
        if let Some(anchor) = anchor {
            self.text_member("anchor", anchor);
        }
        if let Some(epoch) = epoch {
            let year = epoch.convert_to(&UnitOfMeasure::YEAR);
            self.precise_member("anchor_epoch", round_epoch(year));
        }
    }

    fn reference_epoch(&mut self, epoch: Option<&Measure>) {
        if let Some(epoch) = epoch {
            self.precise_member("frame_reference_epoch", epoch.value());
        }
    }
}

impl ProjJsonExport for PrimeMeridian {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("PrimeMeridian"), has_id(properties), |w| {
            let name = match properties.name() {
                "" => GREENWICH,
                name => name,
            };
            w.text_member("name", name);
            w.measure_member("longitude", self.longitude(), &UnitOfMeasure::DEGREE);
            w.ids_if_needed(properties);
        });
    }
}

impl ProjJsonExport for EllipsoidDefinition {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("Ellipsoid"), has_id(properties), |w| {
            w.name_member(properties);
            let key = if self.is_sphere() {
                "radius"
            } else {
                "semi_major_axis"
            };
            w.measure_member(key, self.semi_major_axis(), &UnitOfMeasure::METRE);
            if !self.is_sphere() {
                if let Some(flattening) = self.inverse_flattening() {
                    w.number_member("inverse_flattening", flattening);
                } else if let Some(axis) = self.semi_minor_axis() {
                    w.measure_member("semi_minor_axis", axis, &UnitOfMeasure::METRE);
                }
            }
            w.ids_if_needed(properties);
        });
    }
}

impl ProjJsonExport for GeodeticDatum {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        let kind = if self.is_dynamic() {
            "DynamicGeodeticReferenceFrame"
        } else {
            "GeodeticReferenceFrame"
        };
        w.object(Some(kind), has_id(properties), |w| {
            w.name_member(properties);
            w.anchor(self.anchor(), self.anchor_epoch());
            w.reference_epoch(self.frame_reference_epoch());
            w.untyped_member("ellipsoid", self.ellipsoid());
            if self.prime_meridian().properties().name() != GREENWICH {
                w.untyped_member("prime_meridian", self.prime_meridian());
            }
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for VerticalDatum {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        let kind = if self.is_dynamic() {
            "DynamicVerticalReferenceFrame"
        } else {
            "VerticalReferenceFrame"
        };
        w.object(Some(kind), has_id(properties), |w| {
            w.name_member(properties);
            w.anchor(self.anchor(), self.anchor_epoch());
            w.reference_epoch(self.frame_reference_epoch());
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for TemporalDatum {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("TemporalDatum"), has_id(properties), |w| {
            w.text_member("name", properties.name());
            w.text_member("calendar", self.calendar());
            let origin = self.origin().as_str();
            if !origin.is_empty() {
                w.text_member("time_origin", origin);
            }
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for EngineeringDatum {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("EngineeringDatum"), has_id(properties), |w| {
            w.text_member("name", properties.name());
            w.anchor(self.anchor(), None);
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for ParametricDatum {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("ParametricDatum"), has_id(properties), |w| {
            w.text_member("name", properties.name());
            w.anchor(self.anchor(), None);
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for Datum {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        match self {
            Self::Geodetic(datum) => datum.write_projjson(w),
            Self::Vertical(datum) => datum.write_projjson(w),
            Self::Engineering(datum) => datum.write_projjson(w),
            Self::Temporal(datum) => datum.write_projjson(w),
            Self::Parametric(datum) => datum.write_projjson(w),
        }
    }
}

impl ProjJsonExport for DatumEnsemble {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("DatumEnsemble"), has_id(properties), |w| {
            w.name_member(properties);
            w.key("members");
            w.array(|w| {
                for member in self.members() {
                    w.group(|w| {
                        w.name_member(member.properties());
                        w.ids(member.properties());
                    });
                }
            });
            if let Some(Datum::Geodetic(first)) = self.members().first() {
                w.untyped_member("ellipsoid", first.ellipsoid());
            }
            w.text_member("accuracy", self.positional_accuracy().value());
            w.ids(properties);
        });
    }
}

impl ProjJsonExport for Axis {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("Axis"), has_id(properties), |w| {
            w.text_member("name", properties.name());
            w.text_member("abbreviation", self.abbreviation());
            w.text_member("direction", self.direction().name());
            if let Some(meridian) = self.meridian() {
                w.key("meridian");
                w.object(None, false, |w| {
                    w.measure_member("longitude", meridian, &UnitOfMeasure::DEGREE);
                });
            }
            let unit = self.unit();
            if unit == &UnitOfMeasure::METRE || unit == &UnitOfMeasure::DEGREE {
                w.text_member("unit", unit.name());
            } else if unit.kind() != UnitKind::None {
                w.key("unit");
                unit.write_projjson(w);
            }
            if let Some(minimum) = self.minimum() {
                w.precise_member("minimum_value", minimum);
            }
            if let Some(maximum) = self.maximum() {
                w.precise_member("maximum_value", maximum);
            }
            if let (Some(_), Some(_), Some(meaning)) =
                (self.minimum(), self.maximum(), self.range_meaning())
            {
                w.text_member("range_meaning", meaning.name());
            }
            w.ids_if_needed(properties);
        });
    }
}

impl ProjJsonExport for CoordinateSystem {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("CoordinateSystem"), has_id(properties), |w| {
            w.text_member("subtype", self.kind().name());
            w.key("axis");
            w.array(|w| {
                for axis in self.axes() {
                    w.omits_next_type = true;
                    axis.write_projjson(w);
                }
            });
            w.ids_if_needed(properties);
        });
    }
}
