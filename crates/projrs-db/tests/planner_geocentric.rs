// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! The operation planner for plain changes, heights, and geocentric CRSs.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use planner::{between, builder, catalogs, crs, name, operations, proj, proj_crs, wkt};
use projrs_core::catalog::AuthorityCode;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, DatumRef, GeodeticCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{UnitKind, UnitOfMeasure};
use projrs_ops::planner::{GridUse, IntermediateUse, OperationPlanner, SpatialCriterion};

const PARTIAL: SpatialCriterion = SpatialCriterion::PartialIntersection;

/// Upstream's `createOperation`: no catalog, the first result.
fn single(source: &Crs, target: &Crs) -> CoordinateOperation {
    OperationPlanner::builder()
        .build()
        .operations(source, target)
        .unwrap()
        .remove(0)
}

fn wgs84() -> Crs {
    Crs::Geodetic(GeodeticCrs::epsg_4326())
}

fn names(list: &[CoordinateOperation]) -> Vec<String> {
    list.iter().map(name).collect()
}

#[test]
fn noop() {
    let operation = single(&wgs84(), &wgs84());
    assert_eq!(
        name(&operation),
        "Null geographic offset from WGS 84 to WGS 84"
    );
    assert_eq!(proj(&operation), "+proj=noop");
    assert_eq!(name(&operation.inverse().unwrap()), name(&operation));
}

#[test]
fn longitude_rotation_context() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4807",
            "EPSG:4275",
        );
        assert_eq!(
            names(&list),
            ["NTF (Paris) to NTF (1)", "NTF (Paris) to NTF (2)"]
        );
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[1]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=2.33720833333333 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn context_lonlat_vs_latlon_crs() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .grid_use(GridUse::Ignore)
            .spatial_criterion(PARTIAL);
        let list = between(&catalog, planner, "EPSG:4749", "EPSG:10310");
        assert_eq!(list.len(), 5);
        assert_eq!(
            names(&list)[..3],
            [
                "RGNC91-93 to WGS 84 (1) + Inverse of RGNC15 to WGS 84 (1)",
                "axis order change (2D) + RGNC91-93 to RGNC15 (2) + axis order change (2D)",
                "axis order change (2D) + RGNC91-93 to RGNC15 (1) + axis order change (2D)",
            ]
        );
    }
}

#[test]
fn context_concatenated_operation() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .grid_use(GridUse::Ignore)
            .intermediate_use(IntermediateUse::Always);
        let list = between(&catalog, planner, "EPSG:4807", "EPSG:4171");
        assert_eq!(
            names(&list),
            [
                "NTF (Paris) to ETRS89-FRA [RGF93 v1] (1)",
                "NTF (Paris) to ETRS89-FRA [RGF93 v1] (2)",
            ]
        );
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=push +v_3 +step +proj=cart +ellps=clrk80ign +step +proj=xyzgridshift +grids=fr_ign_gr3df97a.tif +grid_ref=output_crs +ellps=GRS80 +step +inv +proj=cart +ellps=GRS80 +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[1]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=hgridshift +grids=fr_ign_ntf_r93.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert!(matches!(list[0], CoordinateOperation::Concatenated(_)));
    }
}

#[test]
fn context_egypt1907_to_wgs84() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4229",
            "EPSG:4326",
        );
        assert_eq!(list.len(), 3);
        assert_eq!(name(&list[1]), "Egypt 1907 to WGS 84 (2)");
    }
}

#[test]
fn context_ed50_to_wgs72_no_ntf_intermediate() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG").spatial_criterion(PARTIAL);
        let list = between(&catalog, planner, "EPSG:4230", "EPSG:4322");
        assert!(list.len() >= 2);
        assert!(names(&list).iter().all(|name| !name.contains("NTF")));
    }
}

