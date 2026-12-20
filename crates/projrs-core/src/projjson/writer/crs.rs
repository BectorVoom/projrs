// Upstream: PROJ/src/iso19111/crs.cpp

//! Writes CRSs.

use super::{ProjJsonExport, ProjJsonWriter, has_id};
use crate::conversion::{Conversion, Transformation};
use crate::coordinate_system::CoordinateSystem;
use crate::crs::{
    BoundCrs, CompoundCrs, Crs, DatumRef, DerivedProjectedCrs, EngineeringCrs, GeodeticCrs,
    ParametricCrs, ProjectedCrs, TemporalCrs, VerticalCrs,
};
use crate::object::{Criterion, ObjectDomain, ObjectProperties};

/// The parts of a CRS that is derived from another one.
struct Derived<'a, B> {
    kind: &'static str,
    properties: &'a ObjectProperties,
    domains: &'a [ObjectDomain],
    base: &'a B,
    conversion: &'a Conversion,
    coordinate_system: &'a CoordinateSystem,
}

impl ProjJsonWriter<'_> {
    fn derived<B: ProjJsonExport>(&mut self, crs: &Derived<'_, B>) {
        self.object(Some(crs.kind), has_id(crs.properties), |w| {
            w.name_member(crs.properties);
            w.key("base_crs");
            crs.base.write_projjson(w);
            w.untyped_member("conversion", crs.conversion);
            w.untyped_member("coordinate_system", crs.coordinate_system);
            w.ending(crs.properties, crs.domains);
        });
    }

    /// Writes a CRS whose datum has only one possible type.
    fn with_untyped_datum(
        &mut self,
        kind: &str,
        properties: &ObjectProperties,
        domains: &[ObjectDomain],
        datum: &impl ProjJsonExport,
        system: &CoordinateSystem,
    ) {
        self.object(Some(kind), has_id(properties), |w| {
            w.name_member(properties);
            w.untyped_member("datum", datum);
            w.untyped_member("coordinate_system", system);
            w.ending(properties, domains);
        });
    }

    fn datum_ref<D: ProjJsonExport>(&mut self, datum: &DatumRef<D>) {
        match datum {
            DatumRef::Datum(datum) => {
                self.key("datum");
                datum.write_projjson(self);
            }
            DatumRef::Ensemble(ensemble) => self.untyped_member("datum_ensemble", ensemble),
        }
    }

    fn deformation_model(&mut self, name: Option<&str>) {
        if let Some(name) = name {
            self.key("deformation_models");
            self.array(|w| w.object(None, false, |w| w.text_member("name", name)));
        }
    }

    fn geoid_model(&mut self, model: &Transformation) {
        self.object(None, false, |w| {
            w.text_member("name", model.properties().name());
            if let Some(crs) = model
                .interpolation_crs()
                .filter(|_| !has_id(model.properties()))
            {
                w.key("interpolation_crs");
                crs.write_projjson(w);
            }
            w.ids(model.properties());
        });
    }
}

