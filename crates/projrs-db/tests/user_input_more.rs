//! More texts of users. Texts and expected values come from upstream's
//! `test_io.cpp`.

// Upstream: PROJ/test/unit/test_io.cpp

#![allow(clippy::float_cmp, clippy::panic, clippy::unwrap_used)]

mod proj_db;
mod read_text;

use projrs_core::CoreError;
use projrs_core::catalog::CatalogError;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, DatumRef};
use projrs_core::object::Criterion;
use projrs_core::proj_string::writer::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::settings::Settings;
use projrs_core::unit::UnitOfMeasure;
use projrs_core::user_input::{UserInputError, UserInputReader, UserObject};
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};
use read_text::{Catalog, catalogs, geodetic, projected, wkt};

fn try_read(catalog: &Catalog, text: &str) -> Result<UserObject, UserInputError> {
    UserInputReader::new().with_catalog(catalog).read(text)
}

#[track_caller]
fn crs_of(result: Result<UserObject, UserInputError>) -> Crs {
    match result {
        Ok(UserObject::Crs(crs)) => crs,
        other => panic!("not a CRS: {other:?}"),
    }
}

#[track_caller]
fn proj(crs: &Crs) -> String {
    crs.to_proj_string(&ProjStringOptions::new()).unwrap()
}

fn auto(text: &str) -> Result<UserObject, UserInputError> {
    UserInputReader::new().read(text)
}

/// The CRS of an `AUTO:` text: the name of its conversion and its PROJ string.
#[track_caller]
fn check_auto(text: &str, conversion: Option<&str>, expected: &str) {
    let crs = crs_of(auto(text));
    let Crs::Projected(projected) = &crs else {
        panic!("not projected: {crs:?}");
    };
    if let Some(conversion) = conversion {
        assert_eq!(projected.conversion().properties().name(), conversion);
    }
    assert_eq!(proj(&crs), expected);
}

// Upstream: test_io.cpp io.createFromUserInput_OGC_AUTO
#[test]
fn ogc_auto_codes() {
    for (text, name, expected) in [
        (
            r#"AUTO:42001,-117,33"#,
            r#"UTM zone 11N"#,
            r#"+proj=utm +zone=11 +datum=WGS84 +units=m +no_defs +type=crs"#,
        ),
        (
            r#"AUTO:42001,-117,-33"#,
            r#"UTM zone 11S"#,
            r#"+proj=utm +zone=11 +south +datum=WGS84 +units=m +no_defs +type=crs"#,
        ),
        (
            r#"AUTO:42001,9001,-117,33"#,
            r#"UTM zone 11N"#,
            r#"+proj=utm +zone=11 +datum=WGS84 +units=m +no_defs +type=crs"#,
        ),
        (
            r#"AUTO:42001,9002,-117,33"#,
            r#"UTM zone 11N"#,
            r#"+proj=utm +zone=11 +datum=WGS84 +units=ft +no_defs +type=crs"#,
        ),
        (
            r#"AUTO:42001,9003,-117,33"#,
            r#"UTM zone 11N"#,
            r#"+proj=utm +zone=11 +datum=WGS84 +units=us-ft +no_defs +type=crs"#,
        ),
    ] {
        check_auto(text, Some(name), expected);
    }
    for text in [
        "AUTO:42001,0,-117,33",
        "AUTO:42001,-180.01,33",
        "AUTO:42001,180,33",
    ] {
        assert!(
            matches!(auto(text), Err(UserInputError::BadAutoCrs)),
            "{text}"
        );
    }
    crs_of(auto("AUTO:42001,-180,33"));
    crs_of(auto("AUTO:42001,179.999,33"));
    for text in ["AUTO:42001", "AUTO:42999,1,0"] {
        assert!(
            matches!(auto(text), Err(UserInputError::BadAutoCrs)),
            "{text}"
        );
    }
    check_auto(
        r#"AUTO:42002,1,2"#,
        Some(r#"Transverse Mercator"#),
        r#"+proj=tmerc +lat_0=0 +lon_0=1 +k=0.9996 +x_0=500000 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"#,
    );
    check_auto(
        r#"AUTO:42002,1,-2"#,
        Some(r#"Transverse Mercator"#),
        r#"+proj=tmerc +lat_0=0 +lon_0=1 +k=0.9996 +x_0=500000 +y_0=10000000 +datum=WGS84 +units=m +no_defs +type=crs"#,
    );
    check_auto(
        r#"urn:ogc:def:crs:OGC::AUTO42001:-117:33"#,
        None,
        r#"+proj=utm +zone=11 +datum=WGS84 +units=m +no_defs +type=crs"#,
    );
    check_auto(
        r#"AUTO:42003,1,2"#,
        None,
        r#"+proj=ortho +lat_0=2 +lon_0=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"#,
    );
    check_auto(
        r#"AUTO:42004,1,0"#,
        None,
        r#"+proj=eqc +lat_ts=0 +lat_0=0 +lon_0=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"#,
    );
    check_auto(
        r#"AUTO:42005,1"#,
        None,
        r#"+proj=moll +lon_0=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"#,
    );
    check_auto(
        r#"AUTO:42005,9001,1"#,
        None,
        r#"+proj=moll +lon_0=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs +type=crs"#,
    );
}

// Upstream: test_io.cpp io.createFromUserInput_hack_EPSG_102100
#[test]
fn epsg_102100_is_esri() {
    for catalog in catalogs() {
        let crs = crs_of(try_read(&catalog, "EPSG:102100"));
        let ids = crs.properties().identifiers();
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].code_space(), Some("ESRI"));
        assert_eq!(ids[0].code(), "102100");
    }
}

