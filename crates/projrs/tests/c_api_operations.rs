//! Operations used through a transformer, from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used, clippy::panic)]

mod database;

use std::sync::Arc;

use database::database;
use projrs::{Context, Coord, CrsFactors, DEG_TO_RAD, Direction, Transformer};
use projrs_core::conversion::{Conversion, ConversionOperation, CoordinateOperation};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, VerticalCrs};
use projrs_core::datum::VerticalDatum;
use projrs_core::float_math::{cos, sin};
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::UnitOfMeasure;
use projrs_core::user_input::UserObject;
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

use Direction::{Forward, Inverse};

fn context() -> Context {
    Context::builder()
        .file_finder(Arc::new(|name: &str| projrs_test_support::data_file(name)))
        .database_path(database("operations").clone())
        .build()
}

fn between(source: &str, target: &str) -> Transformer {
    Transformer::new(&context(), source, target).unwrap()
}

fn crs_of(context: &Context, code: &str) -> Crs {
    let UserObject::Crs(crs) = context.create_from_user_input(code).unwrap() else {
        panic!("not a CRS: {code}");
    };
    crs
}

// Upstream: test_c_api.cpp CApi.check_coord_op_obj_can_be_used_with_proj_trans
#[test]
fn a_conversion_transforms_points() {
    let conversion = Conversion::utm(ObjectProperties::new(""), 31, true).unwrap();
    let operation = CoordinateOperation::Conversion(ConversionOperation::new(conversion));
    let text = operation.to_proj_string(&ProjStringOptions::new()).unwrap();
    let transformer = Transformer::from_operation(&context(), &text).unwrap();
    assert_eq!(transformer.operations().count(), 1);
    let input = Coord::new(3.0 * DEG_TO_RAD, 0.0, 0.0, 0.0);
    let output = transformer.transform(Forward, input).unwrap();
    assert!((output.x - 500_000.0).abs() <= 1e-9);
    let (again, used) = transformer
        .transform_with_operation(Forward, input)
        .unwrap();
    assert_eq!(again, output);
    assert!(used.is_usable());
}

// Upstream: test_c_api.cpp CApi.proj_clone_of_obj_with_alternative_operations
#[test]
fn a_transformer_clone_transforms_the_same() {
    // NAD27 to NAD83.
    let transformer = between("EPSG:4267", "EPSG:4269");
    let input = Coord::new(40.5, -60.0, 0.0, 2021.0);
    let reference = transformer.transform(Forward, input).unwrap();
    assert_ne!(reference.x, input.x);
    assert!((reference.x - input.x).abs() <= 1e-3);
    assert!((reference.y - input.y).abs() <= 1e-3);
    let (_, used) = transformer
        .transform_with_operation(Forward, input)
        .unwrap();
    assert!(used.is_usable());

    let clone = transformer.clone();
    let again = clone.transform(Forward, input).unwrap();
    assert_eq!(again, reference);
    let (_, used_again) = clone.transform_with_operation(Forward, input).unwrap();
    assert_eq!(used_again.name(), used.name());
}