#[test]
fn context_same_grid_name() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG").grid_use(GridUse::Ignore);
        let list = between(&catalog, planner, "EPSG:4314", "EPSG:4258");
        assert_eq!(name(&list[0]), "DHDN to ETRS89 (8)");
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=hgridshift +grids=de_adv_BETA2007.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn geographic_offset_context() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4120",
            "EPSG:4121",
        );
        assert_eq!(names(&list), ["Greek to GGRS87 (1)"]);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=geogoffset +dlat=-5.86 +dlon=0.28 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn ch1903_to_ch1903plus_context() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .intermediate_use(IntermediateUse::Always)
            .grid_use(GridUse::Ignore);
        let list = between(&catalog, planner, "EPSG:4149", "EPSG:4150");
        assert_eq!(names(&list), ["CH1903 to CH1903+ (1)"]);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=hgridshift +grids=ch_swisstopo_CHENyx06a.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn context_deprecated() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4226",
            "EPSG:4258",
        );
        assert_eq!(
            name(&list[0]),
            "Ballpark geographic offset from Cote d'Ivoire to ETRS89"
        );
    }
}

#[test]
fn geog_3d_vertical_units() {
    let metres = proj_crs("+proj=longlat +vunits=m +type=crs");
    let feet = proj_crs("+proj=longlat +vunits=ft +type=crs");
    assert_eq!(
        proj(&single(&metres, &feet)),
        "+proj=unitconvert +z_in=m +z_out=ft"
    );
    assert_eq!(
        proj(&single(&feet, &metres)),
        "+proj=unitconvert +z_in=ft +z_out=m"
    );
    let paris = proj_crs("+proj=longlat +pm=paris +vunits=m +type=crs");
    assert_eq!(
        proj(&single(&paris, &feet)),
        r#"+proj=pipeline +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +inv +proj=longlat +ellps=WGS84 +pm=paris +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=ft"#
    );
}

#[test]
fn geog_3d_non_metre_to_longlat() {
    let source = wkt(r#"GEOGCRS["my CRS",
    DATUM["World Geodetic System 1984",
        ELLIPSOID["WGS 84",6378137,298.257223563],
        ID["EPSG",6326]],
    CS[ellipsoidal,3],
        AXIS["latitude",north,
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["longitude",east,
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["ellipsoidal height",up,
            LENGTHUNIT["my_vunit",0.3]]]"#);
    let target = proj_crs("+proj=longlat +datum=WGS84 +type=crs");
    assert_eq!(
        proj(&single(&source, &target)),
        r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +z_in=0.3 +z_out=m"#
    );
}

#[test]
fn geog_promoted_to_3d_context() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "")
            .spatial_criterion(PARTIAL)
            .grid_use(GridUse::Ignore);
        let promoted = crs(&catalog, "EPSG:4269")
            .promote_to_3d(None, Some(&*catalog))
            .unwrap();
        let target = crs(&catalog, "EPSG:6319");
        let list = operations(&planner, &promoted, &target);

        assert_eq!(
            name(&list[0]),
            "NAD83 to NAD83(HARN) (47) + NAD83(HARN) to NAD83(FBN) (1) + \
             NAD83(FBN) to NAD83(NSRS2007) (1) + NAD83(NSRS2007) to NAD83(2011) (1)"
        );
        let list = operations(&planner, &target, &promoted);
        assert_eq!(
            name(&list[0]),
            "Inverse of NAD83(NSRS2007) to NAD83(2011) (1) + \
             Inverse of NAD83(FBN) to NAD83(NSRS2007) (1) + \
             Inverse of NAD83(HARN) to NAD83(FBN) (1) + \
             Inverse of NAD83 to NAD83(HARN) (47)"
        );
    }
}

fn geocentric(name: &str, code: Option<&str>, datum: GeodeticDatum, unit: UnitOfMeasure) -> Crs {
    let mut properties = ObjectProperties::new(name);
    if let Some(code) = code {
        properties = properties.with_id(projrs_core::metadata::Identifier::new("EPSG", code));
    }
    Crs::Geodetic(
        GeodeticCrs::new(
            properties,
            DatumRef::Datum(datum.into()),
            CoordinateSystem::geocentric(unit),
        )
        .unwrap(),
    )
}

fn datum(code: &str) -> GeodeticDatum {
    let [_, catalog] = catalogs();
    let id = AuthorityCode::new("EPSG", code);
    (*catalog.geodetic_datum(&id).unwrap()).clone()
}

fn geocentric_wgs84() -> Crs {
    geocentric("WGS 84", Some("4328"), datum("6326"), UnitOfMeasure::METRE)
}

