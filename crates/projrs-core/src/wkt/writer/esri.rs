// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/crs.cpp
// Upstream: PROJ/src/iso19111/datum.cpp

//! Names for WKT 1, mostly those of Esri, and other parts of it that need a
//! database.

use super::{WktExport, WktWriter, Written};
use crate::CoreError;
use crate::coordinate_system::{Axis, AxisDirection};
use crate::crs::{Crs, DatumRef, GeodeticCrs, NamedKind, ProjectedCrs, VerticalCrs};
use crate::datum::{Datum, GeodeticDatum};
use crate::metadata::{Identifier, is_equivalent_name};
use crate::object::{Criterion, ObjectProperties};
use crate::wkt::WktNode;

const ESRI: &str = "ESRI";

/// Writes a name as Esri does: every run of other characters than letters,
/// digits, `+`, and `-` becomes an underscore.
pub(super) fn esri_name(name: &str) -> String {
    for suffix in ["(m)", "(ftUS)", "(E-N)", "(N-E)"] {
        if let Some(start) = name.strip_suffix(suffix) {
            return esri_name(start) + suffix;
        }
    }
    let is_kept = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-');
    name.split(|c| !is_kept(c))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

fn with_prefix(prefix: &str, name: String) -> String {
    if name.starts_with(prefix) {
        name
    } else {
        format!("{prefix}{name}")
    }
}

/// The only name, if there is one.
fn only(mut names: Vec<String>) -> Option<String> {
    if names.len() == 1 { names.pop() } else { None }
}

/// The geodetic datum, also of an ensemble.
fn geodetic_datum(datum: &DatumRef<GeodeticDatum>) -> Option<GeodeticDatum> {
    match datum {
        DatumRef::Datum(datum) => Some(GeodeticDatum::clone(datum)),
        DatumRef::Ensemble(ensemble) => match ensemble.as_datum() {
            Datum::Geodetic(datum) => Some(datum),
            _ => None,
        },
    }
}

/// The nature of a geodetic CRS.
fn nature(crs: &GeodeticCrs) -> &'static str {
    if crs.is_geographic() && crs.coordinate_system().axes().len() == 3 {
        "geographic_3D"
    } else if crs.is_geocentric() {
        "geocentric"
    } else {
        "geographic_2D"
    }
}

