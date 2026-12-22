// Upstream: PROJ/src/iso19111/crs.cpp

//! Writes CRSs.

use std::mem::{replace, take};
use std::sync::Arc;

use super::datum::ELLIPSOIDAL_HEIGHT_TYPE;
use super::{WktExport, WktWriter, Written};
use crate::CoreError;
use crate::conversion::{Conversion, codes};
use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use crate::crs::{
    BoundCrs, CompoundCrs, Crs, CrsKind, DatumRef, DerivedProjectedCrs, EngineeringCrs,
    GeodeticCrs, NamedKind, ParametricCrs, ProjectedCrs, TemporalCrs, VerticalCrs,
};
use crate::datum::{EngineeringDatum, VerticalDatum};
use crate::error::ExportProblem;
use crate::object::{ObjectDomain, ObjectProperties};
use crate::unit::UnitOfMeasure;
use crate::wkt::WktAxisRule;

/// The parts of a CRS that is derived from another one of the same kind.
struct DerivedParts<'a> {
    keyword: &'static str,
    base_keyword: &'static str,
    properties: &'a ObjectProperties,
    domains: &'a [ObjectDomain],
    base: &'a ObjectProperties,
    datum: &'a dyn WktExport,
    conversion: &'a Conversion,
    coordinate_system: &'a CoordinateSystem,
}

impl<D: WktExport> WktExport for DatumRef<D> {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        match self {
            Self::Datum(datum) => datum.write_wkt(writer),
            Self::Ensemble(ensemble) => ensemble.write_wkt(writer),
        }
    }
}

fn has_id(properties: &ObjectProperties) -> bool {
    !properties.identifiers().is_empty()
}

fn first_unit(system: &CoordinateSystem) -> UnitOfMeasure {
    system
        .axes()
        .first()
        .map_or(UnitOfMeasure::NONE, |axis| axis.unit().clone())
}

fn with_deprecation(properties: &ObjectProperties) -> String {
    let suffix = if properties.is_deprecated() {
        " (deprecated)"
    } else {
        ""
    };
    format!("{}{suffix}", properties.name())
}