#[test]
fn geocentric_to_geog_without_catalog() {
    let operation = single(&geocentric_wgs84(), &wgs84());
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +inv +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
    );
    let nad83 = Crs::Geodetic(GeodeticCrs::epsg_4269());
    let operation = single(&geocentric_wgs84(), &nad83);
    assert_eq!(
        name(&operation),
        "Conversion from WGS 84 to WGS 84 (geographic) + \
         Ballpark geographic offset from WGS 84 (geographic) to NAD83"
    );
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +inv +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
    );
    let operation = single(&nad83, &geocentric_wgs84());
    assert_eq!(
        name(&operation),
        "Ballpark geographic offset from NAD83 to WGS 84 (geographic) + \
         Conversion from WGS 84 (geographic) to WGS 84"
    );
    assert_eq!(
        proj(&operation),
        r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=WGS84"#
    );
}

#[test]
fn geocentric_to_geocentric() {
    let operation = single(&geocentric_wgs84(), &geocentric_wgs84());
    assert_eq!(
        name(&operation),
        "Null geocentric translation from WGS 84 to WGS 84"
    );
    assert_eq!(proj(&operation), "+proj=noop");
    assert_eq!(name(&operation.inverse().unwrap()), name(&operation));

    let kilometres = UnitOfMeasure::new("kilometre", 1000.0, UnitKind::Linear);
    let source = geocentric("Based on WGS 84", None, datum("6326"), kilometres);
    let target = geocentric("unknown", Some("4328"), datum("6269"), UnitOfMeasure::METRE);
    let operation = single(&source, &target);
    assert_eq!(
        name(&operation),
        "Ballpark geocentric translation from Based on WGS 84 to unknown"
    );
    assert_eq!(
        proj(&operation),
        "+proj=unitconvert +xy_in=km +z_in=km +xy_out=m +z_out=m"
    );
}

#[test]
fn geocentric_same_datum_context() {
    for catalog in catalogs() {
        for authority in ["EPSG", ""] {
            let planner = builder(&catalog, authority);
            let list = between(&catalog, planner, "EPSG:4326", "EPSG:4978");
            assert_eq!(
                names(&list),
                ["Conversion from WGS 84 (geog2D) to WGS 84 (geocentric)"]
            );
            assert_eq!(
                proj(&list[0]),
                r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=cart +ellps=WGS84"#
            );
            let inverse = list[0].inverse().unwrap();
            assert_eq!(
                name(&inverse),
                "Conversion from WGS 84 (geocentric) to WGS 84 (geog2D)"
            );
            assert_eq!(
                proj(&inverse),
                r#"+proj=pipeline +step +inv +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
            );
        }
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4978",
            "EPSG:4326",
        );
        assert_eq!(
            names(&list),
            ["Conversion from WGS 84 (geocentric) to WGS 84 (geog2D)"]
        );
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +inv +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn geocentric_different_datum_context() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4919",
            "EPSG:4896",
        );
        assert_eq!(names(&list), ["ITRF2000 to ITRF2005 (1)"]);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=helmert +x=-0.0001 +y=0.0008 +z=0.0058 +rx=0 +ry=0 +rz=0 +s=-0.0004 +dx=0.0002 +dy=-0.0001 +dz=0.0018 +drx=0 +dry=0 +drz=0 +ds=-8e-05 +t_epoch=2000 +convention=position_vector"#
        );
    }
}

#[test]
fn geog_2d_to_3d_same_datum() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:5365",
            "EPSG:5364",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(proj(&list[0]), "+proj=noop");
    }
}

#[test]
fn geog_3d_through_geocentric_transformation() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:7909",
            "EPSG:7910",
        );
        assert_eq!(
            names(&list),
            [
                "Conversion from ITRF2000 (geog3D) to ITRF2000 (geocentric) + \
              ITRF2000 to ITRF2005 (1) + \
              Conversion from ITRF2005 (geocentric) to ITRF2005 (geog3D)"
            ]
        );
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=-0.0001 +y=0.0008 +z=0.0058 +rx=0 +ry=0 +rz=0 +s=-0.0004 +dx=0.0002 +dy=-0.0001 +dz=0.0018 +drx=0 +dry=0 +drz=0 +ds=-8e-05 +t_epoch=2000 +convention=position_vector +step +inv +proj=cart +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap +order=2,1"#
        );
    }
}