// Upstream: test_io.cpp io.createFromUserInput_ogc_crs_url
#[test]
fn ogc_crs_urls() {
    const URL: &str = "http://www.opengis.net/def/crs";
    const COMPOUND: &str = "http://www.opengis.net/def/crs-compound?";
    for catalog in catalogs() {
        for path in ["EPSG/0/4326", "IAU/2015/49900", "IAU/0/49900"] {
            let crs = crs_of(try_read(&catalog, &format!("{URL}/{path}")));
            assert!(geodetic(crs).is_geographic());
        }
        for text in [URL.to_owned(), format!("{URL}/EPSG/0")] {
            let result = try_read(&catalog, &text);
            assert!(matches!(result, Err(UserInputError::BadUrl)), "{result:?}");
        }
        for path in ["EPSG/0/XXXX", "IAU/2015/invalid"] {
            let result = try_read(&catalog, &format!("{URL}/{path}"));
            assert!(
                matches!(
                    result,
                    Err(UserInputError::Catalog(CatalogError::NotFound { .. }))
                ),
                "{result:?}"
            );
        }
        let first = format!("1={URL}/EPSG/0/4326");
        let compound = format!("{COMPOUND}{first}&2={URL}/EPSG/0/3855");
        let crs = crs_of(try_read(&catalog, &compound));
        assert!(matches!(crs, Crs::Compound(_)), "{crs:?}");
        assert_eq!(crs.properties().name(), "WGS 84 + EGM2008 height");

        let result = try_read(&catalog, COMPOUND);
        assert!(matches!(result, Err(UserInputError::BadUrl)), "{result:?}");
        // One part, and two horizontal parts.
        for text in [
            format!("{COMPOUND}{first}"),
            format!("{COMPOUND}{first}&2={URL}/EPSG/0/4326"),
        ] {
            let result = try_read(&catalog, &text);
            assert!(
                matches!(
                    result,
                    Err(UserInputError::Object(
                        CoreError::TooFewComponents { .. } | CoreError::UnsuitableComponents { .. }
                    ))
                ),
                "{result:?}"
            );
        }
        for rest in [
            format!("&3={URL}/EPSG/0/3855"),
            "&bla".to_owned(),
            format!("&two={URL}/EPSG/0/3855"),
        ] {
            let result = try_read(&catalog, &format!("{COMPOUND}{first}{rest}"));
            assert!(matches!(result, Err(UserInputError::BadUrl)), "{result:?}");
        }
    }
}