impl WktWriter<'_> {
    /// The rule for the axes of a CRS that has them in WKT 1 of GDAL if
    /// `is_usual` is true.
    fn axis_rule_if(&self, is_usual: bool) -> WktAxisRule {
        if is_usual && self.axis_rule == WktAxisRule::EpsgStyle {
            WktAxisRule::Always
        } else {
            self.axis_rule
        }
    }

    fn deriving_conversion(&mut self, conversion: &Conversion) -> Written {
        let old = replace(&mut self.is_deriving, true);
        self.conversion(conversion, None)?;
        self.is_deriving = old;
        Ok(())
    }

    fn derived(&mut self, parts: &DerivedParts<'_>) -> Written {
        self.node(parts.keyword, has_id(parts.properties), |w| {
            w.quoted(parts.properties.name());
            let base_has_id = w.is_2019() && has_id(parts.base);
            w.node(parts.base_keyword, base_has_id, |w| {
                w.quoted(parts.base.name());
                parts.datum.write_wkt(w)?;
                if w.writes_base_id() {
                    w.ids(parts.base)?;
                }
                Ok(())
            })?;
            w.deriving_conversion(parts.conversion)?;
            w.coordinate_system(parts.coordinate_system)?;
            w.ending(parts.properties, parts.domains)
        })
    }

    /// Writes the geodetic CRS that a CRS of another kind is based on.
    fn geodetic_base(&mut self, crs: &GeodeticCrs, dependent: CrsKind) -> Written {
        let keyword = if self.is_2019() && crs.is_geographic() {
            "BASEGEOGCRS"
        } else {
            "BASEGEODCRS"
        };
        let has_id =
            has_id(crs.properties()) && (dependent != CrsKind::Projected || self.is_2019());
        self.node(keyword, has_id, |w| {
            w.quoted(crs.properties().name());
            crs.datum().write_wkt(w)?;
            if dependent != CrsKind::Geodetic && w.is_simplified() {
                w.unit(&first_unit(crs.coordinate_system()), None)?;
            }
            crs.prime_meridian().write_wkt(w)?;
            if dependent != CrsKind::DerivedProjected && w.writes_base_id() {
                w.ids(crs.properties())?;
            }
            Ok(())
        })
    }

    /// Writes a 3D CRS as a 2D one together with a vertical CRS for the
    /// ellipsoidal height.
    fn with_ellipsoidal_height(&mut self, horizontal: &Crs, vertical_axis: &Axis) -> Written {
        let name = format!("Ellipsoid ({})", vertical_axis.unit().name());
        let vertical = VerticalCrs::new(
            ObjectProperties::new(&name),
            VerticalDatum::new(ObjectProperties::new("Ellipsoid"))
                .with_wkt1_type(ELLIPSOIDAL_HEIGHT_TYPE),
            CoordinateSystem::new(
                CoordinateSystemKind::Vertical,
                ObjectProperties::default(),
                vec![vertical_axis.clone()],
            )?,
        )?;
        self.node("COMPD_CS", false, |w| {
            w.quoted(&format!("{} + {name}", horizontal.properties().name()));
            horizontal.write_wkt(w)?;
            vertical.write_wkt(w)
        })
    }

    fn projected_base(&mut self, crs: &ProjectedCrs) -> Written {
        let base = crs.base();
        if self.is_wkt2() {
            self.geodetic_base(base, CrsKind::Projected)
        } else {
            self.with_axis_rule(WktAxisRule::Never, |w| base.write_wkt(w))
        }
    }

    /// Writes the axes of a projected CRS.
    fn projected_axes(&mut self, system: &CoordinateSystem) -> Written {
        let is_east_north = matches!(system.axes(), [first, second, ..]
            if first.direction() == AxisDirection::East
                && second.direction() == AxisDirection::North);
        let rule = self.axis_rule_if(is_east_north);
        self.with_axis_rule(rule, |w| w.coordinate_system(system))
    }

    /// Writes the old, spherical version of Web Mercator in WKT 1.
    fn popular_visualisation(&mut self, crs: &ProjectedCrs) -> Written {
        let properties = crs.properties();
        self.node("PROJCS", has_id(properties), |w| {
            w.quoted(properties.name());
            w.towgs84 = vec![0.0; 7];
            crs.base().write_wkt(w)?;
            w.towgs84.clear();
            w.mercator_1sp(0.0, 0.0, 0.0)?;
            w.unit(&first_unit(crs.coordinate_system()), None)?;
            w.projected_axes(crs.coordinate_system())?;
            w.proj_extension(crs)?;
            w.ending(properties, crs.domains())
        })
    }

    /// Writes a projected 3D CRS in a version that has none. Returns an error if
    /// no option allows that.
    fn projected_3d(&mut self, crs: &ProjectedCrs, vertical_axis: &Axis) -> Written {
        let source = self.source();
        let horizontal = || -> Result<Crs, CoreError> {
            let horizontal = Crs::from(crs.clone()).demote_to_2d(None, source)?;
            let found = source.and_then(|source| source.epsg_match(&horizontal));
            Ok(found.unwrap_or(horizontal))
        };
        if self.is_esri() {
            let plain = Crs::from(crs.clone()).demote_to_2d(None, source)?;
            if self.esri_with_height(&plain, crs.base(), vertical_axis)? {
                return Ok(());
            }
        } else {
            if crs.common().allows_nonconformant_wkt1 {
                let base = Crs::from(GeodeticCrs::clone(crs.base()));
                let name = format!("{} + {}", crs.properties().name(), base.properties().name());
                return self.node("COMPD_CS", false, |w| {
                    w.quoted(&name);
                    horizontal()?.write_wkt(w)?;
                    base.demote_to_2d(None, source)?.write_wkt(w)
                });
            }
            if let Some(compound) = &crs.common().original_compound {
                return compound.write_wkt(self);
            }
            if self.options.allows_ellipsoidal_height {
                return self.with_ellipsoidal_height(&horizontal()?, vertical_axis);
            }
        }
        Err(ExportProblem::Projected3d.into())
    }

    /// Writes a geographic 3D CRS in WKT 1 of GDAL.
    fn geographic_3d(&mut self, crs: &GeodeticCrs, vertical_axis: &Axis) -> Written {
        let source = self.source();
        let horizontal = || -> Result<Crs, CoreError> {
            let horizontal = Crs::from(crs.clone()).demote_to_2d(None, source)?;
            let found = source.and_then(|source| source.epsg_match(&horizontal));
            Ok(found.unwrap_or(horizontal))
        };
        if crs.common().allows_nonconformant_wkt1 {
            let horizontal = horizontal()?;
            let name = crs.properties().name();
            return self.node("COMPD_CS", false, |w| {
                w.quoted(&format!("{name} + {name}"));
                horizontal.write_wkt(w)?;
                let old = take(&mut w.towgs84);
                horizontal.write_wkt(w)?;
                w.towgs84 = old;
                Ok(())
            });
        }
        if let Some(compound) = &crs.common().original_compound {
            return compound.write_wkt(self);
        }
        if self.options.allows_ellipsoidal_height {
            let horizontal = horizontal()?;
            return self.with_ellipsoidal_height(&horizontal, vertical_axis);
        }
        Err(ExportProblem::Geographic3d.into())
    }
}