// Upstream: test_c_api.cpp CApi.proj_assign_context_then_destroy_original_context
// A context shares nothing but immutable data, so a transformer gives the same
// coordinates from any context.
#[test]
fn same_coordinates_from_any_context() {
    let cases: [(&str, Option<&str>, Coord); 3] = [
        (
            "+proj=merc +ellps=GRS80 +towgs84=1,2,3",
            None,
            Coord::new(2.0 * DEG_TO_RAD, 49.0 * DEG_TO_RAD, 0.0, 0.0),
        ),
        (
            "+proj=webmerc +a=6378137 +b=6378137 +lon_0=0.0 +x_0=0.0 +y_0=0 +k=1.0 +units=m \
             +nadgrids=@null +towgs84=0,0,0,0,0,0,0 +no_defs +type=crs",
            Some("+proj=merc +datum=WGS84 +units=ft +type=crs"),
            Coord::new(1000.0, 2000.0, 0.0, 0.0),
        ),
        (
            "EPSG:4978",
            Some("EPSG:4269"),
            Coord::new(1_113_194.9, -4_842_853.9, 3_985_577.6, 0.0),
        ),
    ];
    for (source, target, input) in cases {
        let first = match target {
            Some(target) => Transformer::new(&context(), source, target).unwrap(),
            None => Transformer::from_operation(&context(), source).unwrap(),
        };
        let reference = first.transform(Forward, input).unwrap();
        let second = match target {
            Some(target) => Transformer::new(&context(), source, target).unwrap(),
            None => Transformer::from_operation(&context(), source).unwrap(),
        };
        assert_eq!(
            second.transform(Forward, input).unwrap(),
            reference,
            "{source}"
        );
    }
    let scale = || {
        let context = context();
        let factors = CrsFactors::new(&context, &crs_of(&context, "EPSG:3395")).unwrap();
        let point = Coord::new(2.0 * DEG_TO_RAD, 49.0 * DEG_TO_RAD, 0.0, 0.0);
        factors.at(point).unwrap().meridional_scale
    };
    assert_eq!(scale().to_bits(), scale().to_bits());
}

/// The web Mercator case above, with numbers from upstream's library. The
/// string of a CRS already has its units, so no step adds them again.
#[test]
fn web_mercator_from_a_proj_string() {
    let source = "+proj=webmerc +a=6378137 +b=6378137 +lon_0=0.0 +x_0=0.0 +y_0=0 +k=1.0 \
                  +units=m +nadgrids=@null +towgs84=0,0,0,0,0,0,0 +no_defs +type=crs";
    let transformer = between(source, "+proj=merc +datum=WGS84 +units=ft +type=crs");
    let input = Coord::new(1000.0, 2000.0, 0.0, 0.0);
    let output = transformer.transform(Forward, input).unwrap();
    assert!(
        (output.x - 3_280.839_895_013_123).abs() < 1e-8,
        "{output:?}"
    );
    assert!(
        (output.y - 6_517.753_413_568_254).abs() < 1e-8,
        "{output:?}"
    );
}

// Upstream: test_c_api.cpp CApi.proj_create_crs_to_crs_with_only_ballpark_transformations
// Partial: the height needs the EGM96 grid file, so it comes with Phase 3.
// ETRS89 / UTM zone 31N + EGM96 height to WGS 84 (G1762).
#[test]
fn only_ballpark_transformations_transform() {
    let transformer = between("EPSG:25831+5773", "EPSG:7665");
    let normalized = transformer.normalize_axis_order().unwrap();
    let output = normalized
        .transform(Forward, Coord::new(500_000.0, 4_500_000.0, 0.0, 0.0))
        .unwrap();
    assert!((output.x - 3.0).abs() <= 1e-9, "{output:?}");
    assert!((output.y - 40.65085651660555).abs() <= 1e-9, "{output:?}");
    assert!(
        (output.z - 47.726_000_236_085_7).abs() <= 1e-3,
        "{output:?}"
    );
}

// Upstream: test_c_api.cpp CApi.proj_create_operations_prime_meridian_non_greenwich
#[test]
fn a_shift_from_the_meridian_of_paris_uses_a_grid() {
    // The grid is there under its old name.
    let transformer = between("EPSG:27562", "EPSG:4258");
    let place = Coord::new(136_555.582_889_92, 463_344.518_942_96, 0.0, 0.0);
    let best = transformer.best_operation(Forward, place).unwrap();
    assert!(
        best.definition()
            .unwrap()
            .contains("grids=fr_ign_ntf_r93.tif")
    );
    let output = transformer.transform(Forward, place).unwrap();
    assert!(
        (output.x - 49.0).abs() < 1e-8 && (output.y + 4.0).abs() < 1e-8,
        "{output:?}"
    );
}

