//! `createFromUserInput`. Texts and expected values come from upstream's
//! `test_io.cpp`.

// Upstream: PROJ/test/unit/test_io.cpp

#![allow(clippy::float_cmp, clippy::panic, clippy::unwrap_used)]

mod export;
mod proj_db;
mod read_text;

use export::gdal;
use projrs_core::CoreError;
use projrs_core::catalog::CatalogError;
use projrs_core::crs::Crs;
use projrs_core::user_input::{UserInputError, UserInputReader, UserObject};
use read_text::{Catalog, catalogs};

fn try_read(catalog: &Catalog, text: &str) -> Result<UserObject, UserInputError> {
    UserInputReader::new().with_catalog(catalog).read(text)
}

#[track_caller]
fn read(catalog: &Catalog, text: &str) -> UserObject {
    match try_read(catalog, text) {
        Ok(object) => object,
        Err(error) => panic!("{text}: {error}"),
    }
}

#[track_caller]
fn read_crs(catalog: &Catalog, text: &str) -> Crs {
    match read(catalog, text) {
        UserObject::Crs(crs) => crs,
        other => panic!("{text}: not a CRS: {other:?}"),
    }
}

/// Upstream's `ParsingException`, which is not about a missing code.
#[track_caller]
fn check_rejected(result: Result<UserObject, UserInputError>) {
    match result {
        Err(UserInputError::Catalog(error)) => panic!("catalog error: {error}"),
        Err(_) => {}
        Ok(object) => panic!("accepted: {object:?}"),
    }
}

/// Upstream's `NoSuchAuthorityCodeException`.
#[track_caller]
fn check_missing(catalog: &Catalog, text: &str) {
    let result = try_read(catalog, text);
    assert!(
        matches!(
            result,
            Err(UserInputError::Catalog(CatalogError::NotFound { .. }))
        ),
        "{text}: {result:?}"
    );
}

fn name(crs: &Crs) -> &str {
    crs.properties().name()
}

// Partial: the concatenated and other coordinate operations need Phase 2
// (test_io.cpp 13764, 13774-13775, 14095-14104): `+proj=longlat` without
// `+type=crs` is an operation.
// Upstream: test_io.cpp io.createFromUserInput
#[test]
fn texts_without_a_catalog() {
    let reader = UserInputReader::new();
    for text in [
        "foo",
        "GEOGCRS",
        "+proj=unhandled +type=crs",
        "EPSG:4326",
        "ESRI:103668+EPSG:5703",
        "urn:ogc:def:crs:EPSG::4326",
        "urn:ogc:def:crs:IAU_2015::xxxx",
        "urn:ogc:def:crs:IAU:xxxx:1000",
        "urn:opengis:crs:EPSG::4326",
    ] {
        check_rejected(reader.read(text));
    }
    reader
        .read(
            " \n\t\rGEOGCRS[\"WGS 84\",\n    DATUM[\"World Geodetic System 1984\",\n        \
             ELLIPSOID[\"WGS 84\",6378137,298.257223563]],\n    CS[ellipsoidal,3],\n        \
             AXIS[\"latitude\",north,\n            UNIT[\"degree\",0.0174532925199433]],\n        \
             AXIS[\"longitude\",east,\n            UNIT[\"degree\",0.0174532925199433]],\n        \
             AXIS[\"ellipsoidal height\",up,\n            UNIT[\"metre\",1]],\n    \
             ID[\"EPSG\",4979]]",
        )
        .unwrap();
}

