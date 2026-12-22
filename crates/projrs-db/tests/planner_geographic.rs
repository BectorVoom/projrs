// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! The operation planner between geographic CRSs.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use planner::{between, builder, catalogs, code, crs, name, operations, proj, proj_crs, wkt};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::metadata::Extent;
use projrs_core::object::ObjectProperties;
use projrs_ops::planner::{GridUse, IntermediateUse, OperationPlanner, SpatialCriterion};

const PARTIAL: SpatialCriterion = SpatialCriterion::PartialIntersection;

#[test]
fn geog_to_geog() {
    let source = Crs::Geodetic(GeodeticCrs::epsg_4807());
    let target = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let list = OperationPlanner::builder()
        .build()
        .operations(&source, &target)
        .unwrap();
    assert_eq!(
        proj(&list[0]),
        "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
         +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat \
         +ellps=clrk80ign +pm=paris +step +proj=unitconvert +xy_in=rad \
         +xy_out=deg +step +proj=axisswap +order=2,1"
    );
}

#[test]
fn context_default() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "")
            .spatial_criterion(PARTIAL)
            .intermediate_use(IntermediateUse::Never);

        let list = between(&catalog, planner.clone(), "EPSG:4179", "EPSG:4258");
        assert_eq!(list.len(), 3);
        assert_eq!(name(&list[0]), "Pulkovo 1942(58) to ETRS89 (4)");
        assert_eq!(code(&list[0]), "15994");
        assert_eq!(code(&list[1]), "1644");
        assert_eq!(
            name(&list[2]),
            "Ballpark geographic offset from Pulkovo 1942(58) to ETRS89"
        );
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
             +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 \
             +step +proj=cart +ellps=krass +step +proj=helmert +x=2.3287 \
             +y=-147.0425 +z=-92.0802 +rx=0.3092483 +ry=-0.32482185 \
             +rz=-0.49729934 +s=5.68906266 +convention=coordinate_frame +step \
             +inv +proj=cart +ellps=GRS80 +step +proj=pop +v_3 +step \
             +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap \
             +order=2,1"
        );

        let list = between(&catalog, planner, "EPSG:4258", "EPSG:4179");
        assert_eq!(list.len(), 3);
        assert_eq!(name(&list[0]), "Inverse of Pulkovo 1942(58) to ETRS89 (4)");
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step \
             +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 \
             +step +proj=cart +ellps=GRS80 +step +inv +proj=helmert +x=2.3287 \
             +y=-147.0425 +z=-92.0802 +rx=0.3092483 +ry=-0.32482185 \
             +rz=-0.49729934 +s=5.68906266 +convention=coordinate_frame +step \
             +inv +proj=cart +ellps=krass +step +proj=pop +v_3 +step \
             +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap \
             +order=2,1"
        );
    }
}

#[test]
fn context_match_by_name() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .spatial_criterion(PARTIAL)
            .intermediate_use(IntermediateUse::Never)
            .build();
        let known = GeodeticCrs::epsg_4267();
        let unnamed = Crs::Geodetic(
            GeodeticCrs::new(
                ObjectProperties::new(known.properties().name()),
                known.datum().clone(),
                known.coordinate_system().clone(),
            )
            .unwrap(),
        );
        let wgs84 = Crs::Geodetic(GeodeticCrs::epsg_4326());
        let list = planner.operations(&unnamed, &wgs84).unwrap();
        let inverse = planner.operations(&wgs84, &unnamed).unwrap();
        let reference = planner
            .operations(&Crs::Geodetic(GeodeticCrs::epsg_4267()), &wgs84)
            .unwrap();
        assert_eq!(list.len(), reference.len());
        assert_eq!(inverse.len(), reference.len());
        assert!(reference.len() >= 2);
    }
}

#[test]
fn context_filter_accuracy() {
    for catalog in catalogs() {
        let planner = |accuracy| {
            builder(&catalog, "")
                .desired_accuracy(accuracy)
                .spatial_criterion(PARTIAL)
        };
        let list = between(&catalog, planner(1.0), "EPSG:4179", "EPSG:4258");
        assert_eq!(list.len(), 1);
        assert_eq!(code(&list[0]), "1644");
        let list = between(&catalog, planner(0.9), "EPSG:4179", "EPSG:4258");
        assert!(list.is_empty());
    }
}

