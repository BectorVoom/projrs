//! Reads the WKT, PROJJSON, and PROJ strings in upstream's unit tests and compares what is
//! written with upstream's results.
//!
//! The samples come from `cargo xtask gen-reference`. The full texts of upstream
//! are then in `target/reference-build/text`.

#![allow(clippy::unwrap_used)]

use std::fmt::Write as _;
use std::path::Path;

use projrs_core::conversion::{CoordinateOperation, Transformation};
use projrs_core::parse_error::ParseErrorKind;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::projjson::{ProjJsonExport, ProjJsonObject, ProjJsonOptions, ProjJsonReader};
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
}

fn expected_difference(text: &str) -> Option<Difference> {
    let has_keyword = |keyword: &str| text.trim_start().starts_with(keyword);
    // Upstream has its own kind for an operation that is only a PROJ string.
    if has_keyword("CONVERSION") && text.contains("PROJ-based operation method") {
        return Some(Difference::OtherKind);
    }
    if is_proj_string(text) {
        // Upstream reads a string that is no CRS as an operation.
        let error = ProjStringReader::new().read(text).err()?;
        let is_operation = error.kind() == ParseErrorKind::NeedsCatalogOrOperation;
        return (is_operation && !text.contains("init=")).then_some(Difference::OtherKind);
    }
    let later_kinds = ["ConcatenatedOperation", "CoordinateMetadata"];
    if text.starts_with('{') && later_kinds.iter().any(|kind| text.contains(kind)) {
        return Some(Difference::OtherKind);
    }
    None
}

/// Writes an object in every format. `None` stands for an object that the format
/// cannot hold.
fn write(object: &(impl WktExport + ProjJsonExport)) -> Vec<Option<String>> {
    let mut texts = write_wkt(object);
    texts.push(Some(write_json(object)));
    texts
}

fn write_operation(operation: &CoordinateOperation) -> Vec<Option<String>> {
    let mut texts = write_wkt(operation);
    let options = ProjJsonOptions::new().with_multi_line(false);
    texts.push(operation.to_projjson(&options).ok());
    texts
}

fn write_point_motion(motion: &Transformation) -> Vec<Option<String>> {
    write_operation(&CoordinateOperation::PointMotion(motion.clone()))
}

fn write_wkt(object: &impl WktExport) -> Vec<Option<String>> {
    let options = |version: &WktVersion| WktOptions::new(*version).with_multi_line(false);
    VERSIONS
        .iter()
        .map(|version| object.to_wkt(&options(version)).ok())
        .collect()
}

fn write_json(object: &impl ProjJsonExport) -> String {
    object.to_projjson(&ProjJsonOptions::new().with_multi_line(false))
}

fn is_proj_string(text: &str) -> bool {
    !text.contains(['[', '{'])
}

/// Reads a text and writes it in every format.
fn convert(text: &str) -> Option<Vec<Option<String>>> {
    if is_proj_string(text) {
        return Some(write(&ProjStringReader::new().read(text).ok()?.value));
    }
    if !text.trim_start().starts_with('{') {
        let reader = WktReader::new().with_strict(false);
        return Some(write_wkt_object(&reader.read(text).ok()?.value));
    }
    Some(match ProjJsonReader::new().read(text).ok()?.value {
        ProjJsonObject::Crs(object) => write(&object),
        ProjJsonObject::Datum(object) => write(&object),
        ProjJsonObject::DatumEnsemble(object) => write(&object),
        ProjJsonObject::Ellipsoid(object) => write(&object),
        ProjJsonObject::PrimeMeridian(object) => write(&object),
        ProjJsonObject::CoordinateSystem(object) => write(&object),
        ProjJsonObject::Axis(object) => write(&object),
        ProjJsonObject::Conversion(object) => write(&object),
        ProjJsonObject::Transformation(object) => write(&object),
        ProjJsonObject::PointMotion(motion) => write_point_motion(&motion),
        ProjJsonObject::InverseConversion(operation) => write_operation(&operation),
        ProjJsonObject::ConcatenatedOperation(chain) => {
            write_operation(&CoordinateOperation::Concatenated(chain))
        }
        _ => return None,
    })
}

