//! Rules of the lists and the name search that upstream has no unit test for.
//!
//! The expected results for the made-up rows are the answers that upstream
//! gives for the same rows.

#![allow(clippy::unwrap_used)]

mod proj_db;

use projrs_core::catalog::AuthorityCode;
use projrs_core::object::AliasSource;
use projrs_db::DatabaseError;
use projrs_db::object_builder::ObjectCatalog;
use projrs_db::row::TableId;
use projrs_db::search::{
    AliasOrigin, AreaFilter, AreaRelation, CrsFilter, NameQuery, NameTable, ObjectType, pseudo_area,
};

use proj_db::{Rows, catalogs, changed};

const DATUMS: NameTable = NameTable::Table(TableId::GeodeticDatum);
const CRS_2D: NameTable = NameTable::Table(TableId::GeodeticCrs);
const CRS_3D: NameTable = NameTable::Geographic3dCrs;

/// Datums with names and aliases that need special rules.
fn made_up() -> [ObjectCatalog<Rows>; 2] {
    changed(
        "INSERT INTO geodetic_datum VALUES
            ('TEST',10000,'Twin Datum',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,0),
            ('TEST',9,'Twin Datum',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,0),
            ('TEST','OLD','Twin Datum',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,1),
            ('TEST','DYN','Moving Datum',NULL,'EPSG',7030,'EPSG',8901,NULL,2000.0,NULL,NULL,NULL,0),
            ('TEST','FIX','moving datum',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,0),
            ('TEST','ONCE','Gone Datum',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,1),
            ('TEST','LONG','Twin Datum Zone',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,0),
            ('TEST','G','D_Made_Up',NULL,'EPSG',7030,'EPSG',8901,NULL,NULL,NULL,NULL,NULL,0);
         INSERT INTO vertical_datum VALUES
            ('TEST','V','D_Made_Up',NULL,NULL,NULL,NULL,NULL,NULL,0),
            ('TEST','MV','Moving Datum',NULL,NULL,NULL,NULL,NULL,NULL,0);
         INSERT INTO engineering_datum VALUES('TEST','E','D_Made_Up',NULL,NULL,NULL,0);
         INSERT INTO alias_name VALUES
            ('geodetic_datum','TEST',9,'Other Name','EPSG'),
            ('geodetic_datum','TEST',9,'Other Name','ESRI'),
            ('geodetic_datum','TEST','FIX','Other Name','PROJ'),
            ('geodetic_datum','TEST','FIX','Before','EPSG_OLD'),
            ('geodetic_datum','TEST','ONCE','Pair [A-1]','ESRI'),
            ('geodetic_datum','TEST','ONCE','Pair A_1','ESRI'),
            ('geodetic_crs','EPSG',4979,'Solid','PROJ');
         INSERT INTO deprecation VALUES
            ('geodetic_datum','TEST','OLD','TEST',9,'EPSG'),
            ('geodetic_datum','TEST','ONCE','TEST',9,'EPSG'),
            ('geodetic_datum','TEST','ONCE','TEST','FIX','PROJ');
         INSERT INTO extent VALUES
            ('TEST','A','Réunion','a',1,2,1,2,0),
            ('TEST','B','Reunion','b',1,2,1,2,0),
            ('TEST','C','REUNION','c',1,2,1,2,1);
         INSERT INTO celestial_body VALUES
            ('TEST',1,'Rock',1000.0),('TEST',2,'Stone',1000.001),
            ('TEST',3,'Twin',333.0),('TEST',4,'Twin',333.001);",
    )
}

/// The codes of the objects with a name.
fn codes(
    catalog: &ObjectCatalog<Rows>,
    authority: &str,
    name: &str,
    query: NameQuery<'_>,
) -> Vec<String> {
    let found = catalog.search(authority).objects_by_name(name, &query);
    let found = found.unwrap().into_iter();
    found.map(|found| found.id.code().to_owned()).collect()
}

