//! The PROJ strings of conversions, one row per upstream test.

#![allow(clippy::unwrap_used)]

use projrs_core::conversion::{
    Conversion, MethodMapping, OperationMethod, OperationParameter, OperationParameterValue,
    ParameterValue, codes,
};
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::WktReader;

fn deg(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn metre(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn unity(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::SCALE_UNITY)
}

fn coded(code: i32, values: Vec<Measure>) -> Conversion {
    Conversion::from_method_code(ObjectProperties::new(""), code, values).unwrap()
}

fn mapped(name: &str, values: Vec<Measure>) -> Conversion {
    let mapping = MethodMapping::from_wkt2_name(name).unwrap();
    Conversion::from_mapping(ObjectProperties::new(""), mapping, values).unwrap()
}

fn named_method(name: &str) -> OperationMethod {
    OperationMethod::new(ObjectProperties::new(name))
}

fn named_param(name: &str, value: Measure) -> OperationParameterValue {
    OperationParameterValue {
        parameter: OperationParameter::new(ObjectProperties::new(name)),
        value: ParameterValue::Measure(value),
    }
}

fn coded_param(code: i32, value: Measure) -> OperationParameterValue {
    OperationParameterValue {
        parameter: OperationParameter::from_code(code).unwrap(),
        value: ParameterValue::Measure(value),
    }
}

fn text(conversion: &Conversion) -> String {
    conversion
        .to_proj_string(&ProjStringOptions::new())
        .unwrap()
}

// Upstream: test_operation.cpp operation.utm_export
#[test]
fn utm_writes_zone_and_south() {
    let conversion = Conversion::utm(ObjectProperties::new(""), 1, false).unwrap();
    assert_eq!(text(&conversion), "+proj=utm +zone=1 +south");
}

// Upstream: test_operation.cpp operation.tmerc_export
#[test]
fn transverse_mercator_writes() {
    let conversion = coded(
        codes::METHOD_TRANSVERSE_MERCATOR,
        vec![deg(1.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=tmerc +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
    let options = ProjStringOptions::new().with_approx_tmerc(true);
    assert_eq!(
        conversion.to_proj_string(&options).unwrap(),
        "+proj=tmerc +approx +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.gstmerc_export
#[test]
fn gauss_schreiber_writes() {
    let conversion = mapped(
        "Gauss Schreiber Transverse Mercator",
        vec![deg(1.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=gstmerc +lat_0=1 +lon_0=2 +k_0=3 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.tmerc_south_oriented_export
// Partial: only the conversion errors are checked.
#[test]
fn south_oriented_tmerc_needs_zero_easting_northing() {
    let conversion = coded(
        codes::METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED,
        vec![deg(1.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}

// Upstream: test_operation.cpp operation.tped_export
#[test]
fn two_point_equidistant_writes() {
    let conversion = mapped(
        "Two Point Equidistant",
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=tpeqd +lat_1=1 +lon_1=2 +lat_2=3 +lon_2=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.tmg_export
// Partial: only the failure is checked; the reference uses other units.
#[test]
fn tunisia_grids_have_no_proj_method() {
    for name in ["Tunisia Mapping Grid", "Tunisia Mining Grid"] {
        let conversion = Conversion::new(ObjectProperties::new(""), named_method(name), vec![]);
        assert!(
            conversion
                .to_proj_string(&ProjStringOptions::new())
                .is_err()
        );
    }
}

// Upstream: test_operation.cpp operation.aea_export
#[test]
fn albers_equal_area_writes() {
    let conversion = coded(
        codes::METHOD_ALBERS_EQUAL_AREA,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=aea +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.azimuthal_equidistant_export
#[test]
fn azimuthal_equidistant_writes() {
    let conversion = coded(1125, vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)]);
    assert_eq!(
        text(&conversion),
        "+proj=aeqd +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.guam_projection_export
#[test]
fn guam_projection_writes() {
    let conversion = coded(
        codes::METHOD_GUAM_PROJECTION,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=aeqd +guam +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.bonne_export
// Partial: only the PROJ strings are checked, not the WKT.
#[test]
fn bonne_writes() {
    let conversion = coded(
        codes::METHOD_BONNE,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=bonne +lat_1=1 +lon_0=2 +x_0=3 +y_0=4"
    );
    let crs = WktReader::new()
        .read_crs(
            "PROJCS[\"unnamed\",GEOGCS[\"unnamed ellipse\",    DATUM[\"unknown\",        SPHEROID[\"unnamed\",6378137,298.257223563]],    PRIMEM[\"Greenwich\",0],    UNIT[\"degree\",0.0174532925199433]],PROJECTION[\"Bonne\"],PARAMETER[\"standard_parallel_1\",1],PARAMETER[\"central_meridian\",2],PARAMETER[\"false_easting\",3],PARAMETER[\"false_northing\",4],UNIT[\"metre\",1]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=bonne +lat_1=1 +lon_0=2 +x_0=3 +y_0=4 +ellps=WGS84 \
         +units=m +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.lambert_cylindrical_equal_area_spherical_export
#[test]
fn lambert_cylindrical_equal_area_spherical_writes() {
    let conversion = coded(
        codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA_SPHERICAL,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=cea +R_A +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.lambert_cylindrical_equal_area_export
#[test]
fn lambert_cylindrical_equal_area_writes() {
    let conversion = coded(
        codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=cea +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.lcc1sp_export
#[test]
fn lambert_conic_conformal_1sp_writes() {
    let conversion = coded(
        codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP,
        vec![deg(1.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=lcc +lat_1=1 +lat_0=1 +lon_0=2 +k_0=3 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.lcc1sp_variant_b_export
#[test]
fn lambert_conic_conformal_1sp_variant_b_repeats_latitude() {
    let conversion = coded(
        codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP_VARIANT_B,
        vec![
            deg(1.0),
            unity(2.0),
            deg(3.0),
            deg(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=lcc +lat_1=1 +k_0=2 +lat_0=3 +lon_0=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.lcc2sp_export
#[test]
fn lambert_conic_conformal_2sp_writes() {
    let conversion = coded(
        codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=lcc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.lcc2sp_michigan_export
#[test]
fn lambert_conic_conformal_2sp_michigan_writes_scale() {
    let conversion = coded(
        codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP_MICHIGAN,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            metre(5.0),
            metre(6.0),
            unity(7.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=lcc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6 +k_0=7"
    );
}

// Upstream: test_operation.cpp operation.lcc2sp_belgium_export
#[test]
fn lambert_conic_conformal_2sp_belgium_writes() {
    let conversion = coded(
        codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP_BELGIUM,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=lcc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.cassini_soldner_export
#[test]
fn cassini_soldner_writes() {
    let conversion = coded(9806, vec![deg(1.0), deg(2.0), metre(4.0), metre(5.0)]);
    assert_eq!(
        text(&conversion),
        "+proj=cass +lat_0=1 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.equidistant_conic_export
#[test]
fn equidistant_conic_writes() {
    let conversion = coded(
        1119,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=eqdc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.createEquidistantCylindrical
#[test]
fn equidistant_cylindrical_writes() {
    let conversion = coded(
        codes::METHOD_EQUIDISTANT_CYLINDRICAL,
        vec![deg(1.0), deg(0.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=eqc +lat_ts=1 +lat_0=0 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.createEquidistantCylindricalSpherical
#[test]
fn equidistant_cylindrical_spherical_writes() {
    let conversion = coded(
        codes::METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL,
        vec![deg(1.0), deg(0.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=eqc +lat_ts=1 +lat_0=0 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.eckert_export
#[test]
fn eckert_writes_its_number() {
    for (name, proj) in [
        ("Eckert I", "eck1"),
        ("Eckert II", "eck2"),
        ("Eckert III", "eck3"),
        ("Eckert IV", "eck4"),
        ("Eckert V", "eck5"),
        ("Eckert VI", "eck6"),
    ] {
        let conversion = mapped(name, vec![deg(1.0), metre(2.0), metre(3.0)]);
        assert_eq!(
            text(&conversion),
            format!("+proj={proj} +lon_0=1 +x_0=2 +y_0=3")
        );
    }
}

// Upstream: test_operation.cpp operation.gall_export
#[test]
fn gall_stereographic_writes() {
    let conversion = mapped("Gall Stereographic", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=gall +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.goode_homolosine_export
#[test]
fn goode_homolosine_writes() {
    let conversion = mapped("Goode Homolosine", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=goode +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.interrupted_goode_homolosine_export
#[test]
fn interrupted_goode_homolosine_writes() {
    let conversion = mapped(
        "Interrupted Goode Homolosine",
        vec![deg(1.0), metre(2.0), metre(3.0)],
    );
    assert_eq!(text(&conversion), "+proj=igh +lon_0=1 +x_0=2 +y_0=3");
}

// No upstream test: no conversion test writes an interrupted ocean string
#[test]
fn interrupted_goode_homolosine_ocean_writes() {
    let conversion = mapped(
        "Interrupted Goode Homolosine Ocean",
        vec![deg(1.0), metre(2.0), metre(3.0)],
    );
    assert_eq!(text(&conversion), "+proj=igh_o +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.geostationary_satellite_sweep_x_export
#[test]
fn geostationary_satellite_sweep_x_writes() {
    let conversion = mapped(
        "Geostationary Satellite (Sweep X)",
        vec![deg(1.0), metre(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=geos +sweep=x +lon_0=1 +h=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.geostationary_satellite_sweep_y_export
#[test]
fn geostationary_satellite_sweep_y_writes() {
    let conversion = mapped(
        "Geostationary Satellite (Sweep Y)",
        vec![deg(1.0), metre(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(text(&conversion), "+proj=geos +lon_0=1 +h=2 +x_0=3 +y_0=4");
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_variant_A_export
#[test]
fn hotine_variant_a_without_right_angles_writes_omerc() {
    let conversion = coded(
        codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            unity(5.0),
            metre(6.0),
            metre(7.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=omerc +no_uoff +lat_0=1 +lonc=2 +alpha=3 +gamma=4 +k=5 +x_0=6 +y_0=7"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_variant_A_export_swiss_mercator
#[test]
fn hotine_variant_a_with_right_angles_writes_somerc() {
    let conversion = coded(
        codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A,
        vec![
            deg(1.0),
            deg(2.0),
            deg(90.0),
            deg(90.0),
            unity(5.0),
            metre(6.0),
            metre(7.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=somerc +lat_0=1 +lon_0=2 +k_0=5 +x_0=6 +y_0=7"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_variant_B_export
#[test]
fn hotine_variant_b_writes_omerc() {
    let conversion = coded(
        codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            unity(5.0),
            metre(6.0),
            metre(7.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=omerc +lat_0=1 +lonc=2 +alpha=3 +gamma=4 +k=5 +x_0=6 +y_0=7"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_variant_B_export_swiss_mercator
#[test]
fn hotine_variant_b_with_right_angles_writes_somerc() {
    let conversion = coded(
        codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B,
        vec![
            deg(1.0),
            deg(2.0),
            deg(90.0),
            deg(90.0),
            unity(5.0),
            metre(6.0),
            metre(7.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=somerc +lat_0=1 +lon_0=2 +k_0=5 +x_0=6 +y_0=7"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_two_point_natural_origin_export
#[test]
fn hotine_two_point_writes() {
    let conversion = mapped(
        "Hotine Oblique Mercator Two Point Natural Origin",
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            deg(4.0),
            deg(5.0),
            unity(6.0),
            metre(7.0),
            metre(8.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=omerc +lat_0=1 +lat_1=2 +lon_1=3 +lat_2=4 +lon_2=5 +k=6 +x_0=7 +y_0=8"
    );
}

// Upstream: test_operation.cpp operation.krovak_north_oriented_export
#[test]
fn krovak_north_oriented_writes() {
    let conversion = coded(
        codes::METHOD_KROVAK_NORTH_ORIENTED,
        vec![
            deg(49.5),
            deg(42.5),
            deg(30.288_139_752_777_8),
            deg(78.5),
            unity(0.9999),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=krovak +lat_0=49.5 +lon_0=42.5 +alpha=30.2881397527778 +k=0.9999 +x_0=5 +y_0=6"
    );
}

// No upstream test: no conversion test writes a modified north oriented Krovak string
#[test]
fn krovak_modified_north_oriented_writes() {
    let conversion = coded(
        codes::METHOD_KROVAK_MODIFIED_NORTH_ORIENTED,
        vec![
            deg(49.5),
            deg(42.5),
            deg(30.288_139_752_777_8),
            deg(78.5),
            unity(0.9999),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=mod_krovak +lat_0=49.5 +lon_0=42.5 +alpha=30.2881397527778 +k=0.9999 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.krovak_export
#[test]
fn plain_krovak_writes() {
    let conversion = coded(
        codes::METHOD_KROVAK,
        vec![
            deg(49.5),
            deg(42.5),
            deg(30.288_139_752_777_8),
            deg(78.5),
            unity(0.9999),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=krovak +axis=swu +lat_0=49.5 +lon_0=42.5 +alpha=30.2881397527778 +k=0.9999 +x_0=5 +y_0=6"
    );
}

// No upstream test: the angle checks only run for the north oriented ones.
#[test]
fn plain_krovak_skips_angle_checks() {
    for code in [
        codes::METHOD_KROVAK_NORTH_ORIENTED,
        codes::METHOD_KROVAK_MODIFIED_NORTH_ORIENTED,
    ] {
        let bad = coded(
            code,
            vec![
                deg(1.0),
                deg(2.0),
                deg(3.0),
                deg(4.0),
                unity(5.0),
                metre(6.0),
                metre(7.0),
            ],
        );
        assert!(bad.to_proj_string(&ProjStringOptions::new()).is_err());
    }
}

// Upstream: test_operation.cpp operation.gnomonic_export
#[test]
fn gnomonic_writes() {
    let conversion = mapped("Gnomonic", vec![deg(1.0), deg(2.0), metre(4.0), metre(5.0)]);
    assert_eq!(
        text(&conversion),
        "+proj=gnom +lat_0=1 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.imw_polyconic_export
#[test]
fn international_map_world_polyconic_writes() {
    let conversion = mapped(
        "International Map of the World Polyconic",
        vec![deg(1.0), deg(3.0), deg(4.0), metre(5.0), metre(6.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=imw_p +lon_0=1 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.lambert_azimuthal_equal_area_export
#[test]
fn lambert_azimuthal_equal_area_writes() {
    let conversion = coded(
        codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=laea +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// No upstream test: no conversion test writes a spherical azimuthal string.
#[test]
fn lambert_azimuthal_equal_area_spherical_writes() {
    let conversion = coded(
        codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA_SPHERICAL,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=laea +R_A +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.miller_cylindrical_export
#[test]
fn miller_cylindrical_writes() {
    let conversion = mapped("Miller Cylindrical", vec![deg(2.0), metre(3.0), metre(4.0)]);
    assert_eq!(text(&conversion), "+proj=mill +R_A +lon_0=2 +x_0=3 +y_0=4");
}

// No upstream test: no conversion test writes a Compact Miller string.
#[test]
fn compact_miller_writes() {
    let conversion = mapped("Compact Miller", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=comill +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.mercator_variant_A_export
#[test]
fn mercator_variant_a_writes() {
    let conversion = coded(
        codes::METHOD_MERCATOR_VARIANT_A,
        vec![deg(0.0), deg(1.0), unity(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(text(&conversion), "+proj=merc +lon_0=1 +k=2 +x_0=3 +y_0=4");
}

// No upstream test: Mercator variant A writes +k only for a unity scale.
#[test]
fn mercator_variant_a_ignores_other_scale_units() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_MERCATOR_VARIANT_A).unwrap(),
        vec![
            coded_param(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN, deg(0.0)),
            coded_param(codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN, deg(1.0)),
            named_param("Scale factor at natural origin", metre(2.0)),
        ],
    );
    assert_eq!(text(&conversion), "+proj=merc +lon_0=1 +k=2 +x_0=0 +y_0=0");
}

// Upstream: test_operation.cpp operation.mercator_variant_B_export
#[test]
fn mercator_variant_b_writes() {
    let conversion = coded(
        codes::METHOD_MERCATOR_VARIANT_B,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=merc +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// No upstream test: Mercator variant B fails for a scale other than one.
#[test]
fn mercator_variant_b_with_other_scale_fails() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_MERCATOR_VARIANT_B).unwrap(),
        vec![named_param("scale_factor", unity(2.0))],
    );
    assert!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}

// Upstream: test_operation.cpp operation.mercator_spherical_export
#[test]
fn mercator_spherical_writes() {
    let conversion = coded(
        codes::METHOD_MERCATOR_SPHERICAL,
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=merc +R_C +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.mollweide_export
#[test]
fn mollweide_writes() {
    let conversion = mapped("Mollweide", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=moll +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.nzmg_export
#[test]
fn new_zealand_map_grid_writes() {
    let conversion = coded(
        codes::METHOD_NZMG,
        vec![deg(1.0), deg(2.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=nzmg +lat_0=1 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.oblique_stereographic_export
#[test]
fn oblique_stereographic_writes() {
    let conversion = coded(
        codes::METHOD_OBLIQUE_STEREOGRAPHIC,
        vec![deg(1.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=sterea +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.orthographic_export
#[test]
fn orthographic_writes() {
    let conversion = coded(
        codes::METHOD_ORTHOGRAPHIC,
        vec![deg(1.0), deg(2.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=ortho +lat_0=1 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.local_orthographic_export
#[test]
fn local_orthographic_writes() {
    let conversion = coded(
        1130,
        vec![
            deg(1.0),
            deg(2.0),
            deg(3.0),
            unity(1.25),
            metre(4.0),
            metre(5.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=ortho +lat_0=1 +lon_0=2 +alpha=3 +k=1.25 +x_0=4 +y_0=5"
    );
}

// No upstream test: no conversion test writes a spherical orthographic string
#[test]
fn orthographic_spherical_writes() {
    let conversion = mapped(
        "Orthographic (Spherical)",
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=ortho +f=0 +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.american_polyconic_export
#[test]
fn american_polyconic_writes() {
    let conversion = coded(
        codes::METHOD_AMERICAN_POLYCONIC,
        vec![deg(1.0), deg(2.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=poly +lat_0=1 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.polar_stereographic_variant_A_export
#[test]
fn polar_stereographic_variant_a_writes() {
    let conversion = coded(
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
        vec![deg(90.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=stere +lat_0=90 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
    let conversion = coded(
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
        vec![deg(71.0), deg(2.0), unity(0.99), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=stere +lat_0=71 +lon_0=2 +k=0.99 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.polar_stereographic_variant_B_export_positive_lat
#[test]
fn polar_stereographic_variant_b_positive_writes() {
    let conversion = coded(
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B,
        vec![deg(70.0), deg(2.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=stere +lat_0=90 +lat_ts=70 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.polar_stereographic_variant_B_export_negative_lat
#[test]
fn polar_stereographic_variant_b_negative_writes() {
    let conversion = coded(
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B,
        vec![deg(-70.0), deg(2.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=stere +lat_0=-90 +lat_ts=-70 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.robinson_export
#[test]
fn robinson_writes() {
    let conversion = mapped("Robinson", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=robin +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.sinusoidal_export
#[test]
fn sinusoidal_writes() {
    let conversion = mapped("Sinusoidal", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=sinu +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.stereographic_export
#[test]
fn stereographic_writes() {
    let conversion = mapped(
        "Stereographic",
        vec![deg(1.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=stere +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.vandergrinten_export
#[test]
fn van_der_grinten_writes() {
    let conversion = mapped("Van Der Grinten", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=vandg +R_A +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.wagner_export
#[test]
fn wagner_writes_its_number() {
    for (name, proj) in [
        ("Wagner I", "wag1"),
        ("Wagner II", "wag2"),
        ("Wagner IV", "wag4"),
        ("Wagner V", "wag5"),
        ("Wagner VI", "wag6"),
        ("Wagner VII", "wag7"),
    ] {
        let conversion = mapped(name, vec![deg(1.0), metre(2.0), metre(3.0)]);
        assert_eq!(
            text(&conversion),
            format!("+proj={proj} +lon_0=1 +x_0=2 +y_0=3")
        );
    }
}

// No upstream test: no conversion test writes a Patterson string
#[test]
fn patterson_writes() {
    let conversion = mapped("Patterson", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=patterson +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.qsc_export
#[test]
fn quadrilateralized_spherical_cube_writes() {
    let conversion = mapped(
        "Quadrilateralized Spherical Cube",
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=qsc +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.sch_export
#[test]
fn spherical_cross_track_height_writes() {
    let conversion = mapped(
        "Spherical Cross-Track Height",
        vec![deg(1.0), deg(2.0), deg(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=sch +plat_0=1 +plon_0=2 +phdg_0=3 +h_0=4"
    );
}

// No upstream test: no conversion test writes an Aitoff string
#[test]
fn aitoff_writes() {
    let conversion = mapped("Aitoff", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=aitoff +lon_0=1 +x_0=2 +y_0=3");
}

// No upstream test: no conversion test writes a Winkel I string
#[test]
fn winkel1_writes() {
    let conversion = mapped("Winkel I", vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)]);
    assert_eq!(
        text(&conversion),
        "+proj=wink1 +lon_0=1 +lat_ts=2 +x_0=3 +y_0=4"
    );
}

// No upstream test: no conversion test writes a Winkel II string
#[test]
fn winkel2_writes() {
    let conversion = mapped(
        "Winkel II",
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=wink2 +lon_0=1 +lat_1=2 +x_0=3 +y_0=4"
    );
}

// No upstream test: no conversion test writes a Winkel Tripel string
#[test]
fn winkel_tripel_writes() {
    let conversion = mapped(
        "Winkel Tripel",
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=wintri +lon_0=1 +lat_1=2 +x_0=3 +y_0=4"
    );
}

// No upstream test: no conversion test writes a Craster Parabolic string
#[test]
fn craster_parabolic_writes() {
    let conversion = mapped("Craster Parabolic", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=crast +lon_0=1 +x_0=2 +y_0=3");
}

// No upstream test: no conversion test writes a Loximuthal string
#[test]
fn loximuthal_writes() {
    let conversion = mapped(
        "Loximuthal",
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=loxim +lat_1=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// No upstream test: no conversion test writes a Quartic Authalic string
#[test]
fn quartic_authalic_writes() {
    let conversion = mapped("Quartic Authalic", vec![deg(1.0), metre(2.0), metre(3.0)]);
    assert_eq!(text(&conversion), "+proj=qua_aut +lon_0=1 +x_0=2 +y_0=3");
}

// No upstream test: no conversion test writes a Transverse Cylindrical Equal
// Area string.
#[test]
fn transverse_cylindrical_equal_area_writes() {
    let conversion = mapped(
        "Transverse Cylindrical Equal Area",
        vec![deg(1.0), deg(2.0), unity(3.0), metre(4.0), metre(5.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=tcea +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
}

// Upstream: test_operation.cpp operation.eqearth_export
#[test]
fn equal_earth_writes() {
    let conversion = coded(
        codes::METHOD_EQUAL_EARTH,
        vec![deg(1.0), metre(2.0), metre(3.0)],
    );
    assert_eq!(text(&conversion), "+proj=eqearth +lon_0=1 +x_0=2 +y_0=3");
}

// Upstream: test_operation.cpp operation.vertical_perspective_export
#[test]
fn vertical_perspective_writes() {
    let conversion = coded(
        codes::METHOD_VERTICAL_PERSPECTIVE,
        vec![
            deg(1.0),
            deg(2.0),
            metre(3.0),
            metre(4.0),
            metre(5.0),
            metre(6.0),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=nsper +lat_0=1 +lon_0=2 +h=4 +x_0=5 +y_0=6"
    );
}

// Upstream: test_operation.cpp operation.webmerc_export
#[test]
fn popular_visualisation_pseudo_mercator_writes_webmerc() {
    let conversion = coded(
        codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR,
        vec![deg(0.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=webmerc +lat_0=0 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.PROJ_based
#[test]
fn proj_based_method_writes_steps() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("PROJ-based operation method: +proj=merc"),
        vec![],
    );
    assert_eq!(text(&conversion), "+proj=merc");
}

// Upstream: test_operation.cpp operation.PROJ_based_empty
#[test]
fn proj_based_empty_method_writes_noop() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("PROJ-based operation method: "),
        vec![],
    );
    assert_eq!(text(&conversion), "+proj=noop");
}

// Upstream: test_operation.cpp operation.PROJ_based_with_global_parameters
#[test]
fn proj_based_pipeline_writes() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method(
            "PROJ-based operation method: +proj=pipeline +ellps=WGS84 +step +proj=longlat",
        ),
        vec![],
    );
    assert_eq!(
        text(&conversion),
        "+proj=pipeline +ellps=WGS84 +step +proj=longlat"
    );
}

// No upstream test: a custom PROJ method writes its words first, then the
// parameter values in SI units for linear and angular units.
#[test]
fn custom_proj_method_writes_words_and_values() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("PROJ my_step key=value flag"),
        vec![
            named_param("length", metre(2.0)),
            named_param("angle", deg(3.0)),
            named_param("count", unity(4.0)),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=my_step +key=value +flag +length=2 +angle=3 +count=4"
    );
}

// No upstream test: a change of vertical unit of one writes no step.
#[test]
fn change_vertical_unit_of_one_writes_nothing() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_CHANGE_VERTICAL_UNIT).unwrap(),
        vec![coded_param(
            codes::PARAMETER_UNIT_CONVERSION_SCALAR,
            unity(1.0),
        )],
    );
    assert_eq!(text(&conversion), "+proj=noop");
}

// Upstream: test_operation.cpp operation.createGeographicGeocentric
// Partial: only the failure without two CRSs is checked.
#[test]
fn geographic_geocentric_without_crs_fails() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_GEOGRAPHIC_GEOCENTRIC).unwrap(),
        vec![],
    );
    assert!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}

// Upstream: test_operation.cpp operation.createAxisOrderReversal
#[test]
fn axis_order_reversal_writes() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_AXIS_ORDER_REVERSAL_2D).unwrap(),
        vec![],
    );
    assert_eq!(text(&conversion), "+proj=axisswap +order=2,1");
}

// Upstream: test_operation.cpp operation.createAxisOrderReversal
#[test]
fn axis_order_reversal_3d_writes() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_AXIS_ORDER_REVERSAL_3D).unwrap(),
        vec![],
    );
    assert_eq!(text(&conversion), "+proj=axisswap +order=2,1");
}

// No upstream test: a change of vertical unit names the other unit, or an
// affine step for an odd factor. Taken from the branches upstream.
#[test]
fn change_vertical_unit_names_units() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_CHANGE_VERTICAL_UNIT).unwrap(),
        vec![coded_param(
            codes::PARAMETER_UNIT_CONVERSION_SCALAR,
            unity(0.3048),
        )],
    );
    assert_eq!(text(&conversion), "+proj=unitconvert +z_in=ft +z_out=m");
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_CHANGE_VERTICAL_UNIT).unwrap(),
        vec![coded_param(
            codes::PARAMETER_UNIT_CONVERSION_SCALAR,
            Measure::new(1.0 / 0.3048, UnitOfMeasure::SCALE_UNITY),
        )],
    );
    assert_eq!(text(&conversion), "+proj=unitconvert +z_in=m +z_out=ft");
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_CHANGE_VERTICAL_UNIT).unwrap(),
        vec![coded_param(
            codes::PARAMETER_UNIT_CONVERSION_SCALAR,
            unity(2.0),
        )],
    );
    assert_eq!(text(&conversion), "+proj=affine +s33=2");
}

// No upstream test: a geographic topocentric conversion needs a geographic
// source, and a geocentric one maps to a topocentric step.
#[test]
fn topocentric_conversions_need_their_source() {
    let geocentric = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_GEOCENTRIC_TOPOCENTRIC).unwrap(),
        vec![
            named_param("Geocentric X of topocentric origin", metre(1.0)),
            named_param("Geocentric Y of topocentric origin", metre(2.0)),
            named_param("Geocentric Z of topocentric origin", metre(3.0)),
        ],
    );
    assert_eq!(text(&geocentric), "+proj=topocentric +X_0=1 +Y_0=2 +Z_0=3");
    let geographic = Conversion::new(
        ObjectProperties::new(""),
        OperationMethod::from_code(codes::METHOD_GEOGRAPHIC_TOPOCENTRIC).unwrap(),
        vec![],
    );
    assert!(
        geographic
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}

// No upstream test: the pole rotations write an oblique transformation.
#[test]
fn pole_rotations_write_ob_tran() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("Pole rotation (GRIB convention)"),
        vec![
            named_param("Latitude of the southern pole (GRIB convention)", deg(1.0)),
            named_param("Longitude of the southern pole (GRIB convention)", deg(2.0)),
            named_param("Axis rotation (GRIB convention)", deg(3.0)),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=ob_tran +o_proj=longlat +o_lon_p=-3 +o_lat_p=-1 +lon_0=2"
    );
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("Pole rotation (netCDF CF convention)"),
        vec![
            named_param("Grid north pole latitude (netCDF CF convention)", deg(1.0)),
            named_param("Grid north pole longitude (netCDF CF convention)", deg(2.0)),
            named_param("North pole grid longitude (netCDF CF convention)", deg(3.0)),
        ],
    );
    assert_eq!(
        text(&conversion),
        "+proj=ob_tran +o_proj=longlat +o_lon_p=3 +o_lat_p=1 +lon_0=182"
    );
}

// Upstream: test_operation.cpp operation.wagnerIII_export
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn wagner_iii_writes() {
    let conversion = mapped(
        "Wagner III",
        vec![deg(1.0), deg(2.0), metre(3.0), metre(4.0)],
    );
    assert_eq!(
        text(&conversion),
        "+proj=wag3 +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4"
    );
}

// Upstream: test_operation.cpp operation.mercator_variant_A_export_latitude_origin_non_zero
#[test]
fn mercator_variant_a_with_latitude_fails() {
    let conversion = mapped(
        "Mercator (variant A)",
        vec![deg(10.0), deg(1.0), unity(2.0), metre(3.0), metre(4.0)],
    );
    assert!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}

// Upstream: test_operation.cpp operation.laborde_oblique_mercator
#[test]
fn laborde_grid_round_trip_writes() {
    let crs = projrs_core::proj_string::reader::ProjStringReader::new()
        .read(
            "+proj=labrd +lat_0=-18.9 +lon_0=44.1 +azi=18.9 +k=0.9995 +x_0=400000 \
             +y_0=800000 +ellps=intl +pm=paris +units=m +no_defs +type=crs",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=labrd +lat_0=-18.9 +lon_0=44.1 +azi=18.9 +k=0.9995 +x_0=400000 \
         +y_0=800000 +ellps=intl +pm=paris +units=m +no_defs +type=crs"
    );
}

// Upstream: test_operation.cpp operation.equidistant_cylindrical_lat_0
// Partial: only the PROJ string is checked, not the WKT.
#[test]
fn equidistant_cylindrical_with_latitude_writes() {
    let crs = projrs_core::proj_string::reader::ProjStringReader::new()
        .read("+proj=eqc +ellps=sphere +lat_0=-2 +lat_ts=1 +lon_0=-10 +type=crs")
        .unwrap()
        .value;
    let options =
        ProjStringOptions::new().with_convention(projrs_core::proj_string::ProjConvention::Proj4);
    assert_eq!(
        crs.to_proj_string(&options).unwrap(),
        "+proj=eqc +lat_ts=1 +lat_0=-2 +lon_0=-10 +x_0=0 +y_0=0 +ellps=sphere \
         +units=m +no_defs +type=crs"
    );
}

// No upstream test: Peirce Quincuncial needs a scale of one.
#[test]
fn peirce_quincuncial_needs_unit_scale() {
    let conversion = Conversion::new(
        ObjectProperties::new(""),
        named_method("Peirce Quincuncial (Square)"),
        vec![named_param("Scale factor at natural origin", unity(2.0))],
    );
    assert!(
        conversion
            .to_proj_string(&ProjStringOptions::new())
            .is_err()
    );
}