impl WktExport for GeodeticCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let properties = self.properties();
        let system = self.coordinate_system();
        let is_geographic = self.is_geographic();
        if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
            if !w.is_wkt2() {
                return Err(ExportProblem::NeedsWkt2.into());
            }
            let keyword = if w.is_2019() && is_geographic {
                "GEOGCRS"
            } else {
                "GEODCRS"
            };
            return w.node(keyword, has_id(properties), |w| {
                w.quoted(properties.name());
                w.geodetic_base(base, CrsKind::Geodetic)?;
                w.deriving_conversion(conversion)?;
                w.coordinate_system(system)?;
                w.ending(properties, self.domains())
            });
        }

        let vertical_axis = system.axes().get(2);
        if let Some(axis) = vertical_axis {
            if w.is_esri() {
                if !is_geographic {
                    return Err(ExportProblem::GeocentricInEsriWkt.into());
                }
                if !w.options.allows_linear_unit {
                    if w.source().is_some() {
                        let plain = Crs::from(self.clone()).demote_to_2d(None, w.source())?;
                        if w.esri_with_height(&plain, self, axis)? {
                            return Ok(());
                        }
                    }
                    return Err(ExportProblem::Geographic3d.into());
                }
            } else if !w.is_wkt2()
                && w.options.is_strict
                && is_geographic
                && w.axis_rule != WktAxisRule::Never
            {
                return w.geographic_3d(self, axis);
            }
        }
        let keyword = if w.is_wkt2() {
            if w.is_2019() && is_geographic {
                "GEOGCRS"
            } else {
                "GEODCRS"
            }
        } else if self.is_geocentric() {
            "GEOCCS"
        } else {
            "GEOGCS"
        };
        w.node(keyword, has_id(properties), |w| {
            if w.is_wkt2() {
                w.quoted(properties.name());
            } else if w.is_esri() {
                let name = w.esri_geodetic_name(self, vertical_axis.is_some());
                w.quoted(&name);
            } else {
                w.quoted(&with_deprecation(properties));
            }
            let unit = first_unit(system);
            let old = replace(&mut w.angular_unit, unit.clone());
            self.datum().write_wkt(w)?;
            self.prime_meridian().write_wkt(w)?;
            w.angular_unit = old;
            if !w.is_wkt2() {
                w.unit(&unit, None)?;
            }
            if let Some(axis) = vertical_axis.filter(|_| w.is_esri()) {
                w.unit(axis.unit(), Some("LINUNIT"))?;
            }
            let rule = w.axis_rule_if(self.is_geocentric());
            w.with_axis_rule(rule, |w| w.coordinate_system(system))?;
            w.ending(properties, self.domains())?;
            if !w.is_wkt2() && !w.is_esri() && !self.proj_extension().is_empty() {
                w.extension("PROJ4", self.proj_extension())?;
            }
            Ok(())
        })
    }
}