#[test]
fn name_search_with_made_up_rows() {
    const ALL: NameQuery<'_> = NameQuery {
        types: &[],
        approximate: false,
        limit: None,
        use_aliases: true,
    };
    let of = |types| NameQuery { types, ..ALL };
    let limit = |limit| NameQuery {
        limit: Some(limit),
        ..ALL
    };
    for catalog in made_up() {
        let codes = |name: &str, query| codes(&catalog, "TEST", name, query);
        // Codes are in the order of their text, and the limit of 1 keeps the
        // first in the order of numbers.
        assert_eq!(codes("Twin Datum", ALL), ["10000", "9"]);
        assert_eq!(codes("Twin Datum", limit(1)), ["9"]);
        assert_eq!(codes("Twin Datum (deprecated)", ALL), ["OLD"]);
        assert_eq!(codes("Gone Datum", ALL), ["ONCE"]);

        // Three datums of different classes: case matters for none of them.
        assert_eq!(codes("Moving Datum", ALL), ["DYN", "FIX", "MV"]);

        // The alias has two sources, but counts once for the limit.
        assert_eq!(codes("Other Name", limit(2)), ["9", "FIX"]);
        assert!(codes("other_name", ALL).is_empty());
        assert!(codes("Before", ALL).is_empty());
        let no_aliases = NameQuery {
            use_aliases: false,
            ..ALL
        };
        assert!(codes("Other Name", no_aliases).is_empty());

        let name = "D_Made_Up";
        assert_eq!(codes(name, ALL), ["E", "G"]);
        assert_eq!(codes(name, of(&[ObjectType::Datum])), ["G"]);
        assert_eq!(codes(name, of(&[ObjectType::VerticalDatum])), ["V"]);
        assert_eq!(codes(name, of(&[ObjectType::EngineeringDatum])), ["E"]);
    }
}

#[test]
fn approximate_search_for_geodetic_datums() {
    for catalog in made_up() {
        let query = NameQuery {
            types: &[ObjectType::GeodeticDatum],
            approximate: true,
            ..NameQuery::default()
        };
        let with_limit = NameQuery {
            limit: Some(1),
            ..query
        };
        let all = |name: &str, query| codes(&catalog, "", name, query);
        // A name without `Zone` is the same name in this search.
        let twins = ["10000", "9", "LONG"];
        assert_eq!(all("Twin Datum", query), twins);
        assert_eq!(all("twin_datum", query), twins);
        assert_eq!(all("Twin Datum", with_limit), ["9"]);
        assert_eq!(all("Moving Datum", query), ["DYN", "FIX"]);
        assert_eq!(all("Other Name", query), ["9", "FIX"]);
        assert_eq!(all("Gone Datum", query), ["ONCE"]);
        // Parts of names count only if no datum has the whole name.
        assert_eq!(all("Twin Dat", query), twins);
        assert_eq!(all("D_Made_Up", query), ["G"]);
        assert!(all("Before", query).is_empty());
        // Only deprecated datums, also after a search for all datums.
        assert_eq!(all("Twin Datum (deprecated)", query), ["OLD"]);
    }
}

#[test]
fn types_of_found_objects() {
    use ObjectType as T;
    for catalog in catalogs() {
        let search = |name: &str, types: &[T]| {
            let query = NameQuery {
                types,
                ..NameQuery::default()
            };
            catalog
                .search("EPSG")
                .objects_by_name(name, &query)
                .unwrap()
        };
        let name = "MGI (Ferro) to WGS 84 (2)";
        assert!(search(name, &[T::Transformation]).is_empty());
        assert_eq!(search(name, &[T::ConcatenatedOperation]).len(), 1);

        // As a datum, an ensemble has its older name.
        let (old, new) = (
            "World Geodetic System 1984",
            "World Geodetic System 1984 ensemble",
        );
        for searched in [old, new] {
            for (types, name) in [
                (&[][..], new),
                (&[T::Datum], old),
                (&[T::GeodeticDatum], old),
                (&[T::DatumEnsemble], new),
                (&[T::Datum, T::DatumEnsemble], new),
            ] {
                let found = search(searched, types);
                assert_eq!(found.len(), 1, "{searched} {types:?}");
                assert_eq!(found[0].name, name, "{searched} {types:?}");
                assert_eq!(found[0].matched_name, searched);
                assert_eq!(found[0].is_ensemble, name == new);
            }
        }
        // An object that belongs to two of the types is found once.
        let types = [T::GeodeticCrs, T::Geographic2dCrs];
        assert_eq!(search("NAD83", &types).len(), 1);
        // "NAD83" is also an alias, but an exact name comes first.
        assert_eq!(search("NAD83", &[T::Crs])[0].id.code(), "4269");
    }
}

