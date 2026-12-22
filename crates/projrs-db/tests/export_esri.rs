//! WKT 1 of Esri with a catalog. Expected texts are those of upstream.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

#[path = "../../projrs-core/tests/crs_samples/mod.rs"]
mod crs_samples;
mod export;
mod proj_db;
mod read_text;

use crs_samples::{projected, vertical};
use export::{crs, esri, from_proj_string, options, with_catalogs};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::identification::IdentifyCatalog;
use projrs_core::wkt::{WktExport, WktReader, WktVersion};
use projrs_db::identify::AuthorityCatalog;
use read_text::{geodetic, projected as projected_crs, wkt};

// Upstream: test_crs.cpp crs.EPSG_4326_as_WKT1_ESRI_with_database
#[test]
fn epsg_4326_as_wkt1_esri_with_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &GeodeticCrs::epsg_4326().into()),
            "GEOGCS[\"GCS_WGS_1984\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_4901_as_WKT1_ESRI_with_PRIMEM_unit_name_morphing
#[test]
fn epsg_4901_as_wkt1_esri_with_primem_unit_name_morphing() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "EPSG", "4901")),
            "GEOGCS[\"GCS_ATF_Paris\",DATUM[\"D_ATF\",SPHEROID[\"Plessis_1817\",6376523.0,308.64]],PRIMEM[\"Paris_RGS\",2.33720833333333],UNIT[\"Grad\",0.0157079632679489]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_4807_as_WKT1_ESRI_with_database
#[test]
fn epsg_4807_as_wkt1_esri_with_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &GeodeticCrs::epsg_4807().into()),
            "GEOGCS[\"GCS_NTF_Paris\",DATUM[\"Nouvelle_Triangulation_Francaise_(Paris)\",SPHEROID[\"Clarke_1880_IGN\",6378249.2,293.466021293627]],PRIMEM[\"Paris\",2.33722917],UNIT[\"Grad\",0.015707963267949]]"
        );
    });
}

// Upstream: test_crs.cpp crs.EPSG_4267_as_WKT1_ESRI_with_database
#[test]
fn epsg_4267_as_wkt1_esri_with_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &GeodeticCrs::epsg_4267().into()),
            "GEOGCS[\"GCS_North_American_1927\",DATUM[\"D_North_American_1927\",SPHEROID[\"Clarke_1866\",6378206.4,294.978698213898]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]"
        );
    });
}

// Upstream: test_crs.cpp crs.ESRI_104971_as_WKT1_ESRI_with_database
#[test]
fn esri_104971_as_wkt1_esri_with_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "ESRI", "104971")),
            "GEOGCS[\"Mars_2000_(Sphere)\",DATUM[\"Mars_2000_(Sphere)\",SPHEROID[\"Mars_2000_(Sphere)\",3396190.0,0.0]],PRIMEM[\"Reference_Meridian\",0.0],UNIT[\"Degree\",0.0174532925199433]]"
        );
    });
}

// Upstream: test_crs.cpp crs.ITRF2020_as_WKT1_ESRI_with_database
#[test]
fn itrf2020_as_wkt1_esri_with_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "EPSG", "9990")),
            "GEOGCS[\"ITRF2020\",DATUM[\"International_Terrestrial_Reference_Frame_2020\",SPHEROID[\"GRS_1980\",6378137.0,298.257222101]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]]"
        );
    });
}

// Upstream: test_crs.cpp crs.verticalCRS_ESRI_115834_as_WKT1_ESRI_with_database
#[test]
fn verticalcrs_esri_115834_as_wkt1_esri_with_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "ESRI", "115834")),
            "VERTCS[\"NAD83(CSRS)v5\",DATUM[\"North_American_Datum_of_1983_(CSRS)_version_5\",SPHEROID[\"GRS_1980\",6378137.0,298.257222101]],PARAMETER[\"Vertical_Shift\",0.0],PARAMETER[\"Direction\",1.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.geographic3D_crs_as_WKT1_ESRI_database
