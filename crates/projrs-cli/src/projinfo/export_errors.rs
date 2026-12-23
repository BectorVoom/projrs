// Upstream: PROJ/src/iso19111/crs.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp
// Upstream: PROJ/src/iso19111/operation/concatenatedoperation.cpp

//! Upstream's texts for an object that a WKT version cannot hold.

use projrs::projrs_core::conversion::CoordinateOperation;
use projrs::projrs_core::crs::Crs;
use projrs::projrs_core::user_input::UserObject;
use projrs::projrs_core::wkt::WktVersion;
use projrs::projrs_core::{CoreError, ExportProblem};

/// The message for an error, which is the library's where upstream has none
/// of its own.
pub(super) fn wkt(object: &UserObject, version: WktVersion, error: &CoreError) -> String {
    let CoreError::CannotExport { problem } = error else {
        return error.to_string();
    };
    let is_esri = version == WktVersion::Wkt1Esri;
    match problem {
        ExportProblem::GeocentricInEsriWkt => {
            "Geocentric CRS not supported in WKT1_ESRI".to_owned()
        }
        ExportProblem::Geographic3d if is_esri => {
            "Cannot export this Geographic 3D CRS in WKT1_ESRI".to_owned()
        }
        ExportProblem::Geographic3d => "WKT1 does not support Geographic 3D CRS.".to_owned(),
        ExportProblem::UnsupportedMethod { name } => {
            format!("Unsupported conversion method: {name}")
        }
        ExportProblem::Projected3d => {
            "Projected 3D CRS can only be exported since WKT2:2019".to_owned()
        }
        ExportProblem::UnsuitableHub => {
            "Cannot export BoundCRS with non-WGS 84 hub CRS in WKT1".to_owned()
        }
        ExportProblem::NoTowgs84 => {
            "Transformation cannot be formatted as WKT1 TOWGS84 parameters".to_owned()
        }
        ExportProblem::NeedsWkt2 | ExportProblem::NeedsWkt2_2019 => {
            needs_wkt2(object, *problem).unwrap_or_else(|| error.to_string())
        }
        _ => error.to_string(),
    }
}

fn needs_wkt2(object: &UserObject, problem: ExportProblem) -> Option<String> {
    let since_2019 = problem == ExportProblem::NeedsWkt2_2019;
    let (name, since_2019) = match object {
        UserObject::CoordinateMetadata(_) => {
            return Some("CoordinateMetadata can only be exported since WKT2:2019".to_owned());
        }
        UserObject::Transformation(_) => ("Transformation", false),
        UserObject::Operation(operation) => ("Transformation", is_concatenated(operation)),
        UserObject::Crs(crs) => match crs {
            Crs::DerivedProjected(_) => ("DerivedProjectedCRS", true),
            Crs::Temporal(_) => ("TemporalCRS", since_2019),
            Crs::Parametric(_) => ("ParametricCRS", since_2019),
            Crs::Geodetic(crs) if crs.base().is_some() && crs.is_geographic() => {
                ("DerivedGeographicCRS", since_2019)
            }
            Crs::Geodetic(crs) if crs.base().is_some() => ("DerivedGeodeticCRS", since_2019),
            Crs::Vertical(crs) if crs.base().is_some() => ("DerivedVerticalCRS", since_2019),
            _ => return None,
        },
        _ => return None,
    };
    let year = if since_2019 { ":2019" } else { "" };
    Some(format!("{name} can only be exported to WKT2{year}"))
}

fn is_concatenated(operation: &CoordinateOperation) -> bool {
    match operation {
        CoordinateOperation::Concatenated(_) => true,
        CoordinateOperation::Inverse(forward) => is_concatenated(forward),
        _ => false,
    }
}