impl WktExport for ProjectedCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let properties = self.properties();
        let system = self.coordinate_system();
        if let Some(axis) = system.axes().get(2).filter(|_| !w.is_2019()) {
            return w.projected_3d(self, axis);
        }
        let is_wkt1_gdal = !w.is_wkt2() && !w.is_esri();
        if is_wkt1_gdal
            && properties
                .name()
                .starts_with("Popular Visualisation CRS / Mercator")
        {
            return w.popular_visualisation(self);
        }
        let esri_name = if w.is_esri() {
            let name = w.esri_projected_name(self);
            if w.esri_definition(self, name.as_deref())? {
                return Ok(());
            }
            Some(name.unwrap_or_else(|| super::esri::esri_name(properties.name())))
        } else {
            None
        };
        let keyword = if w.is_wkt2() { "PROJCRS" } else { "PROJCS" };
        w.node(keyword, has_id(properties), |w| {
            if w.is_wkt2() {
                w.quoted(properties.name());
            } else if let Some(name) = &esri_name {
                w.quoted(name);
            } else {
                w.quoted(&with_deprecation(properties));
            }
            w.projected_base(self)?;

            let unit = first_unit(system);
            let angular_unit = first_unit(self.base().coordinate_system());
            let old_linear = replace(&mut w.linear_unit, unit.clone());
            let old_angular = replace(&mut w.angular_unit, angular_unit);
            w.conversion(self.conversion(), Some(self))?;
            w.linear_unit = old_linear;
            w.angular_unit = old_angular;

            if !w.is_wkt2() {
                w.unit(&unit, None)?;
            }
            w.projected_axes(system)?;
            if is_wkt1_gdal {
                if self.proj_extension().is_empty() {
                    w.proj_extension(self)?;
                } else {
                    w.extension("PROJ4", self.proj_extension())?;
                }
            }
            w.ending(properties, self.domains())
        })
    }
}

impl WktExport for DerivedProjectedCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        if !w.is_2019() {
            return Err(ExportProblem::NeedsWkt2_2019.into());
        }
        let properties = self.properties();
        w.node("DERIVEDPROJCRS", has_id(properties), |w| {
            w.quoted(properties.name());
            let base = self.base();
            let base_has_id = has_id(base.properties());
            w.node("BASEPROJCRS", base_has_id, |w| {
                w.quoted(base.properties().name());
                w.geodetic_base(base.base(), CrsKind::DerivedProjected)?;
                w.conversion(base.conversion(), Some(base))?;
                // The grammar has no axes here. Without them, readers would
                // assume metres.
                let system = base.coordinate_system();
                let is_metre = first_unit(system).name() == UnitOfMeasure::METRE.name();
                // They are not needed if the database has the base CRS, so that
                // readers find its axes by name.
                if !is_metre && !base_has_id {
                    let name = base.properties().name();
                    let is_known = w.source().is_some_and(|source| {
                        let ids = source.ids_of_name(NamedKind::ProjectedCrs, "", name, false);
                        ids.len() == 1
                    });
                    if !is_known {
                        w.coordinate_system(system)?;
                    }
                }
                if !has_id(properties) {
                    w.ids(base.properties())?;
                }
                Ok(())
            })?;
            w.deriving_conversion(self.conversion())?;
            w.coordinate_system(self.coordinate_system())?;
            w.ending(properties, self.domains())
        })
    }
}

