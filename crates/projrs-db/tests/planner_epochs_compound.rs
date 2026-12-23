// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! The operation planner between compound CRSs with coordinate epochs.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{builder, catalogs, crs, operations, proj, wkt};
use projrs_core::catalog::{AuthorityCode, OperationCatalog};
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::crs::{CompoundCrs, Crs};
use projrs_core::object::ObjectProperties;
use projrs_ops::planner::{GridUse, PlannerBuilder, SpatialCriterion};

fn ignoring_grids(catalog: &Arc<dyn OperationCatalog>) -> PlannerBuilder {
    builder(catalog, "")
        .spatial_criterion(SpatialCriterion::PartialIntersection)
        .grid_use(GridUse::Ignore)
}

fn nrcan(catalog: &Arc<dyn OperationCatalog>, code: &str) -> CoordinateMetadata {
    catalog
        .coordinate_metadata(&AuthorityCode::new("NRCAN", code))
        .unwrap()
}

/// The compound CRS of two codes, with the name that upstream makes for it.
fn compound(catalog: &Arc<dyn OperationCatalog>, horizontal: &str, vertical: &str) -> Crs {
    let parts = vec![
        Arc::new(crs(catalog, horizontal)),
        Arc::new(crs(catalog, vertical)),
    ];
    let names: Vec<&str> = parts.iter().map(|part| part.properties().name()).collect();
    let properties = ObjectProperties::new(names.join(" + "));
    Crs::Compound(CompoundCrs::new(properties, parts).unwrap())
}

// Upstream: test_operationfactory.cpp operation.createOperation_compound_to_compound_with_point_motion_operation
#[test]
fn compound_crs_with_a_point_motion() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog).build();
        let source = nrcan(&catalog, "NAD83_CSRS_1997_MTM7_HT2_1997");
        let target = nrcan(&catalog, "NAD83_CSRS_2010_UTM19_CGVD2013_2010");
        let list = planner
            .operations_between_metadata(&source, &target)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=1997 +step +inv +proj=tmerc +lat_0=0 \
             +lon_0=-70.5 +k=0.9999 +x_0=304800 +y_0=0 +ellps=GRS80 +step +proj=vgridshift \
             +grids=ca_nrc_HT2_1997.tif +multiplier=1 +step +proj=cart +ellps=GRS80 +step \
             +proj=set +v_4=1997 +omit_fwd +step +proj=deformation +dt=13 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set +v_4=2010 +omit_inv +step \
             +inv +proj=cart +ellps=GRS80 +step +inv +proj=vgridshift \
             +grids=ca_nrc_CGG2013an83.tif +multiplier=1 +step +proj=utm +zone=19 +ellps=GRS80 \
             +step +proj=set +v_4=2010"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_compound_to_compound_with_epoch_HT2_1997_CGG2013a
#[test]
fn compound_crs_at_one_epoch_1997() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog).build();
        let source = nrcan(&catalog, "NAD83_CSRS_1997_MTM7_HT2_1997");
        let target = nrcan(&catalog, "NAD83_CSRS_1997_UTM19_CGVD2013_1997");
        let list = planner
            .operations_between_metadata(&source, &target)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=1997 +step +inv +proj=tmerc +lat_0=0 \
             +lon_0=-70.5 +k=0.9999 +x_0=304800 +y_0=0 +ellps=GRS80 +step +proj=vgridshift \
             +grids=ca_nrc_HT2_1997_CGG2013a.tif +multiplier=-1 +step +proj=utm +zone=19 \
             +ellps=GRS80 +step +proj=set +v_4=1997"
        );
        let list = planner
            .operations_between_metadata(&target, &source)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=1997 +step +inv +proj=utm +zone=19 +ellps=GRS80 \
             +step +inv +proj=vgridshift +grids=ca_nrc_HT2_1997_CGG2013a.tif +multiplier=-1 +step \
             +proj=tmerc +lat_0=0 +lon_0=-70.5 +k=0.9999 +x_0=304800 +y_0=0 +ellps=GRS80 +step \
             +proj=set +v_4=1997"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_compound_to_compound_with_epoch_HT2_2002_CGG2013a
