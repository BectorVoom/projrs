//! Reads the WKT in upstream's unit tests and compares what is written with
//! upstream's results.
//!
//! The samples come from `cargo xtask gen-reference`. The full texts of upstream
//! are then in `target/reference-build/wkt`.

#![allow(clippy::unwrap_used)]

use std::fmt::Write as _;
use std::path::Path;

use projrs_core::CoreError;
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};
use sha2::{Digest, Sha256};

const VERSIONS: [WktVersion; 6] = [
    WktVersion::Wkt2_2015,
    WktVersion::Wkt2_2015Simplified,
    WktVersion::Wkt2_2019,
    WktVersion::Wkt2_2019Simplified,
    WktVersion::Wkt1Gdal,
    WktVersion::Wkt1Esri,
];

/// Why a sample gives another result than upstream.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Difference {
    /// The object has a kind that does not exist yet.
    OtherKind,
    /// A PROJ string inside the WKT is not read or written yet.
    ProjString,
}

/// Tests with a text that only upstream's strict reader refuses. It checks the
/// order and number of all nodes in a second step.
const ONLY_UPSTREAM_REFUSES: &[&str] = &[
    "-",
    "-",
    "-",
    "-",
    "-",
    "a geoid in the name and in a node",
    "crs.EPSG_4979_as_WKT1_GDAL_with_axis_not_strict_mode",
    "crs.crs_alterCSLinearUnit",
    "crs.projectedCRS_3D_is_WKT1_equivalent_to_WKT2",
    "crs.projectedCRS_identify_wrong_auth_name_case",
    "crs.temporalCountCRSWithoutConvFactor_WKT2_2019",
    "feet with few digits",
    "operation.webmerc_import_from_broken_esri_WGS_84_Pseudo_Mercator",
    "wkt_parse.LOCAL_CS_short",
];

fn expected_difference(text: &str) -> Option<Difference> {
    let has_keyword = |keyword: &str| text.trim_start().starts_with(keyword);
    if has_keyword("CONCATENATEDOPERATION") || has_keyword("POINTMOTIONOPERATION") {
        return Some(Difference::OtherKind);
    }
    let has_proj_string = [
        "\"custom_proj4\"",
        "+proj=ob_tran",
        "PROJ-based operation method",
    ];
    has_proj_string
        .iter()
        .any(|part| text.contains(part))
        .then_some(Difference::ProjString)
}

fn write(object: &WktObject, options: &WktOptions) -> Result<String, CoreError> {
    match object {
        WktObject::Crs(object) => object.to_wkt(options),
        WktObject::Datum(object) => object.to_wkt(options),
        WktObject::DatumEnsemble(object) => object.to_wkt(options),
        WktObject::Ellipsoid(object) => object.to_wkt(options),
        WktObject::Conversion(object) => object.to_wkt(options),
        WktObject::Transformation(object) => object.to_wkt(options),
        WktObject::Identifier(object) => object.to_wkt(options),
        _ => Ok(String::new()),
    }
}

fn short_hash(text: &str) -> String {
    let mut hash = String::new();
    for byte in Sha256::digest(text).iter().take(8) {
        write!(hash, "{byte:02x}").unwrap();
    }
    hash
}

struct Sample {
    tests: String,
    text: String,
    is_strict: bool,
    hashes: Vec<String>,
}

fn samples() -> Vec<Sample> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/reference/wkt");
    let mut samples = Vec::new();
    for entry in std::fs::read_dir(directory).unwrap() {
        let content = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let mut lines = content
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        while let Some(tests) = lines.next() {
            let text = lines.next().unwrap();
            let mut results = lines.next().unwrap().split(' ');
            samples.push(Sample {
                tests: tests.to_owned(),
                text: unescape(text),
                is_strict: results.next() == Some("1"),
                hashes: results.map(str::to_owned).collect(),
            });
        }
    }
    samples
}

fn unescape(text: &str) -> String {
    let mut result = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        result.push(match character {
            '\\' => match characters.next() {
                Some('n') => '\n',
                other => other.unwrap(),
            },
            other => other,
        });
    }
    result
}

