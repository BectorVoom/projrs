//! Making CRSs from catalog objects, from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(clippy::unwrap_used, clippy::panic)]

mod c_api_text;
mod proj_db;

use std::sync::Arc;

use c_api_text::*;
use proj_db::{Rows, catalogs};
use projrs_core::CoreError;
use projrs_core::catalog::{AuthorityCode, Catalog};
use projrs_core::conversion::{Conversion, MethodMapping};
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, DerivedProjectedCrs, GeodeticCrs, VerticalCrs};
use projrs_core::datum::{
    EllipsoidDefinition, GeodeticDatum, PrimeMeridian, VerticalDatum, guess_celestial_body,
};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::writer::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktOptions, WktReader, WktVersion};
use projrs_db::object_builder::ObjectCatalog;

type Database = ObjectCatalog<Rows>;

fn epsg(catalog: &Database, code: &str) -> Crs {
    catalog.crs(&AuthorityCode::new("EPSG", code)).unwrap()
}

fn named(name: &str) -> ObjectProperties {
    ObjectProperties::new(name)
}

fn wkt(object: &impl WktExport) -> String {
    object
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
        .unwrap()
}

fn code_of(crs: &Crs) -> Option<&str> {
    Some(crs.properties().identifiers().first()?.code())
}

fn axis_count(crs: &Crs) -> usize {
    crs.coordinate_system().unwrap().axes().len()
}

fn read_proj(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

/// A geodetic datum from names and numbers, as upstream's C API makes one.
fn datum(
    catalog: &Database,
    name: &str,
    ellipsoid: (&str, f64, f64),
    meridian: (&str, f64),
) -> GeodeticDatum {
    let (ellipsoid_name, semi_major, inverse_flattening) = ellipsoid;
    let name = catalog.official_geodetic_datum_name(name).unwrap();
    let ellipsoid = EllipsoidDefinition::flattened(
        ObjectProperties::from_name(ellipsoid_name),
        Measure::new(semi_major, UnitOfMeasure::METRE),
        inverse_flattening,
        guess_celestial_body(semi_major, "", None),
    );
    let longitude = Measure::new(meridian.1, UnitOfMeasure::DEGREE);
    let meridian = PrimeMeridian::new(named(meridian.0), longitude);
    GeodeticDatum::new(ObjectProperties::from_name(&name), ellipsoid, meridian)
}

fn lat_lon() -> CoordinateSystem {
    CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE)
}

fn geographic(name: &str, datum: GeodeticDatum) -> GeodeticCrs {
    GeodeticCrs::new(ObjectProperties::from_name(name), datum, lat_lon()).unwrap()
}

fn is_equivalent(catalog: &Database, a: &Crs, expected: GeodeticCrs) -> bool {
    a.is_equivalent_to(&expected.into(), Criterion::Equivalent, Some(catalog))
}

/// Writes a built-in CRS and reads it again, as upstream's tests do.
fn reread(crs: GeodeticCrs) -> Crs {
    let options = WktOptions::new(WktVersion::Wkt2_2015);
    let text = crs.to_wkt(&options).unwrap();
    WktReader::new().read_crs(&text).unwrap().value
}

const WGS84: (&str, f64, f64) = ("WGS 84", 6378137.0, 298.257223563);
const GREENWICH: (&str, f64) = ("Greenwich", 0.0);