#[test]
fn aliases() {
    let esri = Some(AliasOrigin::From("ESRI"));
    for catalog in made_up() {
        let search = catalog.search("");
        let of_name = |table, name: &str, origin| {
            let aliases = search.aliases_of_name(table, name, origin);
            aliases.unwrap()
        };
        // The current name of a pair with and without brackets.
        assert_eq!(of_name(DATUMS, "Gone Datum", esri), ["Pair [A-1]"]);
        let pair = ["Pair [A-1]", "Pair A_1"];
        assert_eq!(of_name(DATUMS, "Gone Datum", None), pair);
        let id = AuthorityCode::new("TEST", "ONCE");
        assert_eq!(search.aliases(DATUMS, &id, esri).unwrap(), ["Pair [A-1]"]);
        // Two datums have this alias.
        assert!(of_name(DATUMS, "Other Name", None).is_empty());

        // Names are only for 2D CRSs, unless 3D is asked for.
        assert_eq!(of_name(CRS_2D, "WGS 84", esri), ["GCS_WGS_1984"]);
        assert_eq!(of_name(CRS_3D, "WGS 84", esri), ["WGS_1984_3D"]);
        assert_eq!(of_name(CRS_2D, "Solid", esri), ["WGS_1984_3D"]);
        let old = "DGN-95".to_owned();
        assert!(of_name(CRS_2D, "WGS 84", None).contains(&old));
        let current = of_name(CRS_2D, "WGS 84", Some(AliasOrigin::NotOldEpsg));
        assert_eq!(current, ["GCS_WGS_1984", "WGS84"]);

        let alias = |table, name: &str| search.alias_of_name(table, name, "ESRI").unwrap();
        assert_eq!(alias(DATUMS, "Twin Datum").as_deref(), Some("Other Name"));
        assert_eq!(alias(DATUMS, "Gone Datum").as_deref(), Some("Pair [A-1]"));
        assert_eq!(alias(DATUMS, "Other Name"), None);
        assert_eq!(alias(CRS_3D, "Solid").as_deref(), Some("WGS_1984_3D"));
        // A special case of only one of the two functions.
        assert_eq!(alias(CRS_3D, "NAD83"), None);
        let harn = ["GCS_North_American_1983_HARN"];
        assert_eq!(of_name(CRS_3D, "NAD83", esri), harn);
        assert_eq!(catalog.datum_aliases_by_name("Gone Datum"), pair);
    }
}

#[test]
fn official_names() {
    for catalog in made_up() {
        let search = catalog.search("");
        let code = |alias: &str, source| {
            let found = search.official_name(alias, None, source).unwrap();
            found.map(|found| found.id.code().to_owned())
        };
        assert_eq!(code("Other Name", None).as_deref(), Some("9"));
        assert_eq!(code("Other Name", Some("PROJ")).as_deref(), Some("FIX"));
        assert_eq!(code("Before", None).as_deref(), Some("FIX"));
        assert_eq!(code("Before", Some("EPSG")), None);
        assert_eq!(code("Pair A_1", None).as_deref(), Some("ONCE"));
        assert_eq!(code("other name", None), None);
        let found = search.official_name_of_similar("other_name", None, None);
        assert_eq!(found.unwrap().unwrap().id.code(), "9");

        let known = |name| search.is_known_name(TableId::GeodeticDatum, name).unwrap();
        assert!(known("Twin Datum"));
        assert!(!known("twin datum"));
        let id = AuthorityCode::new("TEST", "ONCE");
        let name = search.name(DATUMS, &id).unwrap();
        assert_eq!(name.as_deref(), Some("Gone Datum"));
        assert_eq!(search.name(CRS_2D, &id).unwrap(), None);
    }
}

#[test]
fn an_alias_needs_its_table() {
    for catalog in changed(
        "INSERT INTO alias_name VALUES
            ('no_table','TEST',1,'Nowhere','PROJ'),('ellipsoid','TEST',1,'Lost','PROJ');",
    ) {
        let search = catalog.search("");
        let error = search.official_name("Nowhere", None, None).unwrap_err();
        assert_eq!(error.to_string(), "there is no table `no_table`");
        assert_eq!(search.official_name("Lost", None, None).unwrap(), None);
    }
}