#[test]
fn context_filter_bbox() {
    for catalog in catalogs() {
        let planner = |west, south, east, north| {
            builder(&catalog, "")
                .area_of_interest(Extent::from_bounds(west, south, east, north).unwrap())
        };
        let list = between(
            &catalog,
            planner(20.26, 43.44, 31.41, 48.27),
            "EPSG:4179",
            "EPSG:4258",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(code(&list[0]), "15994");

        let list = between(
            &catalog,
            planner(20.26 + 0.1, 43.44 + 0.1, 31.41 - 0.1, 48.27 - 0.1),
            "EPSG:4179",
            "EPSG:4258",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(code(&list[0]), "15994");

        let list = between(
            &catalog,
            planner(20.26 - 0.1, 43.44 - 0.1, 31.41 + 0.1, 48.27 + 0.1),
            "EPSG:4179",
            "EPSG:4258",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(proj(&list[0]), "+proj=noop");
    }
}

#[test]
fn context_incompatible_area() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4267",
            "EPSG:4258",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(proj(&list[0]), "+proj=noop");
    }
}

#[test]
fn context_inverse_needed() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .grid_use(GridUse::Ignore)
            .use_proj_grid_names(false);
        let list = between(&catalog, planner, "EPSG:4275", "EPSG:4258");
        assert_eq!(list.len(), 3);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=clrk80ign +step +proj=helmert +x=-168 +y=-60 +z=320 +step +inv +proj=cart +ellps=GRS80 +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        // The other two results are left out: upstream's writer has a database
        // here and renames their grids, this writer has none.
        let planner = builder(&catalog, "EPSG").grid_use(GridUse::Ignore);
        let list = between(&catalog, planner, "EPSG:4275", "EPSG:4258");
        assert_eq!(list.len(), 3);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=clrk80ign +step +proj=xyzgridshift +grids=fr_ign_gr3df97a.tif +grid_ref=output_crs +ellps=GRS80 +step +inv +proj=cart +ellps=GRS80 +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[1]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=hgridshift +grids=fr_ign_ntf_r93.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[2]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=clrk80ign +step +proj=helmert +x=-168 +y=-60 +z=320 +step +inv +proj=cart +ellps=GRS80 +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        let planner = builder(&catalog, "EPSG").grid_use(GridUse::Ignore);
        let list = between(&catalog, planner, "EPSG:4258", "EPSG:4275");
        assert_eq!(list.len(), 3);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=GRS80 +step +inv +proj=xyzgridshift +grids=fr_ign_gr3df97a.tif +grid_ref=output_crs +ellps=GRS80 +step +inv +proj=cart +ellps=clrk80ign +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[1]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +inv +proj=hgridshift +grids=fr_ign_ntf_r93.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[2]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=168 +y=60 +z=-320 +step +inv +proj=cart +ellps=clrk80ign +step +proj=pop +v_3 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn needs_a_common_body() {
    let earth = crs(&catalogs()[1], "EPSG:4326");
    let mars = crs(&catalogs()[1], "IAU_2015:49900");
    let result = OperationPlanner::builder()
        .build()
        .operations(&earth, &mars);
    assert!(result.is_err());
}

#[test]
fn coordinate_epochs_are_not_supported() {
    let wgs84 = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let result = OperationPlanner::builder()
        .source_epoch(2000.0)
        .target_epoch(2010.0)
        .build()
        .operations(&wgs84, &wgs84);
    assert!(result.is_err());
}

#[test]
fn context_ntv1_ntv2_ctable2() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .spatial_criterion(PARTIAL)
            .grid_use(GridUse::Ignore);
        let list = between(&catalog, planner, "EPSG:4267", "EPSG:4269");
        assert_eq!(list.len(), 10);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=hgridshift +grids=ca_nrc_ntv2_0.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[1]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=hgridshift +grids=ca_nrc_ntv1_can.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
        assert_eq!(
            proj(&list[2]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=hgridshift +grids=us_noaa_conus.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn context_nad27_to_wgs84() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG")
            .spatial_criterion(PARTIAL)
            .grid_use(GridUse::Ignore);
        let list = between(&catalog, planner, "EPSG:4267", "EPSG:4326");
        assert_eq!(list.len(), 79);
        assert_eq!(name(&list[0]), "NAD27 to WGS 84 (33)");
        assert_eq!(name(&list[1]), "NAD27 to WGS 84 (3)");
        assert_eq!(name(&list[2]), "NAD27 to WGS 84 (79)");
        assert_eq!(name(&list[3]), "NAD27 to WGS 84 (4)");
    }
}

#[test]
fn context_nad27_to_wgs84_g1762() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "")
            .spatial_criterion(PARTIAL)
            .grid_use(GridUse::Ignore);
        let list = between(&catalog, planner, "EPSG:4267", "EPSG:9057");
        assert!(list.len() >= 78);
        for (operation, number) in list.iter().zip(["33", "3", "79", "4"]) {
            assert_eq!(
                name(operation),
                format!("NAD27 to WGS 84 ({number}) + WGS 84 to WGS 84 (G1762)")
            );
        }
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=hgridshift +grids=ca_nrc_ntv2_0.tif +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn context_wgs84_g1674_to_g1762() {
    for catalog in catalogs() {
        let list = between(&catalog, builder(&catalog, ""), "EPSG:9056", "EPSG:9057");
        assert_eq!(list.len(), 1);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=cart +ellps=WGS84 +step +proj=helmert +x=-0.004 +y=0.003 +z=0.004 +rx=0.00027 +ry=-0.00027 +rz=0.00038 +s=-0.0069 +convention=coordinate_frame +step +inv +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn context_indian1975_to_wgs84() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "EPSG").spatial_criterion(PARTIAL);
        let list = between(&catalog, planner, "EPSG:4240", "EPSG:4326");
        let codes: Vec<String> = list.iter().map(code).collect();
        assert_eq!(codes, ["1812", "1304", "1537"]);
    }
}