// Upstream: test_io.cpp io.projcs_TOWGS84_7terms_autocorrect
#[test]
fn wrong_sign_of_towgs84_rotations() {
    for catalog in catalogs() {
        let text = r#"PROJCS["BD72 / Belgian Lambert 72",
    GEOGCS["BD72",
        DATUM["Reseau_National_Belge_1972",
            SPHEROID["International 1924",6378388,297],
            TOWGS84[-106.8686,52.2978,-103.7239,-0.3366,0.457,-1.8422,-1.2747]],
        PRIMEM["Greenwich",0,
            AUTHORITY["EPSG","8901"]],
        UNIT["degree",0.0174532925199433,
            AUTHORITY["EPSG","9122"]],
        AUTHORITY["EPSG","4313"]],
    PROJECTION["Lambert_Conformal_Conic_2SP"],
    PARAMETER["latitude_of_origin",90],
    PARAMETER["central_meridian",4.36748666666667],
    PARAMETER["standard_parallel_1",51.1666672333333],
    PARAMETER["standard_parallel_2",49.8333339],
    PARAMETER["false_easting",150000.013],
    PARAMETER["false_northing",5400088.438],
    UNIT["metre",1,
        AUTHORITY["EPSG","9001"]],
    AXIS["Easting",EAST],
    AXIS["Northing",NORTH],
    AUTHORITY["EPSG","31370"]]"#;
        let crs = match wkt(&catalog, text) {
            projrs_core::wkt::WktObject::Crs(Crs::Bound(bound)) => bound,
            other => panic!("not a bound CRS: {other:?}"),
        };
        let found = crs.transformation().towgs84_parameters().unwrap();
        let expected = [
            -106.8686, 52.2978, -103.7239, 0.3366, -0.457, 1.8422, -1.2747,
        ];
        for (value, expected) in found.iter().zip(expected) {
            assert!((value - expected).abs() < 1e-10, "{found:?}");
        }
    }
}

// Upstream: test_io.cpp io.projparse_longlat_towgs84_7_terms_autocorrect
#[test]
fn towgs84_of_a_proj_string_is_kept_right() {
    let mut settings = Settings::default();
    settings.set_use_proj4_init_rules(Some(true));
    for catalog in catalogs() {
        let text = r#"+proj=lcc +lat_0=90 +lon_0=4.36748666666667 +lat_1=51.1666672333333 +lat_2=49.8333339 +x_0=150000.013 +y_0=5400088.438 +ellps=intl +towgs84=-106.8686,52.2978,-103.7239,-0.3366,0.457,-1.8422,-1.2747 +units=m +no_defs +type=crs"#;
        let reader = UserInputReader::new()
            .with_catalog(&catalog)
            .with_settings(&settings);
        let crs = crs_of(reader.read(text));
        assert!(matches!(crs, Crs::Bound(_)), "{crs:?}");
        let options = ProjStringOptions::new().with_convention(ProjConvention::Proj4);
        let expected = r#"+proj=lcc +lat_0=90 +lon_0=4.36748666666667 +lat_1=51.1666672333333 +lat_2=49.8333339 +x_0=150000.013 +y_0=5400088.438 +ellps=intl +towgs84=-106.8686,52.2978,-103.7239,0.3366,-0.457,1.8422,-1.2747 +units=m +no_defs +type=crs"#;
        assert_eq!(crs.to_proj_string(&options).unwrap(), expected);
    }
}

// Partial: the two coordinate operations need Phase 2 (test_io.cpp
// 13547-13556, 13568-13577).
// Upstream: test_io.cpp io.projparse_init
#[test]
fn init_codes_with_proj4_rules() {
    let mut settings = Settings::default();
    settings.set_use_proj4_init_rules(Some(true));
    for catalog in catalogs() {
        // Not allowed without the rules.
        let result = try_read(&catalog, "init=epsg:4326 +type=crs");
        assert!(result.is_err(), "{result:?}");
        let reader = UserInputReader::new()
            .with_catalog(&catalog)
            .with_settings(&settings);

        let crs = geodetic(crs_of(reader.read("init=epsg:4326")));
        let expected = CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE);
        assert!(
            crs.coordinate_system()
                .is_equivalent_to(&expected, Criterion::Strict)
        );

        let text = r#"+init=epsg:4326 +no_defs +type=crs +wktext"#;
        let crs = crs_of(reader.read(text));
        assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
        let exported = crs.to_wkt(&WktOptions::new(WktVersion::Wkt2_2015)).unwrap();
        assert!(exported.starts_with("GEODCRS[\"WGS 84\""), "{exported}");

        let crs = projected(crs_of(reader.read("init=epsg:3040 +type=crs")));
        let expected = CoordinateSystem::easting_northing(UnitOfMeasure::METRE);
        assert!(
            crs.coordinate_system()
                .is_equivalent_to(&expected, Criterion::Strict)
        );

        let crs = crs_of(reader.read("+title=mytitle +init=epsg:4326 +over"));
        assert!(matches!(&crs, Crs::Geodetic(crs) if crs.is_geographic()));
        assert_eq!(crs.properties().name(), "mytitle");
        assert_eq!(
            proj(&crs),
            r#"+proj=longlat +datum=WGS84 +over +no_defs +type=crs"#
        );
    }
}