// Upstream: test_io.cpp io.createFromUserInput
#[test]
fn codes_and_urns() {
    for catalog in catalogs() {
        for text in [
            "urn:ogc:def:unhandled:EPSG::4326",
            "urn:ogc:def:crs,crs:EPSG::2393,unhandled_type:EPSG::5717",
            "urn:ogc:def:crs,crs:EPSG::2393::extra_element,crs:EPSG::EPSG",
            "urn:ogc:def:coordinateOperation,coordinateOperation:EPSG::3895,\
             unhandled_type:EPSG::1618",
            "urn:ogc:def:coordinateOperation,coordinateOperation:EPSG::3895::extra_element,\
             coordinateOperation:EPSG::1618",
            "urn:opengis:unhandled:EPSG::4326",
        ] {
            check_rejected(try_read(&catalog, text));
        }
        for text in [
            "urn:ogc:def:crs:non_existing_auth::4326",
            "urn:ogc:def:crs,crs:EPSG::2393,crs:EPSG::unexisting_code",
            "urn:ogc:def:coordinateOperation,coordinateOperation:EPSG::3895,\
             coordinateOperation:EPSG::unexisting_code",
            "ESRI:42+EPSG:5703",
            "ESRI:103668+EPSG:999999",
        ] {
            check_missing(&catalog, text);
        }
        for text in [
            "EPSG:4326",
            "epsg:4326",
            "NN2000:2018 height",
            "urn:ogc:def:crs:EPSG::4326",
            "urn:ogc:def:crs:EPSG:10:4326",
            "urn:ogc:def:datum:EPSG::6326",
            "urn:ogc:def:ensemble:EPSG::6326",
            "urn:ogc:def:meridian:EPSG::8901",
            "urn:ogc:def:ellipsoid:EPSG::7030",
            "IAU:1000",
            "IAU_2015:1000",
            "urn:ogc:def:crs:IAU::1000",
            "urn:ogc:def:crs:IAU_2015::1000",
            "urn:ogc:def:crs:IAU:2015:1000",
            "URN:OGC:DEF:CRS:OGC:1.3:CRS84",
            "urn:x-ogc:def:crs:EPSG::4326",
            "urn:opengis:def:crs:EPSG::4326",
            "urn:opengis:crs:EPSG::4326",
            "urn:x-ogc:def:crs:EPSG:4326",
        ] {
            read(&catalog, text);
        }
        read(&catalog, "urn:ogc:def:coordinateOperation:EPSG::1671");
        // Not yet: joining operations into a new one.
        let text = "urn:ogc:def:coordinateOperation,coordinateOperation:EPSG::3895,\
                    coordinateOperation:EPSG::1618";
        assert!(matches!(
            try_read(&catalog, text),
            Err(UserInputError::NeedsOperations)
        ));
    }
}

// Upstream: test_io.cpp io.createFromUserInput
#[test]
fn compound_crs_from_codes() {
    for catalog in catalogs() {
        for (text, expected) in [
            (
                "EPSG:2393+5717",
                "KKJ / Finland Uniform Coordinate System + N60 height",
            ),
            (
                "EPSG:2393+EPSG:5717",
                "KKJ / Finland Uniform Coordinate System + N60 height",
            ),
            (
                "ESRI:103668+EPSG:5703",
                "NAD_1983_HARN_Adj_MN_Ramsey_Meters + NAVD88 height",
            ),
            (
                "urn:ogc:def:crs,crs:EPSG::2393,crs:EPSG::5717",
                "KKJ / Finland Uniform Coordinate System + N60 height",
            ),
        ] {
            let crs = read_crs(&catalog, text);
            assert!(matches!(crs, Crs::Compound(_)), "{crs:?}");
            assert_eq!(name(&crs), expected);
        }

        // Not conformant, but accepted.
        let object = read_crs(&catalog, "EPSG:4326+4326");
        let expected = r#"COMPD_CS["WGS 84 + WGS 84",
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]],
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]]]"#;
        assert_eq!(gdal(&catalog, &object), expected);
        let Crs::Geodetic(crs) = object else {
            panic!("not geographic");
        };
        assert!(crs.is_geographic());
        assert_eq!(crs.properties().name(), "WGS 84");
        assert_eq!(crs.properties().epsg_code(), Some(4979));
        assert_eq!(crs.coordinate_system().axes().len(), 3);

        let result = try_read(&catalog, "EPSG:4326+4258");
        assert!(
            matches!(
                result,
                Err(UserInputError::Object(CoreError::DifferentGeographicCrs))
            ),
            "{result:?}"
        );

        let object = read_crs(&catalog, "EPSG:32631+4326");
        let expected = r#"COMPD_CS["WGS 84 / UTM zone 31N + WGS 84",
    PROJCS["WGS 84 / UTM zone 31N",
        GEOGCS["WGS 84",
            DATUM["WGS_1984",
                SPHEROID["WGS 84",6378137,298.257223563,
                    AUTHORITY["EPSG","7030"]],
                AUTHORITY["EPSG","6326"]],
            PRIMEM["Greenwich",0,
                AUTHORITY["EPSG","8901"]],
            UNIT["degree",0.0174532925199433,
                AUTHORITY["EPSG","9122"]],
            AUTHORITY["EPSG","4326"]],
        PROJECTION["Transverse_Mercator"],
        PARAMETER["latitude_of_origin",0],
        PARAMETER["central_meridian",3],
        PARAMETER["scale_factor",0.9996],
        PARAMETER["false_easting",500000],
        PARAMETER["false_northing",0],
        UNIT["metre",1,
            AUTHORITY["EPSG","9001"]],
        AXIS["Easting",EAST],
        AXIS["Northing",NORTH],
        AUTHORITY["EPSG","32631"]],
    GEOGCS["WGS 84",
        DATUM["WGS_1984",
            SPHEROID["WGS 84",6378137,298.257223563,
                AUTHORITY["EPSG","7030"]],
            AUTHORITY["EPSG","6326"]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4326"]]]"#;
        assert_eq!(gdal(&catalog, &object), expected);
        let Crs::Projected(crs) = object else {
            panic!("not projected");
        };
        assert_eq!(crs.properties().name(), "WGS 84 / UTM zone 31N");
        assert_eq!(crs.base().properties().epsg_code(), Some(4979));
        assert_eq!(crs.base().coordinate_system().axes().len(), 3);
        assert_eq!(crs.coordinate_system().axes().len(), 3);
    }
}