/// A compound of a horizontal CRS and a bound vertical CRS over a geoid grid,
/// as the custom compound tests build one.
fn custom_compound(horizontal: &str, hub: &str) -> (Crs, Crs) {
    let context = context();
    let horizontal = crs_of(&context, horizontal);
    let hub = crs_of(&context, hub);
    let dummy = Crs::from(
        VerticalCrs::new(
            ObjectProperties::new("VerticalDummyCrs"),
            VerticalDatum::new(ObjectProperties::new("DummyDatum")),
            CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
        )
        .unwrap(),
    );
    let bound = Crs::from(BoundCrs::from_geoid_grid(dummy, hub, "egm96_15.gtx"));
    let compound = Crs::from(
        CompoundCrs::new(
            ObjectProperties::new("Compound"),
            vec![Arc::new(horizontal), Arc::new(bound)],
        )
        .unwrap(),
    );
    (compound, crs_of(&context, "EPSG:7665"))
}

// Upstream: test_c_api.cpp CApi.proj_create_crs_to_crs_from_custom_compound_crs_with_NAD83_2011_and_geoidgrid_ref_against_WGS84_to_WGS84_G1762
#[test]
fn a_custom_compound_against_wgs84() {
    let (compound, target) = custom_compound("EPSG:6340", "EPSG:4979");
    let transformer = Transformer::builder(&context())
        .between_crs(&compound, &target)
        .unwrap();
    let output = transformer.transform(
        Forward,
        Coord::new(350_499.911, 3_884_807.956, 150.072, 2010.0),
    );
    let output = output.unwrap();
    let expected = [35.094_993_072_71, -118.640_148_689_21, 117.655];
    assert!((output.x - expected[0]).abs() <= 1e-9, "{output:?}");
    assert!((output.y - expected[1]).abs() <= 1e-9, "{output:?}");
    assert!((output.z - expected[2]).abs() <= 1e-3, "{output:?}");
}

// Upstream: test_c_api.cpp CApi.proj_create_crs_to_crs_from_custom_compound_crs_with_NAD83_2011_and_geoidgrid_ref_against_NAD83_2011_to_WGS84_G1762
#[test]
fn a_custom_compound_against_nad83() {
    let (compound, target) = custom_compound("EPSG:6318", "EPSG:6319");
    let transformer = Transformer::builder(&context())
        .between_crs(&compound, &target)
        .unwrap();
    let output = transformer.transform(Forward, Coord::new(35.0, -118.0, 0.0, 2010.0));
    let output = output.unwrap();
    let expected = [35.000_003_665_064_8, -118.000_014_142_212_14, -32.8110];
    assert!((output.x - expected[0]).abs() <= 1e-9, "{output:?}");
    assert!((output.y - expected[1]).abs() <= 1e-9, "{output:?}");
    assert!((output.z - expected[2]).abs() <= 1e-3, "{output:?}");
}

// Upstream: test_c_api.cpp CApi.proj_normalize_for_visualization_engineering_crs
#[test]
fn engineering_crs_normalize_axis_order() {
    // EPSG:2044 is a (north, east) ProjectedCRS, EPSG:5803 a (north, east)
    // EngineeringCRS.
    for code in ["EPSG:2044", "EPSG:5803"] {
        let crs = crs_of(&context(), code);
        let normalized = crs.normalize_axis_order().unwrap();
        let axes = normalized.coordinate_system().unwrap().axes().to_vec();
        assert_eq!(axes[0].direction().name(), "east", "{code}");
    }
}

fn operation_wkt(context: &Context, source: &str, target: &str, method: &str) -> String {
    let wkt_of = |code: &str| {
        crs_of(context, code)
            .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
            .unwrap()
    };
    format!(
        "COORDINATEOPERATION[\"test\",SOURCECRS[{}],TARGETCRS[{}],{method}]",
        wkt_of(source),
        wkt_of(target),
    )
}

fn similarity(angle: &str) -> String {
    format!(
        "METHOD[\"Similarity transformation\",ID[\"EPSG\",9621]],\
         PARAMETER[\"Ordinate 1 of evaluation point in target CRS\",478000,\
         LENGTHUNIT[\"metre\",1],ID[\"EPSG\",8621]],\
         PARAMETER[\"Ordinate 2 of evaluation point in target CRS\",1078000,\
         LENGTHUNIT[\"metre\",1],ID[\"EPSG\",8622]],\
         PARAMETER[\"Scale factor for source CRS axes\",1,\
         SCALEUNIT[\"unity\",1],ID[\"EPSG\",1061]],\
         PARAMETER[\"Rotation angle of source CRS axes\",{angle},\
         ANGLEUNIT[\"degree\",0.0174532925199433],ID[\"EPSG\",8614]]"
    )
}

