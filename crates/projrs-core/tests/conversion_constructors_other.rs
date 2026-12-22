// Upstream: PROJ/test/unit/test_operation.cpp
// Upstream: PROJ/test/unit/test_c_api.cpp

//! Constructor tests for conversions without an `*_export` upstream test.

#![allow(clippy::unwrap_used)]

use projrs_core::conversion::Conversion;
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

fn deg(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::DEGREE)
}
fn metre(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}
fn unity(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::SCALE_UNITY)
}

fn proj(conv: &Conversion) -> String {
    conv.to_proj_string(&ProjStringOptions::new()).unwrap()
}
fn wkt2(conv: &Conversion) -> String {
    conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
        .unwrap()
}

// Upstream: test_operation.cpp operation.createAxisOrderReversal
#[test]
fn create_axis_order_reversal() {
    for (is_3d, name) in [
        (false, "Axis Order Reversal (2D)"),
        (true, "Axis Order Reversal (Geographic3D horizontal)"),
    ] {
        let conv = Conversion::axis_order_reversal(ObjectProperties::new(""), is_3d).unwrap();
        assert!(conv.validate_parameters().is_empty());
        assert_eq!(conv.properties().name(), name);
    }
}

// Upstream: test_operation.cpp operation.createChangeVerticalUnit
#[test]
fn create_change_vertical_unit() {
    for factor in [Some(unity(1.0)), None] {
        let conv = Conversion::change_vertical_unit(ObjectProperties::new(""), factor).unwrap();
        assert!(conv.validate_parameters().is_empty());
    }
    assert_eq!(
        Conversion::change_vertical_unit(ObjectProperties::new(""), Some(unity(2.0)))
            .unwrap()
            .properties()
            .name(),
        "Change of Vertical Unit"
    );
    assert_eq!(
        Conversion::change_vertical_unit(ObjectProperties::new(""), None)
            .unwrap()
            .properties()
            .name(),
        "Change of Vertical Unit"
    );
}

// Upstream: test_operation.cpp operation.createGeographicGeocentric
#[test]
fn create_geographic_geocentric() {
    let conv = Conversion::geographic_geocentric(ObjectProperties::new("")).unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        conv.properties().name(),
        "Geographic/geocentric conversions"
    );
}

// Upstream: test_operation.cpp operation.createEquidistantCylindrical
#[test]
fn create_equidistant_cylindrical() {
    let conv = Conversion::equidistant_cylindrical(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=eqc +lat_ts=1 +lat_0=0 +lon_0=2 +x_0=3 +y_0=4"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Equidistant Cylindrical\",\n\
         \x20   METHOD[\"Equidistant Cylindrical\",\n\
         \x20       ID[\"EPSG\",1028]],\n\
         \x20   PARAMETER[\"Latitude of 1st standard parallel\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8823]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        conv.to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal)).unwrap(),
        "PROJECTION[\"Equirectangular\"],\n\
         PARAMETER[\"standard_parallel_1\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.createEquidistantCylindricalSpherical
#[test]
fn create_equidistant_cylindrical_spherical() {
    let conv = Conversion::equidistant_cylindrical_spherical(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=eqc +lat_ts=1 +lat_0=0 +lon_0=2 +x_0=3 +y_0=4"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Equidistant Cylindrical (Spherical)\",\n\
         \x20   METHOD[\"Equidistant Cylindrical (Spherical)\",\n\
         \x20       ID[\"EPSG\",1029]],\n\
         \x20   PARAMETER[\"Latitude of 1st standard parallel\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8823]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
}

// Upstream: test_operation.cpp operation.polar_stereographic_variant_B_export_positive_lat
#[test]
fn polar_stereographic_variant_b_export_positive_lat() {
    let conv = Conversion::polar_stereographic_variant_b(
        ObjectProperties::new(""),
        deg(70.0),
        deg(2.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=stere +lat_0=90 +lat_ts=70 +lon_0=2 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Polar Stereographic (variant B)\",\n\
         \x20   METHOD[\"Polar Stereographic (variant B)\",\n\
         \x20       ID[\"EPSG\",9829]],\n\
         \x20   PARAMETER[\"Latitude of standard parallel\",70,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8832]],\n\
         \x20   PARAMETER[\"Longitude of origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8833]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        conv.to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal)).unwrap(),
        "PROJECTION[\"Polar_Stereographic\"],\n\
         PARAMETER[\"latitude_of_origin\",70],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.polar_stereographic_variant_B_export_negative_lat
#[test]
fn polar_stereographic_variant_b_export_negative_lat() {
    let conv = Conversion::polar_stereographic_variant_b(
        ObjectProperties::new(""),
        deg(-70.0),
        deg(2.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=stere +lat_0=-90 +lat_ts=-70 +lon_0=2 +x_0=4 +y_0=5"
    );
}

// Upstream: test_c_api.cpp CApi.proj_create_derived_geographic_crs
#[test]
fn pole_rotation_grib_convention() {
    let conv = Conversion::pole_rotation_grib_convention(
        ObjectProperties::new(""),
        deg(2.0),
        deg(3.0),
        deg(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Pole rotation (GRIB convention)\",\n\
         \x20   METHOD[\"Pole rotation (GRIB convention)\"],\n\
         \x20   PARAMETER[\"Latitude of the southern pole (GRIB convention)\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]],\n\
         \x20   PARAMETER[\"Longitude of the southern pole (GRIB convention)\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]],\n\
         \x20   PARAMETER[\"Axis rotation (GRIB convention)\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]]]"
    );
}

// Upstream: test_c_api.cpp CApi.proj_create_derived_geographic_crs_netcdf_cf
#[test]
fn pole_rotation_netcdf_cf_convention() {
    let conv = Conversion::pole_rotation_net_cdfcf_convention(
        ObjectProperties::new(""),
        deg(2.0),
        deg(3.0),
        deg(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Pole rotation (netCDF CF convention)\",\n\
         \x20   METHOD[\"Pole rotation (netCDF CF convention)\"],\n\
         \x20   PARAMETER[\"Grid north pole latitude (netCDF CF convention)\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]],\n\
         \x20   PARAMETER[\"Grid north pole longitude (netCDF CF convention)\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]],\n\
         \x20   PARAMETER[\"North pole grid longitude (netCDF CF convention)\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]]]"
    );
}

#[test]
fn tunisia_mapping_grid_constructor() {
    let conv = Conversion::tunisia_mapping_grid(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert_eq!(conv.validate_parameters(), Vec::<String>::new());
    assert_eq!(conv.properties().name(), "Tunisia Mining Grid");
}

#[test]
fn other_conversions_validate_parameters() {
    let cases = [
        Conversion::height_depth_reversal(ObjectProperties::new("")).unwrap(),
        Conversion::geographic_2d_offsets(ObjectProperties::new(""), deg(1.0), deg(2.0)).unwrap(),
        Conversion::geographic_3d_offsets(
            ObjectProperties::new(""),
            deg(1.0),
            deg(2.0),
            metre(3.0),
        )
        .unwrap(),
        Conversion::geographic_2d_with_height_offsets(
            ObjectProperties::new(""),
            deg(1.0),
            deg(2.0),
            metre(3.0),
        )
        .unwrap(),
        Conversion::vertical_offset(ObjectProperties::new(""), metre(1.0)).unwrap(),
    ];
    for conv in &cases {
        assert!(
            conv.validate_parameters().is_empty(),
            "{}",
            conv.properties().name()
        );
    }
}