#[test]
fn context_helmert_geog3d() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4939",
            "EPSG:7843",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=0.06155 +y=-0.01087 +z=-0.04019 +rx=-0.0394924 +ry=-0.0327221 +rz=-0.0328979 +s=-0.009994 +convention=coordinate_frame +step +inv +proj=cart +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn context_helmert_geocentric() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4348",
            "EPSG:7842",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=helmert +x=0.06155 +y=-0.01087 +z=-0.04019 +rx=-0.0394924 +ry=-0.0327221 +rz=-0.0328979 +s=-0.009994 +convention=coordinate_frame"#
        );
        assert_eq!(
            proj(&list[0].inverse().unwrap()),
            r#"+proj=pipeline +step +inv +proj=helmert +x=0.06155 +y=-0.01087 +z=-0.04019 +rx=-0.0394924 +ry=-0.0327221 +rz=-0.0328979 +s=-0.009994 +convention=coordinate_frame"#
        );
    }
}

#[test]
fn context_helmert_geog3d_to_geocentric() {
    for catalog in catalogs() {
        let list = between(
            &catalog,
            builder(&catalog, "EPSG"),
            "EPSG:4939",
            "EPSG:7842",
        );
        assert_eq!(list.len(), 1);
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=0.06155 +y=-0.01087 +z=-0.04019 +rx=-0.0394924 +ry=-0.0327221 +rz=-0.0328979 +s=-0.009994 +convention=coordinate_frame"#
        );
    }
}

#[test]
fn context_datum_ensemble() {
    for catalog in catalogs() {
        let target = wkt(
            r#"GEOGCRS["unknown",  ENSEMBLE["World Geodetic System 1984 ensemble",     MEMBER["World Geodetic System 1984 (Transit)",       ID["EPSG",1166]],     MEMBER["World Geodetic System 1984 (G730)",       ID["EPSG",1152]],     MEMBER["World Geodetic System 1984 (G873)",       ID["EPSG",1153]],     MEMBER["World Geodetic System 1984 (G1150)",       ID["EPSG",1154]],     MEMBER["World Geodetic System 1984 (G1674)",       ID["EPSG",1155]],     MEMBER["World Geodetic System 1984 (G1762)",       ID["EPSG",1156]],     ELLIPSOID["WGS 84",6378137,298.257223563,      LENGTHUNIT["metre",1,ID["EPSG",9001]],      ID["EPSG",7030]],     ENSEMBLEACCURACY[2]],  PRIMEM["Greenwich",0,    ANGLEUNIT["degree",0.0174532925199433,ID["EPSG",9102]],    ID["EPSG",8901]],  CS[ellipsoidal,2,    ID["EPSG",6422]],  AXIS["Geodetic latitude (Lat)",north,    ORDER[1]],  AXIS["Geodetic longitude (Lon)",east,    ORDER[2]],  ANGLEUNIT["degree (supplier to define representation)",0.0174532925199433,ID["EPSG",9122]]]"#,
        );
        let source = crs(&catalog, "EPSG:4258");
        let list = operations(&builder(&catalog, "EPSG"), &source, &target);
        assert_eq!(list.len(), 1);
        assert_eq!(name(&list[0]), "ETRS89 to WGS 84 (1)");
    }
}

