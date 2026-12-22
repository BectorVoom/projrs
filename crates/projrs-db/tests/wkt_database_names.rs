//! WKT that needs the catalog for names and ensembles. Texts and expected
//! values come from upstream's `test_io.cpp`.

// Upstream: PROJ/test/unit/test_io.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod proj_db;
mod read_text;

use projrs_core::ParseErrorKind;
use projrs_core::coordinate_system::AxisDirection;
use projrs_core::crs::{Crs, DatumRef};
use projrs_core::datum::Datum;
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::{WktDialect, WktObject};
use read_text::{catalogs, crs, datum_ids, datum_name, geodetic, try_wkt, wkt};

// Upstream: test_io.cpp wkt_parse.guess_celestial_body_from_ellipsoid_name
#[test]
fn celestial_body_from_ellipsoid_name() {
    for catalog in catalogs() {
        let text = r#"DATUM["unnamed",
    ELLIPSOID["Ananke",10000,0,
        LENGTHUNIT["metre",1]]]"#;
        let WktObject::Datum(Datum::Geodetic(datum)) = wkt(&catalog, text) else {
            panic!("not a geodetic datum");
        };
        assert_eq!(datum.ellipsoid().celestial_body(), "Ananke");
    }
}

// Upstream: test_io.cpp wkt_parse.guess_celestial_body_from_ellipsoid_name_false_positive
#[test]
fn no_celestial_body_from_a_name_of_another_size() {
    for catalog in catalogs() {
        let text = r#"DATUM["unnamed",
    ELLIPSOID["Ananke",999999,0,
        LENGTHUNIT["metre",1]]]"#;
        let WktObject::Datum(Datum::Geodetic(datum)) = wkt(&catalog, text) else {
            panic!("not a geodetic datum");
        };
        assert_eq!(datum.ellipsoid().celestial_body(), "Non-Earth body");
    }
}

// Upstream: test_io.cpp wkt_parse.ensemble_without_members
#[test]
fn ensemble_members_from_the_catalog() {
    for catalog in catalogs() {
        let text = r#"GEOGCRS["WGS 84",   ENSEMBLE["World Geodetic System 1984 ensemble",       ELLIPSOID["WGS 84",6378137,298.257223563,           LENGTHUNIT["metre",1]],       ENSEMBLEACCURACY[2]],CS[ellipsoidal,2],    AXIS["(lat)",north,ANGLEUNIT["degree",0.0174532925199433]],    AXIS["(lon)",east,ANGLEUNIT["degree",0.0174532925199433]]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        let DatumRef::Ensemble(ensemble) = crs.datum() else {
            panic!("not an ensemble");
        };
        assert!(ensemble.members().len() >= 2);
    }
}

// Upstream: test_io.cpp wkt_parse.ensemble_without_members_unknown_name
#[test]
fn unknown_ensemble_without_members() {
    for catalog in catalogs() {
        let text = r#"GEOGCRS["WGS 84",   ENSEMBLE["i do not exist",       ELLIPSOID["WGS 84",6378137,298.257223563,           LENGTHUNIT["metre",1]],       ENSEMBLEACCURACY[2]],CS[ellipsoidal,2],    AXIS["(lat)",north,ANGLEUNIT["degree",0.0174532925199433]],    AXIS["(lon)",east,ANGLEUNIT["degree",0.0174532925199433]]]"#;
        let error = try_wkt(&catalog, text).unwrap_err();
        assert_eq!(error.kind(), ParseErrorKind::EmptyEnsemble);
    }
}

// Upstream: test_io.cpp wkt_parse.esri_datum_name_with_prime_meridian
#[test]
fn esri_datum_name_with_prime_meridian() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["GCS_NTF_Paris",DATUM["D_NTF",SPHEROID["Clarke_1880_IGN",6378249.2,293.4660212936265]],PRIMEM["Paris",2.337229166666667],UNIT["Grad",0.01570796326794897]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        assert_eq!(crs.properties().name(), "NTF (Paris)");
        assert_eq!(datum_name(&crs), "Nouvelle Triangulation Francaise (Paris)");
        assert_eq!(crs.ellipsoid().properties().name(), "Clarke 1880 (IGN)");
    }
}