// Upstream: test_c_api.cpp CApi.proj_create_geographic_crs
#[test]
fn a_geographic_crs_from_names_and_numbers() {
    for catalog in catalogs() {
        let wgs84 = datum(&catalog, "World Geodetic System 1984", WGS84, GREENWICH);
        let crs = Crs::from(geographic("WGS 84", wgs84));
        assert!(is_equivalent(&catalog, &crs, GeodeticCrs::epsg_4326()));
        let Crs::Geodetic(geodetic) = &crs else {
            panic!("not geodetic");
        };
        let again = GeodeticCrs::new(named("WGS 84"), geodetic.datum().clone(), lat_lon());
        let again = Crs::from(again.unwrap());
        assert!(again.is_equivalent_to(&crs, Criterion::Strict, None));

        // Without names, a sphere of radius 1.
        let sphere = EllipsoidDefinition::sphere(
            named("unnamed"),
            Measure::new(1.0, UnitOfMeasure::METRE),
            guess_celestial_body(1.0, "", None),
        );
        let meridian = PrimeMeridian::reference_meridian();
        let unnamed = GeodeticDatum::new(named("unnamed"), sphere, meridian);
        assert!(GeodeticCrs::new(named("unnamed"), unnamed, lat_lon()).is_ok());

        let gdal = datum(&catalog, "WGS_1984", WGS84, GREENWICH);
        let crs = Crs::from(geographic("WGS 84", gdal));
        assert!(is_equivalent(&catalog, &crs, GeodeticCrs::epsg_4326()));

        let grs80 = ("GRS 1980", 6378137.0, 298.257222101);
        let nad83 = datum(&catalog, "North_American_Datum_1983", grs80, GREENWICH);
        let crs = Crs::from(geographic("NAD83", nad83));
        assert!(is_equivalent(&catalog, &crs, GeodeticCrs::epsg_4269()));

        let ferro = datum(
            &catalog,
            "System_Jednotne_Trigonometricke_Site_Katastralni_Ferro",
            ("Bessel 1841", 6377397.155, 299.1528128),
            ("Ferro", -17.66666666666667),
        );
        assert_eq!(
            ferro.properties().name(),
            "System of the Unified Trigonometrical Cadastral Network (Ferro)"
        );

        let sad69 = datum(
            &catalog,
            "South_American_Datum_1969",
            ("GRS 1967", 6378160.0, 298.247167427),
            GREENWICH,
        );
        let crs = geographic("SAD69 (deprecated)", sad69);
        let crs = Crs::from(crs);
        assert_eq!(crs.properties().name(), "SAD69");
        assert!(crs.properties().is_deprecated());
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_geocentric_crs
#[test]
fn a_geocentric_crs_from_names_and_numbers() {
    let system = || CoordinateSystem::geocentric(UnitOfMeasure::METRE);
    for catalog in catalogs() {
        let wgs84 = datum(&catalog, "World Geodetic System 1984", WGS84, GREENWICH);
        let crs = GeodeticCrs::new(named("WGS 84"), wgs84, system()).unwrap();
        let again = GeodeticCrs::new(named("WGS 84"), crs.datum().clone(), system());
        let crs = Crs::from(crs);
        assert!(is_equivalent(&catalog, &crs, GeodeticCrs::epsg_4978()));
        let again = Crs::from(again.unwrap());
        assert!(again.is_equivalent_to(&crs, Criterion::Strict, None));

        let sphere = EllipsoidDefinition::sphere(
            named("unnamed"),
            Measure::new(1.0, UnitOfMeasure::METRE),
            guess_celestial_body(1.0, "", None),
        );
        let meridian = PrimeMeridian::reference_meridian();
        let unnamed = GeodeticDatum::new(named("unnamed"), sphere, meridian);
        assert!(GeodeticCrs::new(named("unnamed"), unnamed, system()).is_ok());
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_promote_to_3D
#[test]
fn a_crs_gets_a_height() {
    for catalog in catalogs() {
        let crs = reread(GeodeticCrs::epsg_4326())
            .promote_to_3d(None, Some(&catalog))
            .unwrap();
        assert_eq!(axis_count(&crs), 3);
        assert_eq!(code_of(&crs), Some("4979"));
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_promote_to_3D_on_coordinate_metadata
// Upstream reads `ITRF2014@2010.0`; the catalog gives the same CRS here.
#[test]
fn coordinate_metadata_gets_a_height() {
    for catalog in catalogs() {
        let itrf2014 = epsg(&catalog, "9000");
        let metadata = CoordinateMetadata::create_with_epoch(itrf2014, 2010.0).unwrap();
        let metadata = metadata.promote_to_3d(None, Some(&catalog)).unwrap();
        assert!((metadata.epoch().unwrap() - 2010.0).abs() <= 1e-10);
        assert_eq!(axis_count(metadata.crs()), 3);
        assert_eq!(code_of(metadata.crs()), Some("7912"));
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_demote_to_2D
#[test]
fn a_crs_loses_its_height() {
    for catalog in catalogs() {
        let crs = reread(GeodeticCrs::epsg_4979())
            .demote_to_2d(None, Some(&catalog))
            .unwrap();
        assert_eq!(axis_count(&crs), 2);
        assert_eq!(code_of(&crs), Some("4326"));
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_create_projected_3D_crs_from_2D
#[test]
fn a_projection_gets_a_height() {
    for catalog in catalogs() {
        let crs = epsg(&catalog, "32631");
        let Crs::Projected(projected) = &crs else {
            panic!("not projected");
        };
        let name = projected.conversion().properties().name();
        assert!(!name.is_empty());
        let base = catalog.geographic_crs("EPSG", "4979").unwrap();
        let name = crs.properties().name();
        let with_base = projected.with_3d_base(name, Arc::clone(&base)).unwrap();
        let without_base = crs.promote_to_3d(None, Some(&catalog)).unwrap();
        for result in [Crs::from(with_base), without_base] {
            assert!(matches!(result, Crs::Projected(_)));
            assert_eq!(result.properties().name(), crs.properties().name());
            assert_eq!(axis_count(&result), 3);
        }
        let flat = catalog.geographic_crs("EPSG", "4326").unwrap();
        assert_eq!(
            projected.with_3d_base(name, flat),
            Err(CoreError::NotGeographic3d)
        );
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_create_bound_vertical_crs
#[test]
fn a_height_with_a_geoid_grid() {
    let vertical = VerticalCrs::new(
        named("myVertCRS"),
        VerticalDatum::new(named("myVertDatum")),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE),
    )
    .unwrap();
    for catalog in catalogs() {
        let hub = reread(GeodeticCrs::epsg_4979());
        let bound = BoundCrs::from_geoid_grid(Crs::from(vertical.clone()), hub, "foo.gtx");
        let compound = CompoundCrs::new(
            named("myCompoundCRS"),
            vec![Arc::new(epsg(&catalog, "32631")), Arc::new(bound.into())],
        )
        .unwrap();
        let options = ProjStringOptions::new().with_convention(ProjConvention::Proj4);
        assert_eq!(
            Crs::from(compound).to_proj_string(&options).unwrap(),
            "+proj=utm +zone=31 +datum=WGS84 +units=m +geoidgrids=foo.gtx \
             +geoid_crs=WGS84 +vunits=m +no_defs +type=crs"
        );
    }
}

fn pole_rotation(method: &str) -> Conversion {
    let mapping = MethodMapping::from_wkt2_name(method).unwrap();
    let values = [2.0, 3.0, 4.0].map(|value| Measure::new(value, UnitOfMeasure::DEGREE));
    Conversion::from_mapping(ObjectProperties::default(), mapping, values.to_vec()).unwrap()
}

fn derived(catalog: &Database, code: &str, method: &str) -> Crs {
    let Crs::Geodetic(base) = epsg(catalog, code) else {
        panic!("not geodetic");
    };
    let system = base.coordinate_system().clone();
    let name = named("my rotated CRS");
    GeodeticCrs::derived(name, Arc::new(base), pole_rotation(method), system)
        .unwrap()
        .into()
}

// Upstream: test_c_api.cpp CApi.proj_create_derived_geographic_crs
// The three calls with an object of a wrong type (lines 6099 to 6115) do not
// compile in Rust.
#[test]
fn a_rotated_pole_grib() {
    const METHOD: &str = "Pole rotation (GRIB convention)";
    for catalog in catalogs() {
        let crs = derived(&catalog, "4326", METHOD);
        assert!(!epsg(&catalog, "4326").is_derived());
        assert!(crs.is_derived());
        assert_eq!(wkt(&crs), ROTATED_GRIB);
        assert_eq!(
            crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
            "+proj=ob_tran +o_proj=longlat +o_lon_p=-4 +o_lat_p=-2 +lon_0=3 +datum=WGS84 \
             +no_defs +type=crs"
        );
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_derived_geographic_crs_netcdf_cf
#[test]
fn a_rotated_pole_netcdf() {
    const METHOD: &str = "Pole rotation (netCDF CF convention)";
    for catalog in catalogs() {
        let crs = derived(&catalog, "4019", METHOD);
        assert_eq!(wkt(&crs), ROTATED_NETCDF);
        assert_eq!(
            crs.to_proj_string(&ProjStringOptions::new()).unwrap(),
            "+proj=ob_tran +o_proj=longlat +o_lon_p=4 +o_lat_p=2 +lon_0=183 +ellps=GRS80 \
             +no_defs +type=crs"
        );
    }
}

fn affine() -> Conversion {
    let metre = || UnitOfMeasure::METRE;
    let unity = || UnitOfMeasure::SCALE_UNITY;
    let values = [
        Measure::new(1.1, metre()),
        Measure::new(2.1, unity()),
        Measure::new(3.1, unity()),
        Measure::new(4.1, metre()),
        Measure::new(5.1, unity()),
        Measure::new(6.1, unity()),
    ];
    Conversion::affine(named("unnamed"), values).unwrap()
}

fn easting_northing() -> CoordinateSystem {
    CoordinateSystem::easting_northing(UnitOfMeasure::METRE)
}

// Upstream: test_c_api.cpp CApi.proj_create_derived_projected_crs
// The calls with a missing object or one of a wrong type (lines 7838 to 7861)
// do not compile in Rust.
#[test]
fn a_derived_projected_crs() {
    for catalog in catalogs() {
        let base = catalog.projected_crs("EPSG", "32631").unwrap();
        let make = |name: &str| {
            DerivedProjectedCrs::new(named(name), Arc::clone(&base), affine(), easting_northing())
        };
        assert_eq!(wkt(&make("my derived crs")), UTM_DERIVED);
        let unnamed = Crs::from(make("unnamed"));
        assert_eq!(unnamed.properties().name(), "unnamed");
    }
}

fn add(crs: &Crs) -> Result<Crs, CoreError> {
    crs.with_derived_conversion("my derived crs", affine(), easting_northing())
}

// Upstream: test_c_api.cpp CApi.proj_crs_add_horizontal_derived_conversion
// The calls with a missing object or one of a wrong type (lines 7944 to 7958)
// do not compile in Rust.
#[test]
fn a_conversion_after_a_projection() {
    for catalog in catalogs() {
        let utm = epsg(&catalog, "32631");
        assert_eq!(wkt(&add(&utm).unwrap()), UTM_DERIVED);

        let geographic = epsg(&catalog, "4326");
        let result = geographic.with_derived_conversion("d", affine(), easting_northing());
        assert!(result.is_err());
        assert_eq!(
            add(&geographic),
            Err(CoreError::NotProjected {
                crs: geographic.kind()
            })
        );

        let height = epsg(&catalog, "3855");
        let compound = CompoundCrs::new(
            named("WGS 84 / UTM zone 31N + EGM2008 height"),
            vec![Arc::new(utm), Arc::new(height)],
        )
        .unwrap();
        assert_eq!(wkt(&add(&compound.into()).unwrap()), COMPOUND_DERIVED);

        let bound = read_proj("+proj=utm +zone=31 +ellps=GRS80 +towgs84=0,0,0 +type=crs");
        assert_eq!(wkt(&add(&bound).unwrap()), BOUND_DERIVED);
    }
}
