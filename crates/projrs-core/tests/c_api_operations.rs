//! Conversions and operations from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use projrs_core::conversion::{
    Conversion, FalseCoordinates, MethodMapping, NaturalOriginPoints,
    codes::{METHOD_MERCATOR_VARIANT_A as VARIANT_A, METHOD_MERCATOR_VARIANT_B as VARIANT_B},
};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{GeodeticCrs, ProjectedCrs};
use projrs_core::datum::{EllipsoidDefinition, GeodeticDatum, PrimeMeridian};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::user_input::{UserInputReader, UserObject};

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

fn angle(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}

fn length(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

fn scale(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::SCALE_UNITY)
}

fn offsets() -> FalseCoordinates {
    FalseCoordinates {
        easting: length(0.0),
        northing: length(0.0),
    }
}

fn points() -> NaturalOriginPoints {
    NaturalOriginPoints {
        latitude_point1: angle(0.0),
        longitude_point1: angle(0.0),
        latitude_point2: angle(0.0),
        longitude_point2: angle(0.0),
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_projections
// A zone of 0 is rejected; every constructor below takes zeros, in degrees
// and metres, as upstream passes them.
#[test]
fn all_projection_constructors() {
    assert!(Conversion::utm(named(""), 0, false).is_err());
    assert!(Conversion::utm(named(""), 1, false).is_ok());
    let zero = || angle(0.0);
    let nil = || length(0.0);
    let one = || scale(0.0);
    assert!(
        Conversion::transverse_mercator(named(""), zero(), zero(), one(), nil(), nil()).is_ok()
    );
    assert!(
        Conversion::gauss_schreiber_transverse_mercator(
            named(""),
            zero(),
            zero(),
            one(),
            nil(),
            nil()
        )
        .is_ok()
    );
    assert!(
        Conversion::transverse_mercator_south_oriented(
            named(""),
            zero(),
            zero(),
            one(),
            nil(),
            nil()
        )
        .is_ok()
    );
    assert!(
        Conversion::two_point_equidistant(named(""), zero(), zero(), zero(), zero(), nil(), nil())
            .is_ok()
    );
    assert!(
        Conversion::albers_equal_area(named(""), zero(), zero(), zero(), zero(), nil(), nil())
            .is_ok()
    );
    assert!(Conversion::tunisia_mapping_grid(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(Conversion::tunisia_mining_grid(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(Conversion::guam_projection(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(Conversion::bonne(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(Conversion::azimuthal_equidistant(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::lambert_conic_conformal_1sp(named(""), zero(), zero(), one(), nil(), nil())
            .is_ok()
    );
    assert!(
        Conversion::lambert_conic_conformal_1sp_variant_b(
            named(""),
            zero(),
            one(),
            zero(),
            zero(),
            nil(),
            nil()
        )
        .is_ok()
    );
    assert!(
        Conversion::lambert_conic_conformal_2sp(
            named(""),
            zero(),
            zero(),
            zero(),
            zero(),
            nil(),
            nil()
        )
        .is_ok()
    );
    assert!(
        Conversion::lambert_conic_conformal_2sp_michigan(
            named(""),
            zero(),
            zero(),
            zero(),
            zero(),
            offsets(),
            one()
        )
        .is_ok()
    );
    assert!(
        Conversion::lambert_conic_conformal_2sp_belgium(
            named(""),
            zero(),
            zero(),
            zero(),
            zero(),
            nil(),
            nil()
        )
        .is_ok()
    );
    assert!(
        Conversion::lambert_cylindrical_equal_area_spherical(
            named(""),
            zero(),
            zero(),
            nil(),
            nil()
        )
        .is_ok()
    );
    assert!(
        Conversion::lambert_cylindrical_equal_area(named(""), zero(), zero(), nil(), nil()).is_ok()
    );
    assert!(Conversion::cassini_soldner(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::equidistant_conic(named(""), zero(), zero(), zero(), zero(), nil(), nil())
            .is_ok()
    );
    assert!(Conversion::equidistant_cylindrical(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::equidistant_cylindrical_spherical(named(""), zero(), zero(), nil(), nil())
            .is_ok()
    );
    assert!(Conversion::eckert_i(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::eckert_ii(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::eckert_iii(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::eckert_iv(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::eckert_v(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::eckert_vi(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::gall(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::goode_homolosine(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::interrupted_goode_homolosine(named(""), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::geostationary_satellite_sweep_x(named(""), zero(), nil(), nil(), nil()).is_ok()
    );
    assert!(
        Conversion::geostationary_satellite_sweep_y(named(""), zero(), nil(), nil(), nil()).is_ok()
    );
    assert!(
        Conversion::hotine_oblique_mercator_variant_a(
            named(""),
            zero(),
            zero(),
            zero(),
            zero(),
            one(),
            offsets()
        )
        .is_ok()
    );
    assert!(
        Conversion::hotine_oblique_mercator_variant_b(
            named(""),
            zero(),
            zero(),
            zero(),
            zero(),
            one(),
            offsets()
        )
        .is_ok()
    );
    assert!(
        Conversion::hotine_oblique_mercator_two_point_natural_origin(
            named(""),
            zero(),
            points(),
            one(),
            offsets()
        )
        .is_ok()
    );
    assert!(
        Conversion::laborde_oblique_mercator(
            named(""),
            zero(),
            zero(),
            zero(),
            one(),
            nil(),
            nil()
        )
        .is_ok()
    );
    assert!(
        Conversion::krovak_north_oriented(
            named(""),
            zero(),
            zero(),
            zero(),
            zero(),
            one(),
            offsets()
        )
        .is_ok()
    );
    assert!(
        Conversion::krovak(named(""), zero(), zero(), zero(), zero(), one(), offsets()).is_ok()
    );
    assert!(
        Conversion::lambert_azimuthal_equal_area(named(""), zero(), zero(), nil(), nil()).is_ok()
    );
    assert!(Conversion::miller_cylindrical(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::mercator_variant_a(named(""), zero(), zero(), one(), nil(), nil()).is_ok());
    assert!(Conversion::mercator_variant_b(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::popular_visualisation_pseudo_mercator(named(""), zero(), zero(), nil(), nil())
            .is_ok()
    );
    assert!(Conversion::mercator_spherical(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(Conversion::mollweide(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::new_zealand_mapping_grid(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::oblique_stereographic(named(""), zero(), zero(), one(), nil(), nil()).is_ok()
    );
    assert!(Conversion::orthographic(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::local_orthographic(named(""), zero(), zero(), zero(), one(), nil(), nil())
            .is_ok()
    );
    assert!(Conversion::american_polyconic(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::polar_stereographic_variant_a(named(""), zero(), zero(), one(), nil(), nil())
            .is_ok()
    );
    assert!(
        Conversion::polar_stereographic_variant_b(named(""), zero(), zero(), nil(), nil()).is_ok()
    );
    assert!(Conversion::robinson(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::sinusoidal(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::stereographic(named(""), zero(), zero(), one(), nil(), nil()).is_ok());
    assert!(Conversion::van_der_grinten(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::wagner_i(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::wagner_ii(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::wagner_iii(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(Conversion::wagner_iv(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::wagner_v(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::wagner_vi(named(""), zero(), nil(), nil()).is_ok());
    assert!(Conversion::wagner_vii(named(""), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::quadrilateralized_spherical_cube(named(""), zero(), zero(), nil(), nil())
            .is_ok()
    );
    assert!(
        Conversion::spherical_cross_track_height(named(""), zero(), zero(), zero(), nil()).is_ok()
    );
    assert!(Conversion::equal_earth(named(""), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::vertical_perspective(named(""), zero(), zero(), nil(), nil(), nil(), nil())
            .is_ok()
    );
    assert!(Conversion::pole_rotation_grib_convention(named(""), zero(), zero(), zero()).is_ok());
    assert!(
        Conversion::pole_rotation_net_cdfcf_convention(named(""), zero(), zero(), zero()).is_ok()
    );
    assert!(Conversion::gnomonic(named(""), zero(), zero(), nil(), nil()).is_ok());
    assert!(
        Conversion::international_map_world_polyconic(
            named(""),
            zero(),
            zero(),
            zero(),
            nil(),
            nil()
        )
        .is_ok()
    );
}

// Upstream: test_c_api.cpp CApi.proj_convert_conversion_to_other_method
// A call on a projected CRS is a type error in Rust, so only the conversion
// itself is converted here.
#[test]
fn a_conversion_uses_another_method() {
    let ellipsoid = EllipsoidDefinition::flattened(
        named("WGS 84"),
        length(6_378_137.0),
        298.257223563,
        "Earth",
    );
    let datum = GeodeticDatum::new(
        named("World Geodetic System 1984"),
        ellipsoid,
        PrimeMeridian::new(named("Greenwich"), angle(0.0)),
    );
    let base = GeodeticCrs::new(
        named("WGS 84"),
        datum,
        CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
    )
    .unwrap();
    let conversion = Conversion::mercator_variant_a(
        named(""),
        angle(0.0),
        angle(1.0),
        scale(0.99),
        length(2.0),
        length(3.0),
    )
    .unwrap();
    let projected = ProjectedCrs::new(
        named("my CRS"),
        Arc::new(base),
        Arc::new(conversion),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap();
    let conversion = projected.conversion().as_ref().clone();
    let ellipsoid = projected.base().ellipsoid().clone();

    // A code of 0 without a name gives nothing.
    assert_eq!(conversion.to_method(0, &ellipsoid), None);

    let other = conversion.to_method(VARIANT_B, &ellipsoid).unwrap();
    assert!(!other.is_equivalent_to(&conversion, Criterion::Strict));
    assert!(other.is_equivalent_on(
        Some(&ellipsoid),
        &conversion,
        Some(&ellipsoid),
        Criterion::Equivalent
    ));

    let code = MethodMapping::from_wkt2_name("Mercator (variant B)")
        .unwrap()
        .epsg_code;
    assert_eq!(code, VARIANT_B);
    let from_name = conversion.to_method(code, &ellipsoid).unwrap();
    assert!(from_name.is_equivalent_to(&other, Criterion::Strict));

    let back = conversion.to_method(VARIANT_A, &ellipsoid).unwrap();
    assert!(conversion.is_equivalent_to(&back, Criterion::Strict));
}

// Upstream: test_c_api.cpp CApi.proj_coordoperation_create_inverse
#[test]
fn an_operation_inverts_to_its_pipeline() {
    let text = "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
        +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step \
        +proj=cart +ellps=evrst30 +step +proj=helmert +x=293 +y=836 +z=318 \
        +rx=0.5 +ry=1.6 +rz=-2.8 +s=2.1 +convention=position_vector +step +inv \
        +proj=cart +ellps=WGS84 +step +proj=pop +v_3 +step +proj=unitconvert \
        +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1";
    let UserObject::Operation(operation) = UserInputReader::new().read(text).unwrap() else {
        panic!("not an operation");
    };
    let inverse = operation.inverse().unwrap();
    let options = ProjStringOptions::new()
        .with_multi_line(true)
        .with_indentation(4)
        .with_line_length(40);
    assert_eq!(
        inverse.to_proj_string(&options).unwrap(),
        "+proj=pipeline\n    +step +proj=axisswap +order=2,1\n    +step +proj=unitconvert +xy_in=deg\n          +xy_out=rad\n    +step +proj=push +v_3\n    +step +proj=cart +ellps=WGS84\n    +step +inv +proj=helmert +x=293\n          +y=836 +z=318 +rx=0.5 +ry=1.6\n          +rz=-2.8 +s=2.1\n          +convention=position_vector\n    +step +inv +proj=cart +ellps=evrst30\n    +step +proj=pop +v_3\n    +step +proj=unitconvert +xy_in=rad\n          +xy_out=deg\n    +step +proj=axisswap +order=2,1"
    );
}