#[test]
fn geographic3d_crs_as_wkt1_esri_database() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "EPSG", "7087")),
            "GEOGCS[\"RGTAAF07_(lon-lat)_3D\",DATUM[\"D_Reseau_Geodesique_des_Terres_Australes_et_Antarctiques_Francaises_2007\",SPHEROID[\"GRS_1980\",6378137.0,298.257222101]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433],LINUNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_with_ESRI_code_as_WKT1_ESRI
#[test]
fn projectedcrs_with_esri_code_as_wkt1_esri() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "ESRI", "102113")),
            "PROJCS[\"WGS_1984_Web_Mercator\",GEOGCS[\"GCS_WGS_1984_Major_Auxiliary_Sphere\",DATUM[\"D_WGS_1984_Major_Auxiliary_Sphere\",SPHEROID[\"WGS_1984_Major_Auxiliary_Sphere\",6378137.0,0.0]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Mercator\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_from_EPSG_as_WKT1_ESRI_s_jtsk03_krovak_east_north
#[test]
fn projectedcrs_from_epsg_as_wkt1_esri_s_jtsk03_krovak_east_north() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "EPSG", "8353")),
            "PROJCS[\"S-JTSK_[JTSK03]_Krovak_East_North\",GEOGCS[\"S-JTSK_[JTSK03]\",DATUM[\"S-JTSK_[JTSK03]\",SPHEROID[\"Bessel_1841\",6377397.155,299.1528128]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Krovak\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Pseudo_Standard_Parallel_1\",78.5],PARAMETER[\"Scale_Factor\",0.9999],PARAMETER[\"Azimuth\",30.2881397527778],PARAMETER[\"Longitude_Of_Center\",24.8333333333333],PARAMETER[\"Latitude_Of_Center\",49.5],PARAMETER[\"X_Scale\",-1.0],PARAMETER[\"Y_Scale\",1.0],PARAMETER[\"XY_Plane_Rotation\",90.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_from_EPSG_with_deprecated_ESRI_name_as_WKT1_ESRI
#[test]
fn projectedcrs_from_epsg_with_deprecated_esri_name_as_wkt1_esri() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "EPSG", "5186")),
            "PROJCS[\"KGD2002_Central_Belt_2010\",GEOGCS[\"KGD2002\",DATUM[\"D_Korea_Geodetic_Datum_2002\",SPHEROID[\"GRS_1980\",6378137.0,298.257222101]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Transverse_Mercator\"],PARAMETER[\"False_Easting\",200000.0],PARAMETER[\"False_Northing\",600000.0],PARAMETER[\"Central_Meridian\",127.0],PARAMETER[\"Scale_Factor\",1.0],PARAMETER[\"Latitude_Of_Origin\",38.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_spherical_methods_as_WKT1_ESRI
#[test]
fn projectedcrs_spherical_methods_as_wkt1_esri() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &crs(catalog, "EPSG", "3410")),
            "PROJCS[\"NSIDC_EASE_Grid_Global\",GEOGCS[\"NSIDC_Authalic_Sphere\",DATUM[\"NSIDC_International_1924_Authalic_Sphere\",SPHEROID[\"Sphere_International_1924_Authalic\",6371228.0,0.0]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Behrmann\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",30.0],UNIT[\"Meter\",1.0]]"
        );
        assert_eq!(
            esri(catalog, &crs(catalog, "EPSG", "3408")),
            "PROJCS[\"NSIDC_EASE_Grid_North\",GEOGCS[\"NSIDC_Authalic_Sphere\",DATUM[\"NSIDC_International_1924_Authalic_Sphere\",SPHEROID[\"Sphere_International_1924_Authalic\",6371228.0,0.0]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Lambert_Azimuthal_Equal_Area\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Latitude_Of_Origin\",90.0],UNIT[\"Meter\",1.0]]"
        );

        // Each text is read again and identified.
        for code in [3410, 3408] {
            let text = esri(catalog, &crs(catalog, "EPSG", &code.to_string()));
            let read = projected_crs(read_text::crs(wkt(catalog, &text)));
            let factory = AuthorityCatalog::new(catalog, "EPSG");
            let found = Crs::Projected(read)
                .identify(Some(&factory as &dyn IdentifyCatalog))
                .unwrap();
            assert_eq!(found.len(), 1, "{text}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(code));
            assert_eq!(found[0].confidence, 100);
        }
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_with_other_deprecated_crs_of_same_name_as_WKT1_ESRI
#[test]
fn projectedcrs_with_other_deprecated_crs_of_same_name_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let text = "PROJCS[\"NAD_1927_3TM_120\",GEOGCS[\"GCS_North_American_1927\",DATUM[\"D_North_American_1927\",SPHEROID[\"Clarke_1866\",6378206.4,294.978698213898]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Transverse_Mercator\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",-120.0],PARAMETER[\"Scale_Factor\",0.9999],PARAMETER[\"Latitude_Of_Origin\",0.0],UNIT[\"Meter\",1.0]]";
        assert_eq!(esri(catalog, &crs(catalog, "EPSG", "3800")), text);

        let read = projected_crs(read_text::crs(wkt(catalog, text)));
        assert_eq!(
            read.properties().name(),
            "NAD27 / Alberta 3TM ref merid 120 W"
        );
        assert_eq!(esri(catalog, &read.into()), text);
    });
}

