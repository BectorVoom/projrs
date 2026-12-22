//! Lists and name search with the real database, as upstream tests them.

// Upstream: PROJ/test/unit/test_factory.cpp
// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(clippy::unwrap_used)]

mod proj_db;

use std::collections::BTreeSet;

use projrs_core::catalog::AuthorityCode;
use projrs_core::conversion::CoordinateOperation;
use projrs_db::DatabaseError;
use projrs_db::row::TableId;
use projrs_db::search::{
    AreaFilter, AreaRelation, CrsFilter, CrsInfo, NameMatch, NameQuery, ObjectType,
};
use projrs_db::sqlite::SqliteRows;

use proj_db::{catalogs, database};

fn epsg(code: &str) -> AuthorityCode {
    AuthorityCode::new("EPSG", code)
}

const EXACT: NameQuery<'static> = NameQuery {
    types: &[],
    approximate: false,
    limit: None,
    use_aliases: true,
};

// Upstream: test_c_api.cpp CApi.proj_get_authorities_from_database
#[test]
fn authorities() {
    for catalog in catalogs() {
        let names: Vec<_> = catalog
            .search("")
            .authorities()
            .unwrap()
            .into_iter()
            .collect();
        let expected = [
            "EPSG", "ESRI", "IAU_2015", "IGNF", "NKG", "NRCAN", "OGC", "PROJ",
        ];
        assert_eq!(names, expected);
    }
}

// Upstream: test_factory.cpp factory.getMetadata
#[test]
fn metadata() {
    for catalog in catalogs() {
        let search = catalog.search("");
        assert_eq!(search.metadata("i_do_not_exist").unwrap(), None);
        let version = search.metadata("IGNF.VERSION").unwrap();
        assert_eq!(version.as_deref(), Some("3.1.0"));
    }
}