// Upstream: test_io.cpp io.createFromUserInput
#[test]
fn derived_crs_from_urns() {
    for catalog in catalogs() {
        let combined = |base: &str, system: &str, operation: &str| {
            format!("urn:ogc:def:crs,crs:{base},cs:{system},coordinateOperation:{operation}")
        };
        let Crs::Projected(crs) = read_crs(
            &catalog,
            &combined("EPSG::4979", "PROJ::ENh", "EPSG::16031"),
        ) else {
            panic!("not projected");
        };
        assert_eq!(crs.properties().name(), "WGS 84 (3D) / UTM zone 31N");
        assert_eq!(crs.base().properties().epsg_code(), Some(4979));
        assert_eq!(crs.coordinate_system().axes().len(), 3);
        assert_eq!(crs.conversion().properties().epsg_code(), Some(16031));

        for text in [
            // Not a conversion.
            combined("EPSG::4979", "PROJ::ENh", "EPSG::1024"),
            combined("", "PROJ::ENh", "EPSG::16031"),
            combined("EPSG::4979", "", "EPSG::16031"),
            "urn:ogc:def:crs,crs:EPSG::4979,cs:PROJ::ENh,coordinateOperation:".to_owned(),
        ] {
            let result = try_read(&catalog, &text);
            assert!(
                matches!(
                    result,
                    Err(UserInputError::BadComponent { .. }
                        | UserInputError::Catalog(CatalogError::WrongKind { .. }))
                ),
                "{text}: {result:?}"
            );
        }

        // Without geodetic sense.
        for (base, system, is_geocentric) in [(4978, 6500, true), (4979, 6423, false)] {
            let text = combined(
                &format!("EPSG::{base}"),
                &format!("EPSG::{system}"),
                "EPSG::16031",
            );
            let Crs::Geodetic(crs) = read_crs(&catalog, &text) else {
                panic!("not geodetic");
            };
            assert_eq!(crs.is_geocentric(), is_geocentric);
            assert_eq!(crs.base().unwrap().properties().epsg_code(), Some(base));
            assert_eq!(
                crs.coordinate_system().properties().epsg_code(),
                Some(system)
            );
            assert_eq!(
                crs.conversion().unwrap().properties().epsg_code(),
                Some(16031)
            );
        }
        let text = combined("EPSG::32631", "EPSG::4400", "EPSG::16031");
        let Crs::DerivedProjected(crs) = read_crs(&catalog, &text) else {
            panic!("not derived projected");
        };
        assert_eq!(crs.base().properties().epsg_code(), Some(32631));
        assert_eq!(crs.coordinate_system().properties().epsg_code(), Some(4400));
        assert_eq!(crs.conversion().properties().epsg_code(), Some(16031));
    }
}

