//! The PROJ strings of CRSs, ellipsoids, and prime meridians.

#![allow(clippy::panic, clippy::unwrap_used)]

mod crs_samples;

use std::sync::Arc;

use crs_samples::{compound, derived_vertical, epsg, metres, named, projected, utm, vertical};
use projrs_core::conversion::{Conversion, OperationMethod, Transformation};
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::crs::{
    BoundCrs, CompoundCrs, Crs, DerivedProjectedCrs, EngineeringCrs, GeodeticCrs, ProjectedCrs,
    VerticalCrs,
};
use projrs_core::datum::{
    EllipsoidDefinition, EngineeringDatum, GeodeticDatum, PrimeMeridian, VerticalDatum,
};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions, ProjStringWriter};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::WktReader;
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};

fn options() -> ProjStringOptions {
    ProjStringOptions::new()
}

fn text(crs: &Crs) -> String {
    crs.to_proj_string(&options()).unwrap()
}

// Upstream: test_datum.cpp datum.prime_meridian_to_PROJString
#[test]
fn meridians_write() {
    assert_eq!(
        PrimeMeridian::greenwich()
            .to_proj_string(&options())
            .unwrap(),
        "+proj=noop"
    );
    assert_eq!(
        PrimeMeridian::paris().to_proj_string(&options()).unwrap(),
        "+pm=paris"
    );
    let custom = PrimeMeridian::new(named(""), Measure::new(3.5, UnitOfMeasure::DEGREE));
    assert_eq!(custom.to_proj_string(&options()).unwrap(), "+pm=3.5");
    let grad = PrimeMeridian::new(named(""), Measure::new(100.0, UnitOfMeasure::GRAD));
    assert_eq!(grad.to_proj_string(&options()).unwrap(), "+pm=90");
}

// Upstream: test_datum.cpp datum.ellipsoid_to_PROJString
#[test]
fn ellipsoids_write() {
    assert_eq!(
        EllipsoidDefinition::wgs84()
            .to_proj_string(&options())
            .unwrap(),
        "+ellps=WGS84"
    );
    assert_eq!(
        EllipsoidDefinition::grs1980()
            .to_proj_string(&options())
            .unwrap(),
        "+ellps=GRS80"
    );
    assert_eq!(
        EllipsoidDefinition::sphere(named(""), metres(10_000.0), "Earth")
            .to_proj_string(&options())
            .unwrap(),
        "+R=10000"
    );
    assert_eq!(
        EllipsoidDefinition::two_axis(named(""), metres(10_000.0), metres(5_000.0), "Earth")
            .to_proj_string(&options())
            .unwrap(),
        "+a=10000 +b=5000"
    );
    assert_eq!(
        EllipsoidDefinition::flattened(named(""), metres(10_000.0), 0.5, "Earth")
            .to_proj_string(&options())
            .unwrap(),
        "+a=10000 +rf=0.5"
    );
}