impl WktExport for VerticalCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let properties = self.properties();
        let system = self.coordinate_system();
        if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
            if w.is_wkt2() {
                return w.derived(&DerivedParts {
                    keyword: "VERTCRS",
                    base_keyword: "BASEVERTCRS",
                    properties,
                    domains: self.domains(),
                    base: base.properties(),
                    datum: base.datum(),
                    conversion,
                    coordinate_system: system,
                });
            }
            if !is_only_unit_or_direction(self) {
                return Err(ExportProblem::NeedsWkt2.into());
            }
        }
        let keyword = if w.is_wkt2() {
            "VERTCRS"
        } else if w.is_esri() {
            "VERTCS"
        } else {
            "VERT_CS"
        };
        w.node(keyword, has_id(properties), |w| {
            if w.is_esri() {
                let name = w.esri_object_name(NamedKind::VerticalCrs, properties.name());
                w.quoted(&name);
            } else {
                w.quoted(properties.name());
            }
            match w.esri_height_datum(self) {
                Some(datum) => datum.write_wkt(w)?,
                None => self.datum().write_wkt(w)?,
            }
            let axis = system.axes().first();
            if w.is_esri() {
                let is_up = axis.is_some_and(|axis| axis.direction() == AxisDirection::Up);
                w.number_parameter("Vertical_Shift", 0.0)?;
                w.number_parameter("Direction", if is_up { 1.0 } else { -1.0 })?;
            }
            if !w.is_wkt2() {
                w.unit(&first_unit(system), None)?;
            }
            let rule = w.axis_rule_if(true);
            w.with_axis_rule(rule, |w| w.coordinate_system(system))?;
            if w.is_2019() {
                for model in self.geoid_models() {
                    w.node("GEOIDMODEL", false, |w| {
                        w.quoted(model.properties().name());
                        w.ids(model.properties())
                    })?;
                }
            }
            w.ending(properties, self.domains())
        })
    }
}

/// Returns whether a vertical CRS differs from one that is not derived only by
/// its unit or direction. WKT 1 can hold such a CRS.
fn is_only_unit_or_direction(crs: &VerticalCrs) -> bool {
    let mut crs = crs;
    while let (Some(base), Some(conversion)) = (crs.base(), crs.conversion()) {
        if !matches!(
            conversion.method().epsg_code(),
            Some(
                codes::METHOD_CHANGE_VERTICAL_UNIT
                    | codes::METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR
                    | codes::METHOD_HEIGHT_DEPTH_REVERSAL
            )
        ) {
            return false;
        }
        crs = base;
    }
    true
}

impl WktExport for TemporalCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        if !w.is_wkt2() {
            return Err(ExportProblem::NeedsWkt2.into());
        }
        let properties = self.properties();
        if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
            return w.derived(&DerivedParts {
                keyword: "TIMECRS",
                base_keyword: "BASETIMECRS",
                properties,
                domains: self.domains(),
                base: base.properties(),
                datum: &**base.datum(),
                conversion,
                coordinate_system: self.coordinate_system(),
            });
        }
        w.node("TIMECRS", has_id(properties), |w| {
            w.quoted(properties.name());
            self.datum().write_wkt(w)?;
            w.coordinate_system(self.coordinate_system())?;
            w.ending(properties, self.domains())
        })
    }
}

impl WktExport for ParametricCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        if !w.is_wkt2() {
            return Err(ExportProblem::NeedsWkt2.into());
        }
        let properties = self.properties();
        if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
            return w.derived(&DerivedParts {
                keyword: "PARAMETRICCRS",
                base_keyword: "BASEPARAMCRS",
                properties,
                domains: self.domains(),
                base: base.properties(),
                datum: &**base.datum(),
                conversion,
                coordinate_system: self.coordinate_system(),
            });
        }
        w.node("PARAMETRICCRS", has_id(properties), |w| {
            w.quoted(properties.name());
            self.datum().write_wkt(w)?;
            w.coordinate_system(self.coordinate_system())?;
            w.ending(properties, self.domains())
        })
    }
}