// The samples contain every text of these tests, and upstream's answers show what
// the tests check.
// Upstream: test_io.cpp wkt_parse.sphere
// Upstream: test_io.cpp wkt_parse.datum_with_ANCHOR
// Upstream: test_io.cpp wkt_parse.datum_with_ANCHOREPOCH
// Upstream: test_io.cpp wkt_parse.datum_with_invalid_ANCHOREPOCH
// Upstream: test_io.cpp wkt_parse.datum_with_invalid_ANCHOREPOCH_too_many_children
// Upstream: test_io.cpp wkt_parse.datum_with_pm
// Upstream: test_io.cpp wkt_parse.datum_no_pm_not_earth
// Upstream: test_io.cpp wkt_parse.dynamic_geodetic_reference_frame
// Upstream: test_io.cpp wkt_parse.dynamic_geodetic_reference_frame_with_model
// Upstream: test_io.cpp wkt_parse.dynamic_geodetic_reference_frame_with_velocitygrid
// Upstream: test_io.cpp wkt_parse.geogcrs_with_ensemble
// Upstream: test_io.cpp wkt_parse.invalid_geogcrs_with_ensemble
// Upstream: test_io.cpp wkt_parse.ensemble_without_members_no_db
// Upstream: test_io.cpp wkt_parse.wkt1_EPSG_4326
// Upstream: test_io.cpp wkt_parse.wkt1_EPSG_4807_grad_mess
// Upstream: test_io.cpp wkt_parse.wkt2_epsg_org_EPSG_4901_PRIMEM_weird_sexagesimal_DMS
// Upstream: test_io.cpp wkt_parse.wkt1_geographic_epsg_org_api_4326
// Upstream: test_io.cpp wkt_parse.wkt1_geographic_epsg_org_api_4258
// Upstream: test_io.cpp wkt_parse.wkt1_geographic_missing_unit_and_axis
// Upstream: test_io.cpp wkt_parse.wkt1_geocentric_missing_unit_and_axis
// Upstream: test_io.cpp wkt_parse.wkt1_non_conformant_inf_inverse_flattening
// Upstream: test_io.cpp wkt_parse.wkt1_esri_GCS_unknown_D_unknown
// Upstream: test_io.cpp wkt_parse.wkt1_esri_GCS_unknown_D_Unknown_based_on_WGS_84_ellipsoid
// Upstream: test_io.cpp wkt_parse.wkt2_simplified_EPSG_4326
// Upstream: test_io.cpp wkt_parse.wkt2_GEODETICDATUM
// Upstream: test_io.cpp wkt_parse.wkt2_TRF
// Upstream: test_io.cpp wkt_parse.wkt2_EPSG_4979
// Upstream: test_io.cpp wkt_parse.wkt2_spherical_planetocentric
// Upstream: test_io.cpp wkt_parse.wkt2_geocentric
// Upstream: test_io.cpp wkt_parse.wkt2_simplified_geocentric
// Upstream: test_io.cpp wkt_parse.wkt1_geocentric
// Upstream: test_io.cpp wkt_parse.wkt1_geocentric_with_z_OTHER
// Upstream: test_io.cpp wkt_parse.wkt2_geocentric_DEFININGTRANSFORMATION
// Upstream: test_io.cpp wkt_parse.wkt1_projected_no_axis
// Upstream: test_io.cpp wkt_parse.wkt1_projected_missing_unit_and_axis
// Upstream: test_io.cpp wkt_parse.wkt1_Mercator_1SP_with_latitude_origin_0
// Upstream: test_io.cpp wkt_parse.wkt1_polar_stereographic_latitude_of_origin_minus_70
// Upstream: test_io.cpp wkt_parse.wkt1_hotine_oblique_mercator_without_rectified_grid_angle
// Upstream: test_io.cpp wkt_parse.wkt1_hotine_oblique_mercator_with_rectified_grid_angle
// Upstream: test_io.cpp wkt_parse.wkt1_hotine_oblique_mercator_azimuth_center_with_rectified_grid_angle
// Upstream: test_io.cpp wkt_parse.wkt2_projected
// Upstream: test_io.cpp wkt_parse.wkt2_2019_projected_with_id_in_basegeodcrs
// Upstream: test_io.cpp wkt_parse.wkt2_2019_projected_no_id_but_id_in_basegeodcrs
// Upstream: test_io.cpp wkt_parse.wkt2_2019_simplified_projected
// Upstream: test_io.cpp wkt_parse.cs_with_MERIDIAN
// Upstream: test_io.cpp wkt_parse.cs_with_multiple_ID
// Upstream: test_io.cpp wkt_parse.cs_with_invalid_AXISMINVAL_string
// Upstream: test_io.cpp wkt_parse.cs_with_invalid_AXISMINVAL_too_many_children
// Upstream: test_io.cpp wkt_parse.cs_with_invalid_AXISMAXVAL_string
// Upstream: test_io.cpp wkt_parse.cs_with_invalid_AXISMAXVAL_too_many_children
// Upstream: test_io.cpp wkt_parse.cs_with_invalid_RANGEMEANING
// Upstream: test_io.cpp wkt_parse.cs_with_invalid_RANGEMEANING_too_many_children
// Upstream: test_io.cpp wkt_parse.vertcrs_WKT2
// Upstream: test_io.cpp wkt_parse.vertcrs_VRF_WKT2
// Upstream: test_io.cpp wkt_parse.vertcrs_with_GEOIDMODEL
// Upstream: test_io.cpp wkt_parse.vertcrs_WKT1_GDAL
// Upstream: test_io.cpp wkt_parse.vertcrs_WKT1_GDAL_minimum
// Upstream: test_io.cpp wkt_parse.vertcrs_WKT1_GDAL_missing_unit_and_axis
// Upstream: test_io.cpp wkt_parse.vertcrs_WKT1_GDAl_missing_unit_with_axis
// Upstream: test_io.cpp wkt_parse.VERTCS_WKT1_ESRI
// Upstream: test_io.cpp wkt_parse.VERTCS_WKT1_ESRI_down
// Upstream: test_io.cpp wkt_parse.vertcrs_WKT1_LAS_ftUS
// Upstream: test_io.cpp wkt_parse.vertcrs_WKT1_LAS_metre
// Upstream: test_io.cpp wkt_parse.compoundcrs_WKT1_LAS_only_geoid_name
// Upstream: test_io.cpp wkt_parse.dynamic_vertical_reference_frame
// Upstream: test_io.cpp wkt_parse.vertcrs_with_ensemble
// Upstream: test_io.cpp wkt_parse.vdatum_with_ANCHOR
// Upstream: test_io.cpp wkt_parse.vdatum_with_ANCHOREPOCH
// Upstream: test_io.cpp wkt_parse.engineeringCRS_WKT2_affine_CS
// Upstream: test_io.cpp wkt_parse.COMPOUNDCRS
// Upstream: test_io.cpp wkt_parse.COMPOUNDCRS_spatio_parametric_2015
// Upstream: test_io.cpp wkt_parse.COMPOUNDCRS_spatio_parametric_2019
// Upstream: test_io.cpp wkt_parse.COMPOUNDCRS_spatio_temporal_2015
// Upstream: test_io.cpp wkt_parse.COMPOUNDCRS_spatio_temporal_2019
// Upstream: test_io.cpp wkt_parse.COMPD_CS
// Upstream: test_io.cpp wkt_parse.COMPD_CS_non_conformant_horizontal_plus_horizontal_as_in_LAS
// Upstream: test_io.cpp wkt_parse.conversion_utm_zone_south_wrong_id
// Upstream: test_io.cpp wkt_parse.boundcrs_of_verticalcrs_to_geog3Dcrs
// Upstream: test_io.cpp wkt_parse.WKT1_VERT_DATUM_EXTENSION
// Upstream: test_io.cpp wkt_parse.WKT1_VERT_DATUM_EXTENSION_units_ftUS
// Upstream: test_io.cpp wkt_parse.WKT1_COMPD_CS_VERT_DATUM_EXTENSION
// Upstream: test_io.cpp wkt_parse.WKT1_DATUM_EXTENSION
// Upstream: test_io.cpp wkt_parse.DerivedGeographicCRS_WKT2
// Upstream: test_io.cpp wkt_parse.DerivedGeographicCRS_WKT2_2019
// Upstream: test_io.cpp wkt_parse.DerivedGeodeticCRS
// Upstream: test_io.cpp wkt_parse.DerivedGeodeticCRS_where_base_is_geocentric
// Upstream: test_io.cpp wkt_parse.DerivedProjectedCRS
// Upstream: test_io.cpp wkt_parse.DerivedProjectedCRS_ordinal
// Upstream: test_io.cpp wkt_parse.TemporalDatum
// Upstream: test_io.cpp wkt_parse.TemporalDatum_no_calendar
// Upstream: test_io.cpp wkt_parse.dateTimeTemporalCRS_WKT2_2015
// Upstream: test_io.cpp wkt_parse.dateTimeTemporalCRS_WKT2_2019
// Upstream: test_io.cpp wkt_parse.temporalCountCRSWithConvFactor_WKT2_2019
// Upstream: test_io.cpp wkt_parse.temporalCountCRSWithoutConvFactor_WKT2_2019
// Upstream: test_io.cpp wkt_parse.temporalMeasureCRS_WKT2_2015
// Upstream: test_io.cpp wkt_parse.temporalMeasureCRSWithoutConvFactor_WKT2_2019
// Upstream: test_io.cpp wkt_parse.EDATUM
// Upstream: test_io.cpp wkt_parse.ENGINEERINGDATUM
// Upstream: test_io.cpp wkt_parse.ENGCRS
// Upstream: test_io.cpp wkt_parse.ENGINEERINGCRS
// Upstream: test_io.cpp wkt_parse.ENGCRS_unknown_unit
// Upstream: test_io.cpp wkt_parse.LOCAL_CS_short
// Upstream: test_io.cpp wkt_parse.LOCAL_CS_long_one_axis
// Upstream: test_io.cpp wkt_parse.LOCAL_CS_long_two_axis
// Upstream: test_io.cpp wkt_parse.LOCAL_CS_long_three_axis
// Upstream: test_io.cpp wkt_parse.PDATUM
// Upstream: test_io.cpp wkt_parse.PARAMETRICDATUM
// Upstream: test_io.cpp wkt_parse.PARAMETRICCRS
// Upstream: test_io.cpp wkt_parse.PARAMETRICCRS_PARAMETRICDATUM
// Upstream: test_io.cpp wkt_parse.DerivedVerticalCRS
// Upstream: test_io.cpp wkt_parse.DerivedEngineeringCRS
// Upstream: test_io.cpp wkt_parse.DerivedParametricCRS
// Upstream: test_io.cpp wkt_parse.DerivedTemporalCRS
// Upstream: test_io.cpp wkt_parse.ensemble
// Upstream: test_io.cpp wkt_parse.ensemble_vdatum
// Upstream: test_io.cpp wkt_parse.esri_geogcs_datum_spheroid_name_hardcoded_substitution
// Upstream: test_io.cpp wkt_parse.wkt1_esri_case_insensitive_names
// Upstream: test_io.cpp wkt_parse.wkt1_esri_non_expected_param_name
// Upstream: test_io.cpp wkt_parse.invalid
// Upstream: test_io.cpp wkt_parse.invalid_SPHEROID
// Upstream: test_io.cpp wkt_parse.invalid_DATUM
// Upstream: test_io.cpp wkt_parse.invalid_ENSEMBLE
// Upstream: test_io.cpp wkt_parse.invalid_BBOX
// Upstream: test_io.cpp wkt_parse.invalid_GEOGCS
// Upstream: test_io.cpp wkt_parse.invalid_GEOCCS
// Upstream: test_io.cpp wkt_parse.invalid_CS_of_GEOGRAPHICCRS
// Upstream: test_io.cpp wkt_parse.invalid_VERTCRS
// Upstream: test_io.cpp wkt_parse.invalid_esri_VERTCS
// Upstream: test_io.cpp wkt_parse.invalid_VERT_CS
// Upstream: test_io.cpp wkt_parse.invalid_TOWGS84
// Upstream: test_io.cpp wkt_parse.invalid_DerivedGeographicCRS
// Upstream: test_io.cpp wkt_parse.invalid_TemporalCRS
// Upstream: test_io.cpp wkt_parse.invalid_EngineeingCRS
// Upstream: test_io.cpp wkt_parse.invalid_LOCAL_CS
// Upstream: test_io.cpp wkt_parse.invalid_ParametricCRS
// Upstream: test_io.cpp wkt_parse.invalid_DERIVEDPROJCRS
// Upstream: test_io.cpp wkt_parse.invalid_DerivedVerticalCRS
// Upstream: test_io.cpp wkt_parse.invalid_DerivedEngineeringCRS
// Upstream: test_io.cpp wkt_parse.invalid_DerivedParametricCRS
// Upstream: test_io.cpp wkt_parse.invalid_DerivedTemporalCRS
// Upstream: test_io.cpp wkt_parse.invalid_CoordinateMetadata
// Upstream: test_io.cpp wkt_export.precision
// Upstream: test_io.cpp wkt_export.invalid_linear_unit
// Upstream: test_io.cpp wkt_export.invalid_angular_unit
#[test]
fn samples_are_written_as_upstream_writes_them() {
    let samples = samples();
    assert!(samples.len() > 800);
    let mut problems = Vec::new();
    for sample in &samples {
        if expected_difference(&sample.text).is_some() {
            continue;
        }
        let result = WktReader::new().with_strict(false).read(&sample.text);
        for (version, hash) in VERSIONS.iter().zip(&sample.hashes) {
            let options = WktOptions::new(*version).with_multi_line(false);
            let written = match &result {
                Ok(outcome) => write(&outcome.value, &options).ok(),
                Err(_) => None,
            };
            let actual = written
                .as_deref()
                .map_or_else(|| "-".to_owned(), short_hash);
            if actual != *hash {
                problems.push(format!(
                    "{} {version:?}\n  {}\n  {written:?}",
                    sample.tests, sample.text
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn strict_reader_refuses_what_upstream_refuses() {
    let samples = samples();
    let mut differences = Vec::new();
    // The order of nodes matters in many damaged texts.
    for sample in samples
        .iter()
        .filter(|sample| sample.tests != "damaged text")
    {
        let is_strict = WktReader::new().read(&sample.text).is_ok();
        if is_strict == sample.is_strict || expected_difference(&sample.text).is_some() {
            continue;
        }
        // The only allowed difference is that upstream refuses more.
        assert!(is_strict, "{}\n{}", sample.tests, sample.text);
        differences.push(sample.tests.as_str());
    }
    differences.sort_unstable();
    assert_eq!(differences, ONLY_UPSTREAM_REFUSES);
}