fn grid_offsets(easting: &str, northing: &str) -> String {
    format!(
        "METHOD[\"Cartesian Grid Offsets\",ID[\"EPSG\",9656]],\
         PARAMETER[\"Easting offset\",{easting},\
         LENGTHUNIT[\"metre\",1],ID[\"EPSG\",8728]],\
         PARAMETER[\"Northing offset\",{northing},\
         LENGTHUNIT[\"metre\",1],ID[\"EPSG\",8729]]"
    )
}

/// Transforms back and forth with the operation and its normalized form: both
/// must give the same coordinates, and invert back.
fn check_operation(
    source: &str,
    target: &str,
    method: &str,
    declared: (f64, f64),
    normalized: (f64, f64),
    expected: (f64, f64),
) {
    let context = context();
    let text = operation_wkt(&context, source, target, method);
    let transformer = Transformer::from_operation(&context, &text).unwrap();
    let normalized_transformer = transformer.normalize_axis_order().unwrap();
    for (transformer, input) in [
        (
            &transformer,
            Coord::new(declared.0, declared.1, 0.0, f64::INFINITY),
        ),
        (
            &normalized_transformer,
            Coord::new(normalized.0, normalized.1, 0.0, f64::INFINITY),
        ),
    ] {
        let output = transformer.transform(Forward, input).unwrap();
        assert!(
            (output.x - expected.0).abs() <= 1e-9,
            "{source} {method} {output:?}"
        );
        assert!(
            (output.y - expected.1).abs() <= 1e-9,
            "{source} {method} {output:?}"
        );
        let back = transformer.transform(Inverse, output).unwrap();
        assert!(
            (back.x - input.x).abs() <= 1e-9,
            "{source} {method} {back:?}"
        );
        assert!(
            (back.y - input.y).abs() <= 1e-9,
            "{source} {method} {back:?}"
        );
    }
}

// Upstream: test_c_api.cpp CApi.proj_normalize_for_visualization_engineering_crs
// Point 100 m east and 200 m north of the grid origin.
#[test]
fn normalized_engineering_operations_transform() {
    // Maturin Grid (north, east) to PSAD56 / UTM zone 20N (east, north).
    check_operation(
        "EPSG:5803",
        "EPSG:24820",
        &similarity("0"),
        (200.0, 100.0),
        (100.0, 200.0),
        (478_200.0, 1_078_100.0),
    );
    let rotation = 30.0 * DEG_TO_RAD;
    check_operation(
        "EPSG:5803",
        "EPSG:24820",
        &similarity("30"),
        (200.0, 100.0),
        (100.0, 200.0),
        (
            478_000.0 + 200.0 * cos(rotation) + 100.0 * sin(rotation),
            1_078_000.0 - 200.0 * sin(rotation) + 100.0 * cos(rotation),
        ),
    );
    check_operation(
        "EPSG:5803",
        "EPSG:24820",
        &grid_offsets("478000", "1078000"),
        (200.0, 100.0),
        (100.0, 200.0),
        (478_100.0, 1_078_200.0),
    );
    // Astra Minas Grid (north, west) is not normalized.
    check_operation(
        "EPSG:5800",
        "EPSG:24820",
        &grid_offsets("478000", "1078000"),
        (200.0, -100.0),
        (200.0, -100.0),
        (478_100.0, 1_078_200.0),
    );
    // Christmas Island Grid 1985 (east, north) to GDA94 / MGA zone 48.
    check_operation(
        "EPSG:6715",
        "EPSG:28348",
        &grid_offsets("550015", "8780001"),
        (100.0, 200.0),
        (100.0, 200.0),
        (550_115.0, 8_780_201.0),
    );
}
