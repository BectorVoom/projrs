//! Texts that are read with a catalog, and written or identified again. Texts
//! and expected values come from upstream's `test_crs.cpp`.

// Upstream: PROJ/test/unit/test_crs.cpp

#![allow(clippy::panic, clippy::unwrap_used)]

mod export;
mod proj_db;
mod read_text;

use std::sync::Arc;

use export::{Objects, crs as by_code, esri, gdal, options, with_catalogs};
use projrs_core::crs::{Crs, DatumRef, GeodeticCrs, ProjectedCrs};
use projrs_core::identification::IdentifyCatalog;
use projrs_core::object::Criterion;
use projrs_core::projjson::{ProjJsonExport, ProjJsonOptions};
use projrs_core::settings::Settings;
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use projrs_db::identify::AuthorityCatalog;
use read_text::{crs, datum_name, geodetic, projected, wkt};

/// Upstream's `createFromUserInput` with a database.
#[track_caller]
fn user_crs(catalog: &Objects, text: &str) -> Crs {
    let mut settings = Settings::default();
    settings.set_use_proj4_init_rules(Some(true));
    let reader = UserInputReader::new()
        .with_catalog(catalog)
        .with_settings(&settings);
    match reader.read(text) {
        Ok(UserObject::Crs(crs)) => crs,
        other => panic!("{other:?}"),
    }
}

/// Checks that the CRS is found once, as `expected`, with full confidence.
#[track_caller]
fn check_identified(catalog: &Objects, found: ProjectedCrs, expected: &Crs) {
    let factory = AuthorityCatalog::new(catalog, "EPSG");
    let results = Crs::Projected(found)
        .identify(Some(&factory as &dyn IdentifyCatalog))
        .unwrap();
    assert_eq!(results.len(), 1, "{results:?}");
    assert_eq!(&results[0].crs, expected);
    assert_eq!(results[0].confidence, 100);
}

// Upstream: test_crs.cpp crs.IAU_1000_as_WKT2
#[test]
fn iau_1000_as_wkt2() {
    with_catalogs(|catalog| {
        let options = options(catalog, WktVersion::Wkt2_2019);
        let text = by_code(catalog, "IAU_2015", "1000")
            .to_wkt(&options)
            .unwrap();
        // The version is split from the authority.
        assert!(text.contains("ID[\"IAU\",1000,2015]"), "{text}");
        let again = user_crs(catalog, &text).to_wkt(&options).unwrap();
        assert!(again.contains("ID[\"IAU\",1000,2015]"), "{again}");
    });
}

// Upstream: test_crs.cpp crs.IAU_1000_as_PROJJSON
#[test]
fn iau_1000_as_projjson() {
    with_catalogs(|catalog| {
        let json = ProjJsonOptions::new().with_source(Arc::new(catalog.clone()));
        let text = by_code(catalog, "IAU_2015", "1000").to_projjson(&json);
        for part in [
            "\"authority\": \"IAU\",",
            "\"code\": 1000,",
            "\"version\": 2015",
        ] {
            assert!(text.contains(part), "{text}");
        }
        let options = options(catalog, WktVersion::Wkt2_2019);
        let again = user_crs(catalog, &text).to_wkt(&options).unwrap();
        assert!(again.contains("ID[\"IAU\",1000,2015]"), "{again}");
    });
}

// Upstream: test_crs.cpp crs.geographic3D_NAD83_as_WKT1_ESRI_database
#[test]
fn geographic3d_nad83_as_wkt1_esri_database() {
    with_catalogs(|catalog| {
        let text = r#"GEOGCS["GCS_North_American_1983",DATUM["D_North_American_1983",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],VERTCS["NAD_1983",DATUM["D_North_American_1983",SPHEROID["GRS_1980",6378137.0,298.257222101]],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#;
        let found = geodetic(crs(wkt(catalog, text)));
        assert!(found.is_geographic());
        let expected = r#"GEOGCS["GCS_NAD83",DATUM["D_North_American_1983",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433],LINUNIT["Meter",1.0]]"#;
        assert_eq!(esri(catalog, &found.into()), expected);
    });
}