// Upstream: test_io.cpp io.createFromUserInput
#[test]
fn derived_vertical_crs_from_urns() {
    for catalog in catalogs() {
        let read_vertical = |base: u32, system: u32, operation: u32| {
            let text = format!(
                "urn:ogc:def:crs,crs:EPSG::{base},cs:EPSG::{system},\
                 coordinateOperation:EPSG::{operation}"
            );
            let Crs::Vertical(crs) = read_crs(&catalog, &text) else {
                panic!("not vertical");
            };
            assert!(crs.conversion().is_some());
            crs
        };
        let crs = read_vertical(5703, 1030, 7813);
        assert_eq!(crs.properties().name(), "NAVD88 height (ft)");
        assert_eq!(crs.base().unwrap().properties().epsg_code(), Some(5703));
        assert_eq!(crs.coordinate_system().properties().epsg_code(), Some(1030));
        assert_eq!(
            crs.conversion().unwrap().properties().epsg_code(),
            Some(7813)
        );
        for (base, system, operation, expected) in [
            (5703, 6497, 7813, "NAVD88 height (ftUS)"),
            (6360, 6499, 7813, "NAVD88 height"),
            (5703, 6498, 7812, "NAVD88 depth"),
            (6360, 1043, 7812, "NAVD88 depth (ftUS)"),
            (6358, 6497, 7812, "NAVD88 height (ftUS)"),
        ] {
            let crs = read_vertical(base, system, operation);
            assert_eq!(crs.properties().name(), expected);
        }
    }
}

// Upstream: test_io.cpp io.createFromUserInput
#[test]
fn names() {
    for catalog in catalogs() {
        for text in [
            "foobar",
            "UTM zone 31",
            "WGS 84 + foobar",
            "foobar + EGM96 height",
        ] {
            check_rejected(try_read(&catalog, text));
        }
        // Too short to match "Amersfoort", and too short for the long name of
        // the Pseudo-Mercator.
        for text in ["foo", "omerc", "WGS 85"] {
            check_rejected(try_read(&catalog, text));
        }
        // An official name, and an alias of PROJ.
        for text in ["WGS 84", "WGS84"] {
            let crs = read_crs(&catalog, text);
            assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
        }
        for text in [
            "UTM zone 31N",
            "WGS84 UTM zone 31N",
            "ID74",
            "WGS84 PseudoMercator",
        ] {
            read(&catalog, text);
        }
        // Approximate matches of vertical CRSs.
        for (text, expected) in [
            ("NGF IGN69 height", "NGF-IGN69 height"),
            ("NGF IGN1969", "NGF-IGN 1969"),
            ("NGF IGN69", "NGF-IGN 1969"),
        ] {
            let crs = read_crs(&catalog, text);
            assert!(matches!(crs, Crs::Vertical(_)), "{crs:?}");
            assert_eq!(name(&crs), expected);
        }
        for (text, expected) in [
            ("WGS 84 + EGM96 height", "WGS 84 + EGM96 height"),
            ("WGS 84 + EGM96", "WGS 84 + EGM96 height"),
            ("WGS84 + NAVD88 height", "WGS 84 + NAVD88 height"),
        ] {
            let crs = read_crs(&catalog, text);
            assert!(matches!(crs, Crs::Compound(_)), "{crs:?}");
            assert_eq!(name(&crs), expected);
        }
        // A compound CRS with this name.
        let crs = read_crs(&catalog, "WGS 84 / World Mercator + EGM2008 height");
        assert!(matches!(crs, Crs::Compound(_)), "{crs:?}");
        assert_eq!(crs.properties().identifiers().len(), 1);
        let ensemble = read(&catalog, "World Geodetic System 1984 ensemble");
        let UserObject::DatumEnsemble(ensemble) = ensemble else {
            panic!("not an ensemble: {ensemble:?}");
        };
        assert_eq!(ensemble.properties().identifiers().len(), 1);
        let crs = read_crs(&catalog, "WGS 84 UTM 31 north");
        assert!(matches!(crs, Crs::Projected(_)), "{crs:?}");
        assert_eq!(name(&crs), "WGS 84 / UTM zone 31N");
    }
}

// Upstream: test_io.cpp io.createFromUserInput
#[test]
fn coordinate_epochs() {
    for catalog in catalogs() {
        for text in [
            "@",
            "ITRF2014@",
            "ITRF2014@foo",
            "foo@2025",
            "@2025",
            // A static CRS takes no epoch.
            "RGF93@2025",
        ] {
            check_rejected(try_read(&catalog, text));
        }
        for text in ["ITRF2014@2025.1", "ITRF2014 @ 2025.1", "EPSG:9000 @ 2025.1"] {
            let UserObject::CoordinateMetadata(metadata) = read(&catalog, text) else {
                panic!("no coordinate metadata");
            };
            assert_eq!(metadata.epoch(), Some(2025.1));
        }
    }
}