// Upstream: test_io.cpp wkt_parse.esri_geogcs_datum_spheroid_name_from_db_substitution
#[test]
fn esri_names_become_official_names() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["GCS_WGS_1966",DATUM["D_WGS_1966",SPHEROID["WGS_1966",6378145.0,298.25]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        assert_eq!(crs.properties().name(), "WGS 66");
        assert_eq!(datum_name(&crs), "World Geodetic System 1966");
        assert_eq!(crs.ellipsoid().properties().name(), "WGS_1966");
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_EPSG_4267
#[test]
fn datum_of_epsg_4267() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["NAD27",    DATUM["North_American_Datum_1927",        SPHEROID["Clarke 1866",6378206.4,294.978698213898,            AUTHORITY["EPSG","7008"]],        AUTHORITY["EPSG","6267"]],    PRIMEM["Greenwich",0,        AUTHORITY["EPSG","8901"]],    UNIT["degree",0.0174532925199433,        AUTHORITY["EPSG","9122"]],    AUTHORITY["EPSG","4267"]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        assert_eq!(datum_ids(&crs), [("EPSG", "6267")]);
        assert_eq!(datum_name(&crs), "North American Datum 1927");
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_EPSG_4901_grad
#[test]
fn esri_prime_meridian_name() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["GCS_ATF_Paris",DATUM["D_ATF",SPHEROID["Plessis_1817",6376523.0,308.64]],PRIMEM["Paris_RGS",2.33720833333333],UNIT["Grad",0.0157079632679489]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        let meridian = crs.prime_meridian();
        assert_eq!(meridian.properties().name(), "Paris RGS");
        // The meridian is really in degrees.
        assert_eq!(meridian.longitude().unit(), &UnitOfMeasure::DEGREE);
        assert!((meridian.longitude().value() - 2.337_208_333_333_33).abs() < 1e-14);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_esri_LINUNIT
#[test]
fn esri_linear_unit_of_a_geographic_crs() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["WGS_1984_3D",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433],LINUNIT["Meter",1.0]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        let axes = crs.coordinate_system().axes();
        assert_eq!(axes.len(), 3);
        for axis in &axes[..2] {
            let factor = axis.unit().conversion_to_si();
            assert!((factor - 0.017_453_292_519_943_3).abs() < 1e-15);
        }
        assert_eq!(axes[2].unit(), &UnitOfMeasure::METRE);
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_geographic_deprecated
#[test]
fn deprecated_name_of_a_geographic_crs() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["SAD69 (deprecated)",
    DATUM["South_American_Datum_1969",
        SPHEROID["GRS 1967",6378160,298.247167427,
            AUTHORITY["EPSG","7036"]],
        AUTHORITY["EPSG","6291"]],
    PRIMEM["Greenwich",0,
        AUTHORITY["EPSG","8901"]],
    UNIT["degree",0.0174532925199433,
        AUTHORITY["EPSG","9108"]],
    AUTHORITY["EPSG","4291"]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        assert_eq!(crs.properties().name(), "SAD69");
        assert!(crs.properties().is_deprecated());
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_geographic_old_datum_name_from_EPSG_code
#[test]
fn old_datum_name_with_an_epsg_code() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["S-JTSK (Ferro)",
    DATUM["System_Jednotne_Trigonometricke_Site_Katastralni_Ferro",
        SPHEROID["Bessel 1841",6377397.155,299.1528128,
            AUTHORITY["EPSG","7004"]],
        AUTHORITY["EPSG","6818"]],
    PRIMEM["Ferro",-17.66666666666667,
       AUTHORITY["EPSG","8909"]],
    UNIT["degree",0.0174532925199433,
        AUTHORITY["EPSG","9122"]],
    AUTHORITY["EPSG","4818"]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        assert_eq!(
            datum_name(&crs),
            r#"System of the Unified Trigonometrical Cadastral Network (Ferro)"#
        );
    }
}

// Upstream: test_io.cpp wkt_parse.wkt1_geographic_old_datum_name_without_EPSG_code
#[test]
fn old_datum_name_without_an_epsg_code() {
    for catalog in catalogs() {
        let text = r#"GEOGCS["S-JTSK (Ferro)",
    DATUM["System_Jednotne_Trigonometricke_Site_Katastralni_Ferro",
        SPHEROID["Bessel 1841",6377397.155,299.1528128]],
    PRIMEM["Ferro",-17.66666666666667],
    UNIT["degree",0.0174532925199433]]"#;
        let crs = geodetic(crs(wkt(&catalog, text)));
        assert_eq!(
            datum_name(&crs),
            r#"System of the Unified Trigonometrical Cadastral Network (Ferro)"#
        );
    }
}

// Upstream: test_io.cpp wkt_parse.VERTCS_WKT1_ESRI_context
#[test]
fn esri_vertical_names() {
    for catalog in catalogs() {
        let text = r#"VERTCS["EGM2008_Geoid",VDATUM["EGM2008_Geoid"],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#;
        let Crs::Vertical(vertical) = crs(wkt(&catalog, text)) else {
            panic!("not a vertical CRS");
        };
        assert_eq!(vertical.properties().name(), "EGM2008 height");
        let DatumRef::Datum(datum) = vertical.datum() else {
            panic!("not a datum");
        };
        assert_eq!(datum.properties().name(), "EGM2008 geoid");
        let axes = vertical.coordinate_system().axes();
        assert_eq!(axes.len(), 1);
        assert_eq!(axes[0].direction(), AxisDirection::Up);
        assert_eq!(WktDialect::guess(text), Some(WktDialect::Wkt1Esri));
    }
}