// Upstream: test_crs.cpp crs.implicit_compound_ESRI_104024_plus_115844_as_WKT1_ESRI_with_database
#[test]
fn implicit_compound_esri_104024_plus_115844() {
    with_catalogs(|catalog| {
        let found: GeodeticCrs = geodetic(user_crs(catalog, "ESRI:104024+115844"));
        assert!(found.is_geographic());
        assert_eq!(found.coordinate_system().axes().len(), 3);
        let options = options(catalog, WktVersion::Wkt1Esri).with_linear_unit_node(false);
        let expected = r#"GEOGCS["California_SRS_Epoch_2017.50_(NAD83)",DATUM["California_SRS_Epoch_2017.50_(NAD83)",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],VERTCS["California_SRS_Epoch_2017.50_(NAD83)",DATUM["California_SRS_Epoch_2017.50_(NAD83)",SPHEROID["GRS_1980",6378137.0,298.257222101]],PARAMETER["Vertical_Shift",0.0],PARAMETER["Direction",1.0],UNIT["Meter",1.0]]"#;
        assert_eq!(Crs::from(found).to_wkt(&options).unwrap(), expected);
    });
}

// Upstream: test_crs.cpp crs.spherical_mercator_on_sphere_to_WKT1
#[test]
fn spherical_mercator_on_sphere_to_wkt1() {
    with_catalogs(|catalog| {
        let text = r#"PROJCRS["Moon (2015) - Sphere / Ocentric / Mercator",
    BASEGEOGCRS["Moon (2015) - Sphere / Ocentric",
        DATUM["Moon (2015) - Sphere",
            ELLIPSOID["Moon (2015) - Sphere",1737400,0,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Reference Meridian",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["IAU",30100,2015]],
    CONVERSION["Mercator",
        METHOD["Mercator (Spherical)",
            ID["EPSG",1026]],
        PARAMETER["Latitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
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
            LENGTHUNIT["metre",1]],
    ID["IAU",30190,2015]]"#;
        let found = projected(crs(wkt(catalog, text)));
        let expected = r#"PROJCS["Moon (2015) - Sphere / Ocentric / Mercator",
    GEOGCS["Moon (2015) - Sphere / Ocentric",
        DATUM["Moon (2015) - Sphere",
            SPHEROID["Moon (2015) - Sphere",1737400,0]],
        PRIMEM["Reference Meridian",0],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["IAU","30100"]],
    PROJECTION["Mercator_1SP"],
    PARAMETER["central_meridian",0],
    PARAMETER["false_easting",0],
    PARAMETER["false_northing",0],
    UNIT["metre",1],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH],
    AUTHORITY["IAU","30190"]]"#;
        assert_eq!(gdal(catalog, &found.into()), expected);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_3D_is_WKT1_equivalent_to_WKT2
#[test]
fn projectedcrs_3d_is_wkt1_equivalent_to_wkt2() {
    with_catalogs(|catalog| {
        // "Illegal" WKT1 with a projected 3D CRS.
        let text = r#"PROJCS["WGS 84 / UTM zone 16N [EGM08-1]",GEOGCS["WGS 84 / UTM zone 16N [EGM08-1]",DATUM["WGS84",SPHEROID["WGS84",6378137.000,298.257223563,AUTHORITY["EPSG","7030"]],AUTHORITY["EPSG","6326"]],PRIMEM["Greenwich",0.0000000000000000,AUTHORITY["EPSG","8901"]],UNIT["Degree",0.01745329251994329547,AUTHORITY["EPSG","9102"]],AUTHORITY["EPSG","32616"]],UNIT["Meter",1.00000000000000000000,AUTHORITY["EPSG","9001"]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0.0000000000000000],PARAMETER["central_meridian",-87.0000000002777938],PARAMETER["scale_factor",0.9996000000000000],PARAMETER["false_easting",500000.000],PARAMETER["false_northing",0.000],AXIS["Easting",EAST],AXIS["Northing",NORTH],AXIS["Height",UP],AUTHORITY["EPSG","32616"]]"#;
        let reader = WktReader::new().with_catalog(catalog).with_strict(false);
        let found = Crs::Projected(projected(reader.read_crs(text).unwrap().value));
        let wkt2 = found
            .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
            .unwrap();
        let again = Crs::Projected(projected(crs(wkt(catalog, &wkt2))));
        assert!(found.is_equivalent_to(&again, Criterion::EquivalentExceptAxisOrder, None));
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_from_WKT1_ESRI_ETRS89_with_db
#[test]
fn projectedcrs_from_wkt1_esri_etrs89_with_db() {
    with_catalogs(|catalog| {
        let found = projected(crs(wkt(
            catalog,
            r#"PROJCS["ETRS89 / ETRS-LAEA",GEOGCS["ETRS89",DATUM["European_Terrestrial_Reference_System_1989",SPHEROID["GRS 1980",6378137,298.257222101]],PRIMEM["Greenwich",0],UNIT["degree",0.01745329251994328]],PROJECTION["Lambert_Azimuthal_Equal_Area"],PARAMETER["latitude_of_center",52],PARAMETER["longitude_of_center",10],PARAMETER["false_easting",4321000],PARAMETER["false_northing",3210000],UNIT["metre",1]]"#,
        )));
        assert!(matches!(found.base().datum(), DatumRef::Datum(_)));
        assert_eq!(
            datum_name(found.base()),
            "European Terrestrial Reference System 1989"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_from_WKT1_ETRS89_with_db
#[test]
fn projectedcrs_from_wkt1_etrs89_with_db() {
    with_catalogs(|catalog| {
        let found = projected(crs(wkt(
            catalog,
            r#"PROJCS["ETRS89 / UTM zone 32N (N-E)",GEOGCS["ETRS89",    DATUM["European_Terrestrial_Reference_System_1989",        SPHEROID["GRS 1980",6378137,298.257222101,            AUTHORITY["EPSG","7019"]],        AUTHORITY["EPSG","6258"]],    PRIMEM["Greenwich",0,        AUTHORITY["EPSG","8901"]],    UNIT["degree",0.0174532925199433,        AUTHORITY["EPSG","9122"]],    AUTHORITY["EPSG","4258"]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",9],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],PARAMETER["false_northing",0],UNIT["metre",1,    AUTHORITY["EPSG","9001"]],AXIS["Northing",NORTH],AXIS["Easting",EAST]]"#,
        )));
        assert!(matches!(found.base().datum(), DatumRef::Datum(_)));
        assert_eq!(
            datum_name(found.base()),
            "European Terrestrial Reference System 1989"
        );
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_from_WKT1_ESRI_as_WKT1_ESRI
#[test]
fn projectedcrs_from_wkt1_esri_as_wkt1_esri() {
    with_catalogs(|catalog| {
        let text = r#"PROJCS["WGS_1984_Web_Mercator",GEOGCS["GCS_WGS_1984_Major_Auxiliary_Sphere",DATUM["D_WGS_1984_Major_Auxiliary_Sphere",SPHEROID["WGS_1984_Major_Auxiliary_Sphere",6378137.0,0.0]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Mercator"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Central_Meridian",0.0],PARAMETER["Standard_Parallel_1",0.0],UNIT["Meter",1.0]]"#;
        let found = projected(crs(wkt(catalog, text)));
        assert_eq!(esri(catalog, &found.into()), text);
    });
}

// Upstream: test_crs.cpp crs.projectedCRS_from_WKT1_ESRI_as_WKT1_ESRI_s_jtsk03_krovak_east_north
#[test]
fn projectedcrs_from_wkt1_esri_s_jtsk03_krovak_east_north() {
    with_catalogs(|catalog| {
        let text = r#"PROJCS["S-JTSK_[JTSK03]_Krovak_East_North",GEOGCS["S-JTSK_[JTSK03]",DATUM["S-JTSK_[JTSK03]",SPHEROID["Bessel_1841",6377397.155,299.1528128]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Krovak"],PARAMETER["False_Easting",0.0],PARAMETER["False_Northing",0.0],PARAMETER["Pseudo_Standard_Parallel_1",78.5],PARAMETER["Scale_Factor",0.9999],PARAMETER["Azimuth",30.2881397527778],PARAMETER["Longitude_Of_Center",24.8333333333333],PARAMETER["Latitude_Of_Center",49.5],PARAMETER["X_Scale",-1.0],PARAMETER["Y_Scale",1.0],PARAMETER["XY_Plane_Rotation",90.0],UNIT["Meter",1.0]]"#;
        let found = Crs::Projected(projected(crs(wkt(catalog, text))));
        let expected = r#"PROJCRS["S-JTSK [JTSK03] / Krovak East North",
    BASEGEOGCRS["S-JTSK [JTSK03]",
        DATUM["System of the Unified Trigonometrical Cadastral Network [JTSK03]",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]],
            ID["EPSG",1201]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["Degree",0.0174532925199433]]],
    CONVERSION["unknown",
        METHOD["Krovak (North Orientated)",
            ID["EPSG",1041]],
        PARAMETER["Latitude of projection centre",49.5,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8811]],
        PARAMETER["Longitude of origin",24.8333333333333,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8833]],
        PARAMETER["Co-latitude of cone axis",30.2881397527778,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",1036]],
        PARAMETER["Latitude of pseudo standard parallel",78.5,
            ANGLEUNIT["Degree",0.0174532925199433],
            ID["EPSG",8818]],
        PARAMETER["Scale factor on pseudo standard parallel",0.9999,
            SCALEUNIT["unity",1],
            ID["EPSG",8819]],
        PARAMETER["False easting",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",0,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["(E)",east,
            ORDER[1],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]],
        AXIS["(N)",north,
            ORDER[2],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#;
        let wkt2 = found
            .to_wkt(&options(catalog, WktVersion::Wkt2_2019))
            .unwrap();
        assert_eq!(wkt2, expected);
        assert_eq!(esri(catalog, &found), text);
    });
}

// Upstream: test_crs.cpp crs.ETRF2000_PL_CS92
#[test]
fn etrf2000_pl_cs92() {
    with_catalogs(|catalog| {
        let expected = by_code(catalog, "EPSG", "2180");
        let text = r#"PROJCRS["ETRF2000-PL / CS92",
    BASEGEOGCRS["ETRF2000-PL",
        DATUM["ETRF2000 Poland",
            ELLIPSOID["GRS 1980",6378137,298.257222101,
                LENGTHUNIT["metre",1]]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",9702]],
    CONVERSION["Poland CS92",
        METHOD["Transverse Mercator",
            ID["EPSG",9807]],
        PARAMETER["Latitude of natural origin",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",19,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",0.9993,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",500000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",-5300000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["northing (x)",north,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["easting (y)",east,
            ORDER[2],
            LENGTHUNIT["metre",1]],
    USAGE[
        SCOPE["Topographic mapping (medium and small scale)."],
        AREA["Poland - onshore and offshore."],
        BBOX[49,14.14,55.93,24.15]],
    ID["EPSG",2180]]"#;
        let found = projected(user_crs(catalog, text));
        assert_eq!(found.properties().name(), "ETRS89 / PL-1992");
        assert_eq!(found.base().properties().name(), "ETRS89");
        let value = Crs::Projected(found.clone());
        assert!(expected.is_equivalent_to(&value, Criterion::Equivalent, None));
        assert!(value.is_equivalent_to(&expected, Criterion::Equivalent, None));
        check_identified(catalog, found, &expected);
    });
}

// Upstream: test_crs.cpp crs.norway_ntm
#[test]
fn norway_ntm() {
    with_catalogs(|catalog| {
        let expected = by_code(catalog, "EPSG", "5105");
        let esri_wkt = r#"PROJCS["ETRS_1989_NTM_Zone_5",GEOGCS["GCS_ETRS_1989",DATUM["D_ETRS_1989",SPHEROID["GRS_1980",6378137.0,298.257222101]],PRIMEM["Greenwich",0.0],UNIT["Degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["False_Easting",100000.0],PARAMETER["False_Northing",1000000.0],PARAMETER["Central_Meridian",5.5],PARAMETER["Scale_Factor",1.0],PARAMETER["Latitude_Of_Origin",58.0],UNIT["Meter",1.0]]"#;
        // May change in a future version of the Esri database.
        assert_eq!(esri(catalog, &expected), esri_wkt);

        let found = projected(user_crs(catalog, esri_wkt));
        assert_eq!(
            found.properties().name(),
            "ETRS89-NOR [EUREF89] / NTM zone 5"
        );
        assert_eq!(found.base().properties().name(), "ETRS89-NOR [EUREF89]");
        assert!(matches!(found.base().datum(), DatumRef::Datum(_)));
        assert_eq!(datum_name(found.base()), "EUREF89");
        check_identified(catalog, found, &expected);

        let text = r#"PROJCRS["ETRS89 / NTM zone 5",
    BASEGEOGCRS["ETRS89",
        ENSEMBLE["European Terrestrial Reference System 1989 ensemble",
            MEMBER["European Terrestrial Reference Frame 1989"],
            MEMBER["European Terrestrial Reference Frame 1990"],
            MEMBER["European Terrestrial Reference Frame 1991"],
            MEMBER["European Terrestrial Reference Frame 1992"],
            MEMBER["European Terrestrial Reference Frame 1993"],
            MEMBER["European Terrestrial Reference Frame 1994"],
            MEMBER["European Terrestrial Reference Frame 1996"],
            MEMBER["European Terrestrial Reference Frame 1997"],
            MEMBER["European Terrestrial Reference Frame 2000"],
            MEMBER["European Terrestrial Reference Frame 2005"],
            MEMBER["European Terrestrial Reference Frame 2014"],
            MEMBER["European Terrestrial Reference Frame 2020"],
            ELLIPSOID["GRS 1980",6378137,298.257222101,
                LENGTHUNIT["metre",1]],
            ENSEMBLEACCURACY[0.1]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433]],
        ID["EPSG",4258]],
    CONVERSION["Norway TM zone 5",
        METHOD["Transverse Mercator",
            ID["EPSG",9807]],
        PARAMETER["Latitude of natural origin",58,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8801]],
        PARAMETER["Longitude of natural origin",5.5,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8802]],
        PARAMETER["Scale factor at natural origin",1,
            SCALEUNIT["unity",1],
            ID["EPSG",8805]],
        PARAMETER["False easting",100000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8806]],
        PARAMETER["False northing",1000000,
            LENGTHUNIT["metre",1],
            ID["EPSG",8807]]],
    CS[Cartesian,2],
        AXIS["northing (N)",north,
            ORDER[1],
            LENGTHUNIT["metre",1]],
        AXIS["easting (E)",east,
            ORDER[2],
            LENGTHUNIT["metre",1]],
    USAGE[
        SCOPE["Engineering survey."],
        AREA["Norway - onshore - west of 6°E."],
        BBOX[58.32,4.39,62.64,6.01]],
    ID["EPSG",5105]]"#;
        let found = projected(user_crs(catalog, text));
        let value = Crs::Projected(found.clone());
        assert!(expected.is_equivalent_to(&value, Criterion::Equivalent, None));
        assert!(value.is_equivalent_to(&expected, Criterion::Equivalent, None));
        check_identified(catalog, found, &expected);
    });
}
