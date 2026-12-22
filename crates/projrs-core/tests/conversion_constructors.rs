// Upstream: PROJ/test/unit/test_operation.cpp

//! Upstream conversion export tests, ported from `test_operation.cpp`.

#![allow(clippy::unwrap_used)]

use projrs_core::conversion::{Conversion, FalseCoordinates, NaturalOriginPoints};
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
fn proj_approx(conv: &Conversion) -> String {
    conv.to_proj_string(&ProjStringOptions::new().with_approx_tmerc(true))
        .unwrap()
}
fn wkt2(conv: &Conversion) -> String {
    conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
        .unwrap()
}
fn wkt1(conv: &Conversion) -> String {
    conv.to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal)).unwrap()
}

// Upstream: test_operation.cpp operation.utm_export
#[test]
fn utm_export() {
    let conv = Conversion::utm(ObjectProperties::new(""), 1, false).unwrap();
    assert_eq!(proj(&conv), "+proj=utm +zone=1 +south");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"UTM zone 1S\",\n\
         \x20   METHOD[\"Transverse Mercator\",\n\
         \x20       ID[\"EPSG\",9807]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",0,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",-177,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",0.9996,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",500000,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",10000000,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]],\n\
         \x20   ID[\"EPSG\",16101]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Transverse_Mercator\"],\n\
         PARAMETER[\"latitude_of_origin\",0],\n\
         PARAMETER[\"central_meridian\",-177],\n\
         PARAMETER[\"scale_factor\",0.9996],\n\
         PARAMETER[\"false_easting\",500000],\n\
         PARAMETER[\"false_northing\",10000000]"
    );
}

