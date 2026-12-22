//! Looking at and writing objects, from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(clippy::unwrap_used, clippy::panic)]

mod c_api;

use c_api::*;
use projrs_core::coordinate_system::CoordinateSystemKind;
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::datum::{Datum, EllipsoidDefinition};
use projrs_core::object::Criterion;
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::writer::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::projjson::{ProjJsonExport, ProjJsonOptions, ProjJsonReader};
use projrs_core::unit::UnitOfMeasure;
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

fn proj4() -> ProjStringOptions {
    ProjStringOptions::new().with_convention(ProjConvention::Proj4)
}

fn read_proj(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

fn wkt1_gdal() -> WktOptions {
    WktOptions::new(WktVersion::Wkt1Gdal)
}

// Upstream: test_c_api.cpp CApi.proj_as_wkt_incompatible_WKT1
#[test]
fn a_bound_crs_with_an_unknown_method_has_no_wkt1() {
    let crs = reread(&bound_crs());
    assert!(crs.to_wkt(&wkt1_gdal()).is_err());
}

// Upstream: test_c_api.cpp CApi.proj_as_proj_string
#[test]
fn wgs84_as_proj_strings() {
    let crs = reread(&GeodeticCrs::epsg_4326());
    let expected = "+proj=longlat +datum=WGS84 +no_defs +type=crs";
    assert_eq!(
        crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
        expected
    );
    assert_eq!(crs.to_proj_string(&proj4()).unwrap(), expected);
}

// Upstream: test_c_api.cpp CApi.proj_as_proj_string_incompatible_WKT1
#[test]
fn a_bound_crs_with_an_unknown_method_has_no_proj_string() {
    let crs = reread(&bound_crs());
    assert!(crs.to_proj_string(&ProjStringOptions::new()).is_err());
}

// Upstream: test_c_api.cpp CApi.proj_as_proj_string_approx_tmerc_option_yes
#[test]
fn approximate_transverse_mercator_is_an_option() {
    let crs = read_proj("+proj=tmerc +type=crs");
    assert_eq!(
        crs.to_proj_string(&proj4().with_approx_tmerc(true))
            .unwrap(),
        "+proj=tmerc +approx +lat_0=0 +lon_0=0 +k=1 +x_0=0 +y_0=0 +datum=WGS84 \
         +units=m +no_defs +type=crs"
    );
}

// Upstream: test_c_api.cpp CApi.proj_get_name
// Upstream: test_c_api.cpp CApi.proj_get_id_auth_name
// Upstream: test_c_api.cpp CApi.proj_get_id_code
#[test]
fn names_and_identifiers_are_read() {
    let crs = reread(&GeodeticCrs::epsg_4326());
    assert_eq!(crs.properties().name(), "WGS 84");
    let ids = crs.properties().identifiers();
    assert_eq!(ids[0].code_space(), Some("EPSG"));
    assert_eq!(ids[0].code(), "4326");
    assert!(ids.get(1).is_none());
}

/// The name that upstream's `proj_get_type` gives.
fn type_of(object: &WktObject) -> &'static str {
    match object {
        WktObject::Crs(crs) => match crs {
            Crs::Geodetic(crs) if crs.is_geocentric() => "geocentric CRS",
            Crs::Geodetic(crs) if crs.coordinate_system().axes().len() == 2 => "geographic 2D CRS",
            Crs::Geodetic(_) => "geographic 3D CRS",
            Crs::Projected(_) => "projected CRS",
            Crs::DerivedProjected(_) => "derived projected CRS",
            Crs::Vertical(_) => "vertical CRS",
            Crs::Bound(_) => "bound CRS",
            _ => "other CRS",
        },
        WktObject::Datum(datum) => match datum {
            Datum::Geodetic(datum) if datum.is_dynamic() => "dynamic geodetic reference frame",
            Datum::Geodetic(_) => "geodetic reference frame",
            Datum::Vertical(datum) if datum.is_dynamic() => "dynamic vertical reference frame",
            Datum::Vertical(_) => "vertical reference frame",
            Datum::Temporal(_) => "temporal datum",
            Datum::Engineering(_) => "engineering datum",
            Datum::Parametric(_) => "parametric datum",
        },
        WktObject::Ellipsoid(_) => "ellipsoid",
        WktObject::Conversion(_) => "conversion",
        WktObject::Transformation(_) => "transformation",
        _ => "unknown",
    }
}