impl WktExport for EngineeringCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let properties = self.properties();
        let system = self.coordinate_system();
        if let (Some(base), Some(conversion)) = (self.base(), self.conversion()) {
            if !w.is_2019() {
                return Err(ExportProblem::NeedsWkt2_2019.into());
            }
            return w.derived(&DerivedParts {
                keyword: "ENGCRS",
                base_keyword: "BASEENGCRS",
                properties,
                domains: self.domains(),
                base: base.properties(),
                datum: &**base.datum(),
                conversion,
                coordinate_system: system,
            });
        }
        let keyword = if w.is_wkt2() { "ENGCRS" } else { "LOCAL_CS" };
        w.node(keyword, has_id(properties), |w| {
            w.quoted(properties.name());
            let datum = self.datum().properties().name();
            if w.is_wkt2() || !matches!(datum, "" | EngineeringDatum::UNKNOWN) {
                self.datum().write_wkt(w)?;
            }
            if !w.is_wkt2() {
                w.unit(&first_unit(system), None)?;
            }
            w.with_axis_rule(WktAxisRule::Always, |w| w.coordinate_system(system))?;
            w.ending(properties, self.domains())
        })
    }
}

impl WktExport for CompoundCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let components = self.components();
        if let ([first, second], true) = (components, w.is_esri()) {
            first.write_wkt(w)?;
            return second.write_wkt(w);
        }
        let keyword = if w.is_wkt2() {
            "COMPOUNDCRS"
        } else {
            "COMPD_CS"
        };
        let properties = self.properties();
        w.node(keyword, has_id(properties), |w| {
            w.quoted(properties.name());
            w.compound_geographic = components
                .first()
                .and_then(|crs| crs.geographic_crs())
                .cloned();
            for component in components {
                component.write_wkt(w)?;
            }
            w.compound_geographic = None;
            w.ending(properties, self.domains())
        })
    }
}

impl WktExport for BoundCrs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        let base = self.base();
        if w.is_wkt2() {
            return w.node("BOUNDCRS", false, |w| {
                w.node("SOURCECRS", false, |w| base.write_wkt(w))?;
                w.node("TARGETCRS", false, |w| self.hub().write_wkt(w))?;
                w.is_abridged = true;
                self.transformation().write_wkt(w)?;
                w.is_abridged = false;
                w.ending(self.properties(), self.domains())
            });
        }
        if let Some(grids) = self.vertical_grids(w.compound_geographic.as_ref()) {
            grids.clone_into(&mut w.vertical_grids);
            base.write_wkt(w)?;
            w.vertical_grids.clear();
            return Ok(());
        }
        let is_wgs84 = self.is_hub_named("WGS 84");
        if let Some(grids) = self.transformation().nadgrids().filter(|_| is_wgs84) {
            grids.clone_into(&mut w.horizontal_grids);
            base.write_wkt(w)?;
            w.horizontal_grids.clear();
            return Ok(());
        }
        if !is_wgs84 || !matches!(**self.hub(), Crs::Geodetic(_)) {
            return Err(ExportProblem::UnsuitableHub.into());
        }
        let parameters = self
            .transformation()
            .towgs84_parameters()
            .ok_or(ExportProblem::NoTowgs84)?;
        if !w.is_esri() {
            w.towgs84 = parameters.to_vec();
        }
        base.write_wkt(w)?;
        w.towgs84.clear();
        Ok(())
    }
}

impl WktExport for Crs {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        match self {
            Self::Geodetic(crs) => crs.write_wkt(w),
            Self::Projected(crs) => crs.write_wkt(w),
            Self::DerivedProjected(crs) => crs.write_wkt(w),
            Self::Vertical(crs) => crs.write_wkt(w),
            Self::Temporal(crs) => crs.write_wkt(w),
            Self::Engineering(crs) => crs.write_wkt(w),
            Self::Parametric(crs) => crs.write_wkt(w),
            Self::Compound(crs) => crs.write_wkt(w),
            Self::Bound(crs) => crs.write_wkt(w),
        }
    }
}

impl<T: WktExport> WktExport for Arc<T> {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        (**self).write_wkt(writer)
    }
}