#[test]
fn compound_crs_at_one_epoch_2002() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog).build();
        let source = nrcan(&catalog, "NAD83_CSRS_2002_MTM7_HT2_2002");
        let target = nrcan(&catalog, "NAD83_CSRS_2002_UTM19_CGVD2013_2002");
        let list = planner
            .operations_between_metadata(&source, &target)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +inv +proj=tmerc +lat_0=0 \
             +lon_0=-70.5 +k=0.9999 +x_0=304800 +y_0=0 +ellps=GRS80 +step +proj=vgridshift \
             +grids=ca_nrc_HT2_2002v70_CGG2013a.tif +multiplier=-1 +step +proj=utm +zone=19 \
             +ellps=GRS80 +step +proj=set +v_4=2002"
        );
        let list = planner
            .operations_between_metadata(&target, &source)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2002 +step +inv +proj=utm +zone=19 +ellps=GRS80 \
             +step +inv +proj=vgridshift +grids=ca_nrc_HT2_2002v70_CGG2013a.tif +multiplier=-1 \
             +step +proj=tmerc +lat_0=0 +lon_0=-70.5 +k=0.9999 +x_0=304800 +y_0=0 +ellps=GRS80 \
             +step +proj=set +v_4=2002"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_compound_to_compound_with_epoch_HT2_2010_CGG2013a
#[test]
fn compound_crs_at_one_epoch_2010() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog).build();
        let source = nrcan(&catalog, "NAD83_CSRS_2010_MTM7_HT2_2010");
        let target = nrcan(&catalog, "NAD83_CSRS_2010_UTM19_CGVD2013_2010");
        let list = planner
            .operations_between_metadata(&source, &target)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2010 +step +inv +proj=tmerc +lat_0=0 \
             +lon_0=-70.5 +k=0.9999 +x_0=304800 +y_0=0 +ellps=GRS80 +step +proj=vgridshift \
             +grids=ca_nrc_HT2_2010v70_CGG2013a.tif +multiplier=-1 +step +proj=utm +zone=19 \
             +ellps=GRS80 +step +proj=set +v_4=2010"
        );
        let list = planner
            .operations_between_metadata(&target, &source)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=2010 +step +inv +proj=utm +zone=19 +ellps=GRS80 \
             +step +inv +proj=vgridshift +grids=ca_nrc_HT2_2010v70_CGG2013a.tif +multiplier=-1 \
             +step +proj=tmerc +lat_0=0 +lon_0=-70.5 +k=0.9999 +x_0=304800 +y_0=0 +ellps=GRS80 \
             +step +proj=set +v_4=2010"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_compound_to_compound_with_point_motion_operation_special_case_CGVD2013a
#[test]
fn compound_crs_with_a_point_motion_between_cgvd2013a_heights() {
    for catalog in catalogs() {
        let planner = ignoring_grids(&catalog).build();
        let source = nrcan(&catalog, "NAD83_CSRS_1997_UTM17_CGVD2013_1997");
        let target = nrcan(&catalog, "NAD83_CSRS_2002_UTM17_CGVD2013_2002");
        let list = planner
            .operations_between_metadata(&source, &target)
            .unwrap();
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=set +v_4=1997 +step +inv +proj=utm +zone=17 +ellps=GRS80 \
             +step +proj=vgridshift +grids=ca_nrc_CGG2013an83.tif +multiplier=1 +step +proj=cart \
             +ellps=GRS80 +step +proj=set +v_4=1997 +omit_fwd +step +proj=deformation +dt=5 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +proj=set +v_4=2002 +omit_inv +step \
             +inv +proj=cart +ellps=GRS80 +step +inv +proj=vgridshift \
             +grids=ca_nrc_CGG2013an83.tif +multiplier=1 +step +proj=utm +zone=17 +ellps=GRS80 \
             +step +proj=set +v_4=2002"
        );
    }
}

const MTM7_CGVD28: &str = "COMPOUNDCRS[\"NAD83(CSRS)v3 / MTM zone 7 + CGVD28 height\",\n    PROJCRS[\"NAD83(CSRS)v3 / MTM zone 7\",\n        BASEGEOGCRS[\"NAD83(CSRS)v3\",\n            DATUM[\"North American Datum of 1983 (CSRS) version 3\",\n                ELLIPSOID[\"GRS 1980\",6378137,298.257222101,\n                    LENGTHUNIT[\"metre\",1]]],\n            PRIMEM[\"Greenwich\",0,\n                ANGLEUNIT[\"degree\",0.0174532925199433]],\n            ID[\"EPSG\",8240]],\n        CONVERSION[\"MTM zone 7\",\n            METHOD[\"Transverse Mercator\",\n                ID[\"EPSG\",9807]],\n            PARAMETER[\"Latitude of natural origin\",0,\n                ANGLEUNIT[\"degree\",0.0174532925199433],\n                ID[\"EPSG\",8801]],\n            PARAMETER[\"Longitude of natural origin\",-70.5,\n                ANGLEUNIT[\"degree\",0.0174532925199433],\n                ID[\"EPSG\",8802]],\n            PARAMETER[\"Scale factor at natural origin\",0.9999,\n                SCALEUNIT[\"unity\",1],\n                ID[\"EPSG\",8805]],\n            PARAMETER[\"False easting\",304800,\n                LENGTHUNIT[\"metre\",1],\n                ID[\"EPSG\",8806]],\n            PARAMETER[\"False northing\",0,\n                LENGTHUNIT[\"metre\",1],\n                ID[\"EPSG\",8807]]],\n        CS[Cartesian,2],\n            AXIS[\"easting (E(X))\",east,\n                ORDER[1],\n                LENGTHUNIT[\"metre\",1,\n                    ID[\"EPSG\",9001]]],\n            AXIS[\"northing (N(Y))\",north,\n                ORDER[2],\n                LENGTHUNIT[\"metre\",1,\n                    ID[\"EPSG\",9001]]]],\n    VERTCRS[\"CGVD28 height\",\n        VDATUM[\"Canadian Geodetic Vertical Datum of 1928\"],\n        CS[vertical,1],\n            AXIS[\"gravity-related height (H)\",up,\n                LENGTHUNIT[\"metre\",1]],\n        GEOIDMODEL[\"HT2_1997\",\n            ID[\"EPSG\",9983]],\n        ID[\"EPSG\",5713]]]";