#[test]
fn replacements() {
    for catalog in made_up() {
        let codes = |code| {
            let id = AuthorityCode::new("TEST", code);
            let found = catalog
                .search("")
                .non_deprecated(TableId::GeodeticDatum, &id)
                .unwrap();
            let codes = found.iter().map(|id| id.code().to_owned());
            codes.collect::<Vec<_>>()
        };
        assert_eq!(codes("OLD"), ["9"]);
        assert_eq!(codes("ONCE"), ["FIX"]);
        assert!(codes("9").is_empty());
    }
}

#[test]
fn allowed_authorities() {
    for catalog in changed(
        "INSERT INTO authority_to_authority_preference VALUES
            ('FROM','any','A,B'),('any','TO','C'),('FROM','TO','D'),('any','any','E');",
    ) {
        let allowed = |from, to| catalog.search("").allowed_authorities(from, to).unwrap();
        assert_eq!(allowed("EPSG", "EPSG"), ["PROJ", "EPSG", "NKG"]);
        assert_eq!(allowed("FROM", "TO"), ["D"]);
        assert_eq!(allowed("FROM", "X"), ["A", "B"]);
        assert_eq!(allowed("X", "TO"), ["C"]);
        assert_eq!(allowed("X", "X"), ["E"]);
    }
    for catalog in catalogs() {
        let nothing = catalog.search("").allowed_authorities("X", "X");
        assert!(nothing.unwrap().is_empty());
    }
}

#[test]
fn wildcards_in_names_of_areas() {
    for catalog in made_up() {
        let areas = |name, approximate| {
            let found = catalog.search("TEST").areas_by_name(name, approximate);
            let found = found.unwrap().into_iter();
            found.map(|id| id.code().to_owned()).collect::<Vec<_>>()
        };
        // `_` is one character, not one byte, and only ASCII ignores case.
        assert_eq!(areas("R_union", false), ["A", "B"]);
        assert_eq!(areas("r%N", false), ["A", "B"]);
        assert_eq!(areas("%u%i%", false), ["A", "B"]);
        assert_eq!(areas("REUNION", false), ["B"]);
        assert_eq!(areas("union", true), ["A", "B"]);
        for nothing in ["union", "R_unio", "Reunion_", "%x%", ""] {
            assert!(areas(nothing, false).is_empty(), "{nothing}");
        }
    }
}

#[test]
fn bodies_with_almost_the_same_radius() {
    for catalog in made_up() {
        let body = |radius, tolerance| catalog.search("").body_by_radius(radius, tolerance);
        assert_eq!(body(1000.0, 1e-7).unwrap(), "Rock");
        assert_eq!(body(333.0, 1e-5).unwrap(), "Twin");
        // Even an exact match is not enough.
        let error = body(1000.0, 1e-5).unwrap_err();
        assert!(matches!(error, DatabaseError::SeveralMatches));
    }
}

#[test]
fn crs_list_of_all_versions() {
    for catalog in changed(
        "INSERT INTO versioned_auth_name_mapping VALUES
            ('TEST_B','TEST','b',1),('TEST_A','TEST','a',2);
         INSERT INTO geodetic_crs VALUES
            ('TEST_A',1,'newer','','geographic 2D','EPSG',6422,'EPSG',6326,NULL,0),
            ('TEST_B','X','text','','geographic 2D','EPSG',6422,'EPSG',6326,NULL,0),
            ('TEST_B',10,'ten','','geographic 2D','EPSG',6422,'EPSG',6326,NULL,0),
            ('TEST_B',9,'nine','','geographic 2D',NULL,NULL,NULL,NULL,'text',0);",
    ) {
        let list = catalog.search("TEST").crs_list(&CrsFilter::default());
        let list = list.unwrap();
        let names: Vec<_> = list.iter().map(|crs| crs.name.as_str()).collect();
        // Numbers come before text, and a lower priority before a higher one.
        assert_eq!(names, ["nine", "ten", "text", "newer"]);
        // Without a datum, the body is not known.
        assert_eq!(list[0].body, "");
        assert_eq!(list[1].body, "Earth");
        let iau = catalog.search("IAU").crs_list(&CrsFilter::default());
        assert!(iau.unwrap().len() > 2000);
    }
}