// Upstream: test_crs.cpp crs.mercator_1SP_as_WKT1_ESRI
#[test]
fn mercator_1sp_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string(
            "+proj=merc +lon_0=110 +k=0.997 +x_0=3900000 +y_0=900000 +ellps=bessel +type=crs",
        );
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_Unknown_based_on_Bessel_1841_ellipsoid\",SPHEROID[\"Bessel_1841\",6377397.155,299.1528128]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Mercator\"],PARAMETER[\"False_Easting\",3900000.0],PARAMETER[\"False_Northing\",900000.0],PARAMETER[\"Central_Meridian\",110.0],PARAMETER[\"Standard_Parallel_1\",4.45405154589748],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Plate_Carree_as_WKT1_ESRI
#[test]
fn plate_carree_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+title=my Plate carree +proj=eqc +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"my_Plate_carree\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Plate_Carree\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Equidistant_Cylindrical_as_WKT1_ESRI
#[test]
fn equidistant_cylindrical_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=eqc +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Equidistant_Cylindrical\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Hotine_Oblique_Mercator_Azimuth_Natural_Origin_as_WKT1_ESRI
#[test]
fn hotine_oblique_mercator_azimuth_natural_origin_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=omerc +no_uoff +gamma=295 +alpha=295 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Hotine_Oblique_Mercator_Azimuth_Natural_Origin\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Scale_Factor\",1.0],PARAMETER[\"Azimuth\",-65.0],PARAMETER[\"Longitude_Of_Center\",0.0],PARAMETER[\"Latitude_Of_Center\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Rectified_Skew_Orthomorphic_Natural_Origin_as_WKT1_ESRI
#[test]
fn rectified_skew_orthomorphic_natural_origin_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=omerc +no_uoff +gamma=3 +alpha=2 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Rectified_Skew_Orthomorphic_Natural_Origin\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Scale_Factor\",1.0],PARAMETER[\"Azimuth\",2.0],PARAMETER[\"Longitude_Of_Center\",0.0],PARAMETER[\"Latitude_Of_Center\",0.0],PARAMETER[\"XY_Plane_Rotation\",3.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Hotine_Oblique_Mercator_Azimuth_Center_as_WKT1_ESRI
#[test]
fn hotine_oblique_mercator_azimuth_center_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=omerc +gamma=2 +alpha=2 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Hotine_Oblique_Mercator_Azimuth_Center\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Scale_Factor\",1.0],PARAMETER[\"Azimuth\",2.0],PARAMETER[\"Longitude_Of_Center\",0.0],PARAMETER[\"Latitude_Of_Center\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Rectified_Skew_Orthomorphic_Center_as_WKT1_ESRI
#[test]
fn rectified_skew_orthomorphic_center_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=omerc +gamma=3 +alpha=2 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Rectified_Skew_Orthomorphic_Center\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Scale_Factor\",1.0],PARAMETER[\"Azimuth\",2.0],PARAMETER[\"Longitude_Of_Center\",0.0],PARAMETER[\"Latitude_Of_Center\",0.0],PARAMETER[\"XY_Plane_Rotation\",3.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Gauss_Kruger_as_WKT1_ESRI
#[test]
fn gauss_kruger_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+title=my Gauss Kruger +proj=tmerc +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"my_Gauss_Kruger\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Gauss_Kruger\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Scale_Factor\",1.0],PARAMETER[\"Latitude_Of_Origin\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Stereographic_North_Pole_as_WKT1_ESRI
#[test]
fn stereographic_north_pole_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=stere +lat_0=90 +lat_ts=70 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Stereographic_North_Pole\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",70.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Stereographic_South_Pole_as_WKT1_ESRI
#[test]
fn stereographic_south_pole_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=stere +lat_0=-90 +lat_ts=-70 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Stereographic_South_Pole\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",-70.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Krovak_North_Orientated_as_WKT1_ESRI
#[test]
fn krovak_north_orientated_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=krovak +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_Unknown_based_on_Bessel_1841_ellipsoid\",SPHEROID[\"Bessel_1841\",6377397.155,299.1528128]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Krovak\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Pseudo_Standard_Parallel_1\",78.5],PARAMETER[\"Scale_Factor\",0.9999],PARAMETER[\"Azimuth\",30.2881397527778],PARAMETER[\"Longitude_Of_Center\",24.8333333333333],PARAMETER[\"Latitude_Of_Center\",49.5],PARAMETER[\"X_Scale\",-1.0],PARAMETER[\"Y_Scale\",1.0],PARAMETER[\"XY_Plane_Rotation\",90.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.Krovak_as_WKT1_ESRI
#[test]
fn krovak_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=krovak +axis=swu +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_Unknown_based_on_Bessel_1841_ellipsoid\",SPHEROID[\"Bessel_1841\",6377397.155,299.1528128]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Krovak\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Pseudo_Standard_Parallel_1\",78.5],PARAMETER[\"Scale_Factor\",0.9999],PARAMETER[\"Azimuth\",30.2881397527778],PARAMETER[\"Longitude_Of_Center\",24.8333333333333],PARAMETER[\"Latitude_Of_Center\",49.5],PARAMETER[\"X_Scale\",1.0],PARAMETER[\"Y_Scale\",1.0],PARAMETER[\"XY_Plane_Rotation\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.LCC_1SP_as_WKT1_ESRI
#[test]
fn lcc_1sp_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=lcc +lat_1=1 +lat_0=1 +k=0.9 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Lambert_Conformal_Conic\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",1.0],PARAMETER[\"Scale_Factor\",0.9],PARAMETER[\"Latitude_Of_Origin\",1.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.LCC_2SP_as_WKT1_ESRI
#[test]
fn lcc_2sp_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let crs = from_proj_string("+proj=lcc +lat_0=1.5 +lat_1=1 +lat_2=2 +type=crs");
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"unknown\",GEOGCS[\"GCS_unknown\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Lambert_Conformal_Conic\"],PARAMETER[\"False_Easting\",0.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",0.0],PARAMETER[\"Standard_Parallel_1\",1.0],PARAMETER[\"Standard_Parallel_2\",2.0],PARAMETER[\"Latitude_Of_Origin\",1.5],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_as_WKT1_ESRI
#[test]
fn projectedcrs_as_wkt1_esri() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &projected().into()),
            "PROJCS[\"WGS_1984_UTM_Zone_31N\",GEOGCS[\"GCS_WGS_1984\",DATUM[\"D_WGS_1984\",SPHEROID[\"WGS_1984\",6378137.0,298.257223563]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Transverse_Mercator\"],PARAMETER[\"False_Easting\",500000.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",3.0],PARAMETER[\"Scale_Factor\",0.9996],PARAMETER[\"Latitude_Of_Origin\",0.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.verticalCRS_as_WKT1_ESRI_context
#[test]
fn verticalcrs_as_wkt1_esri_context() {
    with_catalogs(|catalog| {
        assert_eq!(
            esri(catalog, &vertical().into()),
            "VERTCS[\"Newlyn\",VDATUM[\"Ordnance_Datum_Newlyn\"],PARAMETER[\"Vertical_Shift\",0.0],PARAMETER[\"Direction\",1.0],UNIT[\"Meter\",1.0]]"
        );
    });
}

// Upstream: test_crs.cpp crs.implicit_compound_ESRI_104971_to_3D_as_WKT1_ESRI_with_database
#[test]
fn implicit_compound_esri_104971_to_3d() {
    with_catalogs(|catalog| {
        let high = crs(catalog, "ESRI", "104971")
            .promote_to_3d(None, Some(catalog))
            .unwrap();
        let options = options(catalog, WktVersion::Wkt1Esri).with_linear_unit_node(false);
        let text = "GEOGCS[\"Mars_2000_(Sphere)\",DATUM[\"Mars_2000_(Sphere)\",SPHEROID[\"Mars_2000_(Sphere)\",3396190.0,0.0]],PRIMEM[\"Reference_Meridian\",0.0],UNIT[\"Degree\",0.0174532925199433]],VERTCS[\"Mars_2000_(Sphere)\",DATUM[\"Mars_2000_(Sphere)\",SPHEROID[\"Mars_2000_(Sphere)\",3396190.0,0.0]],PARAMETER[\"Vertical_Shift\",0.0],PARAMETER[\"Direction\",1.0],UNIT[\"Meter\",1.0]]";
        assert_eq!(high.to_wkt(&options).unwrap(), text);

        let again = geodetic(read_text::crs(wkt(catalog, text)));
        assert!(again.is_geographic());
        assert_eq!(again.coordinate_system().axes().len(), 3);
    });
}

// Upstream: test_crs.cpp crs.ESRI_WKT1_to_ESRI_WKT1
#[test]
fn esri_wkt1_to_esri_wkt1() {
    with_catalogs(|catalog| {
        let crs = WktReader::new()
            .read_crs("PROJCS[\"NAD_1983_CORS96_StatePlane_North_Carolina_FIPS_3200_Ft_US\",GEOGCS[\"GCS_NAD_1983_CORS96\",DATUM[\"D_NAD_1983_CORS96\",SPHEROID[\"GRS_1980\",6378137.0,298.257222101]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Lambert_Conformal_Conic\"],PARAMETER[\"False_Easting\",2000000.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",-79.0],PARAMETER[\"Standard_Parallel_1\",34.33333333333334],PARAMETER[\"Standard_Parallel_2\",36.16666666666666],PARAMETER[\"Latitude_Of_Origin\",33.75],UNIT[\"Foot_US\",0.3048006096012192]]")
            .unwrap()
            .value;
        assert_eq!(
            esri(catalog, &crs),
            "PROJCS[\"NAD_1983_CORS96_StatePlane_North_Carolina_FIPS_3200_Ft_US\",GEOGCS[\"GCS_NAD_1983_CORS96\",DATUM[\"D_NAD_1983_CORS96\",SPHEROID[\"GRS_1980\",6378137.0,298.257222101]],PRIMEM[\"Greenwich\",0.0],UNIT[\"Degree\",0.0174532925199433]],PROJECTION[\"Lambert_Conformal_Conic\"],PARAMETER[\"False_Easting\",2000000.0],PARAMETER[\"False_Northing\",0.0],PARAMETER[\"Central_Meridian\",-79.0],PARAMETER[\"Standard_Parallel_1\",34.3333333333333],PARAMETER[\"Standard_Parallel_2\",36.1666666666667],PARAMETER[\"Latitude_Of_Origin\",33.75],UNIT[\"Foot_US\",0.304800609601219]]"
        );
    });
}

// Upstream: test_operation.cpp operation.adams_ws2_export
// Upstream: test_operation.cpp operation.spilhaus_esri_export
#[test]
fn esri_square_projections() {
    use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};

    with_catalogs(|catalog| {
        for (code, expected) in [
            (
                "54098",
                r#"+proj=spilhaus +lat_0=0 +lon_0=0 +azi=0 +k_0=1.4142135623731 +rot=0 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"#,
            ),
            (
                "54099",
                r#"+proj=spilhaus +lat_0=-49.56371678 +lon_0=66.94970198 +azi=40.17823482 +k_0=1.4142135623731 +rot=45 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"#,
            ),
        ] {
            let crs = crs(catalog, "ESRI", code);
            let text = crs.to_proj_string(&ProjStringOptions::new()).unwrap();
            assert_eq!(text, expected);
        }
    });
}