// Upstream: test_operationfactory.cpp operation.createOperation_compound_to_compound_with_Geographic3D_Offset_by_velocity_grid
#[test]
fn compound_crs_with_a_geographic_3d_offset_by_a_velocity_grid() {
    for catalog in catalogs() {
        let target = compound(&catalog, "EPSG:22719", "EPSG:9245");
        let list = operations(&ignoring_grids(&catalog), &wkt(MTM7_CGVD28), &target);
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +inv +proj=tmerc +lat_0=0 +lon_0=-70.5 +k=0.9999 +x_0=304800 \
             +y_0=0 +ellps=GRS80 +step +proj=vgridshift +grids=ca_nrc_HT2_1997.tif +multiplier=1 \
             +step +proj=cart +ellps=GRS80 +step +proj=deformation +dt=13 \
             +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +inv +proj=cart +ellps=GRS80 +step \
             +inv +proj=vgridshift +grids=ca_nrc_CGG2013an83.tif +multiplier=1 +step +proj=utm \
             +zone=19 +ellps=GRS80"
        );
    }
}

// Upstream: test_operationfactory.cpp operation.createOperation_Vrtical_Offset_by_velocity_grid
#[test]
fn a_vertical_offset_by_a_velocity_grid() {
    for catalog in catalogs() {
        let source = compound(&catalog, "EPSG:8255", "EPSG:20034");
        let target = compound(&catalog, "EPSG:8255", "EPSG:9245");
        let list = operations(&ignoring_grids(&catalog), &source, &target);
        assert!(!list.is_empty());
        assert!(!list[0].has_ballpark_transformation());
        assert_eq!(
            proj(&list[0]),
            "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
             +xy_out=rad +step +proj=push +v_1 +v_2 +step +proj=cart +ellps=GRS80 +step +inv \
             +proj=deformation +dt=-8 +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 +step +inv \
             +proj=cart +ellps=GRS80 +step +proj=pop +v_1 +v_2 +step +proj=unitconvert +xy_in=rad \
             +xy_out=deg +step +proj=axisswap +order=2,1"
        );
    }
}

/// `NAD83(CSRS)v7` with `CGVD2013a` heights at their epoch goes over the
/// realization that the height model was made for.
#[test]
fn cgvd2013a_heights_go_over_their_realization_at_their_epoch() {
    for catalog in catalogs() {
        for (height, epoch, realization) in
            [("EPSG:20035", 1997.0, "v3"), ("EPSG:20034", 2002.0, "v4")]
        {
            let source = compound(&catalog, "EPSG:8255", height);
            let target = crs(&catalog, "EPSG:8254");
            let planner = ignoring_grids(&catalog)
                .source_epoch(epoch)
                .target_epoch(epoch);
            let list = operations(&planner, &source, &target);
            assert!(!list.is_empty());
            assert!(proj(&list[0]).contains("+proj=vgridshift"));
            let wanted = format!("NAD83(CSRS){realization}");
            let name = list[0].properties().name().to_owned();
            assert!(name.contains(&wanted), "{name}");
            assert!(!proj(&list[0]).contains("+proj=deformation"));
            assert_eq!(list[0].source_crs().map(|crs| &**crs), Some(&source));
            assert_eq!(list[0].target_crs().map(|crs| &**crs), Some(&target));
            // Without epochs, the usual path goes back to version 7, with the
            // velocity grid.
            let usual = operations(&ignoring_grids(&catalog), &source, &target);
            assert!(proj(&usual[0]).contains("+proj=deformation"));
        }
    }
}