#[test]
fn database_structure() {
    let rows = SqliteRows::open(database(), &[]).unwrap();
    let structure = rows.structure().unwrap().join("\n");
    for part in [
        "CREATE TABLE metadata",
        "CREATE VIEW crs_view",
        "CREATE TRIGGER",
        "INSERT INTO metadata VALUES('DATABASE.LAYOUT.VERSION.MAJOR'",
    ] {
        assert!(structure.contains(part), "{part}");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_getAuthorityCodes
// Upstream: test_c_api.cpp CApi.proj_get_codes_from_database
#[test]
fn codes_of_an_authority() {
    use ObjectType as T;
    for catalog in catalogs() {
        let search = catalog.search("EPSG");
        let codes = |kind| search.authority_codes(kind, true).unwrap();
        // A type has the codes of its parts and no others.
        let parts: [(T, &[T]); 5] = [
            (
                T::Datum,
                &[T::GeodeticDatum, T::VerticalDatum, T::EngineeringDatum],
            ),
            (T::GeodeticCrs, &[T::GeocentricCrs, T::GeographicCrs]),
            (T::GeographicCrs, &[T::Geographic2dCrs, T::Geographic3dCrs]),
            (
                T::Crs,
                &[
                    T::GeodeticCrs,
                    T::ProjectedCrs,
                    T::VerticalCrs,
                    T::CompoundCrs,
                    T::EngineeringCrs,
                ],
            ),
            (
                T::CoordinateOperation,
                &[T::Conversion, T::Transformation, T::ConcatenatedOperation],
            ),
        ];
        for (whole, parts) in parts {
            let mut merged = BTreeSet::new();
            for &part in parts {
                let part_codes = codes(part);
                assert!(!part_codes.is_empty(), "{part:?}");
                assert!(part_codes.len() < codes(whole).len(), "{part:?}");
                merged.extend(part_codes);
            }
            assert_eq!(codes(whole), merged, "{whole:?}");
        }
        assert_eq!(
            codes(T::Geographic2dCrs).len() + codes(T::Geographic3dCrs).len(),
            codes(T::GeographicCrs).len()
        );
        assert_eq!(
            codes(T::GeocentricCrs).len() + codes(T::GeographicCrs).len(),
            codes(T::GeodeticCrs).len()
        );
        assert!(codes(T::DerivedProjectedCrs).is_empty());

        let first = |kind| codes(kind).into_iter().next().unwrap();
        catalog
            .prime_meridian("EPSG", &first(T::PrimeMeridian))
            .unwrap();
        catalog.ellipsoid("EPSG", &first(T::Ellipsoid)).unwrap();
        catalog.datum("EPSG", &first(T::Datum)).unwrap();
        catalog
            .datum_ensemble("EPSG", &first(T::DatumEnsemble), "")
            .unwrap();
        catalog
            .engineering_datum("EPSG", &first(T::EngineeringDatum))
            .unwrap();
        catalog
            .geographic_crs("EPSG", &first(T::Geographic3dCrs))
            .unwrap();
        catalog
            .vertical_crs("EPSG", &first(T::VerticalCrs))
            .unwrap();
        catalog
            .projected_crs("EPSG", &first(T::ProjectedCrs))
            .unwrap();
        catalog
            .compound_crs("EPSG", &first(T::CompoundCrs))
            .unwrap();
        catalog
            .engineering_crs("EPSG", &first(T::EngineeringCrs))
            .unwrap();
        catalog.conversion("EPSG", &first(T::Conversion)).unwrap();
        let operation = |kind| {
            catalog
                .coordinate_operation("EPSG", &first(kind), false)
                .unwrap()
        };
        operation(T::CoordinateOperation);
        assert!(matches!(
            operation(T::Transformation),
            CoordinateOperation::Transformation(_)
        ));
        assert!(matches!(
            operation(T::ConcatenatedOperation),
            CoordinateOperation::Concatenated(_)
        ));

        let dynamic = first(T::DynamicGeodeticDatum);
        assert!(
            catalog
                .geodetic_datum("EPSG", &dynamic)
                .unwrap()
                .frame_reference_epoch()
                .is_some()
        );
        let dynamic = first(T::DynamicVerticalDatum);
        assert!(
            catalog
                .vertical_datum("EPSG", &dynamic)
                .unwrap()
                .frame_reference_epoch()
                .is_some()
        );
        assert!(codes(T::DynamicGeodeticDatum).len() < codes(T::GeodeticDatum).len());
        assert!(codes(T::DynamicVerticalDatum).len() < codes(T::VerticalDatum).len());

        let current = search.authority_codes(T::ProjectedCrs, false).unwrap();
        assert!(current.len() < codes(T::ProjectedCrs).len());
        // Upstream asks for one authority here, and knows no word for all.
        for all in ["", "any"] {
            let codes = catalog.search(all).authority_codes(T::Crs, true).unwrap();
            assert!(codes.is_empty());
        }
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_getDescriptionText
#[test]
fn descriptions() {
    for catalog in catalogs() {
        let search = catalog.search("EPSG");
        assert_eq!(search.description("-1").unwrap(), None);
        assert_eq!(
            search.description("10000").unwrap().unwrap(),
            "ETRS89-FRA [RGF93 v1] to NGF-IGN69 height (1)"
        );
        // An area has the same code, but the CRS comes first.
        assert_eq!(search.description("4326").unwrap().unwrap(), "WGS 84");
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_identifyBodyFromSemiMajorAxis
#[test]
fn body_by_radius() {
    for catalog in catalogs() {
        let search = catalog.search("");
        assert_eq!(search.body_by_radius(6_378_137.0, 1e-5).unwrap(), "Earth");
        assert!(matches!(
            search.body_by_radius(1.0, 1e-5),
            Err(DatabaseError::NoMatch)
        ));
        assert!(matches!(
            search.body_by_radius(6_378_137.0, 1e10),
            Err(DatabaseError::SeveralMatches)
        ));
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_getAvailableGeoidmodels
// Upstream: test_c_api.cpp CApi.proj_get_geoid_models_from_database
#[test]
fn geoid_models() {
    for catalog in catalogs() {
        let models = |code| catalog.search("EPSG").geoid_models(code).unwrap();
        assert!(models("4326").is_empty());
        for code in ["5703", "6360", "8228", "6357", "6358"] {
            let models = models(code);
            for name in ["GEOID12B", "GEOID18", "GGM10"] {
                assert!(models.contains(name), "{code} {name}");
            }
            assert!(!models.contains("OSGM15"), "{code}");
        }
        for code in ["5701", "5732"] {
            let models = models(code);
            assert!(models.contains("OSGM15"), "{code}");
            assert!(!models.contains("GEOID12B"), "{code}");
        }
        let nothing = catalog.search("ESRI").geoid_models("5703").unwrap();
        assert!(nothing.is_empty());
    }
}

// Upstream: test_factory.cpp factory.getUnitList
// Upstream: test_c_api.cpp CApi.proj_get_units_from_database
#[test]
fn units() {
    for catalog in catalogs() {
        let units = catalog.search("").units().unwrap();
        for (authority, code, name, category) in [
            ("EPSG", "1027", "millimetres per year", "linear_per_time"),
            ("EPSG", "1028", "parts per billion", "scale"),
            ("EPSG", "1029", "year", "time"),
            (
                "EPSG",
                "1032",
                "milliarc-seconds per year",
                "angular_per_time",
            ),
            ("EPSG", "1036", "unity per second", "scale_per_time"),
            ("EPSG", "9001", "metre", "linear"),
            ("EPSG", "9101", "radian", "angular"),
            ("PROJ", "DM", "decimeter", "linear"),
        ] {
            let id = AuthorityCode::new(authority, code);
            let unit = units.iter().find(|unit| unit.id == id).unwrap();
            assert_eq!(
                (unit.name.as_str(), unit.category.as_str()),
                (name, category)
            );
            assert!(!unit.is_deprecated);
        }
        let meter = units.iter().find(|unit| unit.id == epsg("9001")).unwrap();
        assert_eq!(
            (meter.factor, meter.short_name.as_deref()),
            (1.0, Some("m"))
        );
        let decimeter = units.iter().find(|unit| unit.name == "decimeter").unwrap();
        assert_eq!(decimeter.factor, 0.1);
        assert_eq!(decimeter.short_name.as_deref(), Some("dm"));
        // This factor is not in the database.
        let degrees = units.iter().find(|unit| unit.id == epsg("9110")).unwrap();
        assert_eq!((degrees.factor, degrees.short_name.as_deref()), (0.0, None));

        let of_epsg = catalog.search("EPSG").units().unwrap();
        assert!(of_epsg.len() > 1);
        assert!(of_epsg.iter().all(|unit| unit.id.authority() == "EPSG"));
    }
}

// Upstream: test_factory.cpp factory.getCelestialBodyList
// Upstream: test_c_api.cpp CApi.proj_get_celestial_body_list_from_database
#[test]
fn bodies() {
    for catalog in catalogs() {
        let all = catalog.search("").bodies().unwrap();
        assert!(all.is_sorted());
        let names = |authority: &str| {
            let of_authority = all.iter().filter(|body| body.authority == authority);
            of_authority
                .map(|body| body.name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names("PROJ"), ["Earth"]);
        assert!(names("ESRI").contains(&"Ganymede"));
        let of_esri = catalog.search("ESRI").bodies().unwrap();
        assert!(of_esri.len() > 1);
        assert!(of_esri.iter().all(|body| body.authority == "ESRI"));
    }
}

// Upstream: test_factory.cpp factory.listAreaOfUseFromName
#[test]
fn areas_by_name() {
    for catalog in catalogs() {
        let search = catalog.search("");
        let areas = search.areas_by_name("Denmark - onshore", false).unwrap();
        assert_eq!(areas, [epsg("3237")]);
        assert!(search.areas_by_name("Denmark", true).unwrap().len() > 1);
        let nothing = search.areas_by_name("no where land", false).unwrap();
        assert!(nothing.is_empty());
        let other = catalog.search("ESRI");
        let nothing = other.areas_by_name("Denmark - onshore", false).unwrap();
        assert!(nothing.is_empty());
    }
}

#[track_caller]
fn find<'a>(list: &'a [CrsInfo], authority: &str, code: &str) -> &'a CrsInfo {
    let id = AuthorityCode::new(authority, code);
    list.iter().find(|crs| crs.id == id).unwrap()
}

// Upstream: test_factory.cpp factory.getCRSInfoList
// Upstream: test_c_api.cpp CApi.proj_get_crs_info_list_from_database
#[test]
fn list_of_all_crs() {
    for catalog in catalogs() {
        let with_deprecated = CrsFilter {
            allow_deprecated: true,
            ..CrsFilter::default()
        };
        let all = catalog.search("").crs_list(&with_deprecated).unwrap();
        // The number of rows that upstream gives.
        assert_eq!(all.len(), 15565);
        assert!(all.iter().any(|crs| crs.id.authority() == "IGNF"));
        let ocentric = find(&all, "IAU_2015", "19902");
        assert_eq!(ocentric.kind, ObjectType::GeodeticCrs);
        // A deprecated CRS without an area of use.
        let soudan = find(&all, "EPSG", "4296");
        assert!(soudan.is_deprecated);
        assert_eq!(soudan.bounds, None);

        let list = catalog
            .search("EPSG")
            .crs_list(&CrsFilter::default())
            .unwrap();
        assert!(list.iter().all(|crs| {
            crs.id.authority() == "EPSG" && crs.body == "Earth" && !crs.is_deprecated
        }));
        let codes: Vec<i64> = list
            .iter()
            .map(|crs| crs.id.code().parse().unwrap())
            .collect();
        assert!(codes.is_sorted());
        let wgs84 = find(&list, "EPSG", "4326");
        assert_eq!(wgs84.name, "WGS 84");
        assert_eq!(wgs84.kind, ObjectType::Geographic2dCrs);
        assert_eq!(wgs84.bounds, Some([-180.0, -90.0, 180.0, 90.0]));
        assert!(wgs84.area.starts_with("World"));
        assert_eq!(wgs84.method, None);
        for (code, name, kind) in [
            ("4978", "WGS 84", ObjectType::GeocentricCrs),
            ("4979", "WGS 84", ObjectType::Geographic3dCrs),
            ("32631", "WGS 84 / UTM zone 31N", ObjectType::ProjectedCrs),
            ("3855", "EGM2008 height", ObjectType::VerticalCrs),
            (
                "6871",
                "WGS 84 / Pseudo-Mercator +  EGM2008 geoid height",
                ObjectType::CompoundCrs,
            ),
            ("5800", "Astra Minas Grid", ObjectType::EngineeringCrs),
        ] {
            let crs = find(&all, "EPSG", code);
            assert_eq!((crs.name.as_str(), crs.kind), (name, kind), "{code}");
        }
        let utm = find(&list, "EPSG", "32631");
        assert_eq!(utm.method.as_deref(), Some("Transverse Mercator"));
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_crs_info_list_from_database
#[test]
fn filters_of_the_crs_list() {
    use ObjectType as T;
    for catalog in catalogs() {
        let kinds = |authority: &str, kinds: &[T]| {
            let filter = CrsFilter {
                kinds,
                ..CrsFilter::default()
            };
            let mut found: Vec<T> = Vec::new();
            for crs in catalog.search(authority).crs_list(&filter).unwrap() {
                if !found.contains(&crs.kind) {
                    found.push(crs.kind);
                }
            }
            found.sort_by_key(|kind| *kind as u8);
            found
        };
        assert_eq!(
            kinds("", &[T::GeodeticCrs]),
            [
                T::GeodeticCrs,
                T::GeocentricCrs,
                T::Geographic2dCrs,
                T::Geographic3dCrs
            ]
        );
        let geographic = [T::Geographic2dCrs, T::Geographic3dCrs];
        assert_eq!(kinds("EPSG", &[T::GeographicCrs]), geographic);
        let exact = [T::Geographic2dCrs, T::ProjectedCrs];
        assert_eq!(kinds("EPSG", &exact), exact);
        assert_eq!(kinds("EPSG", &[T::Crs]), kinds("EPSG", &[]));

        let [west, south, east, north] = [2.0, 49.0, 2.1, 49.1];
        let mut counts = Vec::new();
        for relation in [AreaRelation::Contains, AreaRelation::Intersects] {
            let filter = CrsFilter {
                kinds: &[T::ProjectedCrs],
                area: Some(AreaFilter {
                    bounds: [west, south, east, north],
                    relation,
                }),
                ..CrsFilter::default()
            };
            let list = catalog.search("EPSG").crs_list(&filter).unwrap();
            counts.push(list.len());
            for crs in &list {
                let found = crs.bounds.unwrap();
                if found[0] < found[2] {
                    assert!(found[0] <= west && found[2] >= east, "{crs:?}");
                }
                let (low, high) = match relation {
                    AreaRelation::Contains => (south, north),
                    AreaRelation::Intersects => (north, south),
                };
                assert!(found[1] <= low && found[3] >= high, "{crs:?}");
            }
        }
        assert!(1 < counts[0] && counts[0] <= counts[1]);

        let of_body = |body| {
            let filter = CrsFilter {
                body: Some(body),
                ..CrsFilter::default()
            };
            catalog.search("").crs_list(&filter).unwrap()
        };
        assert!(of_body("non existing").is_empty());
        assert!(!of_body("Earth").is_empty());
        assert!(of_body("Moon").iter().all(|crs| crs.body == "Moon"));
    }
}

// Upstream: test_factory.cpp factory.getOfficialNameFromAlias
#[test]
fn official_name_of_an_alias() {
    for catalog in catalogs() {
        let search = catalog.search("");
        for (table, source) in [(None, None), (Some(TableId::GeodeticCrs), Some("ESRI"))] {
            let found = search.official_name("GCS_WGS_1984", table, source);
            let found = found.unwrap().unwrap();
            assert_eq!(found.name, "WGS 84");
            assert_eq!(found.table, TableId::GeodeticCrs);
            assert_eq!(found.id, epsg("4326"));
        }
        let nothing = search.official_name("no match", None, None).unwrap();
        assert_eq!(nothing, None);
        let datums = Some(TableId::GeodeticDatum);
        let alias = "System_Jednotne_Trigonometricke_Site_Katastralni_Ferro";
        let found = search
            .official_name_of_similar(alias, datums, None)
            .unwrap();
        assert_eq!(
            found.unwrap().name,
            "System of the Unified Trigonometrical Cadastral Network (Ferro)"
        );
    }
}

// Upstream: test_factory.cpp factory.createObjectsFromName
// Upstream: test_c_api.cpp CApi.proj_create_from_name
#[test]
fn objects_by_name() {
    use ObjectType as T;
    for catalog in catalogs() {
        let search = |authority, name: &str, query: NameQuery<'_>| {
            catalog
                .search(authority)
                .objects_by_name(name, &query)
                .unwrap()
        };
        let of = |types| NameQuery { types, ..EXACT };
        let codes = |found: &[NameMatch]| -> Vec<String> {
            found
                .iter()
                .map(|found| found.id.code().to_owned())
                .collect()
        };
        assert!(search("", "", EXACT).is_empty());
        // An ellipsoid, an ensemble, and three CRSs.
        let found = search("", "WGS 84", EXACT);
        assert_eq!(codes(&found), ["4326", "4978", "4979", "7030", "6326"]);
        assert!(search("xx", "WGS 84", EXACT).is_empty());
        let ten = NameQuery {
            approximate: true,
            limit: Some(10),
            ..EXACT
        };
        assert_eq!(search("", "WGS 84", ten).len(), 10);
        let types = &[T::GeodeticCrs, T::ProjectedCrs];
        assert_eq!(search("", "WGS 84", NameQuery { types, ..ten }).len(), 10);
        assert_eq!(search("", "WGS 84", of(&[T::Crs])).len(), 3);
        let found = search("", "WGS 84", of(&[T::GeocentricCrs]));
        assert_eq!(codes(&found), ["4978"]);

        let approximate = NameQuery {
            types: &[T::Geographic2dCrs],
            approximate: true,
            ..EXACT
        };
        let found = search("EPSG", "WGS84", approximate);
        assert_eq!(found.len(), 10);
        assert_eq!(found[0].id, epsg("4326"));

        // Another case is still an exact match.
        let found = search("", "WGS 84 / utm zone 31n", EXACT);
        assert_eq!(codes(&found), ["32631"]);
        // Other CRSs have this name as an alias.
        let found = search("", "ETRS89 / UTM zone 32N", EXACT);
        assert_eq!(codes(&found), ["25832"]);

        let two = NameQuery {
            limit: Some(2),
            ..EXACT
        };
        for (name, table) in [
            ("Paris", TableId::PrimeMeridian),
            ("Clarke 1880 (IGN)", TableId::Ellipsoid),
            ("Hungarian Datum 1909", TableId::GeodeticDatum),
            ("EGM2008 geoid", TableId::VerticalDatum),
            ("Christmas Island Datum 1985", TableId::EngineeringDatum),
            (
                "Unknown datum based upon the Airy 1830 ellipsoid",
                TableId::GeodeticCrs,
            ),
            (
                "Anguilla 1957 / British West Indies Grid",
                TableId::ProjectedCrs,
            ),
            ("EGM2008 height", TableId::VerticalCrs),
            (
                "KKJ / Finland Uniform Coordinate System + N60 height",
                TableId::CompoundCrs,
            ),
            ("Christmas Island Grid 1985", TableId::EngineeringCrs),
            ("Belgian Lambert 2008", TableId::ConversionTable),
            ("MGI to ETRS89 (4)", TableId::HelmertTransformationTable),
            ("Guam 1963 to NAD83(HARN) (1)", TableId::GridTransformation),
            (
                "Monte Mario (Rome) to Monte Mario (1)",
                TableId::OtherTransformation,
            ),
            ("MGI (Ferro) to WGS 84 (2)", TableId::ConcatenatedOperation),
            (
                "NAD27(CGQ77) / SCoPQ zone 2 (deprecated)",
                TableId::ProjectedCrs,
            ),
            ("NAD27(CGQ77) / SCoPQ zone 2", TableId::ProjectedCrs),
        ] {
            let found = search("EPSG", name, two);
            assert_eq!(found.len(), 1, "{name}");
            assert_eq!(found[0].table, table, "{name}");
        }
        let types = &[T::DynamicGeodeticDatum];
        let name = "International Terrestrial Reference Frame 2008";
        assert_eq!(search("EPSG", name, NameQuery { types, ..two }).len(), 1);

        for types in [&[T::DatumEnsemble][..], &[]] {
            let found = search("", "World Geodetic System 1984 ensemble", of(types));
            assert_eq!(codes(&found), ["6326"]);
            assert!(found[0].is_ensemble);
        }

        let one = NameQuery {
            limit: Some(1),
            ..EXACT
        };
        for types in [&[T::Datum, T::Crs, T::CoordinateOperation][..], &[]] {
            let query = NameQuery { types, ..one };
            assert!(search("", "i_dont_exist", query).is_empty());
        }
        let types = &[T::Geographic2dCrs];
        let found = search("EPSG", "ETRS89", NameQuery { types, ..one });
        assert_eq!(codes(&found), ["4258"]);
    }
}
