//! Finding catalog entries for projected CRSs. Expected values come from
//! upstream. Each block names its lines in `test_crs.cpp`.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod found;
mod proj_db;

use std::sync::Arc;

use found::{check, check_among, check_first};
use proj_db::catalogs;
use projrs_core::conversion::Conversion;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, GeodeticCrs, ProjectedCrs};
use projrs_core::identification::IdentifyCatalog;
use projrs_core::metadata::Identifier;
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::WktReader;
use projrs_db::identify::AuthorityCatalog;

fn projected(crs: Crs) -> ProjectedCrs {
    let Crs::Projected(crs) = crs else {
        panic!("not a projected CRS: {crs:?}");
    };
    crs
}

fn wkt(text: &str) -> ProjectedCrs {
    projected(WktReader::new().read_crs(text).unwrap().value)
}

fn proj(text: &str) -> ProjectedCrs {
    projected(ProjStringReader::new().read(text).unwrap().value)
}

/// EPSG:2172 or another base of a new CRS, with another name and identifier.
fn renamed(source: &ProjectedCrs, name: &str, code: Option<i32>) -> ProjectedCrs {
    let mut properties = ObjectProperties::new(name);
    if let Some(code) = code {
        properties = properties.with_id(Identifier::new("EPSG", code));
    }
    ProjectedCrs::new(
        properties,
        Arc::clone(source.base()),
        Arc::clone(source.conversion()),
        source.coordinate_system().clone(),
    )
    .unwrap()
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db
// The blocks that read WKT with the catalog are in identify_projected_wkt.rs.
#[test]
fn projected_crs_by_code_and_name() {
    const NAME: &str = "Pulkovo 1942(58) / Poland zone II";
    for catalog in catalogs() {
        let epsg = AuthorityCatalog::new(&catalog, "EPSG");
        let epsg = Some(&epsg as &dyn IdentifyCatalog);
        let ignf = AuthorityCatalog::new(&catalog, "IGNF");
        let ignf = Some(&ignf as &dyn IdentifyCatalog);
        let all = AuthorityCatalog::all(&catalog);
        let all = Some(&all as &dyn IdentifyCatalog);
        let source = catalog.projected_crs("EPSG", "2172").unwrap();
        {
            // test_crs.cpp 3024-3041: by an existing code.
            check(&source.identify(epsg).unwrap(), 2172, 100);
            assert_eq!(source.identify(all).unwrap().len(), 1);
            assert!(source.identify(ignf).unwrap().is_empty());
        }
        {
            // test_crs.cpp 3042-3051: an IGNF entry found through EPSG.
            let crs = catalog.projected_crs("IGNF", "ETRS89UTM28").unwrap();
            check(&crs.identify(epsg).unwrap(), 25828, 70);
        }
        {
            // test_crs.cpp 3052-3067: a code that does not exist.
            let crs = renamed(&source, NAME, Some(1));
            check(&crs.identify(epsg).unwrap(), 2172, 70);
        }
        {
            // test_crs.cpp 3068-3083: the code of another entry.
            let crs = renamed(&source, NAME, Some(32631));
            check(&crs.identify(epsg).unwrap(), 2172, 70);
        }
        {
            // test_crs.cpp 3084-3096: the exact name.
            let crs = renamed(&source, NAME, None);
            check(&crs.identify(epsg).unwrap(), 2172, 100);
        }
        {
            // test_crs.cpp 3097-3109: an equivalent name.
            let crs = renamed(&source, "Pulkovo_1942_58_Poland_zone_II", None);
            check(&crs.identify(epsg).unwrap(), 2172, 90);
        }
        {
            // test_crs.cpp 3110-3121: by the properties.
            let crs = renamed(&source, "i am a faked name", None);
            check(&crs.identify(epsg).unwrap(), 2172, 70);
        }
        {
            // test_crs.cpp 3122-3134: the name of an entry that differs.
            let other = catalog.projected_crs("EPSG", "3375").unwrap();
            let crs = renamed(&other, NAME, None);
            check(&crs.identify(epsg).unwrap(), 2172, 25);
        }
    }
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db
#[test]
fn projected_crs_from_text() {
    for catalog in catalogs() {
        let epsg = AuthorityCatalog::new(&catalog, "EPSG");
        let epsg = Some(&epsg as &dyn IdentifyCatalog);
        let all = AuthorityCatalog::all(&catalog);
        let all = Some(&all as &dyn IdentifyCatalog);
        {
            // test_crs.cpp 3135-3149: A PROJ pipeline.
            let crs = proj(
                r"+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=omerc +no_uoff +lat_0=4 +lonc=102.25 +alpha=323.025796466667 +gamma=323.130102361111 +k=0.99984 +x_0=804671 +y_0=0 +ellps=GRS80",
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 3375, 70);
        }
        {
            // test_crs.cpp 3150-3163: A PROJ string with the other axis order in the geodetic part.
            let crs = proj(
                r"+proj=omerc +no_uoff +lat_0=4 +lonc=102.25 +alpha=323.025796466667 +gamma=323.130102361111 +k=0.99984 +x_0=804671 +y_0=0 +ellps=GRS80 +type=crs",
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 3375, 70);
        }
        {
            // test_crs.cpp 3164-3185: WKT 1 with the right axis order.
            let crs = wkt(
                r#"PROJCS["ETRS89 / UTM zone 32N (N-E)",GEOGCS["ETRS89",DATUM["European_Terrestrial_Reference_System_1989",SPHEROID["GRS 1980",6378137,298.257222101]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",9],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],PARAMETER["false_northing",0],UNIT["metre",1],AXIS["Northing",NORTH],AXIS["Easting",EAST]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 3044, 100);
        }
        {
            // test_crs.cpp 3186-3207: WKT 1 with the wrong axis order.
            let crs = wkt(
                r#"PROJCS["ETRS89 / UTM zone 32N (N-E)",GEOGCS["ETRS89",DATUM["European_Terrestrial_Reference_System_1989",SPHEROID["GRS 1980",6378137,298.257222101]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",9],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],PARAMETER["false_northing",0],UNIT["metre",1],AXIS["Easting",EAST], AXIS["Northing",NORTH]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 3044, 50);
        }
        {
            // test_crs.cpp 3208-3228: WKT 1 without axes.
            let crs = wkt(
                r#"PROJCS["ETRS89 / UTM zone 32N (N-E)",GEOGCS["ETRS89",DATUM["European_Terrestrial_Reference_System_1989",SPHEROID["GRS 1980",6378137,298.257222101]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",9],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],PARAMETER["false_northing",0],UNIT["metre",1]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 3044, 100);
        }
        {
            // test_crs.cpp 3251-3259: No equivalent entry among the candidates.
            let crs = proj(r"+proj=tmerc +datum=WGS84 +type=crs");
            let found = crs.identify(epsg).unwrap();
            assert!(found.is_empty(), "{found:?}");
        }
        {
            // test_crs.cpp 3260-3285: ESRI:103729 as a PROJ string.
            let crs = proj(
                r"+proj=lcc +lat_0=43.5 +lon_0=-93.95 +lat_1=43.5666666666667 +lat_2=43.8 +x_0=152400.30480061 +y_0=30480.0609601219 +a=6378521.049 +rf=298.257222100883 +units=us-ft +type=crs",
            );
            let found = crs.identify(all).unwrap();
            check_among(&found, "103729", 70);
        }
        {
            // test_crs.cpp 3286-3301: EPSG:2327 as a PROJ string, with the other axis order.
            let crs = proj(
                r"+proj=tmerc +lat_0=0 +lon_0=75 +k=1 +x_0=13500000 +y_0=0 +a=6378140 +b=6356755.288157528 +units=m +type=crs",
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 2327, 70);
        }
        {
            // test_crs.cpp 3302-3316: EPSG:6646 as a PROJ string with a generic ellipsoid.
            let crs = proj(
                r"+proj=tmerc +lat_0=29.02626833333333 +lon_0=46.5 +k=0.9994 +x_0=800000 +y_0=0 +ellps=clrk80 +units=m +type=crs",
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 6646, 70);
        }
    }
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db
#[test]
fn projected_crs_from_esri_text() {
    for catalog in catalogs() {
        let epsg = AuthorityCatalog::new(&catalog, "EPSG");
        let epsg = Some(&epsg as &dyn IdentifyCatalog);
        let all = AuthorityCatalog::all(&catalog);
        let all = Some(&all as &dyn IdentifyCatalog);
        {
            // test_crs.cpp 3317-3347: The name of ESRI:102039, but in US feet.
            let crs = wkt(
                r#"PROJCS["USA_Contiguous_Albers_Equal_Area_Conic_USGS_version",GEOGCS["GCS_North_American_1983",DATUM["D_North_American_1983",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Albers"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",-96.0],PARAMETER["Standard_Parallel_1",29.5],PARAMETER["Standard_Parallel_2",45.5],PARAMETER["Latitude_Of_Origin",23.0],UNIT["Foot_US",0.3048006096012192]]"#,
            );
            let found = crs.identify(all).unwrap();
            check_among(&found, "102039", 50);
        }
        {
            // test_crs.cpp 3348-3374: Esri WKT where EPSG has northing before easting.
            let crs = wkt(
                r#"PROJCS["NZGD2000_New_Zealand_Transverse_Mercator_2000",    GEOGCS["GCS_NZGD2000",        DATUM["New_Zealand_Geodetic_Datum_2000",            SPHEROID["GRS 1980",6378137,298.2572221010042,                AUTHORITY["EPSG","7019"]],            AUTHORITY["EPSG","6167"]],        PRIMEM["Greenwich",0],        UNIT["degree",0.0174532925199433]],        PROJECTION["Transverse_Mercator"],        PARAMETER["latitude_of_origin",0],        PARAMETER["central_meridian",173],        PARAMETER["scale_factor",0.9996],        PARAMETER["false_easting",1600000],        PARAMETER["false_northing",10000000],        UNIT["metre",1,            AUTHORITY["EPSG","9001"]]]"#,
            );
            let found = crs.identify(all).unwrap();
            check(&found, 2193, 90);
        }
        {
            // test_crs.cpp 3403-3426: A name that differs from the alias by separators.
            let crs = wkt(
                r#"PROJCS["JGD2011_Japan_Zone_2",GEOGCS["GCS_JGD_2011",DATUM["D_JGD_2011",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",131],PARAMETER["Scale_Factor",0.9999],PARAMETER["Latitude_Of_Origin",33],UNIT["Meter",1.0]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 6670, 90);
        }
        {
            // test_crs.cpp 3452-3475: Standard parallels in the other order.
            let crs = wkt(r#"PROJCS["foo",
    GEOGCS["RGF93",
        DATUM["Reseau_Geodesique_Francais_1993",
            SPHEROID["GRS 1980",6378137,298.257222101]],
        PRIMEM["Greenwich",0],
        UNIT["degree",0.0174532925199433]],
    PROJECTION["Lambert_Conformal_Conic_2SP"],
    PARAMETER["latitude_of_origin",46.5],
    PARAMETER["central_meridian",3],
    PARAMETER["standard_parallel_1",44],
    PARAMETER["standard_parallel_2",49],
    PARAMETER["false_easting",700000],
    PARAMETER["false_northing",6600000],
    UNIT["metre",1]]"#);
            let found = crs.identify(epsg).unwrap();
            check(&found, 2154, 70);
        }
        {
            // test_crs.cpp 3476-3496: LKS92_Latvia_TM.
            let crs = wkt(
                r#"PROJCS["LKS92_Latvia_TM",GEOGCS["GCS_LKS92",DATUM["D_Latvia_1992",SPHEROID["GRS_1980",6378137,298.257222101]],PRIMEM["Greenwich",0],UNIT["Degree",0.017453292519943295]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",24],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],PARAMETER["false_northing",-6000000],UNIT["Meter",1]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 3059, 90);
        }
        {
            // test_crs.cpp 3497-3517: Everything matches but the datum name.
            let crs = wkt(
                r#"PROJCS["WGS_1984_UTM_Zone_31N",GEOGCS["GCS_WGS_1984",DATUM["wrong_datum_name",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",3.0],PARAMETER["Scale_Factor",0.9996],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            check(&found, 32631, 60);
        }
        {
            // test_crs.cpp 3518-3541: A name known through an EPSG alias.
            let crs = wkt(
                r#"PROJCS["ETRS89_LAEA_Europe",GEOGCS["GCS_ETRS_1989",DATUM["D_ETRS_1989",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Lambert_Azimuthal_Equal_Area"],PARAMETER["false_easting",4321000.0],PARAMETER["false_northing",3210000.0],PARAMETER["central_meridian",10.0],PARAMETER["latitude_of_origin",52.0],UNIT["Meter",1.0]]"#,
            );
            let found = crs.identify(all).unwrap();
            check(&found, 3035, 90);
        }
        {
            // test_crs.cpp 3542-3568: RGF93_Lambert_93.
            let crs = wkt(
                r#"PROJCS["RGF93_Lambert_93",GEOGCS["GCS_RGF_1993",DATUM["D_RGF_1993",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Lambert_Conformal_Conic"],PARAMETER["False_Easting",700000.0],PARAMETER["False_Northing",6600000.0],PARAMETER["Central_Meridian",3.0],PARAMETER["Standard_Parallel_1",44.0],PARAMETER["Standard_Parallel_2",49.0],PARAMETER["Latitude_Of_Origin",46.5],UNIT["Meter",1.0]]"#,
            );
            let found = crs.identify(all).unwrap();
            check_among(&found, "2154", 90);
        }
    }
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_db
#[test]
fn projected_crs_from_other_text() {
    for catalog in catalogs() {
        let epsg = AuthorityCatalog::new(&catalog, "EPSG");
        let epsg = Some(&epsg as &dyn IdentifyCatalog);
        let all = AuthorityCatalog::all(&catalog);
        let all = Some(&all as &dyn IdentifyCatalog);
        {
            // test_crs.cpp 3569-3618: A datum ensemble.
            let crs = wkt(
                r#"PROJCRS["WGS 84 / UTM zone 31N",  BASEGEOGCRS["WGS 84",    ENSEMBLE["World Geodetic System 1984 ensemble",       MEMBER["World Geodetic System 1984 (Transit)",         ID["EPSG",1166]],       MEMBER["World Geodetic System 1984 (G730)",         ID["EPSG",1152]],       MEMBER["World Geodetic System 1984 (G873)",         ID["EPSG",1153]],       MEMBER["World Geodetic System 1984 (G1150)",         ID["EPSG",1154]],       MEMBER["World Geodetic System 1984 (G1674)",         ID["EPSG",1155]],       MEMBER["World Geodetic System 1984 (G1762)",         ID["EPSG",1156]],       ELLIPSOID["WGS 84",6378137,298.257223563,        LENGTHUNIT["metre",1,ID["EPSG",9001]]],       ENSEMBLEACCURACY[2]]],  CONVERSION["UTM zone 31N",    METHOD["Transverse Mercator",      ID["EPSG",9807]],    PARAMETER["Latitude of natural origin",0,      ANGLEUNIT["degree",0.0174532925199433,ID["EPSG",9102]]],    PARAMETER["Longitude of natural origin",3,      ANGLEUNIT["degree",0.0174532925199433,ID["EPSG",9102]]],    PARAMETER["Scale factor at natural origin",0.9996,      SCALEUNIT["unity",1,ID["EPSG",9201]]],    PARAMETER["False easting",500000,      LENGTHUNIT["metre",1,ID["EPSG",9001]]],    PARAMETER["False northing",0,      LENGTHUNIT["metre",1,ID["EPSG",9001]]]],  CS[Cartesian,2], AXIS["Easting (E)",east,   ORDER[1]],  AXIS["Northing (N)",north,    ORDER[2]],  LENGTHUNIT["metre",1,ID["EPSG",9001]]]"#,
            );
            let found = crs.identify(all).unwrap();
            check(&found, 32631, 100);
        }
        {
            // test_crs.cpp 3619-3667: A datum ensemble with an unknown CRS name.
            let crs = wkt(
                r#"PROJCRS["unknown",  BASEGEOGCRS["unknown",    ENSEMBLE["World Geodetic System 1984 ensemble",       MEMBER["World Geodetic System 1984 (Transit)",         ID["EPSG",1166]],       MEMBER["World Geodetic System 1984 (G730)",         ID["EPSG",1152]],       MEMBER["World Geodetic System 1984 (G873)",         ID["EPSG",1153]],       MEMBER["World Geodetic System 1984 (G1150)",         ID["EPSG",1154]],       MEMBER["World Geodetic System 1984 (G1674)",         ID["EPSG",1155]],       MEMBER["World Geodetic System 1984 (G1762)",         ID["EPSG",1156]],       ELLIPSOID["WGS 84",6378137,298.257223563,        LENGTHUNIT["metre",1,ID["EPSG",9001]]],       ENSEMBLEACCURACY[2]]],  CONVERSION["UTM zone 31N",    METHOD["Transverse Mercator",      ID["EPSG",9807]],    PARAMETER["Latitude of natural origin",0,      ANGLEUNIT["degree",0.0174532925199433,ID["EPSG",9102]]],    PARAMETER["Longitude of natural origin",3,      ANGLEUNIT["degree",0.0174532925199433,ID["EPSG",9102]]],    PARAMETER["Scale factor at natural origin",0.9996,      SCALEUNIT["unity",1,ID["EPSG",9201]]],    PARAMETER["False easting",500000,      LENGTHUNIT["metre",1,ID["EPSG",9001]]],    PARAMETER["False northing",0,      LENGTHUNIT["metre",1,ID["EPSG",9001]]]],  CS[Cartesian,2], AXIS["Easting (E)",east,   ORDER[1]],  AXIS["Northing (N)",north,    ORDER[2]],  LENGTHUNIT["metre",1,ID["EPSG",9001]]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].crs.properties().epsg_code(), Some(32631));
            assert!(found[0].confidence >= 70, "{found:?}");
        }
        {
            // test_crs.cpp 3700-3725: An identifier of another object.
            let crs = wkt(
                r#"PROJCS["ETRS_1989_UTM_Zone_32N_6Stellen",GEOGCS["GCS_ETRS_1989",DATUM["D_ETRS_1989",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",500000.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",9.0],PARAMETER["Scale_Factor",0.9996],PARAMETER["Latitude_Of_Origin",0.0],UNIT["Meter",1.0],AUTHORITY["ESRI","102328"]]"#,
            );
            let found = crs.identify(all).unwrap();
            check_first(&found, "EPSG", "25832", 70);
        }
        {
            // test_crs.cpp 3822-3854: After the change from ETRS89 to ETRS89-PRT.
            let crs = wkt(
                r#"PROJCS["ETRS89 / Portugal TM06",GEOGCS["ETRS89",DATUM["European Terrestrial Reference System 1989",SPHEROID["GRS 1980", 6378137.0, 298.257222101,AUTHORITY["EPSG","7019"]],AUTHORITY["EPSG","6258"]],PRIMEM["Greenwich", 0.0, AUTHORITY["EPSG","8901"]],UNIT["degree", 0.017453292519943295],AXIS["Geodetic latitude", NORTH],AXIS["Geodetic longitude", EAST],AUTHORITY["EPSG","4258"]],PROJECTION["Transverse_Mercator",AUTHORITY["EPSG","9807"]],PARAMETER["central_meridian", -8.133108333333334],PARAMETER["latitude_of_origin", 39.66825833333334],PARAMETER["scale_factor", 1.0],PARAMETER["false_easting", 0.0],PARAMETER["false_northing", 0.0],UNIT["m", 1.0],AXIS["Easting", EAST],AXIS["Northing", NORTH],AUTHORITY["EPSG","3763"]]"#,
            );
            let found = crs.identify(epsg).unwrap();
            check_first(&found, "EPSG", "3763", 100);
        }
        {
            // test_crs.cpp 3855-3899: Only entries with a close ellipsoid.
            let crs = wkt(r#"PROJCRS["Transverse Mercator",
    BASEGEOGCRS["DE_DHDN (whole country, 2001) to ETRS89",
        DATUM["DE_DHDN (whole country, 2001) to ETRS89",
            ELLIPSOID["Bessel",6377397.155,299.15281310608,
                LENGTHUNIT["metre",1,
                    ID["EPSG",9001]]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]]],
    CONVERSION["Transverse Mercator",
        METHOD["Transverse Mercator",
            ID["EPSG",9807]],
        PARAMETER["Latitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",12,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",1,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",4500000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["easting",east,
            ORDER[1],
            LENGTHUNIT["meters",1]],
        AXIS["northing",north,
            ORDER[2],
            LENGTHUNIT["meters",1]]]"#);
            let found = crs.identify(all).unwrap();
            assert_eq!(found.len(), 13, "{found:?}");
        }
    }
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_wrong_auth_name_case
#[test]
fn projected_crs_with_a_lowercase_authority() {
    for catalog in catalogs() {
        let all = AuthorityCatalog::all(&catalog);
        let all = Some(&all as &dyn IdentifyCatalog);
        let text = r#"PROJCS["World_Cylindrical_Equal_Area",GEOGCS["GCS_WGS_1984",DATUM["D_WGS_1984",SPHEROID["WGS_1984",6378137.0,298.257223563]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Cylindrical_Equal_Area"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",0.0],PARAMETER["Standard_Parallel_1",0.0],UNIT["Meter",1.0],AUTHORITY["Esri",54034]]"#;
        let crs = WktReader::new().with_strict(false).read_crs(text);
        let crs = projected(crs.unwrap().value);
        let found = crs.identify(all).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        let [id] = found[0].crs.properties().identifiers() else {
            panic!("not one identifier");
        };
        assert_eq!(id.code_space(), Some("ESRI"));
        assert_eq!(id.code(), "54034");
    }
}

// Upstream: test_crs.cpp crs.projectedCRS_identify_no_db, the comparisons of
// the hard-coded answers with the catalog entries.
#[test]
fn hard_coded_answers_match_the_entries() {
    let cases = [
        ("", GeodeticCrs::epsg_4326(), 1, true, "32601"),
        (
            "WGS 84 / UTM zone 60S",
            GeodeticCrs::epsg_4326(),
            60,
            false,
            "32760",
        ),
        (
            "NAD27_UTM_zone_11N",
            GeodeticCrs::epsg_4267(),
            11,
            true,
            "26711",
        ),
        ("", GeodeticCrs::epsg_4269(), 11, true, "26911"),
    ];
    for catalog in catalogs() {
        for (name, base, zone, north, code) in cases.clone() {
            let conversion = Conversion::utm(ObjectProperties::new(""), zone, north).unwrap();
            let crs = ProjectedCrs::new(
                ObjectProperties::new(name),
                Arc::new(base),
                Arc::new(conversion),
                CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
            )
            .unwrap();
            let found = crs.identify(None).unwrap();
            let entry = catalog.projected_crs("EPSG", code).unwrap();
            assert!(found[0].crs.is_equivalent_to(
                &Crs::Projected((*entry).clone()),
                Criterion::Equivalent,
                None,
            ));
        }
    }
}