#[test]
fn areas_of_use_in_the_crs_list() {
    let sql = "INSERT INTO extent VALUES
            ('TEST','BOX','b','box',10,20,30,40,0),
            ('TEST','FAR','f','far',10,20,170,-170,0),
            ('TEST','NO','n','no box',NULL,NULL,NULL,NULL,0);
         INSERT INTO geodetic_crs VALUES
            ('TEST',1,'two areas','','geographic 2D','EPSG',6422,'EPSG',6326,NULL,0),
            ('TEST',2,'no box','','geographic 2D','EPSG',6422,'EPSG',6326,NULL,0),
            ('TEST',3,'no area','','geographic 2D','EPSG',6422,'EPSG',6326,NULL,0);
         INSERT INTO usage VALUES
            ('TEST',1,'geodetic_crs','TEST',1,'TEST','BOX','EPSG',1024),
            ('TEST',2,'geodetic_crs','TEST',1,'TEST','FAR','EPSG',1024),
            ('TEST',3,'geodetic_crs','TEST',2,'TEST','NO','EPSG',1024);";
    for catalog in changed(sql) {
        let areas = |area| {
            let filter = CrsFilter {
                area,
                ..CrsFilter::default()
            };
            let list = catalog.search("TEST").crs_list(&filter).unwrap();
            list.into_iter().map(|crs| crs.area).collect::<Vec<_>>()
        };
        assert_eq!(areas(None), ["box", "far", "no box", ""]);
        let with = |relation, bounds| areas(Some(AreaFilter { bounds, relation }));
        use AreaRelation::{Contains, Intersects};
        assert_eq!(with(Contains, [31.0, 11.0, 39.0, 19.0]), ["box"]);
        assert!(with(Contains, [31.0, 11.0, 41.0, 19.0]).is_empty());
        assert_eq!(with(Intersects, [31.0, 11.0, 41.0, 19.0]), ["box"]);
        // Two plain areas may only touch, but not one across 180 degrees.
        assert_eq!(with(Intersects, [40.0, 20.0, 50.0, 25.0]), ["box"]);
        assert!(with(Intersects, [160.0, 10.0, 170.0, 20.0]).is_empty());
        assert_eq!(with(Intersects, [160.0, 10.0, 171.0, 20.0]), ["far"]);
        assert_eq!(with(Contains, [175.0, 11.0, -175.0, 12.0]), ["far"]);
        assert_eq!(with(Intersects, [175.0, 11.0, 35.0, 12.0]), ["box", "far"]);

        let filter = CrsFilter {
            area: Some(AreaFilter {
                bounds: [0.0, 10.0, 1.0, 5.0],
                relation: Contains,
            }),
            ..CrsFilter::default()
        };
        let error = catalog.search("TEST").crs_list(&filter).unwrap_err();
        assert!(matches!(error, DatabaseError::InvalidArea { .. }));
    }
}

#[test]
fn descriptions_of_objects_with_the_same_code() {
    for catalog in changed(
        "INSERT INTO ellipsoid VALUES
            ('TEST',1,'an ellipsoid',NULL,'PROJ','EARTH',6378137,'EPSG',9001,300,NULL,0);
         INSERT INTO prime_meridian VALUES('TEST',1,'a meridian',0,'EPSG',9102,0);",
    ) {
        let text = |authority, code| catalog.search(authority).description(code).unwrap();
        assert_eq!(text("TEST", "1").as_deref(), Some("an ellipsoid"));
        assert_eq!(text("", "4326"), None);
        assert_eq!(text("PROJ", "EARTH").as_deref(), Some("Earth"));
    }
}

#[test]
fn size_of_an_area() {
    let world = pseudo_area(-90.0, -180.0, 90.0, 180.0);
    assert!((world - 720.0).abs() < 1e-12);
    // The same width on both sides of 180 degrees.
    let far = pseudo_area(-60.0, 165.0, -34.0, -178.0);
    assert_eq!(far, pseudo_area(-60.0, 0.0, -34.0, 17.0));
    assert!(far > 0.0);
}
