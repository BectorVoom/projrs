//! Finding catalog entries for projected CRSs from WKT that is read with the
//! catalog. Expected values come from upstream.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod found;
mod proj_db;

use found::{check_first, id_of};
use proj_db::catalogs;
use projrs_core::crs::Crs;
use projrs_core::identification::{Found, IdentifyCatalog};
use projrs_core::wkt::{WktDialect, WktReader};
use projrs_db::identify::AuthorityCatalog;

/// Reads a projected CRS with the catalog and identifies it, with each row
/// source.
fn identified(text: &str, authority: Option<&str>, check: impl Fn(&[Found])) {
    for catalog in catalogs() {
        let read = WktReader::new().with_catalog(&catalog).read_crs(text);
        let Crs::Projected(crs) = read.unwrap().value else {
            panic!("not a projected CRS");
        };
        let entries = match authority {
            Some(authority) => AuthorityCatalog::new(&catalog, authority),
            None => AuthorityCatalog::all(&catalog),
        };
        check(
            &crs.identify(Some(&entries as &dyn IdentifyCatalog))
                .unwrap(),
        );
    }
}

/// The only result has an identifier and a confidence.
#[track_caller]
fn check_only(found: &[Found], authority: &str, code: &str, confidence: u8) {
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(id_of(&found[0]), (authority, code));
    assert_eq!(found[0].confidence, confidence);
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db, 3229-3250
#[test]
fn esri_crs_and_datum_names_not_official() {
    let text = r#"PROJCS["Lambert Conformal Conic",GEOGCS["grs80",DATUM["D_North_American_1983",SPHEROID["Geodetic_Reference_System_1980",6378137,298.257222101]],PRIMEM["Greenwich",0],UNIT["Degree",0.017453292519943295]],PROJECTION["Lambert_Conformal_Conic"],PARAMETER["standard_parallel_1",34.33333333333334],PARAMETER["standard_parallel_2",36.16666666666666],PARAMETER["latitude_of_origin",33.75],PARAMETER["central_meridian",-79],PARAMETER["false_easting",609601.22],PARAMETER["false_northing",0],UNIT["Meter",1]]"#;
    identified(text, Some("EPSG"), |found| {
        check_only(found, "EPSG", "32119", 70);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db, 3375-3402
#[test]
fn esri_state_plane_name_without_feet() {
    let text = r#"PROJCS["NAD_1983_HARN_StatePlane_Colorado_North_FIPS_0501",GEOGCS["GCS_North_American_1983_HARN",DATUM["D_North_American_1983_HARN",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Lambert_Conformal_Conic"],PARAMETER["False_Easting",3000000.000316083],PARAMETER["False_Northing",999999.999996],PARAMETER["Central_Meridian",-105.5],PARAMETER["Standard_Parallel_1",39.71666666666667],PARAMETER["Standard_Parallel_2",40.78333333333333],PARAMETER["Latitude_Of_Origin",39.33333333333334],UNIT["Foot_US",0.3048006096012192]]"#;
    identified(text, None, |found| {
        check_only(found, "EPSG", "2876", 100);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db, 3427-3451
#[test]
fn esri_alias_of_two_entries() {
    let text = r#"PROJCS["NAD_1983_CSRS_Prince_Edward_Island",GEOGCS["GCS_North_American_1983_CSRS",DATUM["D_North_American_1983_CSRS",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Double_Stereographic"],PARAMETER["False_Easting",400000.0],PARAMETER["False_Northing",800000.0],PARAMETER["Central_Meridian",-63.0],PARAMETER["Scale_Factor",0.999912],PARAMETER["Latitude_Of_Origin",47.25],UNIT["Meter",1.0]]"#;
    identified(text, None, |found| {
        check_only(found, "EPSG", "2954", 100);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db, 3668-3699
#[test]
fn esri_datum_name_without_d() {
    let text = r#"PROJCS["S-JTSK_[JTSK03]_Krovak_East_North",GEOGCS["S-JTSK_[JTSK03]",    DATUM["S-JTSK_[JTSK03]",        SPHEROID["Bessel_1841",6377397.155,299.1528128]],    PRIMEM["Greenwich",0.0],    UNIT["Degree",0.0174532925199433]],PROJECTION["Krovak"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Pseudo_Standard_Parallel_1",78.5],PARAMETER["Scale_Factor",0.9999],PARAMETER["Azimuth",30.2881397527778],PARAMETER["Longitude_Of_Center",24.8333333333333],PARAMETER["Latitude_Of_Center",49.5],PARAMETER["X_Scale",-1.0],PARAMETER["Y_Scale",1.0],PARAMETER["XY_Plane_Rotation",90.0],UNIT["Meter",1.0]]"#;
    let dialect = WktDialect::guess(text);
    assert_eq!(dialect, Some(WktDialect::Wkt1Esri));
    identified(text, None, |found| {
        check_only(found, "EPSG", "8353", 100);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db, 3726-3772
#[test]
fn geocentric_base_crs_without_axes() {
    let text = r#"PROJCRS["unknown",
    BASEGEODCRS["Mercury (2015) / Ocentric",
        DATUM["Mercury (2015)",
            ELLIPSOID["Mercury (2015)",2440530,1075.12334801762,
                LENGTHUNIT["metre",1]],
            ANCHOR["Hun Kal: 20 W.0"]],
        PRIMEM["Reference Meridian",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["IAU",19902,2015]],
    CONVERSION["Equirectangular, clon = 0",
        METHOD["Equidistant Cylindrical",
            ID["EPSG",1028]],
        PARAMETER["Latitude of 1st standard parallel",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8823]],
        PARAMETER["Longitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["False easting",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1]]]"#;
    identified(text, None, |found| {
        check_first(found, "IAU_2015", "19912", 90);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db, 3773-3796
#[test]
fn deprecated_esri_names() {
    let text = r#"PROJCS["Korea_2000_Korea_Central_Belt_2010",GEOGCS["GCS_Korea_2000",DATUM["D_Korea_2000",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",200000.0],PARAMETER["False_Northing",600000.0],PARAMETER["Central_Meridian",127.0],PARAMETER["Scale_Factor",1.0],PARAMETER["Latitude_Of_Origin",38.0],UNIT["Meter",1.0]]"#;
    identified(text, None, |found| {
        check_first(found, "EPSG", "5186", 100);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db, 3797-3820
#[test]
fn esri_state_plane_in_international_feet() {
    let text = r#"PROJCS["NAD_1983_StatePlane_Arizona_Central_FIPS_0202_IntlFeet",GEOGCS["GCS_North_American_1983",DATUM["D_North_American_1983",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",700000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",-111.9166666666667],PARAMETER["Scale_Factor",0.9999],PARAMETER["Latitude_Of_Origin",31.0],UNIT["Foot",0.3048]]"#;
    identified(text, None, |found| {
        check_first(found, "EPSG", "2223", 70);
    });
}