impl ProjJsonExport for GeodeticCrs {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        let is_geographic = self.is_geographic();
        if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
            return w.derived(&Derived {
                kind: if is_geographic {
                    "DerivedGeographicCRS"
                } else {
                    "DerivedGeodeticCRS"
                },
                properties,
                domains: self.domains(),
                base,
                conversion,
                coordinate_system: self.coordinate_system(),
            });
        }
        let kind = if is_geographic {
            "GeographicCRS"
        } else {
            "GeodeticCRS"
        };
        w.object(Some(kind), has_id(properties), |w| {
            w.name_member(properties);
            w.datum_ref(self.datum());
            w.untyped_member("coordinate_system", self.coordinate_system());
            let datum = self.datum().as_datum();
            w.deformation_model(datum.and_then(|datum| datum.deformation_model_name()));
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for ProjectedCrs {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("ProjectedCRS"), has_id(properties), |w| {
            w.name_member(properties);
            w.key("base_crs");
            w.allows_next_id = true;
            self.base().write_projjson(w);
            w.untyped_member("conversion", self.conversion());
            w.untyped_member("coordinate_system", self.coordinate_system());
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for DerivedProjectedCrs {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        w.derived(&Derived {
            kind: "DerivedProjectedCRS",
            properties: self.properties(),
            domains: self.domains(),
            base: self.base(),
            conversion: self.conversion(),
            coordinate_system: self.coordinate_system(),
        });
    }
}

impl ProjJsonExport for VerticalCrs {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
            return w.derived(&Derived {
                kind: "DerivedVerticalCRS",
                properties,
                domains: self.domains(),
                base,
                conversion,
                coordinate_system: self.coordinate_system(),
            });
        }
        w.object(Some("VerticalCRS"), has_id(properties), |w| {
            w.name_member(properties);
            w.datum_ref(self.datum());
            w.untyped_member("coordinate_system", self.coordinate_system());
            match self.geoid_models() {
                [] => {}
                [model] => {
                    w.key("geoid_model");
                    w.geoid_model(model);
                }
                models => {
                    w.key("geoid_models");
                    w.array(|w| {
                        for model in models {
                            w.geoid_model(model);
                        }
                    });
                }
            }
            let datum = self.datum().as_datum();
            w.deformation_model(datum.and_then(|datum| datum.deformation_model_name()));
            w.ending(properties, self.domains());
        });
    }
}

/// Implements the export for a CRS that always has a datum of its own.
macro_rules! export_with_datum {
    ($type:ty, $kind:literal, $derived:literal) => {
        impl ProjJsonExport for $type {
            fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
                if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
                    return w.derived(&Derived {
                        kind: $derived,
                        properties: self.properties(),
                        domains: self.domains(),
                        base,
                        conversion,
                        coordinate_system: self.coordinate_system(),
                    });
                }
                w.with_untyped_datum(
                    $kind,
                    self.properties(),
                    self.domains(),
                    self.datum(),
                    self.coordinate_system(),
                );
            }
        }
    };
}

export_with_datum!(TemporalCrs, "TemporalCRS", "DerivedTemporalCRS");
export_with_datum!(EngineeringCrs, "EngineeringCRS", "DerivedEngineeringCRS");
export_with_datum!(ParametricCrs, "ParametricCRS", "DerivedParametricCRS");

impl ProjJsonExport for CompoundCrs {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("CompoundCRS"), has_id(properties), |w| {
            w.name_member(properties);
            w.key("components");
            w.array(|w| {
                for component in self.components() {
                    component.write_projjson(w);
                }
            });
            w.ending(properties, self.domains());
        });
    }
}

/// Returns whether the transformation of a bound CRS starts from another CRS
/// than readers would assume.
fn has_unusual_source(crs: &BoundCrs) -> bool {
    let source = crs.transformation().source_crs();
    let is_source = |crs: &Crs| crs.is_equivalent_to(source, Criterion::Equivalent, None);
    if is_source(crs.base()) {
        return false;
    }
    match &**crs.base() {
        Crs::Projected(projected) => {
            matches!(&**crs.hub(), Crs::Geodetic(hub) if hub.is_geographic())
                && !is_source(&GeodeticCrs::clone(projected.base()).into())
        }
        _ => true,
    }
}

impl ProjJsonExport for BoundCrs {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        let properties = self.properties();
        w.object(Some("BoundCRS"), false, |w| {
            let name = properties.name();
            if !name.is_empty() && name != self.base().properties().name() {
                w.text_member("name", name);
            }
            w.key("source_crs");
            self.base().write_projjson(w);
            w.key("target_crs");
            self.hub().write_projjson(w);
            w.is_abridged = true;
            w.writes_abridged_source = has_unusual_source(self);
            w.untyped_member("transformation", self.transformation());
            w.is_abridged = false;
            w.writes_abridged_source = false;
            w.ending(properties, self.domains());
        });
    }
}

impl ProjJsonExport for Crs {
    fn write_projjson(&self, w: &mut ProjJsonWriter<'_>) {
        match self {
            Self::Geodetic(crs) => crs.write_projjson(w),
            Self::Projected(crs) => crs.write_projjson(w),
            Self::DerivedProjected(crs) => crs.write_projjson(w),
            Self::Vertical(crs) => crs.write_projjson(w),
            Self::Temporal(crs) => crs.write_projjson(w),
            Self::Engineering(crs) => crs.write_projjson(w),
            Self::Parametric(crs) => crs.write_projjson(w),
            Self::Compound(crs) => crs.write_projjson(w),
            Self::Bound(crs) => crs.write_projjson(w),
        }
    }
}
