// Upstream: PROJ/src/wkt2_grammar.y
// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/iso19111/datum.cpp

//! What a format cannot hold. Each limit is upstream's too.

use projrs_core::conversion::{Conversion, ParameterValue};
use projrs_core::coordinate_system::{AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{Crs, DatumRef, GeodeticCrs};

/// Returns whether upstream's writer can make a WKT 2 text of the CRS that its
/// own grammar (`wkt2_grammar.y`) refuses. Such a text is read without the
/// strict check. These are:
///
/// - an identifier after the unit of an axis,
/// - a parameter of a conversion with a text as its value,
/// - a `USAGE` with only a `SCOPE`,
/// - an identifier with a version and a URI but no citation,
/// - a range in an axis that points north, south, or around,
/// - a range in an axis of a `BASEPROJCRS`,
/// - an ensemble in the base of a derived vertical CRS.
pub fn is_outside_grammar(crs: &Crs, text: &str) -> bool {
    let debug = format!("{crs:?}");
    let has_ensemble_base = text.split_once("BASEVERTCRS").is_some_and(|(_, rest)| {
        let base = rest.split("DERIVINGCONVERSION").next();
        base.is_some_and(|base| base.contains("ENSEMBLE["))
    });
    let has_ranged_base = matches!(crs, Crs::DerivedProjected(crs)
        if crs.base().coordinate_system().axes().iter()
            .any(|axis| axis.minimum().is_some() || axis.maximum().is_some()));
    let has_odd_axis = all_systems(crs)
        .iter()
        .flat_map(CoordinateSystem::axes)
        .any(|axis| {
            let is_turning = matches!(
                axis.direction(),
                AxisDirection::North
                    | AxisDirection::South
                    | AxisDirection::Clockwise
                    | AxisDirection::CounterClockwise
            );
            let has_range = axis.minimum().is_some() || axis.maximum().is_some();
            !axis.properties().identifiers().is_empty() || is_turning && has_range
        });
    has_ensemble_base
        || has_ranged_base
        || has_odd_axis
        || debug.contains("value: Text(")
        || debug.contains("domain_of_validity: None")
        || has_version_and_uri_only(&debug)
}

/// Looks at the debug text, which has every identifier. A citation or a text
/// may hold a brace, so each part ends where the next identifier starts.
fn has_version_and_uri_only(debug: &str) -> bool {
    debug.split("Identifier { code:").skip(1).any(|id| {
        let fields = id.split_once("version: ").map_or("", |(_, rest)| rest);
        fields.starts_with("Some")
            && fields.contains("authority: None, description: None, uri: Some")
    })
}

fn all_systems(crs: &Crs) -> Vec<CoordinateSystem> {
    match crs {
        Crs::Compound(crs) => crs
            .components()
            .iter()
            .flat_map(|c| all_systems(c))
            .collect(),
        Crs::Bound(crs) => {
            let mut systems = all_systems(crs.base());
            systems.extend(all_systems(crs.hub()));
            systems
        }
        _ => crs.coordinate_system().cloned().into_iter().collect(),
    }
}

/// WKT 2:2015 has one temporal coordinate system and no `CALENDAR`. With the
/// unit in the axis, it is read as a `DateTime` one, in upstream too
/// (`io.cpp`, `buildCS`). The texts still have to be equal.
pub fn loses_temporal(crs: &Crs) -> bool {
    match crs {
        Crs::Temporal(crs) => {
            crs.coordinate_system().kind() != CoordinateSystemKind::TemporalDateTime
                || crs.datum().calendar() != "proleptic Gregorian"
        }
        Crs::Compound(crs) => crs.components().iter().any(|c| loses_temporal(c)),
        _ => false,
    }
}

/// PROJJSON has no place for a text or a file in a conversion, only in a
/// transformation. It also gives a datum ensemble no prime meridian
/// (`datum.cpp`, `DatumEnsemble::_exportToJSON`).
pub fn holds_projjson(crs: &Crs) -> bool {
    !has_ensemble_off_greenwich(crs)
        && conversions(crs).iter().all(|conversion| {
            conversion.values().iter().all(|value| {
                matches!(
                    value.value,
                    ParameterValue::Measure(_) | ParameterValue::Integer(_)
                )
            })
        })
}

fn has_ensemble_off_greenwich(crs: &Crs) -> bool {
    let is_off = |crs: &GeodeticCrs| match crs.datum() {
        DatumRef::Ensemble(_) => {
            crs.prime_meridian().properties().name() != "Greenwich"
                || crs.prime_meridian().longitude().si_value() != 0.0
        }
        DatumRef::Datum(_) => false,
    };
    match crs {
        Crs::Geodetic(crs) => is_off(crs),
        Crs::Projected(crs) => is_off(crs.base()),
        Crs::DerivedProjected(crs) => is_off(crs.base().base()),
        Crs::Compound(crs) => crs
            .components()
            .iter()
            .any(|c| has_ensemble_off_greenwich(c)),
        Crs::Bound(crs) => {
            has_ensemble_off_greenwich(crs.base()) || has_ensemble_off_greenwich(crs.hub())
        }
        _ => false,
    }
}

fn conversions(crs: &Crs) -> Vec<&Conversion> {
    let mut found = Vec::new();
    match crs {
        Crs::Geodetic(crs) => found.extend(crs.conversion().map(|c| &**c)),
        Crs::Projected(crs) => found.push(&**crs.conversion()),
        Crs::DerivedProjected(crs) => {
            found.push(&**crs.conversion());
            found.push(&**crs.base().conversion());
        }
        Crs::Vertical(crs) => found.extend(crs.conversion().map(|c| &**c)),
        Crs::Temporal(crs) => found.extend(crs.conversion().map(|c| &**c)),
        Crs::Engineering(crs) => found.extend(crs.conversion().map(|c| &**c)),
        Crs::Parametric(crs) => found.extend(crs.conversion().map(|c| &**c)),
        Crs::Compound(crs) => found.extend(crs.components().iter().flat_map(|c| conversions(c))),
        Crs::Bound(crs) => {
            found.extend(conversions(crs.base()));
            found.extend(conversions(crs.hub()));
        }
    }
    found
}

/// A compound CRS of parts without a form in PROJ is written as nothing, and a
/// scale below 1e-8 as 0, which no reader takes. Upstream does both.
pub fn is_unreadable_proj_string(text: &str) -> bool {
    text.starts_with("+no_defs") || text.contains(" +k=0 ") || text.contains(" +k_0=0 ")
}

/// Returns whether a failure to read a WKT 1 text is one that upstream has too:
/// an axis list with a unit without a name, as `LOCAL_CS` has it for axes
/// without a unit, and Esri's `1E-06.0` for a number with an exponent.
pub fn is_unreadable_wkt1(text: &str) -> bool {
    text.contains("LOCAL_CS[") && text.contains("UNIT[\"\",")
        || text
            .split("E-")
            .chain(text.split("E+"))
            .skip(1)
            .any(|rest| {
                rest.trim_start_matches(|c: char| c.is_ascii_digit())
                    .starts_with(".0")
            })
}

/// Returns whether readers take a text of GDAL's form for Esri's, because a
/// datum name starts with `D_` (`io.cpp`, `buildGeodeticReferenceFrame`). Then
/// the second text has other names and may lose parameters, in upstream too.
pub fn is_taken_for_esri(text: &str) -> bool {
    text.contains("DATUM[\"D_") && !text.contains("GEOGCS[\"GCS_")
}