impl WktWriter<'_> {
    /// The name of an object with no special rules: the alias of Esri, the name
    /// itself if Esri has it, or the name in the form of Esri.
    pub(super) fn esri_object_name(&self, kind: NamedKind, name: &str) -> String {
        if let Some(source) = self.source() {
            if let Some(alias) = source.alias_of_name(kind, name, ESRI) {
                return alias;
            }
            if source.ids_of_name(kind, ESRI, name, true).len() == 1 {
                return name.to_owned();
            }
        }
        esri_name(name)
    }

    pub(super) fn esri_datum_name(&self, properties: &ObjectProperties, name: &str) -> String {
        if name == "World Geodetic System 1984" {
            return "D_WGS_1984".to_owned();
        }
        self.known_datum_name(properties, name)
            .unwrap_or_else(|| with_prefix("D_", esri_name(name)))
    }

    fn known_datum_name(&self, properties: &ObjectProperties, name: &str) -> Option<String> {
        const KIND: NamedKind = NamedKind::GeodeticDatum;
        let source = self.source()?;
        let alias = source.alias_of_name(KIND, name, ESRI).or_else(|| {
            let (start, _) = name.split_once(" (")?;
            source.alias_of_name(KIND, start, ESRI)
        });
        if alias.is_some() {
            return alias;
        }
        if source.ids_of_name(KIND, ESRI, name, true).len() == 1 {
            return Some(name.to_owned());
        }
        // Some datums, such as ETRS89-NOR, have no name of Esri. Use the one
        // of the datum that had their old name.
        let id = properties.identifiers().first()?;
        let mut old = only(source.aliases(KIND, id, "EPSG_OLD"))?;
        if old == "European Terrestrial Reference System 1989" {
            old.push_str(" ensemble");
        }
        source
            .ids_of_name(KIND, Identifier::EPSG, &old, false)
            .iter()
            .find_map(|id| only(source.aliases(KIND, id, ESRI)))
    }

    /// The datum name of WKT 1 as GDAL writes it.
    pub(super) fn gdal_datum_name(&self, datum: &GeodeticDatum, name: &str) -> String {
        let is_from_epsg = match datum.properties().identifiers() {
            [id] => id.code_space() == Some(Identifier::EPSG),
            [] => self.source().is_some_and(|source| {
                let matches = source.geodetic_datums_of_name(name, true, Some(2));
                let [found] = matches.as_slice() else {
                    return false;
                };
                let properties = found.properties();
                matches!(properties.identifiers(),
                    [id] if id.code_space() == Some(Identifier::EPSG))
                    && is_equivalent_name(name, properties.name())
            }),
            _ => false,
        };
        let name = if is_from_epsg {
            esri_name(name)
        } else {
            name.to_owned()
        };
        if name == "World_Geodetic_System_1984" {
            "WGS_1984".to_owned()
        } else {
            name
        }
    }

    pub(super) fn esri_geodetic_name(&self, crs: &GeodeticCrs, is_3d: bool) -> String {
        let name = crs.properties().name();
        if name == "WGS 84" {
            return if is_3d { "WGS_1984_3D" } else { "GCS_WGS_1984" }.to_owned();
        }
        self.known_geodetic_name(crs, is_3d)
            .unwrap_or_else(|| with_prefix("GCS_", esri_name(name)))
    }

    fn known_geodetic_name(&self, crs: &GeodeticCrs, is_3d: bool) -> Option<String> {
        let source = self.source()?;
        let name = crs.properties().name();
        let id = crs.properties().identifiers().first();
        let kind = if is_3d {
            NamedKind::Geographic3dCrs
        } else {
            NamedKind::GeodeticCrs
        };
        if let Some(alias) = id.and_then(|id| only(source.aliases(kind, id, ESRI))) {
            return Some(alias);
        }
        if let Some(alias) = source.alias_of_name(kind, name, ESRI) {
            return Some(alias);
        }
        if source
            .ids_of_name(NamedKind::GeodeticCrs, ESRI, name, true)
            .len()
            == 1
        {
            return Some(name.to_owned());
        }
        // Some CRSs, such as ETRS89-NOR, have no name of Esri. Use the one of
        // the CRS that had their old name.
        let old = only(source.aliases(kind, id?, "EPSG_OLD"))?;
        let wanted = if is_3d {
            "geographic_3D"
        } else if crs.is_geocentric() {
            "geocentric"
        } else {
            "geographic_2D"
        };
        source
            .geodetic_crs_of_name(Identifier::EPSG, &old)
            .iter()
            .filter(|found| nature(found) == wanted)
            .find_map(|found| {
                let id = found.properties().identifiers().first()?;
                only(source.aliases(kind, id, ESRI))
            })
    }

    /// The name that Esri has for a projected CRS, if the database knows it.
    pub(super) fn esri_projected_name(&self, crs: &ProjectedCrs) -> Option<String> {
        const KIND: NamedKind = NamedKind::ProjectedCrs;
        let source = self.source()?;
        let name = crs.properties().name();
        let id = crs.properties().identifiers().first();
        id.and_then(|id| only(source.aliases(KIND, id, ESRI)))
            .or_else(|| source.alias_of_name(KIND, name, ESRI))
            .or_else(|| {
                (source.ids_of_name(KIND, ESRI, name, true).len() == 1).then(|| name.to_owned())
            })
    }

    /// Writes the WKT that the database has for a projected CRS of Esri, if it
    /// is the same as `crs`. Returns whether it did.
    pub(super) fn esri_definition(
        &mut self,
        crs: &ProjectedCrs,
        name: Option<&str>,
    ) -> Result<bool, CoreError> {
        let Some(source) = self.source() else {
            return Ok(false);
        };
        let code = match crs.properties().identifiers().first() {
            Some(id) if id.code_space() == Some(ESRI) => Some(id.code().to_owned()),
            _ => name.and_then(|name| {
                let ids = source.ids_of_name(NamedKind::ProjectedCrs, ESRI, name, true);
                match ids.as_slice() {
                    [id] => Some(id.code().to_owned()),
                    _ => None,
                }
            }),
        };
        let Some((found, definition)) = code.and_then(|code| source.esri_projected_crs(&code))
        else {
            return Ok(false);
        };
        let this = Crs::Projected(crs.clone());
        if !this.is_equivalent_to(&found, Criterion::Equivalent, None) {
            return Ok(false);
        }
        let Ok(node) = WktNode::parse(&definition) else {
            return Ok(false);
        };
        self.copy(&node)?;
        Ok(true)
    }

    /// Writes a tree of nodes in the layout of this text.
    fn copy(&mut self, node: &WktNode) -> Written {
        self.node(node.value(), true, |w| {
            for child in node.children() {
                if child.children().is_empty() {
                    w.raw(child.value());
                } else {
                    w.copy(child)?;
                }
            }
            Ok(())
        })
    }

    /// Writes a 3D CRS as its 2D form and a vertical CRS of Esri, if the
    /// database has the datum. Returns whether it did.
    pub(super) fn esri_with_height(
        &mut self,
        horizontal: &Crs,
        geodetic: &GeodeticCrs,
        vertical_axis: &Axis,
    ) -> Result<bool, CoreError> {
        let Some(source) = self.source() else {
            return Ok(false);
        };
        let Some(datum) = geodetic_datum(geodetic.datum()) else {
            return Ok(false);
        };
        let name = datum.properties().name();
        let name = source
            .alias_of_name(NamedKind::GeodeticDatum, name, ESRI)
            .unwrap_or_else(|| name.to_owned());
        let Some(datum) = source
            .geodetic_datums_of_name(&name, false, None)
            .into_iter()
            .next()
        else {
            return Ok(false);
        };
        let Some(id) = datum.properties().identifiers().first() else {
            return Ok(false);
        };
        let vertical: Vec<VerticalCrs> = source.esri_height_crs(id);
        horizontal.write_wkt(self)?;
        if let [vertical] = vertical.as_slice() {
            vertical.write_wkt(self)?;
            return Ok(true);
        }
        // Esri software does not read this well.
        self.node("VERTCS", false, |w| {
            w.quoted(name.strip_prefix("GCS_").unwrap_or(&name));
            datum.write_wkt(w)?;
            w.number_parameter("Vertical_Shift", 0.0)?;
            let is_up = vertical_axis.direction() == AxisDirection::Up;
            w.number_parameter("Direction", if is_up { 1.0 } else { -1.0 })?;
            w.unit(vertical_axis.unit(), None)
        })?;
        Ok(true)
    }

    /// The geodetic datum that Esri gives to a vertical CRS for heights above
    /// an ellipsoid.
    pub(super) fn esri_height_datum(&self, crs: &VerticalCrs) -> Option<GeodeticDatum> {
        if !self.is_esri() {
            return None;
        }
        let DatumRef::Datum(datum) = crs.datum() else {
            return None;
        };
        if datum.wkt1_type() != super::datum::ELLIPSOIDAL_HEIGHT_TYPE {
            return None;
        }
        self.source()?
            .geodetic_datums_of_name(datum.properties().name(), false, None)
            .into_iter()
            .next()
    }
}