fn write_wkt_object(object: &WktObject) -> Vec<Option<String>> {
    match object {
        WktObject::Crs(object) => write(object),
        WktObject::Datum(object) => write(object),
        WktObject::DatumEnsemble(object) => write(object),
        WktObject::Ellipsoid(object) => write(object),
        WktObject::Conversion(object) => write(object),
        WktObject::Transformation(object) => write(object),
        WktObject::PointMotion(motion) => write_point_motion(motion),
        WktObject::Identifier(object) => write(object),
        WktObject::InverseConversion(operation) => write_operation(operation),
        WktObject::ConcatenatedOperation(chain) => {
            write_operation(&CoordinateOperation::Concatenated(chain.clone()))
        }
        _ => Vec::new(),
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
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/reference/text");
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
// Upstream: test_io.cpp json_import.axis_with_invalid_maximum_value
// Upstream: test_io.cpp json_import.axis_with_invalid_minimum_value
// Upstream: test_io.cpp json_import.axis_with_invalid_range_meaning_number
// Upstream: test_io.cpp json_import.axis_with_invalid_range_meaning_str
// Upstream: test_io.cpp json_import.axis_with_meridian
// Upstream: test_io.cpp json_import.axis_with_meridian_with_unit
// Upstream: test_io.cpp json_import.axis_with_minimum_value_maximum_value_range_meaning
// Upstream: test_io.cpp json_import.bound_crs
// Upstream: test_io.cpp json_import.bound_crs_with_name_and_usage
// Upstream: test_io.cpp json_import.bound_crs_with_source_crs_in_transformation
// Upstream: test_io.cpp json_import.compound_crs
// Upstream: test_io.cpp json_import.conversion_utm_zone_south_wrong_id
// Upstream: test_io.cpp json_import.datum_ensemble_without_ellipsoid
// Upstream: test_io.cpp json_import.derived_engineering_crs
// Upstream: test_io.cpp json_import.derived_geodetic_crs
// Upstream: test_io.cpp json_import.derived_geographic_crs
// Upstream: test_io.cpp json_import.derived_parametric_crs
// Upstream: test_io.cpp json_import.derived_projected_crs
// Upstream: test_io.cpp json_import.derived_temporal_crs
// Upstream: test_io.cpp json_import.derived_vertical_crs
// Upstream: test_io.cpp json_import.derived_vertical_crs_EPSG_code_for_horizontal_CRS
// Upstream: test_io.cpp json_import.dynamic_geodetic_reference_frame_with_implicit_prime_meridian
// Upstream: test_io.cpp json_import.dynamic_vertical_reference_frame
// Upstream: test_io.cpp json_import.ellipsoid_errors
// Upstream: test_io.cpp json_import.ellipsoid_flattened_sphere
// Upstream: test_io.cpp json_import.ellipsoid_major_minor_custom_unit
// Upstream: test_io.cpp json_import.ellipsoid_sphere
// Upstream: test_io.cpp json_import.engineering_crs
// Upstream: test_io.cpp json_import.engineering_crs_affine_CS
// Upstream: test_io.cpp json_import.ensemble_without_members_no_db
// Upstream: test_io.cpp json_import.geocentric_crs
// Upstream: test_io.cpp json_import.geodetic_reference_frame_errors
// Upstream: test_io.cpp json_import.geodetic_reference_frame_with_anchor_epoch
// Upstream: test_io.cpp json_import.geodetic_reference_frame_with_explicit_prime_meridian
// Upstream: test_io.cpp json_import.geodetic_reference_frame_with_implicit_prime_meridian
// Upstream: test_io.cpp json_import.geodetic_reference_frame_with_invalid_anchor_epoch
// Upstream: test_io.cpp json_import.geographic_crs
// Upstream: test_io.cpp json_import.geographic_crs_errors
// Upstream: test_io.cpp json_import.geographic_crs_with_datum_ensemble
// Upstream: test_io.cpp json_import.geographic_crs_with_deformation_models
// Upstream: test_io.cpp json_import.id
// Upstream: test_io.cpp json_import.id_code_string_version_double
// Upstream: test_io.cpp json_import.id_code_string_version_string
// Upstream: test_io.cpp json_import.invalid_bbox
// Upstream: test_io.cpp json_import.multiple_ids
// Upstream: test_io.cpp json_import.parametric_crs
// Upstream: test_io.cpp json_import.prime_meridian
// Upstream: test_io.cpp json_import.prime_meridian_errors
// Upstream: test_io.cpp json_import.projected_crs
// Upstream: test_io.cpp json_import.projected_crs_with_geocentric_base
// Upstream: test_io.cpp json_import.several_usages
// Upstream: test_io.cpp json_import.spherical_planetocentric
// Upstream: test_io.cpp json_import.temporal_crs
// Upstream: test_io.cpp json_import.temporal_extent
// Upstream: test_io.cpp json_import.transformation
// Upstream: test_io.cpp json_import.vertical_crs
// Upstream: test_io.cpp json_import.vertical_crs_with_datum_ensemble
// Upstream: test_io.cpp json_import.vertical_crs_with_deformation_models
// Upstream: test_io.cpp json_import.vertical_crs_with_geoid_model
// Upstream: test_io.cpp json_import.vertical_crs_with_geoid_model_and_interpolation_crs
// Upstream: test_io.cpp json_import.vertical_crs_with_geoid_models
// Upstream: test_io.cpp json_import.vertical_extent
// Upstream: test_io.cpp json_import.vertical_extent_with_unit
// Upstream: test_io.cpp json_import.vertical_reference_frame_with_anchor_epoch
#[test]
fn samples_are_written_as_upstream_writes_them() {
    let samples = samples();
    assert!(samples.len() > 800);
    let mut problems = Vec::new();
    for sample in &samples {
        if expected_difference(&sample.text).is_some() {
            continue;
        }
        let texts = convert(&sample.text).unwrap_or_else(|| vec![None; sample.hashes.len()]);
        assert_eq!(texts.len(), sample.hashes.len());
        for (index, (text, hash)) in texts.iter().zip(&sample.hashes).enumerate() {
            // Some parts are left out of simplified WKT, so their text is empty.
            let text = text.as_deref().filter(|text| !text.is_empty());
            let actual = text.map_or_else(|| "-".to_owned(), short_hash);
            if actual != *hash {
                let version = VERSIONS.get(index);
                problems.push(format!(
                    "{} {version:?}\n  {}\n  {text:?}",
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
        .filter(|sample| !sample.tests.starts_with("damaged"))
    {
        let is_strict = if sample.text.starts_with('{') {
            ProjJsonReader::new().read(&sample.text).is_ok()
        } else if is_proj_string(&sample.text) {
            ProjStringReader::new().read(&sample.text).is_ok()
        } else {
            WktReader::new().read(&sample.text).is_ok()
        };
        if is_strict == sample.is_strict || expected_difference(&sample.text).is_some() {
            continue;
        }
        differences.push(sample.tests.as_str());
    }
    differences.sort_unstable();
    assert_eq!(differences, Vec::<&str>::new());
}

/// Tests with a PROJJSON text that upstream also writes in another way, such as
/// without an identifier that is not needed.
const CHANGED_JSON: &[&str] = &[
    "-",
    "-",
    "json_export.coordinate_system_id",
    "json_import.conversion_utm_zone_south_wrong_id",
    "json_import.projected_crs",
    "json_import.projected_crs_with_geocentric_base",
    "operation.compoundCRS_to_PROJJSON_with_non_metre_height",
    "operation.compoundCRS_to_PROJJSON_with_non_metre_height",
];

#[test]
fn projjson_is_written_with_the_same_layout() {
    let samples = samples();
    let mut changed = Vec::new();
    let mut count = 0;
    for sample in &samples {
        if !sample.text.starts_with('{') || sample.tests.starts_with("damaged") {
            continue;
        }
        let schema = sample.text.split("\"$schema\": \"").nth(1);
        let schema = schema.and_then(|text| text.split('"').next());
        let options = ProjJsonOptions::new().with_schema(schema.unwrap_or_default());
        let Ok(outcome) = ProjJsonReader::new().read(&sample.text) else {
            continue;
        };
        count += 1;
        if write_json_with(&outcome.value, &options) != sample.text {
            changed.push(sample.tests.as_str());
        }
    }
    assert!(count > 50, "{count}");
    changed.sort_unstable();
    assert_eq!(changed, CHANGED_JSON);
}

fn write_json_with(object: &ProjJsonObject, options: &ProjJsonOptions) -> String {
    match object {
        ProjJsonObject::Crs(object) => object.to_projjson(options),
        ProjJsonObject::Datum(object) => object.to_projjson(options),
        ProjJsonObject::DatumEnsemble(object) => object.to_projjson(options),
        ProjJsonObject::Ellipsoid(object) => object.to_projjson(options),
        ProjJsonObject::PrimeMeridian(object) => object.to_projjson(options),
        ProjJsonObject::CoordinateSystem(object) => object.to_projjson(options),
        ProjJsonObject::Axis(object) => object.to_projjson(options),
        ProjJsonObject::Conversion(object) => object.to_projjson(options),
        ProjJsonObject::Transformation(object) => object.to_projjson(options),
        ProjJsonObject::PointMotion(motion) => CoordinateOperation::PointMotion(motion.clone())
            .to_projjson(options)
            .unwrap_or_default(),
        ProjJsonObject::ConcatenatedOperation(chain) => {
            CoordinateOperation::Concatenated(chain.clone())
                .to_projjson(options)
                .unwrap_or_default()
        }
        ProjJsonObject::InverseConversion(operation) => {
            operation.to_projjson(options).unwrap_or_default()
        }
        _ => String::new(),
    }
}