// Upstream: test_crs.cpp crs.EPSG_4326_as_PROJ_string
#[test]
fn geographic_crs_writes_datum() {
    assert_eq!(
        text(&GeodeticCrs::epsg_4326().into()),
        "+proj=longlat +datum=WGS84 +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.EPSG_4267
#[test]
fn geographic_crs_writes_nad27() {
    let options = WktOptions::new(WktVersion::Wkt2_2015);
    assert_eq!(
        GeodeticCrs::epsg_4267().to_wkt(&options).unwrap(),
        "GEODCRS[\"NAD27\",\n    DATUM[\"North American Datum 1927\",\n        ELLIPSOID[\"Clarke 1866\",6378206.4,294.978698213898,\n            LENGTHUNIT[\"metre\",1]]],\n    PRIMEM[\"Greenwich\",0,\n        ANGLEUNIT[\"degree\",0.0174532925199433]],\n    CS[ellipsoidal,2],\n        AXIS[\"latitude\",north,\n            ORDER[1],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n        AXIS[\"longitude\",east,\n            ORDER[2],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n    ID[\"EPSG\",4267]]"
    );
    assert_eq!(
        text(&GeodeticCrs::epsg_4267().into()),
        "+proj=longlat +datum=NAD27 +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.EPSG_4269
#[test]
fn geographic_crs_writes_nad83() {
    let options = WktOptions::new(WktVersion::Wkt2_2015);
    assert_eq!(
        GeodeticCrs::epsg_4269().to_wkt(&options).unwrap(),
        "GEODCRS[\"NAD83\",\n    DATUM[\"North American Datum 1983\",\n        ELLIPSOID[\"GRS 1980\",6378137,298.257222101,\n            LENGTHUNIT[\"metre\",1]]],\n    PRIMEM[\"Greenwich\",0,\n        ANGLEUNIT[\"degree\",0.0174532925199433]],\n    CS[ellipsoidal,2],\n        AXIS[\"latitude\",north,\n            ORDER[1],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n        AXIS[\"longitude\",east,\n            ORDER[2],\n            ANGLEUNIT[\"degree\",0.0174532925199433]],\n    ID[\"EPSG\",4269]]"
    );
    assert_eq!(
        text(&GeodeticCrs::epsg_4269().into()),
        "+proj=longlat +datum=NAD83 +no_defs +type=crs"
    );
}

// No upstream test: an unnamed datum writes the ellipsoid, not a datum name.
#[test]
fn geographic_crs_without_datum_writes_ellipsoid() {
    let datum = GeodeticDatum::new(
        named("unnamed"),
        EllipsoidDefinition::grs1980(),
        PrimeMeridian::greenwich(),
    );
    let crs = GeodeticCrs::new(
        named(""),
        datum,
        CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
    )
    .unwrap();
    assert_eq!(
        text(&crs.into()),
        "+proj=longlat +ellps=GRS80 +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.geocentricCRS_as_PROJ_string
#[test]
fn geocentric_crs_writes() {
    assert_eq!(
        text(&GeodeticCrs::epsg_4978().into()),
        "+proj=geocent +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.EPSG_4807_as_PROJ_string
#[test]
fn ntf_paris_writes_ellipsoid_and_meridian() {
    assert_eq!(
        text(&GeodeticCrs::epsg_4807().into()),
        "+proj=longlat +ellps=clrk80ign +pm=paris +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.projectedCRS_as_PROJ_string
// Partial: the operation needs a search; the same steps run in
// utm_operation_writes_source_and_target.
#[test]
fn projected_crs_writes_utm() {
    let crs = projected();
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+proj=utm +zone=31 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.compoundCRS_as_PROJ_string
#[test]
fn compound_crs_writes() {
    assert_eq!(
        compound().to_proj_string(&options()).unwrap(),
        "+proj=utm +zone=31 +datum=WGS84 +units=m +vunits=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.boundCRS_geographicCRS_to_PROJ_string
#[test]
fn bound_crs_with_towgs84_writes() {
    let base = GeodeticCrs::epsg_4326();
    let bound = BoundCrs::from_towgs84(base, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]).unwrap();
    assert_eq!(
        bound.to_proj_string(&options()).unwrap(),
        "+proj=longlat +ellps=WGS84 +towgs84=1,2,3,4,5,6,7 +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.boundCRS_projectedCRS_to_PROJ_string
#[test]
fn bound_projected_crs_writes() {
    let bound = BoundCrs::from_towgs84(projected(), &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]).unwrap();
    assert_eq!(
        Crs::Bound(bound).to_proj_string(&options()).unwrap(),
        "+proj=utm +zone=31 +ellps=WGS84 +towgs84=1,2,3,4,5,6,7 +units=m +no_defs +type=crs"
    );
}

// Web Mercator without and with an unwrapped horizon.
#[test]
fn web_mercator_writes() {
    let method = OperationMethod::new(epsg("Popular Visualisation Pseudo Mercator", 1024));
    let conversion = Conversion::new(named(""), method, Vec::new());
    let easting_northing = ProjectedCrs::new(
        named("WGS 84 / Pseudo-Mercator"),
        GeodeticCrs::epsg_4326(),
        conversion.clone(),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    )
    .unwrap();
    assert_eq!(
        easting_northing.to_proj_string(&options()).unwrap(),
        "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +k=1 \
         +units=m +nadgrids=@null +wktext +no_defs +type=crs"
    );
    let northing_easting = ProjectedCrs::new(
        named("WGS 84 / Pseudo-Mercator"),
        GeodeticCrs::epsg_4326(),
        conversion,
        CoordinateSystem::northing_easting(UnitOfMeasure::METRE),
    )
    .unwrap()
    .with_over(true);
    assert_eq!(
        northing_easting.to_proj_string(&options()).unwrap(),
        "+proj=merc +a=6378137 +b=6378137 +lat_ts=0 +lon_0=0 +x_0=0 +y_0=0 +k=1 \
         +units=m +nadgrids=@null +over +wktext +no_defs +type=crs"
    );
}

// Upstream: test_c_api.cpp CApi.proj_as_proj_string_approx_tmerc_option_yes
// Partial: only the option is checked, on a UTM CRS rather than the parsed
// tmerc string upstream.
#[test]
fn approx_option_reaches_utm() {
    let options = ProjStringOptions::new().with_approx_tmerc(true);
    assert_eq!(
        projected().to_proj_string(&options).unwrap(),
        "+proj=utm +approx +zone=31 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// A derived projected CRS has no PROJ string, like upstream.
#[test]
fn derived_projected_crs_fails() {
    let derived = DerivedProjectedCrs::new(
        named("derived"),
        projected(),
        utm(31),
        CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
    );
    assert!(
        Crs::DerivedProjected(derived)
            .to_proj_string(&options())
            .is_err()
    );
}

// A bound CRS with a grid writes the grid, like upstream WGS 84 legs.
#[test]
fn bound_crs_with_nadgrids_writes() {
    let base = GeodeticCrs::epsg_4326();
    let bound = BoundCrs::from_nadgrids(Arc::new(base.into()), "foo.gsb");
    assert_eq!(
        Crs::Bound(bound).to_proj_string(&options()).unwrap(),
        "+proj=longlat +ellps=WGS84 +nadgrids=foo.gsb +no_defs +type=crs"
    );
}

// Three TOWGS84 values are filled with missing zeros (B2: transformation.cpp
// always holds seven values).
#[test]
fn bound_crs_with_three_towgs84_values_writes_zeros() {
    let base = GeodeticCrs::epsg_4326();
    let bound = BoundCrs::from_towgs84(Crs::Geodetic(base), &[1.0, 2.0, 3.0]).unwrap();
    assert_eq!(
        Crs::Bound(bound).to_proj_string(&options()).unwrap(),
        "+proj=longlat +ellps=WGS84 +towgs84=1,2,3,0,0,0,0 +no_defs +type=crs"
    );
}

// A hub that is not a geodetic CRS named "WGS 84" takes no grids and no
// TOWGS84 values (B3, B4: R 6134, R 6141).
#[test]
fn bound_crs_with_other_hub_writes_plain_base() {
    let base = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let hub = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4267()));
    let transformation = Arc::new(Transformation::ntv2(
        named(""),
        Arc::clone(&base),
        Arc::clone(&hub),
        "foo.gsb",
    ));
    let bound = BoundCrs::new(named(""), (*base).clone(), (*hub).clone(), transformation);
    assert_eq!(
        Crs::Bound(bound).to_proj_string(&options()).unwrap(),
        "+proj=longlat +datum=WGS84 +no_defs +type=crs"
    );
}

// A WGS 84 hub with a transformation that has no TOWGS84 form fails
// (B2: R 6309 throws, like getTOWGS84Parameters(true)).
#[test]
fn bound_crs_with_unfittable_transformation_fails() {
    let base = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let hub = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let transformation = Arc::new(Transformation::new(
        named(""),
        Arc::clone(&base),
        Arc::clone(&hub),
        OperationMethod::new(named("Something else")),
        Vec::new(),
    ));
    let bound = BoundCrs::new(named(""), (*base).clone(), (*hub).clone(), transformation);
    assert!(Crs::Bound(bound).to_proj_string(&options()).is_err());
}

// In the legacy context of a CRS-to-CRS operation a geographic CRS writes
// the ellipsoid for WGS 84 and NAD83 (B8: R 3552). The context is set by
// the operation search; direct exports never set it.
#[test]
fn legacy_geographic_crs_writes_ellipsoid() {
    for (crs, ellps) in [
        (GeodeticCrs::epsg_4326(), "WGS84"),
        (GeodeticCrs::epsg_4269(), "GRS80"),
    ] {
        let mut writer = ProjStringWriter::new(&options());
        writer.set_legacy_context(true);
        Crs::Geodetic(crs).write_proj_string(&mut writer).unwrap();
        assert_eq!(
            writer.finish(),
            format!("+proj=longlat +ellps={ellps} +no_defs +type=crs")
        );
    }
}

// A derived geodetic CRS that is not geographic fails (B10).
#[test]
fn derived_geocentric_crs_fails() {
    assert!(
        crs_samples::derived_geocentric()
            .to_proj_string(&options())
            .is_err()
    );
}

// The vertical part of a compound CRS writes its units.
#[test]
fn vertical_crs_writes_units() {
    assert_eq!(
        vertical().to_proj_string(&options()).unwrap(),
        "+vunits=m +no_defs +type=crs"
    );
    let feet = VerticalCrs::new(
        named("depth"),
        VerticalDatum::new(named("datum")),
        CoordinateSystem::gravity_related_height(UnitOfMeasure::FOOT),
    )
    .unwrap();
    assert_eq!(
        feet.to_proj_string(&options()).unwrap(),
        "+vunits=ft +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.EPSG_27561_projected_with_geodetic_in_grad_as_PROJ_string_and_WKT1
// Partial: only the PROJ string is checked, not the WKT round trips.
#[test]
fn lambert_nord_france_writes_grad_meridian() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCRS[\"NTF (Paris) / Lambert Nord France\",\n\
             \x20 BASEGEODCRS[\"NTF (Paris)\",\n\
             \x20 \x20 DATUM[\"Nouvelle Triangulation Francaise (Paris)\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"Clarke 1880 (IGN)\",6378249.2,293.4660213,LENGTHUNIT[\"metre\",1.0]]],\n\
             \x20 \x20 PRIMEM[\"Paris\",2.5969213,ANGLEUNIT[\"grad\",0.015707963268]]],\n\
             \x20 CONVERSION[\"Lambert Nord France\",\n\
             \x20 \x20 METHOD[\"Lambert Conic Conformal (1SP)\",ID[\"EPSG\",9801]],\n\
             \x20 \x20 PARAMETER[\"Latitude of natural origin\",55,ANGLEUNIT[\"grad\",0.015707963268]],\n\
             \x20 \x20 PARAMETER[\"Longitude of natural origin\",0,ANGLEUNIT[\"grad\",0.015707963268]],\n\
             \x20 \x20 PARAMETER[\"Scale factor at natural origin\",0.999877341,SCALEUNIT[\"unity\",1.0]],\n\
             \x20 \x20 PARAMETER[\"False easting\",600000,LENGTHUNIT[\"metre\",1.0]],\n\
             \x20 \x20 PARAMETER[\"False northing\",200000,LENGTHUNIT[\"metre\",1.0]]],\n\
             \x20 CS[cartesian,2],\n\
             \x20 \x20 \x20 AXIS[\"easting (X)\",east,ORDER[1]],\n\
             \x20 \x20 \x20 AXIS[\"northing (Y)\",north,ORDER[2]],\n\
             \x20 \x20 \x20 LENGTHUNIT[\"metre\",1.0],\n\
             \x20 ID[\"EPSG\",27561]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+proj=lcc +lat_1=49.5 +lat_0=49.5 +lon_0=0 +k_0=0.999877341 +x_0=600000 +y_0=200000 +ellps=clrk80ign +pm=paris +units=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.EPSG_3040_projected_northing_easting_as_PROJ_string
#[test]
fn utm_28n_northing_easting_writes() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCRS[\"ETRS89 / UTM zone 28N (N-E)\",\n\
             \x20 BASEGEODCRS[\"ETRS89\",\n\
             \x20 \x20 DATUM[\"European Terrestrial Reference System 1989\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"GRS 1980\",6378137,298.257222101,LENGTHUNIT[\"metre\",1.0]]]],\n\
             \x20 CONVERSION[\"UTM zone 28N\",\n\
             \x20 \x20 METHOD[\"Transverse Mercator\",ID[\"EPSG\",9807]],\n\
             \x20 \x20 PARAMETER[\"Latitude of natural origin\",0,ANGLEUNIT[\"degree\",0.01745329252]],\n\
             \x20 \x20 PARAMETER[\"Longitude of natural origin\",-15,ANGLEUNIT[\"degree\",0.01745329252]],\n\
             \x20 \x20 PARAMETER[\"Scale factor at natural origin\",0.9996,SCALEUNIT[\"unity\",1.0]],\n\
             \x20 \x20 PARAMETER[\"False easting\",500000,LENGTHUNIT[\"metre\",1.0]],\n\
             \x20 \x20 PARAMETER[\"False northing\",0,LENGTHUNIT[\"metre\",1.0]]],\n\
             \x20 CS[cartesian,2],\n\
             \x20 \x20 AXIS[\"northing (N)\",north,ORDER[1]],\n\
             \x20 \x20 AXIS[\"easting (E)\",east,ORDER[2]],\n\
             \x20 LENGTHUNIT[\"metre\",1.0],\n\
             \x20 ID[\"EPSG\",3040]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+proj=utm +zone=28 +ellps=GRS80 +units=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.EPSG_2222_projected_unit_foot_as_PROJ_string_and_WKT1
// Partial: only the PROJ string is checked, not the WKT1 round trip.
#[test]
fn arizona_east_foot_unit_writes() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCRS[\"NAD83 / Arizona East (ft)\",\n\
             \x20 BASEGEODCRS[\"NAD83\",\n\
             \x20 \x20 DATUM[\"North American Datum 1983\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"GRS 1980\",6378137,298.257222101,LENGTHUNIT[\"metre\",1.0]]]],\n\
             \x20 CONVERSION[\"SPCS83 Arizona East zone (International feet)\",\n\
             \x20 \x20 METHOD[\"Transverse Mercator\",ID[\"EPSG\",9807]],\n\
             \x20 \x20 PARAMETER[\"Latitude of natural origin\",31,ANGLEUNIT[\"degree\",0.01745329252]],\n\
             \x20 \x20 PARAMETER[\"Longitude of natural origin\",-110.166666666667,ANGLEUNIT[\"degree\",0.01745329252]],\n\
             \x20 \x20 PARAMETER[\"Scale factor at natural origin\",0.9999,SCALEUNIT[\"unity\",1.0]],\n\
             \x20 \x20 PARAMETER[\"False easting\",700000,LENGTHUNIT[\"foot\",0.3048]],\n\
             \x20 \x20 PARAMETER[\"False northing\",0,LENGTHUNIT[\"foot\",0.3048]]],\n\
             \x20 CS[cartesian,2],\n\
             \x20 \x20 AXIS[\"easting (X)\",east,ORDER[1]],\n\
             \x20 \x20 AXIS[\"northing (Y)\",north,ORDER[2]],\n\
             \x20 LENGTHUNIT[\"foot\",0.3048],\n\
             \x20 ID[\"EPSG\",2222]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+proj=tmerc +lat_0=31 +lon_0=-110.166666666667 +k=0.9999 +x_0=213360 +y_0=0 +datum=NAD83 +units=ft +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.WKT1_DATUM_EXTENSION_to_WKT1_and_PROJ_string
// Partial: only the PROJ string is checked.
#[test]
fn wkt1_datum_extension_writes_grids() {
    let crs = WktReader::new()
        .read_crs(
            "PROJCS[\"unnamed\",\n\
             \x20 GEOGCS[\"International 1909 (Hayford)\",\n\
             \x20 \x20 DATUM[\"unknown\",\n\
             \x20 \x20 \x20 SPHEROID[\"intl\",6378388,297],\n\
             \x20 \x20 \x20 EXTENSION[\"PROJ4_GRIDS\",\"nzgd2kgrid0005.gsb\"]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0],\n\
             \x20 \x20 UNIT[\"degree\",0.0174532925199433]],\n\
             \x20 PROJECTION[\"New_Zealand_Map_Grid\"],\n\
             \x20 PARAMETER[\"latitude_of_origin\",-41],\n\
             \x20 PARAMETER[\"central_meridian\",173],\n\
             \x20 PARAMETER[\"false_easting\",2510000],\n\
             \x20 PARAMETER[\"false_northing\",6023150],\n\
             \x20 UNIT[\"Meter\",1],\n\
             \x20 AXIS[\"Easting\",EAST],\n\
             \x20 AXIS[\"Northing\",NORTH]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+proj=nzmg +lat_0=-41 +lon_0=173 +x_0=2510000 +y_0=6023150 +ellps=intl +nadgrids=nzgd2kgrid0005.gsb +units=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.WKT1_VERT_DATUM_EXTENSION_to_PROJ_string
#[test]
fn wkt1_vertical_datum_extension_writes_grids() {
    let crs = WktReader::new()
        .read_crs(
            "VERT_CS[\"EGM2008 geoid height\",\n\
             \x20 VERT_DATUM[\"EGM2008 geoid\",2005,\n\
             \x20 \x20 \x20 EXTENSION[\"PROJ4_GRIDS\",\"egm08_25.gtx\"],\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"1027\"]],\n\
             \x20 UNIT[\"metre\",1,\n\
             \x20 \x20 \x20 AUTHORITY[\"EPSG\",\"9001\"]],\n\
             \x20 AXIS[\"Up\",UP],\n\
             \x20 AUTHORITY[\"EPSG\",\"3855\"]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+geoidgrids=egm08_25.gtx +geoid_crs=WGS84 +vunits=m +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.geocentricCRS_non_meter_unit_as_PROJ_string
// Partial: only the error for a non-metre unit in a CRS is checked.
#[test]
fn geocentric_crs_with_kilometre_unit_fails() {
    use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystemKind};
    let unit = UnitOfMeasure::new("kilometre", 1000.0, projrs_core::unit::UnitKind::Linear);
    let system = CoordinateSystem::new(
        CoordinateSystemKind::Cartesian,
        named(""),
        vec![
            Axis::new(named("X"), "X", AxisDirection::GeocentricX, unit.clone()),
            Axis::new(named("Y"), "Y", AxisDirection::GeocentricY, unit.clone()),
            Axis::new(named("Z"), "Z", AxisDirection::GeocentricZ, unit),
        ],
    )
    .unwrap();
    let crs = GeodeticCrs::new(named(""), GeodeticDatum::epsg_6326(), system).unwrap();
    assert!(Crs::Geodetic(crs).to_proj_string(&options()).is_err());
}

// Upstream: test_crs.cpp crs.boundCRS_nadcon_to_PROJ_string_usePROJAlternativeGridNames_false
// Partial: the grid name comes from the database upstream; the export is
// checked here with that name.
#[test]
fn bound_crs_with_nadcon_grids_writes() {
    use projrs_core::conversion::{
        OperationParameter, OperationParameterValue, ParameterValue, codes,
    };
    let method = OperationMethod::from_code(codes::METHOD_NADCON).unwrap();
    let grid = |code: i32| OperationParameterValue {
        parameter: OperationParameter::from_code(code).unwrap(),
        value: ParameterValue::FileName("us_noaa_conus.tif".to_owned()),
    };
    let transformation = Transformation::new(
        named(""),
        std::sync::Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4267())),
        std::sync::Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326())),
        method,
        vec![
            grid(codes::PARAMETER_LATITUDE_DIFFERENCE_FILE),
            grid(codes::PARAMETER_LONGITUDE_DIFFERENCE_FILE),
        ],
    );
    let bound = BoundCrs::new(
        named(""),
        Crs::Geodetic(GeodeticCrs::epsg_4267()),
        Crs::Geodetic(GeodeticCrs::epsg_4326()),
        std::sync::Arc::new(transformation),
    );
    let options =
        ProjStringOptions::new().with_convention(projrs_core::proj_string::ProjConvention::Proj4);
    assert_eq!(
        Crs::Bound(bound).to_proj_string(&options).unwrap(),
        "+proj=longlat +ellps=clrk66 +nadgrids=us_noaa_conus.tif +no_defs +type=crs"
    );
}

// Upstream: test_crs.cpp crs.derivedGeographicCRS_to_PROJ
// Partial: the operation half is checked on the conversion with both CRSs,
// without the operation search of upstream.
#[test]
fn derived_geographic_crs_writes_ob_tran() {
    let crs = WktReader::new()
        .read_crs(
            "GEODCRS[\"WMO Atlantic Pole\",\n\
             \x20 BASEGEODCRS[\"WGS 84\",\n\
             \x20 \x20 DATUM[\"World Geodetic System 1984\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n\
             \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0,\n\
             \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]]],\n\
             \x20 DERIVINGCONVERSION[\"unnamed\",\n\
             \x20 \x20 METHOD[\"PROJ ob_tran o_proj=longlat\"],\n\
             \x20 \x20 PARAMETER[\"o_lat_p\",52,\n\
             \x20 \x20 \x20 \x20 UNIT[\"degree\",0.0174532925199433]],\n\
             \x20 \x20 PARAMETER[\"o_lon_p\",-30,\n\
             \x20 \x20 \x20 \x20 UNIT[\"degree\",0.0174532925199433]],\n\
             \x20 \x20 PARAMETER[\"lon_0\",-25,\n\
             \x20 \x20 \x20 \x20 UNIT[\"degree\",0.0174532925199433]]],\n\
             \x20 CS[ellipsoidal,2],\n\
             \x20 \x20 \x20 AXIS[\"latitude\",north,\n\
             \x20 \x20 \x20 \x20 \x20 ORDER[1],\n\
             \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]],\n\
             \x20 \x20 \x20 AXIS[\"longitude\",east,\n\
             \x20 \x20 \x20 \x20 \x20 ORDER[2],\n\
             \x20 \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]]]",
        )
        .unwrap()
        .value;
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+proj=ob_tran +o_proj=longlat +o_lat_p=52 +o_lon_p=-30 +lon_0=-25 +datum=WGS84 +no_defs +type=crs"
    );
    // Upstream gets this from the operation between the base and the CRS.
    let Crs::Geodetic(derived) = &crs else {
        panic!("expected a geodetic CRS");
    };
    let base = Crs::Geodetic(derived.base().unwrap().as_ref().clone());
    let mut writer = ProjStringWriter::new(&options());
    writer
        .add_conversion(derived.conversion().unwrap(), Some(&base), Some(&crs))
        .unwrap();
    assert_eq!(
        writer.finish(),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
         +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=ob_tran \
         +o_proj=longlat +o_lat_p=52 +o_lon_p=-30 +lon_0=-25 +ellps=WGS84 \
         +step +proj=unitconvert +xy_in=rad +xy_out=deg +step \
         +proj=axisswap +order=2,1"
    );
}

// Upstream: test_crs.cpp crs.derivedGeographicCRS_with_affine_transform_to_PROJ
// Partial: only the affine step is checked; the operation half needs a
// search.
#[test]
fn derived_geographic_affine_conversion_writes() {
    let crs = WktReader::new()
        .read_crs(
            "GEODCRS[\"WGS 84 Translated\",\n\
             \x20 BASEGEODCRS[\"WGS 84\",\n\
             \x20 \x20 DATUM[\"World Geodetic System 1984\",\n\
             \x20 \x20 \x20 ELLIPSOID[\"WGS 84\",6378137,298.257223563,\n\
             \x20 \x20 \x20 \x20 \x20 LENGTHUNIT[\"metre\",1]]],\n\
             \x20 \x20 PRIMEM[\"Greenwich\",0]],\n\
             \x20 DERIVINGCONVERSION[\"Translation\",\n\
             \x20 \x20 METHOD[\"Affine parametric transformation\",\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",9624]],\n\
             \x20 \x20 PARAMETER[\"A0\",0.5,\n\
             \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",8623]],\n\
             \x20 \x20 PARAMETER[\"A1\",1,\n\
             \x20 \x20 \x20 \x20 SCALEUNIT[\"coefficient\",1],\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",8624]],\n\
             \x20 \x20 PARAMETER[\"A2\",0,\n\
             \x20 \x20 \x20 \x20 SCALEUNIT[\"coefficient\",1],\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",8625]],\n\
             \x20 \x20 PARAMETER[\"B0\",2.5,\n\
             \x20 \x20 \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433],\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",8639]],\n\
             \x20 \x20 PARAMETER[\"B1\",0,\n\
             \x20 \x20 \x20 \x20 SCALEUNIT[\"coefficient\",1],\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",8640]],\n\
             \x20 \x20 PARAMETER[\"B2\",1,\n\
             \x20 \x20 \x20 \x20 SCALEUNIT[\"coefficient\",1],\n\
             \x20 \x20 \x20 \x20 ID[\"EPSG\",8641]]],\n\
             \x20 CS[ellipsoidal,2],\n\
             \x20 \x20 AXIS[\"latitude\",north],\n\
             \x20 \x20 AXIS[\"longitude\",east],\n\
             \x20 \x20 ANGLEUNIT[\"degree\",0.0174532925199433]]",
        )
        .unwrap()
        .value;
    let Crs::Geodetic(geodetic) = &crs else {
        panic!("expected a geodetic CRS");
    };
    let conversion = geodetic.conversion().unwrap();
    assert_eq!(
        conversion.to_proj_string(&options()).unwrap(),
        "+proj=affine +xoff=0.5 +s11=1 +s12=0 +yoff=2.5 +s21=0 +s22=1"
    );
}

// A projected 3D CRS writes only its deriving conversion, like upstream
// ProjectedCRS export (R 4746): the third axis is dropped.
#[test]
fn projected_3d_writes_height() {
    use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystemKind};
    let base = GeodeticCrs::epsg_4326();
    let metre = UnitOfMeasure::METRE;
    let system = CoordinateSystem::new(
        CoordinateSystemKind::Cartesian,
        named(""),
        vec![
            Axis::new(named("Easting"), "E", AxisDirection::East, metre.clone()),
            Axis::new(named("Northing"), "N", AxisDirection::North, metre.clone()),
            Axis::new(named("Height"), "H", AxisDirection::Up, metre),
        ],
    )
    .unwrap();
    let crs = ProjectedCrs::new(named("test"), base, utm(31), system).unwrap();
    assert_eq!(
        crs.to_proj_string(&options()).unwrap(),
        "+proj=utm +zone=31 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// Three `TOWGS84` values are padded with zeros (R 264).
#[test]
fn three_value_towgs84_writes_seven() {
    let base = GeodeticCrs::epsg_4326();
    let bound = BoundCrs::from_towgs84(base, &[1.0, 2.0, 3.0]).unwrap();
    assert_eq!(
        bound.to_proj_string(&options()).unwrap(),
        "+proj=longlat +ellps=WGS84 +towgs84=1,2,3,0,0,0,0 +no_defs +type=crs"
    );
}

// Grids are only written for a hub named `WGS 84` (R 6141).
#[test]
fn bound_crs_without_wgs84_hub_skips_nadgrids() {
    use projrs_core::conversion::codes;
    use projrs_core::conversion::{OperationParameter, OperationParameterValue, ParameterValue};
    let grid = |code: i32| OperationParameterValue {
        parameter: OperationParameter::from_code(code).unwrap(),
        value: ParameterValue::FileName("foo.gsb".to_owned()),
    };
    let transformation = Transformation::new(
        named(""),
        Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4267())),
        Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4267())),
        OperationMethod::from_code(codes::METHOD_NADCON).unwrap(),
        vec![
            grid(codes::PARAMETER_LATITUDE_DIFFERENCE_FILE),
            grid(codes::PARAMETER_LONGITUDE_DIFFERENCE_FILE),
        ],
    );
    let bound = BoundCrs::new(
        named(""),
        Crs::Geodetic(GeodeticCrs::epsg_4326()),
        Crs::Geodetic(GeodeticCrs::epsg_4267()),
        Arc::new(transformation),
    );
    assert_eq!(
        Crs::Bound(bound).to_proj_string(&options()).unwrap(),
        "+proj=longlat +datum=WGS84 +no_defs +type=crs"
    );
}

// A compound CRS skips parts with no PROJ string, like an engineering one
// (R 5631).
#[test]
fn compound_crs_skips_engineering() {
    let engineering = Crs::Engineering(EngineeringCrs::new(
        named(""),
        std::sync::Arc::new(EngineeringDatum::new(named(""))),
        CoordinateSystem::new(
            CoordinateSystemKind::Ordinal,
            named(""),
            vec![Axis::new(
                named("Easting"),
                "E",
                AxisDirection::East,
                UnitOfMeasure::METRE,
            )],
        )
        .unwrap(),
    ));
    let compound = CompoundCrs::new(
        named(""),
        vec![Arc::new(Crs::Projected(projected())), Arc::new(engineering)],
    )
    .unwrap();
    assert_eq!(
        compound.to_proj_string(&options()).unwrap(),
        "+proj=utm +zone=31 +datum=WGS84 +units=m +no_defs +type=crs"
    );
}

// A derived vertical CRS has no PROJ string (R 7670).
#[test]
fn derived_vertical_crs_fails() {
    assert!(
        Crs::Vertical(derived_vertical())
            .to_proj_string(&options())
            .is_err()
    );
}

// (A derived geocentric CRS is already checked above.)

// Upstream: test_crs.cpp crs.projectedCRS_shallowClone
// The copies: crs_upstream.rs, `projected_crs_owns_its_base`.
#[test]
fn geocentric_base_of_a_projected_crs_writes() {
    let base = GeodeticCrs::new(
        named("WGS 84"),
        GeodeticDatum::epsg_6326(),
        CoordinateSystem::geocentric(UnitOfMeasure::METRE),
    )
    .unwrap();
    let system = CoordinateSystem::easting_northing(UnitOfMeasure::METRE);
    let crs = ProjectedCrs::new(named(""), base, utm(31), system).unwrap();
    assert_eq!(
        crs.clone().base().to_proj_string(&options()).unwrap(),
        "+proj=geocent +datum=WGS84 +units=m +no_defs +type=crs"
    );
}