#[test]
fn context_incompatible_celestial_body() {
    for catalog in catalogs() {
        let planner = builder(&catalog, "").build();
        let ananke = crs(&catalog, "IAU_2015:51200");
        for source in ["EPSG:4326", "ESRI:104936"] {
            let source = crs(&catalog, source);
            assert!(planner.operations(&source, &ananke).is_err());
        }
    }
}

#[test]
fn compatible_unknown_celestial_body() {
    let source = proj_crs("+proj=longlat +R=10000 +type=crs");
    for catalog in catalogs() {
        let target = proj_crs("+proj=longlat +R=10001 +type=crs");
        let list = operations(&builder(&catalog, ""), &source, &target);
        assert_eq!(list.len(), 1);
        assert_eq!(proj(&list[0]), "+proj=noop");

        let other = proj_crs("+proj=longlat +R=99999 +type=crs");
        let planner = builder(&catalog, "").build();
        assert!(planner.operations(&source, &other).is_err());
    }
}

#[test]
fn compatible_celestial_body_through_semi_major_axis() {
    for catalog in catalogs() {
        let target = wkt(r#"GEOGCRS["unknown",
    DATUM["unknown",
        ELLIPSOID["unknown",9999,0,
            LENGTHUNIT["metre",1]]],
    PRIMEM["Reference_Meridian",0,
        ANGLEUNIT["degree",0.0174532925199433]],
    CS[ellipsoidal,2],
        AXIS["geodetic latitude (Lat)",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433]],
        AXIS["geodetic longitude (Lon)",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433]]]"#);
        let source = crs(&catalog, "IAU_2015:51200");
        let list = operations(&builder(&catalog, ""), &source, &target);
        assert_eq!(list.len(), 1);
        assert_eq!(proj(&list[0]), "+proj=noop");
    }
}

#[test]
fn geog_to_derived_geog_3d() {
    for catalog in catalogs() {
        let target = wkt(r#"GEOGCRS["CH1903+ with 10m offset on ellipsoidal height",
    BASEGEOGCRS["CH1903+",
        DATUM["CH1903+",
            ELLIPSOID["Bessel 1841",6377397.155,299.1528128,
                LENGTHUNIT["metre",1]],
            ID["EPSG",6150]],
        PRIMEM["Greenwich",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8901]]],
    DERIVINGCONVERSION["Offset on ellipsoidal height",
        METHOD["Geographic3D offsets",
            ID["EPSG",9660]],
        PARAMETER["Latitude offset",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8601]],
        PARAMETER["Longitude offset",0,
            ANGLEUNIT["degree",0.0174532925199433],
            ID["EPSG",8602]],
        PARAMETER["Vertical Offset",10,
            LENGTHUNIT["metre",1],
            ID["EPSG",8603]]],
    CS[ellipsoidal,3],
        AXIS["geodetic latitude (Lat)",north,
            ORDER[1],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["geodetic longitude (Lon)",east,
            ORDER[2],
            ANGLEUNIT["degree",0.0174532925199433,
                ID["EPSG",9122]]],
        AXIS["ellipsoidal height (h)",up,
            ORDER[3],
            LENGTHUNIT["metre",1,
                ID["EPSG",9001]]]]"#);
        let source = crs(&catalog, "EPSG:4979");
        let planner = builder(&catalog, "EPSG").spatial_criterion(PARTIAL);
        let list = operations(&planner, &source, &target);
        assert_eq!(
            name(&list[0]),
            "Inverse of CH1903+ to WGS 84 (1) + Offset on ellipsoidal height"
        );
        assert_eq!(
            proj(&list[0]),
            r#"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=WGS84 +step +proj=helmert +x=-674.374 +y=-15.056 +z=-405.346 +step +inv +proj=cart +ellps=bessel +step +proj=geogoffset +dlat=0 +dlon=0 +dh=10 +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m +step +proj=axisswap +order=2,1"#
        );
    }
}

#[test]
fn context_invalid_epsg_id() {
    for catalog in catalogs() {
        let source = wkt(
            r#"GEOGCS["ITRF2000",DATUM["International_Terrestrial_Reference_Frame_2000",SPHEROID["GRS 1980",6378137,298.257222101,AUTHORITY["EPSG","7019"]],AUTHORITY["EPSG","6656"]],PRIMEM["Greenwich",0],UNIT["Degree",0.0174532925199433],AUTHORITY["EPSG","4656"]]"#,
        );
        let target = Crs::Geodetic(GeodeticCrs::epsg_4326());
        let list = operations(&builder(&catalog, "EPSG"), &source, &target);
        assert_eq!(list.len(), 1);
    }
}