// Upstream: test_c_api.cpp CApi.proj_get_type
#[test]
fn each_object_has_its_type() {
    let geographic = GeodeticCrs::epsg_4326();
    let projected = projected_crs();
    let bound = bound_crs();
    let cases = [
        (wkt(&geographic), "geographic 2D CRS"),
        (wkt(&GeodeticCrs::epsg_4979()), "geographic 3D CRS"),
        (wkt(&GeodeticCrs::epsg_4978()), "geocentric CRS"),
        (
            wkt(geographic
                .datum()
                .as_datum()
                .map_or_else(|| panic!("no datum"), std::convert::AsRef::as_ref)),
            "geodetic reference frame",
        ),
        (wkt(geographic.ellipsoid()), "ellipsoid"),
        (wkt(&projected), "projected CRS"),
        (wkt_2019(&derived_projected_crs()), "derived projected CRS"),
        (wkt(&vertical_crs()), "vertical CRS"),
        (
            "TDATUM[\"Gregorian calendar\",\n     CALENDAR[\"proleptic Gregorian\"],\n     \
             TIMEORIGIN[0000-01-01]]"
                .to_owned(),
            "temporal datum",
        ),
        (
            "ENGINEERINGDATUM[\"Engineering datum\"]".to_owned(),
            "engineering datum",
        ),
        (
            "PDATUM[\"Mean Sea Level\",ANCHOR[\"1013.25 hPa at 15°C\"]]".to_owned(),
            "parametric datum",
        ),
        (
            wkt(vertical_crs()
                .datum()
                .as_datum()
                .map_or_else(|| panic!("no datum"), std::convert::AsRef::as_ref)),
            "vertical reference frame",
        ),
        (wkt(projected.conversion().as_ref()), "conversion"),
        (wkt(&bound), "bound CRS"),
        (wkt(bound.transformation().as_ref()), "transformation"),
        ("AUTHORITY[\"EPSG\", 4326]".to_owned(), "unknown"),
    ];
    // As `proj_create_from_wkt`, which is not strict: a lone identifier is not
    // in the grammar.
    let reader = WktReader::new().with_strict(false);
    for (text, expected) in cases {
        let object = reader.read(&text).unwrap().value;
        assert_eq!(type_of(&object), expected, "{text}");
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs
#[test]
fn parts_of_a_projected_crs() {
    let text = projected_crs().to_wkt(&wkt1_gdal()).unwrap();
    let crs = read_crs(&text);
    let geodetic = crs.geodetic_crs().unwrap();
    assert_eq!(geodetic.properties().name(), "WGS 84");
    let datum = geodetic.datum().as_datum().unwrap();
    assert_eq!(datum.properties().name(), "World Geodetic System 1984");
    let ellipsoid = geodetic.ellipsoid();
    assert_eq!(ellipsoid.properties().name(), "WGS 84");
    assert_eq!(datum.ellipsoid(), ellipsoid);
    assert_eq!(ellipsoid.semi_major_axis().si_value(), 6378137.0);
    let minor = ellipsoid.computed_semi_minor_axis().si_value();
    assert!((minor - 6356752.31424518).abs() <= 1e-9);
    assert!(ellipsoid.semi_minor_axis().is_none());
    assert_eq!(ellipsoid.computed_inverse_flattening(), 298.257223563);
    assert_eq!(ellipsoid.properties().identifiers()[0].code(), "7030");
}

// Upstream: test_c_api.cpp CApi.proj_get_prime_meridian
#[test]
fn the_prime_meridian_of_a_crs() {
    let crs = read_crs(&projected_crs().to_wkt(&wkt1_gdal()).unwrap());
    let geodetic = crs.geodetic_crs().unwrap();
    let meridian = geodetic.prime_meridian();
    assert_eq!(meridian.properties().name(), "Greenwich");
    let longitude = meridian.longitude();
    assert_eq!(longitude.value(), 0.0);
    let factor = UnitOfMeasure::DEGREE.conversion_to_si();
    assert!((longitude.unit().conversion_to_si() - factor).abs() <= 1e-10);
    assert_eq!(longitude.unit().name(), "degree");
    let datum = geodetic.datum().as_datum().unwrap();
    assert_eq!(datum.prime_meridian(), meridian);
}

// Upstream: test_c_api.cpp CApi.proj_crs_compound
#[test]
fn parts_of_a_compound_crs() {
    let Crs::Compound(crs) = reread(&compound_crs()) else {
        panic!("not compound");
    };
    let [horizontal, vertical] = crs.components() else {
        panic!("not 2 components");
    };
    assert!(matches!(**horizontal, Crs::Projected(_)));
    assert!(matches!(**vertical, Crs::Vertical(_)));
}

// Upstream: test_c_api.cpp CApi.proj_get_source_target_crs_bound_crs
// Upstream: test_c_api.cpp CApi.transformation_from_boundCRS
#[test]
fn parts_of_a_bound_crs() {
    let Crs::Bound(crs) = reread(&bound_crs()) else {
        panic!("not bound");
    };
    assert_eq!(crs.base().properties().name(), "NTF (Paris)");
    assert_eq!(crs.hub().properties().name(), "WGS 84");
    assert_eq!(crs.transformation().values().len(), 1);
}

// Upstream: test_c_api.cpp CApi.proj_get_source_target_crs_transformation
#[test]
fn ends_of_a_transformation() {
    let WktObject::Transformation(transformation) =
        read(&wkt(bound_crs().transformation().as_ref()))
    else {
        panic!("not a transformation");
    };
    assert_eq!(
        transformation.source_crs().properties().name(),
        "NTF (Paris)"
    );
    assert_eq!(transformation.target_crs().properties().name(), "WGS 84");
}

// Upstream: test_c_api.cpp CApi.proj_get_source_crs_of_projected_crs
#[test]
fn the_base_of_a_projected_crs() {
    let Crs::Projected(crs) = reread(&projected_crs()) else {
        panic!("not projected");
    };
    assert_eq!(crs.base().properties().name(), "WGS 84");
}

// Upstream: test_c_api.cpp CApi.proj_crs_is_derived
#[test]
fn a_projected_crs_is_derived() {
    assert!(reread(&projected_crs()).is_derived());
    assert!(!reread(projected_crs().base().as_ref()).is_derived());
}

// Upstream: test_c_api.cpp CApi.datum_ensemble
#[test]
fn a_datum_ensemble_and_its_members() {
    let names: Vec<String> = [
        "1989", "1990", "1991", "1992", "1993", "1994", "1996", "1997", "2000", "2005", "2014",
    ]
    .iter()
    .map(|year| format!("MEMBER[\"European Terrestrial Reference Frame {year}\"],"))
    .collect();
    let text = format!(
        "GEOGCRS[\"ETRS89\",\
         ENSEMBLE[\"European Terrestrial Reference System 1989 ensemble\",{}\
         ELLIPSOID[\"GRS 1980\",6378137,298.257222101,LENGTHUNIT[\"metre\",1]],\
         ENSEMBLEACCURACY[0.1]],\
         PRIMEM[\"Greenwich\",0,ANGLEUNIT[\"degree\",0.0174532925199433]],\
         CS[ellipsoidal,2],\
         AXIS[\"geodetic latitude (Lat)\",north,ORDER[1],\
         ANGLEUNIT[\"degree\",0.0174532925199433]],\
         AXIS[\"geodetic longitude (Lon)\",east,ORDER[2],\
         ANGLEUNIT[\"degree\",0.0174532925199433]]]",
        names.concat()
    );
    let Crs::Geodetic(crs) = read_crs(&text) else {
        panic!("not geodetic");
    };
    assert!(crs.datum().as_datum().is_none());
    let ensemble = crs.datum().as_ensemble().unwrap();
    let members = ensemble.members();
    assert_eq!(members.len(), 11);
    assert_eq!(
        members[0].properties().name(),
        "European Terrestrial Reference Frame 1989"
    );
    assert_eq!(
        members[10].properties().name(),
        "European Terrestrial Reference Frame 2014"
    );
    assert_eq!(ensemble.positional_accuracy().value(), "0.1");
    assert_eq!(
        ensemble.as_datum().properties().name(),
        "European Terrestrial Reference System 1989"
    );
    let system = crs.coordinate_system().clone();
    assert_eq!(system.kind(), CoordinateSystemKind::Ellipsoidal);
    let name = crs.properties().clone();
    let built = GeodeticCrs::new(name.clone(), crs.datum().clone(), system).unwrap();
    assert!(Crs::from(built).is_equivalent_to(
        &Crs::from(crs.clone()),
        Criterion::Equivalent,
        None
    ));
    let geocentric =
        projrs_core::coordinate_system::CoordinateSystem::geocentric(UnitOfMeasure::METRE);
    assert!(GeodeticCrs::new(name, crs.datum().clone(), geocentric).is_ok());
}

// Upstream: test_c_api.cpp CApi.proj_as_projjson
#[test]
fn an_ellipsoid_as_projjson() {
    let text = EllipsoidDefinition::wgs84().to_projjson(&ProjJsonOptions::new());
    let value = ProjJsonReader::new().read(&text).unwrap().value;
    let projrs_core::projjson::ProjJsonObject::Ellipsoid(ellipsoid) = value else {
        panic!("not an ellipsoid");
    };
    let write = |options: &ProjJsonOptions| ellipsoid.to_projjson(options);
    assert_eq!(
        write(&ProjJsonOptions::new()),
        concat!(
            "{\n",
            "  \"$schema\": \"https://proj.org/schemas/v0.7/projjson.schema.json\",\n",
            "  \"type\": \"Ellipsoid\",\n",
            "  \"name\": \"WGS 84\",\n",
            "  \"semi_major_axis\": 6378137,\n",
            "  \"inverse_flattening\": 298.257223563,\n",
            "  \"id\": {\n",
            "    \"authority\": \"EPSG\",\n",
            "    \"code\": 7030\n",
            "  }\n",
            "}"
        )
    );
    let no_schema = ProjJsonOptions::new().with_schema("");
    assert_eq!(
        write(&no_schema.clone().with_indentation(4)),
        concat!(
            "{\n",
            "    \"type\": \"Ellipsoid\",\n",
            "    \"name\": \"WGS 84\",\n",
            "    \"semi_major_axis\": 6378137,\n",
            "    \"inverse_flattening\": 298.257223563,\n",
            "    \"id\": {\n",
            "        \"authority\": \"EPSG\",\n",
            "        \"code\": 7030\n",
            "    }\n",
            "}"
        )
    );
    assert_eq!(
        write(&no_schema.with_multi_line(false)),
        concat!(
            "{\"type\":\"Ellipsoid\",\"name\":\"WGS 84\",",
            "\"semi_major_axis\":6378137,",
            "\"inverse_flattening\":298.257223563,",
            "\"id\":{\"authority\":\"EPSG\",\"code\":7030}}"
        )
    );
}