// Upstream: test_io.cpp json_import.ensemble_without_members
#[test]
fn json_ensemble_members_from_the_catalog() {
    for catalog in catalogs() {
        let text = r#"{
  "type": "GeographicCRS",
  "name": "WGS 84",
  "datum_ensemble": {
    "name": "World Geodetic System 1984 ensemble",
    "ellipsoid": {
      "name": "WGS 84",
      "semi_major_axis": 6378137,
      "inverse_flattening": 298.257223563
    },
    "accuracy": "2.0",
    "id": {
      "authority": "EPSG",
      "code": 6326
    }
  },
  "coordinate_system": {
    "subtype": "ellipsoidal",
    "axis": [
      {
        "name": "Geodetic latitude",
        "abbreviation": "Lat",
        "direction": "north",
        "unit": "degree"
      },
      {
        "name": "Geodetic longitude",
        "abbreviation": "Lon",
        "direction": "east",
        "unit": "degree"
      }
    ]
  }
}"#;
        let crs = geodetic(crs_of(try_read(&catalog, text)));
        let DatumRef::Ensemble(ensemble) = crs.datum() else {
            panic!("not an ensemble");
        };
        assert!(ensemble.members().len() >= 2);
    }
}

// Upstream: test_io.cpp json_import.ensemble_without_members_unknown_name
#[test]
fn json_unknown_ensemble_without_members() {
    for catalog in catalogs() {
        let text = r#"{
  "type": "GeographicCRS",
  "name": "WGS 84",
  "datum_ensemble": {
    "name": "i do not exist",
    "ellipsoid": {
      "name": "WGS 84",
      "semi_major_axis": 6378137,
      "inverse_flattening": 298.257223563
    },
    "accuracy": "2.0",
    "id": {
      "authority": "EPSG",
      "code": 6326
    }
  },
  "coordinate_system": {
    "subtype": "ellipsoidal",
    "axis": [
      {
        "name": "Geodetic latitude",
        "abbreviation": "Lat",
        "direction": "north",
        "unit": "degree"
      },
      {
        "name": "Geodetic longitude",
        "abbreviation": "Lon",
        "direction": "east",
        "unit": "degree"
      }
    ]
  }
}"#;
        let result = try_read(&catalog, text);
        assert!(
            matches!(result, Err(UserInputError::Parse(_))),
            "{result:?}"
        );
    }
}

// Upstream: test_io.cpp json_import.invalid_CoordinateMetadata
#[test]
fn json_invalid_coordinate_metadata() {
    for text in [
        r#"{
  "$schema": "foo",
  "type": "CoordinateMetadata"
}"#,
        r#"{
  "$schema": "foo",
  "type": "CoordinateMetadata",
  "crs": "not quite a CRS..."
}"#,
        r#"{
  "$schema": "https://proj.org/schemas/v0.6/projjson.schema.json",
  "type": "CoordinateMetadata",
  "crs": {
    "type": "GeographicCRS",
    "name": "ITRF2014",
    "datum": {
      "type": "DynamicGeodeticReferenceFrame",
      "name": "International Terrestrial Reference Frame 2014",
      "frame_reference_epoch": 2010,
      "ellipsoid": {
        "name": "GRS 1980",
        "semi_major_axis": 6378137,
        "inverse_flattening": 298.257222101
      }
    },
    "coordinate_system": {
      "subtype": "ellipsoidal",
      "axis": [
        {
          "name": "Geodetic latitude",
          "abbreviation": "Lat",
          "direction": "north",
          "unit": "degree"
        },
        {
          "name": "Geodetic longitude",
          "abbreviation": "Lon",
          "direction": "east",
          "unit": "degree"
        }
      ]
    },
    "id": {
      "authority": "EPSG",
      "code": 9000
    }
  },
  "coordinateEpoch": "this should be a number"
}"#,
    ] {
        let result = UserInputReader::new().read(text);
        assert!(
            matches!(result, Err(UserInputError::Parse(_))),
            "{result:?}"
        );
    }
}