// Upstream: test_operation.cpp operation.tmerc_export
#[test]
fn tmerc_export() {
    let conv = Conversion::transverse_mercator(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        unity(3.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=tmerc +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
    assert_eq!(
        proj_approx(&conv),
        "+proj=tmerc +approx +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Transverse Mercator\",\n\
         \x20   METHOD[\"Transverse Mercator\",\n\
         \x20       ID[\"EPSG\",9807]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",3,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Transverse_Mercator\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"scale_factor\",3],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.gstmerc_export
#[test]
fn gstmerc_export() {
    let conv = Conversion::gauss_schreiber_transverse_mercator(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        unity(3.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=gstmerc +lat_0=1 +lon_0=2 +k_0=3 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Gauss Schreiber Transverse Mercator\",\n\
         \x20   METHOD[\"Gauss Schreiber Transverse Mercator\"],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",3,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Gauss_Schreiber_Transverse_Mercator\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"scale_factor\",3],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.tmerc_south_oriented_export
#[test]
fn tmerc_south_oriented_export() {
    let conv = Conversion::transverse_mercator_south_oriented(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        unity(3.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    // False easting/northing != 0 not supported
    assert!(conv.to_proj_string(&ProjStringOptions::new()).is_err());

    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Transverse Mercator (South Orientated)\",\n\
         \x20   METHOD[\"Transverse Mercator (South Orientated)\",\n\
         \x20       ID[\"EPSG\",9808]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",3,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Transverse_Mercator_South_Orientated\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"scale_factor\",3],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.tped_export
#[test]
fn tped_export() {
    let conv = Conversion::two_point_equidistant(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=tpeqd +lat_1=1 +lon_1=2 +lat_2=3 +lon_2=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019).with_simulated_id(true))
            .unwrap(),
        "CONVERSION[\"Two Point Equidistant\",\n\
         \x20   METHOD[\"Two Point Equidistant\"],\n\
         \x20   PARAMETER[\"Latitude of 1st point\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Longitude of 1st point\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Latitude of 2nd point\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Longitude of 2nd point\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"False easting\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Two_Point_Equidistant\"],\n\
         PARAMETER[\"Latitude_Of_1st_Point\",1],\n\
         PARAMETER[\"Longitude_Of_1st_Point\",2],\n\
         PARAMETER[\"Latitude_Of_2nd_Point\",3],\n\
         PARAMETER[\"Longitude_Of_2nd_Point\",4],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.tmg_export
#[test]
fn tmg_export() {
    let conv = Conversion::tunisia_mining_grid(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.to_proj_string(&ProjStringOptions::new()).is_err());
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Tunisia Mining Grid\",\n\
         \x20   METHOD[\"Tunisia Mining Grid\",\n\
         \x20       ID[\"EPSG\",9816]],\n\
         \x20   PARAMETER[\"Latitude of false origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8821]],\n\
         \x20   PARAMETER[\"Longitude of false origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8822]],\n\
         \x20   PARAMETER[\"Easting at false origin\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8826]],\n\
         \x20   PARAMETER[\"Northing at false origin\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8827]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Tunisia_Mining_Grid\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.aea_export
#[test]
fn aea_export() {
    let conv = Conversion::albers_equal_area(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=aea +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Albers Equal Area\",\n\
         \x20   METHOD[\"Albers Equal Area\",\n\
         \x20       ID[\"EPSG\",9822]],\n\
         \x20   PARAMETER[\"Latitude of false origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8821]],\n\
         \x20   PARAMETER[\"Longitude of false origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8822]],\n\
         \x20   PARAMETER[\"Latitude of 1st standard parallel\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8823]],\n\
         \x20   PARAMETER[\"Latitude of 2nd standard parallel\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8824]],\n\
         \x20   PARAMETER[\"Easting at false origin\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8826]],\n\
         \x20   PARAMETER[\"Northing at false origin\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8827]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Albers_Conic_Equal_Area\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"standard_parallel_1\",3],\n\
         PARAMETER[\"standard_parallel_2\",4],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.azimuthal_equidistant_export
#[test]
fn azimuthal_equidistant_export() {
    let conv = Conversion::azimuthal_equidistant(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert_eq!(proj(&conv), "+proj=aeqd +lat_0=1 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Azimuthal Equidistant\",\n\
         \x20   METHOD[\"Azimuthal Equidistant\",\n\
         \x20       ID[\"EPSG\",1125]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Azimuthal_Equidistant\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.guam_projection_export
#[test]
fn guam_projection_export() {
    let conv = Conversion::guam_projection(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=aeqd +guam +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Guam Projection\",\n\
         \x20   METHOD[\"Guam Projection\",\n\
         \x20       ID[\"EPSG\",9831]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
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
    assert!(conv.to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal)).is_err());
}

// Upstream: test_operation.cpp operation.bonne_export
#[test]
fn bonne_export() {
    let conv = Conversion::bonne(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert_eq!(proj(&conv), "+proj=bonne +lat_1=1 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Bonne\",\n\
         \x20   METHOD[\"Bonne\",\n\
         \x20       ID[\"EPSG\",9827]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Bonne\"],\n\
         PARAMETER[\"standard_parallel_1\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.lambert_cylindrical_equal_area_spherical_export
#[test]
fn lambert_cylindrical_equal_area_spherical_export() {
    let conv = Conversion::lambert_cylindrical_equal_area_spherical(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=cea +R_A +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Cylindrical Equal Area (Spherical)\",\n\
         \x20   METHOD[\"Lambert Cylindrical Equal Area (Spherical)\",\n\
         \x20       ID[\"EPSG\",9834]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Cylindrical_Equal_Area\"],\n\
         PARAMETER[\"standard_parallel_1\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.lambert_cylindrical_equal_area_export
#[test]
fn lambert_cylindrical_equal_area_export() {
    let conv = Conversion::lambert_cylindrical_equal_area(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert_eq!(proj(&conv), "+proj=cea +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Cylindrical Equal Area\",\n\
         \x20   METHOD[\"Lambert Cylindrical Equal Area\",\n\
         \x20       ID[\"EPSG\",9835]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Cylindrical_Equal_Area\"],\n\
         PARAMETER[\"standard_parallel_1\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.lcc1sp_export
#[test]
fn lcc1sp_export() {
    let conv = Conversion::lambert_conic_conformal_1sp(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        unity(3.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=lcc +lat_1=1 +lat_0=1 +lon_0=2 +k_0=3 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Conic Conformal (1SP)\",\n\
         \x20   METHOD[\"Lambert Conic Conformal (1SP)\",\n\
         \x20       ID[\"EPSG\",9801]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",3,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Lambert_Conformal_Conic_1SP\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"scale_factor\",3],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.lcc1sp_variant_b_export
#[test]
fn lcc1sp_variant_b_export() {
    let conv = Conversion::lambert_conic_conformal_1sp_variant_b(
        ObjectProperties::new(""),
        deg(1.0),
        unity(2.0),
        deg(3.0),
        deg(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Conic Conformal (1SP variant B)\",\n\
         \x20   METHOD[\"Lambert Conic Conformal (1SP variant B)\",\n\
         \x20       ID[\"EPSG\",1102]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",2,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"Latitude of false origin\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8821]],\n\
         \x20   PARAMETER[\"Longitude of false origin\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8822]],\n\
         \x20   PARAMETER[\"Easting at false origin\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8826]],\n\
         \x20   PARAMETER[\"Northing at false origin\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8827]]]"
    );
}

// Upstream: test_operation.cpp operation.lcc2sp_export
#[test]
fn lcc2sp_export() {
    let conv = Conversion::lambert_conic_conformal_2sp(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=lcc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Conic Conformal (2SP)\",\n\
         \x20   METHOD[\"Lambert Conic Conformal (2SP)\",\n\
         \x20       ID[\"EPSG\",9802]],\n\
         \x20   PARAMETER[\"Latitude of false origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8821]],\n\
         \x20   PARAMETER[\"Longitude of false origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8822]],\n\
         \x20   PARAMETER[\"Latitude of 1st standard parallel\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8823]],\n\
         \x20   PARAMETER[\"Latitude of 2nd standard parallel\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8824]],\n\
         \x20   PARAMETER[\"Easting at false origin\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8826]],\n\
         \x20   PARAMETER[\"Northing at false origin\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8827]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Lambert_Conformal_Conic_2SP\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"standard_parallel_1\",3],\n\
         PARAMETER[\"standard_parallel_2\",4],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.lcc2sp_michigan_export
#[test]
fn lcc2sp_michigan_export() {
    let conv = Conversion::lambert_conic_conformal_2sp_michigan(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        FalseCoordinates {
            easting: metre(5.0),
            northing: metre(6.0),
        },
        unity(7.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=lcc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6 +k_0=7"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Conic Conformal (2SP Michigan)\",\n\
         \x20   METHOD[\"Lambert Conic Conformal (2SP Michigan)\",\n\
         \x20       ID[\"EPSG\",1051]],\n\
         \x20   PARAMETER[\"Latitude of false origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8821]],\n\
         \x20   PARAMETER[\"Longitude of false origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8822]],\n\
         \x20   PARAMETER[\"Latitude of 1st standard parallel\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8823]],\n\
         \x20   PARAMETER[\"Latitude of 2nd standard parallel\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8824]],\n\
         \x20   PARAMETER[\"Easting at false origin\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8826]],\n\
         \x20   PARAMETER[\"Northing at false origin\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8827]],\n\
         \x20   PARAMETER[\"Ellipsoid scaling factor\",7,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",1038]]]"
    );
    assert!(conv.to_wkt(&WktOptions::new(WktVersion::Wkt1Gdal)).is_err());
}

// Upstream: test_operation.cpp operation.lcc2sp_belgium_export
#[test]
fn lcc2sp_belgium_export() {
    let conv = Conversion::lambert_conic_conformal_2sp_belgium(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=lcc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Conic Conformal (2SP Belgium)\",\n\
         \x20   METHOD[\"Lambert Conic Conformal (2SP Belgium)\",\n\
         \x20       ID[\"EPSG\",9803]],\n\
         \x20   PARAMETER[\"Latitude of false origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8821]],\n\
         \x20   PARAMETER[\"Longitude of false origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8822]],\n\
         \x20   PARAMETER[\"Latitude of 1st standard parallel\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8823]],\n\
         \x20   PARAMETER[\"Latitude of 2nd standard parallel\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8824]],\n\
         \x20   PARAMETER[\"Easting at false origin\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8826]],\n\
         \x20   PARAMETER[\"Northing at false origin\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8827]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Lambert_Conformal_Conic_2SP_Belgium\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"standard_parallel_1\",3],\n\
         PARAMETER[\"standard_parallel_2\",4],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.cassini_soldner_export
#[test]
fn cassini_soldner_export() {
    let conv = Conversion::cassini_soldner(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=cass +lat_0=1 +lon_0=2 +x_0=4 +y_0=5");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Cassini-Soldner\",\n\
         \x20   METHOD[\"Cassini-Soldner\",\n\
         \x20       ID[\"EPSG\",9806]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Cassini_Soldner\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.equidistant_conic_export
#[test]
fn equidistant_conic_export() {
    let conv = Conversion::equidistant_conic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=eqdc +lat_0=1 +lon_0=2 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Equidistant Conic\",\n\
         \x20   METHOD[\"Equidistant Conic\",\n\
         \x20       ID[\"EPSG\",1119]],\n\
         \x20   PARAMETER[\"Latitude of false origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8821]],\n\
         \x20   PARAMETER[\"Longitude of false origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8822]],\n\
         \x20   PARAMETER[\"Latitude of 1st standard parallel\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8823]],\n\
         \x20   PARAMETER[\"Latitude of 2nd standard parallel\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8824]],\n\
         \x20   PARAMETER[\"Easting at false origin\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8826]],\n\
         \x20   PARAMETER[\"Northing at false origin\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8827]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Equidistant_Conic\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"standard_parallel_1\",3],\n\
         PARAMETER[\"standard_parallel_2\",4],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.eckert_export
#[test]
fn eckert_export() {
    let constructors = [
        Conversion::eckert_i,
        Conversion::eckert_ii,
        Conversion::eckert_iii,
        Conversion::eckert_iv,
        Conversion::eckert_v,
        Conversion::eckert_vi,
    ];
    let numbers = ["1", "2", "3", "4", "5", "6"];
    let latin_numbers = ["I", "II", "III", "IV", "V", "VI"];
    for (i, constructor) in constructors.iter().enumerate() {
        let conv =
            constructor(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0)).unwrap();
        assert!(conv.validate_parameters().is_empty());
        assert_eq!(
            proj(&conv),
            format!("+proj=eck{} +lon_0=1 +x_0=2 +y_0=3", numbers[i])
        );
        assert_eq!(
            wkt2(&conv),
            format!(
                "CONVERSION[\"Eckert {n}\",\n\
                 \x20   METHOD[\"Eckert {n}\"],\n\
                 \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
                 \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
                 \x20       ID[\"EPSG\",8802]],\n\
                 \x20   PARAMETER[\"False easting\",2,\n\
                 \x20       LENGTHUNIT[\"metre\",1],\n\
                 \x20       ID[\"EPSG\",8806]],\n\
                 \x20   PARAMETER[\"False northing\",3,\n\
                 \x20       LENGTHUNIT[\"metre\",1],\n\
                 \x20       ID[\"EPSG\",8807]]]",
                n = latin_numbers[i]
            )
        );
        assert_eq!(
            wkt1(&conv),
            format!(
                "PROJECTION[\"Eckert_{n}\"],\n\
                 PARAMETER[\"central_meridian\",1],\n\
                 PARAMETER[\"false_easting\",2],\n\
                 PARAMETER[\"false_northing\",3]",
                n = latin_numbers[i]
            )
        );
    }
}

// Upstream: test_operation.cpp operation.gall_export
#[test]
fn gall_export() {
    let conv =
        Conversion::gall(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0)).unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=gall +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Gall Stereographic\",\n\
         \x20   METHOD[\"Gall Stereographic\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Gall_Stereographic\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"false_easting\",2],\n\
         PARAMETER[\"false_northing\",3]"
    );
}

// Upstream: test_operation.cpp operation.goode_homolosine_export
#[test]
fn goode_homolosine_export() {
    let conv =
        Conversion::goode_homolosine(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0))
            .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=goode +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Goode Homolosine\",\n\
         \x20   METHOD[\"Goode Homolosine\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Goode_Homolosine\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"false_easting\",2],\n\
         PARAMETER[\"false_northing\",3]"
    );
}

// Upstream: test_operation.cpp operation.interrupted_goode_homolosine_export
#[test]
fn interrupted_goode_homolosine_export() {
    let conv = Conversion::interrupted_goode_homolosine(
        ObjectProperties::new(""),
        deg(1.0),
        metre(2.0),
        metre(3.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=igh +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Interrupted Goode Homolosine\",\n\
         \x20   METHOD[\"Interrupted Goode Homolosine\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Interrupted_Goode_Homolosine\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"false_easting\",2],\n\
         PARAMETER[\"false_northing\",3]"
    );
}

// Upstream: test_operation.cpp operation.geostationary_satellite_sweep_x_export
#[test]
fn geostationary_satellite_sweep_x_export() {
    let conv = Conversion::geostationary_satellite_sweep_x(
        ObjectProperties::new(""),
        deg(1.0),
        metre(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=geos +sweep=x +lon_0=1 +h=2 +x_0=3 +y_0=4"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Geostationary Satellite (Sweep X)\",\n\
         \x20   METHOD[\"Geostationary Satellite (Sweep X)\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Satellite Height\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1,\n\
         \x20           ID[\"EPSG\",9001]]],\n\
         \x20   PARAMETER[\"False easting\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
}

// Upstream: test_operation.cpp operation.geostationary_satellite_sweep_y_export
#[test]
fn geostationary_satellite_sweep_y_export() {
    let conv = Conversion::geostationary_satellite_sweep_y(
        ObjectProperties::new(""),
        deg(1.0),
        metre(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=geos +lon_0=1 +h=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Geostationary Satellite (Sweep Y)\",\n\
         \x20   METHOD[\"Geostationary Satellite (Sweep Y)\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Satellite Height\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1,\n\
         \x20           ID[\"EPSG\",9001]]],\n\
         \x20   PARAMETER[\"False easting\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Geostationary_Satellite\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"satellite_height\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.gnomonic_export
#[test]
fn gnomonic_export() {
    let conv = Conversion::gnomonic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=gnom +lat_0=1 +lon_0=2 +x_0=4 +y_0=5");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Gnomonic\",\n\
         \x20   METHOD[\"Gnomonic\"],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Gnomonic\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_variant_A_export
#[test]
fn hotine_oblique_mercator_variant_a_export() {
    let conv = Conversion::hotine_oblique_mercator_variant_a(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        unity(5.0),
        FalseCoordinates {
            easting: metre(6.0),
            northing: metre(7.0),
        },
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=omerc +no_uoff +lat_0=1 +lonc=2 +alpha=3 +gamma=4 +k=5 +x_0=6 +y_0=7"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Hotine Oblique Mercator (variant A)\",\n\
         \x20   METHOD[\"Hotine Oblique Mercator (variant A)\",\n\
         \x20       ID[\"EPSG\",9812]],\n\
         \x20   PARAMETER[\"Latitude of projection centre\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8811]],\n\
         \x20   PARAMETER[\"Longitude of projection centre\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8812]],\n\
         \x20   PARAMETER[\"Azimuth at projection centre\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8813]],\n\
         \x20   PARAMETER[\"Angle from Rectified to Skew Grid\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8814]],\n\
         \x20   PARAMETER[\"Scale factor at projection centre\",5,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8815]],\n\
         \x20   PARAMETER[\"False easting\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",7,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Hotine_Oblique_Mercator\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"azimuth\",3],\n\
         PARAMETER[\"rectified_grid_angle\",4],\n\
         PARAMETER[\"scale_factor\",5],\n\
         PARAMETER[\"false_easting\",6],\n\
         PARAMETER[\"false_northing\",7]"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_variant_B_export
#[test]
fn hotine_oblique_mercator_variant_b_export() {
    let conv = Conversion::hotine_oblique_mercator_variant_b(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        deg(4.0),
        unity(5.0),
        FalseCoordinates {
            easting: metre(6.0),
            northing: metre(7.0),
        },
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=omerc +lat_0=1 +lonc=2 +alpha=3 +gamma=4 +k=5 +x_0=6 +y_0=7"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Hotine Oblique Mercator (variant B)\",\n\
         \x20   METHOD[\"Hotine Oblique Mercator (variant B)\",\n\
         \x20       ID[\"EPSG\",9815]],\n\
         \x20   PARAMETER[\"Latitude of projection centre\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8811]],\n\
         \x20   PARAMETER[\"Longitude of projection centre\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8812]],\n\
         \x20   PARAMETER[\"Azimuth at projection centre\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8813]],\n\
         \x20   PARAMETER[\"Angle from Rectified to Skew Grid\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8814]],\n\
         \x20   PARAMETER[\"Scale factor at projection centre\",5,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8815]],\n\
         \x20   PARAMETER[\"Easting at projection centre\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8816]],\n\
         \x20   PARAMETER[\"Northing at projection centre\",7,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8817]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Hotine_Oblique_Mercator_Azimuth_Center\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"azimuth\",3],\n\
         PARAMETER[\"rectified_grid_angle\",4],\n\
         PARAMETER[\"scale_factor\",5],\n\
         PARAMETER[\"false_easting\",6],\n\
         PARAMETER[\"false_northing\",7]"
    );
}

// Upstream: test_operation.cpp operation.hotine_oblique_mercator_two_point_natural_origin_export
#[test]
fn hotine_oblique_mercator_two_point_natural_origin_export() {
    let conv = Conversion::hotine_oblique_mercator_two_point_natural_origin(
        ObjectProperties::new(""),
        deg(1.0),
        NaturalOriginPoints {
            latitude_point1: deg(2.0),
            longitude_point1: deg(3.0),
            latitude_point2: deg(4.0),
            longitude_point2: deg(5.0),
        },
        unity(6.0),
        FalseCoordinates {
            easting: metre(7.0),
            northing: metre(8.0),
        },
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=omerc +lat_0=1 +lat_1=2 +lon_1=3 +lat_2=4 +lon_2=5 +k=6 +x_0=7 +y_0=8"
    );
    assert_eq!(
        conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019).with_simulated_id(true))
            .unwrap(),
        "CONVERSION[\"Hotine Oblique Mercator Two Point Natural Origin\",\n\
         \x20   METHOD[\"Hotine Oblique Mercator Two Point Natural Origin\"],\n\
         \x20   PARAMETER[\"Latitude of projection centre\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8811]],\n\
         \x20   PARAMETER[\"Latitude of 1st point\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Longitude of 1st point\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Latitude of 2nd point\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Longitude of 2nd point\",5,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Scale factor at projection centre\",6,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8815]],\n\
         \x20   PARAMETER[\"Easting at projection centre\",7,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8816]],\n\
         \x20   PARAMETER[\"Northing at projection centre\",8,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8817]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Hotine_Oblique_Mercator_Two_Point_Natural_Origin\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"latitude_of_point_1\",2],\n\
         PARAMETER[\"longitude_of_point_1\",3],\n\
         PARAMETER[\"latitude_of_point_2\",4],\n\
         PARAMETER[\"longitude_of_point_2\",5],\n\
         PARAMETER[\"scale_factor\",6],\n\
         PARAMETER[\"false_easting\",7],\n\
         PARAMETER[\"false_northing\",8]"
    );
}

// Upstream: test_operation.cpp operation.laborde_oblique_mercator_export
#[test]
fn laborde_oblique_mercator_export() {
    let conv = Conversion::laborde_oblique_mercator(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        unity(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=labrd +lat_0=1 +lon_0=2 +azi=3 +k=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019).with_simulated_id(true))
            .unwrap(),
        "CONVERSION[\"Laborde Oblique Mercator\",\n\
         \x20   METHOD[\"Laborde Oblique Mercator\",\n\
         \x20       ID[\"EPSG\",9813]],\n\
         \x20   PARAMETER[\"Latitude of projection centre\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8811]],\n\
         \x20   PARAMETER[\"Longitude of projection centre\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8812]],\n\
         \x20   PARAMETER[\"Azimuth at projection centre\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8813]],\n\
         \x20   PARAMETER[\"Scale factor at projection centre\",4,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8815]],\n\
         \x20   PARAMETER[\"False easting\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Laborde_Oblique_Mercator\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"azimuth\",3],\n\
         PARAMETER[\"scale_factor\",4],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.imw_polyconic_export
#[test]
fn imw_polyconic_export() {
    let conv = Conversion::international_map_world_polyconic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(3.0),
        deg(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=imw_p +lon_0=1 +lat_1=3 +lat_2=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"International Map of the World Polyconic\",\n\
         \x20   METHOD[\"International Map of the World Polyconic\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Latitude of 1st point\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]],\n\
         \x20   PARAMETER[\"Latitude of 2nd point\",4,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433,\n\
         \x20           ID[\"EPSG\",9122]]],\n\
         \x20   PARAMETER[\"False easting\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"International_Map_of_the_World_Polyconic\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"Latitude_Of_1st_Point\",3],\n\
         PARAMETER[\"Latitude_Of_2nd_Point\",4],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.krovak_north_oriented_export
#[test]
fn krovak_north_oriented_export() {
    let conv = Conversion::krovak_north_oriented(
        ObjectProperties::new(""),
        deg(49.5),
        deg(42.5),
        deg(30.2881397527778),
        deg(78.5),
        unity(0.9999),
        FalseCoordinates {
            easting: metre(5.0),
            northing: metre(6.0),
        },
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=krovak +lat_0=49.5 +lon_0=42.5 +alpha=30.2881397527778 +k=0.9999 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Krovak (North Orientated)\",\n\
         \x20   METHOD[\"Krovak (North Orientated)\",\n\
         \x20       ID[\"EPSG\",1041]],\n\
         \x20   PARAMETER[\"Latitude of projection centre\",49.5,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8811]],\n\
         \x20   PARAMETER[\"Longitude of origin\",42.5,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8833]],\n\
         \x20   PARAMETER[\"Co-latitude of cone axis\",30.2881397527778,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",1036]],\n\
         \x20   PARAMETER[\"Latitude of pseudo standard parallel\",78.5,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8818]],\n\
         \x20   PARAMETER[\"Scale factor on pseudo standard parallel\",0.9999,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8819]],\n\
         \x20   PARAMETER[\"False easting\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Krovak\"],\n\
         PARAMETER[\"latitude_of_center\",49.5],\n\
         PARAMETER[\"longitude_of_center\",42.5],\n\
         PARAMETER[\"azimuth\",30.2881397527778],\n\
         PARAMETER[\"pseudo_standard_parallel_1\",78.5],\n\
         PARAMETER[\"scale_factor\",0.9999],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.krovak_export
#[test]
fn krovak_export() {
    let conv = Conversion::krovak(
        ObjectProperties::new(""),
        deg(49.5),
        deg(42.5),
        deg(30.2881397527778),
        deg(78.5),
        unity(0.9999),
        FalseCoordinates {
            easting: metre(5.0),
            northing: metre(6.0),
        },
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=krovak +axis=swu +lat_0=49.5 +lon_0=42.5 +alpha=30.2881397527778 +k=0.9999 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Krovak\",\n\
         \x20   METHOD[\"Krovak\",\n\
         \x20       ID[\"EPSG\",9819]],\n\
         \x20   PARAMETER[\"Latitude of projection centre\",49.5,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8811]],\n\
         \x20   PARAMETER[\"Longitude of origin\",42.5,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8833]],\n\
         \x20   PARAMETER[\"Co-latitude of cone axis\",30.2881397527778,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",1036]],\n\
         \x20   PARAMETER[\"Latitude of pseudo standard parallel\",78.5,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8818]],\n\
         \x20   PARAMETER[\"Scale factor on pseudo standard parallel\",0.9999,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8819]],\n\
         \x20   PARAMETER[\"False easting\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Krovak\"],\n\
         PARAMETER[\"latitude_of_center\",49.5],\n\
         PARAMETER[\"longitude_of_center\",42.5],\n\
         PARAMETER[\"azimuth\",30.2881397527778],\n\
         PARAMETER[\"pseudo_standard_parallel_1\",78.5],\n\
         PARAMETER[\"scale_factor\",0.9999],\n\
         PARAMETER[\"false_easting\",5],\n\
         PARAMETER[\"false_northing\",6]"
    );
}

// Upstream: test_operation.cpp operation.lambert_azimuthal_equal_area_export
#[test]
fn lambert_azimuthal_equal_area_export() {
    let conv = Conversion::lambert_azimuthal_equal_area(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=laea +lat_0=1 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Lambert Azimuthal Equal Area\",\n\
         \x20   METHOD[\"Lambert Azimuthal Equal Area\",\n\
         \x20       ID[\"EPSG\",9820]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Lambert_Azimuthal_Equal_Area\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.miller_cylindrical_export
#[test]
fn miller_cylindrical_export() {
    let conv =
        Conversion::miller_cylindrical(ObjectProperties::new(""), deg(2.0), metre(3.0), metre(4.0))
            .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=mill +R_A +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Miller Cylindrical\",\n\
         \x20   METHOD[\"Miller Cylindrical\"],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Miller_Cylindrical\"],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.mercator_variant_A_export
#[test]
fn mercator_variant_a_export() {
    let conv = Conversion::mercator_variant_a(
        ObjectProperties::new(""),
        deg(0.0),
        deg(1.0),
        unity(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=merc +lon_0=1 +k=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Mercator (variant A)\",\n\
         \x20   METHOD[\"Mercator (variant A)\",\n\
         \x20       ID[\"EPSG\",9804]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",0,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",2,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Mercator_1SP\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"scale_factor\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.mercator_variant_B_export
#[test]
fn mercator_variant_b_export() {
    let conv = Conversion::mercator_variant_b(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=merc +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Mercator (variant B)\",\n\
         \x20   METHOD[\"Mercator (variant B)\",\n\
         \x20       ID[\"EPSG\",9805]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Mercator_2SP\"],\n\
         PARAMETER[\"standard_parallel_1\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.webmerc_export
#[test]
fn webmerc_export() {
    let conv = Conversion::popular_visualisation_pseudo_mercator(
        ObjectProperties::new(""),
        deg(0.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=webmerc +lat_0=0 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Popular Visualisation Pseudo Mercator\",\n\
         \x20   METHOD[\"Popular Visualisation Pseudo Mercator\",\n\
         \x20       ID[\"EPSG\",1024]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",0,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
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

// Upstream: test_operation.cpp operation.mercator_spherical_export
#[test]
fn mercator_spherical_export() {
    let conv = Conversion::mercator_spherical(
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
        "+proj=merc +R_C +lat_0=1 +lon_0=2 +x_0=3 +y_0=4"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Mercator (Spherical)\",\n\
         \x20   METHOD[\"Mercator (Spherical)\",\n\
         \x20       ID[\"EPSG\",1026]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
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

// Upstream: test_operation.cpp operation.mollweide_export
#[test]
fn mollweide_export() {
    let conv =
        Conversion::mollweide(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0)).unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=moll +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Mollweide\",\n\
         \x20   METHOD[\"Mollweide\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Mollweide\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"false_easting\",2],\n\
         PARAMETER[\"false_northing\",3]"
    );
}

// Upstream: test_operation.cpp operation.nzmg_export
#[test]
fn nzmg_export() {
    let conv = Conversion::new_zealand_mapping_grid(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=nzmg +lat_0=1 +lon_0=2 +x_0=4 +y_0=5");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"New Zealand Map Grid\",\n\
         \x20   METHOD[\"New Zealand Map Grid\",\n\
         \x20       ID[\"EPSG\",9811]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"New_Zealand_Map_Grid\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.oblique_stereographic_export
#[test]
fn oblique_stereographic_export() {
    let conv = Conversion::oblique_stereographic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        unity(3.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=sterea +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Oblique Stereographic\",\n\
         \x20   METHOD[\"Oblique Stereographic\",\n\
         \x20       ID[\"EPSG\",9809]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",3,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Oblique_Stereographic\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"scale_factor\",3],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.orthographic_export
#[test]
fn orthographic_export() {
    let conv = Conversion::orthographic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=ortho +lat_0=1 +lon_0=2 +x_0=4 +y_0=5");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Orthographic\",\n\
         \x20   METHOD[\"Orthographic\",\n\
         \x20       ID[\"EPSG\",9840]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Orthographic\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.local_orthographic_export
#[test]
fn local_orthographic_export() {
    let conv = Conversion::local_orthographic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        unity(1.25),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=ortho +lat_0=1 +lon_0=2 +alpha=3 +k=1.25 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Local Orthographic\",\n\
         \x20   METHOD[\"Local Orthographic\",\n\
         \x20       ID[\"EPSG\",1130]],\n\
         \x20   PARAMETER[\"Latitude of projection centre\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8811]],\n\
         \x20   PARAMETER[\"Longitude of projection centre\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8812]],\n\
         \x20   PARAMETER[\"Azimuth at projection centre\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8813]],\n\
         \x20   PARAMETER[\"Scale factor at projection centre\",1.25,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8815]],\n\
         \x20   PARAMETER[\"Easting at projection centre\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8816]],\n\
         \x20   PARAMETER[\"Northing at projection centre\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8817]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Local Orthographic\"],\n\
         PARAMETER[\"latitude_of_center\",1],\n\
         PARAMETER[\"longitude_of_center\",2],\n\
         PARAMETER[\"azimuth\",3],\n\
         PARAMETER[\"scale_factor\",1.25],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.american_polyconic_export
#[test]
fn american_polyconic_export() {
    let conv = Conversion::american_polyconic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=poly +lat_0=1 +lon_0=2 +x_0=4 +y_0=5");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"American Polyconic\",\n\
         \x20   METHOD[\"American Polyconic\",\n\
         \x20       ID[\"EPSG\",9818]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Polyconic\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.polar_stereographic_variant_A_export
#[test]
fn polar_stereographic_variant_a_export() {
    let conv = Conversion::polar_stereographic_variant_a(
        ObjectProperties::new(""),
        deg(90.0),
        deg(2.0),
        unity(3.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=stere +lat_0=90 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Polar Stereographic (variant A)\",\n\
         \x20   METHOD[\"Polar Stereographic (variant A)\",\n\
         \x20       ID[\"EPSG\",9810]],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",90,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",3,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Polar_Stereographic\"],\n\
         PARAMETER[\"latitude_of_origin\",90],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"scale_factor\",3],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.robinson_export
#[test]
fn robinson_export() {
    let conv =
        Conversion::robinson(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0)).unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=robin +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Robinson\",\n\
         \x20   METHOD[\"Robinson\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Robinson\"],\n\
         PARAMETER[\"longitude_of_center\",1],\n\
         PARAMETER[\"false_easting\",2],\n\
         PARAMETER[\"false_northing\",3]"
    );
}

// Upstream: test_operation.cpp operation.sinusoidal_export
#[test]
fn sinusoidal_export() {
    let conv = Conversion::sinusoidal(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0))
        .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=sinu +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Sinusoidal\",\n\
         \x20   METHOD[\"Sinusoidal\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Sinusoidal\"],\n\
         PARAMETER[\"longitude_of_center\",1],\n\
         PARAMETER[\"false_easting\",2],\n\
         PARAMETER[\"false_northing\",3]"
    );
}

// Upstream: test_operation.cpp operation.stereographic_export
#[test]
fn stereographic_export() {
    let conv = Conversion::stereographic(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        unity(3.0),
        metre(4.0),
        metre(5.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=stere +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Stereographic\",\n\
         \x20   METHOD[\"Stereographic\"],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"Scale factor at natural origin\",3,\n\
         \x20       SCALEUNIT[\"unity\",1],\n\
         \x20       ID[\"EPSG\",8805]],\n\
         \x20   PARAMETER[\"False easting\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Stereographic\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"scale_factor\",3],\n\
         PARAMETER[\"false_easting\",4],\n\
         PARAMETER[\"false_northing\",5]"
    );
}

// Upstream: test_operation.cpp operation.vandergrinten_export
#[test]
fn vandergrinten_export() {
    let conv =
        Conversion::van_der_grinten(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0))
            .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=vandg +R_A +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Van Der Grinten\",\n\
         \x20   METHOD[\"Van Der Grinten\"],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"VanDerGrinten\"],\n\
         PARAMETER[\"central_meridian\",1],\n\
         PARAMETER[\"false_easting\",2],\n\
         PARAMETER[\"false_northing\",3]"
    );
}

// Upstream: test_operation.cpp operation.wagner_export
#[test]
fn wagner_export() {
    let constructors = [
        Conversion::wagner_i,
        Conversion::wagner_ii,
        Conversion::wagner_iv,
        Conversion::wagner_v,
        Conversion::wagner_vi,
        Conversion::wagner_vii,
    ];
    let numbers = ["1", "2", "4", "5", "6", "7"];
    let latin_numbers = ["I", "II", "IV", "V", "VI", "VII"];
    for (i, constructor) in constructors.iter().enumerate() {
        let conv =
            constructor(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0)).unwrap();
        assert!(conv.validate_parameters().is_empty());
        assert_eq!(
            proj(&conv),
            format!("+proj=wag{} +lon_0=1 +x_0=2 +y_0=3", numbers[i])
        );
        assert_eq!(
            conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019).with_simulated_id(true))
                .unwrap(),
            format!(
                "CONVERSION[\"Wagner {n}\",\n\
                 \x20   METHOD[\"Wagner {n}\"],\n\
                 \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
                 \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
                 \x20       ID[\"EPSG\",8802]],\n\
                 \x20   PARAMETER[\"False easting\",2,\n\
                 \x20       LENGTHUNIT[\"metre\",1],\n\
                 \x20       ID[\"EPSG\",8806]],\n\
                 \x20   PARAMETER[\"False northing\",3,\n\
                 \x20       LENGTHUNIT[\"metre\",1],\n\
                 \x20       ID[\"EPSG\",8807]]]",
                n = latin_numbers[i]
            )
        );
        assert_eq!(
            wkt1(&conv),
            format!(
                "PROJECTION[\"Wagner_{n}\"],\n\
                 PARAMETER[\"central_meridian\",1],\n\
                 PARAMETER[\"false_easting\",2],\n\
                 PARAMETER[\"false_northing\",3]",
                n = latin_numbers[i]
            )
        );
    }
}

// Upstream: test_operation.cpp operation.wagnerIII_export
#[test]
fn wagner_iii_export() {
    let conv = Conversion::wagner_iii(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert_eq!(proj(&conv), "+proj=wag3 +lat_ts=1 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019).with_simulated_id(true))
            .unwrap(),
        "CONVERSION[\"Wagner III\",\n\
         \x20   METHOD[\"Wagner III\"],\n\
         \x20   PARAMETER[\"Latitude of true scale\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Wagner_III\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.qsc_export
#[test]
fn qsc_export() {
    let conv = Conversion::quadrilateralized_spherical_cube(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(proj(&conv), "+proj=qsc +lat_0=1 +lon_0=2 +x_0=3 +y_0=4");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Quadrilateralized Spherical Cube\",\n\
         \x20   METHOD[\"Quadrilateralized Spherical Cube\"],\n\
         \x20   PARAMETER[\"Latitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8801]],\n\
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
        wkt1(&conv),
        "PROJECTION[\"Quadrilateralized_Spherical_Cube\"],\n\
         PARAMETER[\"latitude_of_origin\",1],\n\
         PARAMETER[\"central_meridian\",2],\n\
         PARAMETER[\"false_easting\",3],\n\
         PARAMETER[\"false_northing\",4]"
    );
}

// Upstream: test_operation.cpp operation.sch_export
#[test]
fn sch_export() {
    let conv = Conversion::spherical_cross_track_height(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        deg(3.0),
        metre(4.0),
    )
    .unwrap();
    assert!(conv.validate_parameters().is_empty());
    assert_eq!(
        proj(&conv),
        "+proj=sch +plat_0=1 +plon_0=2 +phdg_0=3 +h_0=4"
    );
    assert_eq!(
        conv.to_wkt(&WktOptions::new(WktVersion::Wkt2_2019).with_simulated_id(true))
            .unwrap(),
        "CONVERSION[\"Spherical Cross-Track Height\",\n\
         \x20   METHOD[\"Spherical Cross-Track Height\"],\n\
         \x20   PARAMETER[\"Peg point latitude\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Peg point longitude\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Peg point heading\",3,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
         \x20   PARAMETER[\"Peg point height\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1]]]"
    );
    assert_eq!(
        wkt1(&conv),
        "PROJECTION[\"Spherical_Cross_Track_Height\"],\n\
         PARAMETER[\"peg_point_latitude\",1],\n\
         PARAMETER[\"peg_point_longitude\",2],\n\
         PARAMETER[\"peg_point_heading\",3],\n\
         PARAMETER[\"peg_point_height\",4]"
    );
}

// Upstream: test_operation.cpp operation.eqearth_export
#[test]
fn eqearth_export() {
    let conv = Conversion::equal_earth(ObjectProperties::new(""), deg(1.0), metre(2.0), metre(3.0))
        .unwrap();
    assert_eq!(proj(&conv), "+proj=eqearth +lon_0=1 +x_0=2 +y_0=3");
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Equal Earth\",\n\
         \x20   METHOD[\"Equal Earth\",\n\
         \x20       ID[\"EPSG\",1078]],\n\
         \x20   PARAMETER[\"Longitude of natural origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8802]],\n\
         \x20   PARAMETER[\"False easting\",2,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
}

// Upstream: test_operation.cpp operation.vertical_perspective_export
#[test]
fn vertical_perspective_export() {
    let conv = Conversion::vertical_perspective(
        ObjectProperties::new(""),
        deg(1.0),
        deg(2.0),
        metre(3.0),
        metre(4.0),
        metre(5.0),
        metre(6.0),
    )
    .unwrap();
    assert_eq!(
        proj(&conv),
        "+proj=nsper +lat_0=1 +lon_0=2 +h=4 +x_0=5 +y_0=6"
    );
    assert_eq!(
        wkt2(&conv),
        "CONVERSION[\"Vertical Perspective\",\n\
         \x20   METHOD[\"Vertical Perspective\",\n\
         \x20       ID[\"EPSG\",9838]],\n\
         \x20   PARAMETER[\"Latitude of topocentric origin\",1,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8834]],\n\
         \x20   PARAMETER[\"Longitude of topocentric origin\",2,\n\
         \x20       ANGLEUNIT[\"degree\",0.0174532925199433],\n\
         \x20       ID[\"EPSG\",8835]],\n\
         \x20   PARAMETER[\"Ellipsoidal height of topocentric origin\",3,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8836]],\n\
         \x20   PARAMETER[\"Viewpoint height\",4,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8840]],\n\
         \x20   PARAMETER[\"False easting\",5,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8806]],\n\
         \x20   PARAMETER[\"False northing\",6,\n\
         \x20       LENGTHUNIT[\"metre\",1],\n\
         \x20       ID[\"EPSG\",8807]]]"
    );
}
